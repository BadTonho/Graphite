//! The look of the chrome's bare text fields, with handlers on the text itself.
//!
//! Focus and blur reach only the element that takes the focus, which is the field's text, not
//! the frame around it. Keys reach the text first too, so handlers placed here see them before
//! any view the field sits in.

use std::cell::RefCell;
use vitral::layout::Align;
use vitral::prelude::{row, Element};
use vitral::view::{KeyEvent, Propagation};
use vitral::widgets::TextFieldParts;

type KeyHandler = Box<dyn FnMut(&KeyEvent) -> Propagation>;

/// What a field does when it takes or loses the focus, and with the keys typed in it.
#[derive(Default)]
pub(crate) struct FieldHandlers {
    focus: Option<Box<dyn FnMut()>>,
    blur: Option<Box<dyn FnMut()>>,
    key: Option<KeyHandler>,
}

impl FieldHandlers {
    pub(crate) fn on_focus(mut self, handler: impl FnMut() + 'static) -> Self {
        self.focus = Some(Box::new(handler));
        self
    }

    pub(crate) fn on_blur(mut self, handler: impl FnMut() + 'static) -> Self {
        self.blur = Some(Box::new(handler));
        self
    }

    /// Runs before the field edits its text; returning Stop keeps the key from it.
    pub(crate) fn on_key_down(
        mut self,
        handler: impl FnMut(&KeyEvent) -> Propagation + 'static,
    ) -> Self {
        self.key = Some(Box::new(handler));
        self
    }

    /// The text alone, filling its row, with the handlers on it.
    pub(crate) fn skin(self) -> impl Fn(TextFieldParts) -> Element {
        let handlers = RefCell::new(Some(self));
        move |parts: TextFieldParts| {
            let mut input = parts.input;
            if let Some(handlers) = handlers.borrow_mut().take() {
                if let Some(focus) = handlers.focus {
                    input = input.on_focus(focus);
                }
                if let Some(blur) = handlers.blur {
                    input = input.on_blur(blur);
                }
                if let Some(key) = handlers.key {
                    input = input.on_key_down(key);
                }
            }
            row(input.grow(1.0)).align_items(Align::Center).grow(1.0)
        }
    }
}
