//! The update button of the title bar: what it says and what a click on it does.

use super::*;

impl App {
    pub(crate) fn titlebar_update_button(&self) -> Option<TitlebarUpdateButton> {
        use crate::app::updates::state::UpdateStatus;
        match &self.updates.status {
            UpdateStatus::Available(release) => Some(TitlebarUpdateButton {
                label: self.tf("titlebar.update.available", &[("tag", &release.tag_name)]),
                tooltip: self.tf(
                    "titlebar.update.tip_available",
                    &[("tag", &release.tag_name)],
                ),
                bg_hex: 0x007acc,
                hover_hex: 0x1a8ad4,
                action: TitlebarUpdateAction::Download,
            }),
            UpdateStatus::Downloading { .. } => Some(TitlebarUpdateButton {
                label: self.t("titlebar.update.downloading").to_owned(),
                tooltip: self.t("titlebar.update.downloading").to_owned(),
                bg_hex: 0x3a3d41,
                hover_hex: 0x3a3d41,
                action: TitlebarUpdateAction::None,
            }),
            UpdateStatus::ReadyToRestart { release, .. } => Some(TitlebarUpdateButton {
                label: self.tf("titlebar.update.restart", &[("tag", &release.tag_name)]),
                tooltip: self.tf("titlebar.update.tip_restart", &[("tag", &release.tag_name)]),
                bg_hex: 0x2f855a,
                hover_hex: 0x38a169,
                action: TitlebarUpdateAction::Restart,
            }),
            _ => None,
        }
    }

    pub(crate) fn click_titlebar_update_button(&mut self) {
        let Some(button) = self.titlebar_update_button() else {
            return;
        };
        match button.action {
            TitlebarUpdateAction::Download => self.download_update(),
            TitlebarUpdateAction::Restart => self.restart_to_update(),
            TitlebarUpdateAction::None => {}
        }
    }
}
