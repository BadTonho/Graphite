//! Buttons drawn by hand, such as the title bar's window controls and the status bar's items,
//! made into buttons for keyboard and screen reader users too.

use super::look::palette;
use std::rc::Rc;
use vitral::core::Outline;
use vitral::prelude::Element;
use vitral::view::{Interaction, IntoText, Key, NamedKey, Propagation, Role, Semantics};

/// Makes `element` a button: assistive technologies read it as a button named `label`, Tab
/// stops at it, Enter or Space press it as a click does, and a ring shows while the keyboard
/// focuses it. `press` runs on a click and on those keys. A click leaves the focus where it
/// was, so the editor keeps the keys, as with the buttons of a toolbar.
pub(crate) fn pressable(
    element: Element,
    label: impl IntoText,
    press: impl Fn() + 'static,
) -> Element {
    let interaction = Interaction::new();
    let press = Rc::new(press);
    let key_press = Rc::clone(&press);
    element
        .interaction(interaction)
        .focusable()
        .focus_on_click(false)
        .semantics(Semantics::new(Role::Button).label(label))
        .outline(move || {
            interaction
                .is_focus_visible()
                .then(|| Outline::new(1.0, -1.0, palette::accent()))
        })
        .on_click(move |_| press())
        .on_key_down(move |event| match event.key {
            Key::Named(NamedKey::Enter | NamedKey::Space) => {
                key_press();
                Propagation::Stop
            }
            _ => Propagation::Continue,
        })
}

/// [`pressable`] as a method, for the end of a chain of styles.
pub(crate) trait Pressable {
    fn pressable(self, label: impl IntoText, press: impl Fn() + 'static) -> Element;
}

impl Pressable for Element {
    fn pressable(self, label: impl IntoText, press: impl Fn() + 'static) -> Element {
        pressable(self, label, press)
    }
}
