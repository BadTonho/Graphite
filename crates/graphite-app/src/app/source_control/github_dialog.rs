//! Centered dialog with the GitHub sign-in code, so it is easy to read and to copy.

use super::*;
use winit::keyboard::{Key, NamedKey};

/// The code being confirmed on github.com.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct GitHubCodeDialog {
    pub(crate) user_code: String,
    pub(crate) verification_uri: String,
}

impl App {
    pub(crate) fn github_dialog_open(&self) -> bool {
        self.github_code_dialog.is_some()
    }

    /// Puts the code on the system clipboard and says so.
    pub(crate) fn copy_github_code(&mut self) {
        let Some(dialog) = self.github_code_dialog.clone() else {
            return;
        };
        let mut clipboard = super::clipboard::SystemClipboard;
        match super::clipboard::ClipboardAccess::set_text(&mut clipboard, &dialog.user_code) {
            Ok(()) => self.status = self.tf("github.dialog.copied", &[("code", &dialog.user_code)]),
            Err(()) => self.status = self.t("github.dialog.copy_failed").into(),
        }
    }

    pub(crate) fn close_github_dialog(&mut self) {
        self.github_code_dialog = None;
    }

    /// Keys while the dialog is open: Enter copies, Escape closes. Other keys are ignored.
    pub(crate) fn handle_github_dialog_key(&mut self, key: &Key) -> bool {
        if !self.github_dialog_open() {
            return false;
        }
        match key {
            Key::Named(NamedKey::Enter) => self.copy_github_code(),
            Key::Named(NamedKey::Escape) => self.close_github_dialog(),
            _ => {}
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enter_copies_the_code_and_escape_closes_the_dialog() {
        let dir = crate::test_support::TempDir::new();
        let mut app = App::new_with_options(dir.path().to_path_buf(), None, true);
        app.github_code_dialog = Some(GitHubCodeDialog {
            user_code: "DF22-2D91".into(),
            verification_uri: "https://github.com/login/device".into(),
        });
        assert!(app.handle_github_dialog_key(&Key::Named(NamedKey::Enter)));
        assert!(app.github_dialog_open());
        assert!(app.handle_github_dialog_key(&Key::Named(NamedKey::Escape)));
        assert!(!app.github_dialog_open());
        // Keys are not captured when no dialog is open.
        assert!(!app.handle_github_dialog_key(&Key::Named(NamedKey::Enter)));
    }
}
