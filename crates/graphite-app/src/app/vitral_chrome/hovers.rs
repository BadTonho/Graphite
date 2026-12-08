//! Hover boxes over the workbench: what the language server or the debugger says about the
//! symbol under the cursor, the labels of the Source Control buttons and the details of a
//! Graph commit. Boxes that only show something let the pointer through to the workbench.

use super::look::palette;
use super::{run_app_action, ChromeState};
use crate::app::source_control::scm_tooltips::{CommitCardView, ScmTipView};
use crate::app::vitral_theme_adapter::color_from_hex_u32;
use std::cell::RefCell;
use std::rc::Rc;
use vitral::core::{Border, Color, Edges};
use vitral::layout::{Align, Inset, Length};
use vitral::prelude::{
    button, column, container, dynamic, row, text, Element, GpuSurfaceHandle, View,
};
use vitral::view::{Role, Semantics};
use vitral::widgets::ButtonParts;

/// Graphite's link blue, and the lighter blue of a hovered link.
const LINK: u32 = 0x4ea1ff;
const LINK_HOVER: u32 = 0x7cc0ff;
const INSERTIONS: u32 = 0x73c991;
const DELETIONS: u32 = 0xf48771;

fn at(x: f32, y: f32) -> Inset {
    Inset {
        top: Some(y),
        left: Some(x),
        right: None,
        bottom: None,
    }
}

/// The hover of the language server or the debugger, under the cursor of the focused editor.
pub(crate) fn build_hover_popup(chrome: ChromeState) -> Element {
    let hover = chrome.hover_popup;
    dynamic(move || {
        let Some(view) = hover.get() else {
            return vitral::view::empty();
        };
        let lines: Vec<Element> = view
            .lines
            .iter()
            .map(|line| {
                text(line.clone())
                    .color(palette::text)
                    .height(Length::Px(view.line_height))
                    .into_element()
            })
            .collect();
        column(lines)
            .padding(Edges::symmetric(view.padding * 0.5, view.padding))
            .width(Length::Percent(1.0))
            .background(palette::sidebar)
            .semantics(Semantics::new(Role::Status).label(view.lines.join("\n")))
            .into_element()
    })
    .absolute(move || {
        hover.with(|view| {
            view.as_ref()
                .map_or_else(Inset::default, |view| at(view.x, view.y))
        })
    })
    .width(move || Length::Px(hover.with(|view| view.as_ref().map_or(0.0, |view| view.width))))
    .hidden(move || hover.with(Option::is_none))
    .pointer_transparent()
}

fn link_skin(parts: ButtonParts) -> Element {
    let state = parts.state;
    row(parts.content)
        .color(move || color_from_hex_u32(if state.is_hovered() { LINK_HOVER } else { LINK }))
        .border(move || {
            if state.get().focused {
                Border::new(1.0, palette::text())
            } else {
                Border::new(1.0, Color::TRANSPARENT)
            }
        })
}

fn divider() -> Element {
    container(())
        .height(Length::Px(1.0))
        .width(Length::Percent(1.0))
        .background(palette::border)
        .into_element()
}

fn commit_card(
    app: &Rc<RefCell<crate::App>>,
    chrome: &ChromeState,
    surface: GpuSurfaceHandle,
    card: &CommitCardView,
) -> Element {
    let badge = row(text(card.initials.clone()).color(Color::WHITE))
        .align_items(Align::Center)
        .justify(vitral::layout::Justify::Center)
        .size(Length::Px(20.0), Length::Px(20.0))
        .background(color_from_hex_u32(card.badge_color))
        .semantics_hidden();
    let header = row((
        badge,
        row((
            text(card.author.clone()).color(color_from_hex_u32(LINK)),
            text(card.when.clone()).color(palette::dim),
        )),
    ))
    .align_items(Align::Center)
    .gap(6.0);
    let mut parts = vec![header.into_element()];
    parts.extend(
        card.subject_lines
            .iter()
            .map(|line| text(line.clone()).color(palette::text).into_element()),
    );
    if card.files.is_some() || !card.refs.is_empty() {
        parts.push(divider());
        if let Some(files) = &card.files {
            let mut stats = vec![text(files.clone()).color(palette::text).into_element()];
            for (part, color) in [(&card.insertions, INSERTIONS), (&card.deletions, DELETIONS)] {
                if let Some(part) = part {
                    stats.push(text(", ").color(palette::dim).into_element());
                    stats.push(
                        text(part.clone())
                            .color(color_from_hex_u32(color))
                            .into_element(),
                    );
                }
            }
            parts.push(row(stats).wrap().into_element());
        }
        if !card.refs.is_empty() {
            let pills: Vec<Element> = card
                .refs
                .iter()
                .map(|(label, background, foreground)| {
                    let (background, foreground) = (*background, *foreground);
                    container(text(label.clone()).color(color_from_hex_u32(foreground)))
                        .padding(Edges::symmetric(1.0, 7.0))
                        .background(color_from_hex_u32(background))
                        .into_element()
                })
                .collect();
            parts.push(row(pills).wrap().gap(6.0).into_element());
        }
    }
    parts.push(divider());
    let copy = {
        let (app, chrome) = (Rc::clone(app), chrome.clone());
        button(text(card.copy_label.clone()))
            .skin(link_skin)
            .on_click(move || {
                run_app_action(&app, &chrome, surface, crate::App::copy_hovered_commit_sha);
            })
            .into_element()
    };
    let mut footer = vec![copy];
    if let Some(label) = &card.open_github_label {
        let (app, chrome) = (Rc::clone(app), chrome.clone());
        footer.push(text(" | ").color(palette::dim).into_element());
        footer.push(
            button(text(label.clone()))
                .skin(link_skin)
                .on_click(move || {
                    run_app_action(
                        &app,
                        &chrome,
                        surface,
                        crate::App::open_hovered_commit_on_github,
                    );
                })
                .into_element(),
        );
    }
    parts.push(row(footer).align_items(Align::Center).into_element());
    column(parts)
        .gap(5.0)
        .padding(Edges::symmetric(10.0, 12.0))
        .width(Length::Percent(1.0))
        .background(palette::sidebar)
        .border(|| Border::new(1.0, palette::border()))
        .semantics(Semantics::new(Role::Group).label(card.subject_lines.join(" ")))
        .into_element()
}

/// The label of a Source Control button under the pointer. It only shows something, so the
/// pointer passes through it.
pub(crate) fn build_scm_button_tip(chrome: ChromeState) -> Element {
    let tip = chrome.scm_tip;
    let label = move || {
        tip.with(|tip| match tip {
            Some(ScmTipView::Button { label, x, y }) => Some((label.clone(), *x, *y)),
            _ => None,
        })
    };
    dynamic(move || {
        let Some((label, _, _)) = label() else {
            return vitral::view::empty();
        };
        container(text(label.clone()).color(palette::text))
            .padding(Edges::symmetric(6.0, 10.0))
            .background(palette::sidebar)
            .border(|| Border::new(1.0, palette::dim()))
            .semantics(Semantics::new(Role::Status).label(label))
            .into_element()
    })
    .absolute(move || label().map_or_else(Inset::default, |(_, x, y)| at(x, y)))
    .hidden(move || label().is_none())
    .pointer_transparent()
}

/// The details of the Graph commit under the pointer, with links to copy its hash and open it
/// on GitHub.
pub(crate) fn build_scm_commit_card(
    app: Rc<RefCell<crate::App>>,
    chrome: ChromeState,
    surface: GpuSurfaceHandle,
) -> Element {
    let tip = chrome.scm_tip;
    let card = move || {
        tip.with(|tip| match tip {
            Some(ScmTipView::Commit(card)) => Some((card.x, card.y, card.width)),
            _ => None,
        })
    };
    dynamic(move || {
        let Some(ScmTipView::Commit(view)) = tip.get() else {
            return vitral::view::empty();
        };
        commit_card(&app, &chrome, surface, &view)
    })
    .absolute(move || card().map_or_else(Inset::default, |(x, y, _)| at(x, y)))
    .width(move || Length::Px(card().map_or(0.0, |(_, _, width)| width)))
    .hidden(move || card().is_none())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::source_control::scm_tooltips::{CardRect, CommitHoverCard};
    use crate::vcs::scm_graph::{GraphCommit, GraphRef, GraphRow};
    use std::cell::Cell;
    use vitral::prelude::Point;
    use vitral_testing::TestHarness;

    /// An app with an empty workspace, its chrome state, and a harness showing the hovers
    /// over an area standing in for the editor surface, which counts the presses it gets.
    fn harness() -> (
        crate::test_support::TempDir,
        Rc<RefCell<crate::App>>,
        ChromeState,
        TestHarness,
        Rc<Cell<u32>>,
    ) {
        let dir = crate::test_support::TempDir::new();
        let mut app = crate::App::new_with_options(dir.path().to_path_buf(), None, true);
        app.vitral_chrome_active = true;
        app.sidebar_scale_factor = 1.0;
        app.viewport_metrics = Some((1000.0, 700.0, 20.0, 9.0));
        let app = Rc::new(RefCell::new(app));
        let chrome = ChromeState::new();
        let presses = Rc::new(Cell::new(0));
        let (view_app, view_chrome, counted) =
            (Rc::clone(&app), chrome.clone(), Rc::clone(&presses));
        let ui = TestHarness::new(1000.0, 700.0, move || {
            vitral::prelude::provide_look(super::super::look::graphite_look());
            container((
                container(vitral::view::empty())
                    .on_pointer_down(move |_| counted.set(counted.get() + 1))
                    .width(Length::Percent(1.0))
                    .height(Length::Percent(1.0)),
                build_hover_popup(view_chrome.clone()),
                build_scm_button_tip(view_chrome.clone()),
                build_scm_commit_card(view_app, view_chrome, GpuSurfaceHandle::new()),
            ))
            .width(Length::Percent(1.0))
            .height(Length::Percent(1.0))
        });
        (dir, app, chrome, ui, presses)
    }

    fn sync(app: &Rc<RefCell<crate::App>>, chrome: &ChromeState) {
        chrome.sync_from_app(&app.borrow());
    }

    fn text_center(ui: &mut TestHarness, value: &str) -> Point {
        let info = ui
            .texts()
            .into_iter()
            .find(|info| info.text == value)
            .unwrap_or_else(|| panic!("{value:?} is shown"));
        Point::new(
            info.rect.origin.x + info.rect.size.width / 2.0,
            info.rect.origin.y + info.rect.size.height / 2.0,
        )
    }

    #[test]
    fn a_language_hover_shows_where_graphite_puts_it_and_lets_presses_through() {
        let (_dir, app, chrome, mut ui, presses) = harness();
        app.borrow_mut().hover_text = Some("fn main()\nThe entry point".into());
        sync(&app, &chrome);
        assert!(ui.has_text("fn main()"));
        assert!(ui.has_text("The entry point"));
        let expected = app.borrow().hover_popup_view().unwrap();
        let shown = text_center(&mut ui, "fn main()");
        assert!(shown.x > expected.x && shown.y > expected.y);

        ui.click(shown);
        assert_eq!(
            presses.get(),
            1,
            "the press reaches the editor under the hover"
        );

        app.borrow_mut().hover_text = None;
        sync(&app, &chrome);
        assert!(!ui.has_text("fn main()"));
    }

    #[test]
    fn a_button_label_follows_the_pointer_without_taking_presses() {
        let (_dir, _app, chrome, mut ui, presses) = harness();
        chrome.scm_tip.set(Some(ScmTipView::Button {
            label: "Commit".into(),
            x: 200.0,
            y: 120.0,
        }));
        let shown = text_center(&mut ui, "Commit");
        assert!(shown.x > 200.0 && shown.y > 120.0);
        ui.click(shown);
        assert_eq!(presses.get(), 1);
    }

    #[test]
    fn a_commit_card_shows_its_details_and_copies_the_hash() {
        let (_dir, app, chrome, mut ui, presses) = harness();
        {
            let mut app = app.borrow_mut();
            app.scm.visible = true;
            app.view_preferences.primary_sidebar_visible = true;
            app.scm.graph_rows = vec![GraphRow {
                commit: GraphCommit {
                    hash: "cdc385ed072c3ece00fad8ae978e4231a73d4d14".into(),
                    short_hash: "cdc385e".into(),
                    parents: Vec::new(),
                    subject: "feat: native hover cards".into(),
                    author: "Jane Doe".into(),
                    date: String::new(),
                    refs: vec![GraphRef::HeadBranch("main".into())],
                    is_head: true,
                },
                lane: 0,
                color_index: 0,
                max_lanes: 1,
                upper_edges: Vec::new(),
                lower_edges: Vec::new(),
            }];
            // The pointer rests on the card the Graph row opened.
            let rect = CardRect {
                x: 100.0,
                y: 100.0,
                width: 300.0,
                height: 120.0,
            };
            *app.scm.hover_card.borrow_mut() = Some(CommitHoverCard {
                commit_index: 0,
                hash: "cdc385ed072c3ece00fad8ae978e4231a73d4d14".into(),
                short_hash: "cdc385e".into(),
                github_url: None,
                bounds: rect,
                copy_sha_rect: rect,
                open_github_rect: None,
            });
            app.mouse = winit::dpi::PhysicalPosition::new(150.0, 150.0);
        }
        sync(&app, &chrome);
        assert!(ui.has_text("Jane Doe"));
        assert!(ui.has_text("JD"));
        assert!(ui.has_text("feat: native hover cards"));
        assert!(ui.has_text("main"));
        let copy = text_center(&mut ui, "cdc385e [copy]");
        ui.click(copy);
        assert_eq!(presses.get(), 0, "the card takes its own presses");
        assert!(app.borrow().status.contains("cdc385e"));
        assert!(
            !app.borrow_mut().handle_commit_hover_click(150.0, 150.0),
            "Graphite leaves the card to the native chrome"
        );

        app.borrow_mut().scm.graph_resize_dragging = true;
        sync(&app, &chrome);
        assert!(
            !ui.has_text("Jane Doe"),
            "resizing the Graph hides the card"
        );
        assert!(app.borrow().scm.hover_card.borrow().is_none());
    }

    /// Renders a language hover and a commit card to `GRAPHITE_SNAPSHOT_DIR`:
    /// `GRAPHITE_SNAPSHOT_DIR=<dir> cargo test -p graphite-app hover_snapshots -- --ignored`.
    #[test]
    #[ignore]
    fn hover_snapshots() {
        use crate::app::vitral_theme_adapter::{
            vitral_theme_choice, GraphiteThemePalette, GraphiteVitralThemeMode,
        };
        let Ok(out) = std::env::var("GRAPHITE_SNAPSHOT_DIR") else {
            return;
        };
        let (_dir, app, chrome, mut ui, _) = harness();
        ui.set_theme(vitral_theme_choice(
            GraphiteVitralThemeMode::Graphite,
            &GraphiteThemePalette::current(),
            &crate::visual_themes::active(),
            14.0,
            100,
        ));
        app.borrow_mut().hover_text = Some(
            "fn main()
The entry point of the program"
                .into(),
        );
        sync(&app, &chrome);
        chrome.scm_tip.set(Some(ScmTipView::Commit(CommitCardView {
            commit_index: 0,
            author: "Jane Doe".into(),
            initials: "JD".into(),
            badge_color: 0x6b46c1,
            when: ", 3 days ago".into(),
            subject_lines: vec!["feat: native hover cards for the Graph".into()],
            files: Some("4 files changed".into()),
            insertions: Some("120 insertions(+)".into()),
            deletions: Some("12 deletions(-)".into()),
            refs: vec![
                ("main".into(), 0x2b6cb0, 0xffffff),
                ("v0.2.0".into(), 0x7c5800, 0xffeb99),
            ],
            copy_label: "cdc385e [copy]".into(),
            open_github_label: Some("Open on GitHub".into()),
            x: 520.0,
            y: 300.0,
            width: 380.0,
        })));
        let image = ui.render_image(1.0).expect("a GPU to render with");
        image::save_buffer(
            std::path::Path::new(&out).join("hovers.png"),
            &image.pixels,
            image.width,
            image.height,
            image::ColorType::Rgba8,
        )
        .unwrap();
    }
}
