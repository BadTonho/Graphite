//! Random interaction with the whole window: long runs of keys, typed text, clicks, drags,
//! wheel turns, resizes and commands, chosen by a seeded generator so every run is the same.
//! After each action the window must still draw, nothing may stay borrowed and the caret must
//! lie inside the document. A failure names the seed and the actions that led to it.
//!
//! The actions stay inside the process: keys and commands that leave the test are skipped as in
//! [`super::commands`], and so are the command palette and the menus, where a stray Enter could
//! run any of them. Clicks, drags and wheel turns land in the editor's text.

use super::commands::{commands, panic_text, ready, LEAVES_THE_TEST};
use crate::app::workbench_harness::Workbench;
use crate::keybindings::default_bindings;
use std::panic::{catch_unwind, AssertUnwindSafe};
use vitral::core::Point;

/// Parts of command ids that open a list of every command or a menu.
const OPENS_EVERY_COMMAND: &[&str] = &["showCommands", "Menu", "menu"];

/// Keys that act in the window itself rather than through the key map, and leave the test:
/// Ctrl+Shift+N starts another copy of the program.
const KEYS_THAT_LEAVE: &[&str] = &["ctrl+shift+n"];

/// Characters typed into the window. `>`, `?`, `@`, `#`, `:` and `%` are left out: in Quick
/// Open they switch to other lists, the commands among them.
const TYPED: &[&str] = &[
    "a",
    "b",
    "x",
    "Z",
    "0",
    "7",
    " ",
    "  ",
    "fn ",
    "let x = 1;",
    "(",
    ")",
    "{",
    "}",
    "[",
    "]",
    "\"",
    "'",
    ",",
    ".",
    ";",
    "=",
    "+",
    "-",
    "_",
    "/",
    "é",
    "ç",
    "日本",
    "🙂",
    "\t",
];

/// The workspace files a run opens.
const FILES: &[&str] = &["src/main.rs", "src/lib.rs", "README.md", "notes.txt"];

/// Keys every run presses, besides the default bindings.
const PLAIN_KEYS: &[&str] = &[
    "enter",
    "backspace",
    "delete",
    "tab",
    "shift+tab",
    "escape",
    "left",
    "right",
    "up",
    "down",
    "home",
    "end",
    "pageup",
    "pagedown",
    "shift+left",
    "shift+right",
    "shift+up",
    "shift+down",
    "shift+home",
    "shift+end",
    "ctrl+left",
    "ctrl+right",
    "ctrl+backspace",
    "ctrl+delete",
];

/// Window sizes a run switches between, the smallest narrower than the title bar's search
/// field.
const SIZES: &[(f32, f32)] = &[
    (1280.0, 800.0),
    (640.0, 420.0),
    (1920.0, 1080.0),
    (900.0, 700.0),
];

/// A small seeded generator (xorshift64*), so runs repeat without a dependency.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }

    /// A number between 0 and 1.
    fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
}

fn leaves(id: &str) -> bool {
    LEAVES_THE_TEST
        .iter()
        .chain(OPENS_EVERY_COMMAND)
        .any(|part| id.contains(part))
}

/// The default bindings a run may press: those whose keys run, in no context, a command that
/// leaves the test or opens every command.
fn safe_bindings() -> Vec<&'static str> {
    let bindings = default_bindings();
    let mut keys: Vec<&'static str> = bindings
        .iter()
        .map(|(keys, _, _)| *keys)
        .filter(|keys| {
            !KEYS_THAT_LEAVE.contains(keys)
                && !bindings
                    .iter()
                    .any(|(other, id, _)| other == keys && leaves(id))
        })
        .collect();
    keys.sort_unstable();
    keys.dedup();
    keys
}

/// The commands a run may execute.
fn safe_commands() -> Vec<&'static str> {
    commands().into_iter().filter(|id| !leaves(id)).collect()
}

/// One action of a run, kept so a failure can say what happened.
#[derive(Debug, Clone)]
enum Action {
    Press(&'static str),
    Type(&'static str),
    Click(f32, f32),
    DoubleClick(f32, f32),
    Drag(f32, f32, f32, f32),
    Wheel(f32, f32, f32),
    Resize(f32, f32),
    Run(&'static str),
    Open(&'static str),
}

struct Choices {
    bindings: Vec<&'static str>,
    commands: Vec<&'static str>,
}

impl Choices {
    fn new() -> Self {
        Self {
            bindings: safe_bindings(),
            commands: safe_commands(),
        }
    }

    fn action(&self, rng: &mut Rng) -> Action {
        match rng.below(100) {
            0..=24 => Action::Type(rng.pick(TYPED)),
            25..=49 => Action::Press(rng.pick(PLAIN_KEYS)),
            50..=64 => Action::Press(rng.pick(&self.bindings)),
            65..=74 => Action::Run(rng.pick(&self.commands)),
            75..=82 => Action::Click(rng.unit(), rng.unit()),
            83..=85 => Action::DoubleClick(rng.unit(), rng.unit()),
            86..=89 => Action::Drag(rng.unit(), rng.unit(), rng.unit(), rng.unit()),
            90..=94 => Action::Wheel(rng.unit(), rng.unit(), rng.unit() * 20.0 - 10.0),
            95..=96 => {
                let (width, height) = *rng.pick(SIZES);
                Action::Resize(width, height)
            }
            _ => Action::Open(rng.pick(FILES)),
        }
    }
}

/// The window point at fractions (`fx`, `fy`) of the active editor's text area.
fn in_editor(workbench: &mut Workbench, fx: f32, fy: f32) -> Point {
    let (left, right) = {
        let app = workbench.app.borrow();
        let (width, ..) = app.viewport_metrics.expect("a frame was drawn");
        app.editor_column(width)
    };
    let (_, height, line_height, _) = workbench.metrics();
    let top = line_height * 2.0;
    let bottom = (height - line_height * 2.0).max(top + 1.0);
    workbench.surface_point(left + (right - left) * fx, top + (bottom - top) * fy)
}

fn perform(workbench: &mut Workbench, action: &Action) {
    match *action {
        Action::Press(keys) => {
            workbench.press(keys);
        }
        Action::Type(text) => workbench.type_text(text),
        Action::Click(fx, fy) => {
            let point = in_editor(workbench, fx, fy);
            workbench.click(point);
        }
        Action::DoubleClick(fx, fy) => {
            let point = in_editor(workbench, fx, fy);
            workbench.click(point);
            workbench.click(point);
        }
        Action::Drag(fx, fy, tx, ty) => {
            let from = in_editor(workbench, fx, fy);
            let to = in_editor(workbench, tx, ty);
            workbench.drag(from, to);
        }
        Action::Wheel(fx, fy, lines) => {
            let point = in_editor(workbench, fx, fy);
            workbench.wheel(point, lines);
        }
        Action::Resize(width, height) => workbench.resize(width, height),
        Action::Run(id) => workbench.run(id),
        Action::Open(path) => workbench.open(path),
    }
}

/// What must hold after every action.
fn check(workbench: &mut Workbench) {
    workbench.surface_rect();
    assert!(
        workbench.app.try_borrow_mut().is_ok(),
        "the window was left borrowed"
    );
    let length = workbench.active_text().len();
    let caret = workbench.caret();
    assert!(
        caret <= length,
        "the caret is at {caret}, past the end of the document ({length} bytes)"
    );
}

/// Runs `steps` actions chosen from `seed` in one window. On failure returns the seed, the
/// failing step, what went wrong and the actions that led there.
fn run(seed: u64, steps: usize, choices: &Choices) -> Result<(), String> {
    let mut rng = Rng::new(seed);
    let mut workbench = ready();
    let mut history = Vec::with_capacity(steps);
    for step in 0..steps {
        let action = choices.action(&mut rng);
        history.push(action.clone());
        let outcome = catch_unwind(AssertUnwindSafe(|| {
            perform(&mut workbench, &action);
            check(&mut workbench);
        }));
        if let Err(payload) = outcome {
            let recent: Vec<String> = history
                .iter()
                .enumerate()
                .rev()
                .take(25)
                .rev()
                .map(|(index, action)| format!("{index}: {action:?}"))
                .collect();
            return Err(format!(
                "seed {seed}, step {step}: {}\n  last actions:\n    {}",
                panic_text(payload.as_ref()),
                recent.join("\n    ")
            ));
        }
    }
    Ok(())
}

/// How many actions each seed runs: `GRAPHITE_FUZZ_STEPS` when set, for longer runs by hand.
fn steps() -> usize {
    std::env::var("GRAPHITE_FUZZ_STEPS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(300)
}

/// Added to every seed: `GRAPHITE_FUZZ_SEED` when set, to explore other runs by hand. A
/// failure names the seed it used, so the run can be repeated.
fn seed_base() -> u64 {
    std::env::var("GRAPHITE_FUZZ_SEED")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0)
}

#[test]
fn the_generator_repeats_for_a_seed_and_differs_between_seeds() {
    let choices = Choices::new();
    let actions = |seed| {
        let mut rng = Rng::new(seed);
        (0..50)
            .map(|_| format!("{:?}", choices.action(&mut rng)))
            .collect::<Vec<_>>()
    };
    assert_eq!(actions(1), actions(1));
    assert_ne!(actions(1), actions(2));
}

#[test]
fn the_runs_press_bindings_and_run_commands_but_never_those_that_leave() {
    let choices = Choices::new();
    assert!(
        choices.bindings.len() >= 100,
        "{} bindings",
        choices.bindings.len()
    );
    assert!(
        choices.commands.len() >= 600,
        "{} commands",
        choices.commands.len()
    );
    assert!(!choices.bindings.contains(&"ctrl+shift+p"));
    assert!(!choices.bindings.contains(&"ctrl+shift+n"));
    assert!(!choices
        .commands
        .iter()
        .any(|id| id.contains("showCommands")));
}

macro_rules! fuzz_seeds {
    ($($name:ident => $seed:expr),* $(,)?) => {$(
        #[test]
        fn $name() {
            if let Err(failure) = run(seed_base() + $seed, steps(), &Choices::new()) {
                panic!("{failure}");
            }
        }
    )*};
}

// One test per seed, so they run in parallel and a failure names its seed.
fuzz_seeds! {
    random_interaction_seed_1 => 1,
    random_interaction_seed_2 => 2,
    random_interaction_seed_3 => 3,
    random_interaction_seed_4 => 4,
    random_interaction_seed_5 => 5,
    random_interaction_seed_6 => 6,
}

/// Editing keys and text only, for the undo check.
const EDITING_KEYS: &[&str] = &[
    "enter",
    "backspace",
    "delete",
    "tab",
    "shift+tab",
    "left",
    "right",
    "up",
    "down",
    "home",
    "end",
    "shift+left",
    "shift+right",
    "shift+down",
    "ctrl+d",
    "ctrl+x",
    "ctrl+c",
    "ctrl+v",
    "alt+up",
    "alt+down",
    "shift+alt+down",
    "ctrl+shift+k",
    "ctrl+/",
    "ctrl+]",
    "ctrl+[",
    "ctrl+enter",
    "ctrl+shift+enter",
];

/// Presses `keys` until the document stays the same for five presses in a row, at most
/// `limit` times: an undo step can move only the cursor.
fn press_until_steady(workbench: &mut Workbench, keys: &str, limit: usize) {
    let mut last = workbench.active_text();
    let mut unchanged = 0;
    for _ in 0..limit {
        workbench.press(keys);
        let now = workbench.active_text();
        if now == last {
            unchanged += 1;
            if unchanged == 5 {
                return;
            }
        } else {
            unchanged = 0;
            last = now;
        }
    }
}

#[test]
fn undoing_every_random_edit_gives_back_the_file_and_redoing_gives_back_the_edits() {
    for seed in 1..=4u64 {
        let mut rng = Rng::new(seed * 7919);
        let mut workbench = ready();
        let original = workbench.active_text();
        let mut history = Vec::new();
        for _ in 0..120 {
            if rng.below(2) == 0 {
                let text = *rng.pick(TYPED);
                history.push(format!("type {text:?}"));
                workbench.type_text(text);
            } else {
                let keys = *rng.pick(EDITING_KEYS);
                history.push(keys.to_owned());
                workbench.press(keys);
            }
        }
        let edited = workbench.active_text();
        press_until_steady(&mut workbench, "ctrl+z", 1000);
        assert_eq!(
            workbench.active_text(),
            original,
            "seed {seed}: undoing every edit did not give back the file after {history:?}"
        );
        press_until_steady(&mut workbench, "ctrl+y", 1000);
        assert_eq!(
            workbench.active_text(),
            edited,
            "seed {seed}: redoing every edit did not give back the edited text after {history:?}"
        );
    }
}
