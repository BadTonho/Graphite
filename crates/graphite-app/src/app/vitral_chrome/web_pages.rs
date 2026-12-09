//! The web pages open over the workbench: extension views, custom editors, previews and README
//! details. Each page is a webview element placed over the rectangle its owner gives it, keyed
//! by the page so that moving, resizing or hiding it keeps the page loaded. A popup drawn over
//! a page hides it while it is there.

use super::ChromeState;
use crate::app::menus::menu_bar::ChromeRect;
use crate::tooling::webview_shell::{self, ShellPageView};
use vitral::layout::{Inset, Length};
use vitral::prelude::{empty, for_each, memo, Element, Signal, View};
use vitral::webview::webview;

fn page_element(pages: Signal<Vec<ShellPageView>>, id: u64) -> Element {
    let Some(page) = webview_shell::page(id) else {
        return empty().into_element();
    };
    let place = memo(move || {
        pages.with(|pages| {
            pages
                .iter()
                .find(|page| page.id == id)
                .map_or_else(ChromeRect::default, ShellPageView::placed)
        })
    });
    webview(&page)
        .absolute(move || {
            let rect = place.get();
            Inset {
                top: Some(rect.y),
                left: Some(rect.x),
                right: None,
                bottom: None,
            }
        })
        .width(move || Length::Px(place.get().width))
        .height(move || Length::Px(place.get().height))
        // The page takes its own input; the element only says where the page goes.
        .pointer_transparent()
}

/// The pages, each placed over the workbench surface.
pub(crate) fn build_web_pages(chrome: ChromeState) -> Element {
    let pages = chrome.web_pages;
    for_each(
        move || pages.get(),
        |page| page.id,
        move |page| page_element(pages, page.id),
    )
    // A point at the workbench's corner, so the pointer reaches the surface around the pages.
    .width(Length::Px(0.0))
    .height(Length::Px(0.0))
    .absolute(Inset {
        top: Some(0.0),
        left: Some(0.0),
        right: None,
        bottom: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tooling::webview_shell::ShellPage;
    use vitral::prelude::container;
    use vitral::webview::{WebView, WebViewError};
    use vitral_testing::TestHarness;

    fn rect(x: f32, width: f32) -> ChromeRect {
        ChromeRect {
            x,
            y: 20.0,
            width,
            height: 200.0,
        }
    }

    #[test]
    fn a_page_keeps_its_element_while_it_moves_and_hides() {
        let page = WebView::html("<p>page</p>");
        let opened = ShellPage::open(page.clone(), rect(10.0, 300.0));
        let chrome = ChromeState::new();
        chrome.web_pages.set(webview_shell::pages());
        let view_chrome = chrome.clone();
        let mut ui = TestHarness::new(800.0, 600.0, move || {
            container(build_web_pages(view_chrome))
                .width(Length::Percent(1.0))
                .height(Length::Percent(1.0))
        });
        let area = |ui: &mut TestHarness| ui.scene().native_areas().to_vec();
        let placed = area(&mut ui);
        assert_eq!(placed.len(), 1);
        assert_eq!(placed[0].rect.origin.x, 10.0);
        assert_eq!(placed[0].rect.size.width, 300.0);

        opened.set_rect(rect(40.0, 320.0));
        chrome.web_pages.set(webview_shell::pages());
        let moved = area(&mut ui);
        assert_eq!(
            moved[0].id, placed[0].id,
            "the same element follows the page"
        );
        assert_eq!(moved[0].rect.origin.x, 40.0);
        assert_eq!(moved[0].rect.size.width, 320.0);

        opened.set_visible(false);
        chrome.web_pages.set(webview_shell::pages());
        let hidden = area(&mut ui);
        assert!(hidden
            .iter()
            .all(|area| area.id != placed[0].id || area.visible.size.width == 0.0));

        drop(opened);
        chrome.web_pages.set(webview_shell::pages());
        assert!(area(&mut ui).is_empty(), "a closed page leaves the shell");
        // Without the shell's webview extension, the page says why it is not shown.
        assert_eq!(page.error(), Some(WebViewError::Unavailable));
    }
}
