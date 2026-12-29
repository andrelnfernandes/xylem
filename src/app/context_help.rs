//! F1 / Alt+H: help about what the user is doing.

use super::*;
use crate::help::Help;

impl App {
    /// The help key, as bound in the key map (F1 and Alt+H by default).
    pub(crate) fn is_help_key(&self, key: KeyEvent) -> bool {
        self.keymap.lookup(key, self.focus) == Some(Command::Help)
    }

    /// The topic for the current state: the prompt, question or screen in
    /// front, else the window that has the focus.
    pub(crate) fn help_topic(&self) -> &'static str {
        if let Some(confirm) = &self.confirm {
            return match confirm.kind {
                ConfirmKind::Quit
                | ConfirmKind::QuitChangeDir(_)
                | ConfirmKind::QuitUnsent { .. }
                | ConfirmKind::QuitSending { .. } => "quit",
                ConfirmKind::DeleteFiles { .. }
                | ConfirmKind::DeleteDir { .. }
                | ConfirmKind::RestoreTrash(_) => "delete",
                ConfirmKind::CreateDest { .. } => "copy-move",
                ConfirmKind::Graft { .. } | ConfirmKind::GraftCopy { .. } => "tree#graft",
                ConfirmKind::ArchiveMove { .. } => "archives",
                ConfirmKind::Compare { .. } => "compare",
                ConfirmKind::Sort(_) => "sort",
                ConfirmKind::Kbyte(_) => "info",
                ConfirmKind::OpenHidden { .. } => "files",
                ConfirmKind::EmptyRemoteFile { .. }
                | ConfirmKind::RemoteChanged { .. }
                | ConfirmKind::UnsentCopy { .. } => "remote",
                ConfirmKind::KeepListing => "cloud",
                ConfirmKind::DeleteReadingTime(_) => "configuration#reading-time",
                ConfirmKind::CheckUpdates => "configuration#new-versions",
                ConfirmKind::RemoveQuery(_) => "sql#ready-made-queries",
                // Del in the indexes (Alt+N in seeK).
                ConfirmKind::DeleteIndex { .. } => "sql#an-index",
                ConfirmKind::ReadContents | ConfirmKind::QueryOverSsh { .. } => "sql",
                ConfirmKind::DeleteFolders { .. } | ConfirmKind::ReadThroughNetwork(_) => {
                    "duplicates"
                }
            };
        }
        // The comparison (J) is over everything else; its search prompt is
        // its own.
        if self.compare.is_some()
            && self
                .prompt
                .as_ref()
                .is_none_or(|p| matches!(p.kind, PromptKind::ViewerSearch { .. }))
        {
            return "jfc";
        }
        if self.batch_preview.is_some() || self.batch_job.is_some() {
            return "execute";
        }
        if let Some(settings) = &self.settings {
            // The page of the ebooks has its own section.
            let reading = crate::settings::PAGES
                .get(settings.page)
                .is_some_and(|p| p.0.starts_with("Reading"));
            return if reading {
                "configuration#reading-time"
            } else {
                "configuration"
            };
        }
        if self.picker.is_some() && self.prompt.is_none() && self.indexes.is_some() {
            return "picker";
        }
        // Alt+N in seeK: the section that tells what the indexes are.
        if self.indexes.is_some() {
            return "sql#an-index";
        }
        if self.bookmarks_view.is_some() {
            return "bookmarks";
        }
        if self.scan.is_some() && self.viewer.is_none() {
            return "views#scan";
        }
        if self.timeline.is_some() {
            return "views#timeline";
        }
        if let Some(op) = &self.op {
            return match op.kind {
                OpKind::Delete | OpKind::Prune => "delete",
                OpKind::Rename => "rename",
                _ => "copy-move",
            };
        }
        if self.archive_job.is_some() {
            return "archives";
        }
        if self.search_job.is_some() {
            return "search";
        }
        if self.picker.is_some() {
            return "picker";
        }
        if let Some(prompt) = &self.prompt {
            return match prompt.kind {
                PromptKind::Transfer { .. } => "copy-move",
                PromptKind::Filespec => "filespec",
                PromptKind::QueryTitle { .. } => "sql#ready-made-queries",
                PromptKind::ExportDuplicates => "duplicates",
                PromptKind::Hash(_) => "files#checking-a-hash",
                PromptKind::Log | PromptKind::Treespec { .. } => "treespec",
                PromptKind::CompareWith { .. } => "jfc",
                PromptKind::Fuzzy(_) => "fuzzy",
                PromptKind::Execute => "execute#execute-x",
                PromptKind::BatchFile | PromptKind::BatchMask { .. } => "execute#batch-ctrlb",
                PromptKind::RenameFile(_)
                | PromptKind::RenameDir(_)
                | PromptKind::RenameTagged { .. } => "rename",
                PromptKind::Chmod(_) | PromptKind::NewDate(_) => "attributes",
                PromptKind::Prune { .. } => "delete",
                PromptKind::SearchTagged { .. } => "search",
                // The syntax of a regular expression is on the filter's page.
                PromptKind::ViewerSearch { ref spec, .. } if spec.regex && !spec.hex => "filter",
                PromptKind::ViewerSearch { .. }
                | PromptKind::ViewerGoto
                | PromptKind::PdfPassword => "viewer",
                PromptKind::ViewerSqlFilter => "tables",
                PromptKind::ViewerLineFilter { .. } => "filter",
                PromptKind::ViewerBatchFile | PromptKind::ViewerBatchMask { .. } => {
                    "execute#batch-in-the-viewer"
                }
                PromptKind::CreateArchive(..) => "archives",
                PromptKind::BookmarkJump
                | PromptKind::BookmarkSet
                | PromptKind::BookmarkName(_) => "bookmarks",
                PromptKind::MakeDir(_) => "tree",
                PromptKind::Graft(_) => "tree#graft",
                PromptKind::Askpass { .. } => "remote",
            };
        }
        if let Some(viewer) = &self.viewer {
            return if self.tagged_view.is_some() {
                "search"
            } else if viewer.mode == crate::viewer::ViewMode::Table {
                "tables"
            } else if viewer.is_book() {
                "viewer#ebooks"
            } else {
                "viewer"
            };
        }
        if self.seek.is_some() {
            return "sql";
        }
        // A menu chosen with F4 (or F9): its own page. Not while Ctrl or Alt is held,
        // since Alt+H is itself the help key.
        match self.sticky {
            MenuMode::Git => return "git",
            MenuMode::Ctrl => return "commands-ctrl",
            MenuMode::Alt => return "commands-alt",
            MenuMode::Normal => {}
        }
        if self.usage.is_some() {
            return "usage";
        }
        if self.duplicates.is_some() {
            return "duplicates";
        }
        if self.remote.is_some() || self.connecting.is_some() {
            return "remote";
        }
        // xy --chooser-file: Enter does not do what the window's page says.
        if self.chooser.is_some() {
            return "cli#choosing-files-for-another-program";
        }
        match self.focus {
            Focus::Tree => "tree",
            Focus::Files => "files",
        }
    }

    pub(crate) fn open_help(&mut self) {
        self.help = Some(Help::with_lang(
            self.help_topic(),
            self.keymap.help_text(),
            &self.options.help_language,
        ));
    }
}
