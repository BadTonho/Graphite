//! Properties of the text buffer checked on generated input: random documents, random edit
//! sequences with one or many cursors, random transactions and random files. Each property
//! states something that must hold for every input, so a change that breaks it on an input
//! no example test thought of fails here, and proptest shrinks the input to a small case.

use graphite_text::{
    map_position, matching_bracket, Buffer, CaseTransform, CursorMotion, Indentation, Rope,
    Selection, SelectionState, TextReplacement, ViewId,
};
use proptest::prelude::*;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

/// Documents: lines of letters, spaces, tabs, brackets, punctuation, accented letters, wide
/// characters and emoji, joined by `\n` or `\r\n`.
fn document() -> impl Strategy<Value = String> {
    let line = proptest::string::string_regex("[a-cA-C0-9 \t(){}\\[\\]_.,;'\"éç日🙂-]{0,12}")
        .expect("valid pattern");
    (
        proptest::collection::vec(line, 0..8),
        prop_oneof![Just("\n"), Just("\r\n")],
        any::<bool>(),
    )
        .prop_map(|(lines, newline, trailing)| {
            let mut text = lines.join(newline);
            if trailing {
                text.push_str(newline);
            }
            text
        })
}

/// Short pieces of text an edit inserts.
fn inserted() -> impl Strategy<Value = String> {
    prop_oneof![
        proptest::string::string_regex("[a-c (){}\"é🙂]{1,4}").expect("valid pattern"),
        Just("\n".to_owned()),
        Just("\t".to_owned()),
        Just(String::new()),
    ]
}

/// One editing operation, as the editor's commands perform them.
#[derive(Debug, Clone)]
enum Op {
    Insert(String),
    Overtype(String),
    Newline,
    Backspace,
    Delete,
    Move(CursorMotion, bool),
    Select(usize, usize),
    AddCursor(usize),
    SelectOccurrences(bool),
    MoveLine(bool),
    DuplicateLine(bool),
    DeleteLine,
    SortLines(bool),
    ReverseLines,
    JoinLines,
    Indent(bool),
    Case(CaseTransform),
    Paste(String),
    Transpose,
}

fn motion() -> impl Strategy<Value = CursorMotion> {
    prop_oneof![
        Just(CursorMotion::Left),
        Just(CursorMotion::Right),
        Just(CursorMotion::Up),
        Just(CursorMotion::Down),
        Just(CursorMotion::Home),
        Just(CursorMotion::End),
    ]
}

fn case() -> impl Strategy<Value = CaseTransform> {
    prop_oneof![
        Just(CaseTransform::Upper),
        Just(CaseTransform::Lower),
        Just(CaseTransform::Title),
        Just(CaseTransform::Snake),
        Just(CaseTransform::Camel),
        Just(CaseTransform::Pascal),
        Just(CaseTransform::Kebab),
    ]
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        4 => inserted().prop_map(Op::Insert),
        1 => inserted().prop_map(Op::Overtype),
        2 => Just(Op::Newline),
        2 => Just(Op::Backspace),
        2 => Just(Op::Delete),
        4 => (motion(), any::<bool>()).prop_map(|(motion, extend)| Op::Move(motion, extend)),
        2 => (0..200usize, 0..200usize).prop_map(|(anchor, head)| Op::Select(anchor, head)),
        1 => (0..200usize).prop_map(Op::AddCursor),
        1 => any::<bool>().prop_map(Op::SelectOccurrences),
        1 => any::<bool>().prop_map(Op::MoveLine),
        1 => any::<bool>().prop_map(Op::DuplicateLine),
        1 => Just(Op::DeleteLine),
        1 => any::<bool>().prop_map(Op::SortLines),
        1 => Just(Op::ReverseLines),
        1 => Just(Op::JoinLines),
        1 => any::<bool>().prop_map(Op::Indent),
        1 => case().prop_map(Op::Case),
        1 => inserted().prop_map(Op::Paste),
        1 => Just(Op::Transpose),
    ]
}

const INDENTATION: Indentation = Indentation {
    insert_spaces: true,
    tab_size: 4,
};

/// Runs `op` on `buffer` through an editor over `view`.
fn perform(buffer: &mut Buffer, view: &mut SelectionState, op: &Op) {
    let mut editor = buffer.edit(view, ViewId(1));
    let len = editor.len_chars();
    match op {
        Op::Insert(text) => editor.insert(text),
        Op::Overtype(text) => editor.insert_overtype(text),
        Op::Newline => editor.insert_newline(),
        Op::Backspace => editor.backspace(),
        Op::Delete => editor.delete(),
        Op::Move(motion, extend) => editor.move_selections(*motion, *extend),
        Op::Select(anchor, head) => editor.set_selection(anchor % (len + 1), head % (len + 1)),
        Op::AddCursor(offset) => editor.add_cursor(offset % (len + 1)),
        Op::SelectOccurrences(all) => editor.select_occurrences(*all),
        Op::MoveLine(down) => editor.move_line(if *down { 1 } else { -1 }),
        Op::DuplicateLine(below) => editor.duplicate_line(*below),
        Op::DeleteLine => editor.delete_line(),
        Op::SortLines(descending) => editor.sort_lines_ordered(*descending),
        Op::ReverseLines => editor.reverse_lines(),
        Op::JoinLines => editor.join_lines(),
        Op::Indent(true) => editor.indent_lines(INDENTATION),
        Op::Indent(false) => editor.outdent_lines(INDENTATION),
        Op::Case(transform) => editor.transform_case(*transform),
        Op::Paste(text) => editor.paste(text),
        Op::Transpose => editor.transpose_characters(),
    }
}

/// Every selection lies inside the document.
fn selections_in_bounds(buffer: &Buffer, view: &SelectionState) -> Result<(), TestCaseError> {
    let len = buffer.len_chars();
    for Selection { anchor, head } in view.selections() {
        prop_assert!(
            anchor <= len && head <= len,
            "selection {anchor}..{head} outside a document of {len} characters"
        );
    }
    Ok(())
}

/// Undoes until nothing changes, returning the text after each undo that changed it.
fn undo_all(buffer: &mut Buffer, view: &mut SelectionState) -> Vec<String> {
    let mut texts = Vec::new();
    while buffer.can_undo() {
        let outcome = buffer.edit(view, ViewId(1)).undo();
        if outcome.changed {
            texts.push(buffer.text());
        }
        if texts.len() > 10_000 {
            break;
        }
    }
    texts
}

// 256 cases each by default; set `PROPTEST_CASES` for longer runs by hand.
proptest! {
    /// After any sequence of edits the selections stay inside the document; undoing walks
    /// back through every text the edits made, one undo per edit, to the original; and
    /// redoing walks forward again to the last text.
    #[test]
    fn undo_and_redo_walk_through_every_edit(
        text in document(),
        ops in proptest::collection::vec(op(), 1..40),
    ) {
        let mut buffer = Buffer::from_text("doc.txt", &text);
        let mut view = SelectionState::default();
        let mut texts = vec![text.clone()];
        for op in &ops {
            let revision = buffer.revision();
            perform(&mut buffer, &mut view, op);
            selections_in_bounds(&buffer, &view)?;
            if buffer.revision() != revision {
                texts.push(buffer.text());
            }
        }
        let edited = buffer.text();

        let undone = undo_all(&mut buffer, &mut view);
        selections_in_bounds(&buffer, &view)?;
        let expected_undone: Vec<String> = texts.iter().rev().skip(1).cloned().collect();
        prop_assert_eq!(&undone, &expected_undone);
        prop_assert_eq!(buffer.text(), text);
        prop_assert!(!buffer.is_dirty(), "undoing every edit leaves the document as opened");

        let mut redone = Vec::new();
        while buffer.can_redo() {
            if buffer.edit(&mut view, ViewId(1)).redo().changed {
                redone.push(buffer.text());
            }
            prop_assert!(redone.len() <= texts.len());
        }
        selections_in_bounds(&buffer, &view)?;
        prop_assert_eq!(&redone, &texts[1..].to_vec());
        prop_assert_eq!(buffer.text(), edited);
    }

    /// A transaction of random replacements that do not overlap gives the same text as
    /// applying them to a plain string, and one undo restores the original.
    #[test]
    fn transactions_match_a_plain_string_and_undo_in_one_step(
        text in document(),
        cuts in proptest::collection::vec((0..64usize, 0..4usize, inserted()), 0..6),
    ) {
        let chars: Vec<char> = text.chars().collect();
        let len = chars.len();
        // Turn the cuts into ranges that neither overlap nor share a start.
        let mut replacements: Vec<TextReplacement> = Vec::new();
        let mut taken_until = 0usize;
        let mut starts: Vec<(usize, usize, String)> = cuts
            .into_iter()
            .map(|(start, width, text)| (start % (len + 1), width, text))
            .collect();
        starts.sort_by_key(|(start, ..)| *start);
        for (start, width, inserted) in starts {
            if start < taken_until || (start == taken_until && !replacements.is_empty()) {
                continue;
            }
            let end = (start + width).min(len);
            replacements.push(TextReplacement { range: start..end, text: inserted });
            taken_until = end;
        }
        // The model: rebuild the string from its characters.
        let mut expected = String::new();
        let mut at = 0;
        for replacement in &replacements {
            expected.extend(&chars[at..replacement.range.start]);
            expected.push_str(&replacement.text);
            at = replacement.range.end;
        }
        expected.extend(&chars[at..]);

        let mut buffer = Buffer::from_text("doc.txt", &text);
        let mut view = SelectionState::default();
        let mut editor = buffer.edit(&mut view, ViewId(1));
        let changes_anything = replacements
            .iter()
            .any(|r| !r.range.is_empty() || !r.text.is_empty());
        editor.apply_transaction(&replacements).expect("valid replacements");
        prop_assert_eq!(editor.text(), expected);
        if changes_anything {
            editor.undo();
            prop_assert_eq!(editor.text(), text);
        }
    }

    /// Text outside every replaced range keeps its characters at the mapped positions.
    #[test]
    fn map_position_follows_unchanged_text(
        text in document(),
        start in 0..64usize,
        width in 0..6usize,
        inserted in inserted(),
    ) {
        let len = text.chars().count();
        let start = start % (len + 1);
        let end = (start + width).min(len);
        let mut buffer = Buffer::from_text("doc.txt", &text);
        let mut view = SelectionState::default();
        let before: Vec<char> = text.chars().collect();
        buffer
            .edit(&mut view, ViewId(1))
            .apply_transaction(&[TextReplacement { range: start..end, text: inserted }])
            .expect("valid replacement");
        let changes = buffer.last_position_edits().to_vec();
        let after: Vec<char> = buffer.text().chars().collect();
        let mut previous = 0;
        for position in 0..=len {
            let mapped = map_position(position, &changes);
            prop_assert!(mapped <= after.len(), "{position} maps past the end to {mapped}");
            prop_assert!(mapped >= previous, "map_position is not monotonic at {position}");
            previous = mapped;
            if position < start || position >= end {
                if let Some(&ch) = before.get(position) {
                    if position != start || start != end {
                        prop_assert_eq!(after.get(mapped), Some(&ch));
                    }
                }
            }
        }
    }

    /// The bracket a match points to points back to the first.
    #[test]
    fn matching_brackets_point_at_each_other(text in document(), cursor in 0..128usize) {
        let rope = Rope::from_str(&text);
        let cursor = cursor % (rope.len_chars() + 1);
        if let Some((at, other)) = matching_bracket(&rope, cursor) {
            prop_assert_eq!(matching_bracket(&rope, other), Some((other, at)));
        }
    }

    /// Saving a document and opening the file gives back the same text and a clean buffer.
    #[test]
    fn saving_and_opening_gives_back_the_text(text in document()) {
        let path = temp_file();
        let mut buffer = Buffer::from_text(&path, &text);
        buffer.save().expect("save");
        prop_assert!(!buffer.is_dirty());
        let opened = Buffer::open(&path).expect("open");
        let _ = std::fs::remove_file(&path);
        prop_assert_eq!(opened.text(), text);
        prop_assert!(!opened.is_dirty());
    }

    /// Changing case keeps every letter and digit, in order, and only changes their case and
    /// the separators between words. Upper, lower and title case give the same text when applied
    /// twice; the others follow the reference editor's rules, which are not idempotent (camel
    /// case of " Ab" is "Ab", and of "Ab" is "ab").
    #[test]
    fn case_transforms_keep_the_letters_and_digits(
        text in proptest::string::string_regex("[a-zA-Z0-9_ .-]{0,24}").expect("valid pattern"),
        transform in case(),
    ) {
        let letters = |text: &str| -> String {
            text.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase()
        };
        let once = transform.apply(&text);
        prop_assert_eq!(letters(&once), letters(&text), "{:?} of {:?}", transform, text);
        if matches!(
            transform,
            CaseTransform::Upper | CaseTransform::Lower | CaseTransform::Title
        ) {
            prop_assert_eq!(transform.apply(&once), once.clone(), "{:?} of {:?}", transform, text);
        }
    }
}

/// A path for a file of its own in the system's temporary folder.
fn temp_file() -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    std::env::temp_dir().join(format!(
        "graphite-text-property-{}-{}.txt",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ))
}
