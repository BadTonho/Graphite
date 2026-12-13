//! The chat as the native chrome shows it: Graphite's drawing of the chat panel, the inline chat
//! and the connection form, with their buttons marked for the keyboard and assistive technology,
//! and every place text is typed shown as a real text field.

use super::layout::Rect;
use super::*;
use crate::app::focus_regions::FocusRegion;
use crate::app::menus::menu_bar::ChromeRect;
use crate::app::navigation::explorer_view::RESIZE_GRIP;
use crate::app::window::paint::{DrawList, PaintedView};
use vitral::view::{Key, NamedKey};

/// The longest text a connection field takes.
const FIELD_LIMIT: usize = 4_096;

/// A place where chat text is typed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ChatField {
    /// The message composer of the chat panel.
    Composer,
    /// The prompt of the inline chat.
    Inline,
    /// A text row of the connection form, by its row.
    Connection(usize),
}

/// A text field of the chat. Sizes are logical pixels from the corner of its view.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ChatFieldView {
    pub field: ChatField,
    pub rect: ChromeRect,
    pub text: String,
    pub label: String,
    pub placeholder: String,
    /// Graphite gives this field the keyboard.
    pub focused: bool,
    pub read_only: bool,
    /// The text is a secret and shows masked.
    pub password: bool,
}

/// The chat panel, while it is open.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ChatPanelView {
    pub painted: PaintedView,
    pub composer: Option<ChatFieldView>,
}

/// The inline chat over the editor, while it is open.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct InlineChatView {
    pub painted: PaintedView,
    pub prompt: ChatFieldView,
}

/// The connection form, while it is open. It covers the workbench, as a modal dialog does.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ConnectionFormView {
    pub painted: PaintedView,
    pub fields: Vec<ChatFieldView>,
}

/// `rect` inside its border, from `origin`, in logical pixels.
pub(super) fn field_rect(rect: Rect, origin: (f32, f32), scale: f32) -> ChromeRect {
    ChromeRect::from_physical(
        (
            rect.x + 1.0 - origin.0,
            rect.y + 1.0 - origin.1,
            (rect.w - 2.0).max(0.0),
            (rect.h - 2.0).max(0.0),
        ),
        scale,
    )
}

/// `text` as a connection field keeps it: without control characters and not too long.
fn field_text(text: &str) -> String {
    text.chars()
        .filter(|ch| !ch.is_control())
        .take(FIELD_LIMIT)
        .collect()
}

impl App {
    fn chat_scale(&self) -> f32 {
        self.sidebar_scale_factor.max(0.5)
    }

    /// Whether the composer takes typing: a chat with a connection, or a new one.
    fn chat_composer_typable(&self) -> bool {
        self.chat.active_connection().is_some() || self.chat.active_session().turns.is_empty()
    }

    /// The chat panel for the native chrome, while it is open.
    pub(crate) fn chat_panel_view(&self) -> Option<ChatPanelView> {
        if !self.chat.visible || self.zen_mode && self.ai_mode.is_none() {
            return None;
        }
        let (width, height, lh, cw) = self.viewport_geometry()?;
        let scale = self.chat_scale();
        let layout = self.chat_panel_layout(width, height, lh);
        let bounds = layout.bounds;
        // In the side bar, the view leaves the edge the side bar is resized by to the workbench.
        let grip = if self.ai_mode.is_none() && self.chat.surface == ChatSurface::SideBar {
            RESIZE_GRIP
        } else {
            0.0
        };
        if bounds.w - grip <= 0.0 || bounds.h <= 0.0 {
            return None;
        }
        let origin = (bounds.x + grip, bounds.y);
        let mut list = DrawList::new(origin, (width, height), lh, cw);
        self.draw_chat_panel(&mut list, width, height, lh, cw);
        let composer = (layout.composer.y >= layout.connection.bottom()).then(|| {
            let read_only = !self.chat_composer_typable();
            ChatFieldView {
                field: ChatField::Composer,
                rect: field_rect(layout.prompt, origin, scale),
                text: self.chat.input.clone(),
                label: self.t("chat.composer").to_owned(),
                placeholder: self
                    .t(if read_only {
                        "chat.read_only"
                    } else {
                        "chat.compose_placeholder"
                    })
                    .to_owned(),
                focused: self.chat.focused && self.chat.composer_menu.is_none(),
                read_only,
                password: false,
            }
        });
        Some(ChatPanelView {
            painted: PaintedView {
                rect: ChromeRect::from_physical(
                    (origin.0, origin.1, bounds.w - grip, bounds.h),
                    scale,
                ),
                scale,
                list,
            },
            composer,
        })
    }

    /// The inline chat for the native chrome, while it is open.
    pub(crate) fn inline_chat_view(&self) -> Option<InlineChatView> {
        let inline = self
            .chat
            .inline_chat
            .as_ref()
            .filter(|_| self.ai_mode.is_none())?;
        let (width, height, lh, cw) = self.viewport_geometry()?;
        let scale = self.chat_scale();
        let layout = self.inline_chat_layout(width, height, lh, inline);
        let origin = (layout.x, layout.y);
        let mut list = DrawList::new(origin, (width, height), lh, cw);
        self.draw_inline_chat(&mut list, width, height, lh, cw, inline);
        // The prompt follows the title on the first line.
        let title = self.t("chat.inline.title");
        let field_x = layout.x + PAD + (title.chars().count() as f32 + 1.0) * cw;
        let field = Rect::new(
            field_x - 1.0,
            layout.y + PAD * 0.5 - 1.0,
            (layout.x + layout.width - PAD - field_x).max(0.0) + 2.0,
            lh + 2.0,
        );
        Some(InlineChatView {
            painted: PaintedView {
                rect: ChromeRect::from_physical(
                    (layout.x, layout.y, layout.width, layout.height),
                    scale,
                ),
                scale,
                list,
            },
            prompt: ChatFieldView {
                field: ChatField::Inline,
                rect: field_rect(field, origin, scale),
                text: inline.prompt.clone(),
                label: self.t("chat.inline.prompt").to_owned(),
                placeholder: self.t("chat.inline.prompt").to_owned(),
                focused: true,
                read_only: inline.running,
                password: false,
            },
        })
    }

    /// Takes the text typed in `field`.
    pub(crate) fn chat_field_set(&mut self, field: ChatField, text: &str) {
        match field {
            ChatField::Composer => {
                if self.chat_composer_typable() {
                    self.chat.input = text.to_owned();
                }
            }
            ChatField::Inline => {
                if let Some(inline) = self.chat.inline_chat.as_mut() {
                    inline.prompt = text.to_owned();
                }
            }
            ChatField::Connection(row) => {
                let Some(dialog) = self.chat.provider_dialog.as_mut() else {
                    return;
                };
                let compatible = dialog.draft.provider == super::connections::Provider::Compatible;
                let input = match row {
                    1 => &mut dialog.draft.name,
                    3 if compatible => &mut dialog.draft.base_url,
                    4 => &mut dialog.draft.model,
                    5 => &mut dialog.api_key,
                    _ => return,
                };
                *input = field_text(text);
                if dialog.field_error.is_some_and(|(error, _)| error == row) {
                    dialog.field_error = None;
                }
            }
        }
    }

    /// `field` takes the keyboard.
    pub(crate) fn chat_field_focused(&mut self, field: ChatField) {
        match field {
            ChatField::Composer => self.focus_region(FocusRegion::Chat),
            ChatField::Inline => {}
            ChatField::Connection(row) => {
                if let Some(dialog) = self.chat.provider_dialog.as_mut() {
                    dialog.focus_field = row;
                }
            }
        }
    }

    /// `field` loses the keyboard.
    pub(crate) fn chat_field_blurred(&mut self, field: ChatField) {
        if field == ChatField::Composer && self.ai_mode.is_none() {
            self.chat.focused = false;
        }
    }

    /// Whether a key typed in `field` is Graphite's rather than the field's.
    pub(crate) fn chat_field_forwards(&self, field: ChatField, key: &Key) -> bool {
        let Key::Named(named) = key else {
            // While a composer menu is open, Graphite takes every key, as it does without
            // the field.
            return field == ChatField::Composer && self.chat.composer_menu.is_some();
        };
        match field {
            ChatField::Composer => {
                self.chat.composer_menu.is_some()
                    || matches!(
                        named,
                        NamedKey::Enter
                            | NamedKey::Escape
                            | NamedKey::PageUp
                            | NamedKey::PageDown
                            | NamedKey::ArrowUp
                            | NamedKey::ArrowDown
                            | NamedKey::F(4)
                            | NamedKey::F(6)
                    )
            }
            ChatField::Inline => matches!(named, NamedKey::Enter | NamedKey::Escape),
            ChatField::Connection(_) => matches!(
                named,
                NamedKey::Enter | NamedKey::Escape | NamedKey::F(2) | NamedKey::F(3)
            ),
        }
    }

    /// Whether `field` still has the keyboard in Graphite.
    pub(crate) fn chat_field_active(&self, field: ChatField) -> bool {
        match field {
            ChatField::Composer => self.chat.visible && self.chat.focused,
            ChatField::Inline => self.chat.inline_chat.is_some(),
            ChatField::Connection(row) => {
                self.chat.provider_dialog.as_ref().is_some_and(|dialog| {
                    dialog.picker.is_none()
                        && dialog.confirmation.is_none()
                        && dialog.focus_field == row
                })
            }
        }
    }

    /// The connection form's current row, model and key; for tests.
    #[cfg(test)]
    pub(crate) fn connection_form_state(&self) -> Option<(usize, String, String)> {
        self.chat.provider_dialog.as_ref().map(|dialog| {
            (
                dialog.focus_field,
                dialog.draft.model.clone(),
                dialog.api_key.clone(),
            )
        })
    }
}
