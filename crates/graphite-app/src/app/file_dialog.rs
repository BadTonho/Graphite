//! The system's file dialogs, to open, save or pick a folder.
//!
//! In tests no dialog opens: each request is recorded on the thread that made it and answered
//! with nothing, as if the person cancelled it, so a test never waits for someone to answer.
//! [`take_requests`] tells a test which dialogs were asked for.

use std::path::{Path, PathBuf};

/// What a dialog is for.
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum DialogKind {
    #[default]
    OpenFile,
    OpenFolder,
    Save,
}

/// A dialog that was asked for: its kind and how it was set up.
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct DialogRequest {
    pub kind: DialogKind,
    pub title: Option<String>,
    pub directory: Option<PathBuf>,
    pub file_name: Option<String>,
    /// Each filter's name and extensions.
    pub filters: Vec<(String, Vec<String>)>,
}

/// A file dialog, set up with the `set_` and `add_` methods and shown by `pick_file`,
/// `pick_folder` or `save_file`, which wait for the answer.
#[derive(Clone, Debug, Default)]
pub(crate) struct FileDialog {
    #[cfg(not(test))]
    inner: rfd::FileDialog,
    request: DialogRequest,
}

impl FileDialog {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn set_title(mut self, title: impl Into<String>) -> Self {
        let title = title.into();
        #[cfg(not(test))]
        {
            self.inner = self.inner.set_title(title.clone());
        }
        self.request.title = Some(title);
        self
    }

    pub(crate) fn set_directory(mut self, directory: impl AsRef<Path>) -> Self {
        let directory = directory.as_ref();
        #[cfg(not(test))]
        {
            self.inner = self.inner.set_directory(directory);
        }
        self.request.directory = Some(directory.to_path_buf());
        self
    }

    pub(crate) fn set_file_name(mut self, file_name: impl Into<String>) -> Self {
        let file_name = file_name.into();
        #[cfg(not(test))]
        {
            self.inner = self.inner.set_file_name(file_name.clone());
        }
        self.request.file_name = Some(file_name);
        self
    }

    pub(crate) fn add_filter(
        mut self,
        name: impl Into<String>,
        extensions: &[impl ToString],
    ) -> Self {
        let name = name.into();
        let extensions: Vec<String> = extensions.iter().map(ToString::to_string).collect();
        #[cfg(not(test))]
        {
            self.inner = self.inner.add_filter(name.clone(), &extensions);
        }
        self.request.filters.push((name, extensions));
        self
    }

    /// Asks for a file to open.
    pub(crate) fn pick_file(self) -> Option<PathBuf> {
        self.show(DialogKind::OpenFile)
    }

    /// Asks for a folder.
    pub(crate) fn pick_folder(self) -> Option<PathBuf> {
        self.show(DialogKind::OpenFolder)
    }

    /// Asks where to save.
    pub(crate) fn save_file(self) -> Option<PathBuf> {
        self.show(DialogKind::Save)
    }

    #[cfg(not(test))]
    fn show(self, kind: DialogKind) -> Option<PathBuf> {
        match kind {
            DialogKind::OpenFile => self.inner.pick_file(),
            DialogKind::OpenFolder => self.inner.pick_folder(),
            DialogKind::Save => self.inner.save_file(),
        }
    }

    #[cfg(test)]
    fn show(mut self, kind: DialogKind) -> Option<PathBuf> {
        self.request.kind = kind;
        REQUESTS.with(|requests| requests.borrow_mut().push(self.request));
        None
    }
}

#[cfg(test)]
thread_local! {
    static REQUESTS: std::cell::RefCell<Vec<DialogRequest>> = std::cell::RefCell::default();
}

/// The dialogs this thread asked for since the last call, oldest first.
#[cfg(test)]
pub(crate) fn take_requests() -> Vec<DialogRequest> {
    REQUESTS.with(|requests| std::mem::take(&mut *requests.borrow_mut()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dialog_in_a_test_records_how_it_was_set_up_and_answers_nothing() {
        let answer = FileDialog::new()
            .set_title("Open a package")
            .set_directory("/work")
            .add_filter("Packages", &["zip", "tar"])
            .pick_file();
        assert_eq!(answer, None);
        assert_eq!(
            take_requests(),
            vec![DialogRequest {
                kind: DialogKind::OpenFile,
                title: Some("Open a package".to_owned()),
                directory: Some(PathBuf::from("/work")),
                file_name: None,
                filters: vec![(
                    "Packages".to_owned(),
                    vec!["zip".to_owned(), "tar".to_owned()]
                )],
            }]
        );
        assert!(take_requests().is_empty());
    }

    #[test]
    fn folder_and_save_dialogs_record_their_kind() {
        assert_eq!(FileDialog::new().pick_folder(), None);
        assert_eq!(
            FileDialog::new().set_file_name("notes.txt").save_file(),
            None
        );
        let requests = take_requests();
        assert_eq!(requests[0].kind, DialogKind::OpenFolder);
        assert_eq!(requests[1].kind, DialogKind::Save);
        assert_eq!(requests[1].file_name.as_deref(), Some("notes.txt"));
    }
}
