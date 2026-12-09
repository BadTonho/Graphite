//! Native elements over what Graphite's engines draw on the workbench surface: editor tabs,
//! the buttons of the diff view, merge conflicts, multi-file diff files, and the text of the
//! terminals. The engines keep drawing them and keep the pointer, which passes through these
//! elements; the elements add the keyboard focus, a press with Enter or Space at the control's
//! point, and what screen readers announce.

use super::look::palette;
use super::{run_app_action, ChromeState};
use crate::app::vitral_host::{
    pointer_pressed, pointer_released, vitral_key_event_to_app, vitral_modifiers_to_winit,
};
use crate::app::window::surface_regions::{SurfaceRegion, SurfaceRole};
use std::cell::RefCell;
use std::rc::Rc;
use vitral::core::{Border, Color};
use vitral::layout::{Inset, Length};
use vitral::prelude::{
    container, dynamic, memo, Element, FocusHandle, GpuSurfaceHandle, MouseButton,
};
use vitral::view::{Interaction, Key, NamedKey, Propagation, Role, Semantics};

type App = Rc<RefCell<crate::App>>;

#[derive(Clone)]
struct Actions {
    app: App,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
    /// The control pressed from the keyboard, which keeps the focus when the regions are
    /// marked again after the press.
    pressed: Rc<RefCell<Option<String>>>,
}

impl Actions {
    fn run(&self, action: impl FnOnce(&mut crate::App)) {
        run_app_action(&self.app, &self.chrome, self.surface, action);
    }
}

/// What tells regions apart across markings.
fn key(region: &SurfaceRegion) -> String {
    format!(
        "{:?}|{}",
        std::mem::discriminant(&region.role),
        region.label
    )
}

/// `element` as a point at the workbench's corner, so the pointer reaches the surface
/// everywhere but over what it holds.
fn origin(element: Element) -> Element {
    element.width(Length::Px(0.0)).height(Length::Px(0.0))
}

fn place(element: Element, region: &SurfaceRegion) -> Element {
    element
        .absolute(Inset {
            top: Some(region.rect.y),
            left: Some(region.rect.x),
            right: None,
            bottom: None,
        })
        .width(Length::Px(region.rect.width))
        .height(Length::Px(region.rect.height))
}

fn control(region: &SurfaceRegion, actions: &Actions) -> Element {
    let semantics = match region.role {
        SurfaceRole::Button => Semantics::new(Role::Button),
        SurfaceRole::Tab { selected } => Semantics::new(Role::Tab).selected(selected),
        SurfaceRole::Row { selected } => Semantics::new(Role::TreeItem).selected(selected),
        SurfaceRole::Heading { expanded } => Semantics::new(Role::TreeItem).expanded(expanded),
        SurfaceRole::Content { .. } => Semantics::new(Role::Document),
    };
    let interaction = Interaction::new();
    let focus = FocusHandle::new();
    let id = key(region);
    if actions.pressed.borrow().as_deref() == Some(id.as_str()) {
        actions.pressed.borrow_mut().take();
        focus.focus();
    }
    let point = region.point;
    let actions = actions.clone();
    place(container(vitral::view::empty()), region)
        .focus(focus)
        .interaction(interaction)
        .semantics(semantics.label(region.label.clone()))
        .border(move || {
            if interaction.is_focus_visible() {
                Border::new(1.0, palette::accent())
            } else {
                Border::new(1.0, Color::TRANSPARENT)
            }
        })
        // The engine under the element takes the pointer, as it does without it.
        .pointer_transparent()
        .on_key_down(move |event| match &event.key {
            Key::Named(NamedKey::Enter | NamedKey::Space) if !event.modifiers.shift => {
                *actions.pressed.borrow_mut() = Some(id.clone());
                actions.run(|app| {
                    pointer_pressed(app, point, Some(MouseButton::Left));
                    pointer_released(app, point, Some(MouseButton::Left));
                });
                Propagation::Stop
            }
            Key::Named(NamedKey::Tab) => Propagation::Continue,
            // Other keys reach Graphite, as over the surface itself.
            _ => {
                actions.run(|app| {
                    app.modifiers = vitral_modifiers_to_winit(event.modifiers);
                    app.refresh_command_context();
                    app.handle_app_key_press(&vitral_key_event_to_app(event));
                });
                Propagation::Stop
            }
        })
}

/// Text the engine shows, such as a terminal, for screen readers.
fn content(region: &SurfaceRegion, text: &str) -> Element {
    place(container(vitral::view::empty()), region)
        .semantics(
            Semantics::new(Role::Document)
                .label(region.label.clone())
                .value(text.to_owned()),
        )
        .pointer_transparent()
}

/// The marked areas of the workbench surface.
pub(crate) fn build_surface_regions(
    app: App,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
) -> Element {
    let actions = Actions {
        app,
        chrome: chrome.clone(),
        surface,
        pressed: Rc::new(RefCell::new(None)),
    };
    let regions = chrome.surface_regions;
    // Controls are marked again only when they change, not when a terminal prints.
    let controls = memo(move || {
        regions.with(|regions| {
            regions
                .iter()
                .filter(|region| !matches!(region.role, SurfaceRole::Content { .. }))
                .cloned()
                .collect::<Vec<_>>()
        })
    });
    let contents = memo(move || {
        regions.with(|regions| {
            regions
                .iter()
                .filter(|region| matches!(region.role, SurfaceRole::Content { .. }))
                .cloned()
                .collect::<Vec<_>>()
        })
    });
    let controls_layer = dynamic(move || {
        let controls = controls.get();
        vitral::reactive::untrack(|| {
            origin(container(
                controls
                    .iter()
                    .map(|region| control(region, &actions))
                    .collect::<Vec<_>>(),
            ))
        })
    });
    let contents_layer = dynamic(move || {
        let contents = contents.get();
        vitral::reactive::untrack(|| {
            origin(container(
                contents
                    .iter()
                    .filter_map(|region| match &region.role {
                        SurfaceRole::Content { text } => Some(content(region, text)),
                        _ => None,
                    })
                    .collect::<Vec<_>>(),
            ))
        })
    });
    origin(container((origin(contents_layer), origin(controls_layer)))).absolute(Inset {
        top: Some(0.0),
        left: Some(0.0),
        right: None,
        bottom: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use vitral_testing::TestHarness;

    #[test]
    fn an_editor_tab_is_reached_with_the_keyboard_and_enter_selects_it() {
        let dir = crate::test_support::TempDir::new();
        let mut app = crate::App::new_with_options(dir.path().to_path_buf(), None, true);
        app.vitral_chrome_active = true;
        app.sidebar_scale_factor = 1.0;
        app.viewport_metrics = Some((1000.0, 700.0, 20.0, 9.0));
        let first = dir.path().join("first.rs");
        for name in ["first.rs", "second.rs"] {
            let path = dir.path().join(name);
            std::fs::write(&path, "text\n").unwrap();
            app.open_file(path);
        }
        let app = Rc::new(RefCell::new(app));
        let chrome = ChromeState::new();
        chrome.sync_from_app(&app.borrow());
        let (view_app, view_chrome) = (Rc::clone(&app), chrome.clone());
        let mut ui = TestHarness::new(1000.0, 700.0, move || {
            vitral::prelude::provide_look(super::super::look::graphite_look());
            container((
                container(vitral::view::empty())
                    .focus(FocusHandle::new())
                    .width(Length::Percent(1.0))
                    .height(Length::Percent(1.0)),
                build_surface_regions(view_app, view_chrome, GpuSurfaceHandle::new()),
            ))
            .width(Length::Percent(1.0))
            .height(Length::Percent(1.0))
        });
        ui.focus_role(Role::Tab, "first.rs");
        ui.press("Enter");
        let active = {
            let app = app.borrow();
            app.documents[app.active_document()]
                .buffer
                .path()
                .map(|p| p.to_path_buf())
        };
        assert_eq!(active, Some(first), "Enter pressed the tab");
        let tab = ui.get_by_role(Role::Tab, "first.rs");
        assert!(
            tab.focused,
            "the tab keeps the focus after it is marked again"
        );
    }
}
