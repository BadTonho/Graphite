//! The notices Graphite shows over the workbench without stopping work: the error
//! notification in the bottom-right corner and the Workspace Trust banner at the top.

use super::dialog::button_skin;
use super::look::palette;
use super::{run_app_action, ChromeState};
use crate::app::error_notification::ErrorNoticeAction;
use crate::app::menus::workbench_dialog_view::ButtonStyle;
use crate::app::vitral_theme_adapter::color_from_hex_u32;
use crate::app::window::workspace_trust_banner::TrustBannerAction;
use std::cell::RefCell;
use std::rc::Rc;
use vitral::core::{Border, Color, Edges};
use vitral::layout::{Align, Inset, Justify, Length};
use vitral::prelude::{
    button, column, container, dynamic, row, text, Element, GpuSurfaceHandle, View,
};
use vitral::view::{Live, Role, Semantics};
use vitral::widgets::ButtonParts;

/// The quiet `x` that closes a notice.
fn close_skin(parts: ButtonParts) -> Element {
    let state = parts.state;
    row(parts.content)
        .align_items(Align::Center)
        .justify(Justify::Center)
        .size(Length::Px(20.0), Length::Px(20.0))
        .color(palette::dim)
        .background(move || {
            if state.is_hovered() {
                palette::hover()
            } else {
                Color::TRANSPARENT
            }
        })
        .border(move || {
            if state.get().focused {
                Border::new(1.0, palette::text())
            } else {
                Border::new(1.0, Color::TRANSPARENT)
            }
        })
}

fn notice_button<A: Copy + 'static>(
    app: &Rc<RefCell<crate::App>>,
    chrome: &ChromeState,
    surface: GpuSurfaceHandle,
    label: String,
    style: ButtonStyle,
    action: A,
    run: fn(&mut crate::App, A),
) -> Element {
    let (app, chrome) = (Rc::clone(app), chrome.clone());
    button(text(label))
        .skin(button_skin(style))
        .on_click(move || run_app_action(&app, &chrome, surface, |app| run(app, action)))
        .into_element()
}

/// The visible error notification, anchored to the bottom-right corner of the workbench.
pub(crate) fn build_error_notification(
    app: Rc<RefCell<crate::App>>,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
) -> Element {
    let notice = chrome.error_notice;
    dynamic(move || {
        let Some(view) = notice.get() else {
            return vitral::view::empty();
        };
        let activate = |app: &mut crate::App, action| app.error_notice_activate(action);
        let close = {
            let (app, chrome) = (Rc::clone(&app), chrome.clone());
            button(text("x"))
                .skin(close_skin)
                .accessible_label(view.close_label.clone())
                .on_click(move || {
                    run_app_action(&app, &chrome, surface, |app| {
                        app.error_notice_activate(ErrorNoticeAction::Close);
                    });
                })
        };
        let accent = color_from_hex_u32(view.accent);
        let body = column((
            row((text(view.badge.clone()).color(accent).grow(1.0), close))
                .align_items(Align::Center)
                .gap(8.0),
            column(
                view.lines
                    .iter()
                    .map(|line| text(line.clone()).color(palette::text).into_element())
                    .collect::<Vec<_>>(),
            ),
            row((
                notice_button(
                    &app,
                    &chrome,
                    surface,
                    view.view_full_label.clone(),
                    ButtonStyle::Secondary,
                    ErrorNoticeAction::ViewFull,
                    activate,
                )
                .grow(1.0),
                notice_button(
                    &app,
                    &chrome,
                    surface,
                    view.report_label.clone(),
                    ButtonStyle::Primary,
                    ErrorNoticeAction::Report,
                    activate,
                )
                .grow(1.0),
            ))
            .gap(8.0),
        ))
        .gap(8.0)
        .padding(Edges::new(8.0, 8.0, 10.0, 8.0))
        .grow(1.0);
        row((
            container(())
                .width(Length::Px(4.0))
                .align_self(Align::Stretch)
                .background(move || accent),
            body,
        ))
        .background(palette::sidebar)
        .border(|| Border::new(1.0, palette::border()))
        .semantics(
            Semantics::new(Role::Alert)
                .label(view.badge.clone())
                .live(Live::Assertive),
        )
        .into_element()
    })
    // The wrapper of the dynamic content is what sits over the workbench.
    .absolute(move || {
        notice.with(|view| {
            view.as_ref().map_or_else(Inset::default, |view| Inset {
                top: None,
                right: Some(view.right),
                bottom: Some(view.bottom),
                left: None,
            })
        })
    })
    .width(move || Length::Px(notice.with(|view| view.as_ref().map_or(0.0, |view| view.width))))
    .hidden(move || notice.with(Option::is_none))
}

/// The Workspace Trust banner, at the top of the workbench while the folder is not trusted.
pub(crate) fn build_trust_banner(
    app: Rc<RefCell<crate::App>>,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
) -> Element {
    let banner = chrome.trust_banner;
    dynamic(move || {
        let Some(view) = banner.get() else {
            return vitral::view::empty();
        };
        let activate = |app: &mut crate::App, action| app.trust_banner_activate(action);
        column((
            text(view.title.clone()).color(palette::text),
            text(view.subtitle.clone()).color(palette::dim),
            row((
                notice_button(
                    &app,
                    &chrome,
                    surface,
                    view.trust_label.clone(),
                    ButtonStyle::Primary,
                    TrustBannerAction::Trust,
                    activate,
                )
                .grow(1.0),
                notice_button(
                    &app,
                    &chrome,
                    surface,
                    view.restrict_label.clone(),
                    ButtonStyle::Secondary,
                    TrustBannerAction::Restrict,
                    activate,
                )
                .grow(1.0),
            ))
            .gap(12.0)
            .margin(Edges::new(6.0, 0.0, 0.0, 0.0)),
        ))
        .gap(4.0)
        .padding(Edges::all(16.0))
        .background(palette::sidebar)
        .border(|| Border::new(1.0, palette::accent()))
        .semantics(
            Semantics::new(Role::Status)
                .label(view.title.clone())
                .live(Live::Polite),
        )
        .into_element()
    })
    .absolute(move || {
        banner.with(|view| {
            view.as_ref().map_or_else(Inset::default, |view| Inset {
                top: Some(view.y),
                right: None,
                bottom: None,
                left: Some(view.x),
            })
        })
    })
    .width(move || Length::Px(banner.with(|view| view.as_ref().map_or(0.0, |view| view.width))))
    .hidden(move || banner.with(Option::is_none))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::error_log::{ErrorNotificationItem, ErrorSeverity};
    use vitral::prelude::{FocusHandle, Point};
    use vitral_testing::TestHarness;

    /// An app with an empty workspace, its chrome state, and a harness showing the notices
    /// over a focusable area standing in for the editor surface.
    fn harness() -> (
        crate::test_support::TempDir,
        Rc<RefCell<crate::App>>,
        ChromeState,
        TestHarness,
    ) {
        let dir = crate::test_support::TempDir::new();
        let mut app = crate::App::new_with_options(dir.path().to_path_buf(), None, true);
        app.vitral_chrome_active = true;
        app.sidebar_scale_factor = 1.0;
        app.viewport_metrics = Some((1000.0, 700.0, 20.0, 9.0));
        let app = Rc::new(RefCell::new(app));
        let chrome = ChromeState::new();
        let (view_app, view_chrome) = (Rc::clone(&app), chrome.clone());
        let ui = TestHarness::new(1000.0, 700.0, move || {
            vitral::prelude::provide_look(super::super::look::graphite_look());
            container((
                container(vitral::view::empty())
                    .focus(FocusHandle::new())
                    .width(Length::Percent(1.0))
                    .height(Length::Percent(1.0)),
                build_trust_banner(
                    Rc::clone(&view_app),
                    view_chrome.clone(),
                    GpuSurfaceHandle::new(),
                ),
                build_error_notification(view_app, view_chrome, GpuSurfaceHandle::new()),
            ))
            .width(Length::Percent(1.0))
            .height(Length::Percent(1.0))
        });
        (dir, app, chrome, ui)
    }

    fn sync(app: &Rc<RefCell<crate::App>>, chrome: &ChromeState) {
        chrome.sync_from_app(&app.borrow());
    }

    fn t(app: &Rc<RefCell<crate::App>>, key: &str) -> String {
        app.borrow().t(key).to_owned()
    }

    fn item(source: &str, message: &str) -> ErrorNotificationItem {
        ErrorNotificationItem {
            severity: ErrorSeverity::Medium,
            source: source.into(),
            message: message.into(),
            timestamp_unix_ms: 1_700_000_000_000,
            log_file: std::path::PathBuf::from("logs/errors/medium.jsonl"),
        }
    }

    fn untrusted(app: &Rc<RefCell<crate::App>>, dir: &crate::test_support::TempDir) {
        app.borrow_mut().workspace_trust =
            Some(crate::app::phase5::WorkspaceTrust::open(dir.path().join("trust.json")).unwrap());
    }

    #[test]
    fn an_error_shows_in_the_bottom_right_corner_and_its_buttons_advance_the_queue() {
        let (_dir, app, chrome, mut ui) = harness();
        {
            let mut app = app.borrow_mut();
            app.push_error_notification(item("lsp", "the language server stopped"));
            app.push_error_notification(item("git", "fetch failed"));
        }
        sync(&app, &chrome);
        assert!(ui.has_text("the language server stopped"));
        let card = ui.all_by_role(Role::Alert).remove(0);
        assert!(
            card.name.contains("lsp"),
            "named after its badge: {}",
            card.name
        );
        let bounds = card.bounds;
        assert!(bounds.origin.x + bounds.size.width <= 1000.0 - 15.0);
        assert!(bounds.origin.y + bounds.size.height <= 700.0 - 13.0);
        assert!(bounds.origin.x > 500.0 && bounds.origin.y > 400.0);

        let close = ui
            .all_by_role(Role::Button)
            .into_iter()
            .find(|node| node.name == t(&app, "error_notification.close"))
            .expect("the close button");
        ui.click(Point::new(
            close.bounds.origin.x + close.bounds.size.width / 2.0,
            close.bounds.origin.y + close.bounds.size.height / 2.0,
        ));
        assert!(ui.has_text("fetch failed"));
        assert!(!ui.has_text("the language server stopped"));

        ui.click_text(&t(&app, "error_notification.view_full"));
        assert!(app.borrow().error_notifications.active.is_none());
        assert!(app.borrow().editor().text().contains("fetch failed"));
        assert!(ui.all_by_role(Role::Alert).is_empty());
    }

    #[test]
    fn the_trust_banner_trusts_or_restricts_the_folder() {
        let (dir, app, chrome, mut ui) = harness();
        untrusted(&app, &dir);
        sync(&app, &chrome);
        let title = t(&app, "workspace_trust.banner.title");
        assert!(ui.has_text(&title));
        let banner = ui.all_by_role(Role::Status).remove(0);
        assert_eq!(banner.name, title);
        let middle = banner.bounds.origin.x + banner.bounds.size.width / 2.0;
        assert!((middle - 500.0).abs() < 2.0, "centered: {middle}");

        ui.click_text(&t(&app, "workspace_trust.banner.restrict"));
        assert!(!app.borrow().should_show_workspace_trust_banner());
        assert!(!ui.has_text(&title));

        app.borrow_mut().workspace_trust_dismissed_root = None;
        sync(&app, &chrome);
        ui.click_text(&t(&app, "workspace_trust.banner.trust"));
        assert!(app.borrow().vsix_workspace_trusted());
        assert!(!ui.has_text(&title));
    }

    #[test]
    fn graphite_leaves_clicks_on_its_notices_to_the_native_chrome() {
        let (dir, app, _chrome, _ui) = harness();
        untrusted(&app, &dir);
        let mut app = app.borrow_mut();
        app.push_error_notification(item("lsp", "stopped"));
        assert!(!app.click_workspace_trust_banner(500.0, 60.0));
        assert!(!app.error_notification_click(900.0, 600.0));
        assert!(app.error_notifications.active.is_some());
    }

    /// Renders the notices to `GRAPHITE_SNAPSHOT_DIR`: `GRAPHITE_SNAPSHOT_DIR=<dir> cargo
    /// test -p graphite-app notice_snapshots -- --ignored`.
    #[test]
    #[ignore]
    fn notice_snapshots() {
        use crate::app::vitral_theme_adapter::{
            vitral_theme_choice, GraphiteThemePalette, GraphiteVitralThemeMode,
        };
        let Ok(out) = std::env::var("GRAPHITE_SNAPSHOT_DIR") else {
            return;
        };
        let (dir, app, chrome, mut ui) = harness();
        ui.set_theme(vitral_theme_choice(
            GraphiteVitralThemeMode::Graphite,
            &GraphiteThemePalette::current(),
            &crate::visual_themes::active(),
            14.0,
            100,
        ));
        untrusted(&app, &dir);
        app.borrow_mut().push_error_notification(item(
            "lsp",
            "The language server for Rust stopped after three restarts in five minutes",
        ));
        sync(&app, &chrome);
        let image = ui.render_image(1.0).expect("a GPU to render with");
        image::save_buffer(
            std::path::Path::new(&out).join("notices.png"),
            &image.pixels,
            image.width,
            image.height,
            image::ColorType::Rgba8,
        )
        .unwrap();
    }
}
