use graphite_text::{
    Buffer, CursorMotion, Indentation, SearchOptions, Selection, TextReplacement, TransactionError,
};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

#[test]
fn no_op_preserves_revision_redo_and_view_state() {
    let mut document = Buffer::from_text("unused.txt", "abc");
    let mut view = graphite_text::SelectionState::default();
    let mut editor = document.edit(&mut view, graphite_text::ViewId(42));
    editor.insert("!");
    editor.undo();
    editor.set_selection(0, 1);
    let revision = editor.revision();
    let selections = editor.selections();
    editor.insert("a");
    assert_eq!(editor.revision(), revision);
    assert_eq!(editor.selections(), selections);
    editor.redo();
    assert_eq!(editor.text(), "!abc");
    assert_eq!(editor.revision(), revision + 1);
}

#[test]
fn search_replacements_report_each_match_for_peer_mapping_and_inverse_history() {
    use graphite_text::{map_position, SelectionState, ViewId};
    let mut document = Buffer::from_text("unused.txt", "a bc a def");
    let mut state = SelectionState::default();
    let mut editor = document.edit(&mut state, ViewId(42));
    let revision = editor.revision();
    assert_eq!(
        editor
            .replace_matches("a", "🌎🌎🌎", SearchOptions::default(), None)
            .unwrap(),
        2
    );
    let outcome = editor.outcomes().last().unwrap();
    assert_eq!(outcome.positions.len(), 2);
    assert_eq!(map_position(3, &outcome.positions), 5);
    assert_eq!(map_position(9, &outcome.positions), 13);
    assert_eq!(outcome.revision, revision + 1);
    let undo = editor.undo();
    assert_eq!(map_position(13, &undo.positions), 9);
    assert_eq!(editor.text(), "a bc a def");
    assert!(!editor.is_dirty());
}

#[test]
fn failed_edit_has_no_selection_or_history_effect_and_reload_version_never_resets() {
    let mut document = Buffer::from_text("unused.txt", "abc");
    let mut state = graphite_text::SelectionState::default();
    {
        let mut editor = document.edit(&mut state, graphite_text::ViewId(42));
        editor.set_selection(3, 1);
        assert!(editor
            .apply_transaction(&[TextReplacement {
                range: 0..8,
                text: "Q".into()
            }])
            .is_err());
        assert_eq!(editor.selection(), Some(Selection { anchor: 3, head: 1 }));
        assert!(editor.outcomes().is_empty());
        editor.insert("Q");
    }
    let revision = document.revision();
    let outcome = document.reload_text("xyz");
    assert_eq!(outcome.revision, revision + 1);
    assert!(outcome.changed);
    assert!(!document.is_dirty());
    assert!(!document.undo_transaction().changed);
    assert!(!document.reload_text("xyz").changed);
}

static NEXT_ID: AtomicU64 = AtomicU64::new(0);
struct TempDir(PathBuf);
impl TempDir {
    fn new() -> Self {
        loop {
            let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir()
                .join(format!("graphite-text-test-{}-{id}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("cannot create test directory: {e}"),
            }
        }
    }
    fn path(&self) -> &Path {
        &self.0
    }
}
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn reverse_unicode_selection_restores_on_undo_and_new_edit_discards_redo() {
    let mut buffer_document = Buffer::new();
    let mut buffer_view = graphite_text::SelectionState::default();
    let mut buffer = buffer_document.edit(&mut buffer_view, graphite_text::ViewId(1));
    buffer.insert("a🌎éz");
    buffer.set_selection(3, 1);
    assert_eq!(buffer.selected_text().as_deref(), Some("🌎é"));
    buffer.insert("🙂");
    assert_eq!(buffer.text(), "a🙂z");
    buffer.undo();
    assert_eq!(buffer.text(), "a🌎éz");
    assert_eq!(buffer.selected_text().as_deref(), Some("🌎é"));
    buffer.insert("ç");
    buffer.redo();
    assert_eq!(buffer.text(), "açz");
}

#[test]
fn save_and_reopen_preserve_unicode_crlf_and_history() {
    let temp = TempDir::new();
    let path = temp.path().join("doc.txt");
    fs::write(&path, "a🌎\r\nbé\r\n").unwrap();
    let mut buffer_document = Buffer::open(&path).unwrap();
    let mut buffer_view = graphite_text::SelectionState::default();
    let mut buffer = buffer_document.edit(&mut buffer_view, graphite_text::ViewId(1));
    buffer.set_cursor_line_col(1, 2);
    buffer.insert("!");
    buffer.save().unwrap();
    assert!(!buffer.is_dirty());
    assert_eq!(Buffer::open(&path).unwrap().text(), "a🌎\r\nbé!\r\n");
    buffer.undo();
    assert!(buffer.is_dirty());
    buffer.redo();
    assert!(!buffer.is_dirty());
}

#[test]
fn line_end_and_vertical_navigation_stop_before_crlf() {
    let mut b_document = Buffer::new();
    let mut b_view = graphite_text::SelectionState::default();
    let mut b = b_document.edit(&mut b_view, graphite_text::ViewId(1));
    b.insert("ab\r\n🌎\r\n");
    b.set_cursor_line_col(0, usize::MAX);
    assert_eq!(b.cursor_line_col(), (0, 2));
    b.move_vertical(1);
    assert_eq!(b.cursor_line_col(), (1, 1));
    b.insert("!");
    assert_eq!(b.text(), "ab\r\n🌎!\r\n");
}

#[test]
fn crlf_navigation_and_deletion_keep_line_endings_intact() {
    let mut b_document = Buffer::new();
    let mut b_view = graphite_text::SelectionState::default();
    let mut b = b_document.edit(&mut b_view, graphite_text::ViewId(1));
    b.insert("a\r\nb\r\nc");
    b.set_cursor_line_col(1, 0);
    b.move_left();
    assert_eq!(b.cursor_line_col(), (0, 1));
    b.move_right();
    assert_eq!(b.cursor_line_col(), (1, 0));
    b.backspace();
    assert_eq!(b.text(), "ab\r\nc");
    b.undo();
    b.set_cursor_line_col(0, 1);
    b.delete();
    assert_eq!(b.text(), "ab\r\nc");
    b.undo();
    b.set_selections(vec![
        Selection { anchor: 0, head: 0 },
        Selection { anchor: 3, head: 3 },
    ]);
    b.backspace();
    assert_eq!(b.text(), "ab\r\nc");
    assert_eq!(
        b.selections(),
        vec![
            Selection { anchor: 0, head: 0 },
            Selection { anchor: 1, head: 1 }
        ]
    );
}

#[test]
fn invalid_utf8_and_failed_save_leave_existing_data_intact() {
    let temp = TempDir::new();
    let original = temp.path().join("original.txt");
    let invalid = temp.path().join("invalid.txt");
    fs::write(&invalid, [0xff, 0xfe]).unwrap();
    assert!(Buffer::open(&invalid).is_err());
    fs::write(&original, "original").unwrap();
    let mut buffer_document = Buffer::open(&original).unwrap();
    let mut buffer_view = graphite_text::SelectionState::default();
    let mut buffer = buffer_document.edit(&mut buffer_view, graphite_text::ViewId(1));
    buffer.insert("🌎");
    assert!(buffer.save_as(temp.path()).is_err());
    assert_eq!(buffer.path(), Some(original.as_path()));
    assert_eq!(buffer.text(), "🌎original");
    assert!(buffer.is_dirty());
    assert_eq!(fs::read_to_string(original).unwrap(), "original");
}

#[test]
fn line_actions_preserve_unicode_crlf_and_undo() {
    let mut b_document = Buffer::new();
    let mut b_view = graphite_text::SelectionState::default();
    let mut b = b_document.edit(&mut b_view, graphite_text::ViewId(1));
    b.insert("α\r\n🌎\r\nlast");
    b.set_cursor_line_col(1, 1);
    b.move_line(-1);
    assert_eq!(b.text(), "🌎\r\nα\r\nlast");
    assert_eq!(b.cursor_line_col(), (0, 1));
    b.undo();
    assert_eq!(b.text(), "α\r\n🌎\r\nlast");
    b.set_cursor_line_col(2, 2);
    b.duplicate_line(true);
    assert_eq!(b.text(), "α\r\n🌎\r\nlast\r\nlast");
    b.undo();
    assert_eq!(b.text(), "α\r\n🌎\r\nlast");
    b.set_cursor_line_col(2, 0);
    b.delete_line();
    assert_eq!(b.text(), "α\r\n🌎");
    b.undo();
    assert_eq!(b.text(), "α\r\n🌎\r\nlast");
}

#[test]
fn readonly_blocks_mutations_and_history_without_losing_history() {
    let mut b_document = Buffer::new();
    let mut b_view = graphite_text::SelectionState::default();
    let mut b = b_document.edit(&mut b_view, graphite_text::ViewId(1));
    b.insert("a🌎");
    let revision = b.revision();
    b.set_read_only(true);
    b.insert("x");
    b.backspace();
    b.delete();
    b.undo();
    b.move_line(1);
    b.duplicate_line(true);
    b.delete_line();
    assert_eq!(b.text(), "a🌎");
    assert_eq!(b.revision(), revision);
    assert!(b.save().is_err());
    b.set_read_only(false);
    b.undo();
    assert_eq!(b.text(), "");
}

#[test]
fn file_permissions_enable_read_only_on_open() {
    let temp = TempDir::new();
    let path = temp.path().join("protected.txt");
    fs::write(&path, "original").unwrap();
    let original = fs::metadata(&path).unwrap().permissions();
    let mut protected = original.clone();
    protected.set_readonly(true);
    fs::set_permissions(&path, protected).unwrap();
    let mut b_document = Buffer::open(&path).unwrap();
    let mut b_view = graphite_text::SelectionState::default();
    let mut b = b_document.edit(&mut b_view, graphite_text::ViewId(1));
    assert!(b.is_read_only());
    b.insert("changed");
    assert_eq!(b.text(), "original");
    assert!(b.save().is_err());
    fs::set_permissions(&path, original).unwrap();
}

#[test]
fn multiple_unicode_edits_are_one_revision_and_one_undo() {
    let mut b_document = Buffer::new();
    let mut b_view = graphite_text::SelectionState::default();
    let mut b = b_document.edit(&mut b_view, graphite_text::ViewId(1));
    b.insert("a🌎b\nabc");
    let before = b.revision();
    let cursors = b
        .apply_transaction(&[
            TextReplacement {
                range: 5..6,
                text: "é".into(),
            },
            TextReplacement {
                range: 1..2,
                text: "🚀!".into(),
            },
        ])
        .unwrap();
    assert_eq!(b.text(), "a🚀!b\naéc");
    assert_eq!(cursors, [7, 3]);
    assert_eq!(b.revision(), before + 1);
    b.undo();
    assert_eq!(b.text(), "a🌎b\nabc");
    b.redo();
    assert_eq!(b.text(), "a🚀!b\naéc");
}

#[test]
fn multiple_cursors_edit_and_history_restore_all_positions() {
    let mut b_document = Buffer::new();
    let mut b_view = graphite_text::SelectionState::default();
    let mut b = b_document.edit(&mut b_view, graphite_text::ViewId(1));
    b.insert("a🌎b\na🌎b");
    b.set_selections(vec![
        Selection { anchor: 1, head: 2 },
        Selection { anchor: 5, head: 6 },
    ]);
    let before = b.revision();
    b.insert("é");
    assert_eq!(b.text(), "aéb\naéb");
    assert_eq!(b.revision(), before + 1);
    assert_eq!(
        b.selections(),
        vec![
            Selection { anchor: 2, head: 2 },
            Selection { anchor: 6, head: 6 }
        ]
    );
    b.undo();
    assert_eq!(b.text(), "a🌎b\na🌎b");
    assert_eq!(b.selected_texts(), ["🌎", "🌎"]);
    b.redo();
    assert_eq!(b.text(), "aéb\naéb");
    b.move_selections(CursorMotion::Left, false);
    b.delete();
    assert_eq!(b.text(), "ab\nab");
    b.undo();
    assert_eq!(b.text(), "aéb\naéb");
}

#[test]
fn indentation_conversion_and_trim_preserve_crlf_and_undo() {
    let mut b_document = Buffer::new();
    let mut b_view = graphite_text::SelectionState::default();
    let mut b = b_document.edit(&mut b_view, graphite_text::ViewId(1));
    b.insert("fn x() {  \r\n    α();\t\r\n        β();  \r\n}\r\n");
    let original = b.text();
    assert_eq!(
        b.detect_indentation(),
        Some(Indentation {
            insert_spaces: true,
            tab_size: 4
        })
    );
    assert_eq!(
        b.convert_indentation(Indentation {
            insert_spaces: false,
            tab_size: 4
        })
        .unwrap(),
        2
    );
    assert!(b.text().contains("\tα();"));
    b.undo();
    assert_eq!(b.text(), original);
    assert_eq!(b.trim_trailing_whitespace().unwrap(), 3);
    assert_eq!(b.text(), "fn x() {\r\n    α();\r\n        β();\r\n}\r\n");
    b.undo();
    assert_eq!(b.text(), original);
    b.set_read_only(true);
    assert_eq!(
        b.trim_trailing_whitespace(),
        Err(TransactionError::ReadOnly)
    );
}

#[test]
fn trimming_keeps_multiple_cursors_at_their_text_positions() {
    let mut b_document = Buffer::new();
    let mut b_view = graphite_text::SelectionState::default();
    let mut b = b_document.edit(&mut b_view, graphite_text::ViewId(1));
    b.insert("a  \nb  \n");
    b.set_selections(vec![
        Selection { anchor: 1, head: 1 },
        Selection { anchor: 5, head: 5 },
    ]);
    b.trim_trailing_whitespace().unwrap();
    assert_eq!(b.text(), "a\nb\n");
    assert_eq!(
        b.selections(),
        vec![
            Selection { anchor: 1, head: 1 },
            Selection { anchor: 3, head: 3 }
        ]
    );
    b.undo();
    assert_eq!(
        b.selections(),
        vec![
            Selection { anchor: 1, head: 1 },
            Selection { anchor: 5, head: 5 }
        ]
    );
    b.redo();
    assert_eq!(
        b.selections(),
        vec![
            Selection { anchor: 1, head: 1 },
            Selection { anchor: 3, head: 3 }
        ]
    );
}

#[test]
fn next_and_all_occurrences_create_unicode_safe_selections() {
    let mut b_document = Buffer::new();
    let mut b_view = graphite_text::SelectionState::default();
    let mut b = b_document.edit(&mut b_view, graphite_text::ViewId(1));
    b.insert("école école 🌎 école");
    b.set_cursor_line_col(0, 2);
    b.select_occurrences(false);
    assert_eq!(b.selected_texts(), ["école"]);
    b.select_occurrences(false);
    assert_eq!(b.selected_texts(), ["école", "école"]);
    b.select_occurrences(true);
    assert_eq!(b.selected_texts(), ["école", "école", "école"]);
    b.insert("X");
    assert_eq!(b.text(), "X X 🌎 X");
    b.undo();
    assert_eq!(b.selected_texts(), ["école", "école", "école"]);
}

#[test]
fn previous_occurrence_wraps_and_duplicate_selection_keeps_the_copied_text_selected() {
    let mut document = Buffer::new();
    let mut view = graphite_text::SelectionState::default();
    let mut buffer = document.edit(&mut view, graphite_text::ViewId(1));
    buffer.insert("one two one");
    buffer.set_cursor_line_col(0, 9);
    buffer.select_previous_occurrence();
    assert_eq!(buffer.selected_texts(), ["one"]);
    buffer.select_previous_occurrence();
    assert_eq!(buffer.selected_texts(), ["one", "one"]);
    assert_eq!(buffer.selections()[0], Selection { anchor: 0, head: 3 });

    buffer.set_selections(vec![Selection { anchor: 0, head: 3 }]);
    buffer.duplicate_selection();
    assert_eq!(buffer.text(), "oneone two one");
    assert_eq!(buffer.selected_text(), Some("one".into()));
    assert_eq!(buffer.selection(), Some(Selection { anchor: 3, head: 6 }));
    buffer.undo();
    assert_eq!(buffer.text(), "one two one");

    buffer.set_cursor_line_col(0, 1);
    buffer.duplicate_selection();
    assert_eq!(buffer.text(), "one two one\none two one");
}

#[test]
fn duplicate_selection_duplicates_each_disjoint_range_in_one_edit() {
    let mut document = Buffer::new();
    let mut view = graphite_text::SelectionState::default();
    let mut buffer = document.edit(&mut view, graphite_text::ViewId(1));
    buffer.insert("aa bb");
    buffer.set_selections(vec![
        Selection { anchor: 0, head: 2 },
        Selection { anchor: 3, head: 5 },
    ]);
    buffer.duplicate_selection();
    assert_eq!(buffer.text(), "aaaa bbbb");
    assert_eq!(buffer.selected_texts(), ["aa", "bb"]);
    buffer.undo();
    assert_eq!(buffer.text(), "aa bb");
}

#[test]
fn multi_cursor_paste_distributes_lines_and_undoes_as_one_edit() {
    let mut b_document = Buffer::new();
    let mut b_view = graphite_text::SelectionState::default();
    let mut b = b_document.edit(&mut b_view, graphite_text::ViewId(1));
    b.insert("a\nb");
    b.set_selections(vec![
        Selection { anchor: 1, head: 1 },
        Selection { anchor: 3, head: 3 },
    ]);
    b.paste("🌎\r\né");
    assert_eq!(b.text(), "a🌎\nbé");
    b.undo();
    assert_eq!(b.text(), "a\nb");
    b.paste("single");
    assert_eq!(b.text(), "asingle\nbsingle");
}

#[test]
fn invalid_or_overlapping_transactions_are_atomic() {
    let mut b_document = Buffer::new();
    let mut b_view = graphite_text::SelectionState::default();
    let mut b = b_document.edit(&mut b_view, graphite_text::ViewId(1));
    b.insert("abcd");
    let before = b.revision();
    let edits = [
        TextReplacement {
            range: 1..3,
            text: "x".into(),
        },
        TextReplacement {
            range: 2..4,
            text: "y".into(),
        },
    ];
    assert_eq!(
        b.apply_transaction(&edits),
        Err(TransactionError::OverlappingRanges)
    );
    assert_eq!(
        b.apply_transaction(&[TextReplacement {
            range: 5..6,
            text: "x".into()
        }]),
        Err(TransactionError::InvalidRange)
    );
    assert_eq!(b.text(), "abcd");
    assert_eq!(b.revision(), before);
    b.set_read_only(true);
    assert_eq!(b.apply_transaction(&edits), Err(TransactionError::ReadOnly));
}

#[test]
fn replace_selected_match_checks_context_captures_and_whole_word() {
    let mut b_document = Buffer::new();
    let mut b_view = graphite_text::SelectionState::default();
    let mut b = b_document.edit(&mut b_view, graphite_text::ViewId(1));
    b.insert("cat cater CAT");
    let options = SearchOptions {
        regex: true,
        whole_word: true,
        preserve_case: true,
        ..Default::default()
    };
    b.set_selection(4, 7);
    assert!(!b
        .replace_selected_match("(cat)", "${1}fish", options, None)
        .unwrap());
    assert_eq!(b.text(), "cat cater CAT");
    b.set_selection(10, 13);
    assert!(b
        .replace_selected_match("(cat)", "${1}fish", options, None)
        .unwrap());
    assert_eq!(b.text(), "cat cater CATFISH");
    b.undo();
    assert_eq!(b.text(), "cat cater CAT");
}

#[test]
fn search_respects_unicode_whole_words_selection_and_regex_errors() {
    let mut b_document = Buffer::new();
    let mut b_view = graphite_text::SelectionState::default();
    let mut b = b_document.edit(&mut b_view, graphite_text::ViewId(1));
    b.insert("Olá olá olá_mundo 🌎 olá");
    let options = SearchOptions {
        whole_word: true,
        ..Default::default()
    };
    let matches = b.find_matches("olá", options, None).unwrap();
    assert_eq!(
        matches.iter().map(|m| m.range.clone()).collect::<Vec<_>>(),
        vec![0..3, 4..7, 20..23]
    );
    assert_eq!(b.find_matches("olá", options, Some(4..7)).unwrap().len(), 1);
    assert!(b
        .find_matches(
            "(",
            SearchOptions {
                regex: true,
                ..Default::default()
            },
            None
        )
        .is_err());
}

#[test]
fn replace_all_supports_captures_case_and_single_undo() {
    let mut b_document = Buffer::new();
    let mut b_view = graphite_text::SelectionState::default();
    let mut b = b_document.edit(&mut b_view, graphite_text::ViewId(1));
    b.insert("CAT cat Cat CATS");
    let options = SearchOptions {
        regex: true,
        whole_word: true,
        preserve_case: true,
        ..Default::default()
    };
    assert_eq!(
        b.replace_matches("(cat)", "${1}fish", options, None)
            .unwrap(),
        3
    );
    assert_eq!(b.text(), "CATFISH catfish Catfish CATS");
    b.undo();
    assert_eq!(b.text(), "CAT cat Cat CATS");
}

#[test]
fn selected_lines_sort_and_deduplicate_with_single_undo() {
    let mut b_document = Buffer::new();
    let mut b_view = graphite_text::SelectionState::default();
    let mut b = b_document.edit(&mut b_view, graphite_text::ViewId(1));
    b.insert("outside\r\nzé\r\na\r\nzé\r\nend");
    b.set_selection(9, 19);
    b.deduplicate_lines();
    assert_eq!(b.text(), "outside\r\nzé\r\na\r\nend");
    b.undo();
    assert_eq!(b.text(), "outside\r\nzé\r\na\r\nzé\r\nend");
    b.sort_lines();
    assert_eq!(b.text(), "outside\r\na\r\nzé\r\nzé\r\nend");
    b.undo();
    assert_eq!(b.text(), "outside\r\nzé\r\na\r\nzé\r\nend");
}

#[test]
fn line_commands_apply_to_disjoint_cursors_as_one_undo_step() {
    let mut b_document = Buffer::new();
    let mut b_view = graphite_text::SelectionState::default();
    let mut b = b_document.edit(&mut b_view, graphite_text::ViewId(1));
    let original = "zero\r\none\r\ntwo\r\nthree\r\nfour";
    b.insert(original);
    let one = b.line_start_char(1);
    let three = b.line_start_char(3);
    b.set_selections(vec![
        Selection {
            anchor: one,
            head: one,
        },
        Selection {
            anchor: three,
            head: three,
        },
    ]);
    let selected = b.selections();
    b.move_line(-1);
    assert_eq!(b.text(), "one\r\nzero\r\nthree\r\ntwo\r\nfour");
    assert_eq!(
        b.selections()
            .iter()
            .map(|s| b.rope().char_to_line(s.head))
            .collect::<Vec<_>>(),
        [0, 2]
    );
    b.undo();
    assert_eq!(b.text(), original);
    assert_eq!(b.selections(), selected);
    b.duplicate_line(true);
    assert_eq!(
        b.text(),
        "zero\r\none\r\none\r\ntwo\r\nthree\r\nthree\r\nfour"
    );
    assert_eq!(
        b.selections()
            .iter()
            .map(|s| b.rope().char_to_line(s.head))
            .collect::<Vec<_>>(),
        [2, 5]
    );
    b.undo();
    assert_eq!(b.selections(), selected);
    b.delete_line();
    assert_eq!(b.text(), "zero\r\ntwo\r\nfour");
    b.undo();
    assert_eq!(b.text(), original);
    assert_eq!(b.selections(), selected);
}

#[test]
fn moving_a_multiline_selection_preserves_range_and_endings() {
    let mut b_document = Buffer::new();
    let mut b_view = graphite_text::SelectionState::default();
    let mut b = b_document.edit(&mut b_view, graphite_text::ViewId(1));
    b.insert("zero\r\none\r\ntwo\r\nthree\r\nfour");
    let start = b.line_start_char(1);
    let end = b.line_start_char(3);
    b.set_selection(start, end);
    b.move_line(1);
    assert_eq!(b.text(), "zero\r\nthree\r\none\r\ntwo\r\nfour");
    assert_eq!(b.selected_text().as_deref(), Some("one\r\ntwo\r\n"));
    b.undo();
    assert_eq!(b.selected_text().as_deref(), Some("one\r\ntwo\r\n"));
}

#[test]
fn sort_and_deduplicate_multiple_selected_line_blocks() {
    let mut b_document = Buffer::new();
    let mut b_view = graphite_text::SelectionState::default();
    let mut b = b_document.edit(&mut b_view, graphite_text::ViewId(1));
    let original = "z\na\nz\nseparator\ny\nb\ny\n";
    b.insert(original);
    b.set_selections(vec![
        Selection {
            anchor: b.line_start_char(0),
            head: b.line_start_char(3),
        },
        Selection {
            anchor: b.line_start_char(4),
            head: b.line_start_char(7),
        },
    ]);
    b.deduplicate_lines();
    assert_eq!(b.text(), "z\na\nseparator\ny\nb\n");
    b.undo();
    assert_eq!(b.text(), original);
    b.sort_lines();
    assert_eq!(b.text(), "a\nz\nz\nseparator\nb\ny\ny\n");
    b.undo();
    assert_eq!(b.text(), original);
}

#[test]
fn duplicate_and_delete_selected_last_line_without_final_newline() {
    let mut b_document = Buffer::new();
    let mut b_view = graphite_text::SelectionState::default();
    let mut b = b_document.edit(&mut b_view, graphite_text::ViewId(1));
    b.insert("first\r\nlast");
    b.set_cursor_line_col(1, 2);
    b.duplicate_line(true);
    assert_eq!(b.text(), "first\r\nlast\r\nlast");
    assert_eq!(b.cursor_line_col(), (2, 2));
    b.delete_line();
    assert_eq!(b.text(), "first\r\nlast");
    b.undo();
    assert_eq!(b.text(), "first\r\nlast\r\nlast");
    b.undo();
    assert_eq!(b.text(), "first\r\nlast");
}
#[test]
fn multi_document_transactions_validate_every_target_before_mutating() {
    use graphite_text::{
        apply_document_transactions, DocumentTransaction, MultiDocumentError, TextReplacement,
        TransactionError,
    };
    let mut first_document = Buffer::new();
    let mut first_view = graphite_text::SelectionState::default();
    let mut first = first_document.edit(&mut first_view, graphite_text::ViewId(1));
    let mut second_document = Buffer::new();
    let mut second_view = graphite_text::SelectionState::default();
    let mut second = second_document.edit(&mut second_view, graphite_text::ViewId(1));
    first.insert("abc");
    second.insert("é日");
    let rev1 = first.revision();
    let rev2 = second.revision();
    let edits1 = [TextReplacement {
        range: 1..2,
        text: "X".into(),
    }];
    let bad = [TextReplacement {
        range: 0..3,
        text: "Y".into(),
    }];
    let error = apply_document_transactions(&mut [
        DocumentTransaction {
            buffer: &mut first,
            expected_revision: Some(rev1),
            replacements: &edits1,
        },
        DocumentTransaction {
            buffer: &mut second,
            expected_revision: Some(rev2),
            replacements: &bad,
        },
    ])
    .unwrap_err();
    assert_eq!(
        error,
        MultiDocumentError::InvalidTransaction {
            document: 1,
            source: TransactionError::InvalidRange
        }
    );
    assert_eq!((first.text(), first.revision()), ("abc".into(), rev1));
    assert_eq!((second.text(), second.revision()), ("é日".into(), rev2));
    let edits2 = [TextReplacement {
        range: 1..2,
        text: "🙂".into(),
    }];
    let error = apply_document_transactions(&mut [
        DocumentTransaction {
            buffer: &mut first,
            expected_revision: Some(rev1),
            replacements: &edits1,
        },
        DocumentTransaction {
            buffer: &mut second,
            expected_revision: Some(rev2 + 1),
            replacements: &edits2,
        },
    ])
    .unwrap_err();
    assert!(matches!(
        error,
        MultiDocumentError::StaleRevision { document: 1, .. }
    ));
    assert_eq!(first.text(), "abc");
    second.set_read_only(true);
    let error = apply_document_transactions(&mut [
        DocumentTransaction {
            buffer: &mut first,
            expected_revision: Some(rev1),
            replacements: &edits1,
        },
        DocumentTransaction {
            buffer: &mut second,
            expected_revision: None,
            replacements: &edits2,
        },
    ])
    .unwrap_err();
    assert_eq!(
        error,
        MultiDocumentError::InvalidTransaction {
            document: 1,
            source: TransactionError::ReadOnly
        }
    );
    assert_eq!(first.text(), "abc");
    second.set_read_only(false);
    apply_document_transactions(&mut [
        DocumentTransaction {
            buffer: &mut first,
            expected_revision: Some(rev1),
            replacements: &edits1,
        },
        DocumentTransaction {
            buffer: &mut second,
            expected_revision: Some(rev2),
            replacements: &edits2,
        },
    ])
    .unwrap();
    assert_eq!((first.text(), first.revision()), ("aXc".into(), rev1 + 1));
    assert_eq!((second.text(), second.revision()), ("é🙂".into(), rev2 + 1));
    first.undo();
    second.undo();
    assert_eq!((first.text(), second.text()), ("abc".into(), "é日".into()));
}

#[test]
fn position_changes_track_disjoint_unicode_transactions_and_history() {
    use graphite_text::{map_position, Buffer, PositionEdit, TextReplacement};
    let mut buffer_document = Buffer::new();
    let mut buffer_view = graphite_text::SelectionState::default();
    let mut buffer = buffer_document.edit(&mut buffer_view, graphite_text::ViewId(1));
    buffer.insert("aé日z!");
    buffer
        .apply_transaction(&[
            TextReplacement {
                range: 1..2,
                text: "🦀🙂".into(),
            },
            TextReplacement {
                range: 4..5,
                text: "".into(),
            },
        ])
        .unwrap();
    assert_eq!(buffer.text(), "a🦀🙂日z");
    assert_eq!(
        buffer.last_position_edits(),
        &[
            PositionEdit {
                start: 1,
                end: 2,
                inserted_chars: 2
            },
            PositionEdit {
                start: 4,
                end: 5,
                inserted_chars: 0
            },
        ]
    );
    assert_eq!(map_position(3, buffer.last_position_edits()), 4);
    buffer.undo();
    assert_eq!(buffer.text(), "aé日z!");
    assert_eq!(map_position(4, buffer.last_position_edits()), 3);
    buffer.redo();
    assert_eq!(map_position(3, buffer.last_position_edits()), 4);
}

#[test]
fn position_mapping_follows_insertions_and_clamps_deleted_text() {
    use graphite_text::{map_position, PositionEdit};
    let insert = [PositionEdit {
        start: 2,
        end: 2,
        inserted_chars: 3,
    }];
    assert_eq!(map_position(1, &insert), 1);
    assert_eq!(map_position(2, &insert), 5);
    assert_eq!(map_position(3, &insert), 6);
    let deletion = [PositionEdit {
        start: 2,
        end: 5,
        inserted_chars: 0,
    }];
    assert_eq!(map_position(3, &deletion), 2);
    assert_eq!(map_position(6, &deletion), 3);
    let adjacent = [
        PositionEdit {
            start: 0,
            end: 2,
            inserted_chars: 1,
        },
        PositionEdit {
            start: 2,
            end: 2,
            inserted_chars: 3,
        },
    ];
    assert_eq!(map_position(2, &adjacent), 4);
}
#[test]
fn failed_trimmed_save_preserves_text_selection_revision_and_redo() {
    use graphite_text::Buffer;
    let temp = TempDir::new();
    let path = temp.path().join("document.txt");
    std::fs::write(&path, "é  \r\nsecond \n").unwrap();
    let mut buffer_document = Buffer::open(&path).unwrap();
    let mut buffer_view = graphite_text::SelectionState::default();
    let mut buffer = buffer_document.edit(&mut buffer_view, graphite_text::ViewId(1));
    buffer.set_selection(1, 1);
    buffer.insert("X");
    buffer.undo();
    buffer.set_selection(1, 3);
    let revision = buffer.revision();
    let selection = buffer.selections();
    let dirty = buffer.is_dirty();
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    assert!(buffer.save_with_trim().is_err());
    assert_eq!(buffer.text(), "é  \r\nsecond \n");
    assert_eq!(buffer.revision(), revision);
    assert_eq!(buffer.selections(), selection);
    assert_eq!(buffer.is_dirty(), dirty);
    assert_eq!(buffer.path(), Some(path.as_path()));
    buffer.redo();
    assert_eq!(buffer.text(), "éX  \r\nsecond \n");
}

#[test]
fn readonly_save_as_cannot_write_a_new_file() {
    use graphite_text::Buffer;
    let temp = TempDir::new();
    let target = temp.path().join("new.txt");
    let mut buffer_document = Buffer::new();
    let mut buffer_view = graphite_text::SelectionState::default();
    let mut buffer = buffer_document.edit(&mut buffer_view, graphite_text::ViewId(1));
    buffer.insert("protected");
    buffer.set_read_only(true);
    assert!(buffer.save_as(&target).is_err());
    assert!(!target.exists());
    assert!(buffer.path().is_none());
    assert_eq!(buffer.text(), "protected");
}
#[test]
fn newline_uses_each_cursors_line_ending_and_is_one_undo_step() {
    let mut buffer_document = Buffer::new();
    let mut buffer_view = graphite_text::SelectionState::default();
    let mut buffer = buffer_document.edit(&mut buffer_view, graphite_text::ViewId(1));
    buffer.insert("a\r\nb\nc");
    buffer.set_selections(vec![
        Selection { anchor: 1, head: 1 },
        Selection { anchor: 4, head: 4 },
        Selection { anchor: 6, head: 6 },
    ]);
    let before = buffer.selections();
    buffer.insert_newline();
    assert_eq!(buffer.text(), "a\r\n\r\nb\n\nc\n");
    let after = buffer.selections();
    buffer.undo();
    assert_eq!(buffer.text(), "a\r\nb\nc");
    assert_eq!(buffer.selections(), before);
    buffer.redo();
    assert_eq!(buffer.text(), "a\r\n\r\nb\n\nc\n");
    assert_eq!(buffer.selections(), after);
}

#[test]
fn newline_in_last_unterminated_crlf_line_and_readonly_document() {
    let mut buffer_document = Buffer::new();
    let mut buffer_view = graphite_text::SelectionState::default();
    let mut buffer = buffer_document.edit(&mut buffer_view, graphite_text::ViewId(1));
    buffer.insert("é\r\nlast");
    buffer.insert_newline();
    assert_eq!(buffer.text(), "é\r\nlast\r\n");
    buffer.set_read_only(true);
    let revision = buffer.revision();
    buffer.insert_newline();
    assert_eq!(buffer.revision(), revision);
    assert_eq!(buffer.text(), "é\r\nlast\r\n");
}
#[test]
fn completion_applies_to_all_unicode_cursors_as_one_edit() {
    let mut buffer_document = Buffer::new();
    let mut buffer_view = graphite_text::SelectionState::default();
    let mut buffer = buffer_document.edit(&mut buffer_view, graphite_text::ViewId(1));
    buffer.insert("café café");
    buffer.set_selections(vec![
        Selection { anchor: 4, head: 4 },
        Selection { anchor: 9, head: 9 },
    ]);
    let before = buffer.selections();
    buffer.complete_word("crème");
    assert_eq!(buffer.text(), "crème crème");
    let after = buffer.selections();
    buffer.undo();
    assert_eq!(buffer.text(), "café café");
    assert_eq!(buffer.selections(), before);
    buffer.redo();
    assert_eq!(buffer.text(), "crème crème");
    assert_eq!(buffer.selections(), after);
}

#[test]
fn completion_merges_overlapping_prefixes_and_respects_readonly() {
    let mut buffer_document = Buffer::new();
    let mut buffer_view = graphite_text::SelectionState::default();
    let mut buffer = buffer_document.edit(&mut buffer_view, graphite_text::ViewId(1));
    buffer.insert("café");
    buffer.set_selections(vec![
        Selection { anchor: 2, head: 2 },
        Selection { anchor: 4, head: 4 },
    ]);
    buffer.complete_word("éclair");
    assert_eq!(buffer.text(), "éclair");
    buffer.set_read_only(true);
    let selection = buffer.selections();
    buffer.complete_word("ignored");
    assert_eq!(buffer.text(), "éclair");
    assert_eq!(buffer.selections(), selection);
}

#[test]
fn join_lines_joins_cursor_line_with_next_and_selected_blocks_as_one_undo_step() {
    let mut b_document = Buffer::new();
    let mut b_view = graphite_text::SelectionState::default();
    let mut b = b_document.edit(&mut b_view, graphite_text::ViewId(1));
    b.insert("one  \n   two\n  three\nfour");
    b.set_selection(0, 0);
    b.join_lines();
    assert_eq!(b.text(), "one two\n  three\nfour");
    b.undo();
    assert_eq!(b.text(), "one  \n   two\n  three\nfour");
    b.set_selection(0, 15);
    b.join_lines();
    assert_eq!(b.text(), "one two three\nfour");
    b.undo();
    assert_eq!(b.text(), "one  \n   two\n  three\nfour");
}

#[test]
fn derived_text_keeps_the_saved_baseline_and_drops_history() {
    let mut buffer = Buffer::from_text("n.ipynb", "one");
    buffer.set_derived_text("two");
    assert_eq!(buffer.text(), "two");
    assert!(buffer.is_dirty());
    assert!(!buffer.can_undo());
    let revision = buffer.revision();
    // The same text again changes nothing.
    buffer.set_derived_text("two");
    assert_eq!(buffer.revision(), revision);
    // Going back to the saved text makes the buffer clean again.
    buffer.set_derived_text("one");
    assert!(!buffer.is_dirty());
    assert!(buffer.revision() > revision);
    // A read-only buffer is updated too, and stays read-only.
    buffer.set_read_only(true);
    buffer.set_derived_text("three");
    assert_eq!(buffer.text(), "three");
    assert!(buffer.is_read_only());
    buffer.mark_saved_snapshot("three");
    assert!(!buffer.is_dirty());
}

#[test]
fn moving_reversing_and_duplicating_lines_that_end_in_a_lone_carriage_return_keeps_the_line_count()
{
    use graphite_text::{SelectionState, ViewId};
    // The rope ends a line at a lone `\r`, as at a tab typed between the two halves of a
    // `\r\n`. Moving such a line used to move its content without its break, so the document
    // lost a line and putting the cursors back read past the last line.
    for text in ["one\r\ttwo\nthree", "one\rtwo\r\nthree\r", "a\u{2028}b\nc"] {
        let mut document = Buffer::from_text("unused.txt", text);
        let lines = document.len_lines();
        let mut view = SelectionState::default();
        let mut editor = document.edit(&mut view, ViewId(1));
        editor.set_selections(vec![
            Selection { anchor: 0, head: 0 },
            Selection { anchor: 5, head: 5 },
        ]);
        editor.move_line(1);
        assert_eq!(
            editor.len_lines(),
            lines,
            "moving the lines of {text:?} down"
        );
        editor.move_line(-1);
        assert_eq!(editor.len_lines(), lines, "moving the lines of {text:?} up");

        editor.set_selection(0, 0);
        let before = editor.text();
        editor.reverse_lines();
        assert_eq!(editor.len_lines(), lines, "reversing the lines of {text:?}");
        editor.reverse_lines();
        assert_eq!(
            editor.text(),
            before,
            "reversing the lines of {before:?} twice"
        );

        editor.set_selection(0, 0);
        editor.duplicate_line(true);
        assert_eq!(
            editor.len_lines(),
            lines + 1,
            "duplicating the first line of {text:?}"
        );
        let len = editor.len_chars();
        for selection in editor.selections() {
            assert!(selection.anchor <= len && selection.head <= len);
        }
    }
}

#[test]
fn end_stops_before_a_lone_carriage_return() {
    use graphite_text::{SelectionState, ViewId};
    for (text, end) in [
        ("ab\rcd", 2),
        ("ab\u{2028}cd", 2),
        ("ab\r\ncd", 2),
        ("ab\ncd", 2),
    ] {
        let mut document = Buffer::from_text("unused.txt", text);
        let mut view = SelectionState::default();
        let mut editor = document.edit(&mut view, ViewId(1));
        editor.move_end();
        assert_eq!(
            editor.cursor().char_idx,
            end,
            "End on the first line of {text:?}"
        );
    }
}
