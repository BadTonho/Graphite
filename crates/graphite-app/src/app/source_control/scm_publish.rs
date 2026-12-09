//! Modal dialog for publishing a local Git repository to GitHub (Public or Private).

use super::*;
use winit::keyboard::{Key, NamedKey};

/// A rectangle as `(x, y, width, height)`.

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ScmPublishModal {
    pub repo_name: String,
    pub branch: String,
}

impl App {
    pub(crate) fn open_publish_repo_modal(&mut self) {
        let has_repo_scope = self
            .github_session
            .as_ref()
            .is_some_and(|s| s.scope.split_whitespace().any(|scope| scope == "repo"));
        if !has_repo_scope {
            self.status = self.t("scm.publish.sign_in_required").into();
            self.start_github_sign_in_with_scope("repo");
            return;
        }
        let repo_name = self.tree.root_name();
        let branch = self
            .scm
            .snapshot
            .branch
            .clone()
            .unwrap_or_else(|| "main".into());
        self.scm.publish_modal = Some(ScmPublishModal { repo_name, branch });
    }

    pub(crate) fn start_publish_repo(&mut self, is_private: bool) {
        let Some(modal) = self.scm.publish_modal.take() else {
            return;
        };
        let Some(session) = self.github_session.clone() else {
            self.status = self.t("scm.publish.sign_in_required").into();
            self.start_github_sign_in_with_scope("repo");
            return;
        };
        let Some(proxy) = self.event_proxy.clone() else {
            return;
        };
        let root = self.scm_workspace_root();
        let translator = self.translator;
        self.status = self.t("scm.publish.running").into();
        self.begin_scm_busy(super::scm_progress::ScmBusyKind::Publish);
        std::thread::Builder::new()
            .name("graphite-scm-publish".into())
            .spawn(move || {
                let outcome = crate::vcs::scm_remote::publish_github_repository(
                    &root,
                    &session.token,
                    &modal.repo_name,
                    &modal.branch,
                    is_private,
                );
                let message = match outcome {
                    Ok(url) => translator.format("scm.publish.done", &[("url", &url)]),
                    Err(error) => {
                        translator.format("scm.error.operation_failed", &[("error", &error)])
                    }
                };
                let snapshot = crate::scm::snapshot(&root);
                let _ = proxy.send_event(UserEvent::ScmOperationCompleted {
                    message,
                    snapshot: Some(snapshot),
                });
            })
            .ok();
    }

    pub(crate) fn handle_scm_publish_key(&mut self, key: &Key) -> bool {
        if self.scm.publish_modal.is_none() {
            return false;
        }
        if matches!(key, Key::Named(NamedKey::Escape)) {
            self.scm.publish_modal = None;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;

    #[test]
    fn publish_modal_opens_when_signed_in_and_dismisses_on_escape() {
        let dir = TempDir::new();
        let mut app = App::new_with_options(dir.path().to_path_buf(), None, true);
        app.github_session = Some(graphite_auth::Session {
            token: "test-token".into(),
            login: "tester".into(),
            name: None,
            scope: "repo".into(),
        });
        app.scm.snapshot.branch = Some("master".into());

        app.open_publish_repo_modal();
        let modal = app.scm.publish_modal.as_ref().expect("modal opened");
        assert_eq!(modal.branch, "master");

        assert!(app.handle_scm_publish_key(&Key::Named(NamedKey::Escape)));
        assert!(app.scm.publish_modal.is_none());
    }
}
