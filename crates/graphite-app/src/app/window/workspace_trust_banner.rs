//! Top-of-window Workspace Trust banner with two prominent action buttons.

use super::*;

/// Left edge, top edge and width of the banner, in physical pixels.
fn banner_bounds(window_width: f32, top_offset: f32) -> (f32, f32, f32) {
    let margin = 16.0;
    let width = (window_width - margin * 2.0).clamp(280.0, 660.0);
    let x = ((window_width - width) * 0.5).max(8.0);
    (x, top_offset + 8.0, width)
}

/// The Workspace Trust banner, as the native chrome shows it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TrustBannerView {
    pub title: String,
    pub subtitle: String,
    pub trust_label: String,
    pub restrict_label: String,
    /// Left edge of the banner in the workbench area, in logical pixels.
    pub x: f32,
    /// Top edge of the banner in the workbench area, in logical pixels.
    pub y: f32,
    /// Width of the banner, in logical pixels.
    pub width: f32,
}

/// A button of the Workspace Trust banner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TrustBannerAction {
    Trust,
    Restrict,
}

impl App {
    /// The Workspace Trust banner while it is shown, for the native chrome.
    pub(crate) fn trust_banner_view(&self) -> Option<TrustBannerView> {
        if !self.should_show_workspace_trust_banner() {
            return None;
        }
        let (window_width, _, _, _) = self.viewport_geometry()?;
        let scale = self.sidebar_scale_factor.max(0.5);
        let (x, y, width) = banner_bounds(window_width, self.top_menu_height());
        Some(TrustBannerView {
            title: self.t("workspace_trust.banner.title").to_owned(),
            subtitle: self.t("workspace_trust.banner.subtitle").to_owned(),
            trust_label: self.t("workspace_trust.banner.trust").to_owned(),
            restrict_label: self.t("workspace_trust.banner.restrict").to_owned(),
            x: x / scale,
            y: y / scale,
            width: width / scale,
        })
    }

    /// Answers the Workspace Trust banner.
    pub(crate) fn trust_banner_activate(&mut self, action: TrustBannerAction) {
        match action {
            TrustBannerAction::Trust => {
                self.run_ui_command("graphite.security.trustWorkspace");
                self.activate_secondary_plugin();
            }
            TrustBannerAction::Restrict => {
                self.workspace_trust_dismissed_root = Some(self.tree.root().to_path_buf());
            }
        }
    }

    pub(crate) fn should_show_workspace_trust_banner(&self) -> bool {
        !self.zen_mode
            && self.workspace_trust.is_some()
            && !self.vsix_workspace_trusted()
            && self.workspace_trust_dismissed_root.as_deref() != Some(self.tree.root())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn banner_shows_when_workspace_untrusted_and_hides_after_trust_or_restrict() {
        let temp = crate::test_support::TempDir::new();
        let mut app = App::new_with_options(temp.path().into(), None, true);
        app.workspace_trust =
            Some(crate::app::phase5::WorkspaceTrust::open(temp.path().join("trust.json")).unwrap());
        assert!(app.should_show_workspace_trust_banner());

        app.workspace_trust_dismissed_root = Some(app.tree.root().to_path_buf());
        assert!(!app.should_show_workspace_trust_banner());

        app.workspace_trust_dismissed_root = None;
        assert!(app.should_show_workspace_trust_banner());

        app.run_ui_command("graphite.security.trustWorkspace");
        assert!(!app.should_show_workspace_trust_banner());
    }
}
