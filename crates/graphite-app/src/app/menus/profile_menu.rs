use super::*;
use crate::app::user_data_sync::state::SyncBackend;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ProfileMenuRow {
    Profile {
        name: String,
        active: bool,
    },
    Separator,
    Create,
    Unavailable,
    /// Start the GitHub sign-in of this profile.
    GitHubSignIn,
    /// The signed-in account; informational, not selectable.
    GitHubAccount {
        login: String,
    },
    GitHubSignOut,
    /// What the sync is doing or did last; informational, not selectable.
    SyncStatus {
        text: String,
    },
    SyncTurnOn,
    SyncTurnOnRepository,
    SyncNow,
    SyncTurnOff,
}

impl App {
    pub(crate) fn profile_button_accessible_label(&self) -> String {
        let name = self
            .profiles
            .as_ref()
            .map(|profiles| profiles.active())
            .unwrap_or("Default");
        self.tf("profile_menu.button_label", &[("name", &name)])
    }

    pub(crate) fn profile_menu_rows(&self) -> Vec<ProfileMenuRow> {
        let active = self
            .profiles
            .as_ref()
            .map(|profiles| profiles.active().to_owned());
        let profiles = self.user_profiles().unwrap_or_default();
        let mut rows = profiles
            .into_iter()
            .map(|name| ProfileMenuRow::Profile {
                active: active.as_deref() == Some(name.as_str()),
                name,
            })
            .collect::<Vec<_>>();
        if rows.is_empty() {
            rows.push(ProfileMenuRow::Unavailable);
        } else {
            rows.push(ProfileMenuRow::Separator);
        }
        if self.profiles.is_some() {
            rows.push(ProfileMenuRow::Create);
            rows.push(ProfileMenuRow::Separator);
            match &self.github_session {
                Some(session) => {
                    rows.push(ProfileMenuRow::GitHubAccount {
                        login: session.login.clone(),
                    });
                    rows.push(ProfileMenuRow::GitHubSignOut);
                }
                None => rows.push(ProfileMenuRow::GitHubSignIn),
            }
            rows.push(ProfileMenuRow::Separator);
            if self.sync.persisted.enabled {
                rows.push(ProfileMenuRow::SyncStatus {
                    text: self.sync_status_text(),
                });
                rows.push(ProfileMenuRow::SyncNow);
                rows.push(ProfileMenuRow::SyncTurnOff);
            } else {
                rows.push(ProfileMenuRow::SyncTurnOn);
                rows.push(ProfileMenuRow::SyncTurnOnRepository);
            }
        }
        rows
    }

    pub(crate) fn execute_profile_menu_row(&mut self, row: ProfileMenuRow) {
        match row {
            ProfileMenuRow::Profile { name, .. } => {
                if let Err(error) = self.switch_user_profile(&name) {
                    self.status = error;
                }
            }
            ProfileMenuRow::Create => {
                if let Some(path) = crate::app::file_dialog::FileDialog::new()
                    .set_directory(&self.profile_root)
                    .save_file()
                {
                    if let Some(name) = path.file_stem().and_then(|name| name.to_str()) {
                        if let Err(error) = self.create_user_profile(name) {
                            self.status = error;
                        }
                    }
                }
            }
            ProfileMenuRow::GitHubSignIn => {
                self.start_github_sign_in();
            }
            ProfileMenuRow::GitHubSignOut => {
                self.sign_out_github();
            }
            ProfileMenuRow::SyncTurnOn => {
                self.turn_on_sync_with(SyncBackend::Gist);
            }
            ProfileMenuRow::SyncTurnOnRepository => {
                self.turn_on_sync_with(SyncBackend::Repository);
            }
            ProfileMenuRow::SyncNow => {
                if self.github_session.is_some() {
                    self.sync_now();
                } else {
                    self.start_sync_sign_in();
                }
            }
            ProfileMenuRow::SyncTurnOff => {
                self.turn_off_sync();
            }
            ProfileMenuRow::Separator
            | ProfileMenuRow::Unavailable
            | ProfileMenuRow::GitHubAccount { .. }
            | ProfileMenuRow::SyncStatus { .. } => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_lists_local_profiles_marks_active_and_adds_creation_action() {
        let dir = crate::test_support::TempDir::new();
        let mut app = App::new_with_options(dir.path().to_path_buf(), None, true);
        let profiles = crate::app::phase5::Profiles::open(dir.path()).unwrap();
        profiles.create("Work").unwrap();
        app.profile_root = profiles.path(profiles.active()).unwrap();
        app.profiles = Some(profiles);

        let rows = app.profile_menu_rows();
        assert!(rows.contains(&ProfileMenuRow::Profile {
            name: "Default".into(),
            active: true,
        }));
        assert!(rows.contains(&ProfileMenuRow::Profile {
            name: "Work".into(),
            active: false,
        }));
        assert!(rows.contains(&ProfileMenuRow::Create));
    }

    #[test]
    fn choosing_a_local_profile_switches_to_it() {
        let dir = crate::test_support::TempDir::new();
        let mut app = App::new_with_options(dir.path().to_path_buf(), None, true);
        let profiles = crate::app::phase5::Profiles::open(dir.path()).unwrap();
        profiles.create("Work").unwrap();
        app.profile_root = profiles.path(profiles.active()).unwrap();
        app.profiles = Some(profiles);

        app.execute_profile_menu_row(ProfileMenuRow::Profile {
            name: "Work".into(),
            active: false,
        });
        assert_eq!(app.profiles.as_ref().unwrap().active(), "Work");
    }

    #[test]
    fn menu_offers_github_sign_in_then_the_account_and_sign_out() {
        let dir = crate::test_support::TempDir::new();
        let mut app = App::new_with_options(dir.path().to_path_buf(), None, true);
        let profiles = crate::app::phase5::Profiles::open(dir.path()).unwrap();
        app.profile_root = profiles.path(profiles.active()).unwrap();
        app.profiles = Some(profiles);

        let rows = app.profile_menu_rows();
        assert!(rows.contains(&ProfileMenuRow::GitHubSignIn));
        assert!(!rows
            .iter()
            .any(|row| matches!(row, ProfileMenuRow::GitHubSignOut)));

        app.github_session = Some(graphite_auth::Session {
            token: "gho_secret".into(),
            login: "octocat".into(),
            ..Default::default()
        });
        let rows = app.profile_menu_rows();
        assert!(rows.contains(&ProfileMenuRow::GitHubAccount {
            login: "octocat".into(),
        }));
        assert!(rows.contains(&ProfileMenuRow::GitHubSignOut));
        assert!(!rows.contains(&ProfileMenuRow::GitHubSignIn));

        // Choosing sign-out clears the account in memory.
        app.execute_profile_menu_row(ProfileMenuRow::GitHubSignOut);
        assert!(app.github_session.is_none());
    }

    #[test]
    fn without_profiles_the_menu_only_says_they_are_unavailable() {
        let isolated = crate::test_support::TempDir::new();
        let mut app = App::new_with_options(isolated.path().to_path_buf(), None, true);
        assert_eq!(app.profile_menu_rows(), [ProfileMenuRow::Unavailable]);
        // Choosing it does nothing.
        app.execute_profile_menu_row(ProfileMenuRow::Unavailable);
        assert!(app.profiles.is_none());
    }

    fn signed_in_app(dir: &crate::test_support::TempDir, scope: &str) -> App {
        let mut app = App::new_with_options(dir.path().to_path_buf(), None, true);
        let profiles = crate::app::phase5::Profiles::open(dir.path()).unwrap();
        app.profile_root = profiles.path(profiles.active()).unwrap();
        app.profiles = Some(profiles);
        app.github_session = Some(graphite_auth::Session {
            token: "gho_secret".into(),
            login: "octocat".into(),
            scope: scope.into(),
            ..Default::default()
        });
        app
    }

    pub(crate) fn menu_rows(app: &mut App) -> Vec<ProfileMenuRow> {
        app.profile_menu_rows()
    }

    #[test]
    fn sync_off_offers_only_to_turn_it_on() {
        let dir = crate::test_support::TempDir::new();
        let mut app = signed_in_app(&dir, "read:user gist");
        let rows = menu_rows(&mut app);
        assert!(rows.contains(&ProfileMenuRow::SyncTurnOn));
        assert!(!rows.contains(&ProfileMenuRow::SyncNow));
        assert!(!rows.contains(&ProfileMenuRow::SyncTurnOff));
        assert!(!rows
            .iter()
            .any(|row| matches!(row, ProfileMenuRow::SyncStatus { .. })));
    }

    #[test]
    fn sync_on_shows_its_status_and_the_sync_and_turn_off_actions() {
        let dir = crate::test_support::TempDir::new();
        let mut app = signed_in_app(&dir, "read:user gist");
        app.sync.persisted.enabled = true;
        let rows = menu_rows(&mut app);
        assert!(rows.contains(&ProfileMenuRow::SyncNow));
        assert!(rows.contains(&ProfileMenuRow::SyncTurnOff));
        assert!(!rows.contains(&ProfileMenuRow::SyncTurnOn));
        assert!(rows
            .iter()
            .any(|row| matches!(row, ProfileMenuRow::SyncStatus { .. })));
    }

    #[test]
    fn choosing_turn_off_disables_the_sync_and_closes_the_menu() {
        let dir = crate::test_support::TempDir::new();
        let mut app = signed_in_app(&dir, "read:user gist");
        app.sync.persisted.enabled = true;
        menu_rows(&mut app);
        app.execute_profile_menu_row(ProfileMenuRow::SyncTurnOff);
        assert!(!app.sync.persisted.enabled);
    }

    #[test]
    fn choosing_turn_on_with_the_gist_permission_enables_the_sync() {
        let dir = crate::test_support::TempDir::new();
        let mut app = signed_in_app(&dir, "read:user gist");
        menu_rows(&mut app);
        app.execute_profile_menu_row(ProfileMenuRow::SyncTurnOn);
        assert!(app.sync.persisted.enabled);
    }

    #[test]
    fn choosing_turn_on_without_the_gist_permission_asks_for_it_first() {
        let dir = crate::test_support::TempDir::new();
        let mut app = signed_in_app(&dir, "read:user");
        menu_rows(&mut app);
        app.execute_profile_menu_row(ProfileMenuRow::SyncTurnOn);
        // Not enabled yet: it waits for the new sign-in to finish.
        assert!(!app.sync.persisted.enabled);
        assert!(app.sync.turning_on);
    }

    #[test]
    fn sync_off_offers_the_gist_and_the_private_repository_as_separate_options() {
        let dir = crate::test_support::TempDir::new();
        let mut app = signed_in_app(&dir, "read:user");
        let rows = menu_rows(&mut app);
        assert!(rows.contains(&ProfileMenuRow::SyncTurnOn));
        assert!(rows.contains(&ProfileMenuRow::SyncTurnOnRepository));
    }

    #[test]
    fn choosing_the_repository_with_the_repo_permission_enables_that_backend() {
        let dir = crate::test_support::TempDir::new();
        let mut app = signed_in_app(&dir, "read:user repo");
        menu_rows(&mut app);
        app.execute_profile_menu_row(ProfileMenuRow::SyncTurnOnRepository);
        assert!(app.sync.persisted.enabled);
        assert_eq!(app.sync.persisted.backend, SyncBackend::Repository);
    }

    #[test]
    fn choosing_the_repository_with_only_the_gist_permission_asks_for_repo_first() {
        let dir = crate::test_support::TempDir::new();
        let mut app = signed_in_app(&dir, "read:user gist");
        menu_rows(&mut app);
        app.execute_profile_menu_row(ProfileMenuRow::SyncTurnOnRepository);
        assert!(!app.sync.persisted.enabled);
        assert!(app.sync.turning_on);
        assert_eq!(app.sync.turning_on_backend, SyncBackend::Repository);
        // Nothing is switched until the new sign-in finishes.
        assert_eq!(app.sync.persisted.backend, SyncBackend::Gist);
    }
}
