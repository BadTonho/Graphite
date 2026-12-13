//! Syntax highlighting off the event loop's thread.
//!
//! Each document's tree-sitter highlighter lives behind a [`DocumentSyntax`]. For each new
//! revision the event loop sends the text and its changes; a background thread parses it,
//! highlights the rows on screen and leaves the result for the loop. The loop waits for it
//! only briefly: a small file is highlighted before the frame is drawn, and a large one is drawn
//! with its previous colors, moved with the changed lines, until the result arrives and wakes the
//! loop. Rows asked for while the syntax tree is already current are highlighted on the loop's
//! thread at once, so scrolling never waits for the background thread.

use graphite_syntax::{IncrementalHighlighter, Language, Span, SyntaxSnapshot, TextEdit};
use graphite_text::Rope;
use std::ops::Range;
use std::sync::{mpsc, Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError, Weak};
use std::time::{Duration, Instant};

/// The spans of every row of a text.
pub(crate) type Rows = Arc<Vec<Vec<Span>>>;

/// Highlighted rows of a document, possibly for an older revision than its text while a newer
/// highlight is on its way.
pub(crate) struct HighlightCache {
    /// The revision `lines` were highlighted for.
    pub(crate) revision: u64,
    /// Shared with the document's highlighter, which updates it in place on the next edit.
    pub(crate) lines: Rows,
    /// The line changes made after `revision`, oldest first, so rows can be found by their line
    /// in the current text.
    pub(crate) moved: Vec<MovedRows>,
}

/// One change's effect on rows: rows `start..=old_end` became rows `start..=new_end`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MovedRows {
    pub(crate) start: usize,
    pub(crate) old_end: usize,
    pub(crate) new_end: usize,
}

impl HighlightCache {
    /// Highlights of the text at `revision`, current for that revision.
    pub(crate) fn current(revision: u64, lines: Rows) -> Self {
        Self {
            revision,
            lines,
            moved: Vec::new(),
        }
    }

    /// The spans of `line` of the current text: the spans of the row it was before the later
    /// changes, or none for a line those changes added.
    pub(crate) fn spans(&self, line: usize) -> &[Span] {
        older_row(&self.moved, line)
            .and_then(|row| self.lines.get(row))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }
}

/// The row `line` was before `moved` (oldest first) were made; `None` for a line they added.
fn older_row(moved: &[MovedRows], mut line: usize) -> Option<usize> {
    for change in moved.iter().rev() {
        if line > change.new_end {
            line = line - change.new_end + change.old_end;
        } else if line > change.old_end {
            // A row the change added: it had no earlier colors.
            return None;
        }
        // Rows from `start` up to the old end keep their place: an edited line keeps its colors
        // until the new ones arrive.
    }
    Some(line)
}

/// A finished highlight: the spans of every row of the text at `revision`.
pub(crate) struct Highlighted {
    pub(crate) revision: u64,
    pub(crate) lines: Rows,
}

struct Update {
    language: Language,
    /// Every change since the previous update, oldest first; `None` parses from scratch.
    edits: Option<Vec<TextEdit>>,
}

struct Job {
    revision: u64,
    source: Rope,
    /// `None` only highlights more rows of the text already parsed.
    update: Option<Update>,
    wanted: Vec<Range<usize>>,
}

#[derive(Default)]
struct State {
    /// The next job, not started yet. Newer requests merge into it.
    job: Option<Job>,
    busy: bool,
    /// Whether the document waits in the queue or a thread is running its jobs.
    queued: bool,
    /// The revision the highlighter's syntax tree was last brought up to.
    parsed: Option<u64>,
    result: Option<Highlighted>,
    snapshot: Option<(u64, SyntaxSnapshot)>,
}

struct Shared {
    state: Mutex<State>,
    done: Condvar,
    highlighter: Mutex<IncrementalHighlighter>,
}

/// A document's syntax tree and highlights, updated on a background thread.
pub(crate) struct DocumentSyntax {
    shared: Arc<Shared>,
    /// The revision and language of the last update sent.
    sent: Option<(u64, Language)>,
    /// The revision and rows last asked for, so a frame asking again sends nothing.
    asked: Option<(u64, Vec<Range<usize>>)>,
}

impl Default for DocumentSyntax {
    fn default() -> Self {
        Self::new()
    }
}

impl DocumentSyntax {
    pub(crate) fn new() -> Self {
        Self {
            shared: Arc::new(Shared {
                state: Mutex::new(State::default()),
                done: Condvar::new(),
                highlighter: Mutex::new(IncrementalHighlighter::new()),
            }),
            sent: None,
            asked: None,
        }
    }

    /// The revision of the last text sent, whose changes the next request must carry.
    pub(crate) fn sent_revision(&self) -> Option<u64> {
        self.sent.map(|(revision, _)| revision)
    }

    /// Asks for the rows `wanted` of `source`, the text at `revision`, highlighted as
    /// `language`. `edits` are the changes since [`Self::sent_revision`] (`None` when unknown);
    /// they are ignored when that revision is current. Waits up to `budget` for the answer and
    /// returns the newest highlight finished, if any; a later one wakes the event loop.
    pub(crate) fn highlight(
        &mut self,
        revision: u64,
        source: &Rope,
        language: Language,
        edits: Option<Vec<TextEdit>>,
        wanted: Vec<Range<usize>>,
        budget: Duration,
    ) -> Option<Highlighted> {
        let new_text = self.sent != Some((revision, language));
        let mut state = lock(&self.shared.state);
        if !new_text
            && self
                .asked
                .as_ref()
                .is_some_and(|(asked, rows)| *asked == revision && *rows == wanted)
        {
            return state.result.take();
        }
        let earlier = state.result.take();
        if !new_text && state.parsed == Some(revision) && state.job.is_none() && !state.busy {
            // The tree is current and the worker idle: these rows are quick to query here.
            drop(state);
            drop(earlier);
            let lines = lock(&self.shared.highlighter).highlight_rows(source, &wanted);
            self.asked = Some((revision, wanted));
            return Some(Highlighted { revision, lines });
        }
        let update = new_text.then(|| Update {
            language,
            edits: if self.sent.is_some_and(|(_, sent)| sent == language) {
                edits
            } else {
                None
            },
        });
        let job = Job {
            revision,
            source: source.clone(),
            update,
            wanted: wanted.clone(),
        };
        match &mut state.job {
            Some(pending) => merge(pending, job),
            None => state.job = Some(job),
        }
        if !std::mem::replace(&mut state.queued, true) {
            drop(state);
            send(&self.shared);
            state = lock(&self.shared.state);
        }
        self.sent = Some((revision, language));
        self.asked = Some((revision, wanted));
        // An older highlight is still newer than what the caller shows.
        state.result = state.result.take().or(earlier);
        drop(state);
        self.wait(revision, budget)
    }

    /// Waits up to `budget` for the highlight of `revision` and returns the newest highlight
    /// finished, if any.
    pub(crate) fn wait(&self, revision: u64, budget: Duration) -> Option<Highlighted> {
        let deadline = Instant::now() + budget;
        let mut state = lock(&self.shared.state);
        loop {
            let finished = state
                .result
                .as_ref()
                .is_some_and(|r| r.revision == revision);
            let idle = state.job.is_none() && !state.busy;
            let now = Instant::now();
            if finished || idle || now >= deadline {
                return state.result.take();
            }
            state = self
                .shared
                .done
                .wait_timeout(state, deadline - now)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    /// Whether a highlight finished that the event loop has not taken yet.
    pub(crate) fn has_result(&self) -> bool {
        lock(&self.shared.state).result.is_some()
    }

    /// The last syntax tree parsed, with the revision of the text it was parsed from.
    pub(crate) fn snapshot(&self) -> Option<(u64, SyntaxSnapshot)> {
        lock(&self.shared.state).snapshot.clone()
    }
}

/// Folds `newer` into the job not started yet: the newest text and rows, and every change.
fn merge(pending: &mut Job, newer: Job) {
    pending.revision = newer.revision;
    pending.source = newer.source;
    pending.wanted = newer.wanted;
    if let Some(update) = newer.update {
        pending.update = Some(match pending.update.take() {
            Some(earlier) if earlier.language == update.language => Update {
                language: update.language,
                edits: match (earlier.edits, update.edits) {
                    (Some(mut earlier), Some(later)) => {
                        earlier.extend(later);
                        Some(earlier)
                    }
                    _ => None,
                },
            },
            Some(_) => Update {
                language: update.language,
                edits: None,
            },
            None => update,
        });
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Queues the document for the syntax threads, or runs its jobs here if none could start.
///
/// A few threads share the documents, so a large file parsing does not hold back the others;
/// a document is in the queue at most once, so its jobs run one at a time and in order.
fn send(shared: &Arc<Shared>) {
    type Queue = Arc<Mutex<mpsc::Receiver<Weak<Shared>>>>;
    static WORKERS: OnceLock<Option<mpsc::Sender<Weak<Shared>>>> = OnceLock::new();
    let workers = WORKERS.get_or_init(|| {
        let (sender, receiver) = mpsc::channel::<Weak<Shared>>();
        let queue: Queue = Arc::new(Mutex::new(receiver));
        let threads =
            std::thread::available_parallelism().map_or(2, |cores| (cores.get() / 2).clamp(1, 4));
        let mut started = 0;
        for index in 0..threads {
            let queue = queue.clone();
            let spawned = std::thread::Builder::new()
                .name(format!("graphite-syntax-{index}"))
                .spawn(move || loop {
                    let next = lock(&queue).recv();
                    let Ok(shared) = next else { break };
                    // A document closed since then has nothing left to highlight.
                    if let Some(shared) = shared.upgrade() {
                        run_jobs(&shared);
                    }
                });
            match spawned {
                Ok(_) => started += 1,
                Err(error) => crate::app::error_log::record(
                    crate::app::error_log::ErrorSeverity::Medium,
                    "syntax.worker",
                    format!("could not start a syntax highlighting thread: {error}"),
                ),
            }
        }
        (started > 0).then_some(sender)
    });
    let sent = workers
        .as_ref()
        .is_some_and(|sender| sender.send(Arc::downgrade(shared)).is_ok());
    if !sent {
        run_jobs(shared);
    }
}

/// Runs the document's jobs until none is left, then takes it out of the queue.
fn run_jobs(shared: &Shared) {
    while run_job(shared) {}
}

/// Parses and highlights the document's pending job and leaves the result for the event loop.
/// Returns `false`, leaving the queue, when there was no job.
fn run_job(shared: &Shared) -> bool {
    let job = {
        let mut state = lock(&shared.state);
        let Some(job) = state.job.take() else {
            state.queued = false;
            return false;
        };
        state.busy = true;
        job
    };
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut highlighter = lock(&shared.highlighter);
        if let Some(update) = &job.update {
            highlighter.update(update.language, &job.source, update.edits.as_deref());
        }
        let lines = highlighter.highlight_rows(&job.source, &job.wanted);
        let snapshot = job
            .update
            .is_some()
            .then(|| highlighter.snapshot(&job.source));
        (lines, snapshot)
    }));
    let mut state = lock(&shared.state);
    state.busy = false;
    match outcome {
        Ok((lines, snapshot)) => {
            if let Some(snapshot) = snapshot {
                state.parsed = Some(job.revision);
                state.snapshot = snapshot.map(|snapshot| (job.revision, snapshot));
            }
            state.result = Some(Highlighted {
                revision: job.revision,
                lines,
            });
        }
        Err(_) => {
            // The next change parses from scratch, as the highlighter no longer has a tree.
            *lock(&shared.highlighter) = IncrementalHighlighter::new();
            state.parsed = None;
            crate::app::error_log::record(
                crate::app::error_log::ErrorSeverity::Medium,
                "syntax.worker",
                "syntax highlighting failed and starts over with the next change",
            );
        }
    }
    drop(state);
    shared.done.notify_all();
    crate::app::wake::request();
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    const LONG: Duration = Duration::from_secs(60);

    fn rust_source(functions: usize) -> String {
        (0..functions)
            .map(|i| format!("fn f{i}(x: u32) -> u32 {{\n    let s = \"text\";\n    x + {i}\n}}\n"))
            .collect()
    }

    /// Inserts `text` at `char_index` of `rope` and returns the change.
    fn insert(rope: &mut Rope, char_index: usize, text: &str) -> TextEdit {
        let start_byte = rope.char_to_byte(char_index);
        let position = |rope: &Rope, byte: usize| {
            let row = rope.byte_to_line(byte);
            (row, byte - rope.line_to_byte(row))
        };
        let start_position = position(rope, start_byte);
        rope.insert(char_index, text);
        let new_end_byte = start_byte + text.len();
        TextEdit {
            start_byte,
            old_end_byte: start_byte,
            new_end_byte,
            start_position,
            old_end_position: start_position,
            new_end_position: position(rope, new_end_byte),
        }
    }

    fn every_row(rope: &Rope) -> Vec<Range<usize>> {
        vec![0..rope.len_lines()]
    }

    #[test]
    fn a_large_file_is_highlighted_without_making_the_caller_wait() {
        let rope = Rope::from_str(&rust_source(20_000));
        let mut syntax = DocumentSyntax::new();
        let started = Instant::now();
        let first = syntax.highlight(
            1,
            &rope,
            Language::Rust,
            None,
            every_row(&rope),
            Duration::ZERO,
        );
        assert!(
            first.is_none(),
            "a fresh parse of 80,000 lines is not instant"
        );
        assert!(started.elapsed() < Duration::from_millis(50));
        assert!(syntax.snapshot().is_none());

        let done = syntax.wait(1, LONG).expect("the background thread answers");
        assert_eq!(done.revision, 1);
        let mut eager = IncrementalHighlighter::new();
        assert_eq!(
            *done.lines,
            *eager.highlight_rope_edits(Language::Rust, &rope, None)
        );
        let (revision, snapshot) = syntax.snapshot().unwrap();
        assert_eq!(revision, 1);
        assert_eq!(snapshot.declarations().len(), 20_000);
        assert!(!syntax.has_result(), "the result was taken");
    }

    #[test]
    fn changes_sent_while_the_thread_is_busy_highlight_like_one_update() {
        let mut rope = Rope::from_str(&rust_source(2_000));
        let mut syntax = DocumentSyntax::new();
        let mut eager = IncrementalHighlighter::new();
        eager.update(Language::Rust, &rope, None);
        syntax.highlight(
            0,
            &rope,
            Language::Rust,
            None,
            every_row(&rope),
            Duration::ZERO,
        );
        let mut all_edits = Vec::new();
        for revision in 1..=40u64 {
            // Before a function, so the code stays valid and every way of parsing agrees.
            let mut line = (revision as usize * 997) % rope.len_lines();
            while !rope.line(line).to_string().starts_with("fn ") {
                line = (line + 1) % rope.len_lines();
            }
            let text = if revision % 5 == 0 {
                format!("/* note {revision} */\n")
            } else {
                format!("fn g{revision}() {{}}\n")
            };
            let at = rope.line_to_char(line);
            let edit = insert(&mut rope, at, &text);
            all_edits.push(edit);
            // Each revision carries only its own change, as the event loop sends them.
            syntax.highlight(
                revision,
                &rope,
                Language::Rust,
                Some(vec![edit]),
                every_row(&rope),
                Duration::ZERO,
            );
        }
        let done = syntax.wait(40, LONG).unwrap();
        assert_eq!(done.revision, 40);
        eager.update(Language::Rust, &rope, Some(&all_edits));
        assert_eq!(*done.lines, *eager.highlight_rows(&rope, &every_row(&rope)));
        assert_eq!(syntax.snapshot().unwrap().1.source(), &rope);
    }

    #[test]
    fn rows_scrolled_into_view_are_highlighted_at_once_when_the_tree_is_current() {
        let rope = Rope::from_str(&rust_source(5_000));
        let mut syntax = DocumentSyntax::new();
        let first = syntax.highlight(1, &rope, Language::Rust, None, vec![0..50], LONG);
        let first = first.unwrap();
        assert!(first.lines[10_000].is_empty(), "rows not shown wait");
        drop(first);
        let scrolled = syntax
            .highlight(
                1,
                &rope,
                Language::Rust,
                None,
                vec![10_000..10_050],
                Duration::ZERO,
            )
            .expect("no waiting for the background thread");
        assert!(!scrolled.lines[10_000].is_empty());
        // Asking again for the same rows sends nothing and finds nothing new.
        assert!(syntax
            .highlight(
                1,
                &rope,
                Language::Rust,
                None,
                vec![10_000..10_050],
                Duration::ZERO
            )
            .is_none());
    }

    #[test]
    fn a_new_language_parses_from_scratch() {
        let rope = Rope::from_str("x = 1\n");
        let mut syntax = DocumentSyntax::new();
        syntax.highlight(1, &rope, Language::Rust, None, every_row(&rope), LONG);
        let python = syntax
            .highlight(1, &rope, Language::Python, None, every_row(&rope), LONG)
            .unwrap();
        let mut eager = IncrementalHighlighter::new();
        assert_eq!(
            *python.lines,
            *eager.highlight_rope_edits(Language::Python, &rope, None)
        );
    }

    #[test]
    fn rows_shown_while_waiting_follow_added_and_removed_lines() {
        let span = |start| Span {
            range: start..start + 1,
            class: graphite_syntax::Class::Keyword,
        };
        let lines: Rows = Arc::new((0..6).map(|row| vec![span(row)]).collect());
        let cache = HighlightCache {
            revision: 1,
            lines,
            // Two lines added after row 1 (row 1 split into rows 1..=3), then row 4 joined
            // with the next one.
            moved: vec![
                MovedRows {
                    start: 1,
                    old_end: 1,
                    new_end: 3,
                },
                MovedRows {
                    start: 4,
                    old_end: 5,
                    new_end: 4,
                },
            ],
        };
        let shown: Vec<Option<usize>> = (0..8)
            .map(|line| cache.spans(line).first().map(|span| span.range.start))
            .collect();
        assert_eq!(
            shown,
            vec![
                Some(0),
                Some(1),
                None,
                None,
                Some(2),
                Some(4),
                Some(5),
                None
            ]
        );
        assert_eq!(cache.spans(0), &[span(0)]);
        let current = HighlightCache::current(1, Arc::new(vec![vec![span(3)]]));
        assert_eq!(current.spans(0), &[span(3)]);
    }
}
