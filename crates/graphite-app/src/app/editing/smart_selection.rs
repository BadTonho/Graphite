use super::*;
use graphite_text::Selection;
use std::ops::Range;

impl App {
    pub(crate) fn smart_select(&mut self, expand: bool) {
        let current = self.editor().selection().unwrap_or(Selection {
            anchor: self.editor().cursor().char_idx,
            head: self.editor().cursor().char_idx,
        });
        let guard = (
            self.command_document(),
            self.documents[self.command_document()].buffer.revision(),
            current,
        );
        if self
            .editor_groups
            .active_view()
            .smart_selection_guard
            .is_some_and(|expected| expected != guard)
        {
            self.editor_groups
                .active_view_mut()
                .smart_selection_history
                .clear();
            self.command_view_mut().smart_selection_guard = None;
        }
        if !expand {
            if let Some(selection) = self
                .editor_groups
                .active_view_mut()
                .smart_selection_history
                .pop()
            {
                self.editor_mut()
                    .set_selection(selection.anchor, selection.head);
                self.command_view_mut().smart_selection_guard =
                    Some((self.command_document(), guard.1, selection));
            }
            return;
        }
        // An extension's selection range provider answers asynchronously; its answer is applied
        // by `apply_smart_range` like the syntax-tree result below.
        if self.request_vsix_language(super::plugins::VsixLanguageFeature::SelectionRanges) {
            return;
        }
        // The syntax tree must be the one of the text as it is now.
        self.finish_document_highlights(self.command_document());
        let before = self.editor().selection().unwrap_or(Selection {
            anchor: self.editor().cursor().char_idx,
            head: self.editor().cursor().char_idx,
        });
        let start = before.anchor.min(before.head);
        let end = before.anchor.max(before.head);
        let document = self.command_document();
        let tab = &mut self.documents[document];
        let rope = tab.buffer.rope();
        let byte_start = rope.char_to_byte(start);
        let byte_end = rope.char_to_byte(end);
        let revision = tab.buffer.revision();
        let next = tab
            .syntax
            .snapshot()
            .filter(|(parsed, _)| *parsed == revision)
            .map(|(_, tree)| tree.selection_ranges(byte_start, byte_end))
            .unwrap_or_default()
            .into_iter()
            .map(|range| rope.byte_to_char(range.start)..rope.byte_to_char(range.end))
            .find(|range| range.start < start || range.end > end);
        if let Some(next) = next {
            self.apply_smart_range(before, next);
        }
    }

    /// Selects `next`, remembering `before` so shrinking can go back to it.
    pub(crate) fn apply_smart_range(&mut self, before: Selection, next: Range<usize>) {
        let revision = self.documents[self.command_document()].buffer.revision();
        self.editor_groups
            .active_view_mut()
            .smart_selection_history
            .push(before);
        self.editor_mut().set_selection(next.start, next.end);
        self.command_view_mut().smart_selection_guard = Some((
            self.command_document(),
            revision,
            Selection {
                anchor: next.start,
                head: next.end,
            },
        ));
    }
}
