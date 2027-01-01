use super::*;
use crate::testing::hide;
use ratatui::crossterm::event::KeyModifiers;
use std::fs::{create_dir_all, write};
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

/// root/{a.rs, b.txt}, root/sub/{c.rs}, root/sub/deep/{a.rs}
fn sample() -> (tempfile::TempDir, App) {
    let tmp = crate::testing::tempdir();
    let p = tmp.path();
    create_dir_all(p.join("sub/deep")).unwrap();
    write(p.join("a.rs"), "fn main() {}\n").unwrap();
    write(p.join("b.txt"), "b").unwrap();
    write(p.join("sub/c.rs"), "c").unwrap();
    write(p.join("sub/deep/a.rs"), "deep").unwrap();
    let app = App::new(p.to_path_buf());
    (tmp, app)
}

#[test]
fn a_new_app_has_no_session() {
    // Even when the tests run as root: only main.rs detects.
    let (_tmp, app) = sample();
    assert_eq!(app.session, crate::session::Session::default());
}

fn names(app: &App) -> Vec<String> {
    app.files
        .iter()
        .map(|&f| app.file(f).name.to_string_lossy().into_owned())
        .collect()
}

fn type_text(app: &mut App, text: &str) {
    for c in text.chars() {
        app.handle_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    }
}

fn press(app: &mut App, code: KeyCode) {
    app.handle_key(KeyEvent::new(code, KeyModifiers::NONE));
}

#[test]
fn left_on_leaf_goes_to_parent() {
    let (_tmp, mut app) = sample();
    app.apply(Command::Down);
    assert_eq!(app.tree_state.selected(), Some(1));
    app.apply(Command::Collapse);
    app.apply(Command::Collapse);
    assert_eq!(app.tree_state.selected(), Some(0));
}

#[test]
fn the_first_key_only_closes_the_splash() {
    let (_tmp, mut app) = sample();
    let start = std::time::Instant::now();
    app.splash = Some(start + SPLASH);
    press(&mut app, KeyCode::Down);
    assert_eq!(app.splash, None);
    assert_eq!(app.tree_state.selected(), Some(0));
    press(&mut app, KeyCode::Down);
    assert_eq!(app.tree_state.selected(), Some(1));
}

#[test]
fn the_splash_closes_by_itself_in_time() {
    let (_tmp, mut app) = sample();
    let start = std::time::Instant::now();
    app.splash = Some(start + SPLASH);
    app.splash_tick(start + SPLASH / 2);
    assert!(app.splash.is_some());
    app.splash_tick(start + SPLASH);
    assert_eq!(app.splash, None);
}

#[test]
fn filespec_prompt_filters_files() {
    let (_tmp, mut app) = sample();
    assert_eq!(names(&app), ["a.rs", "b.txt"]);

    // Empty: what is typed is not added to the current `*`.
    press(&mut app, KeyCode::Char('f'));
    assert_eq!(app.prompt.as_ref().unwrap().input.text, "");
    type_text(&mut app, "*.rs");
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.filespec.text(), "*.rs");
    assert_eq!(names(&app), ["a.rs"]);

    // F2 brings the current one, to change it.
    press(&mut app, KeyCode::Char('f'));
    press(&mut app, KeyCode::F(2));
    assert_eq!(app.prompt.as_ref().unwrap().input.text, "*.rs");
    press(&mut app, KeyCode::Esc);

    // Invalid pattern: keeps the previous one and shows the error.
    press(&mut app, KeyCode::Char('f'));
    type_text(&mut app, "*.rs [");
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.filespec.text(), "*.rs");
    assert!(app.message.is_some());

    // Enter alone: every file again.
    press(&mut app, KeyCode::Char('f'));
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.filespec.text(), "*");
    assert_eq!(names(&app), ["a.rs", "b.txt"]);
}

#[test]
fn showall_lists_logged_files_sorted() {
    let (_tmp, mut app) = sample();
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Char('+')); // sub
    app.apply(Command::Showall);
    assert_eq!(app.focus, Focus::Files);
    // "deep" has not been logged yet.
    assert_eq!(names(&app), ["a.rs", "b.txt", "c.rs"]);
}

#[test]
fn branch_logs_whole_branch() {
    let (_tmp, mut app) = sample();
    app.apply(Command::Branch);
    assert!(app.job.is_none());
    assert_eq!(app.view, FileView::Branch(ROOT));
    assert_eq!(names(&app), ["a.rs", "a.rs", "b.txt", "c.rs"]);
}

#[test]
fn b_again_goes_back_to_the_directory_list() {
    let (_tmp, mut app) = sample();
    app.apply(Command::Branch);
    assert_eq!(app.view, FileView::Branch(ROOT));
    app.apply(Command::Down);
    app.apply(Command::Branch);
    assert_eq!(app.view, FileView::Dir);
    assert_eq!(app.focus, Focus::Files);
    assert_eq!(app.current(), ROOT);
    // The same from Showall.
    app.apply(Command::Showall);
    assert_eq!(app.view, FileView::Showall);
    app.apply(Command::Branch);
    assert_eq!(app.view, FileView::Dir);
    assert_eq!(app.focus, Focus::Files);
}

#[test]
fn leaving_showall_selects_file_dir() {
    let (_tmp, mut app) = sample();
    app.apply(Command::Branch);
    app.apply(Command::Down); // second a.rs, in sub/deep
    let dir = app.selected_file().unwrap().dir;
    assert_ne!(dir, ROOT);
    assert_eq!(app.header_dir(), dir);

    press(&mut app, KeyCode::Esc);
    assert_eq!(app.focus, Focus::Tree);
    assert_eq!(app.view, FileView::Dir);
    assert_eq!(app.current(), dir);
    assert_eq!(names(&app), ["a.rs"]);
}

/// `*` as on a cloud mount, with a script in place of rclone.
#[cfg(unix)]
fn cloud_log(body: &str) -> (tempfile::TempDir, App) {
    cloud_log_for(body, AfterLog::Refresh, LogJob::new(ROOT, true))
}

/// A cloud listing of the root, for `then`.
#[cfg(unix)]
fn cloud_log_for(body: &str, then: AfterLog, fallback: LogJob) -> (tempfile::TempDir, App) {
    use std::os::unix::fs::PermissionsExt;
    let tmp = crate::testing::tempdir();
    create_dir_all(tmp.path().join("docs/deep")).unwrap();
    let script = tmp.path().join("fake-rclone");
    write(&script, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut app = App::new(tmp.path().to_path_buf());
    app.cloud_log = Some(CloudLog {
        job: crate::rclone::TreeJob::start(
            script.to_str().unwrap(),
            false,
            "gdrive:".into(),
            tmp.path().to_path_buf(),
        ),
        pane: 0,
        id: ROOT,
        service: "Google Drive".into(),
        ask_at: REFUSALS_TO_ASK,
        then,
        fallback,
    });
    (tmp, app)
}

/// A script that repeats `count` requests.
#[cfg(unix)]
fn refusing(count: u64, then: &str) -> String {
    format!(
        "i=0; while [ $i -lt {count} ]; do echo 'DEBUG: pacer: low level retry 1/40 (error 403' >&2; i=$((i+1)); done; {then}"
    )
}

#[cfg(unix)]
fn until_asked(app: &mut App) {
    while app.confirm.is_none() {
        assert!(app.busy(), "it ended without asking");
        app.tick(Duration::from_millis(5));
    }
}

#[cfg(unix)]
#[test]
fn too_many_refusals_ask_and_stopping_leaves_the_tree_alone() {
    let (tmp, mut app) = cloud_log(&refusing(REFUSALS_TO_ASK, "exec sleep 30"));
    until_asked(&mut app);
    assert!(
        app.confirm
            .as_ref()
            .unwrap()
            .question
            .contains("Google Drive refused 100")
    );
    press(&mut app, KeyCode::Char('s'));
    assert!(!app.busy());
    assert!(app.message.as_deref().unwrap().contains("smaller folders"));
    let docs = app.panes[0].tree.find(&tmp.path().join("docs")).unwrap();
    assert!(!app.panes[0].tree.node(docs).expanded);
}

#[cfg(unix)]
#[test]
fn keeping_on_asks_again_only_after_more_refusals() {
    let body = format!(
        "{}; {}; echo '{{\"Path\":\"docs\",\"IsDir\":true}}'; echo '{{\"Path\":\"docs/deep\",\"IsDir\":true}}'; sleep 1",
        refusing(REFUSALS_TO_ASK, "sleep 1"),
        refusing(REFUSALS_TO_ASK, "sleep 1")
    );
    let (_tmp, mut app) = cloud_log(&body);
    until_asked(&mut app);
    press(&mut app, KeyCode::Char('k'));
    assert!(app.cloud_log.is_some(), "still listing");
    assert_eq!(app.cloud_log.as_ref().unwrap().ask_at, 2 * REFUSALS_TO_ASK);
    until_asked(&mut app);
    // It ends with the question open: the question goes.
    while app.busy() {
        app.tick(Duration::from_millis(5));
    }
    assert!(app.confirm.is_none());
    assert!(app.message.is_none());
}

#[cfg(unix)]
#[test]
fn a_refused_listing_says_so_and_reads_nothing_more() {
    let (tmp, mut app) = cloud_log(&refusing(3, "exit 1"));
    while app.busy() {
        app.tick(Duration::from_millis(5));
    }
    assert!(app.job.is_none(), "not folder by folder");
    let message = app.message.as_deref().unwrap();
    assert!(message.contains("refused the listing"), "{message}");
    let docs = app.panes[0].tree.find(&tmp.path().join("docs")).unwrap();
    assert!(!app.panes[0].tree.node(docs).expanded);
}

#[cfg(unix)]
#[test]
fn star_on_a_cloud_mount_takes_the_whole_listing() {
    let (tmp, mut app) = cloud_log(
        r#"echo '{"Path":"docs","IsDir":true}'
echo '{"Path":"docs/deep","IsDir":true}'
echo '{"Path":"docs/deep/only-in-the-listing.txt","Size":9,"IsDir":false}'"#,
    );
    while app.busy() {
        app.tick(Duration::from_millis(5));
    }
    let tree = &app.panes[0].tree;
    let deep = tree.find(&tmp.path().join("docs/deep")).unwrap();
    assert!(tree.node(deep).expanded);
    assert_eq!(tree.node(deep).files[0].name, "only-in-the-listing.txt");
    assert!(app.message.is_none());
}

#[cfg(unix)]
const CLOUD_LISTING: &str = r#"echo '{"Path":"docs","IsDir":true}'
echo '{"Path":"docs/deep","IsDir":true}'
echo '{"Path":"docs/deep/only-in-the-listing.txt","Size":9,"IsDir":false}'"#;

#[cfg(unix)]
#[test]
fn usage_on_a_cloud_mount_takes_the_listing_without_expanding() {
    let (tmp, mut app) = cloud_log_for(
        CLOUD_LISTING,
        AfterLog::Usage(ROOT),
        LogJob::new(ROOT, false),
    );
    assert!(app.usage.is_none(), "not before the listing");
    finish(&mut app);
    assert!(app.usage.is_some());
    let tree = &app.panes[0].tree;
    let deep = tree.find(&tmp.path().join("docs/deep")).unwrap();
    assert!(!tree.node(deep).expanded);
    assert_eq!(tree.node(deep).files[0].name, "only-in-the-listing.txt");
}

#[cfg(unix)]
#[test]
fn branch_on_a_cloud_mount_lists_what_the_listing_brought() {
    let (_tmp, mut app) = cloud_log_for(
        CLOUD_LISTING,
        AfterLog::OpenBranch(ROOT),
        LogJob::new(ROOT, false),
    );
    finish(&mut app);
    assert_eq!(app.view, FileView::Branch(ROOT));
    assert!(names(&app).contains(&"only-in-the-listing.txt".to_string()));
}

#[cfg(unix)]
#[test]
fn prune_on_a_cloud_mount_asks_after_the_listing() {
    let (_tmp, mut app) = cloud_log_for(
        CLOUD_LISTING,
        AfterLog::Prune(ROOT),
        LogJob::new(ROOT, false),
    );
    assert!(app.prompt.is_none(), "not before the listing");
    finish(&mut app);
    let PromptKind::Prune { files, .. } = &app.prompt.as_ref().expect("asks to type").kind else {
        panic!("not the Prune prompt");
    };
    assert!(
        files
            .iter()
            .any(|f| f.path.ends_with("docs/deep/only-in-the-listing.txt")),
        "the list comes from the listing"
    );
}

#[test]
fn the_prune_list_of_a_cloud_mount_asks_the_disk_nothing() {
    let (tmp, mut app) = sample();
    let sub = app.tree.find(&tmp.path().join("sub")).unwrap();
    app.start_job(LogJob::new(sub, false), AfterLog::Refresh);
    finish(&mut app);
    // Gone from the disk, still in the tree: only a `stat` would notice.
    std::fs::remove_dir_all(tmp.path().join("sub/deep")).unwrap();
    let checked = app.prune_list(sub, true).unwrap();
    assert_eq!(checked.dirs, [tmp.path().join("sub")]);
    let logged = app.prune_list(sub, false).unwrap();
    assert_eq!(
        logged.dirs,
        [tmp.path().join("sub"), tmp.path().join("sub/deep")]
    );
    assert_eq!((logged.mounts, logged.unreadable), (0, 0));
}

#[cfg(unix)]
#[test]
fn usage_on_a_cloud_mount_opens_folder_by_folder_if_rclone_fails() {
    let (_tmp, mut app) = cloud_log_for(
        "echo 'no such remote' >&2; exit 3",
        AfterLog::Usage(ROOT),
        LogJob::new(ROOT, false),
    );
    finish(&mut app);
    assert!(app.usage.is_some());
}

#[cfg(unix)]
#[test]
fn usage_stays_closed_when_the_service_refuses() {
    let (_tmp, mut app) = cloud_log_for(
        &refusing(3, "exit 1"),
        AfterLog::Usage(ROOT),
        LogJob::new(ROOT, false),
    );
    finish(&mut app);
    assert!(app.usage.is_none());
    assert!(app.message.as_deref().unwrap().contains("refused"));
}

#[cfg(unix)]
#[test]
fn star_on_a_cloud_mount_reads_the_folders_if_rclone_fails() {
    let (tmp, mut app) = cloud_log("echo 'no such remote' >&2; exit 3");
    write(tmp.path().join("docs/deep/real.txt"), "x").unwrap();
    while app.busy() {
        app.tick(Duration::from_millis(5));
    }
    let tree = &app.panes[0].tree;
    let deep = tree.find(&tmp.path().join("docs/deep")).unwrap();
    assert_eq!(tree.node(deep).files[0].name, "real.txt");
    assert!(app.message.as_deref().unwrap().contains("no such remote"));
}

#[cfg(unix)]
#[test]
fn esc_stops_the_listing_and_leaves_the_tree_alone() {
    let (tmp, mut app) = cloud_log("exec sleep 30");
    press(&mut app, KeyCode::Down);
    assert!(app.cloud_log.is_some(), "other keys wait");
    press(&mut app, KeyCode::Esc);
    assert!(app.cloud_log.is_none());
    assert!(!app.busy());
    assert_eq!(app.message.as_deref(), Some("Logging cancelled"));
    let docs = app.panes[0].tree.find(&tmp.path().join("docs")).unwrap();
    assert!(!app.panes[0].tree.node(docs).expanded);
}

#[test]
fn the_folder_being_logged_is_on_screen() {
    use ratatui::{Terminal, backend::TestBackend};
    let tmp = crate::testing::tempdir();
    create_dir_all(tmp.path().join("fatura\u{202E}gpj")).unwrap();
    let mut app = App::new(tmp.path().to_path_buf());
    let folder = app.panes[0].tree.node(ROOT).children[0];
    app.job = Some(Job {
        log: LogJob::new(folder, true),
        pane: 0,
        then: AfterLog::Refresh,
    });
    let mut term = Terminal::new(TestBackend::new(120, 24)).unwrap();
    term.draw(|f| crate::ui::draw(f, &mut app)).unwrap();
    let text: String = term
        .backend()
        .buffer()
        .content()
        .iter()
        .map(|c| c.symbol())
        .collect();
    assert!(text.contains("Logging... 0 dirs, 1 waiting"));
    assert!(
        text.contains("fatura\\u{202E}gpj"),
        "a name cannot fake the line"
    );
    press(&mut app, KeyCode::Esc);
    assert!(app.job.is_none());
}

#[test]
fn expand_all_runs_as_job() {
    let (_tmp, mut app) = sample();
    app.apply(Command::ExpandAll);
    assert!(app.job.is_none());
    assert_eq!(app.rows.len(), 3);
}

#[test]
fn viewer_opens_and_closes() {
    let (_tmp, mut app) = sample();
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('v'));
    let viewer = app.viewer.as_ref().expect("viewer open");
    assert_eq!(viewer.visible_lines(1)[0], "fn main() {}");
    press(&mut app, KeyCode::Esc);
    assert!(app.viewer.is_none());
    assert_eq!(app.focus, Focus::Files);
}

fn ctrl(app: &mut App, c: char) {
    app.handle_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL));
}

/// The history entry the open prompt's list (↑) has the cursor on.
fn chosen_in_history(app: &App) -> String {
    let input = &app.prompt.as_ref().expect("prompt open").input;
    let list = input.list().expect("history list open");
    input.history_entry(list.shown[list.cursor]).to_string()
}

/// Answers an open prompt, replacing the suggested text.
fn answer_prompt(app: &mut App, text: &str) {
    assert!(app.prompt.is_some(), "prompt should be open");
    ctrl(app, 'u');
    type_text(app, text);
    press(app, KeyCode::Enter);
    // Finishes the operation, if any.
    while app.busy() {
        app.tick(Duration::from_millis(50));
    }
}

/// seeK in `universe`: types `text`, waits for the search and the
/// reading, and Enter.
fn seek_in(app: &mut App, universe: crate::seek::Universe, text: &str) {
    // A whole query that failed, or whose table was closed, gave the box
    // back: this one starts in a new box.
    app.seek = None;
    press(app, KeyCode::Char('k'));
    app.seek.as_mut().expect("the seeK box opens").universe = universe;
    type_text(app, text);
    while app.busy() {
        app.tick(Duration::from_millis(50));
    }
    press(app, KeyCode::Enter);
    while app.busy() {
        app.tick(Duration::from_millis(50));
    }
}

/// seeK in the files of the list, as W was.
fn seek_list(app: &mut App, text: &str) {
    seek_in(app, crate::seek::Universe::Visible, text);
}

fn tagged(app: &App) -> Vec<String> {
    app.files
        .iter()
        .filter(|&&f| app.file(f).tagged)
        .map(|&f| app.file(f).name.to_string_lossy().into_owned())
        .collect()
}

#[test]
fn tag_untag_and_invert() {
    let (_tmp, mut app) = sample();
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('t'));
    assert_eq!(tagged(&app), ["a.rs"]);
    assert_eq!(app.file_state.selected(), Some(1), "cursor moves down");
    press(&mut app, KeyCode::Char('i'));
    assert_eq!(tagged(&app), ["b.txt"]);
    ctrl(&mut app, 't');
    assert_eq!(tagged(&app).len(), 2);
    ctrl(&mut app, 'u');
    assert!(tagged(&app).is_empty());

    // In the tree, T tags the whole current directory.
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Char('t'));
    assert_eq!(tagged(&app).len(), 2);
}

#[test]
fn ctrl_t_in_tree_tags_all_logged_matching_files() {
    let (_tmp, mut app) = sample();
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Char('+')); // sub
    app.filespec = Filespec::parse("*.rs").unwrap();
    ctrl(&mut app, 't');
    app.apply(Command::Showall);
    app.filespec = Filespec::default();
    app.refresh_files();
    assert_eq!(tagged(&app), ["a.rs", "c.rs"]);
}

fn logged_tagged(app: &App) -> usize {
    app.logged_matching_files()
        .iter()
        .filter(|&&f| app.file(f).tagged)
        .count()
}

#[test]
fn minus_releases_the_branch_and_its_tags() {
    let (_tmp, mut app) = sample();
    app.apply(Command::ExpandAll);
    ctrl(&mut app, 't');
    assert_eq!(logged_tagged(&app), 4);

    press(&mut app, KeyCode::Down); // sub
    press(&mut app, KeyCode::Char('-'));
    assert!(
        app.message
            .as_deref()
            .unwrap()
            .ends_with("(2 tags dropped)")
    );
    assert_eq!(app.tree_state.selected(), Some(1), "cursor stays on sub");
    assert!(app.files.is_empty(), "sub is not logged any more");
    assert_eq!(
        app.logged_matching_files().len(),
        2,
        "sub and sub/deep unlogged"
    );
    assert_eq!(logged_tagged(&app), 2, "a.rs and b.txt keep their tags");

    // Ctrl+T reaches only what is logged; * logs sub/deep again.
    press(&mut app, KeyCode::Char('*'));
    assert_eq!(app.logged_matching_files().len(), 4);
    assert_eq!(logged_tagged(&app), 2);
}

#[test]
fn moving_the_cursor_does_not_log_a_folder() {
    let (_tmp, mut app) = sample();
    press(&mut app, KeyCode::Down); // sub
    let sub = app.current();
    assert!(!app.tree.node(sub).scanned);
    assert!(app.files.is_empty());

    // + logs it: its files show, and the folder below it is not logged.
    press(&mut app, KeyCode::Char('+'));
    assert_eq!(names(&app), ["c.rs"]);
    let deep = app.tree.node(sub).children[0];
    assert!(!app.tree.node(deep).scanned);
    press(&mut app, KeyCode::Down); // sub/deep
    assert!(app.files.is_empty());
}

#[test]
fn a_folder_not_logged_says_so() {
    use ratatui::{Terminal, backend::TestBackend};
    let (_tmp, mut app) = sample();
    press(&mut app, KeyCode::Down); // sub
    let screen = |app: &mut App| {
        let mut term = Terminal::new(TestBackend::new(120, 24)).unwrap();
        term.draw(|f| crate::ui::draw(f, app)).unwrap();
        let text: String = term
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|c| c.symbol())
            .collect();
        text
    };
    let text = screen(&mut app);
    assert!(text.contains("Not logged"));
    assert!(text.contains("└─?"), "nothing known below it");
    assert!(!text.contains("No matching files"));

    press(&mut app, KeyCode::Char('+'));
    let text = screen(&mut app);
    assert!(!text.contains("Not logged"));
    assert!(text.contains("c.rs"));

    // Enter logs it too, and goes to its files (issue 211).
    press(&mut app, KeyCode::Char('-'));
    assert!(screen(&mut app).contains("Not logged"));
    press(&mut app, KeyCode::Enter);
    let text = screen(&mut app);
    assert!(!text.contains("Not logged"));
    assert!(text.contains("c.rs"));
    assert_eq!(app.focus, Focus::Files);
}

#[test]
fn left_only_collapses_and_keeps_tags() {
    let (_tmp, mut app) = sample();
    app.apply(Command::ExpandAll);
    ctrl(&mut app, 't');
    press(&mut app, KeyCode::Down); // sub
    press(&mut app, KeyCode::Left);
    press(&mut app, KeyCode::Right);
    assert_eq!(logged_tagged(&app), 4);
}

#[test]
fn ctrl_s_in_tree_shows_only_the_tagged_files() {
    let (_tmp, mut app) = sample();
    ctrl(&mut app, 's');
    assert_eq!(
        app.message.as_deref(),
        Some("No tagged files match the filespec")
    );
    assert_eq!(app.focus, Focus::Tree);

    app.apply(Command::ExpandAll);
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('t')); // a.rs
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::End); // sub/deep
    press(&mut app, KeyCode::Char('t')); // sub/deep/a.rs
    ctrl(&mut app, 's');
    assert_eq!(app.view, FileView::Showall);
    assert!(app.tags_only);
    assert_eq!(names(&app), ["a.rs", "a.rs"]);

    // Untagged files stay until the list is rebuilt, as in ZTreeWin.
    press(&mut app, KeyCode::Char('u'));
    assert_eq!(names(&app).len(), 2);
    app.refresh_files();
    assert_eq!(names(&app), ["a.rs"]);
    // With no tags left, the list goes back to all the files.
    press(&mut app, KeyCode::Home);
    press(&mut app, KeyCode::Char('u'));
    app.refresh_files();
    assert!(!app.tags_only);
    assert_eq!(names(&app).len(), 4);

    press(&mut app, KeyCode::Esc);
    assert!(!app.tags_only && app.view == FileView::Dir);
}

#[test]
fn copy_tagged_files_to_directory() {
    let (tmp, mut app) = sample();
    let dest = tmp.path().join("sub");
    let sub = app.tree.find(&dest).unwrap();
    app.tree.scan(sub);
    press(&mut app, KeyCode::Enter);
    ctrl(&mut app, 't');
    ctrl(&mut app, 'c');
    answer_prompt(&mut app, dest.to_str().unwrap());

    assert!(dest.join("a.rs").exists() && dest.join("b.txt").exists());
    assert!(app.message.as_deref().unwrap().starts_with("Copied 2 of 2"));
    // The tree already shows the new files in sub/.
    assert_eq!(app.tree.node(sub).files.len(), 3);
    // Tags remain at the source.
    assert_eq!(tagged(&app).len(), 2);
}

#[test]
fn copy_to_missing_folder_asks_to_create_it() {
    let (tmp, mut app) = sample();
    press(&mut app, KeyCode::Enter);
    ctrl(&mut app, 't');
    ctrl(&mut app, 'c');
    let dest = tmp.path().join("new").join("deeper");
    answer_prompt(&mut app, dest.to_str().unwrap());
    let question = &app.confirm.as_ref().expect("confirmation").question;
    assert_eq!(
        *question,
        format!("Create the missing folder {}?", dest.display())
    );
    assert!(!dest.exists());

    press(&mut app, KeyCode::Char('y'));
    // The copy may outlast the first tick.
    finish(&mut app);
    assert!(dest.join("a.rs").exists() && dest.join("b.txt").exists());
    assert!(app.message.as_deref().unwrap().starts_with("Copied 2 of 2"));
}

#[test]
fn declining_to_create_the_folder_copies_nothing() {
    let (tmp, mut app) = sample();
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('c'));
    // One file into a missing folder: not a new name, since the parent
    // does not exist either.
    let dest = tmp.path().join("nope").join("x.rs");
    answer_prompt(&mut app, dest.to_str().unwrap());
    assert!(app.confirm.is_some());
    press(&mut app, KeyCode::Char('n'));
    assert!(app.op.is_none() && !tmp.path().join("nope").exists());

    // A new name in an existing folder is still a plain copy.
    press(&mut app, KeyCode::Char('c'));
    answer_prompt(&mut app, tmp.path().join("copy.rs").to_str().unwrap());
    assert!(app.confirm.is_none());
    assert!(tmp.path().join("copy.rs").exists());
}

#[test]
fn delete_and_move_change_local_files() {
    let (_tmp, mut app) = sample();
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Char('d'));
    let kind = &app.confirm.as_ref().unwrap().kind;
    assert!(app.confirm_changes_local_files(kind));
    press(&mut app, KeyCode::Esc);
    assert!(app.confirm.is_none());
    press(&mut app, KeyCode::Char('m'));
    assert!(app.prompt_changes_local_files(&app.prompt.as_ref().unwrap().kind));
}

#[test]
fn filespec_and_quit_change_nothing() {
    let (_tmp, app) = sample();
    assert!(!app.prompt_changes_local_files(&PromptKind::Filespec));
    assert!(!app.confirm_changes_local_files(&ConfirmKind::Quit));
}

#[cfg(unix)]
#[test]
fn delete_on_a_remote_window_does_not_change_local_files() {
    let Some((_tmp, mut app)) = remote_sample() else {
        return;
    };
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Char('d'));
    let kind = &app.confirm.as_ref().unwrap().kind;
    assert!(matches!(kind, ConfirmKind::DeleteFiles { .. }));
    assert!(!app.confirm_changes_local_files(kind));
}

/// A Move from here to a remote window deletes the files here after the
/// upload: its later questions (the missing folder, an overwrite) change
/// local files too. A Copy does not.
#[cfg(unix)]
#[test]
fn moving_from_here_to_a_remote_window_changes_local_files() {
    let Some((tmp, app)) = remote_sample() else {
        return;
    };
    let remote = app.panes[0].remote.clone().unwrap();
    let sources = || {
        vec![Source {
            path: tmp.path().join("b.txt"),
            size: 1,
        }]
    };
    let create = |kind| ConfirmKind::CreateDest {
        kind,
        sources: sources(),
        dest: remote.root.join("new"),
        paths_from: None,
    };
    assert!(app.confirm_changes_local_files(&create(OpKind::Move)));
    assert!(!app.confirm_changes_local_files(&create(OpKind::Copy)));
    let op = |kind| {
        Operation::transfer_to(
            kind,
            sources(),
            &remote.root,
            None,
            Side::Remote(remote.clone()),
        )
        .unwrap()
    };
    assert!(op(OpKind::Move).changes_local_files());
    assert!(!op(OpKind::Copy).changes_local_files());
}

#[test]
fn overwrite_here_changes_local_files() {
    let (tmp, mut app) = sample();
    write(tmp.path().join("sub/b.txt"), "old").unwrap();
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Char('m'));
    answer_prompt(&mut app, "sub");
    let op = app.op.as_ref().unwrap();
    assert!(op.conflict.is_some());
    assert!(op.changes_local_files());
}

#[test]
fn move_with_conflict_prompt() {
    let (tmp, mut app) = sample();
    write(tmp.path().join("sub/b.txt"), "old").unwrap();
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Char('m'));
    answer_prompt(&mut app, "sub"); // relative to the current directory
    assert!(app.op.as_ref().unwrap().conflict.is_some());

    press(&mut app, KeyCode::Char('y'));
    assert!(app.op.is_none());
    assert_eq!(
        std::fs::read_to_string(tmp.path().join("sub/b.txt")).unwrap(),
        "b"
    );
    assert_eq!(names(&app), ["a.rs"]);
}

#[test]
fn delete_asks_for_confirmation() {
    let (tmp, mut app) = sample();
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('d'));
    assert!(app.confirm.is_some());
    press(&mut app, KeyCode::Char('n'));
    assert!(tmp.path().join("a.rs").exists());

    press(&mut app, KeyCode::Char('d'));
    press(&mut app, KeyCode::Char('y'));
    while app.busy() {
        app.tick(Duration::from_millis(50));
    }
    assert!(!tmp.path().join("a.rs").exists());
    assert_eq!(names(&app), ["b.txt"]);
}

#[test]
fn delete_to_trash_and_oops_restore() {
    let (tmp, mut app) = sample();
    app.options.delete_to_trash = true;
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('d'));
    assert!(app.confirm.is_some());
    let prompt_q = app.confirm.as_ref().unwrap().question.clone();
    assert!(prompt_q.starts_with("MOVE a.rs to trash?"));
    press(&mut app, KeyCode::Char('y'));
    while app.busy() {
        app.tick(Duration::from_millis(50));
    }
    assert!(!tmp.path().join("a.rs").exists());
    assert_eq!(app.message.as_deref(), Some("Trashed 1 of 1 files"));

    // Oops: restores the file
    ctrl(&mut app, 'z');
    assert!(app.confirm.is_some());
    let restore_q = app.confirm.as_ref().unwrap().question.clone();
    assert!(restore_q.starts_with("RESTORE a.rs from trash?"));
    press(&mut app, KeyCode::Char('y'));
    assert!(tmp.path().join("a.rs").exists());
    assert_eq!(app.message.as_deref(), Some("Restored a.rs from trash"));
}

#[test]
fn delete_prompt_toggles_between_trash_and_permanent() {
    let (tmp, mut app) = sample();
    // Trash in the first question goes there at once, with no second one.
    app.options.delete_to_trash = false;
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('d'));
    assert!(
        app.confirm
            .as_ref()
            .unwrap()
            .question
            .starts_with("DELETE a.rs?")
    );
    press(&mut app, KeyCode::Char('t'));
    assert!(app.confirm.is_none(), "no second question");
    while app.busy() {
        app.tick(Duration::from_millis(50));
    }
    assert!(!tmp.path().join("a.rs").exists());
    assert_eq!(app.message.as_deref(), Some("Trashed 1 of 1 files"));

    // Permanent, from the trash question, still asks: it cannot be undone.
    app.options.delete_to_trash = true;
    press(&mut app, KeyCode::Char('d'));
    assert!(
        app.confirm
            .as_ref()
            .unwrap()
            .question
            .starts_with("MOVE b.txt to trash?")
    );
    press(&mut app, KeyCode::Char('p'));
    assert!(
        app.confirm
            .as_ref()
            .unwrap()
            .question
            .starts_with("DELETE b.txt?")
    );
    press(&mut app, KeyCode::Char('n'));
    assert!(tmp.path().join("b.txt").exists());
}

#[test]
fn shift_delete_permanently_deletes_even_when_delete_to_trash_is_true() {
    let (tmp, mut app) = sample();
    app.options.delete_to_trash = true;
    press(&mut app, KeyCode::Enter);
    app.handle_key(KeyEvent::new(KeyCode::Delete, KeyModifiers::SHIFT));
    assert!(app.confirm.is_some());
    assert!(
        app.confirm
            .as_ref()
            .unwrap()
            .question
            .starts_with("DELETE a.rs?")
    );
    press(&mut app, KeyCode::Char('y'));
    while app.busy() {
        app.tick(Duration::from_millis(50));
    }
    assert!(!tmp.path().join("a.rs").exists());
    assert_eq!(app.message.as_deref(), Some("Deleted 1 of 1 files"));
}

#[test]
fn delete_empty_directory_to_trash_and_oops_restore() {
    let (tmp, mut app) = sample();
    app.options.delete_to_trash = true;
    press(&mut app, KeyCode::Char('m'));
    answer_prompt(&mut app, "empty_dir");
    assert!(tmp.path().join("empty_dir").is_dir());

    press(&mut app, KeyCode::Down);
    assert_eq!(app.tree.node(app.current()).name, "empty_dir");
    press(&mut app, KeyCode::Char('d'));
    assert!(
        app.confirm
            .as_ref()
            .unwrap()
            .question
            .starts_with("MOVE directory empty_dir to trash?")
    );
    press(&mut app, KeyCode::Char('y'));
    assert!(!tmp.path().join("empty_dir").exists());

    // Oops in tree window ('o')
    press(&mut app, KeyCode::Char('o'));
    assert!(
        app.confirm
            .as_ref()
            .unwrap()
            .question
            .starts_with("RESTORE empty_dir from trash?")
    );
    press(&mut app, KeyCode::Char('y'));
    assert!(tmp.path().join("empty_dir").exists());
}

#[test]
fn tagged_ops_without_tags_warn() {
    let (_tmp, mut app) = sample();
    ctrl(&mut app, 'd');
    assert!(app.confirm.is_none());
    assert_eq!(app.message.as_deref(), Some("No tagged files"));
}

#[test]
fn rename_file_keeps_cursor_on_it() {
    let (tmp, mut app) = sample();
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('r'));
    answer_prompt(&mut app, "z.rs");
    assert!(tmp.path().join("z.rs").exists());
    assert_eq!(names(&app), ["b.txt", "z.rs"]);
    assert_eq!(app.file_state.selected(), Some(1));

    press(&mut app, KeyCode::Char('r'));
    answer_prompt(&mut app, "b.txt");
    assert_eq!(app.message.as_deref(), Some("b.txt already exists"));
}

#[test]
fn tab_in_the_rename_of_one_file_changes_the_case_of_the_name() {
    let (tmp, mut app) = sample();
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('r'));
    let typed = |app: &App| app.prompt.as_ref().unwrap().input.text.clone();
    let first = typed(&app);
    assert_eq!(first, "a.rs");
    // The name changes case and the extension stays as it is: lowercase
    // already, so UPPERCASE (Title Case is the same for "a"), and round.
    press(&mut app, KeyCode::Tab);
    assert_eq!(typed(&app), "A.rs");
    press(&mut app, KeyCode::Tab);
    assert_eq!(typed(&app), "a.rs");
    // The cursor stays before the extension: what is typed goes in the name.
    type_text(&mut app, "x");
    assert_eq!(typed(&app), "ax.rs");
    press(&mut app, KeyCode::Tab);
    assert_eq!(typed(&app), "AX.rs");
    press(&mut app, KeyCode::Enter);
    assert!(tmp.path().join("AX.rs").exists());
    // With the cursor after the dot, the extension changes, and the name stays.
    press(&mut app, KeyCode::Char('r'));
    press(&mut app, KeyCode::End);
    press(&mut app, KeyCode::Tab);
    assert_eq!(typed(&app), "AX.RS");
    press(&mut app, KeyCode::Esc);
    // Only the case: the name is the file's own, and takes nobody's.
    press(&mut app, KeyCode::Char('r'));
    press(&mut app, KeyCode::Tab);
    assert_eq!(typed(&app), "Ax.rs");
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.message, None);
    assert!(tmp.path().join("Ax.rs").exists());
    // On a disk that tells the cases apart, the name of another file is
    // still refused.
    #[cfg(target_os = "linux")]
    {
        fs::write(tmp.path().join("AX.rs"), "another").unwrap();
        press(&mut app, KeyCode::Char('r'));
        press(&mut app, KeyCode::Tab);
        press(&mut app, KeyCode::Tab);
        assert_eq!(typed(&app), "AX.rs");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.message.take().as_deref(), Some("AX.rs already exists"));
    }
    // In the tree, the directory.
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Char('r'));
    assert_eq!(typed(&app), "sub");
    press(&mut app, KeyCode::Tab);
    assert_eq!(typed(&app), "SUB");
    press(&mut app, KeyCode::Enter);
    assert!(tmp.path().join("SUB").is_dir());
}

#[test]
fn make_rename_and_delete_directory() {
    let (tmp, mut app) = sample();
    press(&mut app, KeyCode::Char('m'));
    answer_prompt(&mut app, "new");
    assert!(tmp.path().join("new").is_dir());
    assert!(app.rows.iter().any(|r| app.tree.node(r.id).name == "new"));

    // Cursor on "new" (order: new, sub).
    press(&mut app, KeyCode::Down);
    assert_eq!(app.tree.node(app.current()).name, "new");
    press(&mut app, KeyCode::Char('r'));
    answer_prompt(&mut app, "renamed");
    assert!(tmp.path().join("renamed").is_dir());
    assert_eq!(app.tree.node(app.current()).name, "renamed");

    press(&mut app, KeyCode::Char('d'));
    press(&mut app, KeyCode::Char('y'));
    assert!(!tmp.path().join("renamed").exists());
    assert_eq!(app.current(), ROOT);

    // A directory with contents is not deleted.
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Char('d'));
    assert!(app.confirm.is_none());
    assert_eq!(app.message.as_deref(), Some("Directory is not empty"));
}

#[cfg(unix)]
#[test]
fn chmod_tagged_files() {
    let (tmp, mut app) = sample();
    press(&mut app, KeyCode::Enter);
    ctrl(&mut app, 't');
    ctrl(&mut app, 'a');
    answer_prompt(&mut app, "600");
    for f in ["a.rs", "b.txt"] {
        let mode = std::fs::metadata(tmp.path().join(f))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    assert_eq!(app.file(app.files[0]).mode & 0o777, 0o600);

    ctrl(&mut app, 'a');
    answer_prompt(&mut app, "999");
    assert!(app.message.as_deref().unwrap().contains("octal"));

    // As chmod takes them (issue 213): each file from what it has.
    let mode = |f: &str| {
        let meta = std::fs::metadata(tmp.path().join(f)).unwrap();
        meta.permissions().mode() & 0o777
    };
    std::fs::set_permissions(
        tmp.path().join("a.rs"),
        std::fs::Permissions::from_mode(0o640),
    )
    .unwrap();
    ctrl(&mut app, 'a');
    answer_prompt(&mut app, "u+x,o+r");
    assert_eq!((mode("a.rs"), mode("b.txt")), (0o744, 0o704));
    let said = app.message.take().unwrap();
    assert!(said.contains("set to u+x,o+r on 2 files"), "{said}");
    // A wrong one is refused whole, and nothing changes.
    ctrl(&mut app, 'a');
    answer_prompt(&mut app, "u+x,q");
    assert!(app.message.take().unwrap().contains("as in chmod"));
    assert_eq!((mode("a.rs"), mode("b.txt")), (0o744, 0o704));
}

#[test]
fn relog_picks_up_external_changes() {
    let (tmp, mut app) = sample();
    write(tmp.path().join("new.txt"), "").unwrap();
    assert_eq!(names(&app).len(), 2);
    press(&mut app, KeyCode::F(2));
    assert_eq!(names(&app), ["a.rs", "b.txt", "new.txt"]);
}

fn alt(app: &mut App, c: char) {
    app.handle_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::ALT));
}

/// Tags the two a.rs of the root's Branch (root and sub/deep).
fn tag_both_a_rs(tmp: &tempfile::TempDir, app: &mut App) -> PathBuf {
    app.apply(Command::Branch);
    app.filespec = Filespec::parse("a.rs").unwrap();
    app.refresh_files();
    ctrl(app, 't');
    let dest = tmp.path().join("out");
    std::fs::create_dir(&dest).unwrap();
    dest
}

#[test]
fn alt_copy_recreates_paths() {
    let (tmp, mut app) = sample();
    app.options.copy_paths = CopyPaths::Relative;
    let dest = tag_both_a_rs(&tmp, &mut app);
    alt(&mut app, 'c');
    assert!(
        app.prompt
            .as_ref()
            .unwrap()
            .label
            .contains("with paths: relative")
    );
    answer_prompt(&mut app, dest.to_str().unwrap());

    assert!(dest.join("a.rs").exists());
    assert_eq!(
        std::fs::read_to_string(dest.join("sub/deep/a.rs")).unwrap(),
        "deep"
    );
    // The destination shows up in the tree and, when expanded, the created folders.
    let out = app.tree.find(&dest).expect("dest in tree");
    app.tree.expand(out);
    assert!(app.tree.find(&dest.join("sub")).is_some());
}

/// Alt+C of `sub/deep/a.rs` (listed from `sub/deep`) in each mode; F7
/// cycles them.
#[test]
fn alt_copy_path_modes() {
    let (tmp, mut app) = sample();
    let root = tmp.path().to_path_buf();
    let deep = root.join("sub/deep");
    let dest = root.join("out");
    std::fs::create_dir(&dest).unwrap();
    // Full: from the root of the disk.
    let full = deep
        .strip_prefix(deep.ancestors().last().unwrap())
        .unwrap()
        .to_path_buf();
    let expected = [
        (CopyPaths::Full, full.join("a.rs")),
        (CopyPaths::Tree, PathBuf::from("sub/deep/a.rs")),
        (CopyPaths::Current, PathBuf::from("deep/a.rs")),
        (CopyPaths::Relative, PathBuf::from("a.rs")),
    ];
    assert!(app.goto(&deep));
    press(&mut app, KeyCode::Enter);
    for (i, (mode, path)) in expected.iter().enumerate() {
        ctrl(&mut app, 't');
        alt(&mut app, 'c');
        // F7 from Full to this mode.
        for _ in 0..i {
            press(&mut app, KeyCode::F(7));
        }
        let label = &app.prompt.as_ref().unwrap().label;
        assert!(
            label.contains(&format!("with paths: {}", mode.as_str())),
            "{label}"
        );
        answer_prompt(&mut app, dest.to_str().unwrap());
        while app.busy() {
            app.tick(std::time::Duration::from_millis(50));
        }
        assert!(dest.join(path).exists(), "{mode:?}: {}", path.display());
        std::fs::remove_dir_all(&dest).unwrap();
        std::fs::create_dir(&dest).unwrap();
    }

    // The configured mode is where the prompt starts; F7 wraps around.
    app.options.copy_paths = CopyPaths::Current;
    ctrl(&mut app, 't');
    alt(&mut app, 'c');
    assert!(
        app.prompt
            .as_ref()
            .unwrap()
            .label
            .contains("paths: current")
    );
    press(&mut app, KeyCode::F(7));
    press(&mut app, KeyCode::F(7));
    assert!(app.prompt.as_ref().unwrap().label.contains("paths: full"));
    // Without paths, F7 turns them back on.
    press(&mut app, KeyCode::F(6));
    assert!(app.prompt.as_ref().unwrap().label.contains("no paths"));
    press(&mut app, KeyCode::F(7));
    assert!(app.prompt.as_ref().unwrap().label.contains("paths: full"));
}

#[test]
fn ctrl_copy_is_flat_and_f6_toggles() {
    let (tmp, mut app) = sample();
    let dest = tag_both_a_rs(&tmp, &mut app);
    ctrl(&mut app, 'c');
    assert!(app.prompt.as_ref().unwrap().label.contains("no paths"));
    press(&mut app, KeyCode::F(6));
    assert!(app.prompt.as_ref().unwrap().label.contains("with paths"));
    press(&mut app, KeyCode::F(6));
    answer_prompt(&mut app, dest.to_str().unwrap());

    // Two a.rs going to the same place: the second is a conflict.
    assert!(app.op.as_ref().unwrap().conflict.is_some());
    press(&mut app, KeyCode::Char('n'));
    assert!(dest.join("a.rs").exists());
    assert!(!dest.join("sub").exists());
}

#[test]
fn alt_move_with_paths_from_branch_root() {
    let (tmp, mut app) = sample();
    app.options.copy_paths = CopyPaths::Relative;
    // Branch from sub/: paths relative to sub.
    press(&mut app, KeyCode::Down);
    app.apply(Command::Branch);
    ctrl(&mut app, 't');
    let dest = tmp.path().join("out");
    std::fs::create_dir(&dest).unwrap();
    alt(&mut app, 'm');
    // Relative to the tree cursor's directory (sub), not the file's.
    answer_prompt(&mut app, "../out");
    // The next prompt, from another directory, opens empty, and ↑ brings the
    // destination already resolved.
    app.apply(Command::Back);
    app.select_node(ROOT);
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('c'));
    assert_eq!(app.prompt.as_ref().unwrap().input.text, "");
    press(&mut app, KeyCode::Up);
    press(&mut app, KeyCode::Enter);
    assert_eq!(
        app.prompt.as_ref().unwrap().input.text,
        dest.to_str().unwrap()
    );

    assert!(dest.join("c.rs").exists());
    assert!(dest.join("deep/a.rs").exists());
    assert!(!tmp.path().join("sub/deep/a.rs").exists());
}

fn modifier(app: &mut App, m: ModifierKeyCode, kind: KeyEventKind) {
    let mut key = KeyEvent::new(KeyCode::Modifier(m), KeyModifiers::NONE);
    key.kind = kind;
    app.handle_key(key);
}

#[test]
fn holding_ctrl_or_alt_switches_menu() {
    let (_tmp, mut app) = sample();
    assert_eq!(app.menu_mode(), MenuMode::Normal);
    modifier(&mut app, ModifierKeyCode::LeftControl, KeyEventKind::Press);
    assert_eq!(app.menu_mode(), MenuMode::Ctrl);
    modifier(&mut app, ModifierKeyCode::LeftControl, KeyEventKind::Repeat);
    assert_eq!(app.menu_mode(), MenuMode::Ctrl);
    modifier(
        &mut app,
        ModifierKeyCode::LeftControl,
        KeyEventKind::Release,
    );
    assert_eq!(app.menu_mode(), MenuMode::Normal);

    modifier(&mut app, ModifierKeyCode::RightAlt, KeyEventKind::Press);
    assert_eq!(app.menu_mode(), MenuMode::Alt);
    // Lost release: the next key without Alt goes back to normal.
    press(&mut app, KeyCode::Down);
    assert_eq!(app.menu_mode(), MenuMode::Normal);
}

#[test]
fn release_events_do_nothing() {
    let (_tmp, mut app) = sample();
    let mut key = KeyEvent::new(KeyCode::Down, KeyModifiers::NONE);
    key.kind = KeyEventKind::Release;
    app.handle_key(key);
    assert_eq!(app.tree_state.selected(), Some(0));
    key.kind = KeyEventKind::Repeat;
    app.handle_key(key);
    assert_eq!(app.tree_state.selected(), Some(1), "held arrows repeat");
}

#[test]
fn f4_cycles_the_menus_as_in_ztreewin_and_f9_still_does() {
    let (_tmp, mut app) = sample();
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::F(4));
    assert_eq!(app.menu_mode(), MenuMode::Ctrl);
    press(&mut app, KeyCode::F(4));
    assert_eq!(app.menu_mode(), MenuMode::Alt);
    // F4 and F9 are the same key: they can be mixed.
    press(&mut app, KeyCode::F(9));
    assert_eq!(app.menu_mode(), MenuMode::Normal);
    // F4 + T = Ctrl+T (tags the whole list).
    press(&mut app, KeyCode::F(4));
    press(&mut app, KeyCode::Char('t'));
    assert_eq!(tagged(&app).len(), 2);
    assert_eq!(app.menu_mode(), MenuMode::Normal);
}

#[test]
fn f9_cycles_menus_and_applies_modifier_once() {
    let (_tmp, mut app) = sample();
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::F(9));
    assert_eq!(app.menu_mode(), MenuMode::Ctrl);
    press(&mut app, KeyCode::F(9));
    assert_eq!(app.menu_mode(), MenuMode::Alt);
    press(&mut app, KeyCode::F(9));
    assert_eq!(app.menu_mode(), MenuMode::Normal);

    // F9 + T = Ctrl+T (tags the whole list); then back to normal.
    press(&mut app, KeyCode::F(9));
    press(&mut app, KeyCode::Char('t'));
    assert_eq!(tagged(&app).len(), 2);
    assert_eq!(app.menu_mode(), MenuMode::Normal);

    // F9 + M = Ctrl+M: move tagged files without paths.
    press(&mut app, KeyCode::F(9));
    press(&mut app, KeyCode::Char('m'));
    let label = &app.prompt.as_ref().unwrap().label;
    assert!(
        label.starts_with("MOVE 2 tagged files (no paths)"),
        "{label}"
    );
    press(&mut app, KeyCode::Esc);

    // F9 F9 + C = Alt+C: copy with paths.
    press(&mut app, KeyCode::F(9));
    press(&mut app, KeyCode::F(9));
    press(&mut app, KeyCode::Char('c'));
    assert!(app.prompt.as_ref().unwrap().label.contains("with paths"));
    press(&mut app, KeyCode::Esc);

    // Esc gives up on the menu without doing anything.
    press(&mut app, KeyCode::F(9));
    press(&mut app, KeyCode::Esc);
    assert_eq!(app.menu_mode(), MenuMode::Normal);
    assert_eq!(app.focus, Focus::Files);
}

#[test]
fn f8_splits_and_tab_switches_panes() {
    let (tmp, mut app) = sample();
    press(&mut app, KeyCode::Down); // sub
    press(&mut app, KeyCode::F(8));
    assert!(app.is_split());
    assert_eq!(app.active, 0);
    // The new window starts in the same directory.
    assert_eq!(app.panes[1].current_path(), tmp.path().join("sub"));

    press(&mut app, KeyCode::Tab);
    assert_eq!(app.active, 1);
    press(&mut app, KeyCode::Up);
    assert_eq!(app.current_path(), tmp.path());
    assert_eq!(app.panes[0].current_path(), tmp.path().join("sub"));

    // F8 again leaves only the active window.
    press(&mut app, KeyCode::F(8));
    assert!(!app.is_split());
    assert_eq!(app.current_path(), tmp.path());
    // Without a split, Tab goes back to toggling tree/files.
    press(&mut app, KeyCode::Tab);
    assert_eq!(app.focus, Focus::Files);
}

#[test]
fn copy_defaults_to_other_pane_and_refreshes_both() {
    let (tmp, mut app) = sample();
    press(&mut app, KeyCode::F(8));
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Down); // window 2 in sub/
    press(&mut app, KeyCode::Char('+'));
    press(&mut app, KeyCode::Tab);

    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Down); // b.txt
    press(&mut app, KeyCode::Char('c'));
    let prompt = app.prompt.as_ref().unwrap();
    assert_eq!(prompt.input.text, tmp.path().join("sub").to_str().unwrap());
    press(&mut app, KeyCode::Enter);
    while app.busy() {
        app.tick(Duration::from_millis(50));
    }
    assert!(tmp.path().join("sub/b.txt").exists());
    // The other window already shows the new file.
    let other = &app.panes[1];
    let names: Vec<_> = other
        .files
        .iter()
        .map(|&f| other.file(f).name.clone())
        .collect();
    assert_eq!(names, ["b.txt", "c.rs"]);
}

#[test]
fn log_moves_cursor_or_opens_new_root() {
    let (tmp, _) = sample();
    // As in `main`: the root is canonical (on Windows, the temporary
    // directory comes with a short 8.3 name).
    let root = dunce::canonicalize(tmp.path()).unwrap();
    let mut app = App::new(root.clone());
    // Inside the current tree: just moves the cursor.
    press(&mut app, KeyCode::Char('l'));
    answer_prompt(&mut app, "sub/deep");
    assert_eq!(app.current_path(), root.join("sub/deep"));
    assert_eq!(app.tree.path(ROOT), root);

    // Outside it: the window gets a new root.
    let other = crate::testing::tempdir();
    press(&mut app, KeyCode::Char('l'));
    answer_prompt(&mut app, other.path().to_str().unwrap());
    let canonical = dunce::canonicalize(other.path()).unwrap();
    assert_eq!(app.tree.path(ROOT), canonical);

    press(&mut app, KeyCode::Char('l'));
    answer_prompt(&mut app, "/caminho/que/nao/existe");
    assert!(app.message.as_deref().unwrap().starts_with("Cannot log"));
}

#[test]
fn the_sort_of_the_configuration_starts_on_the_first_file_of_its_order() {
    // Issue 210: by extension, d.bin is the first; a.txt is the first by name.
    let tmp = tempfile::tempdir().unwrap();
    for name in ["a.txt", "b.txt", "c.c", "d.bin", "e.pdf"] {
        fs::write(tmp.path().join(name), "").unwrap();
    }
    let by_extension = |app: &App| Sort {
        key: crate::model::sort::SortKey::Ext,
        ..app.sort
    };
    let name = |app: &App| {
        app.selected_file()
            .map(|f| app.file(f).name.to_string_lossy().into_owned())
    };
    let mut app = App::new(dunce::canonicalize(tmp.path()).unwrap());
    assert_eq!(name(&app).as_deref(), Some("a.txt"));
    let sort = by_extension(&app);
    app.start_sort(sort);
    assert_eq!(name(&app).as_deref(), Some("d.bin"));
    // Chosen by the user later, the order keeps the cursor on its file.
    let mut app = App::new(dunce::canonicalize(tmp.path()).unwrap());
    let sort = by_extension(&app);
    app.set_sort(sort);
    assert_eq!(name(&app).as_deref(), Some("a.txt"));
}

#[test]
fn alt_l_makes_the_directory_under_the_cursor_the_root() {
    let (tmp, _) = sample();
    let root = dunce::canonicalize(tmp.path()).unwrap();
    let mut app = App::new(root.clone());
    app.tree.file_mut(ROOT, 0).tagged = true;
    let sort = Sort {
        descending: true,
        ..app.sort
    };
    app.set_sort(sort);

    // On the root there is nothing to do: the tree and the tags stay.
    alt(&mut app, 'l');
    assert_eq!(app.tree.path(ROOT), root);
    assert!(app.tree.node(ROOT).files[0].tagged);
    let said = app.message.take().unwrap();
    assert!(said.contains("already the root"), "{said}");

    // On a directory inside the tree, where L only moves the cursor.
    app.apply(Command::Down);
    assert_eq!(app.current_path(), root.join("sub"));
    alt(&mut app, 'l');
    assert_eq!(app.tree.path(ROOT), root.join("sub"));
    assert_eq!(app.current_path(), root.join("sub"));
    assert_eq!(names(&app), ["c.rs"]);
    assert_eq!(app.sort, sort, "the sort order stays, as in Log");
    let said = app.message.take().unwrap();
    assert!(said.ends_with("is now the root (1 tag dropped)"), "{said}");

    // L with a path outside goes back up.
    press(&mut app, KeyCode::Char('l'));
    answer_prompt(&mut app, "..");
    assert_eq!(app.tree.path(ROOT), root);
}

#[test]
fn alt_l_in_a_branch_takes_the_directory_of_the_selected_file() {
    let (tmp, _) = sample();
    let root = dunce::canonicalize(tmp.path()).unwrap();
    let mut app = App::new(root.clone());
    app.apply(Command::Branch);
    assert_eq!(app.focus, Focus::Files);
    let c = names(&app).iter().position(|n| n == "c.rs").unwrap();
    app.file_state.select(Some(c));
    alt(&mut app, 'l');
    assert_eq!(app.tree.path(ROOT), root.join("sub"));
    assert_eq!(app.view, FileView::Dir);
    let said = app.message.take().unwrap();
    assert!(said.ends_with("is now the root"), "{said}");
}

#[cfg(unix)]
#[test]
fn alt_l_is_refused_on_a_remote_machine() {
    let Some((_tmp, mut app)) = remote_sample() else {
        return;
    };
    let root = app.tree.path(ROOT);
    app.apply(Command::Down);
    alt(&mut app, 'l');
    assert_eq!(app.tree.path(ROOT), root);
    let said = app.message.take().unwrap();
    assert!(said.starts_with("Not yet on a remote machine"), "{said}");
}

#[test]
fn the_log_prompt_opens_empty_and_recalls_the_places_used() {
    let (tmp, mut app) = sample();
    let root = dunce::canonicalize(tmp.path()).unwrap();
    let text = |app: &App| app.prompt.as_ref().unwrap().input.text.clone();
    // What Copy and Move remembered before they shared the list with Log.
    app.history
        .insert("destination".into(), vec!["/old/destination".into()]);

    // Empty until ↑, which reaches the old destinations; F2 opens the tree
    // where the cursor is, whatever is typed.
    press(&mut app, KeyCode::Char('l'));
    assert_eq!(text(&app), "");
    press(&mut app, KeyCode::Up);
    assert_eq!(chosen_in_history(&app), "/old/destination");
    press(&mut app, KeyCode::Enter);
    assert_eq!(text(&app), "/old/destination");
    ctrl(&mut app, 'u');
    press(&mut app, KeyCode::F(2));
    let picker = app.picker.as_ref().expect("tree open");
    assert_eq!(picker.pane().current_path(), app.current_path());
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Enter);
    assert_eq!(Path::new(&text(&app)), tmp.path().join("sub"));
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.current_path(), root.join("sub"));

    // A copy into a folder makes it a place; a copy under a new name does not.
    create_dir_all(tmp.path().join("zz")).unwrap();
    app.select_node(ROOT);
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('c'));
    // Copy opens empty too, and recalls the place logged; Enter on nothing
    // copies nothing.
    assert_eq!(text(&app), "");
    press(&mut app, KeyCode::Up);
    press(&mut app, KeyCode::Enter);
    assert_eq!(Path::new(&text(&app)), tmp.path().join("sub"));
    ctrl(&mut app, 'u');
    press(&mut app, KeyCode::Enter);
    assert!(app.prompt.is_none() && app.op.is_none() && app.message.is_none());
    press(&mut app, KeyCode::Char('c'));
    answer_prompt(&mut app, tmp.path().join("zz").to_str().unwrap());
    assert!(tmp.path().join("zz/a.rs").exists());
    press(&mut app, KeyCode::Char('c'));
    answer_prompt(&mut app, tmp.path().join("copy.rs").to_str().unwrap());
    app.apply(Command::Back);

    // ↑ goes from the last place used to the older ones.
    press(&mut app, KeyCode::Char('l'));
    assert_eq!(text(&app), "");
    press(&mut app, KeyCode::Up);
    assert_eq!(Path::new(&chosen_in_history(&app)), tmp.path().join("zz"));
    press(&mut app, KeyCode::Up);
    assert_eq!(Path::new(&chosen_in_history(&app)), tmp.path().join("sub"));
    press(&mut app, KeyCode::Up);
    assert_eq!(
        chosen_in_history(&app),
        "/old/destination",
        "the oldest ones"
    );
}

#[test]
fn del_in_the_history_list_forgets_the_place_for_good() {
    let (tmp, mut app) = sample();
    let file = tmp.path().join("state/history.toml");
    app.history_file = Some(file.clone());
    app.history
        .insert("destination".into(), vec!["/old/destination".into()]);
    app.history
        .insert("log".into(), vec!["/srv/kept".into(), "/srv/gone".into()]);

    press(&mut app, KeyCode::Char('l'));
    press(&mut app, KeyCode::Up);
    assert_eq!(chosen_in_history(&app), "/srv/gone");
    press(&mut app, KeyCode::Delete);
    // The oldest, from the list Copy and Move kept before: it goes from there.
    press(&mut app, KeyCode::Home);
    assert_eq!(chosen_in_history(&app), "/old/destination");
    press(&mut app, KeyCode::Delete);
    assert_eq!(chosen_in_history(&app), "/srv/kept");

    let saved = state::load_history(&file);
    assert_eq!(saved["log"], ["/srv/kept"]);
    assert!(saved.get("destination").is_none_or(Vec::is_empty));
    assert_eq!(app.history["log"], ["/srv/kept"]);

    // Esc closes the list, a second one the prompt; the next prompt has
    // only what was kept.
    press(&mut app, KeyCode::Esc);
    assert!(app.prompt.is_some());
    press(&mut app, KeyCode::Esc);
    assert!(app.prompt.is_none());
    press(&mut app, KeyCode::Char('l'));
    let input = &app.prompt.as_ref().unwrap().input;
    assert_eq!(input.history(), ["/srv/kept"]);
}

#[test]
fn the_history_list_takes_the_prompt_keys_while_open() {
    let (_tmp, mut app) = sample();
    app.history.insert("log".into(), vec!["/srv/one".into()]);
    press(&mut app, KeyCode::Char('l'));
    press(&mut app, KeyCode::Up);
    press(&mut app, KeyCode::F(2));
    assert!(
        app.picker.is_none(),
        "F2 is not for the tree while choosing"
    );
    press(&mut app, KeyCode::F(11));
    assert!(app.bookmarks_view.is_none());
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.prompt.as_ref().unwrap().input.text, "/srv/one");
    assert!(app.prompt.is_some(), "Enter in the list does not log");
    press(&mut app, KeyCode::F(2));
    assert!(app.picker.is_some(), "closed, F2 opens the tree again");
}

/// Two windows: the active one in `left/`, the other in `right/`.
fn compare_setup() -> (tempfile::TempDir, App) {
    use std::time::{Duration, SystemTime};
    let tmp = crate::testing::tempdir();
    let (l, r) = (tmp.path().join("left"), tmp.path().join("right"));
    create_dir_all(l.join("sub")).unwrap();
    create_dir_all(&r).unwrap();
    let at = |path: PathBuf, content: &str, secs: u64| {
        write(&path, content).unwrap();
        let t = SystemTime::UNIX_EPOCH + Duration::from_secs(secs);
        fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(t)
            .unwrap();
    };
    at(l.join("same.txt"), "x", 5_000);
    at(r.join("same.txt"), "x", 5_000);
    at(l.join("newer.txt"), "new", 9_000);
    at(r.join("newer.txt"), "old", 1_000);
    at(l.join("older.txt"), "old", 1_000);
    at(r.join("older.txt"), "new", 9_000);
    at(l.join("only-left.txt"), "", 5_000);
    at(l.join("sub/deep.txt"), "", 5_000);

    let mut app = App::new(l);
    app.apply(Command::Split);
    app.active = 1;
    app.log(r.to_str().unwrap()).unwrap();
    app.active = 0;
    (tmp, app)
}

#[test]
fn new_windows_keep_hidden_files_hidden() {
    let tmp = crate::testing::tempdir();
    fs::create_dir_all(tmp.path().join(".git")).unwrap();
    hide(&tmp.path().join(".git"));
    fs::create_dir_all(tmp.path().join("src")).unwrap();
    let mut app = App::new(tmp.path().to_path_buf());
    let mut config = Config::default();
    config.options.show_hidden = false;
    app.apply_config(&config).unwrap();

    app.apply(Command::Split);
    let names = |pane: &Pane| -> Vec<String> {
        pane.rows
            .iter()
            .map(|r| pane.tree.node(r.id).name.to_string_lossy().into_owned())
            .collect()
    };
    assert!(!app.panes[1].tree.show_hidden);
    assert!(!names(&app.panes[1]).contains(&".git".to_string()));

    // Log of a directory outside the tree: a new tree, same option.
    let other = crate::testing::tempdir();
    fs::create_dir_all(other.path().join(".cache")).unwrap();
    hide(&other.path().join(".cache"));
    app.log(other.path().to_str().unwrap()).unwrap();
    assert!(!app.tree.show_hidden);
    assert!(!names(&app).contains(&".cache".to_string()));
}

fn compare_with(app: &mut App, key: char) -> Vec<String> {
    press(app, KeyCode::Char('c'));
    assert!(app.confirm.is_some(), "compare question");
    press(app, KeyCode::Char(key));
    tagged(app)
}

#[test]
fn compare_tags_by_relation() {
    let (_tmp, mut app) = compare_setup();
    assert_eq!(compare_with(&mut app, 'u'), ["only-left.txt"]);
    assert_eq!(compare_with(&mut app, 'n'), ["newer.txt"]);
    assert_eq!(compare_with(&mut app, 'o'), ["older.txt"]);
    assert_eq!(compare_with(&mut app, 'i'), ["same.txt"]);
    assert_eq!(compare_with(&mut app, 'd'), ["newer.txt", "older.txt"]);
    assert_eq!(compare_with(&mut app, 'a'), ["newer.txt", "only-left.txt"]);
    assert!(
        app.message
            .as_deref()
            .unwrap()
            .starts_with("Tagged 2 of 4 files")
    );
}

#[test]
fn compare_branch_follows_relative_paths() {
    let (_tmp, mut app) = compare_setup();
    press(&mut app, KeyCode::Char('c'));
    press(&mut app, KeyCode::Char('b'));
    let q = &app.confirm.as_ref().expect("asks again").question;
    assert!(q.starts_with("COMPARE branch left"), "{q}");
    press(&mut app, KeyCode::Char('u'));
    while app.busy() {
        app.tick(Duration::from_millis(50));
    }
    // Opens the Branch; sub/deep.txt does not exist in right/sub/: it is unique.
    assert_eq!(app.view, FileView::Branch(ROOT));
    assert_eq!(tagged(&app), ["deep.txt", "only-left.txt"]);
}

#[test]
fn compare_needs_split_and_esc_cancels() {
    let (_tmp, mut app) = sample();
    press(&mut app, KeyCode::Char('c'));
    assert!(app.confirm.is_none());
    assert_eq!(
        app.message.as_deref(),
        Some("Compare needs the split window (F8)")
    );

    let (_tmp, mut app) = compare_setup();
    press(&mut app, KeyCode::Char('c'));
    press(&mut app, KeyCode::Esc);
    assert!(app.confirm.is_none());
    assert!(tagged(&app).is_empty());
}

/// Root with a p.zip (src/a.rs, README) next to a.rs and b.txt.
fn archive_setup() -> (tempfile::TempDir, App) {
    let (tmp, _) = sample();
    crate::archive::tests::make_zip(&tmp.path().join("p.zip"));
    let mut app = App::new(tmp.path().to_path_buf());
    press(&mut app, KeyCode::Enter);
    let i = names(&app).iter().position(|n| n == "p.zip").unwrap();
    app.file_state.select(Some(i));
    (tmp, app)
}

fn alt_f5(app: &mut App) {
    app.handle_key(KeyEvent::new(KeyCode::F(5), KeyModifiers::ALT));
    for _ in 0..3000 {
        if app.opening.is_none() {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
        app.poll_opening();
    }
    panic!("the archive did not open");
}

/// A `.tar.gz` that takes a while to read: 256 MiB of zeros.
fn big_tar_gz(path: &Path) {
    let gz =
        flate2::write::GzEncoder::new(fs::File::create(path).unwrap(), flate2::Compression::fast());
    let mut tar = tar::Builder::new(gz);
    let size = 256 * 1024 * 1024u64;
    let mut header = tar::Header::new_gnu();
    header.set_size(size);
    header.set_mode(0o644);
    header.set_cksum();
    tar.append_data(
        &mut header,
        "zeros",
        std::io::Read::take(std::io::repeat(0), size),
    )
    .unwrap();
    tar.into_inner().unwrap().finish().unwrap();
}

#[test]
fn esc_cancels_an_archive_being_read() {
    let (tmp, _) = sample();
    big_tar_gz(&tmp.path().join("big.tar.gz"));
    let mut app = App::new(tmp.path().to_path_buf());
    press(&mut app, KeyCode::Enter);
    let i = names(&app).iter().position(|n| n == "big.tar.gz").unwrap();
    app.file_state.select(Some(i));

    // The screen is free while it reads: the key returns at once.
    app.handle_key(KeyEvent::new(KeyCode::F(5), KeyModifiers::ALT));
    assert!(app.opening.is_some());
    assert!(app.archive.is_none());
    assert!(app.message.as_deref().unwrap().contains("Esc cancels"));

    press(&mut app, KeyCode::Esc);
    assert!(app.opening.is_none());
    assert!(app.archive.is_none());
    assert!(app.message.as_deref().unwrap().contains("cancelled"));
    assert_eq!(app.current_path(), tmp.path());
}

#[test]
fn reports_an_archive_it_cannot_read() {
    let (tmp, _) = sample();
    fs::write(tmp.path().join("bad.zip"), "not a zip").unwrap();
    let mut app = App::new(tmp.path().to_path_buf());
    press(&mut app, KeyCode::Enter);
    let i = names(&app).iter().position(|n| n == "bad.zip").unwrap();
    app.file_state.select(Some(i));
    alt_f5(&mut app);
    assert!(app.archive.is_none());
    assert!(
        app.message
            .as_deref()
            .unwrap()
            .starts_with("Cannot open archive")
    );
}

#[test]
fn opens_browses_and_closes_archives() {
    let (tmp, mut app) = archive_setup();
    alt_f5(&mut app);
    assert_eq!(
        app.archive.as_deref(),
        Some(tmp.path().join("p.zip").as_path())
    );
    assert_eq!(app.focus, Focus::Tree);
    assert_eq!(names(&app), ["README"]);

    // View an entry without extracting anything to disk.
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('v'));
    assert_eq!(app.viewer.as_ref().unwrap().visible_lines(1)[0], "leia-me");
    press(&mut app, KeyCode::Esc);

    // Writing is forbidden inside the archive.
    press(&mut app, KeyCode::Char('d'));
    assert!(app.confirm.is_none());
    assert!(app.message.as_deref().unwrap().contains("read-only"));

    // Esc in the tree goes back exactly to where it was.
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Esc);
    assert!(app.archive.is_none());
    assert_eq!(app.current_path(), tmp.path());
}

#[test]
fn load_side_reads_a_big_file_whole_up_to_the_limit() {
    let (tmp, mut app) = sample();
    app.viewer_limit = 32 << 20;
    let path = tmp.path().join("big.txt");
    // 20 MiB of 100-byte lines: over the size V sees through a window.
    let line = format!("{}\n", "x".repeat(99));
    let count = (20 << 20) / line.len() + 1;
    write(&path, line.repeat(count)).unwrap();
    let size = fs::metadata(&path).unwrap().len();
    assert!(size > crate::viewer::text_window::window_over());

    let v = app.load_side(0, path.clone(), size).unwrap();
    assert!(!v.windowed());
    let lines = v.text_lines().expect("the text, read whole");
    assert_eq!(lines.len(), count);
    assert_eq!(lines.get(count - 1), Some("x".repeat(99).as_str()));
    assert!(!v.was_cut());

    // V itself still sees it through a window, which has no lines to give.
    let windowed = app.load_viewer(path, size).unwrap();
    assert!(windowed.windowed());
    assert!(windowed.text_lines().is_none());
}

#[test]
fn load_side_says_when_the_limit_cut_the_decompression() {
    let (tmp, mut app) = sample();
    app.options.viewer_decompress = true;
    app.viewer_limit = 1 << 20;
    let path = tmp.path().join("big.txt.gz");
    let line = format!("{}\n", "z".repeat(99));
    // Small on the disk, but two limits' worth once decompressed.
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    std::io::Write::write_all(&mut gz, line.repeat((2 << 20) / line.len()).as_bytes()).unwrap();
    let packed = gz.finish().unwrap();
    assert!((packed.len() as u64) < app.viewer_limit);
    write(&path, &packed).unwrap();

    let v = app.load_side(0, path, packed.len() as u64).unwrap();
    assert!(v.was_cut());
    assert!(v.compression.is_some());
    // The lines decompressed within the limit, as when the read stops there.
    assert_eq!(
        v.text_lines().unwrap().len(),
        (1usize << 20).div_ceil(line.len())
    );
}

#[test]
fn load_side_says_when_the_limit_cut_the_file() {
    let (tmp, mut app) = sample();
    app.viewer_limit = 1 << 20;
    let path = tmp.path().join("big.txt");
    let line = format!("{}\n", "y".repeat(99));
    // Two limits' worth: the read stops at the first.
    write(&path, line.repeat((2 << 20) / line.len())).unwrap();
    let size = fs::metadata(&path).unwrap().len();

    let v = app.load_side(0, path, size).unwrap();
    assert!(v.was_cut());
    // Only the lines within the limit: whole lines up to 1 MiB, and the
    // part of the line the limit falls in.
    let lines = v.text_lines().unwrap();
    assert_eq!(lines.len(), (1usize << 20).div_ceil(line.len()));
}

#[test]
fn load_side_reads_from_the_other_window_archive() {
    let (tmp, mut app) = archive_setup();
    alt_f5(&mut app);
    // Window 0 in the archive, on its README; window 1 on the disk, active.
    let f = app.files[0];
    let readme = app.file_path(f);
    let size = app.file(f).size;
    press(&mut app, KeyCode::F(8));
    press(&mut app, KeyCode::Tab);
    assert_eq!(app.active, 1);
    assert!(app.archive.is_none());
    assert!(app.panes[0].archive.is_some());
    // No such file on the disk: only the archive has it.
    assert!(!readme.exists());

    let v = app.load_side(0, readme.clone(), size).unwrap();
    let lines = v.text_lines().unwrap();
    assert_eq!(lines.get(0), Some("leia-me"));
    assert!(!v.was_cut());
    // From the active window (on the disk), the same path is not there.
    assert!(app.load_side(1, readme, size).is_err());
    // A window that does not exist is an error, not a panic.
    assert!(app.load_side(2, tmp.path().join("a.rs"), 13).is_err());
}

#[test]
fn a_binary_side_has_no_text_lines() {
    let (tmp, app) = sample();
    let path = tmp.path().join("bin.dat");
    let bytes: Vec<u8> = (0..4096u32).map(|i| (i % 256) as u8).collect();
    write(&path, &bytes).unwrap();

    let v = app.load_side(0, path, bytes.len() as u64).unwrap();
    assert_eq!(v.mode, crate::viewer::ViewMode::Hex);
    assert!(v.text_lines().is_none());
    assert!(!v.was_cut());
}

#[test]
fn a_sqlite_side_has_no_table_and_no_text_lines() {
    let (tmp, app) = sample();
    let path = tmp.path().join("data.db");
    let conn = rusqlite::Connection::open(&path).unwrap();
    conn.execute_batch("CREATE TABLE t (a); INSERT INTO t VALUES ('some text');")
        .unwrap();
    drop(conn);
    let size = fs::metadata(&path).unwrap().len();

    // V opens it as a table, but its bytes are still not text.
    let viewed = app.load_viewer(path.clone(), size).unwrap();
    assert_eq!(viewed.mode, crate::viewer::ViewMode::Table);
    assert!(viewed.text_lines().is_none());

    // A side reads no table: the bytes, in hex.
    let v = app.load_side(0, path, size).unwrap();
    assert!(v.table.is_none());
    assert_eq!(v.mode, crate::viewer::ViewMode::Hex);
    assert!(v.text_lines().is_none());
}

#[test]
fn a_binary_side_with_a_table_name_stays_in_hex() {
    let (tmp, app) = sample();
    let path = tmp.path().join("data.csv");
    let bytes: Vec<u8> = (0..4096u32).map(|i| (i % 256) as u8).collect();
    write(&path, &bytes).unwrap();

    let v = app.load_side(0, path, bytes.len() as u64).unwrap();
    assert!(v.table.is_none());
    assert_eq!(v.mode, crate::viewer::ViewMode::Hex);
    assert!(v.text_lines().is_none());
}

#[test]
fn a_text_side_with_a_table_name_has_its_lines() {
    let (tmp, app) = sample();
    let path = tmp.path().join("data.csv");
    write(&path, "a,b\n1,2\n").unwrap();

    let v = app.load_side(0, path, 8).unwrap();
    assert!(v.table.is_none());
    assert_eq!(v.mode, crate::viewer::ViewMode::Text);
    let lines = v.text_lines().unwrap();
    assert_eq!((lines.len(), lines.get(1)), (2, Some("1,2")));
}

#[cfg(unix)]
#[test]
fn load_side_reads_through_the_other_window_remote() {
    let Some((tmp, mut app)) = remote_sample() else {
        return;
    };
    // Above the cap of a remote read.
    app.viewer_limit = 2 * crate::viewer::MAX_BYTES;
    press(&mut app, KeyCode::Enter);
    let i = names(&app).iter().position(|n| n == "a.rs").unwrap();
    let f = app.files[i];
    let path = app.file_path(f);
    let size = app.file(f).size;
    // Window 1, on this machine, is the active one.
    let local = Pane::new(tmp.path().to_path_buf());
    app.panes.push(local);
    app.active = 1;
    assert!(app.remote.is_none());
    assert!(app.panes[0].remote.is_some());

    let v = app.load_side(0, path.clone(), size).unwrap();
    assert_eq!(v.text_lines().unwrap().get(0), Some("fn main() {}"));
    assert_eq!(v.load.limits.output as u64, crate::viewer::MAX_BYTES);
    assert!(!v.was_cut());
    // The same path is not a file of this machine.
    assert!(app.load_side(1, path, size).is_err());
}

#[test]
fn copies_out_of_archives() {
    let (tmp, mut app) = archive_setup();
    alt_f5(&mut app);
    app.apply(Command::Branch);
    ctrl(&mut app, 't');
    alt(&mut app, 'c');
    let out = tmp.path().join("out");
    fs::create_dir(&out).unwrap();
    answer_prompt(&mut app, out.to_str().unwrap());
    assert!(app.message.as_deref().unwrap().starts_with("Copied 2 of 2"));
    assert_eq!(
        fs::read_to_string(out.join("src/a.rs")).unwrap(),
        "fn a() {}"
    );
    assert!(out.join("README").exists());
}

/// A window on a sample folder with `name`, written by `make`, selected.
fn renamed_archive_setup(name: &str, make: fn(&Path)) -> (tempfile::TempDir, App) {
    let (tmp, _) = sample();
    make(&tmp.path().join(name));
    let mut app = App::new(tmp.path().to_path_buf());
    press(&mut app, KeyCode::Enter);
    let i = names(&app).iter().position(|n| n == name).unwrap();
    app.file_state.select(Some(i));
    (tmp, app)
}

#[test]
fn alt_f5_opens_a_zip_by_its_first_bytes_and_copies_out_of_it() {
    for name in ["report.xlsx", "letter.docx"] {
        let (tmp, mut app) = renamed_archive_setup(name, crate::archive::tests::make_zip);
        alt_f5(&mut app);
        assert_eq!(
            app.archive,
            Some(tmp.path().join(name)),
            "{:?}",
            app.message
        );
        app.apply(Command::Branch);
        ctrl(&mut app, 't');
        alt(&mut app, 'c');
        let out = tmp.path().join("out");
        fs::create_dir(&out).unwrap();
        answer_prompt(&mut app, out.to_str().unwrap());
        assert!(
            app.message.as_deref().unwrap().starts_with("Copied 2 of 2"),
            "{:?}",
            app.message
        );
        assert_eq!(
            fs::read_to_string(out.join("src/a.rs")).unwrap(),
            "fn a() {}"
        );
    }
}

#[test]
fn alt_f5_opens_a_renamed_7z_and_copies_out_of_it() {
    let (tmp, mut app) = renamed_archive_setup("backup.bin", crate::archive::tests::make_7z);
    alt_f5(&mut app);
    assert_eq!(
        app.archive,
        Some(tmp.path().join("backup.bin")),
        "{:?}",
        app.message
    );
    app.apply(Command::Branch);
    ctrl(&mut app, 't');
    alt(&mut app, 'c');
    let out = tmp.path().join("out");
    fs::create_dir(&out).unwrap();
    answer_prompt(&mut app, out.to_str().unwrap());
    assert_eq!(
        fs::read_to_string(out.join("docs/guide.txt")).unwrap(),
        "guide"
    );
}

#[test]
fn alt_f5_refuses_text_and_random_bytes() {
    let noise = |path: &Path| fs::write(path, [0x9d, 0x13, 0xfe, 0x42, 0x00, 0x7a]).unwrap();
    let text = |path: &Path| fs::write(path, "PK, but further on\n").unwrap();
    for (name, make) in [("noise.bin", noise as fn(&Path)), ("notes.docx", text)] {
        let (_tmp, mut app) = renamed_archive_setup(name, make);
        alt_f5(&mut app);
        assert!(app.archive.is_none());
        assert!(
            app.message
                .as_deref()
                .unwrap()
                .starts_with("Not an archive"),
            "{:?}",
            app.message
        );
    }
}

#[test]
fn open_rejects_non_archives() {
    let (_tmp, mut app) = sample();
    press(&mut app, KeyCode::Enter);
    alt_f5(&mut app);
    assert!(app.archive.is_none());
    assert!(
        app.message
            .as_deref()
            .unwrap()
            .starts_with("Not an archive")
    );
}

#[test]
fn fs_changes_refresh_now_or_after_operations() {
    let (tmp, mut app) = sample();
    assert_eq!(
        app.watched_dirs(),
        HashSet::from([tmp.path().to_path_buf()])
    );
    write(tmp.path().join("new.txt"), "").unwrap();
    assert!(app.fs_changed([tmp.path().to_path_buf()]));
    assert_eq!(names(&app), ["a.rs", "b.txt", "new.txt"]);

    // With an operation stopped on a conflict, waits.
    write(tmp.path().join("sub/b.txt"), "old").unwrap();
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Char('c'));
    answer_prompt(&mut app, "sub");
    assert!(app.op.is_some());
    write(tmp.path().join("other.txt"), "").unwrap();
    assert!(!app.fs_changed([tmp.path().to_path_buf()]));
    assert_eq!(names(&app).len(), 3);

    press(&mut app, KeyCode::Char('n'));
    assert!(app.op.is_none());
    assert!(app.fs_changed([]), "pending change applied");
    assert_eq!(names(&app).len(), 4);
}

#[cfg(unix)]
#[test]
fn edit_and_execute_request_external_programs() {
    let (tmp, mut app) = sample();
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('e'));
    let ext = app.external.take().expect("editor requested");
    let quoted = format!(" '{}'", tmp.path().join("a.rs").display());
    assert!(ext.line.to_string_lossy().ends_with(&quoted));

    press(&mut app, KeyCode::Char('t'));
    press(&mut app, KeyCode::Char('t'));
    press(&mut app, KeyCode::Char('x'));
    type_text(&mut app, "wc -c %t");
    press(&mut app, KeyCode::Enter);
    let ext = app.external.take().expect("command requested");
    let a = tmp.path().join("a.rs");
    let b = tmp.path().join("b.txt");
    let expected = format!("wc -c '{}' '{}'", a.display(), b.display());
    assert_eq!(ext.line, expected.as_str());
    assert_eq!(ext.cwd, tmp.path());
    assert!(ext.wait);

    // Going back re-reads the disk and shows failures.
    write(tmp.path().join("made-by-command"), "").unwrap();
    let status = std::process::Command::new("false").status();
    app.after_external(status);
    assert!(names(&app).contains(&"made-by-command".to_string()));
    assert!(
        app.message
            .as_deref()
            .unwrap()
            .starts_with("Command finished with")
    );
}

#[test]
fn prompts_remember_history_by_kind() {
    let (_tmp, mut app) = sample();
    for spec in ["*.rs", "*.txt"] {
        press(&mut app, KeyCode::Char('f'));
        answer_prompt(&mut app, spec);
    }
    press(&mut app, KeyCode::Char('f'));
    ctrl(&mut app, 'u');
    press(&mut app, KeyCode::Up);
    assert_eq!(chosen_in_history(&app), "*.txt");
    press(&mut app, KeyCode::Up);
    assert_eq!(chosen_in_history(&app), "*.rs");
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Esc);

    // Another kind of prompt has its own history.
    press(&mut app, KeyCode::Char('x'));
    press(&mut app, KeyCode::Up);
    let input = &app.prompt.as_ref().unwrap().input;
    assert!(!input.list_open(), "nothing in it yet");
    assert_eq!(input.text, "");
}

#[test]
fn quit_without_confirmation_when_configured() {
    let (_tmp, mut app) = sample();
    app.options.confirm_quit = false;
    press(&mut app, KeyCode::Char('q'));
    assert!(app.should_quit);
    assert!(app.confirm.is_none());
}

fn help_topic_after(app: &mut App, key: KeyEvent) -> String {
    app.handle_key(key);
    let topic = app.help.as_ref().expect("help open").topic.clone();
    press(app, KeyCode::Esc);
    assert!(app.help.is_none(), "Esc closes the help");
    topic
}

#[test]
fn f1_in_the_ctrl_or_alt_menu_opens_the_page_of_that_menu() {
    let (_tmp, mut app) = sample();
    let f1 = KeyEvent::new(KeyCode::F(1), KeyModifiers::NONE);
    press(&mut app, KeyCode::F(9));
    assert_eq!(help_topic_after(&mut app, f1), "commands-ctrl");
    app.sticky = MenuMode::Normal;
    press(&mut app, KeyCode::F(9));
    press(&mut app, KeyCode::F(9));
    assert_eq!(help_topic_after(&mut app, f1), "commands-alt");
}

#[test]
fn f1_opens_the_help_of_the_window() {
    let (_tmp, mut app) = sample();
    let f1 = KeyEvent::new(KeyCode::F(1), KeyModifiers::NONE);
    assert_eq!(help_topic_after(&mut app, f1), "tree");
    press(&mut app, KeyCode::Enter);
    assert_eq!(help_topic_after(&mut app, f1), "files");
    press(&mut app, KeyCode::Char('v'));
    assert!(app.viewer.is_some());
    assert_eq!(help_topic_after(&mut app, f1), "viewer");
    assert!(app.viewer.is_some(), "the viewer is still open");
}

#[test]
fn f1_in_the_indexes_opens_the_section_of_the_index() {
    let (tmp, mut app) = sample();
    crate::index::TEST_BASE.with_borrow_mut(|b| *b = Some(tmp.path().join(".ix")));
    crate::catalog::TEST_BASE.with_borrow_mut(|b| *b = Some(tmp.path().join(".cat")));
    open_indexes(&mut app);
    // F1 opens the seeK page at "An index", where the indexes are told.
    assert_eq!(app.help_topic(), "sql#an-index");
    let f1 = KeyEvent::new(KeyCode::F(1), KeyModifiers::NONE);
    assert_eq!(help_topic_after(&mut app, f1), "sql");
    assert!(app.indexes.is_some(), "the indexes are still there");
}

#[test]
fn alt_n_in_the_windows_says_it_is_in_seek_now() {
    let (_tmp, mut app) = sample();
    alt(&mut app, 'n');
    assert!(app.indexes.is_none() && app.confirm.is_none());
    let said = app.message.clone().unwrap_or_default();
    assert!(
        said.starts_with("Alt+N is in seeK now: K, then Alt+N"),
        "{said}"
    );
}

#[test]
fn help_in_a_prompt_returns_to_it_as_it_was() {
    let (_tmp, mut app) = sample();
    let alt_h = KeyEvent::new(KeyCode::Char('h'), KeyModifiers::ALT);
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('c'));
    type_text(&mut app, "dest");
    assert_eq!(help_topic_after(&mut app, alt_h), "copy-move");
    let prompt = app.prompt.as_ref().expect("the prompt is still open");
    assert!(prompt.input.text.ends_with("dest"), "{}", prompt.input.text);
    press(&mut app, KeyCode::Esc);

    press(&mut app, KeyCode::Char('f'));
    assert_eq!(help_topic_after(&mut app, alt_h), "filespec");
    press(&mut app, KeyCode::Esc);

    press(&mut app, KeyCode::Char('k'));
    assert_eq!(help_topic_after(&mut app, alt_h), "sql");
    press(&mut app, KeyCode::Esc);

    press(&mut app, KeyCode::Char('|'));
    assert!(app.is_fuzzy());
    assert_eq!(help_topic_after(&mut app, alt_h), "fuzzy");
    press(&mut app, KeyCode::Esc);

    // A question too: after the help, it still takes its answer.
    press(&mut app, KeyCode::Char('d'));
    assert_eq!(help_topic_after(&mut app, alt_h), "delete");
    assert!(app.confirm.is_some());
    press(&mut app, KeyCode::Char('n'));
    assert!(app.confirm.is_none());
}

#[test]
fn help_shows_the_keys_in_effect() {
    let (_tmp, mut app) = sample();
    press(&mut app, KeyCode::F(1));
    press(&mut app, KeyCode::Char('k'));
    let help = app.help.as_mut().expect("help open");
    assert_eq!(help.topic, "keys");
    let text: String = help
        .page(100)
        .lines
        .iter()
        .flatten()
        .map(|p| p.text.as_str())
        .collect();
    assert!(text.contains("help about what you are doing"), "{text}");
}

#[test]
fn history_is_saved_after_each_entry() {
    let (tmp, mut app) = sample();
    let file = tmp.path().join("state/history.toml");
    app.history_file = Some(file.clone());
    press(&mut app, KeyCode::Char('f'));
    answer_prompt(&mut app, "*.rs");
    assert_eq!(state::load_history(&file)["filespec"], ["*.rs"]);

    // A new run starts with the saved history.
    let mut again = App::new(tmp.path().to_path_buf());
    again.history = state::load_history(&file);
    press(&mut again, KeyCode::Char('f'));
    press(&mut again, KeyCode::Up);
    press(&mut again, KeyCode::Enter);
    assert_eq!(again.prompt.as_ref().unwrap().input.text, "*.rs");
}

#[test]
fn alt_s_sorts_keeping_the_cursor() {
    let (tmp, mut app) = sample();
    write(tmp.path().join("big.bin"), vec![0u8; 100]).unwrap();
    app.apply(Command::Relog);
    press(&mut app, KeyCode::Enter);
    assert_eq!(names(&app), ["a.rs", "b.txt", "big.bin"]);
    press(&mut app, KeyCode::Down); // b.txt
    let selected = |app: &App| app.file(app.selected_file().unwrap()).name.clone();
    let before = selected(&app);

    alt(&mut app, 's');
    press(&mut app, KeyCode::Char('o')); // descending: asks again
    assert!(
        app.confirm
            .as_ref()
            .unwrap()
            .question
            .contains("descending")
    );
    press(&mut app, KeyCode::Char('s'));
    assert_eq!(app.sort.label(), "Size↓");
    assert_eq!(names(&app), ["big.bin", "a.rs", "b.txt"]);
    assert_eq!(selected(&app), before, "cursor stays on the same file");

    // The F8 new window inherits the sort order.
    press(&mut app, KeyCode::F(8));
    assert_eq!(app.panes[1].sort, app.panes[0].sort);
}

#[test]
fn prune_needs_typed_confirmation() {
    let (tmp, mut app) = sample();
    press(&mut app, KeyCode::Down); // sub (with sub/deep/a.rs)
    alt(&mut app, 'p');
    let label = app.prompt.as_ref().expect("asks to type").label.clone();
    assert!(label.starts_with("PRUNE sub: 2 files, 2 dirs"), "{label}");

    // Wrong text: nothing is deleted.
    answer_prompt(&mut app, "yes");
    assert!(tmp.path().join("sub/deep/a.rs").exists());
    assert!(
        app.message
            .as_deref()
            .unwrap()
            .starts_with("Prune cancelled")
    );

    alt(&mut app, 'p');
    answer_prompt(&mut app, "prune");
    assert!(!tmp.path().join("sub").exists());
    assert!(app.message.as_deref().unwrap().starts_with("Pruned 4 of 4"));
    assert_eq!(app.current(), ROOT, "cursor goes to the parent");
    assert!(
        tmp.path().join("a.rs").exists(),
        "outside the branch is untouched"
    );
}

#[test]
fn prune_refuses_root_and_can_use_the_name() {
    let (tmp, mut app) = sample();
    alt(&mut app, 'p');
    assert!(app.prompt.is_none());
    assert_eq!(
        app.message.as_deref(),
        Some("Cannot prune the root directory")
    );

    app.options.prune_confirmation = PruneConfirm::Name;
    press(&mut app, KeyCode::Down);
    alt(&mut app, 'p');
    assert!(
        app.prompt
            .as_ref()
            .unwrap()
            .label
            .contains("Type sub to confirm")
    );
    answer_prompt(&mut app, "SUB");
    assert!(!tmp.path().join("sub").exists());
}

/// Alt+G on the directory at `at` (relative to the root), with `to` typed.
fn graft(app: &mut App, root: &Path, at: &str, to: &str) {
    assert!(app.goto(&root.join(at)), "{at} is in the tree");
    alt(app, 'g');
    answer_prompt(app, to);
}

#[test]
fn alt_g_grafts_the_branch_to_another_folder_and_the_cursor_follows() {
    let (tmp, mut app) = sample();
    let root = tmp.path().to_path_buf();
    create_dir_all(root.join("other")).unwrap();
    app.apply(Command::Relog);

    // A relative path starts beside the directory: `..` is the root.
    graft(&mut app, &root, "sub/deep", "..");
    let asked = app.confirm.as_ref().expect("asks first").question.clone();
    assert!(asked.starts_with("Graft deep to "), "{asked}");
    assert!(
        asked.contains(&*root.join("deep").to_string_lossy()),
        "{asked}"
    );
    // Nothing moved before the answer; `n` leaves it alone.
    press(&mut app, KeyCode::Char('n'));
    assert!(root.join("sub/deep/a.rs").exists());

    graft(&mut app, &root, "sub/deep", "..");
    press(&mut app, KeyCode::Char('y'));
    assert!(root.join("deep/a.rs").exists());
    assert!(!root.join("sub/deep").exists());
    assert_eq!(app.current_path(), root.join("deep"));
    assert_eq!(names(&app), ["a.rs"]);
    let said = app.message.clone().unwrap_or_default();
    assert!(said.starts_with("Grafted to "), "{said}");
    // The old place is gone from the tree.
    assert!(app.tree.find(&root.join("sub/deep")).is_none());

    // A folder that exists takes the branch inside it, under its name.
    graft(&mut app, &root, "deep", "other");
    press(&mut app, KeyCode::Char('y'));
    assert!(root.join("other/deep/a.rs").exists());
    assert_eq!(app.current_path(), root.join("other/deep"));

    // A name nothing has yet is the new name of the branch.
    graft(&mut app, &root, "sub", "other/moved");
    press(&mut app, KeyCode::Char('y'));
    assert!(root.join("other/moved/c.rs").exists());
    assert!(!root.join("sub").exists());
    assert_eq!(app.current_path(), root.join("other/moved"));
}

#[test]
fn alt_g_refuses_what_is_not_a_move_of_the_branch() {
    let (tmp, mut app) = sample();
    let root = tmp.path().to_path_buf();
    create_dir_all(root.join("other/sub")).unwrap();
    app.apply(Command::Relog);

    alt(&mut app, 'g');
    assert!(app.prompt.is_none());
    assert_eq!(
        app.message.as_deref(),
        Some("Cannot graft the root directory")
    );

    let mut refused = |at: &str, to: &str, why: &str| {
        graft(&mut app, &root, at, to);
        assert!(app.confirm.is_none(), "{to}: asked");
        let said = app.message.clone().unwrap_or_default();
        assert!(said.contains(why), "{to}: {said}");
    };
    // Into itself, by its own name and by a folder inside it.
    refused("sub", "sub", "into itself");
    refused("sub", "sub/deep", "into itself");
    // Where it is already.
    refused("sub", ".", "is already in");
    // A name in use, a folder that is not there, a name that is none.
    refused("sub", "other", "already exists");
    refused("sub", "a.rs", "already exists");
    refused("sub", "nowhere/sub", "is not a folder");
    refused("sub", "a.rs/sub", "is not a folder");
    // Nothing typed: nothing asked, nothing said of it.
    graft(&mut app, &root, "sub", "");
    assert!(app.confirm.is_none());
    assert!(root.join("sub/deep/a.rs").exists());
    assert!(!root.join("other/sub/c.rs").exists());
}

/// A link to the branch is a place inside the branch: the rename would
/// leave it out of reach, under a link that points nowhere.
#[cfg(unix)]
#[test]
fn alt_g_sees_through_a_link_to_the_branch() {
    let (tmp, mut app) = sample();
    let root = tmp.path().to_path_buf();
    std::os::unix::fs::symlink(root.join("sub"), root.join("link")).unwrap();
    app.apply(Command::Relog);
    graft(&mut app, &root, "sub", "link");
    assert!(app.confirm.is_none());
    let said = app.message.clone().unwrap_or_default();
    assert!(said.contains("into itself"), "{said}");
    graft(&mut app, &root, "sub", "link/deep/there");
    assert!(app.confirm.is_none());
    assert!(root.join("sub/c.rs").exists());
}

/// Another disk is said in the question, and `n` writes nothing there.
/// `/dev/shm` is memory on Linux; where it is the disk of the test folder,
/// or is not there, there is nothing to check.
#[cfg(target_os = "linux")]
#[test]
fn alt_g_to_another_disk_says_it_is_a_copy() {
    use std::os::unix::fs::MetadataExt;
    let (tmp, mut app) = sample();
    let root = tmp.path().to_path_buf();
    let shm = Path::new("/dev/shm");
    let (Ok(there), Ok(here)) = (shm.metadata(), root.metadata()) else {
        return;
    };
    if !there.is_dir() || there.dev() == here.dev() || shm.join("sub").exists() {
        return;
    }
    graft(&mut app, &root, "sub", "/dev/shm");
    let asked = app.confirm.as_ref().expect("asks").question.clone();
    assert!(asked.starts_with("Another disk: copy 2 files"), "{asked}");
    assert!(asked.ends_with("and delete the original?"), "{asked}");
    press(&mut app, KeyCode::Char('n'));
    assert!(root.join("sub/c.rs").exists());
    assert!(!shm.join("sub").exists());
}

/// What is in `dir`, hidden names too.
fn all_names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// Answers `y` and lets the operations of the Graft run to their end.
fn graft_through(app: &mut App) {
    press(app, KeyCode::Char('y'));
    while app.busy() {
        app.tick(Duration::from_millis(50));
    }
}

#[test]
fn alt_g_to_another_disk_copies_the_branch_and_then_deletes_it() {
    let (tmp, mut app) = sample();
    let root = tmp.path().to_path_buf();
    create_dir_all(root.join("other")).unwrap();
    create_dir_all(root.join("sub/empty/inside")).unwrap();
    write(root.join("sub/.hidden"), "h").unwrap();
    let old = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000);
    let file = std::fs::File::options()
        .write(true)
        .open(root.join("sub/deep/a.rs"))
        .unwrap();
    file.set_modified(old).unwrap();
    drop(file);
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("c.rs", root.join("sub/link")).unwrap();
        std::fs::set_permissions(
            root.join("sub/deep"),
            std::fs::Permissions::from_mode(0o750),
        )
        .unwrap();
    }
    app.apply(Command::Relog);
    app.graft_other_disk = true;

    graft(&mut app, &root, "sub", "other");
    let asked = app.confirm.as_ref().expect("asks").question.clone();
    assert!(asked.starts_with("Another disk: copy "), "{asked}");
    assert!(asked.contains("and delete the original?"), "{asked}");
    graft_through(&mut app);

    let said = app.message.clone().unwrap_or_default();
    assert!(said.ends_with("(copied from another disk)"), "{said}");
    let there = root.join("other/sub");
    assert_eq!(std::fs::read_to_string(there.join("c.rs")).unwrap(), "c");
    assert_eq!(
        std::fs::read_to_string(there.join("deep/a.rs")).unwrap(),
        "deep"
    );
    assert_eq!(std::fs::read_to_string(there.join(".hidden")).unwrap(), "h");
    // A folder with no file in it goes along, and so does a date.
    assert!(there.join("empty/inside").is_dir());
    let date = there.join("deep/a.rs").metadata().unwrap().modified();
    assert_eq!(date.unwrap(), old);
    #[cfg(unix)]
    {
        let link = there.join("link").symlink_metadata().unwrap();
        assert!(link.file_type().is_symlink());
        let mode = there.join("deep").metadata().unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o750);
    }
    // Nothing of it where it was, and no temporary folder beside it.
    assert!(!root.join("sub").exists());
    assert_eq!(all_names(&root.join("other")), ["sub"]);
    assert_eq!(app.current_path(), there);
    assert!(app.tree.find(&root.join("sub")).is_none());
}

/// A file that cannot be read stops the copy: what was copied is deleted,
/// and the branch is whole where it was.
#[cfg(unix)]
#[test]
fn a_graft_to_another_disk_that_fails_moves_nothing() {
    let (tmp, mut app) = sample();
    let root = tmp.path().to_path_buf();
    create_dir_all(root.join("other")).unwrap();
    let closed = root.join("sub/deep/a.rs");
    std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(0o000)).unwrap();
    // As root every file opens: nothing to check.
    if std::fs::File::open(&closed).is_ok() {
        return;
    }
    app.apply(Command::Relog);
    app.graft_other_disk = true;

    graft(&mut app, &root, "sub", "other");
    graft_through(&mut app);
    let said = app.message.clone().unwrap_or_default();
    assert!(
        said.starts_with("Graft stopped, nothing was moved: "),
        "{said}"
    );
    assert!(!said.contains("is left in"), "{said}");
    assert!(root.join("sub/c.rs").exists());
    assert!(closed.symlink_metadata().is_ok());
    assert!(all_names(&root.join("other")).is_empty());
    assert_eq!(app.current_path(), root.join("sub"));
}

/// Esc in the middle of the copy: what was copied is deleted, and the
/// branch stays. The big file is a hole on disk: only what is copied before
/// the Esc is ever written.
#[cfg(unix)]
#[test]
fn esc_during_a_graft_to_another_disk_undoes_the_copy() {
    let (tmp, mut app) = sample();
    let root = tmp.path().to_path_buf();
    create_dir_all(root.join("other")).unwrap();
    let big = std::fs::File::create(root.join("sub/big")).unwrap();
    big.set_len(2 << 30).unwrap();
    drop(big);
    app.apply(Command::Relog);
    app.graft_other_disk = true;

    graft(&mut app, &root, "sub", "other");
    press(&mut app, KeyCode::Char('y'));
    assert!(app.op.is_some(), "still copying");
    press(&mut app, KeyCode::Esc);
    while app.busy() {
        app.tick(Duration::from_millis(50));
    }
    let said = app.message.clone().unwrap_or_default();
    assert_eq!(said, "Graft stopped, nothing was moved: cancelled");
    assert!(root.join("sub/big").exists());
    assert!(root.join("sub/deep/a.rs").exists());
    assert!(all_names(&root.join("other")).is_empty());
}

/// A pipe cannot be copied: said before anything is asked.
#[cfg(unix)]
#[test]
fn a_graft_to_another_disk_refuses_a_special_file() {
    let (tmp, mut app) = sample();
    let root = tmp.path().to_path_buf();
    create_dir_all(root.join("other")).unwrap();
    let mode = nix::sys::stat::Mode::from_bits_truncate(0o600);
    nix::unistd::mkfifo(&root.join("sub/deep/pipe"), mode).unwrap();
    app.apply(Command::Relog);
    app.graft_other_disk = true;

    graft(&mut app, &root, "sub", "other");
    assert!(app.confirm.is_none());
    let said = app.message.clone().unwrap_or_default();
    assert!(said.contains("is a special file"), "{said}");
    assert!(all_names(&root.join("other")).is_empty());
}

#[test]
fn hidden_files_option() {
    let (tmp, mut app) = sample();
    write(tmp.path().join(".env"), "").unwrap();
    create_dir_all(tmp.path().join(".git")).unwrap();
    hide(&tmp.path().join(".env"));
    hide(&tmp.path().join(".git"));
    app.apply(Command::Relog);
    assert!(names(&app).contains(&".env".to_string()));

    let config = Config {
        options: Options {
            show_hidden: false,
            ..Options::default()
        },
        ..Config::default()
    };
    app.apply_config(&config).unwrap();
    assert_eq!(names(&app), ["a.rs", "b.txt"]);
    assert!(!app.rows.iter().any(|r| app.tree.node(r.id).name == ".git"));
}

#[cfg(unix)]
#[test]
fn at_prefix_skips_history_and_is_stripped() {
    let (_tmp, mut app) = sample();
    app.options.history_skip_at = true;
    press(&mut app, KeyCode::Char('x'));
    type_text(&mut app, "@echo secret");
    press(&mut app, KeyCode::Enter);
    let ext = app.external.take().unwrap();
    assert_eq!(ext.line, "echo secret");
    assert!(!app.history.contains_key("execute"));
}

#[test]
fn git_menu() {
    let (tmp, mut app) = sample();
    ctrl(&mut app, 'g');
    assert_eq!(app.sticky, MenuMode::Normal, "off by default");

    let config = Config {
        options: Options {
            git: true,
            ..Options::default()
        },
        ..Config::default()
    };
    app.apply_config(&config).unwrap();
    ctrl(&mut app, 'g');
    assert_eq!(app.message.as_deref(), Some("Not a Git repository"));

    let root = tmp.path();
    git::git_ok(root, &["init", "-q"]);
    git::git_ok(root, &["add", "a.rs"]);
    git::git_ok(root, &["commit", "-q", "-m", "first"]);
    write(root.join("a.rs"), "fn main() { changed() }\n").unwrap();

    // Diff of the current file, in the viewer.
    press(&mut app, KeyCode::Enter);
    ctrl(&mut app, 'g');
    assert_eq!(app.sticky, MenuMode::Git);
    press(&mut app, KeyCode::Char('d'));
    let v = app.viewer.as_ref().expect("diff shown");
    assert!(
        v.visible_lines(20)
            .iter()
            .any(|l| l.contains("+fn main() { changed() }"))
    );
    press(&mut app, KeyCode::Esc);

    // Graph of the whole repository, in git's colors but without its codes.
    ctrl(&mut app, 'g');
    press(&mut app, KeyCode::Char('g'));
    let v = app.viewer.as_ref().expect("graph shown");
    let lines = v.visible_lines(20);
    assert!(lines[0].starts_with("* ") && lines[0].contains("(HEAD -> "));
    assert!(lines[0].ends_with(" first"), "{lines:?}");
    assert!(
        lines
            .iter()
            .all(|l| !l.contains('\u{1b}') && !l.contains('·'))
    );
    assert!(v.colors_on);
    press(&mut app, KeyCode::Esc);

    // Status letters in the list, before and after Add.
    app.refresh_git();
    app.git_status.borrow_mut().settle();
    let a = app.current_path().join("a.rs");
    assert_eq!(app.git_status.borrow().marker(&a), Some(*b" M"));
    ctrl(&mut app, 'g');
    press(&mut app, KeyCode::Char('a'));
    assert_eq!(app.message.as_deref(), Some("Added a.rs"));
    std::thread::sleep(std::time::Duration::from_millis(600));
    app.refresh_git();
    app.git_status.borrow_mut().settle();
    assert_eq!(app.git_status.borrow().marker(&a), Some(*b"M "));

    // Commit goes to git's editor, in the repository.
    ctrl(&mut app, 'g');
    press(&mut app, KeyCode::Char('c'));
    let ext = app.external.take().expect("git commit");
    assert_eq!(ext.line, "git commit");
    assert!(ext.wait);

    // Esc closes the menu; Blame needs a file.
    ctrl(&mut app, 'g');
    press(&mut app, KeyCode::Esc);
    assert_eq!(app.sticky, MenuMode::Normal);
    assert!(app.viewer.is_none());
    press(&mut app, KeyCode::Esc);
    ctrl(&mut app, 'g');
    press(&mut app, KeyCode::Char('b'));
    assert_eq!(app.message.as_deref(), Some("Blame works on one file"));
}

#[test]
fn d_in_viewer_shows_the_git_diff() {
    use ratatui::{Terminal, backend::TestBackend};
    let (tmp, mut app) = sample();
    let config = Config {
        options: Options {
            git: true,
            ..Options::default()
        },
        ..Config::default()
    };
    app.apply_config(&config).unwrap();
    let root = tmp.path();
    git::git_ok(root, &["init", "-q"]);
    git::git_ok(root, &["add", "."]);
    git::git_ok(root, &["commit", "-q", "-m", "first"]);
    write(root.join("a.rs"), "fn main() {}\nfn new() {}\n").unwrap();
    app.apply(Command::Relog);
    app.refresh_git();
    app.git_status.borrow_mut().settle();

    // b.txt did not change: no diff.
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Char('v'));
    assert!(!app.can_diff(&app.viewer.as_ref().unwrap().path));
    ctrl(&mut app, 'd');
    let v = app.viewer.as_ref().unwrap();
    assert_eq!(v.note.as_deref(), Some("No changes since the last commit"));
    assert!(v.behind.is_none());
    press(&mut app, KeyCode::Esc);

    // a.rs changed: Ctrl+D shows the diff, Ctrl+D again the file, where it was.
    press(&mut app, KeyCode::Up);
    press(&mut app, KeyCode::Char('v'));
    app.viewer.as_mut().unwrap().top = 1;
    ctrl(&mut app, 'd');
    let v = app.viewer.as_ref().unwrap();
    assert_eq!(v.path, Path::new("git diff a.rs"));
    assert!(v.visible_lines(20).iter().any(|l| l == "+fn new() {}"));
    ctrl(&mut app, 'd');
    let v = app.viewer.as_ref().unwrap();
    assert!(v.on_disk && v.behind.is_none());
    assert_eq!(v.top, 1);
    // The footer spells the key out, since D alone is Dump.
    let mut term = Terminal::new(TestBackend::new(160, 24)).unwrap();
    term.draw(|f| crate::ui::draw(f, &mut app)).unwrap();
    let screen: String = term
        .backend()
        .buffer()
        .content()
        .iter()
        .map(|c| c.symbol())
        .collect();
    assert!(screen.contains("Ctrl+D diff"), "{screen}");

    // E in the diff edits the file; on return, the diff is new.
    ctrl(&mut app, 'd');
    press(&mut app, KeyCode::Char('e'));
    let ext = app.external.take().expect("editor");
    assert!(ext.file.is_some_and(|f| f.ends_with("a.rs")));
    write(root.join("a.rs"), "fn main() {}\nfn newer() {}\n").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(600));
    app.after_external(Ok(std::process::ExitStatus::default()));
    let v = app.viewer.as_ref().unwrap();
    assert!(v.behind.is_some(), "still in the diff");
    assert!(v.visible_lines(20).iter().any(|l| l == "+fn newer() {}"));

    // Esc closes both.
    press(&mut app, KeyCode::Esc);
    assert!(app.viewer.is_none());
}

#[test]
fn f2_picks_the_folder_in_a_tree() {
    let (tmp, mut app) = sample();
    let root = tmp.path().to_path_buf();
    // Copy of a.rs: the prompt asks for a folder.
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('c'));
    let typed = app.prompt.as_ref().unwrap().input.text.clone();
    press(&mut app, KeyCode::F(2));
    let picker = app.picker.as_ref().expect("tree open");
    assert_eq!(picker.pane().current_path(), root);

    // Esc goes back to the prompt as it was.
    press(&mut app, KeyCode::Esc);
    assert!(app.picker.is_none());
    assert_eq!(app.prompt.as_ref().unwrap().input.text, typed);

    // Enter puts the folder in the prompt, without copying yet.
    press(&mut app, KeyCode::F(2));
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Enter);
    assert!(app.picker.is_none());
    let prompt = app.prompt.as_ref().expect("still asking");
    assert_eq!(Path::new(&prompt.input.text), root.join("sub"));
    assert!(!root.join("sub/a.rs").exists());
    press(&mut app, KeyCode::Enter);
    assert!(app.op.is_some() || root.join("sub/a.rs").exists());
    while app.busy() {
        app.tick(std::time::Duration::from_millis(50));
    }
    assert!(root.join("sub/a.rs").exists());

    // Ctrl+B: only the folder changes, the file name stays.
    ctrl(&mut app, 't');
    ctrl(&mut app, 'b');
    press(&mut app, KeyCode::F(2));
    press(&mut app, KeyCode::Char('S'));
    press(&mut app, KeyCode::Enter);
    let text = &app.prompt.as_ref().unwrap().input.text;
    assert_eq!(Path::new(text), root.join("sub").join(shell::BATCH_FILE));

    // Not in prompts that take something else (Filespec): F2 does nothing.
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Char('f'));
    press(&mut app, KeyCode::F(2));
    assert!(app.picker.is_none());
}

#[test]
fn e_in_viewer_edits_and_reloads() {
    let (tmp, mut app) = sample();
    let file = tmp.path().join("a.rs");
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('v'));
    assert!(app.viewer.is_some());
    press(&mut app, KeyCode::Char('e'));
    let ext = app.external.take().expect("editor requested");
    assert!(ext.file.as_ref().is_some_and(|f| f.ends_with("a.rs")));
    assert_eq!(ext.cwd, tmp.path());

    // The "editor" changes the file; back in Xylem, the viewer shows it.
    write(&file, "one\ntwo\nthree\n").unwrap();
    app.after_external(Ok(std::process::ExitStatus::default()));
    let v = app.viewer.as_ref().expect("still viewing");
    assert_eq!(v.visible_lines(3), ["one", "two", "three"]);

    // Deleted by the editor: the viewer closes.
    press(&mut app, KeyCode::Char('e'));
    app.external.take().unwrap();
    std::fs::remove_file(&file).unwrap();
    app.after_external(Ok(std::process::ExitStatus::default()));
    assert!(app.viewer.is_none());
    assert!(
        app.message
            .as_deref()
            .unwrap()
            .starts_with("Cannot view file")
    );

    // The help is not a file: E there edits nothing.
    press(&mut app, KeyCode::F(1));
    press(&mut app, KeyCode::Char('e'));
    assert!(app.help.is_some() && app.external.is_none());
}

#[test]
fn f12_settings_save_and_apply() {
    let (tmp, mut app) = sample();
    let file = tmp.path().join("cfg/config.toml");
    app.config_file = Some(file.clone());
    write(tmp.path().join(".hidden"), "").unwrap();
    hide(&tmp.path().join(".hidden"));
    app.apply(Command::Relog);

    press(&mut app, KeyCode::F(12));
    assert!(app.settings.is_some());
    press(&mut app, KeyCode::PageDown);
    press(&mut app, KeyCode::Char('a')); // hide hidden files
    press(&mut app, KeyCode::F(3));
    assert!(app.settings.is_none());
    assert!(!app.options.show_hidden);
    assert!(
        !names(&app).contains(&".hidden".to_string()),
        "applied at once"
    );
    let (saved, err) = Config::load_from(&file);
    assert!(err.is_none());
    assert!(!saved.options.show_hidden);
}

#[test]
fn f1_on_the_reading_page_of_f12_opens_its_section() {
    let (_tmp, mut app) = sample();
    press(&mut app, KeyCode::F(12));
    assert_eq!(app.help_topic(), "configuration");
    press(&mut app, KeyCode::Char('5'));
    assert_eq!(app.help_topic(), "configuration#reading-time");
    press(&mut app, KeyCode::Esc);
    // In a book: the section of the ebooks.
    let (tmp, mut app) = sample();
    let path = tmp.path().join("book.fb2");
    std::fs::write(&path, crate::viewer::epub::fb2::test_books::book2()).unwrap();
    app.viewer = Some(Viewer::open(path, viewer::LoadOptions::view(1 << 20)).unwrap());
    assert_eq!(app.help_topic(), "viewer#ebooks");
}

#[test]
fn settings_esc_discards() {
    let (_tmp, mut app) = sample();
    press(&mut app, KeyCode::F(12));
    press(&mut app, KeyCode::Char('b'));
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Esc);
    assert!(app.settings.is_none());
    assert_eq!(app.options, Options::default());
}

/// A fake "default program" that copies the received file to `out/`.
fn fake_opener(tmp: &Path) -> (String, PathBuf) {
    let out = tmp.join("opened");
    fs::create_dir_all(&out).unwrap();
    (format!("cp -t {}", out.display()), out)
}

/// Runs the ongoing operation to the end, as the main loop would.
fn finish_op(app: &mut App) {
    while app.op.is_some() {
        app.tick(Duration::from_millis(30));
    }
}

/// How long a test waits for what a program started in the background
/// does: it is another process, and on a busy machine (the Windows runner
/// of the CI, where it is started through a shell) it took over the two
/// seconds this once was. Nothing waits this long when it works.
const BACKGROUND: Duration = Duration::from_secs(60);

/// Looks every 20 ms until `done` says so, or [`BACKGROUND`] is over.
fn wait_until(done: impl Fn() -> bool) -> bool {
    let started = std::time::Instant::now();
    loop {
        std::thread::sleep(Duration::from_millis(20));
        if done() {
            return true;
        }
        if started.elapsed() >= BACKGROUND {
            return false;
        }
    }
}

fn wait_for(path: &Path) -> bool {
    wait_until(|| path.exists())
}

/// Waits until `path` has exactly `text`: the opener runs in the
/// background and may have created the file without finishing it.
fn wait_for_text(path: &Path, text: &str) -> bool {
    wait_until(|| fs::read_to_string(path).is_ok_and(|t| t == text))
}

#[test]
fn o_opens_with_the_default_program() {
    let (tmp, mut app) = sample();
    let (opener, out) = fake_opener(tmp.path());
    app.options.opener = opener;
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('o'));
    assert_eq!(app.message.as_deref(), Some("Opened 1 file(s)"));
    assert!(wait_for(&out.join("a.rs")));

    ctrl(&mut app, 't');
    ctrl(&mut app, 'o');
    assert_eq!(app.message.as_deref(), Some("Opened 2 file(s)"));
    assert!(wait_for(&out.join("b.txt")));
}

#[test]
fn o_inside_archive_extracts_first() {
    let (tmp, mut app) = archive_setup();
    let (opener, out) = fake_opener(tmp.path());
    app.options.opener = opener;
    alt_f5(&mut app);
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('o'));
    finish_op(&mut app);
    assert!(wait_for_text(&out.join("README"), "leia-me"));
    // `main` removes the run's folder on exit. The test removes only its
    // file: the folder belongs to every test of this process, and one that
    // removed it would take it from under another that is about to write.
    let run = platform::run_dir_path(&platform::cache_dir().unwrap());
    let _ = fs::remove_file(run.join("README"));
}

#[test]
fn alt_c_in_tree_compares_the_branch() {
    let (_tmp, mut app) = compare_setup();
    alt(&mut app, 'c');
    let q = &app.confirm.as_ref().expect("compare question").question;
    assert!(q.starts_with("COMPARE branch"), "{q}");
}

#[test]
fn backspace_goes_to_parent_in_both_windows() {
    let (tmp, mut app) = sample();
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Backspace);
    assert_eq!(app.current(), ROOT);

    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.current_path(), tmp.path().join("sub"));
    press(&mut app, KeyCode::Backspace);
    assert_eq!(app.current(), ROOT);
    assert_eq!(app.focus, Focus::Files);
    assert_eq!(names(&app), ["a.rs", "b.txt"]);
}

/// Three files; "senha" appears in two of them, twice in the first.
fn search_setup() -> (tempfile::TempDir, App) {
    let tmp = crate::testing::tempdir();
    write(
        tmp.path().join("1.txt"),
        "linha\na SENHA aqui\noutra\nsenha de novo\n",
    )
    .unwrap();
    write(tmp.path().join("2.txt"), "nada a ver\n").unwrap();
    write(tmp.path().join("3.txt"), "\n\n\nsó a senha no fim\n").unwrap();
    let mut app = App::new(tmp.path().to_path_buf());
    press(&mut app, KeyCode::Enter);
    ctrl(&mut app, 't');
    (tmp, app)
}

fn viewer_space(app: &mut App) -> (String, Option<usize>) {
    press(app, KeyCode::Char(' '));
    let v = app.viewer.as_ref().unwrap();
    let name = v.path.file_name().unwrap().to_string_lossy().into_owned();
    (name, v.hit.map(|h| h.line))
}

#[test]
fn ctrl_s_then_ctrl_v_then_space_walks_the_hits() {
    let (_tmp, mut app) = search_setup();
    ctrl(&mut app, 's');
    let label = app.prompt.as_ref().unwrap().label.clone();
    assert_eq!(
        label,
        "SEARCH tagged, untag the rest (text+Unicode, ignore case): "
    );
    type_text(&mut app, "senha");
    press(&mut app, KeyCode::Enter);
    while app.busy() {
        app.tick(Duration::from_millis(50));
    }
    assert_eq!(tagged(&app), ["1.txt", "3.txt"], "2.txt was untagged");
    assert!(
        app.message
            .as_deref()
            .unwrap()
            .starts_with("2 of 3 tagged files contain")
    );

    // Ctrl+V and Space: uses the Ctrl+S term and goes across the files.
    ctrl(&mut app, 'v');
    assert_eq!(app.tagged_view.as_ref().unwrap().items.len(), 2);
    assert_eq!(viewer_space(&mut app), ("1.txt".into(), Some(1)));
    assert_eq!(viewer_space(&mut app), ("1.txt".into(), Some(3)));
    assert_eq!(viewer_space(&mut app), ("3.txt".into(), Some(3)));
    let (_, hit) = viewer_space(&mut app);
    assert_eq!(hit, Some(3), "no more hits: stays");
    assert!(
        app.viewer
            .as_ref()
            .unwrap()
            .note
            .as_deref()
            .unwrap()
            .contains("not found")
    );

    // Backwards goes back to the previous file.
    press(&mut app, KeyCode::Char('-'));
    let v = app.viewer.as_ref().unwrap();
    assert_eq!(v.path.file_name().unwrap(), "1.txt");
    assert_eq!(v.hit.map(|h| h.line), Some(3));
}

#[test]
fn ctrl_s_finds_utf16_and_takes_and_or_and_f4_cycles_the_modes() {
    let (tmp, mut app) = search_setup();
    let utf16: Vec<u8> = "\u{FEFF}uma SENHA em UTF-16\n"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    write(tmp.path().join("2.txt"), utf16).unwrap();
    ctrl(&mut app, 's');
    let label = |app: &App| app.prompt.as_ref().unwrap().label.clone();
    for want in ["text, ignore case", "hex", "text+Unicode, ignore case"] {
        press(&mut app, KeyCode::F(4));
        assert_eq!(
            label(&app),
            format!("SEARCH tagged, untag the rest ({want}): ")
        );
    }
    type_text(&mut app, "senha AND NOT (fim OR novo)");
    press(&mut app, KeyCode::Enter);
    while app.busy() {
        app.tick(Duration::from_millis(50));
    }
    assert_eq!(tagged(&app), ["2.txt"], "UTF-16, and neither fim nor novo");
}

#[test]
fn ctrl_v_next_prev_and_untag() {
    let (_tmp, mut app) = search_setup();
    ctrl(&mut app, 'v');
    let current = |app: &App| {
        let v = app.viewer.as_ref().unwrap();
        v.path.file_name().unwrap().to_string_lossy().into_owned()
    };
    assert_eq!(current(&app), "1.txt");
    press(&mut app, KeyCode::Char('n'));
    assert_eq!(current(&app), "2.txt");
    press(&mut app, KeyCode::Char('u'));
    app.handle_key(KeyEvent::new(KeyCode::End, KeyModifiers::ALT));
    assert_eq!(current(&app), "3.txt");
    press(&mut app, KeyCode::Char('n'));
    assert_eq!(
        app.viewer.as_ref().unwrap().note.as_deref(),
        Some("Last tagged file")
    );
    press(&mut app, KeyCode::Esc);
    assert!(app.viewer.is_none() && app.tagged_view.is_none());
    assert_eq!(tagged(&app), ["1.txt", "3.txt"]);
}

#[test]
fn viewer_find_takes_a_regex_with_f4() {
    let (tmp, mut app) = search_setup();
    write(
        tmp.path().join("1.txt"),
        "um\nfatura INV-000123 paga\ntrês\nfatura inv-000456 aberta\n",
    )
    .unwrap();
    press(&mut app, KeyCode::Char('v'));
    press(&mut app, KeyCode::Char('f'));
    let label = |app: &App| app.prompt.as_ref().unwrap().label.clone();
    press(&mut app, KeyCode::F(4));
    assert_eq!(label(&app), "FIND (regex, ignore case): ");
    type_text(&mut app, "inv-\\d{6}");
    press(&mut app, KeyCode::Enter);
    let hit = |app: &App| {
        let h = app.viewer.as_ref().unwrap().hit.unwrap();
        (h.line, h.start, h.end)
    };
    assert_eq!(hit(&app), (1, 7, 17));
    // Space goes on to the next match, with the same regex.
    press(&mut app, KeyCode::Char(' '));
    assert_eq!(hit(&app), (3, 7, 17));
    press(&mut app, KeyCode::Char(' '));
    let note = app.viewer.as_ref().unwrap().note.clone().unwrap();
    assert!(note.ends_with("not found"), "{note}");

    // The prompt opens in the mode it was left in; F4 goes on to hex and
    // back to text.
    press(&mut app, KeyCode::Char('f'));
    assert_eq!(label(&app), "FIND (regex, ignore case): ");
    press(&mut app, KeyCode::F(4));
    assert_eq!(label(&app), "FIND (hex): ");
    press(&mut app, KeyCode::F(4));
    assert_eq!(label(&app), "FIND (text, ignore case): ");
    press(&mut app, KeyCode::Esc);

    // A regex that cannot be read is said, and the viewer stays.
    press(&mut app, KeyCode::Char('f'));
    assert_eq!(label(&app), "FIND (regex, ignore case): ");
    for _ in 0..20 {
        press(&mut app, KeyCode::Backspace);
    }
    type_text(&mut app, "a(b");
    press(&mut app, KeyCode::Enter);
    let note = app.viewer.as_ref().unwrap().note.clone().unwrap();
    assert!(note.starts_with("Invalid regex: "), "{note}");
}

#[test]
fn ctrl_s_reads_as_text_a_regex_left_by_the_viewer() {
    let (_tmp, mut app) = search_setup();
    press(&mut app, KeyCode::Char('v'));
    press(&mut app, KeyCode::Char('f'));
    press(&mut app, KeyCode::F(4));
    type_text(&mut app, "s.nha");
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Esc);
    assert!(app.search.as_ref().unwrap().regex);
    ctrl(&mut app, 's');
    assert_eq!(
        app.prompt.as_ref().unwrap().label,
        "SEARCH tagged, untag the rest (text+Unicode, ignore case): "
    );
    let PromptKind::SearchTagged { spec } = &app.prompt.as_ref().unwrap().kind else {
        panic!("the prompt of Ctrl+S");
    };
    assert!(!spec.regex);
}

#[test]
fn viewer_find_prompt_and_options() {
    let (_tmp, mut app) = search_setup();
    press(&mut app, KeyCode::Char('v')); // only 1.txt
    press(&mut app, KeyCode::Char('f'));
    assert!(
        app.prompt
            .as_ref()
            .unwrap()
            .label
            .starts_with("FIND (text, ignore case)")
    );
    // F3 turns the direction, and back.
    press(&mut app, KeyCode::F(3));
    assert!(
        app.prompt
            .as_ref()
            .unwrap()
            .label
            .starts_with("FIND backward")
    );
    press(&mut app, KeyCode::F(3));
    assert!(app.prompt.as_ref().unwrap().label.starts_with("FIND ("));
    press(&mut app, KeyCode::F(2));
    assert!(app.prompt.as_ref().unwrap().label.contains("match case"));
    type_text(&mut app, "SENHA");
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.viewer.as_ref().unwrap().hit.map(|h| h.line), Some(1));
    // Case-sensitive, the "senha" on line 3 does not count.
    press(&mut app, KeyCode::Char(' '));
    assert_eq!(app.viewer.as_ref().unwrap().hit.map(|h| h.line), Some(1));

    // The term and options come back on the next Ctrl+S.
    press(&mut app, KeyCode::Esc);
    ctrl(&mut app, 's');
    let prompt = app.prompt.as_ref().unwrap();
    assert_eq!(prompt.input.text, "SENHA");
    assert!(prompt.label.contains("match case"));
}

#[test]
fn search_can_be_cancelled_and_needs_tags() {
    let (_tmp, mut app) = search_setup();
    ctrl(&mut app, 'u');
    ctrl(&mut app, 's');
    assert!(app.prompt.is_none());
    assert_eq!(app.message.as_deref(), Some("No tagged files"));
    ctrl(&mut app, 'v');
    assert!(app.viewer.is_none());
}

#[test]
fn searches_inside_archives() {
    let (_tmp, mut app) = archive_setup();
    alt_f5(&mut app);
    app.apply(Command::Branch);
    ctrl(&mut app, 't');
    ctrl(&mut app, 's');
    type_text(&mut app, "fn a");
    press(&mut app, KeyCode::Enter);
    while app.busy() {
        app.tick(Duration::from_millis(50));
    }
    assert_eq!(tagged(&app), ["a.rs"]);
}

fn treespec_setup() -> (tempfile::TempDir, App, String) {
    let tmp = crate::testing::tempdir();
    for d in ["Docs/rust/src", "Docs/notes", "downloads"] {
        create_dir_all(tmp.path().join(d)).unwrap();
    }
    write(tmp.path().join("Docs/rust/src/main.rs"), "").unwrap();
    let app = App::new(tmp.path().to_path_buf());
    let root = tmp.path().to_string_lossy().into_owned();
    (tmp, app, root)
}

/// `/` in the expected text becomes the platform's separator.
fn sep(text: String) -> String {
    text.replace('/', std::path::MAIN_SEPARATOR_STR)
}

fn current_name(app: &App) -> String {
    app.tree
        .node(app.current())
        .name
        .to_string_lossy()
        .into_owned()
}

#[test]
fn treespec_navigates_while_typing() {
    let (_tmp, mut app, _root) = treespec_setup();
    press(&mut app, KeyCode::Char('\\'));
    assert_eq!(
        app.prompt.as_ref().unwrap().input.text,
        "",
        "empty: nothing to delete before typing"
    );
    type_text(&mut app, "do");
    assert_eq!(current_name(&app), "Docs", "cursor follows the typing");
    type_text(&mut app, "/");
    assert_eq!(app.prompt.as_ref().unwrap().input.text, sep("Docs/".into()));
    type_text(&mut app, "r\\s");
    assert_eq!(
        app.prompt.as_ref().unwrap().input.text,
        sep("Docs/rust/s".into())
    );
    assert_eq!(current_name(&app), "src");
    press(&mut app, KeyCode::Enter);
    assert!(app.prompt.is_none());
    assert_eq!(current_name(&app), "src");
    assert_eq!(names(&app), ["main.rs"]);
}

#[test]
fn treespec_ctrl_left_goes_up_a_folder_and_ctrl_right_comes_back() {
    let (_tmp, mut app, root) = treespec_setup();
    let ctrl_key = |app: &mut App, code| app.handle_key(KeyEvent::new(code, KeyModifiers::CONTROL));
    let text = |app: &App| app.prompt.as_ref().unwrap().input.text.clone();
    press(&mut app, KeyCode::Char('\\'));
    type_text(&mut app, "Docs/rust/sr");
    let typed = text(&app);
    assert_eq!(current_name(&app), "src");

    ctrl_key(&mut app, KeyCode::Left);
    assert_eq!(text(&app), sep("Docs/rust/".into()));
    assert_eq!(current_name(&app), "rust", "the tree follows");
    ctrl_key(&mut app, KeyCode::Left);
    assert_eq!(text(&app), sep("Docs/".into()));
    assert_eq!(current_name(&app), "Docs");

    ctrl_key(&mut app, KeyCode::Right);
    assert_eq!(text(&app), sep("Docs/rust/".into()));
    ctrl_key(&mut app, KeyCode::Right);
    assert_eq!(text(&app), typed, "back to what was typed");
    assert_eq!(current_name(&app), "src");
    ctrl_key(&mut app, KeyCode::Right);
    assert_eq!(text(&app), typed, "nothing more to bring back");

    // Typing after going up starts a new path.
    ctrl_key(&mut app, KeyCode::Left);
    ctrl_key(&mut app, KeyCode::Left);
    type_text(&mut app, "no");
    assert_eq!(current_name(&app), "notes");
    ctrl_key(&mut app, KeyCode::Right);
    assert_eq!(text(&app), sep("Docs/no".into()));

    // Above where it was opened, the whole path.
    ctrl_key(&mut app, KeyCode::Char('u'));
    assert_eq!(text(&app), "");
    ctrl_key(&mut app, KeyCode::Left);
    let parent = std::path::Path::new(&root).parent().unwrap();
    let mut parent = parent.to_string_lossy().into_owned();
    if !parent.ends_with(std::path::MAIN_SEPARATOR) {
        parent.push(std::path::MAIN_SEPARATOR);
    }
    assert_eq!(text(&app), parent);

    // At the root of the file system there is nothing to take off.
    ctrl_key(&mut app, KeyCode::Char('u'));
    type_text(&mut app, std::path::MAIN_SEPARATOR_STR);
    let top = text(&app);
    if std::path::Path::new(&top).parent().is_none() {
        ctrl_key(&mut app, KeyCode::Left);
        assert_eq!(text(&app), top);
    }
    press(&mut app, KeyCode::Esc);
    assert_eq!(app.current(), ROOT);
}

#[test]
fn treespec_tab_cycles_and_esc_returns() {
    let (_tmp, mut app, _root) = treespec_setup();
    press(&mut app, KeyCode::Char('\\'));
    type_text(&mut app, "do");
    press(&mut app, KeyCode::Tab);
    assert_eq!(app.prompt.as_ref().unwrap().input.text, "Docs");
    press(&mut app, KeyCode::Tab);
    assert_eq!(current_name(&app), "downloads");
    press(&mut app, KeyCode::BackTab);
    assert_eq!(current_name(&app), "Docs");
    press(&mut app, KeyCode::Esc);
    assert!(app.prompt.is_none());
    assert_eq!(app.current(), ROOT, "back to where it started");
}

#[test]
fn treespec_outside_the_tree_logs() {
    let (_tmp, mut app, _root) = treespec_setup();
    let other = crate::testing::tempdir();
    press(&mut app, KeyCode::Char('\\'));
    ctrl(&mut app, 'u');
    type_text(&mut app, other.path().to_str().unwrap());
    press(&mut app, KeyCode::Enter);
    assert_eq!(
        app.tree.path(ROOT),
        dunce::canonicalize(other.path()).unwrap()
    );
}

#[test]
fn treespec_in_branch_goes_to_the_file() {
    let (_tmp, mut app, _root) = treespec_setup();
    app.apply(Command::Branch);
    assert_eq!(names(&app), ["main.rs"]);
    press(&mut app, KeyCode::Char('\\'));
    assert!(app.prompt.is_none());
    assert_eq!(app.view, FileView::Dir);
    assert_eq!(current_name(&app), "src");
    assert_eq!(app.file(app.selected_file().unwrap()).name, "main.rs");
}

#[test]
fn shift_letter_jumps_instead_of_running_commands() {
    let (_tmp, mut app, _root) = treespec_setup();
    app.handle_key(KeyEvent::new(KeyCode::Char('D'), KeyModifiers::SHIFT));
    assert_eq!(current_name(&app), "Docs");
    app.handle_key(KeyEvent::new(KeyCode::Char('D'), KeyModifiers::SHIFT));
    assert_eq!(current_name(&app), "downloads");
    // Lowercase is still a command (d = Delete).
    press(&mut app, KeyCode::Char('d'));
    assert!(app.confirm.is_some());
}

#[test]
fn alt_k_chooses_what_to_show() {
    let (_tmp, mut app) = sample();
    alt(&mut app, 'k');
    press(&mut app, KeyCode::Char('b'));
    let q = &app.confirm.as_ref().expect("asks again").question;
    assert!(q.contains("per branch"), "{q}");
    press(&mut app, KeyCode::Char('t'));
    press(&mut app, KeyCode::Char('c'));
    assert!(app.confirm.is_none());
    assert_eq!(
        app.kbyte,
        Kbyte {
            show: KbyteShow::Count,
            tagged_only: true,
            branch: true
        }
    );
    alt(&mut app, 'k');
    press(&mut app, KeyCode::Char('p'));
    assert_eq!(app.kbyte.show, KbyteShow::Percent);
    alt(&mut app, 'k');
    press(&mut app, KeyCode::Char('n'));
    assert_eq!(app.kbyte.show, KbyteShow::None);
}

#[test]
fn alt_u_opens_the_usage_view() {
    let (_tmp, mut app) = sample();
    alt(&mut app, 'u');
    while app.busy() {
        app.tick(Duration::from_millis(50));
    }
    let active = app.active;
    let pane = &mut app.panes[active];
    let (tree, view) = (&pane.tree, pane.usage.as_mut().expect("open"));
    let names: Vec<String> = view.rows(tree).into_iter().map(|r| r.name).collect();
    // sub (c.rs and deep/a.rs) is the largest on disk only by blocks; by
    // the apparent size, a.rs (13 bytes) wins.
    assert!(names.contains(&"sub".to_string()) && names.contains(&"a.rs".to_string()));
    view.apparent = true;
    assert_eq!(view.rows(tree)[0].name, "a.rs");
    // Into "sub", and from there to the tree.
    view.order = crate::usage::Order::Name;
    let at = view
        .rows(tree)
        .iter()
        .position(|r| r.name == "sub")
        .unwrap();
    view.list.select(Some(at));
    press(&mut app, KeyCode::Enter);
    let pane = &mut app.panes[app.active];
    let dir = pane.usage.as_ref().unwrap().dir;
    assert_eq!(pane.tree.node(dir).name, "sub");
    press(&mut app, KeyCode::Char('\\'));
    assert!(app.usage.is_none());
    assert_eq!(app.current_path().file_name().unwrap(), "sub");
    alt(&mut app, 'u');
    while app.busy() {
        app.tick(Duration::from_millis(50));
    }
    press(&mut app, KeyCode::Esc);
    assert!(app.usage.is_none());
}

#[test]
fn alt_q_quits_remembering_the_directory() {
    let (tmp, mut app) = sample();
    press(&mut app, KeyCode::Down);
    alt(&mut app, 'q');
    assert!(
        app.confirm
            .as_ref()
            .unwrap()
            .question
            .starts_with("Quit Xylem and change to")
    );
    press(&mut app, KeyCode::Char('y'));
    assert!(app.should_quit);
    assert_eq!(
        app.quit_dir.as_deref(),
        Some(tmp.path().join("sub").as_path())
    );

    // Normal Q does not change the directory.
    let (_tmp, mut app) = sample();
    press(&mut app, KeyCode::Char('q'));
    press(&mut app, KeyCode::Char('y'));
    assert!(app.should_quit && app.quit_dir.is_none());
}

#[test]
fn filespec_with_size_and_date_in_configured_order() {
    let (tmp, mut app) = sample();
    write(tmp.path().join("big.bin"), vec![0u8; 5000]).unwrap();
    app.apply(Command::Relog);
    press(&mut app, KeyCode::Char('f'));
    answer_prompt(&mut app, ">s4K");
    assert_eq!(names(&app), ["big.bin"]);

    app.options.date_format = DateFormat::Dmy;
    let today = chrono::Local::now().format("%d/%m/%Y").to_string();
    press(&mut app, KeyCode::Char('f'));
    answer_prompt(&mut app, &format!("*.rs,={today}"));
    assert_eq!(names(&app), ["a.rs"]);
    press(&mut app, KeyCode::Char('f'));
    answer_prompt(&mut app, "<TODAY");
    assert!(names(&app).is_empty());
}

#[test]
fn ctrl_f7_f8_f9_tag_the_branch() {
    let (_tmp, mut app) = sample();
    app.apply(Command::ExpandAll);
    let fkey =
        |app: &mut App, n| app.handle_key(KeyEvent::new(KeyCode::F(n), KeyModifiers::CONTROL));
    let all_tagged = |app: &App| -> usize {
        app.logged_matching_files()
            .iter()
            .filter(|&&f| app.file(f).tagged)
            .count()
    };
    press(&mut app, KeyCode::Down); // sub
    fkey(&mut app, 7);
    assert_eq!(all_tagged(&app), 2, "sub/c.rs and sub/deep/a.rs");
    assert!(app.message.as_deref().unwrap().starts_with("2 of 2"));
    press(&mut app, KeyCode::Up);
    fkey(&mut app, 9);
    assert_eq!(
        all_tagged(&app),
        2,
        "root's 2 files now tagged, sub's untagged"
    );
    fkey(&mut app, 8);
    assert_eq!(all_tagged(&app), 0);
}

#[test]
fn f7_autoview_follows_the_cursor() {
    let (_tmp, mut app) = sample();
    press(&mut app, KeyCode::F(7));
    assert_eq!(app.focus, Focus::Files);
    let shown = |app: &App| app.autoview.as_ref().unwrap().visible_lines(1)[0].clone();
    assert_eq!(shown(&app), "fn main() {}");
    press(&mut app, KeyCode::Down);
    assert_eq!(shown(&app), "b");
    // The files window commands remain valid.
    press(&mut app, KeyCode::Char('t'));
    assert_eq!(tagged(&app), ["b.txt"]);
    app.handle_key(KeyEvent::new(KeyCode::Down, KeyModifiers::SHIFT));
    assert!(app.autoview.is_some());
    press(&mut app, KeyCode::F(7));
    assert!(app.autoview.is_none());
    assert_eq!(app.focus, Focus::Files);
}

#[test]
fn autoview_shows_a_gz_decompressed() {
    let tmp = crate::testing::tempdir();
    std::fs::write(
        tmp.path().join("app.log.gz"),
        crate::decompress::test_util::gz(b"hello log\n"),
    )
    .unwrap();
    let mut app = App::new(tmp.path().to_path_buf());
    press(&mut app, KeyCode::F(7));
    let v = app.autoview.as_ref().unwrap();
    assert_eq!(v.visible_lines(1)[0], "hello log");
}

#[test]
fn v_on_a_gz_shows_hex_when_viewer_decompress_is_off() {
    let tmp = crate::testing::tempdir();
    std::fs::write(
        tmp.path().join("app.log.gz"),
        crate::decompress::test_util::gz(b"hello log\n"),
    )
    .unwrap();
    let mut app = App::new(tmp.path().to_path_buf());
    app.options.viewer_decompress = false;
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('v'));
    let v = app.viewer.as_ref().unwrap();
    assert_eq!(v.mode, crate::viewer::ViewMode::Hex);
}

#[test]
fn v_reads_at_most_viewer_limit() {
    let tmp = crate::testing::tempdir();
    std::fs::write(tmp.path().join("big.txt"), "a".repeat(2 << 20)).unwrap();
    let mut app = App::new(tmp.path().to_path_buf());
    app.viewer_limit = 1 << 20;
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('v'));
    let v = app.viewer.as_ref().unwrap();
    assert!(v.truncated());
    assert_eq!(v.limit(), 1 << 20);
}

#[test]
fn n_sets_new_dates() {
    use chrono::{Datelike, Timelike};
    let (tmp, mut app) = sample();
    app.options.date_format = DateFormat::Dmy;
    let mtime = |p: &str| {
        chrono::DateTime::<chrono::Local>::from(
            fs::metadata(tmp.path().join(p))
                .unwrap()
                .modified()
                .unwrap(),
        )
    };
    let before = mtime("a.rs");

    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('n'));
    let prompt = app.prompt.as_ref().unwrap();
    assert!(prompt.label.starts_with("NEW DATE for a.rs"));
    // The clock's date and time, not the file's, offered: typing replaces it.
    let now = chrono::Local::now();
    let around =
        [now, now - chrono::Duration::minutes(1)].map(|t| t.format("%d/%m/%Y %H:%M").to_string());
    assert!(around.contains(&prompt.input.text), "{}", prompt.input.text);
    assert!(prompt.input.is_offered());
    let _ = before;
    type_text(&mut app, "01/02/2020 13:45");
    press(&mut app, KeyCode::Enter);
    let after = mtime("a.rs");
    assert_eq!((after.year(), after.month(), after.day()), (2020, 2, 1));
    assert_eq!((after.hour(), after.minute()), (13, 45));

    // Tagged files, date only: each keeps its time.
    ctrl(&mut app, 't');
    let b_time = mtime("b.txt").time();
    ctrl(&mut app, 'n');
    answer_prompt(&mut app, "2019-03-04");
    assert_eq!(mtime("b.txt").date_naive().to_string(), "2019-03-04");
    assert_eq!(mtime("b.txt").time().minute(), b_time.minute());
    assert!(
        app.message
            .as_deref()
            .unwrap()
            .starts_with("New date set on 2 of 2")
    );

    press(&mut app, KeyCode::Char('n'));
    answer_prompt(&mut app, "ontem");
    assert!(app.message.as_deref().unwrap().starts_with("Invalid date"));

    // In the tree, the directory's date.
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Char('n'));
    answer_prompt(&mut app, "2018-01-01");
    assert_eq!(mtime("sub").date_naive().to_string(), "2018-01-01");
}

#[cfg(unix)]
#[test]
fn ctrl_b_writes_a_batch_file() {
    let (tmp, mut app) = sample();
    press(&mut app, KeyCode::Enter);
    ctrl(&mut app, 't');
    ctrl(&mut app, 'b');
    assert_eq!(
        app.prompt.as_ref().unwrap().input.text,
        tmp.path().join("xy-batch.sh").to_str().unwrap()
    );
    press(&mut app, KeyCode::Enter);
    type_text(&mut app, "wc -c %f");
    press(&mut app, KeyCode::Enter);
    let script = tmp.path().join("xy-batch.sh");
    let text = fs::read_to_string(&script).unwrap();
    let a = tmp.path().join("a.rs");
    assert!(text.starts_with("#!/bin/sh\n"));
    assert!(text.contains(&format!("wc -c '{}'\n", a.display())));
    assert_eq!(
        fs::metadata(&script).unwrap().permissions().mode() & 0o111,
        0o111
    );
    assert!(
        names(&app).contains(&"xy-batch.sh".to_string()),
        "list refreshed"
    );

    // Data list, and does not overwrite.
    ctrl(&mut app, 'b');
    answer_prompt(&mut app, "lista.csv");
    type_text(&mut app, "%N;%S");
    press(&mut app, KeyCode::Enter);
    assert_eq!(
        fs::read_to_string(tmp.path().join("lista.csv")).unwrap(),
        "a.rs;13\nb.txt;1\n"
    );
    ctrl(&mut app, 'b');
    answer_prompt(&mut app, "lista.csv");
    assert!(app.message.as_deref().unwrap().ends_with("already exists"));
}

#[test]
fn f5_creates_archives_with_relative_paths() {
    let (tmp, mut app) = sample();
    app.apply(Command::Branch);
    ctrl(&mut app, 't');
    app.handle_key(KeyEvent::new(KeyCode::F(5), KeyModifiers::CONTROL));
    // Empty, and F2 offers the name of the folder.
    assert_eq!(app.prompt.as_ref().unwrap().input.text, "");
    press(&mut app, KeyCode::F(2));
    let prompt = app.prompt.as_ref().unwrap();
    let root_name = tmp
        .path()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    assert!(prompt.input.text.ends_with(&format!("{root_name}.tar.gz")));
    answer_prompt(&mut app, "pack.zip");
    assert!(
        app.message
            .as_deref()
            .unwrap()
            .starts_with("Archived 4 files"),
        "{:?}",
        app.message
    );

    let mut r = archive::Reader::open(&tmp.path().join("pack.zip")).unwrap();
    let mut names: Vec<String> = r
        .list()
        .unwrap()
        .iter()
        .map(|e| archive::entry_name(&e.path))
        .collect();
    names.sort();
    assert_eq!(names, ["a.rs", "b.txt", "sub/c.rs", "sub/deep/a.rs"]);

    // Does not overwrite without asking.
    app.handle_key(KeyEvent::new(KeyCode::F(5), KeyModifiers::CONTROL));
    answer_prompt(&mut app, "pack.zip");
    assert!(app.confirm.as_ref().unwrap().question.contains("REPLACE"));
}

#[test]
fn info_avail_and_stats_screens() {
    let (_tmp, mut app) = sample();
    let first_line = |app: &App| app.viewer.as_ref().unwrap().visible_lines(1)[0].clone();

    alt(&mut app, 'i');
    assert!(first_line(&app).starts_with("INFO "));
    let text = app.viewer.as_ref().unwrap().visible_lines(40).join("\n");
    assert!(
        text.contains("directory") && text.contains("LOGGED"),
        "{text}"
    );
    press(&mut app, KeyCode::Esc);

    press(&mut app, KeyCode::Enter);
    alt(&mut app, 'i');
    let text = app.viewer.as_ref().unwrap().visible_lines(40).join("\n");
    assert!(text.contains("a.rs") && text.contains("13 bytes"), "{text}");
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Esc);

    press(&mut app, KeyCode::Char('a'));
    assert!(first_line(&app).starts_with("AVAIL"));
    press(&mut app, KeyCode::Esc);

    press(&mut app, KeyCode::Char('?'));
    let text = app.viewer.as_ref().unwrap().visible_lines(20).join("\n");
    assert!(text.contains("Logged") && text.contains("Tagged"), "{text}");
    let text = app.viewer.as_ref().unwrap().visible_lines(60).join("\n");
    assert!(
        text.contains("SYSTEM") && text.contains("XYLEM") && text.contains("Version"),
        "{text}"
    );
}

#[test]
#[cfg(unix)]
fn statistics_count_the_disk_as_the_panel_does() {
    let (tmp, mut app) = sample();
    let sub = app.tree.find(&tmp.path().join("sub")).unwrap();
    app.tree.scan(sub);
    // One plain disk: the one line, everything.
    let logged = |app: &App| {
        let text = app.stats_text();
        text.lines()
            .skip_while(|l| !l.trim_start().starts_with("Logged"))
            .take(2)
            .map(str::to_string)
            .collect::<Vec<_>>()
    };
    let lines = logged(&app);
    assert!(lines[0].contains("2 dirs, 3 files, 15 bytes"), "{lines:?}");
    assert!(!lines[1].contains("all logged"), "{lines:?}");
    // A hard link: the disk counts it once, as the panel does, then all of it.
    std::fs::hard_link(tmp.path().join("a.rs"), tmp.path().join("link.rs")).unwrap();
    app.tree.rescan(ROOT);
    let lines = logged(&app);
    assert!(lines[0].contains("4 files, 15 bytes on "), "{lines:?}");
    assert!(
        lines[1].contains("all logged: 2 dirs, 4 files, 28 bytes"),
        "{lines:?}"
    );
}

#[test]
fn slash_also_opens_treespec() {
    let (_tmp, mut app, root) = treespec_setup();
    press(&mut app, KeyCode::Char('/'));
    assert_eq!(app.prompt.as_ref().unwrap().input.text, "");
    // F2: the directory it was opened in, as a whole path.
    press(&mut app, KeyCode::F(2));
    assert_eq!(
        app.prompt.as_ref().unwrap().input.text,
        sep(format!("{root}/"))
    );
    type_text(&mut app, "dow");
    assert_eq!(current_name(&app), "downloads");
    press(&mut app, KeyCode::Esc);
    // "?" still shows the statistics ("/" in the viewer still searches text).
    press(&mut app, KeyCode::Char('?'));
    assert!(app.viewer.is_some(), "? still shows statistics");
}

#[test]
fn test_alt_x_opens_terminal() {
    let (_tmp, mut app) = sample();
    assert!(!app.terminal_focus);
    alt(&mut app, 'x');
    assert!(
        app.terminal_focus,
        "terminal_focus should be true after alt+x"
    );
    assert!(app.terminal.is_some(), "terminal should be spawned");
}

#[test]
fn test_clipboard_copy_tree_dir() {
    let (tmp, mut app) = sample();
    assert_eq!(app.focus, Focus::Tree);
    press(&mut app, KeyCode::Char('y'));
    let msg = app.message.expect("message expected after y in tree");
    assert!(msg.starts_with("Copied to clipboard:"), "{msg}");
    let path = tmp.path().to_string_lossy();
    assert!(msg.contains(path.as_ref()), "{msg}");
    let copied = crate::clipboard::copied().expect("nothing copied");
    assert_eq!(msg, format!("Copied to clipboard: {copied}"));
}

#[test]
fn test_clipboard_copy_file() {
    let (_tmp, mut app) = sample();
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.focus, Focus::Files);
    // Ctrl+Insert also works
    app.handle_key(KeyEvent::new(KeyCode::Insert, KeyModifiers::CONTROL));
    let msg = app
        .message
        .expect("message expected after Ctrl+Insert in files");
    assert!(msg.starts_with("Copied to clipboard:"), "{msg}");
    assert!(msg.ends_with("a.rs"), "{msg}");
    let copied = crate::clipboard::copied().expect("nothing copied");
    assert_eq!(msg, format!("Copied to clipboard: {copied}"));
}

#[test]
fn h_checks_the_file_against_a_hash_pasted_or_found_beside_it() {
    let (tmp, mut app) = sample();
    press(&mut app, KeyCode::Enter);
    let hash = crate::checksum::hex(
        &crate::checksum::of_file(
            &tmp.path().join("a.rs"),
            crate::checksum::Algo::Sha256,
            &|_| (),
            &|| false,
        )
        .unwrap(),
    );
    let check = |app: &mut App, pasted: &str| {
        press(app, KeyCode::Char('h'));
        assert!(app.prompt.is_some(), "the prompt of the hash");
        answer_prompt(app, pasted);
        while app.busy() {
            app.tick(Duration::from_millis(20));
        }
        app.message.clone().unwrap_or_default()
    };
    // Pasted: in upper case and with spaces around, it is the same hash.
    assert_eq!(
        check(&mut app, &format!("  {}\n", hash.to_uppercase())),
        format!("a.rs MATCHES the value pasted: SHA-256 {hash}")
    );
    let other = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
    assert_eq!(
        check(&mut app, other),
        format!("a.rs DOES NOT MATCH the value pasted: its SHA-256 is {hash}, not {other}")
    );
    // What is not a hash is said, and nothing is read.
    assert_eq!(check(&mut app, "$(rm -rf ~)"), crate::checksum::NOT_A_HASH);
    assert_eq!(check(&mut app, &"a".repeat(32)), crate::checksum::MD5);
    // Nothing pasted and no checksum file: the hash is shown and copied.
    assert_eq!(
        check(&mut app, ""),
        format!("SHA-256 of a.rs, copied to the clipboard: {hash}")
    );
    assert_eq!(crate::clipboard::copied().as_deref(), Some(hash.as_str()));
    // With a checksum file in the folder, Enter alone checks against it.
    write(
        tmp.path().join("SHA256SUMS"),
        format!("{other}  b.txt\n{hash}  a.rs\n"),
    )
    .unwrap();
    assert_eq!(
        check(&mut app, ""),
        format!("a.rs MATCHES SHA256SUMS: SHA-256 {hash}")
    );
    write(tmp.path().join("a.rs.sha256"), format!("{other}\n")).unwrap();
    assert!(check(&mut app, "").starts_with("a.rs DOES NOT MATCH a.rs.sha256"));
}

#[test]
fn alt_y_copies_the_path_in_the_form_chosen() {
    let (tmp, mut app) = sample();
    press(&mut app, KeyCode::Enter);
    alt(&mut app, 'y');
    // A title and the six forms of a file of this machine: no tagged files.
    let menu = app.context_menu.as_ref().expect("the menu of forms");
    assert_eq!(menu.lines.len(), 7);
    assert!(matches!(&menu.lines[2], MenuLine::Run { label, key, .. }
        if label.starts_with("The name") && label.ends_with("a.rs") && key == "2"));
    press(&mut app, KeyCode::Char('2'));
    assert!(app.context_menu.is_none());
    assert_eq!(crate::clipboard::copied().as_deref(), Some("a.rs"));
    assert_eq!(app.message.as_deref(), Some("Copied to clipboard: a.rs"));

    let copy = |app: &mut App, key: char| {
        alt(app, 'y');
        press(app, KeyCode::Char(key));
        crate::clipboard::copied().expect("nothing copied")
    };
    let dir = tmp.path().to_string_lossy().into_owned();
    assert_eq!(copy(&mut app, '3'), dir);
    assert_eq!(copy(&mut app, '4'), "a.rs");
    let url = copy(&mut app, '6');
    assert!(
        url.starts_with("file:///") && url.ends_with("/a.rs"),
        "{url}"
    );

    // With tagged files, the same forms for all of them, under letters.
    ctrl(&mut app, 't');
    alt(&mut app, 'y');
    let menu = app.context_menu.as_ref().unwrap();
    assert_eq!(menu.lines.len(), 14);
    assert!(matches!(&menu.lines[7], MenuLine::Title(t) if t.starts_with("The 2 tagged files")));
    press(&mut app, KeyCode::Char('b'));
    let names = crate::clipboard::copied().unwrap();
    assert_eq!(names, "a.rs\nb.txt");
    assert_eq!(app.message.as_deref(), Some("Copied 2 paths to clipboard"));
    // In quotes they go on one line, for a command.
    let quoted = copy(&mut app, 'e');
    assert!(!quoted.contains('\n'), "{quoted}");
    if cfg!(unix) {
        assert!(
            quoted.starts_with('\'') && quoted.contains("a.rs' '"),
            "{quoted}"
        );
    }
}

#[test]
fn test_clipboard_copy_tagged() {
    let (_tmp, mut app) = sample();
    press(&mut app, KeyCode::Enter);
    // No tagged files initially
    ctrl(&mut app, 'y');
    assert_eq!(app.message.as_deref(), Some("No tagged files to copy"));

    // Tag the file under cursor
    press(&mut app, KeyCode::Char('t'));
    ctrl(&mut app, 'y');
    let msg = app.message.expect("message expected after Ctrl+Y");
    assert_eq!(msg, "Copied 1 path to clipboard");
    let copied = crate::clipboard::copied().expect("nothing copied");
    assert!(
        copied.ends_with("a.rs") && !copied.contains('\n'),
        "{copied}"
    );
}

#[test]
fn test_clipboard_viewer_copy() {
    let (_tmp, mut app) = sample();
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('v'));
    assert!(app.viewer.is_some());
    press(&mut app, KeyCode::Char('y'));
    let note = app
        .viewer
        .as_ref()
        .unwrap()
        .note
        .as_ref()
        .expect("viewer note");
    assert!(note.starts_with("Copied to clipboard:"), "{note}");
    assert!(note.ends_with("a.rs"), "{note}");
    let copied = crate::clipboard::copied().expect("nothing copied");
    assert_eq!(*note, format!("Copied to clipboard: {copied}"));
}

#[test]
fn test_bookmark_set_and_quick_jump() {
    let (_tmp, mut app) = sample();
    let root = app.current_path();
    let deep = root.join("sub/deep");

    // Navigate into sub/deep
    assert!(app.goto(&deep));
    assert_eq!(app.current_path(), deep);

    // Press Ctrl+F11 to bookmark current directory
    app.handle_key(KeyEvent::new(KeyCode::F(11), KeyModifiers::CONTROL));
    assert!(app.prompt.as_ref().unwrap().is_bookmark_set());

    // Assign key 'd'
    press(&mut app, KeyCode::Char('d'));
    assert!(app.prompt.is_none());
    assert_eq!(app.bookmarks["d"].path, deep);

    // Go back to root
    assert!(app.goto(&root));
    assert_eq!(app.current_path(), root);

    // Quick jump with single quote (')
    press(&mut app, KeyCode::Char('\''));
    assert!(app.prompt.as_ref().unwrap().is_bookmark_jump());

    // Press 'd' -> jumps immediately to sub/deep
    press(&mut app, KeyCode::Char('d'));
    assert!(app.prompt.is_none());
    assert_eq!(app.current_path(), deep);
}

#[test]
fn test_bookmark_jump_outside_tree() {
    let (_tmp, mut app) = sample();
    let other = crate::testing::tempdir();
    let other_path = dunce::canonicalize(other.path()).unwrap();

    app.set_bookmark("o".into(), other_path.clone());

    // Jump with ' followed by o
    press(&mut app, KeyCode::Char('\''));
    press(&mut app, KeyCode::Char('o'));

    assert_eq!(app.current_path(), other_path);
}

#[test]
fn test_bookmark_jump_nonexistent_directory() {
    let (_tmp, mut app) = sample();
    let root = app.current_path();

    app.set_bookmark("z".into(), PathBuf::from("/nonexistent/directory/xyz"));

    press(&mut app, KeyCode::Char('\''));
    press(&mut app, KeyCode::Char('z'));

    assert_eq!(app.current_path(), root);
    assert!(app.message.as_ref().unwrap().contains("Cannot jump to"));
}

#[test]
fn test_bookmarks_manager_navigation_and_delete() {
    let (_tmp, mut app) = sample();
    let root = app.current_path();
    let deep = root.join("sub/deep");

    app.set_bookmark("1".into(), root.clone());
    app.set_bookmark("2".into(), deep.clone());

    // Open bookmarks with F11
    press(&mut app, KeyCode::F(11));
    assert!(app.bookmarks_view.is_some());
    assert_eq!(app.bookmarks_view.as_ref().unwrap().selected, 0);

    // Navigate down
    press(&mut app, KeyCode::Down);
    assert_eq!(app.bookmarks_view.as_ref().unwrap().selected, 1);

    // Enter jumps to selected bookmark ("2" -> deep)
    press(&mut app, KeyCode::Enter);
    assert!(app.bookmarks_view.is_none());
    assert_eq!(app.current_path(), deep);

    // Open bookmarks again and delete the selected one
    press(&mut app, KeyCode::F(11));
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Char('d')); // Delete "2"
    assert_eq!(app.bookmarks.len(), 1);
    assert!(!app.bookmarks.contains_key("2"));
    assert!(app.bookmarks.contains_key("1"));

    // Close with Esc
    press(&mut app, KeyCode::Esc);
    assert!(app.bookmarks_view.is_none());
}

#[test]
fn a_bookmark_is_named_in_the_manager() {
    let (_tmp, mut app) = sample();
    let root = app.current_path();
    let deep = root.join("sub/deep");
    app.set_bookmark("1".into(), root.clone());
    let label = |app: &App| app.bookmarks["1"].label.clone();

    // F2 names the bookmark under the cursor, over the list.
    press(&mut app, KeyCode::F(11));
    press(&mut app, KeyCode::F(2));
    assert!(app.prompt.as_ref().unwrap().is_bookmark_name());
    // The keys go to the name, not to the list: d does not remove.
    type_text(&mut app, "Servidor do Oracle d");
    assert_eq!(app.bookmarks.len(), 1);
    press(&mut app, KeyCode::Enter);
    assert!(app.prompt.is_none());
    assert!(app.bookmarks_view.is_some(), "back to the list");
    assert_eq!(label(&app).as_deref(), Some("Servidor do Oracle d"));

    // The name comes back to be edited; Esc leaves it as it was.
    press(&mut app, KeyCode::F(2));
    assert_eq!(
        app.prompt.as_ref().unwrap().input.text,
        "Servidor do Oracle d"
    );
    press(&mut app, KeyCode::Esc);
    assert!(app.prompt.is_none() && app.bookmarks_view.is_some());
    assert_eq!(label(&app).as_deref(), Some("Servidor do Oracle d"));

    // Too long: refused, and the name stays.
    press(&mut app, KeyCode::F(2));
    ctrl(&mut app, 'u');
    type_text(&mut app, &"x".repeat(crate::state::LABEL_MAX + 1));
    press(&mut app, KeyCode::Enter);
    assert!(app.message.as_deref().unwrap().contains("at most"));
    assert_eq!(label(&app).as_deref(), Some("Servidor do Oracle d"));

    // Empty: no name.
    press(&mut app, KeyCode::F(2));
    ctrl(&mut app, 'u');
    press(&mut app, KeyCode::Enter);
    assert_eq!(label(&app), None);
    press(&mut app, KeyCode::Esc);

    // Saving the same place again keeps the name; another place drops it.
    app.name_bookmark("1", "Raiz").unwrap();
    app.set_bookmark("1".into(), root.clone());
    assert_eq!(label(&app).as_deref(), Some("Raiz"));
    app.set_bookmark("1".into(), deep);
    assert_eq!(label(&app), None);
}

#[test]
fn f11_brings_a_bookmark_into_log_copy_and_move() {
    let (_tmp, mut app) = sample();
    let root = app.current_path();
    let deep = root.join("sub/deep");
    app.set_bookmark("1".into(), root.clone());
    app.set_bookmark("d".into(), deep.clone());
    let text = |app: &App| app.prompt.as_ref().unwrap().input.text.clone();

    // In Log: the key of a bookmark puts it in the prompt, to be confirmed there.
    press(&mut app, KeyCode::Char('l'));
    type_text(&mut app, "typed");
    press(&mut app, KeyCode::F(11));
    assert!(app.bookmarks_view.as_ref().unwrap().pick);
    // Choosing only: nothing is removed or renamed from here.
    press(&mut app, KeyCode::Delete);
    press(&mut app, KeyCode::F(2));
    assert_eq!(app.bookmarks.len(), 2);
    assert!(!app.prompt.as_ref().unwrap().is_bookmark_name());
    press(&mut app, KeyCode::Char('d'));
    assert!(app.bookmarks_view.is_none());
    assert_eq!(Path::new(&text(&app)), deep);
    assert_eq!(app.current_path(), root, "not confirmed yet");
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.current_path(), deep);

    // Esc goes back to the prompt as it was.
    press(&mut app, KeyCode::Char('l'));
    type_text(&mut app, "abc");
    press(&mut app, KeyCode::F(11));
    press(&mut app, KeyCode::Esc);
    assert!(app.bookmarks_view.is_none());
    assert_eq!(text(&app), "abc");
    press(&mut app, KeyCode::Esc);

    // In Copy: Enter takes the one under the cursor.
    app.select_node(ROOT);
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('c'));
    press(&mut app, KeyCode::F(11));
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Enter);
    assert_eq!(Path::new(&text(&app)), deep);
    press(&mut app, KeyCode::Esc);

    // A remote place as a destination needs a window on that machine.
    app.set_bookmark("r".into(), PathBuf::from("ssh://andre@nowhere/x"));
    press(&mut app, KeyCode::Char('c'));
    press(&mut app, KeyCode::F(11));
    press(&mut app, KeyCode::Char('r'));
    press(&mut app, KeyCode::Enter);
    assert!(app.connecting.is_none() && app.op.is_none());
    let note = app.message.clone().unwrap();
    assert!(note.starts_with("Not connected to andre@nowhere"), "{note}");

    // Elsewhere F11 is not a bookmark key: not in the Filespec prompt.
    app.apply(Command::Back);
    press(&mut app, KeyCode::Char('f'));
    press(&mut app, KeyCode::F(11));
    assert!(app.bookmarks_view.is_none());
}

#[test]
fn a_bookmark_that_is_not_a_valid_address_never_connects() {
    let (_tmp, mut app) = sample();
    let root = app.current_path();
    app.set_bookmark("x".into(), PathBuf::from("ssh://-oProxyCommand=x/y"));
    app.set_bookmark("y".into(), PathBuf::from("/gone/for/good"));
    press(&mut app, KeyCode::Char('\''));
    press(&mut app, KeyCode::Char('x'));
    assert!(app.connecting.is_none());
    assert_eq!(app.current_path(), root);
    let note = app.message.clone().unwrap();
    assert!(note.starts_with("Not an address"), "{note}");

    // Only the local folder that is gone is marked in the list.
    press(&mut app, KeyCode::F(11));
    let missing = &app.bookmarks_view.as_ref().unwrap().missing;
    assert_eq!(missing.iter().collect::<Vec<_>>(), ["y"]);
}

/// A folder of a remote machine is saved by the address that opens it, and
/// going back to it in a window on that machine only moves the cursor.
#[cfg(unix)]
#[test]
fn a_remote_folder_is_bookmarked_by_its_address() {
    let Some((tmp, mut app)) = remote_sample() else {
        return;
    };
    let root = app.tree.path(ROOT);
    assert!(app.goto(&root.join("sub")));
    app.handle_key(KeyEvent::new(KeyCode::F(11), KeyModifiers::CONTROL));
    press(&mut app, KeyCode::Char('r'));
    let real = tmp.path().canonicalize().unwrap();
    let saved = format!("ssh://test@testhost{}/sub", real.display());
    assert_eq!(app.bookmarks["r"].path, PathBuf::from(&saved));

    assert!(app.goto(&root));
    press(&mut app, KeyCode::Char('\''));
    press(&mut app, KeyCode::Char('r'));
    assert!(app.connecting.is_none(), "already on that machine");
    assert_eq!(app.current_path(), root.join("sub"));

    // From the Log prompt, the address goes in as it is.
    press(&mut app, KeyCode::Char('l'));
    press(&mut app, KeyCode::F(11));
    press(&mut app, KeyCode::Char('r'));
    assert_eq!(app.prompt.as_ref().unwrap().input.text, saved);
}

#[test]
fn test_bookmark_terminal_friendly_shortcuts() {
    let (_tmp, mut app) = sample();
    let root = app.current_path();
    let deep = root.join("sub/deep");

    // Initially bookmarks is empty; pressing single quote (') immediately prompts to set bookmark
    press(&mut app, KeyCode::Char('\''));
    assert!(app.prompt.as_ref().unwrap().is_bookmark_set());
    // Cancel with Esc
    press(&mut app, KeyCode::Esc);
    assert!(app.prompt.is_none());

    // In Tree, press Ctrl+B to bookmark current directory (fallback for Ctrl+F11)
    app.handle_key(KeyEvent::new(KeyCode::Char('b'), KeyModifiers::CONTROL));
    assert!(app.prompt.as_ref().unwrap().is_bookmark_set());
    press(&mut app, KeyCode::Char('1'));
    assert!(app.prompt.is_none());
    assert_eq!(app.bookmarks["1"].path, root);

    // Open bookmarks modal with Alt+B
    app.handle_key(KeyEvent::new(KeyCode::Char('b'), KeyModifiers::ALT));
    assert!(app.bookmarks_view.is_some());

    // Toggle close with Alt+B
    app.handle_key(KeyEvent::new(KeyCode::Char('b'), KeyModifiers::ALT));
    assert!(app.bookmarks_view.is_none());

    // Navigate to sub/deep
    assert!(app.goto(&deep));

    // Press ' to jump, then press '+' to set a bookmark for sub/deep
    press(&mut app, KeyCode::Char('\''));
    assert!(app.prompt.as_ref().unwrap().is_bookmark_jump());
    press(&mut app, KeyCode::Char('+'));
    assert!(app.prompt.as_ref().unwrap().is_bookmark_set());
    press(&mut app, KeyCode::Char('2'));
    assert_eq!(app.bookmarks["2"].path, deep);

    // Go back to root
    assert!(app.goto(&root));

    // Jump to '2' with ' 2
    press(&mut app, KeyCode::Char('\''));
    press(&mut app, KeyCode::Char('2'));
    assert_eq!(app.current_path(), deep);
}

#[test]
fn rename_tagged_files_with_wildcard_mask() {
    let (tmp, mut app) = sample();
    press(&mut app, KeyCode::Enter);
    // Tag both files
    press(&mut app, KeyCode::Char('t'));
    press(&mut app, KeyCode::Char('t'));
    assert_eq!(tagged(&app).len(), 2);

    // Ctrl+R opens prompt for tagged rename
    app.handle_key(KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL));
    assert!(app.prompt.as_ref().unwrap().is_rename_tagged());

    // Enter mask prefix_*.*
    answer_prompt(&mut app, "prefix_*.*");
    assert!(tmp.path().join("prefix_a.rs").exists());
    assert!(tmp.path().join("prefix_b.txt").exists());
}

#[test]
fn rename_tagged_files_with_a_regex() {
    let (tmp, mut app) = sample();
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('t'));
    press(&mut app, KeyCode::Char('t'));
    app.handle_key(KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL));
    answer_prompt(&mut app, r"s/^(\w)\.(\w+)$/\U$2\E_$1/r");
    assert!(tmp.path().join("RS_a").exists());
    assert!(tmp.path().join("TXT_b").exists());
}

#[test]
fn rename_tagged_refuses_bad_regexes_conflicts_and_empty_names() {
    let (tmp, mut app) = sample();
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('t'));
    press(&mut app, KeyCode::Char('t'));
    let rename = |app: &mut App, mask: &str| {
        app.handle_key(KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL));
        answer_prompt(app, mask);
        app.message.take().unwrap_or_default()
    };
    let msg = rename(&mut app, r"s/(\w/x/r");
    assert!(msg.contains("column 1"), "{msg}");
    // Both would be "x": the message names the two files.
    let msg = rename(&mut app, r"s/^.*$/x/r");
    assert!(msg.contains("a.rs and b.txt would both become x"), "{msg}");
    // One keeps its name, the other would take it.
    let msg = rename(&mut app, r"s/^b\.txt$/a.rs/r");
    assert!(msg.contains("would both become a.rs"), "{msg}");
    let msg = rename(&mut app, r"s/.*//r");
    assert!(msg.contains("would become ''"), "{msg}");
    assert!(tmp.path().join("a.rs").exists());
    assert!(tmp.path().join("b.txt").exists());
}

#[test]
fn rename_tagged_files_with_counters_and_search_replace() {
    let (tmp, mut app) = sample();
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('t'));
    press(&mut app, KeyCode::Char('t'));

    // Ctrl+R renames the tagged files (Alt+R releases the branch).
    app.handle_key(KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL));
    assert!(app.prompt.as_ref().unwrap().is_rename_tagged());

    // Use counter %02d
    answer_prompt(&mut app, "item_%02d.*");
    assert!(tmp.path().join("item_01.rs").exists());
    assert!(tmp.path().join("item_02.txt").exists());

    // Tag the new files and use search & replace s/item_/test_/
    press(&mut app, KeyCode::Home);
    press(&mut app, KeyCode::Char('t'));
    press(&mut app, KeyCode::Char('t'));
    assert_eq!(tagged(&app).len(), 2);
    app.handle_key(KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL));
    answer_prompt(&mut app, "s/item_/test_/");
    assert!(tmp.path().join("test_01.rs").exists());
    assert!(tmp.path().join("test_02.txt").exists());
}

#[test]
fn rename_tagged_f2_cycles_case() {
    let (tmp, mut app) = sample();
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('t'));

    app.handle_key(KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL));
    assert!(app.prompt.as_ref().unwrap().label.contains("mask"));

    // Press F2 to cycle case to Lower
    press(&mut app, KeyCode::F(2));
    assert!(app.prompt.as_ref().unwrap().label.contains("lowercase"));

    // Press F2 to cycle case to Upper
    press(&mut app, KeyCode::F(2));
    assert!(app.prompt.as_ref().unwrap().label.contains("UPPERCASE"));

    answer_prompt(&mut app, "*.*");
    assert!(tmp.path().join("A.RS").exists());
}

/// The sample tree seen as a remote machine (OpenSSH's sftp-server spoken to
/// directly), in the only window. `None` without sftp-server.
#[cfg(unix)]
fn remote_sample() -> Option<(tempfile::TempDir, App)> {
    let (tmp, mut app) = sample();
    let remote = crate::remote::for_tests(tmp.path())?;
    app.panes[0] = Pane::from_remote(remote);
    Some((tmp, app))
}

#[cfg(unix)]
#[test]
fn o_on_a_remote_machine_says_it_opened_a_copy() {
    let Some((tmp, mut app)) = remote_sample() else {
        return;
    };
    let (opener, out) = fake_opener(tmp.path());
    app.options.opener = opener;
    press(&mut app, KeyCode::Enter);
    let i = names(&app).iter().position(|n| n == "b.txt").unwrap();
    app.file_state.select(Some(i));
    press(&mut app, KeyCode::Char('o'));
    finish_op(&mut app);
    assert_eq!(
        app.message.as_deref(),
        Some("Opened a copy; changes stay here (use E to edit on test@testhost)")
    );
    let text = fs::read_to_string(tmp.path().join("b.txt")).unwrap();
    assert!(wait_for_text(&out.join("b.txt"), &text));
    // Only the file: see `o_inside_archive_extracts_first`.
    let run = platform::run_dir_path(&platform::cache_dir().unwrap());
    let _ = fs::remove_file(run.join("b.txt"));
}

#[cfg(unix)]
#[test]
fn remote_window_lists_views_and_copies_here() {
    let Some((tmp, mut app)) = remote_sample() else {
        return;
    };
    assert!(app.current_path().starts_with("test@testhost:"));
    assert_eq!(names(&app), ["a.rs", "b.txt"]);
    assert_eq!(app.help_topic(), "remote");

    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('v'));
    let viewer = app.viewer.as_ref().expect("viewer open");
    assert_eq!(viewer.visible_lines(1), ["fn main() {}"]);
    press(&mut app, KeyCode::Esc);

    // Copy brings the file here, with its date.
    let local = tempfile::tempdir_in(tmp.path()).unwrap();
    press(&mut app, KeyCode::Char('c'));
    answer_prompt(&mut app, local.path().to_str().unwrap());
    let copied = local.path().join("a.rs");
    assert_eq!(std::fs::read_to_string(&copied).unwrap(), "fn main() {}\n");
    // SFTP v3 dates are whole seconds.
    let seconds = |p: &std::path::Path| {
        let t = std::fs::metadata(p).unwrap().modified().unwrap();
        t.duration_since(std::time::UNIX_EPOCH).unwrap().as_secs()
    };
    assert_eq!(seconds(&copied), seconds(&tmp.path().join("a.rs")));

    // Edit brings a copy over for the editor; back unchanged, nothing is sent.
    app.apply(Command::Edit);
    assert_eq!(
        app.message.as_deref(),
        Some("Downloading a.rs from test@testhost...")
    );
    finish_remote_edit(&mut app);
    let copy = app.external.take().unwrap().file.unwrap();
    app.after_external(Ok(success()));
    assert!(!copy.exists());
    // An address outside the window's root, or of a machine not connected.
    press(&mut app, KeyCode::Char('c'));
    answer_prompt(&mut app, "test@testhost:/tmp");
    let message = app.message.take().unwrap();
    assert!(message.contains("outside the remote window"), "{message}");
    press(&mut app, KeyCode::Char('c'));
    answer_prompt(&mut app, "other@elsewhere:/tmp");
    let message = app.message.take().unwrap();
    assert!(
        message.starts_with("Not connected to other@elsewhere"),
        "{message}"
    );
}

/// The script inside the last argument of a remote eXecute over ssh: the
/// `\0NNN` octal escapes of its `printf "%b"` string, decoded.
#[cfg(all(test, unix))]
fn decode_script(arg: &str) -> Vec<u8> {
    let start = arg.find("printf \"%b\" \"").expect("printf") + "printf \"%b\" \"".len();
    let end = start + arg[start..].find('"').expect("closing quote");
    let octal = &arg[start..end];
    assert!(octal.len().is_multiple_of(5), "{octal}");
    octal
        .as_bytes()
        .chunks(5)
        .map(|c| {
            assert_eq!(&c[..2], b"\\0", "{octal}");
            u8::from_str_radix(std::str::from_utf8(&c[2..]).unwrap(), 8).unwrap()
        })
        .collect()
}

/// Runs, here, the script of the remote eXecute that X asked for (the test
/// server serves a local folder, so its paths are paths here too).
#[cfg(unix)]
fn run_remote_execute(app: &mut App) -> std::process::ExitStatus {
    use std::os::unix::ffi::OsStrExt;
    let ext = app.external.take().expect("command requested");
    let (_, args) = ext.program.expect("a program, not a shell line");
    let script = decode_script(&args.last().unwrap().to_string_lossy());
    std::process::Command::new("sh")
        .arg("-c")
        .arg(std::ffi::OsStr::from_bytes(&script))
        .status()
        .unwrap()
}

#[cfg(unix)]
fn pane_names(pane: &Pane) -> Vec<String> {
    pane.files
        .iter()
        .map(|&f| pane.file(f).name.to_string_lossy().into_owned())
        .collect()
}

#[cfg(unix)]
#[test]
fn execute_on_a_remote_window_builds_the_remote_command() {
    let (tmp, mut app) = sample();
    write(tmp.path().join("a b"), "spaced").unwrap();
    let Some(remote) = crate::remote::for_tests(tmp.path()) else {
        return;
    };
    let dir = String::from_utf8(remote.remote_path(&remote.root)).unwrap();
    app.panes[0] = Pane::from_remote(remote);
    press(&mut app, KeyCode::Enter);
    let i = names(&app).iter().position(|n| n == "a b").unwrap();
    app.file_state.select(Some(i));
    press(&mut app, KeyCode::Char('x'));
    answer_prompt(&mut app, "cat %f");
    assert_eq!(app.message, None);
    let ext = app.external.clone().expect("command requested");
    assert!(ext.wait);
    assert_eq!(ext.program_name(), "ssh");
    let (program, args) = ext.program.expect("a program, not a shell line");
    assert_eq!(program, "ssh");
    assert_eq!(
        String::from_utf8(decode_script(&args.last().unwrap().to_string_lossy())).unwrap(),
        format!("cd '{dir}' || exit 1; cat '{dir}/a b'")
    );
    app.external = None;

    // A NUL byte typed into the line is refused, and nothing runs.
    app.submit(PromptKind::Execute, "echo \0".into());
    assert!(app.external.is_none());
    assert_eq!(
        app.message.as_deref(),
        Some("A name with a NUL byte cannot go into a command")
    );
}

#[cfg(unix)]
#[test]
fn after_a_remote_execute_the_window_shows_what_it_made() {
    let Some((tmp, mut app)) = remote_sample() else {
        return;
    };
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('x'));
    answer_prompt(&mut app, "touch new");
    let status = run_remote_execute(&mut app);
    assert!(status.success());
    app.after_external(Ok(status));
    assert!(tmp.path().join("new").exists());
    assert!(
        names(&app).contains(&"new".to_string()),
        "{:?}",
        names(&app)
    );
    assert_eq!(app.message, None);

    // A command that fails shows its code.
    press(&mut app, KeyCode::Char('x'));
    answer_prompt(&mut app, "false");
    let status = run_remote_execute(&mut app);
    app.after_external(Ok(status));
    assert_eq!(
        app.message.as_deref(),
        Some("Command finished with exit status: 1")
    );

    // A folder that is gone runs nothing (not in another folder).
    press(&mut app, KeyCode::Char('x'));
    answer_prompt(&mut app, "touch elsewhere");
    let renamed = tmp.path().with_extension("moved");
    fs::rename(tmp.path(), &renamed).unwrap();
    let status = run_remote_execute(&mut app);
    fs::rename(&renamed, tmp.path()).unwrap();
    assert!(!status.success());
    assert!(!tmp.path().join("elsewhere").exists());
    assert!(!std::env::current_dir().unwrap().join("elsewhere").exists());
}

#[cfg(unix)]
#[test]
fn a_split_screen_rereads_both_remote_windows_and_leaves_the_local_one() {
    let (tmp, mut app) = sample();
    let p = tmp.path();
    // Two connections to the same machine, one window in "sub".
    let (Some(one), Some(two)) = (crate::remote::for_tests(p), crate::remote::for_tests(p)) else {
        return;
    };
    app.panes[0] = Pane::from_remote(one);
    let mut other = Pane::from_remote(two.clone());
    assert!(other.goto(&two.root.join("sub")));
    app.panes.push(other);
    // A local window beside them, in "sub/deep".
    let mut local = app.new_pane(p.to_path_buf());
    assert!(local.goto(&p.join("sub/deep")));
    app.panes.push(local);
    let local_top = |app: &App| {
        let tree = &app.panes[2].tree;
        let id = tree.find(p).unwrap();
        tree.node(id)
            .files
            .iter()
            .map(|f| f.name.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
    };
    let before = local_top(&app);

    press(&mut app, KeyCode::Char('x'));
    answer_prompt(&mut app, "touch top sub/below");
    let status = run_remote_execute(&mut app);
    assert!(status.success());
    app.after_external(Ok(status));
    assert!(pane_names(&app.panes[0]).contains(&"top".to_string()));
    assert!(pane_names(&app.panes[1]).contains(&"below".to_string()));
    // The local window rereads only its own folder, as after any command.
    assert_eq!(local_top(&app), before);
    assert_eq!(app.panes[2].current_path(), p.join("sub/deep"));
}

#[cfg(unix)]
#[test]
fn exit_255_on_a_remote_window_says_ssh_failed() {
    use std::os::unix::process::ExitStatusExt;
    let Some((_tmp, mut app)) = remote_sample() else {
        return;
    };
    press(&mut app, KeyCode::Char('x'));
    answer_prompt(&mut app, "true");
    app.external = None;
    app.after_external(Ok(std::process::ExitStatus::from_raw(255 << 8)));
    assert_eq!(
        app.message.as_deref(),
        Some(
            "Command finished with exit status: 255 (also ssh's own code: the connection may have failed)"
        )
    );
    // Locally, 255 is just the command's code.
    app.after_external(Ok(std::process::ExitStatus::from_raw(255 << 8)));
    assert_eq!(
        app.message.as_deref(),
        Some("Command finished with exit status: 255")
    );
}

#[cfg(unix)]
#[test]
fn execute_is_refused_up_front_on_a_windows_server() {
    let Some((_tmp, mut app)) = remote_sample() else {
        return;
    };
    // A fresh Windows-looking machine (the app's own is shared with its panes).
    let Some(windows) = crate::remote::for_tests(_tmp.path()) else {
        return;
    };
    app.remote = Some(crate::remote::as_windows_for_tests(windows));
    assert_eq!(
        app.refusal(Command::Execute).as_deref(),
        Some("eXecute needs a Unix shell on the remote machine")
    );
}

#[cfg(unix)]
#[test]
fn batch_and_alt_o_stay_refused_on_a_remote_window() {
    let Some((_tmp, mut app)) = remote_sample() else {
        return;
    };
    let later = "Not yet on a remote machine: archives and Batch come later";
    for cmd in [
        Command::Batch,
        Command::TerminalTagged,
        Command::CreateArchive { tagged: false },
    ] {
        assert_eq!(app.refusal(cmd).as_deref(), Some(later), "{cmd:?}");
    }
    assert_eq!(app.refusal(Command::Execute), None);
    press(&mut app, KeyCode::Char('x'));
    assert!(app.prompt.is_some());
}

#[cfg(unix)]
#[test]
fn copies_from_here_to_the_remote_window() {
    let (tmp, mut app) = sample();
    let there = tmp.path().join("there");
    create_dir_all(&there).unwrap();
    let Some(remote) = crate::remote::for_tests(&there) else {
        return;
    };
    press(&mut app, KeyCode::F(8));
    app.panes[1] = Pane::from_remote(remote.clone());
    assert_eq!(app.active, 0);
    press(&mut app, KeyCode::Enter);
    ctrl(&mut app, 't');
    // The other window is the suggested destination.
    app.apply(Command::Copy {
        tagged: true,
        paths: false,
    });
    let suggested = app.prompt.as_ref().unwrap().input.text.clone();
    assert!(suggested.starts_with("test@testhost:"), "{suggested}");
    press(&mut app, KeyCode::Enter);
    while app.busy() {
        app.tick(Duration::from_millis(30));
    }
    assert_eq!(
        fs::read_to_string(there.join("a.rs")).unwrap(),
        "fn main() {}\n"
    );
    assert_eq!(fs::read_to_string(there.join("b.txt")).unwrap(), "b");
    assert!(app.message.as_deref().unwrap().starts_with("Copied 2 of 2"));
    // The remote window shows them.
    let names: Vec<_> = app.panes[1]
        .tree
        .node(crate::model::tree::ROOT)
        .files
        .iter()
        .map(|f| f.name.to_string_lossy().into_owned())
        .collect();
    assert!(names.contains(&"a.rs".to_string()), "{names:?}");

    // Typed as an address, into a folder to be created; a Move is refused.
    app.apply(Command::Copy {
        tagged: true,
        paths: false,
    });
    answer_prompt(
        &mut app,
        &format!(
            "test@testhost:{}/new",
            there.canonicalize().unwrap().display()
        ),
    );
    assert!(app.confirm.is_some(), "asks to create the folder");
    press(&mut app, KeyCode::Char('y'));
    while app.busy() {
        app.tick(Duration::from_millis(30));
    }
    assert!(there.join("new/a.rs").is_file() && there.join("new/b.txt").is_file());
    // Move: there, and gone from here.
    app.apply(Command::Move {
        tagged: true,
        paths: false,
    });
    let real = there.canonicalize().unwrap();
    answer_prompt(&mut app, &format!("test@testhost:{}/moved", real.display()));
    press(&mut app, KeyCode::Char('y'));
    while app.busy() {
        app.tick(Duration::from_millis(30));
    }
    assert!(there.join("moved/a.rs").is_file() && there.join("moved/b.txt").is_file());
    assert!(!tmp.path().join("a.rs").exists() && !tmp.path().join("b.txt").exists());
}

#[cfg(unix)]
#[test]
fn remote_window_renames_and_makes_directories() {
    let Some((tmp, mut app)) = remote_sample() else {
        return;
    };
    let p = tmp.path();
    // Makedir, in the tree.
    press(&mut app, KeyCode::Char('m'));
    answer_prompt(&mut app, "made");
    assert!(p.join("made").is_dir());
    assert!(
        app.message
            .as_deref()
            .unwrap()
            .starts_with("Created test@testhost:")
    );
    // A name that is not one stays here.
    press(&mut app, KeyCode::Char('m'));
    answer_prompt(&mut app, "../out");
    assert!(!p.parent().unwrap().join("out").exists());

    // Rename a directory: the tree follows.
    let sub = app
        .rows
        .iter()
        .position(|r| app.tree.node(r.id).name == "sub")
        .unwrap();
    app.tree_state.select(Some(sub));
    press(&mut app, KeyCode::Char('r'));
    answer_prompt(&mut app, "renamed");
    assert!(p.join("renamed/deep/a.rs").is_file() && !p.join("sub").exists());
    assert!(
        app.rows
            .iter()
            .any(|r| app.tree.node(r.id).name == "renamed")
    );

    // Rename a file; a taken name is refused and nothing changes.
    press(&mut app, KeyCode::Home);
    press(&mut app, KeyCode::Enter);
    let i = names(&app).iter().position(|n| n == "a.rs").unwrap();
    app.file_state.select(Some(i));
    press(&mut app, KeyCode::Char('r'));
    answer_prompt(&mut app, "b.txt");
    assert_eq!(app.message.as_deref(), Some("b.txt already exists"));
    assert_eq!(fs::read_to_string(p.join("b.txt")).unwrap(), "b");
    press(&mut app, KeyCode::Char('r'));
    answer_prompt(&mut app, "main.rs");
    assert!(p.join("main.rs").is_file() && !p.join("a.rs").exists());
    assert_eq!(names(&app), ["b.txt", "main.rs"]);

    // The tagged ones, with a mask.
    ctrl(&mut app, 't');
    ctrl(&mut app, 'r');
    answer_prompt(&mut app, "old_*.*");
    assert!(p.join("old_b.txt").is_file() && p.join("old_main.rs").is_file());
    assert!(
        app.message
            .as_deref()
            .unwrap()
            .starts_with("Renamed 2 of 2")
    );
}

#[cfg(unix)]
#[test]
fn remote_window_deletes_prunes_and_moves_without_a_trash() {
    let Some((tmp, mut app)) = remote_sample() else {
        return;
    };
    let p = tmp.path();
    app.options.delete_to_trash = true;
    press(&mut app, KeyCode::Enter);
    let i = names(&app).iter().position(|n| n == "b.txt").unwrap();
    app.file_state.select(Some(i));
    press(&mut app, KeyCode::Char('d'));
    let confirm = app.confirm.as_ref().expect("asks");
    assert!(
        confirm.question.contains("no trash there"),
        "{}",
        confirm.question
    );
    assert_eq!(confirm.options, ["Yes", "No"]);
    press(&mut app, KeyCode::Char('y'));
    finish_op(&mut app);
    assert!(!p.join("b.txt").exists());
    assert_eq!(names(&app), ["a.rs"]);
    // Oops has nothing to restore there.
    app.apply(Command::Oops);
    assert!(app.confirm.is_none());
    let message = app.message.take().unwrap();
    assert!(message.starts_with("There is no trash"), "{message}");

    // Move within the machine.
    app.apply(Command::Move {
        tagged: false,
        paths: false,
    });
    let sub = app.panes[0].tree.path(crate::model::tree::ROOT).join("sub");
    answer_prompt(&mut app, sub.to_str().unwrap());
    assert!(p.join("sub/a.rs").is_file() && !p.join("a.rs").exists());

    // Prune, typed as usual; the files go, the folder too.
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Down);
    alt(&mut app, 'p');
    while app.busy() {
        app.tick(Duration::from_millis(30));
    }
    let label = app.prompt.as_ref().expect("asks to type").label.clone();
    assert!(label.starts_with("PRUNE sub: 3 files, 2 dirs"), "{label}");
    answer_prompt(&mut app, "prune");
    assert!(!p.join("sub").exists(), "{:?}", app.message);
    assert!(app.message.as_deref().unwrap().starts_with("Pruned 5 of 5"));
}

#[cfg(unix)]
#[test]
fn remote_window_sets_permissions_and_dates() {
    use chrono::Datelike;
    let Some((tmp, mut app)) = remote_sample() else {
        return;
    };
    app.options.date_format = DateFormat::Dmy;
    let p = tmp.path();
    fs::set_permissions(p.join("a.rs"), fs::Permissions::from_mode(0o640)).unwrap();
    press(&mut app, KeyCode::Enter);
    ctrl(&mut app, 't');
    // Attributes: octal, starting from the first file's, whatever this machine is.
    ctrl(&mut app, 'a');
    let prompt = app.prompt.as_ref().unwrap();
    assert!(
        prompt.label.starts_with("PERMISSIONS for"),
        "{}",
        prompt.label
    );
    assert_eq!(prompt.input.text, "640");
    answer_prompt(&mut app, "600");
    for f in ["a.rs", "b.txt"] {
        let mode = fs::metadata(p.join(f)).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "{f}");
    }
    assert!(app.message.as_deref().unwrap().contains("on 2 files"));
    ctrl(&mut app, 'a');
    answer_prompt(&mut app, "999");
    assert!(app.message.as_deref().unwrap().contains("octal"));
    // As chmod takes them, each file from what it has on that machine.
    fs::set_permissions(p.join("a.rs"), fs::Permissions::from_mode(0o640)).unwrap();
    ctrl(&mut app, 'a');
    answer_prompt(&mut app, "u+x,o=r");
    let mode = |f: &str| fs::metadata(p.join(f)).unwrap().permissions().mode() & 0o777;
    assert_eq!((mode("a.rs"), mode("b.txt")), (0o744, 0o704));
    // The umask there is not known: nobody named is refused, nothing changes.
    ctrl(&mut app, 'a');
    answer_prompt(&mut app, "+w");
    let said = app.message.take().unwrap();
    assert!(said.contains("Say whose permissions"), "{said}");
    assert_eq!((mode("a.rs"), mode("b.txt")), (0o744, 0o704));

    // A new date, kept to the second as SFTP does.
    app.apply(Command::NewDate { tagged: true });
    answer_prompt(&mut app, "01/02/2020 13:45");
    let date = chrono::DateTime::<chrono::Local>::from(
        fs::metadata(p.join("b.txt")).unwrap().modified().unwrap(),
    );
    assert_eq!((date.year(), date.month(), date.day()), (2020, 2, 1));
    assert!(
        app.message
            .as_deref()
            .unwrap()
            .starts_with("New date set on 2 of 2")
    );
}

#[cfg(unix)]
#[test]
fn duplicates_on_a_remote_machine_are_read_there() {
    let tmp = crate::testing::tempdir();
    let p = tmp.path();
    for dir in ["photos", "photos-copy"] {
        create_dir_all(p.join(dir)).unwrap();
        write(p.join(dir).join("trip.jpg"), vec![1u8; 5000]).unwrap();
    }
    write(p.join("alone.bin"), vec![2u8; 5000]).unwrap();
    write(p.join("one.dat"), vec![5u8; 4000]).unwrap();
    write(p.join("two.dat"), vec![5u8; 4000]).unwrap();
    let Some(remote) = crate::remote::for_tests(p) else {
        return;
    };
    let mut app = App::new(p.to_path_buf());
    app.panes[0] = Pane::from_remote(remote);
    alt(&mut app, 'd');
    finish(&mut app);
    // Reading through SSH is asked first.
    let q = app.confirm.as_ref().expect("asks").question.clone();
    assert!(q.contains("on a remote machine"), "{q}");
    press(&mut app, KeyCode::Char('y'));
    finish(&mut app);
    let view = app.duplicates.as_ref().expect("open");
    // alone.bin has the size of trip.jpg, not its contents.
    assert_eq!(view.files.len(), 2);
    assert_eq!(view.folders.len(), 1);

    // The copy of a folder: no trash, and the other one stays.
    press(&mut app, KeyCode::Char('g'));
    press(&mut app, KeyCode::Char('a'));
    press(&mut app, KeyCode::Char('d'));
    let confirm = app.confirm.as_ref().expect("asks");
    assert!(
        confirm.question.contains("no trash there"),
        "{}",
        confirm.question
    );
    assert_eq!(confirm.options, ["Yes", "No"]);
    press(&mut app, KeyCode::Char('y'));
    finish(&mut app);
    let kept = ["photos", "photos-copy"].map(|f| p.join(f).exists());
    assert_eq!(kept.iter().filter(|k| **k).count(), 1, "{:?}", app.message);

    // A copy changed since the analysis is not deleted.
    press(&mut app, KeyCode::Char('g'));
    press(&mut app, KeyCode::Char('a'));
    let view = app.duplicates.as_ref().unwrap();
    let root = app.panes[0].tree.path(crate::model::tree::ROOT);
    let tagged = view.groups()[0].items.iter().find(|i| i.tagged).unwrap();
    assert!(tagged.path.extension().is_some_and(|e| e == "dat"));
    let local = p.join(tagged.path.strip_prefix(&root).unwrap());
    let later = std::time::SystemTime::now() + Duration::from_secs(60);
    fs::File::options()
        .write(true)
        .open(&local)
        .unwrap()
        .set_modified(later)
        .unwrap();
    press(&mut app, KeyCode::Char('d'));
    assert!(app.confirm.is_none(), "{:?}", app.message);
    assert!(local.exists());
}

#[cfg(unix)]
#[test]
fn remote_window_logs_and_searches() {
    let Some((_tmp, mut app)) = remote_sample() else {
        return;
    };
    // Branch logs the remote branch.
    press(&mut app, KeyCode::Char('b'));
    while app.busy() {
        app.tick(Duration::from_millis(50));
    }
    let mut all = names(&app);
    all.sort();
    assert_eq!(all, ["a.rs", "a.rs", "b.txt", "c.rs"]);
    // Ctrl+S reads the remote files.
    ctrl(&mut app, 't');
    ctrl(&mut app, 's');
    answer_prompt(&mut app, "deep");
    let tagged: Vec<String> = app
        .files
        .iter()
        .filter(|&&f| app.file(f).tagged)
        .map(|&f| app.file(f).name.to_string_lossy().into_owned())
        .collect();
    assert_eq!(tagged, ["a.rs"], "only sub/deep/a.rs has the word");
}

#[test]
fn e_on_a_binary_file_needs_an_editor_from_the_config() {
    let tmp = crate::testing::tempdir();
    write(
        tmp.path().join("photo.jpg"),
        b"\xff\xd8\xff\xe0\0\x10JFIF\0",
    )
    .unwrap();
    write(tmp.path().join("raw.bin"), b"\x7fELF\0\x01\x02").unwrap();
    let mut app = App::new(tmp.path().to_path_buf());
    // As it comes, E refuses binary files even if a hex editor is installed:
    // editing bytes is turned on by hand.
    assert!(!app.options.edit_binary);
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('e'));
    assert!(app.external.is_none(), "no text editor for binary files");
    assert!(app.message.take().unwrap().starts_with("Binary file"));

    // The same from the viewer (in hex).
    press(&mut app, KeyCode::Char('v'));
    press(&mut app, KeyCode::Char('e'));
    assert!(app.external.is_none());
    let v = app.viewer.as_ref().expect("still viewing");
    assert!(v.note.as_deref().unwrap().starts_with("Binary file"));
    press(&mut app, KeyCode::Esc);

    // With edit_binary = true and binary_editor set in options (or [editors]), E opens it.
    let mut config = Config::default();
    config.options.edit_binary = true;
    config.options.binary_editor = "bvi".into();
    config.editors.0 = vec![
        ("*.png *.JPG".into(), "gimp %f &".into()),
        ("binary".into(), "hexedit".into()),
    ];
    app.apply_config(&config).unwrap();
    // photo.jpg matches the pattern "*.png *.JPG".
    press(&mut app, KeyCode::Char('e'));
    let ext = app.external.take().expect("editor");
    let line = ext.line.to_string_lossy();
    assert!(line.starts_with("gimp ") && line.ends_with(" &"), "{line}");
    assert!(ext.file.is_some_and(|f| f.ends_with("photo.jpg")), "{line}");

    // raw.bin uses options.binary_editor ("bvi"), or falls back to [editors].binary ("hexedit").
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Char('e'));
    let ext = app.external.take().expect("binary_editor");
    assert!(ext.line.to_string_lossy().starts_with("bvi "));

    app.options.binary_editor.clear();
    press(&mut app, KeyCode::Char('e'));
    let ext = app.external.take().expect("[editors].binary");
    assert!(ext.line.to_string_lossy().starts_with("hexedit "));
}

#[test]
fn viewer_goto_line_and_toggles() {
    let (tmp, mut app) = sample();
    let many_lines = (1..=50).map(|i| format!("line {i}\n")).collect::<String>();
    write(tmp.path().join("a.rs"), many_lines).unwrap();
    app.apply(Command::Relog);

    // Enter files window and view
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('v'));
    assert!(app.viewer.is_some());

    // Toggle wrap with 'w'
    press(&mut app, KeyCode::Char('w'));
    assert!(app.viewer.as_ref().unwrap().wrap);

    // Toggle line numbers with '#'
    press(&mut app, KeyCode::Char('#'));
    assert!(app.viewer.as_ref().unwrap().line_numbers);

    // Goto line 35 with 'g'
    press(&mut app, KeyCode::Char('g'));
    assert!(app.prompt.as_ref().unwrap().is_goto());
    answer_prompt(&mut app, "35");
    assert_eq!(app.viewer.as_ref().unwrap().top, 34);

    // Goto with ':' and ':10'
    press(&mut app, KeyCode::Char(':'));
    assert!(app.prompt.as_ref().unwrap().is_goto());
    answer_prompt(&mut app, ":10");
    assert_eq!(app.viewer.as_ref().unwrap().top, 9);

    // Goto percentage in text mode
    press(&mut app, KeyCode::Char('g'));
    assert!(app.prompt.as_ref().unwrap().label.contains("40%"));
    answer_prompt(&mut app, "50%");
    assert_eq!(app.viewer.as_ref().unwrap().top, 24);
    assert_eq!(
        app.viewer.as_ref().unwrap().note.as_deref(),
        Some("Line 25 of 50")
    );

    // Invalid percentage in text mode
    press(&mut app, KeyCode::Char('g'));
    answer_prompt(&mut app, "150%");
    assert_eq!(
        app.viewer.as_ref().unwrap().note.as_deref(),
        Some("Invalid percentage: 150%")
    );

    // Goto percentage in hex mode
    press(&mut app, KeyCode::Char('h'));
    let v = app.viewer.as_ref().unwrap();
    assert_eq!(v.mode, crate::viewer::ViewMode::Hex);
    let expected_mid = (v.size as usize / 2) / 16;
    press(&mut app, KeyCode::Char('g'));
    assert!(app.prompt.as_ref().unwrap().label.contains("40%"));
    answer_prompt(&mut app, "50%");
    assert_eq!(app.viewer.as_ref().unwrap().top, expected_mid);

    // Invalid percentage in hex mode
    press(&mut app, KeyCode::Char('g'));
    answer_prompt(&mut app, "-5%");
    assert_eq!(
        app.viewer.as_ref().unwrap().note.as_deref(),
        Some("Invalid percentage: -5%")
    );
}

#[test]
fn line_filter_prompt_toggles_applies_and_opens_its_help() {
    let (tmp, mut app) = sample();
    let path = tmp.path().join("log.txt");
    std::fs::write(&path, "ok\nfail 12\nok\nFAIL 7\n").unwrap();
    app.viewer = Some(Viewer::open(path, viewer::LoadOptions::view(1 << 20)).unwrap());

    press(&mut app, KeyCode::Char('&'));
    let label = |app: &App| app.prompt.as_ref().unwrap().label.clone();
    assert_eq!(label(&app), "FILTER lines (text, ignore case): ");
    press(&mut app, KeyCode::F(4));
    assert_eq!(label(&app), "FILTER lines (regex, ignore case): ");
    press(&mut app, KeyCode::F(2));
    press(&mut app, KeyCode::F(3));
    assert_eq!(label(&app), "FILTER lines (regex, match case, inverted): ");
    press(&mut app, KeyCode::F(2));
    press(&mut app, KeyCode::F(3));

    // F1 explains regular expressions and comes back to the prompt.
    let f1 = KeyEvent::new(KeyCode::F(1), KeyModifiers::NONE);
    assert_eq!(help_topic_after(&mut app, f1), "filter");
    assert!(app.prompt.as_ref().unwrap().is_line_filter());

    answer_prompt(&mut app, r"^fail \d+$");
    let v = app.viewer.as_ref().unwrap();
    assert_eq!(v.line_count(), 2);
    assert_eq!(v.total_lines(), 4);
    assert_eq!(v.note.as_deref(), Some("Filter: 2 of 4 lines"));

    // The prompt comes back with the filter in effect, ready to change it.
    press(&mut app, KeyCode::Char('&'));
    assert_eq!(label(&app), "FILTER lines (regex, ignore case): ");
    assert_eq!(app.prompt.as_ref().unwrap().input.text, r"^fail \d+$");
    let prompt = app.prompt.as_mut().unwrap();
    prompt.input.text.clear();
    prompt.input.cursor = 0;
    press(&mut app, KeyCode::Enter);
    let v = app.viewer.as_ref().unwrap();
    assert_eq!(v.line_count(), 4);
    assert_eq!(v.note.as_deref(), Some("Filter off: 4 lines"));

    // Another file starts with no filter, set the same way.
    press(&mut app, KeyCode::Char('&'));
    assert_eq!(label(&app), "FILTER lines (regex, ignore case): ");
    assert_eq!(app.prompt.as_ref().unwrap().input.text, "");
}

#[test]
fn line_filter_survives_editing_the_file() {
    let (tmp, mut app) = sample();
    let path = tmp.path().join("log.txt");
    std::fs::write(&path, "a\nkeep\nb\n").unwrap();
    app.viewer = Some(Viewer::open(path.clone(), viewer::LoadOptions::view(1 << 20)).unwrap());
    press(&mut app, KeyCode::Char('&'));
    answer_prompt(&mut app, "keep");
    std::fs::write(&path, "keep\na\nkeep\nkeep\n").unwrap();
    let v = app.viewer.as_mut().unwrap();
    v.reload().unwrap();
    assert_eq!(v.line_count(), 3);
    assert_eq!(v.total_lines(), 4);
}

fn ctrl_b(app: &mut App) {
    app.handle_key(KeyEvent::new(KeyCode::Char('b'), KeyModifiers::CONTROL));
}

#[test]
fn batch_in_the_viewer_writes_the_filtered_records() {
    let (tmp, mut app) = sample();
    let path = tmp.path().join("in.csv");
    std::fs::write(&path, "id,name\n1,ana\n2,bob\n3,cid\n").unwrap();
    app.viewer = Some(Viewer::open(path, viewer::LoadOptions::view(1 << 20)).unwrap());
    press(&mut app, KeyCode::Char('&'));
    answer_prompt(&mut app, "id >= 2");

    let out = tmp.path().join("out.sh");
    ctrl_b(&mut app);
    answer_prompt(&mut app, out.to_str().unwrap());
    let guide = app.prompt.as_ref().unwrap().batch_guide().unwrap();
    assert!(guide.fields.contains("id, name, #"), "{}", guide.fields);
    assert_eq!(guide.example, "%{id} %{name}");
    answer_prompt(&mut app, "echo %{#} %{name}");

    // Nothing is written before the preview is accepted.
    let preview = app.batch_preview.as_ref().expect("preview");
    assert_eq!(preview.preview.lines, ["echo '1' 'bob'", "echo '2' 'cid'"]);
    assert!(!out.exists());
    press(&mut app, KeyCode::Enter);
    while app.busy() {
        app.tick(Duration::from_millis(5));
    }
    assert_eq!(
        std::fs::read_to_string(&out).unwrap(),
        "#!/bin/sh\necho '1' 'bob'\necho '2' 'cid'\n"
    );
    assert_eq!(
        app.viewer.as_ref().unwrap().note,
        Some(format!("Wrote 2 records to {}", out.display()))
    );
}

#[test]
fn batch_of_text_gives_the_groups_of_the_line_filter() {
    let (tmp, mut app) = sample();
    let path = tmp.path().join("log.txt");
    std::fs::write(&path, "ip 1.2.3.4 ok\nnothing\nip 5.6.7.8 ok\n").unwrap();
    app.viewer = Some(Viewer::open(path, viewer::LoadOptions::view(1 << 20)).unwrap());
    press(&mut app, KeyCode::Char('&'));
    press(&mut app, KeyCode::F(4));
    answer_prompt(&mut app, r"ip (?P<addr>\S+)");

    let out = tmp.path().join("out.txt");
    ctrl_b(&mut app);
    answer_prompt(&mut app, out.to_str().unwrap());
    answer_prompt(&mut app, "%{#line}=%{addr}");
    let preview = app.batch_preview.as_ref().expect("preview");
    assert_eq!(preview.preview.lines, ["1=1.2.3.4", "3=5.6.7.8"]);
    assert!(preview.preview.complete);
    // Esc leaves everything as it was.
    press(&mut app, KeyCode::Esc);
    assert!(app.batch_preview.is_none());
    assert!(app.viewer.is_some(), "the viewer stays open");
    assert!(!out.exists());
}

#[test]
fn batch_refuses_what_it_cannot_do_safely() {
    let (tmp, mut app) = sample();
    let path = tmp.path().join("in.csv");
    std::fs::write(&path, "id\n1\n").unwrap();
    app.viewer = Some(Viewer::open(path, viewer::LoadOptions::view(1 << 20)).unwrap());
    let note = |app: &App| {
        app.viewer
            .as_ref()
            .unwrap()
            .note
            .clone()
            .unwrap_or_default()
    };

    ctrl_b(&mut app);
    let script = tmp.path().join("run.bat");
    answer_prompt(&mut app, script.to_str().unwrap());
    assert!(note(&app).contains(".bat"));
    assert!(app.prompt.is_none());

    let taken = tmp.path().join("taken.txt");
    std::fs::write(&taken, "mine").unwrap();
    ctrl_b(&mut app);
    answer_prompt(&mut app, taken.to_str().unwrap());
    assert!(note(&app).contains("already exists"));

    let out = tmp.path().join("out.txt");
    ctrl_b(&mut app);
    answer_prompt(&mut app, out.to_str().unwrap());
    answer_prompt(&mut app, "%{nope}");
    assert!(app.batch_preview.is_none());
    assert!(!out.exists());
    // The mask comes back to be corrected, saying what is wrong with it.
    let prompt = app.prompt.as_ref().expect("the prompt stays open");
    assert_eq!(prompt.input.text, "%{nope}");
    assert_eq!(
        prompt.batch_guide().unwrap().problem.as_deref(),
        Some("Mask: no field named nope")
    );
    answer_prompt(&mut app, "");
    let prompt = app.prompt.as_ref().expect("an empty mask asks again");
    let problem = prompt.batch_guide().unwrap().problem.clone().unwrap();
    assert!(problem.contains(":template"), "{problem}");
    press(&mut app, KeyCode::Esc);
    assert!(app.prompt.is_none());

    press(&mut app, KeyCode::Char('h'));
    press(&mut app, KeyCode::Char('h'));
    ctrl_b(&mut app);
    assert!(note(&app).contains("text and tables"));
    assert!(app.prompt.is_none());
}

#[test]
fn table_rows_keep_the_file_numbers_under_a_filter() {
    use ratatui::{Terminal, backend::TestBackend};
    let (tmp, mut app) = sample();
    let path = tmp.path().join("in.csv");
    std::fs::write(&path, "id,name\n1,ana\n2,bob\n3,cid\n4,dan\n5,eva\n").unwrap();
    app.viewer = Some(Viewer::open(path, viewer::LoadOptions::view(1 << 20)).unwrap());
    press(&mut app, KeyCode::Char('&'));
    answer_prompt(&mut app, "id >= 3");

    let screen = |app: &mut App| {
        let mut term = Terminal::new(TestBackend::new(120, 24)).unwrap();
        term.draw(|f| crate::ui::draw(f, app)).unwrap();
        let buf = term.backend().buffer();
        (0..24)
            .map(|y| (0..120).map(|x| buf[(x, y)].symbol()).collect::<String>())
            .collect::<Vec<_>>()
    };
    let lines = screen(&mut app);
    let row_of = |name: &str| {
        let line = lines.iter().find(|l| l.contains(name)).unwrap();
        line.split('│').nth(1).unwrap().trim().to_string()
    };
    assert_eq!(row_of("cid"), "3");
    assert_eq!(row_of("eva"), "5");
    assert!(lines.iter().any(|l| l.contains("Cell: A3")), "{lines:?}");

    let goto = |app: &mut App, row: &str| {
        press(app, KeyCode::Char('g'));
        answer_prompt(app, row);
        let v = app.viewer.as_ref().unwrap();
        (
            v.table.as_ref().unwrap().cursor_file_row(),
            v.note.clone().unwrap(),
        )
    };
    assert_eq!(goto(&mut app, "4"), (4, "Row 4 of 5".to_string()));
    assert_eq!(
        goto(&mut app, "2"),
        (3, "Row 2 is filtered out: showing row 3".to_string())
    );
    assert_eq!(goto(&mut app, "99"), (5, "Row 5 of 5".to_string()));

    press(&mut app, KeyCode::Char('&'));
    answer_prompt(&mut app, "id > 9");
    assert_eq!(goto(&mut app, "2").1, "No rows to go to");
    assert_eq!(goto(&mut app, "x").1, "Invalid row number: x");
}

#[test]
fn batch_writes_only_the_marked_records_of_a_table() {
    let (tmp, mut app) = sample();
    let path = tmp.path().join("in.csv");
    std::fs::write(&path, "id,name\n1,ana\n2,bob\n3,cid\n4,dan\n").unwrap();
    app.viewer = Some(Viewer::open(path.clone(), viewer::LoadOptions::view(1 << 20)).unwrap());
    let marked = |app: &App| {
        let table = app.viewer.as_ref().unwrap().table.as_ref().unwrap();
        table.marked.iter().copied().collect::<Vec<_>>()
    };
    press(&mut app, KeyCode::Char('m')); // ana, and down to bob
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Insert); // cid, and down to dan
    press(&mut app, KeyCode::Up);
    press(&mut app, KeyCode::Char('m')); // cid again: unmarked
    assert_eq!(marked(&app), [0]);
    press(&mut app, KeyCode::Char('m')); // dan
    assert_eq!(marked(&app), [0, 3]);

    // A filter hides the rows, and the marks stay in the file's places.
    press(&mut app, KeyCode::Char('&'));
    answer_prompt(&mut app, "id >= 2");
    assert_eq!(marked(&app), [0, 3]);

    let out = tmp.path().join("out.txt");
    ctrl_b(&mut app);
    answer_prompt(&mut app, out.to_str().unwrap());
    let guide = app.prompt.as_ref().unwrap().batch_guide().unwrap();
    assert_eq!(guide.marked, 2);
    answer_prompt(&mut app, "%{name}");
    let preview = app.batch_preview.as_ref().expect("preview");
    assert_eq!(
        preview.preview.lines,
        ["dan"],
        "marked, and kept by the filter"
    );
    press(&mut app, KeyCode::Esc);

    press(&mut app, KeyCode::Char('M'));
    assert!(marked(&app).is_empty());
}

#[test]
fn batch_refuses_marks_when_the_file_changed() {
    let (tmp, mut app) = sample();
    let path = tmp.path().join("in.csv");
    std::fs::write(&path, "id\n1\n2\n").unwrap();
    app.viewer = Some(Viewer::open(path.clone(), viewer::LoadOptions::view(1 << 20)).unwrap());
    press(&mut app, KeyCode::Char('m'));
    // Other records may be at those places now.
    std::fs::write(&path, "id\n9\n1\n2\n").unwrap();
    ctrl_b(&mut app);
    assert!(app.prompt.is_none());
    let note = app.viewer.as_ref().unwrap().note.clone().unwrap();
    assert!(note.contains("mark them again"), "{note}");
}

#[test]
fn batch_says_what_works_on_the_open_file() {
    let (tmp, mut app) = sample();
    let path = tmp.path().join("log.txt");
    std::fs::write(&path, "ip 1.2.3.4\n").unwrap();
    app.viewer = Some(Viewer::open(path, viewer::LoadOptions::view(1 << 20)).unwrap());
    let guide = |app: &mut App| {
        ctrl_b(app);
        let out = tmp.path().join("out.txt");
        answer_prompt(app, out.to_str().unwrap());
        let prompt = app.prompt.as_ref().unwrap();
        let guide = prompt.batch_guide().unwrap();
        let found = (guide.example.clone(), guide.open_template.clone());
        press(app, KeyCode::Esc);
        found
    };
    assert_eq!(guide(&mut app), ("%{#line}: %{line}".to_string(), None));

    press(&mut app, KeyCode::Char('&'));
    press(&mut app, KeyCode::F(4));
    answer_prompt(&mut app, r"ip (?P<addr>\S+)");
    assert_eq!(guide(&mut app).0, "%{#line}: %{addr}");

    // A template opened by mistake is data to the Batch: it says so.
    let path = tmp.path().join("report.tpl");
    std::fs::write(&path, "%%record\n%{a}\n").unwrap();
    app.viewer = Some(Viewer::open(path, viewer::LoadOptions::view(1 << 20)).unwrap());
    let warning = guide(&mut app).1.expect("a warning");
    assert!(warning.contains("open the data"), "{warning}");
}

#[test]
fn batch_arrows_choose_a_template_and_leave_typing_alone() {
    let (tmp, mut app) = sample();
    let path = tmp.path().join("a.txt");
    std::fs::write(&path, "x\n").unwrap();
    app.viewer = Some(Viewer::open(path, viewer::LoadOptions::view(1 << 20)).unwrap());
    ctrl_b(&mut app);
    let out = tmp.path().join("out.txt");
    answer_prompt(&mut app, out.to_str().unwrap());
    // Not the templates of whoever runs the tests.
    {
        let prompt = app.prompt.as_mut().unwrap();
        let PromptKind::ViewerBatchMask { guide, .. } = &mut prompt.kind else {
            panic!("the mask prompt");
        };
        guide.templates = ["a", "b"]
            .map(|name| viewer::batch::TemplateInfo {
                name: name.to_string(),
                about: String::new(),
            })
            .to_vec();
    }
    let text = |app: &App| app.prompt.as_ref().unwrap().input.text.clone();
    let selected = |app: &App| app.prompt.as_ref().unwrap().batch_guide().unwrap().selected;

    press(&mut app, KeyCode::Down);
    assert_eq!((text(&app).as_str(), selected(&app)), (":a", Some(0)));
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Down);
    assert_eq!((text(&app).as_str(), selected(&app)), (":b", Some(1)));
    press(&mut app, KeyCode::Up);
    press(&mut app, KeyCode::Up);
    assert_eq!((text(&app).as_str(), selected(&app)), ("", None));

    // A mask being typed is not a choice, and the arrows do not replace it.
    press(&mut app, KeyCode::Char('z'));
    press(&mut app, KeyCode::Down);
    assert_eq!((text(&app).as_str(), selected(&app)), ("z", None));
    // Typing the name of one is the same as choosing it.
    press(&mut app, KeyCode::Backspace);
    press(&mut app, KeyCode::Char(':'));
    press(&mut app, KeyCode::Char('b'));
    assert_eq!(selected(&app), Some(1));
    press(&mut app, KeyCode::Esc);
    assert!(app.prompt.is_none());
    assert!(app.viewer.is_some());
}

#[test]
fn ctrl_b_in_the_viewer_is_not_the_backward_search() {
    let (tmp, mut app) = sample();
    let path = tmp.path().join("a.txt");
    std::fs::write(&path, "x\n").unwrap();
    app.viewer = Some(Viewer::open(path, viewer::LoadOptions::view(1 << 20)).unwrap());
    ctrl_b(&mut app);
    assert!(app.prompt.as_ref().unwrap().label.starts_with("BATCH"));
    // F1 opens the page at the Batch of the viewer, not at its top (Edit).
    assert_eq!(app.help_topic(), "execute#batch-in-the-viewer");
    let f1 = KeyEvent::new(KeyCode::F(1), KeyModifiers::NONE);
    app.handle_key(f1);
    let help = app.help.as_mut().expect("help open");
    help.page(80);
    assert!(help.scroll > 0);
    press(&mut app, KeyCode::Esc);
}

#[test]
fn autoview_supports_wrap_and_line_number_keys() {
    let (_tmp, mut app) = sample();
    app.apply(Command::Autoview);
    assert!(app.autoview.is_some());

    // In autoview, 'w' toggles wrap
    press(&mut app, KeyCode::Char('w'));
    assert!(app.autoview.as_ref().unwrap().wrap);

    // In autoview, '#' toggles line numbers
    press(&mut app, KeyCode::Char('#'));
    assert!(app.autoview.as_ref().unwrap().line_numbers);
}

#[test]
fn o_asks_before_opening_a_name_with_hidden_bidi() {
    let tmp = crate::testing::tempdir();
    std::fs::write(tmp.path().join("fatura\u{202E}fdp.sh"), "").unwrap();
    let mut app = App::new(tmp.path().to_path_buf());
    press(&mut app, KeyCode::Enter);
    assert!(app.selected_name_has_bidi());
    press(&mut app, KeyCode::Char('o'));
    let c = app.confirm.as_ref().expect("asks first");
    assert!(
        c.question.contains("fatura\\u{202E}fdp.sh"),
        "{}",
        c.question
    );
    press(&mut app, KeyCode::Char('n'));
    assert!(app.confirm.is_none());
}

#[test]
fn o_on_a_hidden_bidi_name_opens_what_it_asked_about() {
    let tmp = crate::testing::tempdir();
    std::fs::write(tmp.path().join("fatura\u{202E}fdp.sh"), "").unwrap();
    std::fs::write(tmp.path().join("plain.txt"), "").unwrap();
    let mut app = App::new(tmp.path().to_path_buf());
    press(&mut app, KeyCode::Enter);
    let at = |app: &App, name: &str| names(app).iter().position(|n| n == name).unwrap();
    let i = at(&app, "fatura\u{202E}fdp.sh");
    app.file_state.select(Some(i));
    press(&mut app, KeyCode::Char('o'));
    assert!(app.confirm.is_some(), "asks first");
    // The selection changes before the answer (a rescan, say): 'y' still
    // opens the file the question named, not the one under the cursor now.
    let j = at(&app, "plain.txt");
    app.file_state.select(Some(j));
    crate::shell::OPENED.take();
    press(&mut app, KeyCode::Char('y'));
    let opened: Vec<String> = crate::shell::OPENED
        .take()
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(opened, ["fatura\u{202E}fdp.sh"]);
}

/// Opens Duplicates on a folder with a copy of a large file, a copy of a whole
/// folder, and a file with nothing like it.
fn duplicates_sample() -> (tempfile::TempDir, App) {
    let tmp = crate::testing::tempdir();
    let p = tmp.path();
    for dir in ["photos", "photos-copy"] {
        create_dir_all(p.join(dir)).unwrap();
        write(p.join(dir).join("trip.jpg"), vec![1u8; 5000]).unwrap();
    }
    write(p.join("alone.bin"), vec![2u8; 7000]).unwrap();
    let mut app = App::new(p.to_path_buf());
    alt(&mut app, 'd');
    finish_duplicates(&mut app);
    (tmp, app)
}

fn finish(app: &mut App) {
    while app.busy() {
        app.tick(Duration::from_millis(5));
    }
}

/// Waits for Duplicates to compare. With the home on a network (NFS), the
/// tests' folder is there too, and Duplicates asks before reading: yes.
fn finish_duplicates(app: &mut App) {
    finish(app);
    if app
        .confirm
        .as_ref()
        .is_some_and(|c| matches!(c.kind, ConfirmKind::ReadThroughNetwork(_)))
    {
        press(app, KeyCode::Char('y'));
        finish(app);
    }
}

#[test]
fn alt_d_finds_files_and_folders() {
    let (tmp, mut app) = duplicates_sample();
    let view = app.duplicates.as_ref().expect("open");
    assert_eq!(view.files.len(), 1);
    assert_eq!(view.folders.len(), 1);
    assert_eq!(
        view.groups()[0].items[0].path,
        tmp.path().join("photos/trip.jpg")
    );
    press(&mut app, KeyCode::Char('g'));
    let view = app.duplicates.as_ref().unwrap();
    assert!(view.show_folders);
    assert_eq!(
        view.groups()[0].items[1].path,
        tmp.path().join("photos-copy")
    );
    press(&mut app, KeyCode::Esc);
    assert!(app.duplicates.is_none());
}

#[test]
fn alt_d_with_nothing_equal_says_so() {
    let (_tmp, mut app) = sample();
    alt(&mut app, 'd');
    finish(&mut app);
    assert!(app.duplicates.is_none());
    assert!(app.message.as_deref().unwrap().contains("No duplicates"));
}

#[test]
fn deleting_the_tagged_copy_leaves_the_other() {
    let (tmp, mut app) = duplicates_sample();
    press(&mut app, KeyCode::Char('a'));
    press(&mut app, KeyCode::Char('d'));
    assert!(app.confirm.is_some());
    press(&mut app, KeyCode::Char('y'));
    finish(&mut app);
    let kept = [
        tmp.path().join("photos/trip.jpg").exists(),
        tmp.path().join("photos-copy/trip.jpg").exists(),
    ];
    assert_eq!(kept.iter().filter(|k| **k).count(), 1);
    assert!(
        app.duplicates.as_ref().unwrap().files.is_empty(),
        "no group left"
    );
}

#[test]
fn deleting_a_copy_of_a_folder_takes_what_it_holds() {
    let (tmp, mut app) = duplicates_sample();
    press(&mut app, KeyCode::Char('g'));
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Char('k')); // Keeps photos-copy.
    press(&mut app, KeyCode::Char('d'));
    press(&mut app, KeyCode::Char('y'));
    finish(&mut app);
    assert!(!tmp.path().join("photos").exists());
    assert!(tmp.path().join("photos-copy/trip.jpg").exists());
}

#[test]
fn a_copy_changed_after_the_analysis_is_left_alone() {
    let (tmp, mut app) = duplicates_sample();
    press(&mut app, KeyCode::Char('a'));
    write(tmp.path().join("photos/trip.jpg"), vec![9u8; 6000]).unwrap();
    press(&mut app, KeyCode::Char('d'));
    assert!(app.confirm.is_none());
    assert!(app.message.as_deref().unwrap().contains("changed since"));
    assert!(tmp.path().join("photos-copy/trip.jpg").exists());
}

/// The copy in `duplicates_sample`, as the system writes a path.
fn copy_path() -> String {
    Path::new("photos-copy")
        .join("trip.jpg")
        .display()
        .to_string()
}

#[test]
fn deleting_folders_can_switch_between_trash_and_permanent() {
    let (tmp, mut app) = duplicates_sample();
    app.ask_delete_folders(vec![tmp.path().join("photos-copy")], true);
    press(&mut app, KeyCode::Char('p'));
    let question = &app.confirm.as_ref().expect("asks again").question;
    assert!(question.contains("DELETE"), "{question}");
    press(&mut app, KeyCode::Char('n'));
    assert!(app.confirm.is_none());
    assert!(tmp.path().join("photos-copy").exists());
    // Trash, from the permanent question, goes at once.
    app.ask_delete_folders(vec![tmp.path().join("photos-copy")], false);
    press(&mut app, KeyCode::Char('t'));
    assert!(app.confirm.is_none(), "no second question");
    while app.busy() {
        app.tick(Duration::from_millis(50));
    }
    assert!(!tmp.path().join("photos-copy").exists());
}

#[test]
fn the_list_is_written_and_never_over_a_file() {
    let (tmp, mut app) = duplicates_sample();
    press(&mut app, KeyCode::Char('e'));
    press(&mut app, KeyCode::Enter);
    let text = std::fs::read_to_string(tmp.path().join("duplicates.txt")).unwrap();
    assert!(text.contains(&copy_path()));
    let before = text.len();
    press(&mut app, KeyCode::Char('e'));
    press(&mut app, KeyCode::Enter);
    assert!(
        app.message
            .as_deref()
            .unwrap_or_default()
            .contains("Cannot write")
    );
    let after = std::fs::read_to_string(tmp.path().join("duplicates.txt")).unwrap();
    assert_eq!(after.len(), before);
}

#[test]
fn the_viewer_opens_over_the_duplicates_and_goes_back() {
    let (_tmp, mut app) = duplicates_sample();
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Enter);
    assert!(app.viewer.is_some());
    press(&mut app, KeyCode::Esc);
    assert!(app.viewer.is_none());
    assert!(app.duplicates.is_some());
}

#[test]
fn f3_sees_what_changed_after_the_tree_read_it() {
    let (tmp, mut app) = duplicates_sample();
    write(tmp.path().join("alone-too.bin"), vec![2u8; 7000]).unwrap();
    press(&mut app, KeyCode::F(3));
    finish_duplicates(&mut app);
    assert_eq!(app.duplicates.as_ref().unwrap().files.len(), 2);
}

#[test]
fn the_duplicates_view_is_drawn() {
    use ratatui::{Terminal, backend::TestBackend};
    let (_tmp, mut app) = duplicates_sample();
    press(&mut app, KeyCode::Char('a'));
    let mut term = Terminal::new(TestBackend::new(120, 24)).unwrap();
    term.draw(|f| crate::ui::draw(f, &mut app)).unwrap();
    let text: String = term
        .backend()
        .buffer()
        .content()
        .iter()
        .map(|c| c.symbol())
        .collect();
    assert!(text.contains("Duplicate files:"));
    assert!(text.contains("to free"));
    assert!(text.contains(&copy_path()));
    assert!(text.contains(" T "));
    assert!(text.contains("all but one"));
    assert!(text.contains("DUPLICATE"), "the panel on the right");
}

#[test]
fn usage_d_goes_to_the_duplicates_of_the_folder() {
    let (_tmp, mut app) = duplicates_sample();
    press(&mut app, KeyCode::Esc);
    alt(&mut app, 'u');
    finish(&mut app);
    press(&mut app, KeyCode::Char('d'));
    finish_duplicates(&mut app);
    assert!(app.usage.is_none());
    assert!(app.duplicates.is_some());
}

fn usage_sample() -> (tempfile::TempDir, App) {
    let tmp = crate::testing::tempdir();
    let p = tmp.path();
    create_dir_all(p.join("big/inner")).unwrap();
    create_dir_all(p.join("empty")).unwrap();
    write(p.join("big/one.bin"), vec![1u8; 40_000]).unwrap();
    write(p.join("big/inner/two.bin"), vec![1u8; 20_000]).unwrap();
    write(p.join("keep.bin"), b"to keep, and to view").unwrap();
    write(p.join("old.bin"), vec![1u8; 30_000]).unwrap();
    let mut app = App::new(p.to_path_buf());
    app.options.delete_to_trash = false;
    alt(&mut app, 'u');
    finish(&mut app);
    let active = app.active;
    app.panes[active].usage.as_mut().expect("open").apparent = true;
    (tmp, app)
}

fn usage_select(app: &mut App, name: &str) {
    let active = app.active;
    let pane = &mut app.panes[active];
    let (tree, view) = (&pane.tree, pane.usage.as_mut().expect("open"));
    let at = view.rows(tree).iter().position(|r| r.name == name);
    view.list.select(Some(at.expect("a row with that name")));
}

fn usage_total(app: &mut App) -> crate::model::tree::Usage {
    let active = app.active;
    let pane = &mut app.panes[active];
    pane.usage.as_mut().expect("open").total(&pane.tree)
}

#[test]
fn usage_del_deletes_a_file_and_the_sums_follow() {
    let (tmp, mut app) = usage_sample();
    let before = usage_total(&mut app).apparent;
    usage_select(&mut app, "old.bin");
    press(&mut app, KeyCode::Delete);
    let question = &app.confirm.as_ref().expect("asked").question;
    assert!(question.starts_with("DELETE old.bin?"), "{question}");
    // The question is on the screen, in place of the view's menu.
    {
        use ratatui::{Terminal, backend::TestBackend};
        let mut term = Terminal::new(TestBackend::new(120, 24)).unwrap();
        term.draw(|f| crate::ui::draw(f, &mut app)).unwrap();
        let text: String = term
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|c| c.symbol())
            .collect();
        assert!(text.contains("DELETE old.bin?"), "{text}");
    }
    press(&mut app, KeyCode::Char('y'));
    finish(&mut app);
    assert!(!tmp.path().join("old.bin").exists());
    assert!(app.usage.is_some(), "the view stays open");
    assert_eq!(usage_total(&mut app).apparent, before - 30_000);
}

#[test]
fn usage_del_deletes_a_whole_folder() {
    let (tmp, mut app) = usage_sample();
    usage_select(&mut app, "big");
    app.options.delete_to_trash = true;
    press(&mut app, KeyCode::Delete);
    let question = &app.confirm.as_ref().expect("asked").question;
    assert_eq!(question, "MOVE folder big and all it holds to trash?");
    press(&mut app, KeyCode::Char('n'));
    assert!(tmp.path().join("big").exists());

    app.handle_key(KeyEvent::new(KeyCode::Delete, KeyModifiers::SHIFT));
    let question = &app.confirm.as_ref().expect("asked").question;
    assert!(question.starts_with("DELETE folder big"), "{question}");
    press(&mut app, KeyCode::Char('y'));
    finish(&mut app);
    assert!(!tmp.path().join("big").exists());
    assert!(tmp.path().join("keep.bin").exists());
    assert_eq!(usage_total(&mut app).files, 2);
}

#[test]
fn usage_del_on_an_empty_folder() {
    let (tmp, mut app) = usage_sample();
    usage_select(&mut app, "empty");
    press(&mut app, KeyCode::Delete);
    assert!(app.confirm.is_some());
    press(&mut app, KeyCode::Char('y'));
    finish(&mut app);
    assert!(!tmp.path().join("empty").exists());
}

#[test]
fn usage_tags_a_branch_and_deletes_only_what_is_tagged() {
    let (tmp, mut app) = usage_sample();
    usage_select(&mut app, "big");
    press(&mut app, KeyCode::Char('t'));
    assert_eq!(usage_total(&mut app).tagged, 2);
    assert_eq!(usage_total(&mut app).tagged_apparent, 60_000);
    usage_select(&mut app, "big");
    press(&mut app, KeyCode::Char('u'));
    assert_eq!(usage_total(&mut app).tagged, 0);
    ctrl(&mut app, 'd');
    assert!(app.confirm.is_none(), "nothing tagged");

    usage_select(&mut app, "old.bin");
    press(&mut app, KeyCode::Char('t'));
    usage_select(&mut app, "big");
    press(&mut app, KeyCode::Enter);
    usage_select(&mut app, "one.bin");
    press(&mut app, KeyCode::Char('t'));
    // In "big", only what is below it: old.bin stays.
    ctrl(&mut app, 'd');
    let question = &app.confirm.as_ref().expect("asked").question;
    assert!(question.starts_with("DELETE one.bin?"), "{question}");
    press(&mut app, KeyCode::Char('y'));
    finish(&mut app);
    assert!(!tmp.path().join("big/one.bin").exists());
    assert!(tmp.path().join("old.bin").exists());
    assert!(tmp.path().join("big/inner/two.bin").exists());

    press(&mut app, KeyCode::Left);
    ctrl(&mut app, 't');
    assert_eq!(usage_total(&mut app).tagged, 3);
    ctrl(&mut app, 'u');
    assert_eq!(usage_total(&mut app).tagged, 0);
}

#[test]
fn usage_sees_what_another_program_deleted_deep_inside() {
    let (tmp, mut app) = usage_sample();
    let before = usage_total(&mut app).apparent;
    // Deleted behind Xylem's back, two levels down.
    std::fs::remove_file(tmp.path().join("big/inner/two.bin")).unwrap();
    press(&mut app, KeyCode::F(3));
    finish(&mut app);
    assert_eq!(usage_total(&mut app).apparent, before - 20_000, "F3");

    std::fs::remove_file(tmp.path().join("big/one.bin")).unwrap();
    press(&mut app, KeyCode::Esc);
    alt(&mut app, 'u');
    finish(&mut app);
    let active = app.active;
    app.panes[active].usage.as_mut().expect("open").apparent = true;
    assert_eq!(
        usage_total(&mut app).apparent,
        before - 60_000,
        "Alt+U again"
    );
}

#[test]
fn usage_alt_p_prunes_the_folder() {
    let (tmp, mut app) = usage_sample();
    usage_select(&mut app, "keep.bin");
    alt(&mut app, 'p');
    assert!(app.prompt.is_none(), "not on a file");
    app.options.prune_confirmation = PruneConfirm::Name;
    usage_select(&mut app, "big");
    alt(&mut app, 'p');
    finish(&mut app);
    answer_prompt(&mut app, "big");
    finish(&mut app);
    assert!(!tmp.path().join("big").exists());
    assert!(app.usage.is_some(), "the view stays open");
    assert_eq!(usage_total(&mut app).files, 2);
}

#[test]
fn usage_v_views_the_file() {
    let (_tmp, mut app) = usage_sample();
    usage_select(&mut app, "big");
    press(&mut app, KeyCode::Char('v'));
    assert!(app.viewer.is_none(), "a folder");
    usage_select(&mut app, "keep.bin");
    press(&mut app, KeyCode::Char('v'));
    assert!(app.viewer.is_some());
    press(&mut app, KeyCode::Esc);
    assert!(app.viewer.is_none());
    assert!(app.usage.is_some(), "back to the view");
    press(&mut app, KeyCode::Enter);
    assert!(app.viewer.is_some(), "Enter on a file too");
}

#[test]
fn usage_in_an_archive_tags_but_does_not_delete() {
    let (_tmp, mut app) = archive_setup();
    alt_f5(&mut app);
    assert!(app.archive.is_some());
    alt(&mut app, 'u');
    finish(&mut app);
    assert!(app.usage.is_some());
    usage_select(&mut app, "README");
    press(&mut app, KeyCode::Delete);
    assert!(app.confirm.is_none());
    assert!(app.message.as_deref().unwrap().contains("read-only"));
    usage_select(&mut app, "src");
    alt(&mut app, 'p');
    finish(&mut app);
    assert!(app.prompt.is_none());
    usage_select(&mut app, "README");
    press(&mut app, KeyCode::Char('t'));
    assert_eq!(usage_total(&mut app).tagged, 1);
}

#[test]
fn usage_draws_the_tags() {
    use ratatui::{Terminal, backend::TestBackend};
    let (_tmp, mut app) = usage_sample();
    usage_select(&mut app, "keep.bin");
    press(&mut app, KeyCode::Char('t'));
    let mut term = Terminal::new(TestBackend::new(120, 24)).unwrap();
    term.draw(|f| crate::ui::draw(f, &mut app)).unwrap();
    let text: String = term
        .backend()
        .buffer()
        .content()
        .iter()
        .map(|c| c.symbol())
        .collect();
    assert!(text.contains("1 tagged"), "{text}");
    assert!(text.contains('■'), "{text}");
    assert!(text.contains("Alt+P"), "{text}");
}

#[test]
fn git_status_is_not_automatic_on_a_cloud_mount() {
    let tmp = crate::testing::tempdir();
    create_dir_all(tmp.path().join(".git")).unwrap();
    write(tmp.path().join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    let mut app = App::new(tmp.path().to_path_buf());
    app.options.git = true;
    app.panes[0] = Pane::slow(tmp.path().to_path_buf());
    app.refresh_git();
    app.git_status.borrow_mut().settle();
    assert!(!app.git_status.borrow().in_repo(tmp.path()), "not read yet");
    while app.reading() {
        app.apply_reads();
        std::thread::sleep(Duration::from_millis(5));
    }
    app.refresh_git();
    app.git_status.borrow_mut().settle();
    assert!(
        !app.git_status.borrow().in_repo(tmp.path()),
        "not even once read"
    );
    // The same folder, off the mount.
    app.panes[0] = Pane::new(tmp.path().to_path_buf());
    app.refresh_git();
    app.git_status.borrow_mut().settle();
    assert!(app.git_status.borrow().in_repo(tmp.path()));
}

/// A window on a cloud mount with `a.txt` and `b.txt`, read, in the files.
fn cloud_files() -> (tempfile::TempDir, App) {
    let tmp = crate::testing::tempdir();
    write(tmp.path().join("a.txt"), "alpha\n").unwrap();
    write(tmp.path().join("b.txt"), "beta\n").unwrap();
    let mut app = App::new(tmp.path().to_path_buf());
    app.panes[0] = Pane::slow(tmp.path().to_path_buf());
    while app.reading() {
        app.apply_reads();
        std::thread::sleep(Duration::from_millis(5));
    }
    press(&mut app, KeyCode::Enter);
    assert_eq!(names(&app), ["a.txt", "b.txt"]);
    (tmp, app)
}

/// Waits for what V and Autoview read in the background.
fn finish_view_reads(app: &mut App) {
    while app.view_read.is_some() || app.autoview_read.is_some() {
        app.table_tick();
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn v_on_a_cloud_mount_reads_the_file_in_the_background() {
    let (_tmp, mut app) = cloud_files();
    press(&mut app, KeyCode::Char('v'));
    assert!(app.viewer.is_none(), "the key did not wait for the file");
    assert!(app.reading_table(), "the screen wakes up for it");
    let message = app.message.clone().unwrap();
    assert_eq!(message, "Reading a.txt (Esc cancels)");
    finish_view_reads(&mut app);
    let v = app.viewer.as_ref().expect("the viewer opens when it comes");
    assert_eq!(v.visible_lines(1)[0], "alpha");
    assert!(v.on_disk);
    assert!(app.message.is_none(), "{:?}", app.message);
}

#[test]
fn esc_gives_up_a_file_being_read_for_v() {
    let (_tmp, mut app) = cloud_files();
    press(&mut app, KeyCode::Char('v'));
    let stop = app.view_read.as_ref().unwrap().stop.clone();
    press(&mut app, KeyCode::Esc);
    assert!(app.view_read.is_none());
    assert!(stop.load(Ordering::Relaxed), "the thread reads no further");
    assert_eq!(app.message.as_deref(), Some("Reading a.txt cancelled"));
    app.table_tick();
    assert!(app.viewer.is_none());
}

#[test]
fn v_on_a_cloud_mount_says_why_a_file_did_not_open() {
    let (tmp, mut app) = cloud_files();
    std::fs::remove_file(tmp.path().join("a.txt")).unwrap();
    press(&mut app, KeyCode::Char('v'));
    finish_view_reads(&mut app);
    assert!(app.viewer.is_none());
    let message = app.message.clone().unwrap();
    assert!(message.starts_with("Cannot view file: "), "{message}");
}

#[test]
fn ctrl_v_on_a_cloud_mount_reads_each_tagged_file_in_the_background() {
    let (_tmp, mut app) = cloud_files();
    ctrl(&mut app, 't');
    ctrl(&mut app, 'v');
    assert!(app.viewer.is_none(), "the key did not wait for the file");
    finish_view_reads(&mut app);
    assert_eq!(app.viewer.as_ref().unwrap().visible_lines(1)[0], "alpha");
    press(&mut app, KeyCode::Char('n'));
    let v = app.viewer.as_ref().unwrap();
    assert_eq!(v.visible_lines(1)[0], "alpha", "the one before stays");
    assert_eq!(v.note.as_deref(), Some("Reading b.txt (Esc cancels)"));
    finish_view_reads(&mut app);
    assert_eq!(app.viewer.as_ref().unwrap().visible_lines(1)[0], "beta");
    assert_eq!(app.tagged_view.as_ref().unwrap().index, 1);
}

#[test]
fn autoview_on_a_cloud_mount_reads_in_the_background() {
    let (_tmp, mut app) = cloud_files();
    press(&mut app, KeyCode::F(7));
    let v = app.autoview.as_ref().unwrap();
    assert_eq!(v.note.as_deref(), Some("Reading..."));
    assert!(
        v.visible_lines(1).iter().all(|l| l.is_empty()),
        "nothing of the file yet"
    );
    finish_view_reads(&mut app);
    assert_eq!(app.autoview.as_ref().unwrap().visible_lines(1)[0], "alpha");
}

#[test]
fn moving_the_cursor_gives_up_what_autoview_was_reading() {
    let (tmp, mut app) = cloud_files();
    press(&mut app, KeyCode::F(7));
    let stop = app.autoview_read.as_ref().unwrap().stop.clone();
    press(&mut app, KeyCode::Down);
    assert!(stop.load(Ordering::Relaxed), "the first read was let go");
    let read = app.autoview_read.as_ref().unwrap();
    assert_eq!(read.path, tmp.path().join("b.txt"));
    finish_view_reads(&mut app);
    assert_eq!(app.autoview.as_ref().unwrap().visible_lines(1)[0], "beta");
    // F7 closes it: a read still going is let go too.
    press(&mut app, KeyCode::Up);
    press(&mut app, KeyCode::F(7));
    app.table_tick();
    assert!(app.autoview.is_none());
}

#[test]
fn f3_on_a_cloud_mount_rereads_in_the_background() {
    let tmp = crate::testing::tempdir();
    write(tmp.path().join("a.txt"), "a").unwrap();
    let mut app = App::new(tmp.path().to_path_buf());
    app.panes[0] = Pane::slow(tmp.path().to_path_buf());
    while app.reading() {
        app.apply_reads();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(names(&app), ["a.txt"]);

    write(tmp.path().join("b.txt"), "b").unwrap();
    press(&mut app, KeyCode::F(3));
    assert!(app.reading(), "the key did not wait for the folder");
    assert_eq!(names(&app), ["a.txt"], "the list of before stays");
    let message = app.message.clone().unwrap();
    assert!(message.starts_with("Relogging "), "{message}");
    while app.reading() {
        app.apply_reads();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(names(&app), ["a.txt", "b.txt"]);
}

#[test]
fn log_on_a_cloud_mount_walks_the_path_in_the_background() {
    let (tmp, mut app, root) = treespec_setup();
    app.panes[0] = Pane::slow(tmp.path().to_path_buf());
    app.log(&format!("{root}/Docs/rust/src")).unwrap();
    assert_eq!(app.current(), ROOT, "the root is still being read");
    assert_eq!(app.tree.path(ROOT), tmp.path(), "the window kept its root");
    while app.reading() {
        app.apply_reads();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(app.current_path(), tmp.path().join("Docs/rust/src"));
    assert_eq!(names(&app), ["main.rs"]);
}

#[test]
fn esc_gives_up_a_path_being_walked_on_a_cloud_mount() {
    let (tmp, mut app, root) = treespec_setup();
    app.panes[0] = Pane::slow(tmp.path().to_path_buf());
    app.log(&format!("{root}/Docs/rust/src")).unwrap();
    press(&mut app, KeyCode::Esc);
    let message = app.message.clone().unwrap();
    assert!(message.starts_with("Stopped going to "), "{message}");
    while app.reading() {
        app.apply_reads();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(app.current(), ROOT);
}

#[test]
fn treespec_goes_on_when_a_slow_folder_arrives() {
    let (tmp, mut app, _root) = treespec_setup();
    app.panes[0] = Pane::slow(tmp.path().to_path_buf());
    press(&mut app, KeyCode::Char('/'));
    type_text(&mut app, "dow");
    assert_eq!(app.current(), ROOT, "the root is still being read");
    assert!(app.prompt.is_some(), "the prompt did not wait");
    while app.reading() {
        app.apply_reads();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(current_name(&app), "downloads");
    press(&mut app, KeyCode::Enter);
    assert!(app.prompt.is_none());
    assert_eq!(current_name(&app), "downloads");
}

#[test]
fn a_cloud_mount_is_not_watched() {
    let tmp = crate::testing::tempdir();
    let mut app = App::new(tmp.path().to_path_buf());
    assert_eq!(app.watched_dirs().len(), 1);
    app.panes[0] = Pane::slow(tmp.path().to_path_buf());
    assert!(app.watched_dirs().is_empty());
}

/// What the box found, by name, in order.
fn seek_names(app: &App) -> Vec<String> {
    let seek = app.seek.as_ref().expect("the seeK box");
    seek.results
        .iter()
        .map(|r| r.name.to_string_lossy().into_owned())
        .collect()
}

fn settle(app: &mut App) {
    while app.busy() {
        app.tick(Duration::from_millis(50));
    }
}

#[test]
fn seek_keeps_the_files_that_meet_a_sql_condition() {
    use crate::seek::Universe;
    let (_tmp, mut app) = sample();
    // K looks in the folder and its subfolders, read from the disk first.
    press(&mut app, KeyCode::Char('k'));
    assert_eq!(app.seek.as_ref().unwrap().universe, Universe::Branch);
    type_text(&mut app, "ext = 'rs' AND depth >= 1");
    settle(&mut app);
    assert_eq!(seek_names(&app), ["a.rs", "c.rs"]);
    assert_eq!(app.seek.as_ref().unwrap().candidates, 4);
    // Enter: what was found is the list, in Branch; nothing is tagged.
    press(&mut app, KeyCode::Enter);
    assert!(app.seek.is_none());
    assert_eq!(app.view, FileView::Branch(ROOT));
    assert_eq!(names(&app), ["a.rs", "c.rs"]);
    let said = app.message.take().unwrap();
    assert!(said.starts_with("2 files found: Esc goes back"), "{said}");
    assert!(tagged(&app).is_empty());

    // Ctrl+T tags what the list shows.
    ctrl(&mut app, 't');
    let tagged = |app: &App| {
        let mut all = Vec::new();
        for f in app.logged_matching_files() {
            if app.file(f).tagged {
                all.push(app.file(f).name.to_string_lossy().into_owned());
            }
        }
        all.sort();
        all
    };
    assert_eq!(tagged(&app), ["a.rs", "c.rs"]);

    // Nothing found: the box stays, says which part no file meets, and the
    // list does not change.
    press(&mut app, KeyCode::Char('k'));
    type_text(&mut app, "ext = 'exe' AND size < 100");
    settle(&mut app);
    press(&mut app, KeyCode::Enter);
    let seek = app.seek.as_ref().expect("the box stays");
    assert!(seek.results.is_empty());
    let why = seek.explanation.join("\n");
    assert!(why.contains("No file here meets: ext = 'exe'"), "{why}");
    assert!(
        why.contains("The extensions here: rs (3), txt (1)"),
        "{why}"
    );
    assert!(!why.contains("size < 100"), "{why}");
    press(&mut app, KeyCode::Esc);
    assert_eq!(names(&app), ["a.rs", "c.rs"]);

    // A wrong one: the box says what is wrong.
    press(&mut app, KeyCode::Char('k'));
    type_text(&mut app, "colour = 'red'");
    settle(&mut app);
    let error = app.seek.as_ref().unwrap().error.clone().unwrap();
    assert!(error.starts_with("No column \"colour\""), "{error}");
    press(&mut app, KeyCode::Esc);

    // Ctrl+K looks only at the tagged files.
    ctrl(&mut app, 'k');
    assert_eq!(app.seek.as_ref().unwrap().universe, Universe::Tagged);
    type_text(&mut app, "size < 2");
    settle(&mut app);
    press(&mut app, KeyCode::Enter);
    assert_eq!(names(&app), ["c.rs"]);

    // K on what was found brings the search back, as if selected:
    // Backspace takes it away, and Enter with nothing typed shows
    // everything again.
    press(&mut app, KeyCode::Char('k'));
    let seek = app.seek.as_ref().unwrap();
    assert_eq!(seek.input.text, "size < 2");
    assert_eq!(seek.universe, Universe::Tagged);
    assert!(seek.selected_text);
    press(&mut app, KeyCode::Backspace);
    assert_eq!(app.seek.as_ref().unwrap().input.text, "");
    press(&mut app, KeyCode::Enter);
    assert!(app.query.is_none());
    assert_eq!(names(&app).len(), 4);
}

#[test]
fn esc_on_what_seek_found_goes_back_to_the_folder() {
    let tmp = crate::testing::tempdir();
    create_dir_all(tmp.path().join("src")).unwrap();
    write(tmp.path().join("src/a.rs"), "x").unwrap();
    write(tmp.path().join("b.txt"), "x").unwrap();
    let mut app = App::new(tmp.path().to_path_buf());
    press(&mut app, KeyCode::Char('k'));
    type_text(&mut app, "ext = 'rs'");
    settle(&mut app);
    press(&mut app, KeyCode::Enter);
    let shown = app
        .query
        .as_ref()
        .and_then(|q| q.seek.clone())
        .expect("from seeK");
    assert_eq!(shown.typed, "ext = 'rs'");
    assert!(shown.place.ends_with(" and subfolders"), "{}", shown.place);
    assert_eq!(names(&app), ["a.rs"]);
    // A letter typed replaces the search brought back by K.
    press(&mut app, KeyCode::Char('k'));
    type_text(&mut app, "b");
    assert_eq!(app.seek.as_ref().unwrap().input.text, "b");
    press(&mut app, KeyCode::Esc);
    // Esc: no search, the tree at the folder of the file it was on.
    press(&mut app, KeyCode::Esc);
    assert!(app.query.is_none());
    assert_eq!(app.focus, Focus::Tree);
    assert_eq!(app.current_path(), tmp.path().join("src"));
    assert!(app.message.as_deref().unwrap_or("").contains("ext = 'rs'"));
}

/// `owner`, `group_name` and `created` are asked of the disk, in a
/// condition as in a whole query.
#[cfg(unix)]
#[test]
fn seek_finds_files_by_their_owner_and_date_of_creation() {
    let (tmp, mut app) = sample();
    let owner = crate::platform::owner(&tmp.path().join("a.rs")).unwrap();
    let (user, group) = owner.split_once(':').unwrap();
    press(&mut app, KeyCode::Char('k'));
    type_text(
        &mut app,
        &format!("owner = '{user}' AND group_name = '{group}'"),
    );
    settle(&mut app);
    assert_eq!(app.seek.as_ref().unwrap().results.len(), 4);
    ctrl(&mut app, 'u');
    type_text(&mut app, "owner = 'nobody-here'");
    settle(&mut app);
    let why = app.seek.as_ref().unwrap().explanation.join("\n");
    assert!(
        why.contains("No file here meets: owner = 'nobody-here'"),
        "{why}"
    );
    // Where the disk keeps the date of creation, it is today's.
    if crate::model::query::Stat::of_disk(&tmp.path().join("a.rs"))
        .created
        .is_some()
    {
        ctrl(&mut app, 'u');
        type_text(&mut app, "created >= '2026-01-01' AND ext = 'rs'");
        settle(&mut app);
        assert_eq!(app.seek.as_ref().unwrap().results.len(), 3);
        press(&mut app, KeyCode::Esc);
        // The query is over the list: the two files of the root.
        run_query(
            &mut app,
            "SELECT count(*) FROM files WHERE created >= '2026-01-01'",
        );
        assert_eq!(shown_table(&app).1, [["2"]]);
    }
}

#[test]
fn seek_looks_in_the_whole_disk_and_opens_its_top_for_the_results() {
    use crate::seek::Universe;
    let tmp = crate::testing::tempdir();
    let disk = tmp.path().join("disk");
    create_dir_all(disk.join("other/deep")).unwrap();
    create_dir_all(disk.join("tree")).unwrap();
    write(disk.join("other/deep/x.txt"), "hello there").unwrap();
    write(disk.join("other/y.txt"), "nothing").unwrap();
    write(disk.join("tree/a.rs"), "fn main() {}").unwrap();
    crate::disk_walk::TEST_TOP.with_borrow_mut(|t| *t = Some(disk.clone()));
    let mut app = App::new(disk.join("tree"));
    press(&mut app, KeyCode::Char('k'));
    app.seek.as_mut().unwrap().universe = Universe::Disk;
    type_text(&mut app, "ext = 'txt'");
    settle(&mut app);
    assert_eq!(seek_names(&app), ["x.txt", "y.txt"]);
    assert_eq!(app.seek.as_ref().unwrap().candidates, 3);
    // Outside the tree: it asks before the top becomes the tree.
    press(&mut app, KeyCode::Enter);
    assert!(app.seek.as_ref().unwrap().confirm_reroot);
    press(&mut app, KeyCode::Esc);
    assert!(!app.seek.as_ref().unwrap().confirm_reroot);
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Enter);
    assert!(app.seek.is_none());
    assert_eq!(app.tree.path(ROOT), disk);
    assert_eq!(app.view, FileView::Showall);
    assert_eq!(names(&app), ["x.txt", "y.txt"]);
    let said = app.message.take().unwrap();
    assert!(
        said.starts_with("2 files found on the whole disk"),
        "{said}"
    );

    // The text: asked first, then read folder by folder.
    press(&mut app, KeyCode::Char('k'));
    app.seek.as_mut().unwrap().universe = Universe::Disk;
    type_text(&mut app, "content LIKE '%hello%'");
    settle(&mut app);
    assert!(app.seek.as_ref().unwrap().confirming);
    // A letter goes on typing, and the box asks again.
    press(&mut app, KeyCode::Char(' '));
    settle(&mut app);
    assert!(app.seek.as_ref().unwrap().confirming);
    // Enter reads, and then shows the list: inside the tree now, no question.
    press(&mut app, KeyCode::Enter);
    settle(&mut app);
    assert!(app.seek.is_none());
    assert_eq!(names(&app), ["x.txt"]);
    crate::disk_walk::TEST_TOP.with_borrow_mut(|t| *t = None);
}

/// K, then Alt+N: the indexes, over the box.
fn open_indexes(app: &mut App) {
    press(app, KeyCode::Char('k'));
    alt(app, 'n');
    assert!(
        app.seek.is_none() && app.indexes.is_some(),
        "the indexes open"
    );
}

/// Esc twice: back to the box, then the box closes.
fn close_indexes(app: &mut App) {
    press(app, KeyCode::Esc);
    assert!(
        app.indexes.is_none() && app.seek.is_some(),
        "the box comes back"
    );
    settle(app);
    press(app, KeyCode::Esc);
    assert!(app.seek.is_none());
}

#[test]
fn alt_n_catalogs_the_disk_and_seek_answers_from_it_then_checks_the_disk() {
    use crate::seek::Universe;
    let tmp = crate::testing::tempdir();
    crate::catalog::TEST_BASE.with_borrow_mut(|b| *b = Some(tmp.path().join("catalogs")));
    crate::index::TEST_BASE.with_borrow_mut(|b| *b = Some(tmp.path().join("indexes")));
    let disk = tmp.path().join("disk");
    create_dir_all(disk.join("other/deep")).unwrap();
    create_dir_all(disk.join("tree")).unwrap();
    write(disk.join("other/deep/x.txt"), "hello there").unwrap();
    write(disk.join("other/y.txt"), "nothing").unwrap();
    write(disk.join("tree/a.rs"), "fn main() {}").unwrap();
    crate::disk_walk::TEST_TOP.with_borrow_mut(|t| *t = Some(disk.clone()));
    let mut app = App::new(disk.join("tree"));

    open_indexes(&mut app);
    assert!(app.indexes.as_ref().unwrap().entries.is_empty());
    press(&mut app, KeyCode::Char('f'));
    settle(&mut app);
    let said = app.message.take().unwrap();
    assert!(said.contains("has 3 files"), "{said}");
    // The new catalog is a line of the screen.
    let entry = app.indexes.as_ref().unwrap().selected().cloned().unwrap();
    assert_eq!(entry.what, crate::indexes::What::Disk);
    assert_eq!(entry.path, disk);
    assert_eq!(entry.detail, crate::indexes::Detail::Files(3));
    close_indexes(&mut app);

    // After the catalog: one file gone, one new.
    std::fs::remove_file(disk.join("other/y.txt")).unwrap();
    write(disk.join("other/z.txt"), "new hello").unwrap();
    press(&mut app, KeyCode::Char('k'));
    app.seek.as_mut().unwrap().universe = Universe::Disk;
    type_text(&mut app, "ext = 'txt'");
    settle(&mut app);
    assert_eq!(seek_names(&app), ["x.txt", "z.txt"]);
    {
        let seek = app.seek.as_ref().unwrap();
        let d = seek.disk.as_ref().unwrap();
        assert!(d.made.is_some() && d.catalog_broken.is_none());
        assert_eq!(d.from_catalog, 3);
        // The catalog's three, and the new one the walk found.
        assert_eq!(seek.candidates, 4);
    }
    // The walk is over, and the line under the places says so.
    {
        use ratatui::{Terminal, backend::TestBackend};
        let mut term = Terminal::new(TestBackend::new(160, 40)).unwrap();
        term.draw(|f| crate::ui::draw(f, &mut app)).unwrap();
        let text: String = term
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|c| c.symbol())
            .collect();
        assert!(
            text.contains("checked the disk since the catalog of"),
            "{text}"
        );
        assert!(!text.contains("checking the disk"));
    }
    press(&mut app, KeyCode::Esc);

    // The text of what the catalog had is read once, not again by the walk.
    press(&mut app, KeyCode::Char('k'));
    app.seek.as_mut().unwrap().universe = Universe::Disk;
    type_text(&mut app, "content LIKE '%hello%'");
    settle(&mut app);
    app.seek.as_mut().unwrap().start_reading();
    settle(&mut app);
    assert_eq!(seek_names(&app), ["x.txt", "z.txt"]);
    assert_eq!(app.seek.as_ref().unwrap().candidates, 4);
    press(&mut app, KeyCode::Esc);

    // Del on its line asks, and Yes deletes it.
    open_indexes(&mut app);
    press(&mut app, KeyCode::Delete);
    let question = &app.confirm.as_ref().expect("it asks").question;
    assert!(
        question.starts_with("Delete the catalog of the disk"),
        "{question}"
    );
    press(&mut app, KeyCode::Char('y'));
    assert!(app.message.take().unwrap().contains("was deleted"));
    assert!(crate::catalog::about(&disk).is_none());
    assert!(app.indexes.as_ref().unwrap().entries.is_empty());
    crate::disk_walk::TEST_TOP.with_borrow_mut(|t| *t = None);
}

#[test]
fn seek_finds_documents_and_pictures_by_what_they_say_of_themselves() {
    use crate::viewer::office::test_docs::zip;
    let (tmp, mut app) = sample();
    let core = r#"<cp:coreProperties xmlns:cp="c" xmlns:dc="d"><dc:title>Balanço</dc:title><dc:creator>Ana Lima</dc:creator></cp:coreProperties>"#;
    write(
        tmp.path().join("sub/report.docx"),
        zip(&[
            ("docProps/core.xml", core),
            ("word/document.xml", "<w:document/>"),
        ]),
    )
    .unwrap();
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbImage::new(40, 30)
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    write(tmp.path().join("wide.png"), png.into_inner()).unwrap();
    app.apply(Command::Relog);
    press(&mut app, KeyCode::Char('k'));
    type_text(&mut app, "author LIKE 'Ana%'");
    settle(&mut app);
    assert_eq!(seek_names(&app), ["report.docx"]);
    ctrl(&mut app, 'u');
    type_text(&mut app, "width > height AND ext = 'png'");
    settle(&mut app);
    assert_eq!(seek_names(&app), ["wide.png"]);
    press(&mut app, KeyCode::Esc);
    // A whole query has the columns too.
    seek_list(
        &mut app,
        "SELECT name, width, height FROM files WHERE width IS NOT NULL",
    );
    assert_eq!(shown_table(&app).1, [["wide.png", "40", "30"]]);
}

#[test]
fn tab_and_esc_stop_the_branch_read_for_seek() {
    use crate::seek::Universe;
    let (_tmp, mut app) = sample();
    // The branch of the box still being read, as at / (the whole disk):
    // a test's small tree is read at once, so the job is put back by hand.
    let reading = |app: &mut App| {
        app.job = Some(Job {
            log: LogJob::new(ROOT, false),
            pane: 0,
            then: AfterLog::Seek,
        });
        let seek = app.seek.as_mut().unwrap();
        seek.logged = true;
        seek.loading = true;
    };
    press(&mut app, KeyCode::Char('k'));
    reading(&mut app);
    // What is typed meanwhile goes to the box, and the reading goes on.
    type_text(&mut app, "ext = 'rs'");
    assert!(app.job.is_some());
    assert_eq!(app.seek.as_ref().unwrap().input.text, "ext = 'rs'");
    // Shift+Tab to this folder only: the reading is not needed and stops;
    // back in the subfolders it would be read again.
    app.handle_key(KeyEvent::new(KeyCode::BackTab, KeyModifiers::SHIFT));
    assert!(app.job.is_none());
    let seek = app.seek.as_ref().unwrap();
    assert_eq!(seek.universe, Universe::Folder);
    assert!(!seek.loading && !seek.logged);
    settle(&mut app);
    assert_eq!(seek_names(&app), ["a.rs"]);
    // Esc, as the footer says, stops the reading; the box stays.
    press(&mut app, KeyCode::Tab);
    reading(&mut app);
    press(&mut app, KeyCode::Esc);
    assert!(app.job.is_none());
    assert!(app.seek.is_some());
    assert_eq!(app.message.as_deref(), Some("Logging cancelled"));
    // The next Esc closes it.
    press(&mut app, KeyCode::Esc);
    assert!(app.seek.is_none());
}

#[test]
fn tab_changes_where_seek_looks_and_the_box_says_it() {
    use crate::seek::Universe;
    let (_tmp, mut app) = sample();
    press(&mut app, KeyCode::Char('k'));
    type_text(&mut app, "ext = 'rs'");
    settle(&mut app);
    assert_eq!(seek_names(&app), ["a.rs", "a.rs", "c.rs"]);
    // Shift+Tab: this folder only.
    app.handle_key(KeyEvent::new(KeyCode::BackTab, KeyModifiers::SHIFT));
    settle(&mut app);
    assert_eq!(app.seek.as_ref().unwrap().universe, Universe::Folder);
    assert_eq!(seek_names(&app), ["a.rs"]);
    // Nothing in this folder: the subfolders are offered.
    press(&mut app, KeyCode::Char(' '));
    ctrl(&mut app, 'u');
    type_text(&mut app, "name = 'c.rs'");
    settle(&mut app);
    let why = app.seek.as_ref().unwrap().explanation.join("\n");
    assert!(why.contains("Tab takes in its subfolders"), "{why}");
    // Enter in this folder: the plain list of the folder.
    ctrl(&mut app, 'u');
    type_text(&mut app, "ext = 'rs'");
    settle(&mut app);
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.view, FileView::Dir);
    assert_eq!(names(&app), ["a.rs"]);
}

#[test]
fn a_select_in_seek_counts_the_files_of_the_list_it_runs_on() {
    use crate::seek::Universe;
    let (_tmp, mut app) = sample();
    // The list is the root folder: a.rs and b.txt; the branch has 4 files.
    assert_eq!(names(&app).len(), 2);
    press(&mut app, KeyCode::Char('k'));
    type_text(&mut app, "ext = 'rs'");
    settle(&mut app);
    assert_eq!(app.seek.as_ref().unwrap().universe, Universe::Branch);
    assert_eq!(app.seek.as_ref().unwrap().candidates, 4);
    ctrl(&mut app, 'u');
    type_text(&mut app, "SELECT name FROM files");
    settle(&mut app);
    // Folder and subfolders: read from the disk when Enter runs it.
    assert_eq!(app.seek.as_ref().unwrap().candidates, 0);
    app.seek.as_mut().unwrap().universe = Universe::Visible;
    app.seek_search();
    settle(&mut app);
    assert_eq!(app.seek.as_ref().unwrap().candidates, 2, "the list's");
    // Tagged: the list's tagged files.
    app.seek.as_mut().unwrap().universe = Universe::Tagged;
    app.tree.file_mut(ROOT, 0).tagged = true;
    app.seek_search();
    settle(&mut app);
    assert_eq!(app.seek.as_ref().unwrap().candidates, 1);
}

#[test]
fn a_select_runs_on_the_place_tab_chose_reading_the_disk() {
    use crate::seek::Universe;
    let (tmp, mut app) = sample();
    crate::disk_walk::TEST_TOP.with_borrow_mut(|t| *t = Some(tmp.path().to_path_buf()));
    let note_for = |app: &mut App, universe: Universe| -> String {
        press(app, KeyCode::Char('k'));
        type_text(app, "SELECT count(*) FROM files");
        app.seek.as_mut().unwrap().universe = universe;
        press(app, KeyCode::Enter);
        settle(app);
        let v = app.viewer.take().expect("the table opens");
        v.note.clone().unwrap_or_default()
    };
    let branch = note_for(&mut app, Universe::Branch);
    assert!(branch.starts_with("1 row from 4 files of "), "{branch}");
    assert!(branch.contains("and its subfolders"), "{branch}");
    let folder = note_for(&mut app, Universe::Folder);
    assert!(folder.starts_with("1 row from 2 files of "), "{folder}");
    let list = note_for(&mut app, Universe::Visible);
    assert!(list.starts_with("1 row from 2 files in "), "{list}");
    let disk = note_for(&mut app, Universe::Disk);
    assert!(
        disk.starts_with("1 row from 4 files of the whole disk"),
        "{disk}"
    );
    // A folder made after the tree was read: only the disk has it.
    create_dir_all(tmp.path().join("later")).unwrap();
    write(tmp.path().join("later/new.txt"), "new").unwrap();
    assert!(app.tree.find(&tmp.path().join("later")).is_none());
    let branch = note_for(&mut app, Universe::Branch);
    assert!(branch.starts_with("1 row from 5 files of "), "{branch}");
    assert!(
        app.tree.find(&tmp.path().join("later")).is_none(),
        "not logged"
    );
    crate::disk_walk::TEST_TOP.with_borrow_mut(|t| *t = None);
}

#[test]
fn esc_in_the_table_of_a_select_gives_the_box_back_to_correct_it() {
    use crate::seek::Universe;
    let (_tmp, mut app) = sample();
    press(&mut app, KeyCode::Char('k'));
    type_text(&mut app, "SELECT count(*) FROM files");
    app.seek.as_mut().unwrap().universe = Universe::Folder;
    press(&mut app, KeyCode::Enter);
    settle(&mut app);
    assert!(app.viewer.is_some() && app.seek.is_none());
    press(&mut app, KeyCode::Esc);
    assert!(app.viewer.is_none());
    let seek = app.seek.as_ref().expect("the box comes back");
    assert_eq!(seek.input.text, "SELECT count(*) FROM files");
    assert_eq!(seek.universe, Universe::Folder);
    // Esc in the box closes it, and the list is as it was.
    press(&mut app, KeyCode::Esc);
    assert!(app.seek.is_none());

    // An error: the box again, with what was typed, and the error said.
    press(&mut app, KeyCode::Char('k'));
    type_text(&mut app, "SELECT nothing FROM files");
    press(&mut app, KeyCode::Enter);
    settle(&mut app);
    assert!(app.viewer.is_none());
    assert_eq!(
        app.seek.as_ref().unwrap().input.text,
        "SELECT nothing FROM files"
    );
    assert!(app.message.is_some());

    // Another file viewed later closes as always.
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('v'));
    assert!(app.viewer.is_some());
    press(&mut app, KeyCode::Esc);
    assert!(app.viewer.is_none() && app.seek.is_none());
}

#[test]
fn seek_says_how_many_hidden_files_it_did_not_look_in() {
    let (tmp, mut app) = sample();
    write(tmp.path().join(".secret.rs"), "").unwrap();
    crate::testing::hide(&tmp.path().join(".secret.rs"));
    app.options.show_hidden = false;
    app.tree.show_hidden = false;
    app.apply(Command::Relog);
    press(&mut app, KeyCode::Char('k'));
    type_text(&mut app, "name = 'nothing.rs'");
    settle(&mut app);
    let why = app.seek.as_ref().unwrap().explanation.join("\n");
    // Not "would match": the hidden files are not looked in at all.
    assert!(
        why.contains("1 hidden file was not looked in: hidden files are not shown"),
        "{why}"
    );
}

#[test]
fn seek_reads_the_text_of_the_files_by_itself() {
    let (_tmp, mut app) = sample();
    // content LIKE: no question; b.txt is decided without reading it.
    press(&mut app, KeyCode::Char('k'));
    type_text(&mut app, "ext = 'rs' AND content LIKE '%MAIN%'");
    app.tick(Duration::from_millis(50));
    assert!(app.confirm.is_none());
    settle(&mut app);
    assert_eq!(app.seek.as_ref().unwrap().job.as_ref().unwrap().total(), 3);
    press(&mut app, KeyCode::Enter);
    assert_eq!(names(&app), ["a.rs"]);

    // Words: in the name, or at the start of a word of the text.
    press(&mut app, KeyCode::Char('k'));
    type_text(&mut app, "dee");
    settle(&mut app);
    assert_eq!(seek_names(&app), ["a.rs"]);
    let seek = app.seek.as_ref().unwrap();
    assert!(seek.results[0].dir.ends_with("deep"));
    assert_eq!(seek.results[0].snippet.as_deref(), Some("deep"));
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Char('k'));
    type_text(&mut app, "b.t");
    settle(&mut app);
    assert_eq!(seek_names(&app), ["b.txt"]);
    // Nothing: the box says how words are looked for.
    ctrl(&mut app, 'u');
    type_text(&mut app, "eep");
    settle(&mut app);
    let why = app.seek.as_ref().unwrap().explanation.join("\n");
    assert!(why.contains("begin a word of the text inside"), "{why}");
    press(&mut app, KeyCode::Esc);

    // Esc while reading: what was found so far stays in the box.
    press(&mut app, KeyCode::Char('k'));
    type_text(&mut app, "content LIKE 'deep'");
    app.tick(Duration::from_millis(0));
    if app.seek.as_ref().unwrap().reading {
        press(&mut app, KeyCode::Esc);
        assert!(app.seek.as_ref().unwrap().stopped);
    }
    assert!(app.seek.is_some());
}

#[cfg(feature = "index")]
#[test]
fn alt_n_indexes_the_branch_and_seek_uses_it() {
    let (tmp, mut app) = sample();
    crate::index::TEST_BASE.with_borrow_mut(|b| *b = Some(tmp.path().join(".indexes")));
    app.apply(Command::Branch);
    app.apply(Command::Back);

    // W indexes the words of the folder the box started at, read from the
    // disk (the index's own folder left out).
    open_indexes(&mut app);
    assert_eq!(app.indexes.as_ref().unwrap().origin, tmp.path());
    press(&mut app, KeyCode::Char('w'));
    settle(&mut app);
    let said = app.message.take().unwrap();
    assert!(
        said.contains("4 files indexed, 0 already up to date"),
        "{said}"
    );
    let entry = app.indexes.as_ref().unwrap().selected().cloned().unwrap();
    assert_eq!(entry.what, crate::indexes::What::Words);
    assert_eq!(entry.path, tmp.path());
    close_indexes(&mut app);

    // words() is answered by the index: nothing to read.
    app.apply(Command::Branch);
    press(&mut app, KeyCode::Char('k'));
    type_text(&mut app, "words('main')");
    settle(&mut app);
    let job = app.seek.as_ref().unwrap().job.as_ref().unwrap();
    assert_eq!((job.total(), job.from_index), (0, 4));
    press(&mut app, KeyCode::Enter);
    assert_eq!(names(&app), ["a.rs"]);

    // A file changed since is read again, by itself.
    write(tmp.path().join("b.txt"), "main too").unwrap();
    app.rescan_everywhere(&[tmp.path()]);
    press(&mut app, KeyCode::Char('k'));
    type_text(&mut app, "words('main')");
    settle(&mut app);
    // (The index itself is in the branch, and read too.)
    let job = app.seek.as_ref().unwrap().job.as_ref().unwrap();
    assert_eq!(job.from_index, 3);
    press(&mut app, KeyCode::Enter);
    assert_eq!(names(&app), ["a.rs", "b.txt"]);

    // Enter on its line updates it: only what changed is read.
    app.apply(Command::Back);
    open_indexes(&mut app);
    press(&mut app, KeyCode::Enter);
    settle(&mut app);
    let said = app.message.take().unwrap();
    assert!(
        said.contains("1 file indexed, 3 already up to date"),
        "{said}"
    );

    // D asks, and No keeps it.
    press(&mut app, KeyCode::Char('d'));
    press(&mut app, KeyCode::Char('n'));
    assert_eq!(crate::index::roots().len(), 1);
    press(&mut app, KeyCode::Char('d'));
    press(&mut app, KeyCode::Char('y'));
    assert!(app.message.take().unwrap().contains("was deleted"));
    assert!(crate::index::roots().is_empty());
}

#[cfg(feature = "index")]
#[test]
fn f2_in_the_indexes_picks_a_folder_and_indexes_its_words() {
    let (tmp, mut app) = sample();
    crate::index::TEST_BASE.with_borrow_mut(|b| *b = Some(tmp.path().join(".indexes3")));
    open_indexes(&mut app);
    press(&mut app, KeyCode::F(2));
    assert!(app.picker.is_some(), "F2 opens the tree");
    assert_eq!(app.help_topic(), "picker");
    // In the tree: down to sub, and Enter chooses it.
    let picker = app.picker.as_mut().unwrap();
    assert!(picker.panes[picker.active].goto(&tmp.path().join("sub")));
    press(&mut app, KeyCode::Enter);
    assert!(app.picker.is_none());
    settle(&mut app);
    let said = app.message.take().unwrap();
    assert!(said.contains("2 files indexed"), "{said}");
    let ix = app.indexes.as_ref().unwrap();
    assert_eq!(ix.selected().unwrap().path, tmp.path().join("sub"));
    assert_eq!(crate::index::roots(), [tmp.path().join("sub")]);
}

#[cfg(feature = "index")]
#[test]
fn del_in_the_indexes_deletes_only_the_index_of_its_line() {
    use crate::indexes::What;
    let tmp = crate::testing::tempdir();
    crate::index::TEST_BASE.with_borrow_mut(|b| *b = Some(tmp.path().join("indexes")));
    crate::catalog::TEST_BASE.with_borrow_mut(|b| *b = Some(tmp.path().join("catalogs")));
    let disk = tmp.path().join("disk");
    let (a, b) = (disk.join("a"), disk.join("b"));
    create_dir_all(&a).unwrap();
    create_dir_all(&b).unwrap();
    write(a.join("one.txt"), "fatura").unwrap();
    write(a.join("two.txt"), "recibo").unwrap();
    write(b.join("three.txt"), "nota").unwrap();
    crate::disk_walk::TEST_TOP.with_borrow_mut(|t| *t = Some(disk.clone()));
    let mut app = App::new(a.clone());

    // With no index, Del has no line to ask about.
    open_indexes(&mut app);
    press(&mut app, KeyCode::Delete);
    assert!(app.confirm.is_none());

    // The words of a and of b, and the catalog of the disk: three lines.
    press(&mut app, KeyCode::Char('w'));
    settle(&mut app);
    app.index_words(b.clone());
    settle(&mut app);
    press(&mut app, KeyCode::Char('f'));
    settle(&mut app);
    app.message = None;
    let ix = app.indexes.as_mut().unwrap();
    assert_eq!(ix.entries.len(), 3);
    ix.selected = ix
        .entries
        .iter()
        .position(|e| e.what == What::Words && e.path == a)
        .unwrap();

    // Esc on the question deletes nothing.
    press(&mut app, KeyCode::Delete);
    let question = &app.confirm.as_ref().expect("it asks").question;
    assert!(
        question.starts_with("Delete the index of the words of")
            && question.contains(&a.display().to_string()),
        "{question}"
    );
    press(&mut app, KeyCode::Esc);
    assert!(app.confirm.is_none() && app.indexes.is_some());
    assert_eq!(crate::index::roots().len(), 2);

    // Yes: the index of a goes; b's, the catalog and the files of a stay.
    press(&mut app, KeyCode::Delete);
    press(&mut app, KeyCode::Char('y'));
    let said = app.message.take().unwrap();
    assert!(said.contains("was deleted"), "{said}");
    assert_eq!(crate::index::roots(), std::slice::from_ref(&b));
    assert!(crate::catalog::about(&disk).is_some());
    assert_eq!(
        std::fs::read_to_string(a.join("one.txt")).unwrap(),
        "fatura"
    );
    assert_eq!(
        std::fs::read_to_string(a.join("two.txt")).unwrap(),
        "recibo"
    );
    let ix = app.indexes.as_ref().unwrap();
    assert_eq!(ix.entries.len(), 2);
    assert!(!ix.entries.iter().any(|e| e.path == a));
    assert!(ix.selected < ix.entries.len());

    // Gone between the question and Yes (another Xylem deleted it): said,
    // and nothing else is touched.
    app.delete_index_entry(What::Words, &a);
    let said = app.message.take().unwrap();
    assert!(said.contains("has no index"), "{said}");
    assert_eq!(crate::index::roots(), [b]);
    crate::disk_walk::TEST_TOP.with_borrow_mut(|t| *t = None);
}

#[cfg(feature = "index")]
#[test]
fn index_ignore_configured_leaves_matching_files_out() {
    let (tmp, mut app) = sample();
    crate::index::TEST_BASE.with_borrow_mut(|b| *b = Some(tmp.path().join(".indexes2")));
    app.options.index_ignore = vec!["sub".into(), "*.txt".into()];

    open_indexes(&mut app);
    press(&mut app, KeyCode::Char('w'));
    settle(&mut app);
    let said = app.message.take().unwrap();
    assert!(
        said.contains("1 file indexed, 0 already up to date"),
        "{said}"
    );
}

#[test]
fn seek_filters_by_git_type_and_dup_columns() {
    let (tmp, mut app) = sample();
    let p = tmp.path();

    // 1. Outside git repo: git is NULL for all files.
    seek_list(&mut app, "git IS NULL");
    assert_eq!(names(&app), ["a.rs", "b.txt"]);

    // 2. Type column: 'a.rs' is "Rust, ASCII text", 'b.txt' is "ASCII text".
    seek_list(&mut app, "type LIKE 'Rust%'");
    assert_eq!(names(&app), ["a.rs"]);

    seek_list(&mut app, "type = 'ASCII text'");
    assert_eq!(names(&app), ["b.txt"]);

    // 3. Duplicates: before Alt+D, dup is NULL.
    seek_list(&mut app, "dup IS NULL");
    assert_eq!(names(&app), ["a.rs", "b.txt"]);

    // Set up a duplicate file
    std::fs::write(p.join("a_dup.rs"), "fn main() {}\n").unwrap();
    app.apply(Command::Relog);
    assert!(names(&app).contains(&"a_dup.rs".to_string()));

    // Run duplicates (Alt+D) with min_size = 0
    app.options.duplicates_min_size = 0;
    alt(&mut app, 'd');
    finish_duplicates(&mut app);
    assert!(app.duplicates.is_some(), "duplicates view opened");
    // Return from duplicates view with Esc
    press(&mut app, KeyCode::Esc);
    assert!(app.duplicates.is_none(), "returned to file list");

    // Now a.rs and a_dup.rs are in duplicate group 1
    seek_list(&mut app, "dup = 1");
    assert_eq!(names(&app), ["a.rs", "a_dup.rs"]);

    seek_list(&mut app, "dup IS NULL");
    assert_eq!(names(&app), ["b.txt"]);

    // 4. Git status: init repo and track b.txt
    app.options.git = true;
    for pane in &mut app.panes {
        pane.git_enabled = true;
    }
    std::process::Command::new("git")
        .args(["init"])
        .current_dir(p)
        .output()
        .unwrap();
    std::process::Command::new("git")
        .args(["config", "user.email", "test@test.com"])
        .current_dir(p)
        .output()
        .unwrap();
    std::process::Command::new("git")
        .args(["config", "user.name", "Test"])
        .current_dir(p)
        .output()
        .unwrap();
    std::process::Command::new("git")
        .args(["add", "b.txt"])
        .current_dir(p)
        .output()
        .unwrap();
    std::process::Command::new("git")
        .args(["commit", "-m", "init"])
        .current_dir(p)
        .output()
        .unwrap();

    // Now b.txt is tracked and clean ("  "), a.rs and a_dup.rs are untracked ("??")
    seek_list(&mut app, "git = '??'");
    assert_eq!(names(&app), ["a.rs", "a_dup.rs"]);

    seek_list(&mut app, "git = '  '");
    assert_eq!(names(&app), ["b.txt"]);
}

/// Indexes the branch of the sample with Alt+N in seeK, and opens Branch.
#[cfg(feature = "index")]
fn indexed_sample() -> (tempfile::TempDir, App) {
    let (tmp, mut app) = sample();
    crate::index::TEST_BASE.with_borrow_mut(|b| *b = Some(tmp.path().join(".indexes")));
    open_indexes(&mut app);
    press(&mut app, KeyCode::Char('w'));
    settle(&mut app);
    close_indexes(&mut app);
    app.apply(Command::Branch);
    (tmp, app)
}

#[test]
#[cfg(feature = "index")]
fn k_finds_files_by_words_and_enter_shows_them_in_the_list() {
    let (_tmp, mut app) = indexed_sample();
    press(&mut app, KeyCode::Char('k'));
    type_text(&mut app, "main");
    // The index answers in a thread.
    settle(&mut app);
    let seek = app.seek.as_ref().unwrap();
    assert_eq!(seek_names(&app), ["a.rs"]);
    assert!(seek.results[0].snippet.as_ref().unwrap().contains("main"));
    // Enter: the list shows it, with the cursor on it.
    press(&mut app, KeyCode::Enter);
    assert!(app.seek.is_none());
    assert_eq!(names(&app), ["a.rs"]);
    let a_ref = app.selected_file().unwrap();
    assert_eq!(app.file(a_ref).name, "a.rs");
    press(&mut app, KeyCode::Char('t'));
    assert!(app.file(a_ref).tagged);
}

#[test]
#[cfg(feature = "index")]
fn seek_says_whether_the_index_answered_for_the_text() {
    let (tmp, mut app) = indexed_sample();
    press(&mut app, KeyCode::Char('k'));
    settle(&mut app);
    // Before anything is typed: the index that covers the folder.
    assert_eq!(
        app.seek.as_ref().unwrap().index_roots,
        [tmp.path().to_path_buf()]
    );
    type_text(&mut app, "main");
    settle(&mut app);
    let seek = app.seek.as_ref().unwrap();
    assert!(seek.reads_text);
    assert!(seek.from_index > 0);
    assert_eq!(seek.job.as_ref().unwrap().total(), 0, "nothing read");
}

#[test]
#[cfg(feature = "index")]
fn alt_w_in_seek_indexes_the_folder_and_comes_back() {
    let (tmp, mut app) = sample();
    crate::index::TEST_BASE.with_borrow_mut(|b| *b = Some(tmp.path().join(".indexes")));
    press(&mut app, KeyCode::Char('k'));
    settle(&mut app);
    assert!(app.seek.as_ref().unwrap().index_roots.is_empty());
    alt(&mut app, 'w');
    assert!(app.indexes.is_some(), "on the indexes screen");
    settle(&mut app);
    // Esc: the box again.
    press(&mut app, KeyCode::Esc);
    assert!(app.indexes.is_none() && app.seek.is_some());
    type_text(&mut app, "main");
    settle(&mut app);
    let seek = app.seek.as_ref().unwrap();
    assert_eq!(seek.index_roots, [tmp.path().to_path_buf()]);
    assert!(seek.from_index > 0);
}

#[test]
fn ctrl_f_in_seek_opens_a_form_that_writes_the_condition() {
    use crate::seek_form::Field;
    let (_tmp, mut app) = sample();
    press(&mut app, KeyCode::Char('k'));
    type_text(&mut app, "ext = 'rs'");
    ctrl(&mut app, 'f');
    let form = app.seek.as_ref().unwrap().form.as_ref().expect("the form");
    // What was typed is in its field, and the cursor on it.
    assert_eq!(form.value(Field::Type), "rs");
    assert_eq!(form.at, 3);
    // Size, the next field: the line of the box is written from both.
    press(&mut app, KeyCode::Down);
    type_text(&mut app, "< 3");
    assert_eq!(
        app.seek.as_ref().unwrap().input.text,
        "ext = 'rs' AND size < 3"
    );
    settle(&mut app);
    assert_eq!(seek_names(&app), ["c.rs"]);
    // A size it cannot read: the field is said, and the line stays.
    type_text(&mut app, "x");
    let seek = app.seek.as_ref().unwrap();
    assert_eq!(
        seek.form.as_ref().unwrap().error.as_ref().unwrap().0,
        Field::Size
    );
    assert_eq!(seek.input.text, "ext = 'rs' AND size < 3");
    press(&mut app, KeyCode::Backspace);
    // Esc: back to the line, with what the form wrote; Enter: the list.
    press(&mut app, KeyCode::Esc);
    let seek = app.seek.as_ref().expect("the box stays");
    assert!(seek.form.is_none());
    assert_eq!(seek.input.text, "ext = 'rs' AND size < 3");
    settle(&mut app);
    press(&mut app, KeyCode::Enter);
    assert_eq!(names(&app), ["c.rs"]);
}

#[test]
fn f2_in_seek_looks_in_another_folder() {
    let (tmp, mut app) = sample();
    press(&mut app, KeyCode::Char('k'));
    press(&mut app, KeyCode::F(2));
    assert!(app.picker.is_some(), "a folder to pick");
    assert!(app.seek.is_some(), "the box waits under it");
    // What the picker gives when a folder is chosen.
    app.picker = None;
    app.seek_in(&tmp.path().join("sub"));
    type_text(&mut app, "ext = 'rs'");
    settle(&mut app);
    let seek = app.seek.as_ref().unwrap();
    assert_eq!(app.tree.path(seek.origin), tmp.path().join("sub"));
    let mut found = seek_names(&app);
    found.sort();
    assert_eq!(found, ["a.rs", "c.rs"]);
}

#[test]
fn ctrl_k_looks_among_the_tagged_files() {
    let (_tmp, mut app) = sample();
    app.apply(Command::Branch);
    ctrl(&mut app, 'k');
    type_text(&mut app, "main");
    settle(&mut app);
    assert!(seek_names(&app).is_empty());
    let why = app.seek.as_ref().unwrap().explanation.join("\n");
    assert!(why.contains("No file is tagged"), "{why}");
    press(&mut app, KeyCode::Esc);
    assert!(app.seek.is_none());
    for f in app.files.clone() {
        if app.file(f).name == "a.rs" {
            app.tree.file_mut(f.dir, f.idx).tagged = true;
        }
    }
    ctrl(&mut app, 'k');
    type_text(&mut app, "main");
    settle(&mut app);
    assert_eq!(seek_names(&app), ["a.rs"]);
}

#[test]
#[cfg(feature = "index")]
fn seek_ctrl_v_and_ctrl_t() {
    let (_tmp, mut app) = indexed_sample();
    press(&mut app, KeyCode::Char('k'));
    type_text(&mut app, "main");
    // The index answers in a thread.
    settle(&mut app);
    // Ctrl+T inside box toggles tag
    assert!(!app.seek.as_ref().unwrap().results[0].tagged);
    ctrl(&mut app, 't');
    assert!(app.seek.as_ref().unwrap().results[0].tagged);
    // Ctrl+V inside box opens file in viewer at snippet line
    ctrl(&mut app, 'v');
    assert!(app.seek.is_none());
    assert!(app.viewer.is_some());
    assert_eq!(
        app.viewer.as_ref().unwrap().note.as_deref(),
        Some("Line 1 of 1")
    );
}

#[test]
fn seek_navigation_f2_and_esc() {
    let (_tmp, mut app) = sample();
    app.apply(Command::Branch);
    seek_list(&mut app, "ext = 'rs'");
    press(&mut app, KeyCode::Char('k'));
    assert!(app.seek.is_some());
    // F2: the search of before.
    press(&mut app, KeyCode::F(2));
    assert_eq!(app.seek.as_ref().unwrap().input.text, "ext = 'rs'");
    settle(&mut app);
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Up);
    press(&mut app, KeyCode::PageDown);
    press(&mut app, KeyCode::PageUp);
    press(&mut app, KeyCode::Esc);
    assert!(app.seek.is_none());
}

/// The search runs in `tick`, which the main loop calls only while `busy()`:
/// the box once waited there for ever, and found nothing.
#[test]
#[cfg(feature = "index")]
fn the_seek_box_keeps_the_loop_awake_until_it_has_searched() {
    let (_tmp, mut app) = indexed_sample();
    press(&mut app, KeyCode::Char('k'));
    assert!(!app.busy(), "an empty box has nothing to do");
    type_text(&mut app, "main");
    assert!(app.busy(), "the typing waits for a tick");
    settle(&mut app);
    assert_eq!(seek_names(&app), ["a.rs"]);
}

/// Runs the fuzzy search to its end.
fn fuzzy_settle(app: &mut App) {
    for _ in 0..1000 {
        if !app.fuzzy_running() {
            return;
        }
        app.tick(Duration::from_millis(50));
    }
    panic!("the fuzzy search does not end");
}

/// The results of the `|` prompt, as shown, with `/` for the separator.
fn fuzzy_results(app: &App) -> Vec<String> {
    let fz = app.prompt.as_ref().and_then(Prompt::fuzzy).unwrap();
    let mut buf = String::new();
    fz.results
        .iter()
        .map(|r| {
            crate::fuzzy::result_text(&app.tree, &app.files, fz.source(), r.id, &mut buf).unwrap();
            buf.replace(std::path::MAIN_SEPARATOR, "/")
        })
        .collect()
}

/// The sample, logged all the way down, with the tree in front.
fn fuzzy_sample() -> (tempfile::TempDir, App) {
    let (tmp, mut app) = sample();
    app.apply(Command::Branch);
    app.apply(Command::Branch);
    app.focus = Focus::Tree;
    (tmp, app)
}

fn selected_file(app: &App) -> String {
    let f = app.files[app.file_state.selected().unwrap()];
    app.file_path(f)
        .strip_prefix(app.tree.path(ROOT))
        .unwrap()
        .to_string_lossy()
        .replace(std::path::MAIN_SEPARATOR, "/")
}

#[test]
fn fuzzy_in_the_tree_follows_the_best_folder_and_esc_goes_back() {
    let (_tmp, mut app) = fuzzy_sample();
    press(&mut app, KeyCode::Char('|'));
    assert!(app.is_fuzzy());
    assert!(fuzzy_results(&app).is_empty(), "nothing before typing");
    type_text(&mut app, "dp");
    fuzzy_settle(&mut app);
    assert_eq!(fuzzy_results(&app), ["sub/deep"]);
    assert_eq!(current_name(&app), "deep", "the cursor went to it");
    press(&mut app, KeyCode::Esc);
    assert!(app.prompt.is_none());
    assert_eq!(app.current(), ROOT, "Esc goes back");
}

#[test]
fn fuzzy_down_moves_the_cursor_and_enter_stays() {
    let (_tmp, mut app) = fuzzy_sample();
    press(&mut app, KeyCode::Char('|'));
    type_text(&mut app, "s");
    fuzzy_settle(&mut app);
    assert_eq!(fuzzy_results(&app), ["sub", "sub/deep"]);
    assert_eq!(current_name(&app), "sub");
    press(&mut app, KeyCode::Down);
    assert_eq!(current_name(&app), "deep");
    press(&mut app, KeyCode::Down);
    assert_eq!(current_name(&app), "deep", "stops at the last");
    press(&mut app, KeyCode::Home);
    assert_eq!(current_name(&app), "sub");
    press(&mut app, KeyCode::End);
    press(&mut app, KeyCode::Enter);
    assert!(app.prompt.is_none());
    assert_eq!(current_name(&app), "deep");
}

#[test]
fn fuzzy_enter_with_nothing_found_stays_open() {
    let (_tmp, mut app) = fuzzy_sample();
    press(&mut app, KeyCode::Char('|'));
    type_text(&mut app, "zzz");
    fuzzy_settle(&mut app);
    press(&mut app, KeyCode::Enter);
    assert!(app.is_fuzzy());
    assert_eq!(app.current(), ROOT);
}

#[test]
fn fuzzy_in_the_directory_finds_its_files_by_name() {
    let (_tmp, mut app) = sample();
    app.apply(Command::SwitchWindow);
    assert_eq!(app.focus, Focus::Files);
    press(&mut app, KeyCode::Char('|'));
    type_text(&mut app, "bt");
    fuzzy_settle(&mut app);
    assert_eq!(fuzzy_results(&app), ["b.txt"]);
    assert_eq!(selected_file(&app), "b.txt");
    press(&mut app, KeyCode::Esc);
    assert_eq!(selected_file(&app), "a.rs", "Esc goes back");
}

#[test]
fn fuzzy_in_the_branch_finds_files_by_their_path() {
    let (_tmp, mut app) = sample();
    app.apply(Command::Branch);
    press(&mut app, KeyCode::Char('|'));
    type_text(&mut app, "dpa");
    fuzzy_settle(&mut app);
    assert_eq!(fuzzy_results(&app), ["sub/deep/a.rs"]);
    assert_eq!(selected_file(&app), "sub/deep/a.rs");
    press(&mut app, KeyCode::Enter);
    assert!(app.prompt.is_none());
    assert_eq!(selected_file(&app), "sub/deep/a.rs");
}

#[test]
fn fuzzy_typing_more_finds_what_a_new_search_finds() {
    let (_tmp, mut app) = fuzzy_sample();
    press(&mut app, KeyCode::Char('|'));
    type_text(&mut app, "s");
    fuzzy_settle(&mut app);
    type_text(&mut app, "d");
    fuzzy_settle(&mut app);
    let narrowed = fuzzy_results(&app);
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Char('|'));
    type_text(&mut app, "sd");
    fuzzy_settle(&mut app);
    assert_eq!(fuzzy_results(&app), narrowed);
    assert_eq!(narrowed, ["sub/deep"]);
    // Keys before the search ends start it over each time: "s", whose
    // search has not run, then "su".
    press(&mut app, KeyCode::Backspace);
    assert!(app.fuzzy_running());
    type_text(&mut app, "u");
    fuzzy_settle(&mut app);
    assert_eq!(fuzzy_results(&app), ["sub", "sub/deep"]);
}

#[test]
fn fuzzy_starts_over_when_the_tree_is_read_again() {
    let (tmp, mut app) = fuzzy_sample();
    press(&mut app, KeyCode::Char('|'));
    type_text(&mut app, "fresh");
    fuzzy_settle(&mut app);
    assert!(fuzzy_results(&app).is_empty());
    create_dir_all(tmp.path().join("freshly")).unwrap();
    app.panes[0].tree.rescan(ROOT);
    assert!(app.fuzzy_running(), "the tree changed");
    fuzzy_settle(&mut app);
    assert_eq!(fuzzy_results(&app), ["freshly"]);
    assert_eq!(current_name(&app), "freshly");
}

#[test]
fn fuzzy_does_not_find_a_released_folder() {
    let (_tmp, mut app) = fuzzy_sample();
    press(&mut app, KeyCode::Down); // sub
    press(&mut app, KeyCode::Char('-'));
    press(&mut app, KeyCode::Char('|'));
    type_text(&mut app, "deep");
    fuzzy_settle(&mut app);
    assert!(fuzzy_results(&app).is_empty());
}

#[test]
fn fuzzy_results_are_drawn_with_the_window_above_them() {
    let (_tmp, mut app) = fuzzy_sample();
    press(&mut app, KeyCode::Char('|'));
    type_text(&mut app, "dp");
    fuzzy_settle(&mut app);
    let backend = ratatui::backend::TestBackend::new(100, 30);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal.draw(|f| crate::ui::draw(f, &mut app)).unwrap();
    let screen: String = terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .map(|c| c.symbol())
        .collect();
    assert!(screen.contains("Fuzzy find: folders"));
    assert!(screen.contains(&format!("sub{}deep", std::path::MAIN_SEPARATOR)));
    assert!(screen.contains("FUZZY: dp"));
    assert!(screen.contains(" 1 "), "the count");
}

#[cfg(unix)]
#[test]
fn fuzzy_marks_the_letters_after_a_direction_character_where_they_are() {
    let tmp = crate::testing::tempdir();
    create_dir_all(tmp.path().join("x\u{202E}dp")).unwrap();
    let mut app = App::new(tmp.path().to_path_buf());
    press(&mut app, KeyCode::Char('|'));
    type_text(&mut app, "dp");
    fuzzy_settle(&mut app);
    let backend = ratatui::backend::TestBackend::new(100, 30);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal.draw(|f| crate::ui::draw(f, &mut app)).unwrap();
    let buf = terminal.backend().buffer();
    assert!(
        buf.content()
            .iter()
            .all(|c| !c.symbol().contains('\u{202E}')),
        "the direction character never reaches the screen"
    );
    // The row of the result: "x" (its cell marked as changed), then the two
    // letters that matched, in bold.
    let bold = |x, y| {
        buf[(x, y)]
            .style()
            .add_modifier
            .contains(ratatui::style::Modifier::BOLD | ratatui::style::Modifier::UNDERLINED)
    };
    let row = (0..30).find(|&y| {
        (0..98).any(|x| {
            buf[(x, y)].symbol() == "x"
                && buf[(x + 1, y)].symbol() == "d"
                && buf[(x + 2, y)].symbol() == "p"
                && bold(x + 1, y)
                && bold(x + 2, y)
                && !bold(x, y)
        })
    });
    assert!(row.is_some(), "the marks are on d and p");
}

fn fuzzy_note(app: &App) -> String {
    let fz = app.prompt.as_ref().and_then(Prompt::fuzzy).unwrap();
    fz.note.clone().unwrap_or_default()
}

fn tagged_names(app: &App) -> Vec<String> {
    app.files
        .iter()
        .filter(|&&f| app.file(f).tagged)
        .map(|&f| app.file(f).name.to_string_lossy().into_owned())
        .collect()
}

#[test]
fn fuzzy_ctrl_t_tags_the_chosen_file_and_again_untags_it() {
    let (_tmp, mut app) = sample();
    app.apply(Command::SwitchWindow);
    press(&mut app, KeyCode::Char('|'));
    type_text(&mut app, "rs");
    fuzzy_settle(&mut app);
    assert_eq!(fuzzy_results(&app), ["a.rs"]);
    ctrl(&mut app, 't');
    assert!(app.is_fuzzy(), "the prompt stays open");
    assert_eq!(tagged_names(&app), ["a.rs"]);
    assert!(
        !app.fuzzy_running(),
        "tagging does not start the search over"
    );
    ctrl(&mut app, 't');
    assert!(tagged_names(&app).is_empty());
}

#[test]
fn fuzzy_ctrl_t_on_a_folder_tags_its_files_and_moves_down() {
    let (_tmp, mut app) = fuzzy_sample();
    press(&mut app, KeyCode::Char('|'));
    type_text(&mut app, "s");
    fuzzy_settle(&mut app);
    assert_eq!(fuzzy_results(&app), ["sub", "sub/deep"]);
    ctrl(&mut app, 't');
    assert_eq!(fuzzy_note(&app), "Tagged 1 file");
    let sub = app.tree.node(ROOT).children[0];
    assert!(app.tree.node(sub).files[0].tagged, "sub/c.rs");
    assert!(
        !app.fuzzy_running(),
        "tagging does not start the search over"
    );
    assert_eq!(fuzzy_results(&app), ["sub", "sub/deep"]);
    assert_eq!(current_name(&app), "deep", "the choice went down");
    ctrl(&mut app, 't');
    let deep = app.tree.node(sub).children[0];
    assert!(app.tree.node(deep).files[0].tagged, "sub/deep/a.rs");
    // Back on sub, whose files are all tagged: Ctrl+T untags them.
    press(&mut app, KeyCode::Home);
    ctrl(&mut app, 't');
    assert_eq!(fuzzy_note(&app), "Untagged 1 file");
    assert!(!app.tree.node(sub).files[0].tagged);
}

#[test]
fn fuzzy_alt_t_tags_the_list_and_says_the_option_for_the_rest() {
    let tmp = crate::testing::tempdir();
    for i in 0..600 {
        write(tmp.path().join(format!("f{i:03}.txt")), "").unwrap();
    }
    let mut app = App::new(tmp.path().to_path_buf());
    app.apply(Command::SwitchWindow);
    press(&mut app, KeyCode::Char('|'));
    type_text(&mut app, "f");
    fuzzy_settle(&mut app);
    assert_eq!(fuzzy_results(&app).len(), 500);
    alt(&mut app, 't');
    assert_eq!(tagged_names(&app).len(), 500, "only what the list shows");
    let note = fuzzy_note(&app);
    assert!(
        note.starts_with("Tagged 500 files from the 500 results shown (600 matched)"),
        "{note}"
    );
    assert!(
        note.contains(crate::app::fuzzy_cmd::TAG_ALL_OPTION),
        "{note}"
    );
    assert_eq!(
        app.message.as_deref(),
        Some(note.as_str()),
        "it stays after the prompt"
    );
    // With the option on, every match, and it says how many were not shown.
    app.options.fuzzy_tag_all = true;
    alt(&mut app, 't');
    assert_eq!(tagged_names(&app).len(), 600);
    let note = fuzzy_note(&app);
    assert_eq!(
        note,
        "Tagged 600 files from all 600 matches: 100 of them are not in the list"
    );
    assert!(!app.fuzzy_running());
}

#[test]
fn fuzzy_alt_t_while_searching_says_so() {
    let (_tmp, mut app) = sample();
    app.apply(Command::SwitchWindow);
    press(&mut app, KeyCode::Char('|'));
    type_text(&mut app, "rs");
    // No slice has run yet.
    alt(&mut app, 't');
    assert!(
        fuzzy_note(&app).starts_with("Searching: "),
        "{}",
        fuzzy_note(&app)
    );
}

#[test]
fn fuzzy_alt_t_skips_folders_not_logged() {
    let tmp = crate::testing::tempdir();
    for d in ["one", "two"] {
        create_dir_all(tmp.path().join(d)).unwrap();
        write(tmp.path().join(d).join("f"), "").unwrap();
    }
    let mut app = App::new(tmp.path().to_path_buf());
    press(&mut app, KeyCode::Char('|'));
    type_text(&mut app, "o");
    fuzzy_settle(&mut app);
    assert_eq!(fuzzy_results(&app), ["one", "two"]);
    // The cursor went to "one", which read it; "two" was never read.
    alt(&mut app, 't');
    assert_eq!(fuzzy_note(&app), "Tagged 1 file (1 folder not logged)");
    press(&mut app, KeyCode::Down);
    // Now it is read, and Ctrl+T has its file to tag.
    ctrl(&mut app, 't');
    assert_eq!(fuzzy_note(&app), "Tagged 1 file");
}

#[test]
fn fuzzy_shows_tagged_files_and_how_many_a_folder_has() {
    let (_tmp, mut app) = fuzzy_sample();
    press(&mut app, KeyCode::Char('|'));
    type_text(&mut app, "s");
    fuzzy_settle(&mut app);
    ctrl(&mut app, 't');
    let backend = ratatui::backend::TestBackend::new(100, 30);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal.draw(|f| crate::ui::draw(f, &mut app)).unwrap();
    let rows: Vec<String> = {
        let buf = terminal.backend().buffer();
        (0..30)
            .map(|y| (0..100).map(|x| buf[(x, y)].symbol()).collect())
            .collect()
    };
    assert!(rows.iter().any(|r| r.contains("  sub  1*")), "{rows:#?}");
    assert!(rows.iter().any(|r| r.contains("Tagged 1 file")), "the note");
}

#[test]
fn turning_the_time_read_off_asks_before_deleting_it() {
    let (tmp, mut app) = sample();
    let file = tmp.path().join("state/reading.toml");
    crate::reading::TEST_PATH.with(|p| *p.borrow_mut() = Some(file));
    let mut store = crate::reading::Store::default();
    for (id, seconds) in [("a", 60), ("b", 120)] {
        store.put(crate::reading::Record {
            id: id.into(),
            chapter: 3,
            seconds,
            title: Some(format!("Book {id}")),
            ..Default::default()
        });
    }
    crate::reading::save(&store).unwrap();
    app.options.reading_stats = true;
    app.options.reading_titles = true;
    let mut config = crate::config::Config {
        options: app.options.clone(),
        ..Default::default()
    };
    config.options.reading_titles = false;
    // The titles go at once, and nothing is asked of the time.
    app.save_settings(config.clone());
    assert!(app.confirm.is_none());
    let kept = crate::reading::load();
    assert!(
        kept.books
            .iter()
            .all(|b| b.title.is_none() && b.seconds > 0)
    );
    // The time read off: asked first; no keeps it.
    config.options.reading_stats = false;
    app.save_settings(config.clone());
    assert_eq!(
        app.confirm.as_ref().map(|c| c.question.as_str()),
        Some("Delete the reading time of 2 books?")
    );
    press(&mut app, KeyCode::Char('n'));
    assert_eq!(crate::reading::load().with_stats(), 2);
    // Turned on and off again, yes deletes it, and the places stay.
    app.options.reading_stats = true;
    app.save_settings(config);
    press(&mut app, KeyCode::Char('y'));
    let kept = crate::reading::load();
    assert_eq!(kept.with_stats(), 0);
    assert!(kept.books.iter().all(|b| b.chapter == 3));
    crate::reading::TEST_PATH.with(|p| *p.borrow_mut() = None);
}

// The look for a new version (docs/plans/update-check.md): never the
// network here, a fake fetch.

fn newer_version() -> Option<Vec<u8>> {
    Some(b"999.0.0\n".to_vec())
}

fn no_fetch() -> Option<Vec<u8>> {
    panic!("fetched without a yes")
}

/// An app whose configuration and check state are in `tmp`.
fn app_for_updates(fetch: crate::update::FetchFn) -> (tempfile::TempDir, App, PathBuf) {
    let (tmp, mut app) = sample();
    let file = tmp.path().join("cfg/config.toml");
    app.config_file = Some(file.clone());
    app.update_state = Some(tmp.path().join("state/update-check"));
    app.update_fetch = fetch;
    (tmp, app, file)
}

#[test]
fn the_question_comes_after_the_splash_and_yes_is_kept() {
    let (_tmp, mut app, file) = app_for_updates(newer_version);
    app.splash = Some(std::time::Instant::now() + SPLASH);
    app.start_update_check(crate::update::Decision::Ask);
    app.update_tick();
    assert!(app.confirm.is_none(), "not over the start screen");
    app.splash = None;
    app.update_tick();
    assert!(matches!(
        app.confirm.as_ref().map(|c| &c.kind),
        Some(ConfirmKind::CheckUpdates)
    ));
    press(&mut app, KeyCode::Char('y'));
    let (saved, err) = Config::load_from(&file);
    assert!(err.is_none());
    assert_eq!(saved.options.check_updates, Some(true));
    app.update.as_mut().unwrap().wait();
    app.message = None;
    app.update_tick();
    assert_eq!(
        app.update.as_ref().unwrap().newer(),
        Some(crate::update::Version(999, 0, 0))
    );
    // Asked once only.
    app.update_tick();
    assert!(app.confirm.is_none());
}

#[test]
fn no_is_kept_and_nothing_is_fetched() {
    let (_tmp, mut app, file) = app_for_updates(no_fetch);
    app.start_update_check(crate::update::Decision::Ask);
    app.update_tick();
    press(&mut app, KeyCode::Char('n'));
    assert!(app.update.is_none());
    let (saved, _) = Config::load_from(&file);
    assert_eq!(saved.options.check_updates, Some(false));
}

#[test]
fn esc_keeps_nothing_and_the_question_comes_back_next_time() {
    let (_tmp, mut app, file) = app_for_updates(no_fetch);
    app.start_update_check(crate::update::Decision::Ask);
    app.update_tick();
    press(&mut app, KeyCode::Esc);
    assert!(app.confirm.is_none() && app.update.is_none());
    assert!(!file.exists(), "nothing written");
    app.update_tick();
    assert!(app.confirm.is_none(), "not again in this run");
}

#[test]
fn an_answer_that_cannot_be_saved_holds_for_this_run() {
    let (_tmp, mut app, _file) = app_for_updates(no_fetch);
    app.config_error = Some("Config error".into());
    app.start_update_check(crate::update::Decision::Ask);
    app.update_tick();
    press(&mut app, KeyCode::Char('n'));
    assert_eq!(app.options.check_updates, Some(false));
    assert!(app.message.as_deref().unwrap().contains("Not saved"));
}

#[test]
fn not_asked_and_not_fetched_when_answered() {
    let (_tmp, mut app, _file) = app_for_updates(no_fetch);
    app.start_update_check(crate::update::Decision::DontCheck);
    app.update_tick();
    assert!(app.confirm.is_none() && app.update.is_none());
}

#[cfg(unix)]
fn finish_remote_edit(app: &mut App) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while app.remote_edit_job.is_some() && Instant::now() < deadline {
        app.tick(Duration::from_millis(30));
    }
    assert!(app.remote_edit_job.is_none(), "the remote edit did not end");
}

#[cfg(unix)]
fn success() -> std::process::ExitStatus {
    std::os::unix::process::ExitStatusExt::from_raw(0)
}

/// E on `name` in the remote window, once downloaded: the editor's command.
#[cfg(unix)]
fn edit_remote_file(app: &mut App, name: &str) -> Option<External> {
    app.focus = Focus::Files;
    let i = names(app).iter().position(|n| n == name).unwrap();
    app.file_state.select(Some(i));
    app.apply(Command::Edit);
    finish_remote_edit(app);
    app.external.take()
}

/// The copy edited, and its folder, are gone.
#[cfg(unix)]
fn assert_copy_gone(copy: &Path) {
    assert!(!copy.exists(), "{}", copy.display());
    assert!(!copy.parent().unwrap().exists(), "{}", copy.display());
}

/// Removes a copy kept by a test.
#[cfg(unix)]
fn remove_copy(copy: &Path) {
    let _ = fs::remove_dir_all(copy.parent().unwrap());
}

#[cfg(unix)]
#[test]
fn e_on_a_remote_machine_edits_the_file_there() {
    let Some((tmp, mut app)) = remote_sample() else {
        return;
    };
    let server = tmp.path().join("b.txt");
    let ext = edit_remote_file(&mut app, "b.txt").expect("the editor runs");
    let copy = ext.file.unwrap();
    assert!(
        copy.starts_with(platform::run_dir().unwrap()),
        "{}",
        copy.display()
    );
    assert_ne!(copy, server);
    assert_eq!(copy.file_name().unwrap(), "b.txt");
    let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&copy), 0o600);
    assert_eq!(mode(copy.parent().unwrap()), 0o700);
    assert_eq!(fs::read(&copy).unwrap(), b"b");
    assert_eq!(app.message, None);

    write(&copy, "new\n").unwrap();
    app.after_external(Ok(success()));
    assert_eq!(
        app.message.as_deref(),
        Some("Sending b.txt to test@testhost...")
    );
    finish_remote_edit(&mut app);
    assert_eq!(fs::read(&server).unwrap(), b"new\n");
    assert_eq!(app.message.as_deref(), Some("Saved b.txt on test@testhost"));
    assert_copy_gone(&copy);
    assert!(app.remote_edits.is_empty() && app.editing_remote.is_none());
}

#[cfg(unix)]
#[test]
fn e_in_the_viewer_of_a_remote_file_edits_it() {
    let Some((tmp, mut app)) = remote_sample() else {
        return;
    };
    press(&mut app, KeyCode::Enter);
    let i = names(&app).iter().position(|n| n == "b.txt").unwrap();
    app.file_state.select(Some(i));
    press(&mut app, KeyCode::Char('v'));
    assert!(app.viewer.is_some());
    press(&mut app, KeyCode::Char('e'));
    finish_remote_edit(&mut app);
    let copy = app.external.take().expect("the editor runs").file.unwrap();
    assert_ne!(copy, tmp.path().join("b.txt"));
    assert_eq!(fs::read(&copy).unwrap(), b"b");
    write(&copy, "new text\n").unwrap();
    app.after_external(Ok(success()));
    finish_remote_edit(&mut app);
    assert_eq!(fs::read(tmp.path().join("b.txt")).unwrap(), b"new text\n");
    let viewer = app.viewer.as_ref().expect("viewer still open");
    assert_eq!(viewer.visible_lines(1), ["new text"]);
}

#[cfg(unix)]
#[test]
fn a_link_edits_its_target() {
    let (tmp, mut app) = sample();
    std::os::unix::fs::symlink("b.txt", tmp.path().join("link")).unwrap();
    let Some(remote) = crate::remote::for_tests(tmp.path()) else {
        return;
    };
    app.panes[0] = Pane::from_remote(remote);
    let copy = edit_remote_file(&mut app, "link").unwrap().file.unwrap();
    assert_eq!(copy.file_name().unwrap(), "b.txt");
    let said = app.message.take().unwrap();
    assert!(said.starts_with("Editing /"), "{said}");
    assert!(said.ends_with("/b.txt on test@testhost"), "{said}");
    write(&copy, "new\n").unwrap();
    app.after_external(Ok(success()));
    finish_remote_edit(&mut app);
    assert_eq!(app.message.as_deref(), Some("Saved b.txt on test@testhost"));
    assert_eq!(fs::read(tmp.path().join("b.txt")).unwrap(), b"new\n");
    assert!(
        fs::symlink_metadata(tmp.path().join("link"))
            .unwrap()
            .is_symlink()
    );
}

#[cfg(unix)]
#[test]
fn an_unchanged_copy_sends_nothing() {
    let Some((tmp, mut app)) = remote_sample() else {
        return;
    };
    let server = tmp.path().join("b.txt");
    let old = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
    fs::File::options()
        .write(true)
        .open(&server)
        .unwrap()
        .set_modified(old)
        .unwrap();
    let copy = edit_remote_file(&mut app, "b.txt").unwrap().file.unwrap();
    app.after_external(Ok(success()));
    assert!(app.remote_edit_job.is_none());
    let said = app.message.take().unwrap();
    assert!(said.starts_with("No changes; nothing sent"), "{said}");
    assert_eq!(fs::metadata(&server).unwrap().modified().unwrap(), old);
    assert_copy_gone(&copy);
    assert!(app.remote_edits.is_empty());
}

#[cfg(unix)]
#[test]
fn a_deleted_copy_sends_nothing() {
    let Some((tmp, mut app)) = remote_sample() else {
        return;
    };
    let copy = edit_remote_file(&mut app, "b.txt").unwrap().file.unwrap();
    fs::remove_file(&copy).unwrap();
    app.after_external(Ok(success()));
    assert!(app.remote_edit_job.is_none());
    assert_eq!(
        app.message.as_deref(),
        Some("The copy was deleted; nothing sent to test@testhost")
    );
    assert_eq!(fs::read(tmp.path().join("b.txt")).unwrap(), b"b");
    assert_copy_gone(&copy);
    assert!(app.remote_edits.is_empty());
}

#[cfg(unix)]
#[test]
fn an_empty_copy_asks_first() {
    let Some((tmp, mut app)) = remote_sample() else {
        return;
    };
    let server = tmp.path().join("b.txt");
    let copy = edit_remote_file(&mut app, "b.txt").unwrap().file.unwrap();
    write(&copy, "").unwrap();
    app.after_external(Ok(success()));
    assert_eq!(
        app.confirm.as_ref().unwrap().question,
        "The copy of b.txt is empty. Empty it on test@testhost?"
    );
    press(&mut app, KeyCode::Char('n'));
    assert!(app.remote_edit_job.is_none());
    assert_eq!(fs::read(&server).unwrap(), b"b");
    assert!(copy.exists());

    // Back from the editor again, this time emptied on purpose.
    app.editing_remote = Some(0);
    app.after_remote_edit();
    press(&mut app, KeyCode::Char('y'));
    finish_remote_edit(&mut app);
    assert_eq!(app.message.as_deref(), Some("Saved b.txt on test@testhost"));
    assert_eq!(fs::read(&server).unwrap(), b"");
    assert_copy_gone(&copy);
}

#[cfg(unix)]
#[test]
fn a_copy_over_the_limit_is_kept() {
    let Some((tmp, mut app)) = remote_sample() else {
        return;
    };
    let copy = edit_remote_file(&mut app, "b.txt").unwrap().file.unwrap();
    write(
        &copy,
        vec![b'x'; crate::remote::edit::EDIT_LIMIT as usize + 1],
    )
    .unwrap();
    app.after_external(Ok(success()));
    assert!(app.remote_edit_job.is_none());
    assert_eq!(
        app.message.take().unwrap(),
        format!(
            "The copy is over 1 MiB; not sent. It stays at {}",
            copy.display()
        )
    );
    assert!(copy.exists());
    assert_eq!(fs::read(tmp.path().join("b.txt")).unwrap(), b"b");
    remove_copy(&copy);
}

#[cfg(unix)]
#[test]
fn a_file_over_the_limit_is_not_downloaded() {
    let Some((tmp, mut app)) = remote_sample() else {
        return;
    };
    write(
        tmp.path().join("b.txt"),
        vec![b'x'; crate::remote::edit::EDIT_LIMIT as usize + 1],
    )
    .unwrap();
    assert!(edit_remote_file(&mut app, "b.txt").is_none());
    assert_eq!(
        app.message.as_deref(),
        Some(
            "Too large to edit on the remote machine (over 1 MiB): Copy it here, edit, Copy it back"
        )
    );
    assert!(app.remote_edits.is_empty() && app.editing_remote.is_none());
}

/// E again on `name`, with no download expected: what is asked.
#[cfg(unix)]
fn edit_again(app: &mut App, name: &str) -> String {
    app.focus = Focus::Files;
    let i = names(app).iter().position(|n| n == name).unwrap();
    app.file_state.select(Some(i));
    app.apply(Command::Edit);
    assert!(app.remote_edit_job.is_none(), "nothing downloaded");
    app.confirm.as_ref().expect("a question").question.clone()
}

#[cfg(unix)]
#[test]
fn a_file_changed_on_the_server_asks_before_overwriting() {
    let Some((tmp, mut app)) = remote_sample() else {
        return;
    };
    let server = tmp.path().join("b.txt");
    let copy = edit_remote_file(&mut app, "b.txt").unwrap().file.unwrap();
    write(&server, "other\n").unwrap();
    write(&copy, "mine\n").unwrap();
    app.after_external(Ok(success()));
    finish_remote_edit(&mut app);
    let confirm = app.confirm.as_ref().expect("asked");
    assert_eq!(
        confirm.question,
        "b.txt changed on test@testhost while you edited it. Overwrite it?"
    );
    assert_eq!(confirm.options, ["Overwrite", "Do not send"]);
    assert!(matches!(
        confirm.kind,
        ConfirmKind::RemoteChanged { resend: false, .. }
    ));
    press(&mut app, KeyCode::Char('d'));
    assert_eq!(
        app.message.take().unwrap(),
        format!("Not sent. Your copy stays at {}", copy.display())
    );
    assert!(app.remote_edit_job.is_none());
    assert_eq!(fs::read(&server).unwrap(), b"other\n");
    assert_eq!(fs::read(&copy).unwrap(), b"mine\n");

    // E again: the copy not sent is offered first.
    assert_eq!(
        edit_again(&mut app, "b.txt"),
        "b.txt has a copy not sent to test@testhost. Send it, or download again?"
    );
    assert_eq!(
        app.confirm.as_ref().unwrap().options,
        ["Send it", "Download again", "Cancel"]
    );
    press(&mut app, KeyCode::Char('s'));
    finish_remote_edit(&mut app);
    // Still compared with what was first downloaded.
    let confirm = app.confirm.as_ref().expect("asked again");
    assert_eq!(
        confirm.question,
        "b.txt changed on test@testhost since you opened it (a send that failed, or someone \
         else). Overwrite it?"
    );
    assert!(matches!(
        confirm.kind,
        ConfirmKind::RemoteChanged { resend: true, .. }
    ));
    press(&mut app, KeyCode::Char('o'));
    finish_remote_edit(&mut app);
    assert_eq!(app.message.as_deref(), Some("Saved b.txt on test@testhost"));
    assert_eq!(fs::read(&server).unwrap(), b"mine\n");
    assert_copy_gone(&copy);
    assert!(app.remote_edits.is_empty());
}

#[cfg(unix)]
#[test]
fn download_again_drops_the_copy() {
    let Some((tmp, mut app)) = remote_sample() else {
        return;
    };
    let server = tmp.path().join("b.txt");
    let failed = std::process::Command::new("false").status().unwrap();
    let copy = edit_remote_file(&mut app, "b.txt").unwrap().file.unwrap();
    write(&copy, "mine\n").unwrap();
    app.after_external(Ok(failed));
    assert!(copy.exists());
    write(&server, "fresh\n").unwrap();

    // Cancel leaves it as it is.
    edit_again(&mut app, "b.txt");
    press(&mut app, KeyCode::Char('c'));
    assert!(app.remote_edit_job.is_none() && app.external.is_none());
    assert_eq!(fs::read(&copy).unwrap(), b"mine\n");

    edit_again(&mut app, "b.txt");
    press(&mut app, KeyCode::Char('d'));
    finish_remote_edit(&mut app);
    let new = app.external.take().expect("the editor runs").file.unwrap();
    assert_copy_gone(&copy);
    assert_eq!(fs::read(&new).unwrap(), b"fresh\n");
    assert_eq!(app.remote_edits.len(), 1);
    app.after_external(Ok(success()));
    assert_copy_gone(&new);
    assert!(app.remote_edits.is_empty());
}

/// An edit whose copy stays: the editor failed, so nothing was sent.
#[cfg(unix)]
fn keep_a_copy(app: &mut App, name: &str) -> PathBuf {
    let failed = std::process::Command::new("false").status().unwrap();
    let copy = edit_remote_file(app, name).unwrap().file.unwrap();
    write(&copy, "mine\n").unwrap();
    app.after_external(Ok(failed));
    assert!(copy.exists());
    copy
}

#[cfg(unix)]
#[test]
fn quitting_with_an_unsent_copy_asks_first() {
    let Some((_tmp, mut app)) = remote_sample() else {
        return;
    };
    let copy = keep_a_copy(&mut app, "b.txt");
    assert_eq!(app.unsent_copies(), 1);
    app.options.confirm_quit = false;
    press(&mut app, KeyCode::Char('q'));
    assert_eq!(
        app.confirm.as_ref().unwrap().question,
        "1 edited copy was not sent to the remote machine and will be lost. Quit anyway?"
    );
    press(&mut app, KeyCode::Char('n'));
    assert!(!app.should_quit && copy.exists() && app.confirm.is_none());
    press(&mut app, KeyCode::Char('q'));
    press(&mut app, KeyCode::Char('y'));
    assert!(app.should_quit);
    // A "Quit?" asked before the copy was left goes through this question.
    app.should_quit = false;
    app.confirmed(ConfirmKind::Quit, 'y');
    assert!(!app.should_quit && app.confirm.is_some());
    app.confirm = None;
    app.apply(Command::QuitChangeDir);
    assert!(app.confirm.is_some() && app.quit_dir.is_none());
    press(&mut app, KeyCode::Char('y'));
    assert!(app.should_quit && app.quit_dir.is_some());
    remove_copy(&copy);
}

#[cfg(unix)]
#[test]
fn quitting_with_two_unsent_copies_says_two() {
    let Some((_tmp, mut app)) = remote_sample() else {
        return;
    };
    let a = keep_a_copy(&mut app, "b.txt");
    let b = keep_a_copy(&mut app, "a.rs");
    assert_eq!(app.unsent_copies(), 2);
    app.options.confirm_quit = true;
    app.apply(Command::Quit);
    assert_eq!(
        app.confirm.as_ref().unwrap().question,
        "2 edited copies were not sent to the remote machine and will be lost. Quit anyway?"
    );
    remove_copy(&a);
    remove_copy(&b);
}

#[test]
fn quitting_without_unsent_copies_is_as_before() {
    let (_tmp, mut app) = sample();
    assert_eq!(app.unsent_copies(), 0);
    app.options.confirm_quit = false;
    app.apply(Command::Quit);
    assert!(app.should_quit && app.confirm.is_none());
    app.should_quit = false;
    app.options.confirm_quit = true;
    app.apply(Command::Quit);
    assert_eq!(app.confirm.as_ref().unwrap().question, "Quit Xylem?");
    press(&mut app, KeyCode::Char('y'));
    assert!(app.should_quit);
}

#[cfg(unix)]
#[test]
fn copy_folders_never_collide() {
    let Some((_t1, mut one)) = remote_sample() else {
        return;
    };
    let Some((_t2, mut two)) = remote_sample() else {
        return;
    };
    let a = keep_a_copy(&mut one, "b.txt");
    let b = keep_a_copy(&mut two, "b.txt");
    assert_ne!(a.parent(), b.parent());
    // A fresh App must not take the number of a folder already deleted.
    remove_copy(&a);
    let Some((_t3, mut three)) = remote_sample() else {
        return;
    };
    let c = keep_a_copy(&mut three, "b.txt");
    assert_ne!(a.parent(), c.parent());
    remove_copy(&b);
    remove_copy(&c);
}

#[test]
fn the_quit_question_names_the_running_program_too() {
    assert_eq!(
        remote_edit::quit_unsent_question(1, Some("vim".into())),
        "1 edited copy was not sent to the remote machine and will be lost, and the terminal is running vim. Quit anyway?"
    );
    assert_eq!(
        remote_edit::quit_unsent_question(2, None),
        "2 edited copies were not sent to the remote machine and will be lost. Quit anyway?"
    );
}

#[cfg(unix)]
#[test]
fn a_link_to_a_file_with_a_copy_not_sent_asks_too() {
    let (tmp, mut app) = sample();
    std::os::unix::fs::symlink("b.txt", tmp.path().join("link")).unwrap();
    let Some(remote) = crate::remote::for_tests(tmp.path()) else {
        return;
    };
    app.panes[0] = Pane::from_remote(remote);
    let failed = std::process::Command::new("false").status().unwrap();
    let copy = edit_remote_file(&mut app, "b.txt").unwrap().file.unwrap();
    write(&copy, "mine\n").unwrap();
    app.after_external(Ok(failed));
    // Another name for the same file: known once it is fetched.
    assert!(edit_remote_file(&mut app, "link").is_none());
    assert_eq!(
        app.confirm.as_ref().expect("asked").question,
        "b.txt has a copy not sent to test@testhost. Send it, or download again?"
    );
    assert_eq!(app.remote_edits.len(), 1);
    press(&mut app, KeyCode::Char('s'));
    finish_remote_edit(&mut app);
    assert_eq!(app.message.as_deref(), Some("Saved b.txt on test@testhost"));
    assert_eq!(fs::read(tmp.path().join("b.txt")).unwrap(), b"mine\n");
    assert_copy_gone(&copy);
}

#[cfg(unix)]
#[test]
fn a_dead_connection_reconnects_to_send() {
    let Some((tmp, mut app)) = remote_sample() else {
        return;
    };
    let copy = edit_remote_file(&mut app, "b.txt").unwrap().file.unwrap();
    app.remote.clone().unwrap().kill_for_tests();
    write(&copy, "mine\n").unwrap();
    app.after_external(Ok(success()));
    assert!(app.remote_edit_job.is_none());
    assert!(matches!(app.connecting, Some((ConnectFor::Edit(_), _))));
    assert_eq!(
        app.message.as_deref(),
        Some("Connecting to test@testhost to send b.txt... (Esc cancels)")
    );
    // The real ssh cannot reach testhost: Esc gives up at once.
    press(&mut app, KeyCode::Esc);
    assert!(app.connecting.is_none());
    assert_eq!(
        app.message.take().unwrap(),
        format!(
            "Not saved on test@testhost: cancelled. Your copy stays at {}",
            copy.display()
        )
    );
    assert_eq!(fs::read(tmp.path().join("b.txt")).unwrap(), b"b");
    assert_eq!(fs::read(&copy).unwrap(), b"mine\n");
    remove_copy(&copy);
}

#[cfg(unix)]
#[test]
fn the_window_can_go_elsewhere_while_editing() {
    let Some((tmp, mut app)) = remote_sample() else {
        return;
    };
    let copy = edit_remote_file(&mut app, "b.txt").unwrap().file.unwrap();
    app.panes[0] = Pane::new(tmp.path().to_path_buf());
    assert!(app.remote.is_none());
    write(&copy, "new\n").unwrap();
    app.after_external(Ok(success()));
    finish_remote_edit(&mut app);
    assert_eq!(app.message.as_deref(), Some("Saved b.txt on test@testhost"));
    assert_eq!(fs::read(tmp.path().join("b.txt")).unwrap(), b"new\n");
    assert_copy_gone(&copy);
}

#[cfg(unix)]
#[test]
fn the_framed_editor_returns_the_same_way() {
    let Some((tmp, mut app)) = remote_sample() else {
        return;
    };
    app.options.editor_in_frame = true;
    let copy = edit_remote_file(&mut app, "b.txt").unwrap().file.unwrap();
    // The framed editor's return calls the same hook as the external one.
    let ext = shell::editor_command("printf 'framed\\n' > %f", &copy, copy.parent().unwrap());
    app.start_framed_editor(ext).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while app.editor_pty.is_some() && Instant::now() < deadline {
        app.editor_tick();
        std::thread::sleep(Duration::from_millis(15));
    }
    assert!(app.editor_pty.is_none(), "framed editor did not exit");
    finish_remote_edit(&mut app);
    assert_eq!(app.message.as_deref(), Some("Saved b.txt on test@testhost"));
    assert_eq!(fs::read(tmp.path().join("b.txt")).unwrap(), b"framed\n");
    assert_copy_gone(&copy);

    // And called directly, the same.
    let copy = edit_remote_file(&mut app, "b.txt").unwrap().file.unwrap();
    write(&copy, "again\n").unwrap();
    app.after_remote_edit();
    finish_remote_edit(&mut app);
    assert_eq!(fs::read(tmp.path().join("b.txt")).unwrap(), b"again\n");
    assert_copy_gone(&copy);
}

#[cfg(unix)]
#[test]
fn a_remote_edit_waits_for_the_one_in_progress_and_esc_drops_the_download() {
    let Some((_tmp, mut app)) = remote_sample() else {
        return;
    };
    app.focus = Focus::Files;
    let i = names(&app).iter().position(|n| n == "b.txt").unwrap();
    app.file_state.select(Some(i));
    app.apply(Command::Edit);
    assert!(app.remote_edit_job.is_some());
    app.apply(Command::Edit);
    assert_eq!(
        app.message.as_deref(),
        Some("Wait for the remote edit in progress")
    );
    press(&mut app, KeyCode::Esc);
    assert!(app.remote_edit_job.is_none());
    assert_eq!(app.message.as_deref(), Some("Download of b.txt cancelled"));
    std::thread::sleep(Duration::from_millis(100));
    app.tick(Duration::from_millis(30));
    assert!(app.external.is_none() && app.remote_edits.is_empty());
}

#[cfg(unix)]
#[test]
fn a_download_waits_for_the_framed_editor_open() {
    let Some((tmp, mut app)) = remote_sample() else {
        return;
    };
    app.focus = Focus::Files;
    let i = names(&app).iter().position(|n| n == "b.txt").unwrap();
    app.file_state.select(Some(i));
    app.apply(Command::Edit);
    // A framed editor on a file here, opened while the download goes on.
    let local = tmp.path().join("a.rs");
    let ext = shell::editor_command("sleep 0.6; printf 'mine\\n' > %f", &local, tmp.path());
    app.start_framed_editor(ext).unwrap();
    let until = Instant::now() + Duration::from_millis(300);
    while Instant::now() < until {
        app.tick(Duration::from_millis(30));
    }
    assert!(app.editor_pty.is_some(), "the framed editor was replaced");
    assert!(app.external.is_none() && app.remote_edit_job.is_some());

    let deadline = Instant::now() + Duration::from_secs(5);
    while app.editor_pty.is_some() && Instant::now() < deadline {
        app.editor_tick();
        std::thread::sleep(Duration::from_millis(15));
    }
    assert!(app.editor_pty.is_none(), "framed editor did not exit");
    assert_eq!(fs::read(&local).unwrap(), b"mine\n");
    finish_remote_edit(&mut app);
    let copy = app
        .external
        .take()
        .expect("the remote editor")
        .file
        .unwrap();
    assert_eq!(copy.file_name().unwrap(), "b.txt");
    app.after_external(Ok(success()));
    assert_copy_gone(&copy);
}

#[cfg(unix)]
#[test]
fn quitting_waits_for_a_send_but_not_for_a_download() {
    let Some((_tmp, mut app)) = remote_sample() else {
        return;
    };
    let copy = edit_remote_file(&mut app, "b.txt").unwrap().file.unwrap();
    write(&copy, "new\n").unwrap();
    app.after_external(Ok(success()));
    assert!(app.remote_edit_job.is_some());
    let why = "Sending b.txt to test@testhost; quit when it is saved";
    app.options.confirm_quit = false;
    app.apply(Command::Quit);
    assert!(!app.should_quit && app.confirm.is_none());
    assert_eq!(app.message.as_deref(), Some(why));
    finish_remote_edit(&mut app);
    assert_eq!(app.message.as_deref(), Some("Saved b.txt on test@testhost"));
    assert_copy_gone(&copy);

    // Another send: refused again the first time, Alt+Q too, and a question
    // asked before the send started is answered the same way.
    let copy = edit_remote_file(&mut app, "b.txt").unwrap().file.unwrap();
    write(&copy, "newer\n").unwrap();
    app.after_external(Ok(success()));
    assert!(app.remote_edit_job.is_some());
    app.confirmed(ConfirmKind::Quit, 'y');
    assert!(!app.should_quit && app.confirm.is_none());
    assert_eq!(app.message.as_deref(), Some(why));
    finish_remote_edit(&mut app);
    let copy = edit_remote_file(&mut app, "b.txt").unwrap().file.unwrap();
    write(&copy, "newest\n").unwrap();
    app.after_external(Ok(success()));
    app.message = None;
    app.apply(Command::QuitChangeDir);
    assert!(!app.should_quit && app.confirm.is_none() && app.quit_dir.is_none());
    assert_eq!(app.message.as_deref(), Some(why));
    finish_remote_edit(&mut app);
    assert_copy_gone(&copy);

    app.apply(Command::Edit);
    assert!(app.remote_edit_job.is_some());
    app.apply(Command::Quit);
    assert!(app.should_quit);
}

/// A send that never ends must not keep Xylem open: the second Quit asks.
#[cfg(unix)]
#[test]
fn quitting_twice_during_a_send_asks() {
    let Some((_tmp, mut app)) = remote_sample() else {
        return;
    };
    let copy = edit_remote_file(&mut app, "b.txt").unwrap().file.unwrap();
    write(&copy, "new\n").unwrap();
    app.after_external(Ok(success()));
    // Not polled: the send goes on as long as the test wants.
    assert!(app.remote_edit_job.is_some());
    app.options.confirm_quit = false;
    app.apply(Command::Quit);
    assert!(app.confirm.is_none());
    assert_eq!(
        app.message.as_deref(),
        Some("Sending b.txt to test@testhost; quit when it is saved")
    );
    let question = "The send of b.txt to test@testhost has not finished; quitting now may leave \
                    it cut on the server. Quit anyway?";
    app.apply(Command::Quit);
    let confirm = app.confirm.as_ref().expect("asked");
    assert_eq!(confirm.question, question);
    assert_eq!(confirm.options, ["Yes", "No"]);
    press(&mut app, KeyCode::Char('n'));
    assert!(!app.should_quit && app.confirm.is_none());
    // Alt+Q asks too, and Yes quits to its directory.
    app.apply(Command::QuitChangeDir);
    assert_eq!(app.confirm.as_ref().expect("asked").question, question);
    press(&mut app, KeyCode::Char('y'));
    assert!(app.should_quit);
    let dir = app.current_path();
    assert_eq!(app.quit_dir.as_deref(), Some(&*dir));

    // Yes to Quit, without a directory.
    app.should_quit = false;
    app.quit_dir = None;
    app.apply(Command::Quit);
    press(&mut app, KeyCode::Char('y'));
    assert!(app.should_quit && app.quit_dir.is_none());
    finish_remote_edit(&mut app);
    assert_copy_gone(&copy);
}

#[cfg(unix)]
#[test]
fn a_framed_editor_that_fails_sends_nothing() {
    let Some((tmp, mut app)) = remote_sample() else {
        return;
    };
    app.options.editor_in_frame = true;
    let copy = edit_remote_file(&mut app, "b.txt").unwrap().file.unwrap();
    // Vim's :cq after writing: the copy changed, but nothing is sent.
    let ext = shell::editor_command(
        "printf 'framed\\n' > %f; exit 1",
        &copy,
        copy.parent().unwrap(),
    );
    app.start_framed_editor(ext).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while app.editor_pty.is_some() && Instant::now() < deadline {
        app.editor_tick();
        std::thread::sleep(Duration::from_millis(15));
    }
    assert!(app.editor_pty.is_none(), "framed editor did not exit");
    assert!(app.remote_edit_job.is_none());
    assert_eq!(
        app.message.take().unwrap(),
        format!(
            "The editor exited with exit status: 1; nothing sent. Your copy stays at {}",
            copy.display()
        )
    );
    assert_eq!(fs::read(tmp.path().join("b.txt")).unwrap(), b"b");
    assert_eq!(fs::read(&copy).unwrap(), b"framed\n");
    assert_eq!(app.remote_edits.len(), 1);
    remove_copy(&copy);
}

#[cfg(unix)]
#[test]
fn esc_on_a_remote_edit_question_is_its_no() {
    let Some((tmp, mut app)) = remote_sample() else {
        return;
    };
    let server = tmp.path().join("b.txt");
    // Emptied: Esc keeps the copy and says where.
    let copy = edit_remote_file(&mut app, "b.txt").unwrap().file.unwrap();
    write(&copy, "").unwrap();
    app.after_external(Ok(success()));
    assert!(matches!(
        app.confirm.as_ref().expect("asked").kind,
        ConfirmKind::EmptyRemoteFile { .. }
    ));
    press(&mut app, KeyCode::Esc);
    assert!(app.confirm.is_none() && app.remote_edit_job.is_none());
    assert_eq!(
        app.message.take().unwrap(),
        format!(
            "Nothing sent to test@testhost. Your copy stays at {}",
            copy.display()
        )
    );
    assert_eq!(fs::read(&server).unwrap(), b"b");

    // E again, and Esc on "a copy not sent": Cancel.
    assert_eq!(
        edit_again(&mut app, "b.txt"),
        "b.txt has a copy not sent to test@testhost. Send it, or download again?"
    );
    press(&mut app, KeyCode::Esc);
    assert!(app.confirm.is_none() && app.remote_edit_job.is_none());
    assert!(app.message.is_none());
    assert!(copy.exists());
    // Leaves the copy edited, and the server's file changed.
    write(&copy, "mine\n").unwrap();
    write(&server, "other\n").unwrap();
    app.apply(Command::Edit);
    press(&mut app, KeyCode::Char('s'));
    finish_remote_edit(&mut app);
    assert!(matches!(
        app.confirm.as_ref().expect("asked").kind,
        ConfirmKind::RemoteChanged { .. }
    ));
    assert!(app.holds_a_send());
    // Changed on the server: Esc is "Do not send", and nothing is held.
    press(&mut app, KeyCode::Esc);
    assert!(app.confirm.is_none() && app.remote_edit_job.is_none());
    assert_eq!(
        app.message.take().unwrap(),
        format!("Not sent. Your copy stays at {}", copy.display())
    );
    assert!(!app.holds_a_send());
    assert_eq!(fs::read(&server).unwrap(), b"other\n");
    assert_eq!(fs::read(&copy).unwrap(), b"mine\n");
    remove_copy(&copy);
}

#[cfg(unix)]
#[test]
fn an_editor_that_fails_sends_nothing() {
    let Some((tmp, mut app)) = remote_sample() else {
        return;
    };
    let failed = std::process::Command::new("false").status().unwrap();
    let copy = edit_remote_file(&mut app, "b.txt").unwrap().file.unwrap();
    write(&copy, "new\n").unwrap();
    app.after_external(Ok(failed));
    assert!(app.remote_edit_job.is_none());
    assert_eq!(
        app.message.take().unwrap(),
        format!(
            "The editor exited with {failed}; nothing sent. Your copy stays at {}",
            copy.display()
        )
    );
    assert_eq!(fs::read(tmp.path().join("b.txt")).unwrap(), b"b");
    assert_eq!(fs::read(&copy).unwrap(), b"new\n");
    assert_eq!(app.remote_edits.len(), 1);
    remove_copy(&copy);

    // Unchanged, the usual message.
    let copy = edit_remote_file(&mut app, "b.txt").unwrap().file.unwrap();
    app.after_external(Ok(failed));
    let said = app.message.take().unwrap();
    assert!(said.starts_with("No changes; nothing sent"), "{said}");
    assert_copy_gone(&copy);
}

/// The paths J compares, left and right.
fn compared(app: &App) -> [PathBuf; 2] {
    let view = app.compare.as_ref().expect("the comparison is open");
    [view.sides[0].path.clone(), view.sides[1].path.clone()]
}

/// J, as it is typed: a capital letter jumps to a name.
fn jfc(app: &mut App) {
    press(app, KeyCode::Char('j'));
}

/// The kind of the open prompt is the one J asks with.
fn asks_what_to_compare(app: &App) -> bool {
    matches!(
        app.prompt.as_ref().map(|p| &p.kind),
        Some(PromptKind::CompareWith { .. })
    )
}

/// `dir` and a separator: how J's prompt starts.
fn with_separator(dir: &Path) -> String {
    format!("{}{}", dir.display(), std::path::MAIN_SEPARATOR)
}

#[test]
fn j_with_two_tagged_puts_the_older_left() {
    let tmp = crate::testing::tempdir();
    let at = |name: &str, secs: u64| {
        let path = tmp.path().join(name);
        write(&path, name).unwrap();
        fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(secs))
            .unwrap();
    };
    // The newer first in the list, and one more that is not tagged.
    at("a.txt", 9_000);
    at("b.txt", 1_000);
    at("c.txt", 5_000);
    let mut app = App::new(tmp.path().to_path_buf());
    press(&mut app, KeyCode::Enter);
    assert_eq!(names(&app), ["a.txt", "b.txt", "c.txt"]);
    press(&mut app, KeyCode::Char('t'));
    press(&mut app, KeyCode::Char('t'));
    // The cursor on c.txt, which is not tagged: the tags decide.
    jfc(&mut app);
    assert_eq!(
        compared(&app),
        [tmp.path().join("b.txt"), tmp.path().join("a.txt")]
    );
    assert!(app.message.is_none());

    // The same times: the list's order.
    at("a.txt", 1_000);
    let mut app = App::new(tmp.path().to_path_buf());
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('t'));
    press(&mut app, KeyCode::Char('t'));
    jfc(&mut app);
    assert_eq!(
        compared(&app),
        [tmp.path().join("a.txt"), tmp.path().join("b.txt")]
    );
}

#[cfg(unix)]
#[test]
fn j_with_a_tagged_fifo_says_so_and_does_not_block() {
    let tmp = crate::testing::tempdir();
    write(tmp.path().join("a.txt"), "a").unwrap();
    nix::unistd::mkfifo(&tmp.path().join("b.fifo"), nix::sys::stat::Mode::S_IRWXU).unwrap();
    let mut app = App::new(tmp.path().to_path_buf());
    press(&mut app, KeyCode::Enter);
    assert_eq!(names(&app), ["a.txt", "b.fifo"]);
    press(&mut app, KeyCode::Char('t'));
    press(&mut app, KeyCode::Char('t'));
    // Opening a FIFO would wait for a writer for ever.
    jfc(&mut app);
    assert!(app.compare.is_none());
    assert_eq!(app.message.as_deref(), Some("b.fifo is not a file"));
    // Nor under the cursor.
    press(&mut app, KeyCode::Char('t'));
    app.message = None;
    jfc(&mut app);
    assert!(app.compare.is_none() && app.prompt.is_none());
    assert_eq!(app.message.as_deref(), Some("b.fifo is not a file"));
}

#[test]
fn j_with_two_tagged_in_a_branch_compares_across_folders() {
    let (tmp, mut app) = sample();
    app.apply(Command::Branch);
    app.filespec = Filespec::parse("a.rs").unwrap();
    app.refresh_files();
    ctrl(&mut app, 't');
    jfc(&mut app);
    let [left, right] = compared(&app);
    let mut both = [left, right];
    both.sort();
    assert_eq!(
        both,
        [tmp.path().join("a.rs"), tmp.path().join("sub/deep/a.rs")]
    );
}

#[test]
fn j_split_compares_with_the_same_name() {
    let (tmp, mut app) = sample();
    let other = crate::testing::tempdir();
    write(other.path().join("a.rs"), "fn main() { other }\n").unwrap();
    press(&mut app, KeyCode::F(8));
    press(&mut app, KeyCode::Tab);
    app.log(other.path().to_str().unwrap()).unwrap();
    press(&mut app, KeyCode::Tab);
    assert_eq!(app.active, 0);
    press(&mut app, KeyCode::Enter);
    assert_eq!(names(&app)[0], "a.rs");
    jfc(&mut app);
    assert!(app.prompt.is_none());
    assert_eq!(
        compared(&app),
        [tmp.path().join("a.rs"), other.path().join("a.rs")]
    );
    let view = app.compare.as_ref().unwrap();
    assert_eq!(
        view.sides[1].text_lines().unwrap().get(0),
        Some("fn main() { other }")
    );
}

#[test]
fn j_split_without_the_name_asks() {
    let (tmp, mut app) = sample();
    let other = crate::testing::tempdir();
    write(other.path().join("a.rs"), "x").unwrap();
    // A folder with the name is not a file to compare with.
    create_dir_all(other.path().join("b.txt")).unwrap();
    press(&mut app, KeyCode::F(8));
    press(&mut app, KeyCode::Tab);
    app.log(other.path().to_str().unwrap()).unwrap();
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Down);
    assert_eq!(selected_file(&app), "b.txt");
    jfc(&mut app);
    assert!(app.compare.is_none());
    assert!(asks_what_to_compare(&app));
    let prompt = app.prompt.as_ref().unwrap();
    assert_eq!(prompt.input.text, with_separator(tmp.path()));
}

/// The screen split, the other window on `dir`, the focus back on the first
/// window and its files.
fn split_to(app: &mut App, dir: &Path) {
    press(app, KeyCode::F(8));
    press(app, KeyCode::Tab);
    app.log(dir.to_str().unwrap()).unwrap();
    press(app, KeyCode::Tab);
    press(app, KeyCode::Enter);
}

#[test]
fn j_split_on_the_same_folder_does_not_compare_a_file_with_itself() {
    let (tmp, mut app) = sample();
    split_to(&mut app, tmp.path());
    assert_eq!(names(&app)[0], "a.rs");
    jfc(&mut app);
    assert!(app.compare.is_none());
    assert!(asks_what_to_compare(&app));
}

#[cfg(unix)]
#[test]
fn j_split_on_a_link_to_the_same_folder_does_not_compare_a_file_with_itself() {
    let (tmp, mut app) = sample();
    let alias = crate::testing::tempdir();
    let link = alias.path().join("same");
    std::os::unix::fs::symlink(tmp.path(), &link).unwrap();
    split_to(&mut app, &link);
    jfc(&mut app);
    assert!(app.compare.is_none());
    assert!(asks_what_to_compare(&app));
}

#[cfg(unix)]
#[test]
fn j_split_takes_a_link_to_a_file_and_not_one_to_a_folder() {
    let (tmp, mut app) = sample();
    let other = crate::testing::tempdir();
    let real = other.path().join("real.rs");
    write(&real, "fn real() {}\n").unwrap();
    std::os::unix::fs::symlink(&real, other.path().join("a.rs")).unwrap();
    std::os::unix::fs::symlink(other.path(), other.path().join("b.txt")).unwrap();
    split_to(&mut app, other.path());
    assert_eq!(names(&app)[0], "a.rs");
    jfc(&mut app);
    assert_eq!(
        compared(&app),
        [tmp.path().join("a.rs"), other.path().join("a.rs")]
    );
    app.compare = None;
    press(&mut app, KeyCode::Down);
    assert_eq!(selected_file(&app), "b.txt");
    jfc(&mut app);
    assert!(app.compare.is_none());
    assert!(asks_what_to_compare(&app));
}

#[test]
fn j_with_three_tagged_says_so_and_goes_on_with_the_current_file() {
    let (tmp, _) = sample();
    write(tmp.path().join("c.md"), "c").unwrap();
    let mut app = App::new(tmp.path().to_path_buf());
    press(&mut app, KeyCode::Enter);
    for _ in 0..3 {
        press(&mut app, KeyCode::Char('t'));
    }
    assert_eq!(tagged(&app).len(), 3);
    app.file_state.select(Some(0));
    // No split: the prompt for the current file, with the message.
    jfc(&mut app);
    assert!(app.compare.is_none());
    assert_eq!(
        app.message.as_deref(),
        Some("Tag two files to compare them, or use J on one")
    );
    assert!(asks_what_to_compare(&app));
    press(&mut app, KeyCode::Esc);

    // Split, with the name in the other window: rule 2 compares it.
    let other = crate::testing::tempdir();
    write(other.path().join("a.rs"), "other\n").unwrap();
    let mut app = App::new(tmp.path().to_path_buf());
    split_to(&mut app, other.path());
    for _ in 0..3 {
        press(&mut app, KeyCode::Char('t'));
    }
    assert_eq!(tagged(&app).len(), 3);
    app.file_state.select(Some(0));
    assert_eq!(selected_file(&app), "a.rs");
    jfc(&mut app);
    assert_eq!(
        app.message.as_deref(),
        Some("Tag two files to compare them, or use J on one")
    );
    assert_eq!(
        compared(&app),
        [tmp.path().join("a.rs"), other.path().join("a.rs")]
    );
}

#[test]
fn j_alone_asks_and_compares_with_the_typed_path() {
    let (tmp, mut app) = sample();
    press(&mut app, KeyCode::Enter);
    // One tagged file: J says what it wanted, and asks for the other.
    press(&mut app, KeyCode::Char('t'));
    app.file_state.select(Some(0));
    jfc(&mut app);
    assert_eq!(
        app.message.as_deref(),
        Some("Tag two files to compare them, or use J on one")
    );
    assert!(asks_what_to_compare(&app));
    assert_eq!(
        app.prompt.as_ref().unwrap().input.text,
        with_separator(tmp.path())
    );

    // Not there, and a folder: said, and the prompt stays with the text.
    answer_prompt(&mut app, "nothing.rs");
    assert!(app.compare.is_none());
    assert!(app.message.as_deref().unwrap().contains("nothing.rs"));
    assert!(asks_what_to_compare(&app));
    assert_eq!(app.prompt.as_ref().unwrap().input.text, "nothing.rs");
    answer_prompt(&mut app, "sub");
    assert!(app.compare.is_none());
    assert!(asks_what_to_compare(&app));
    assert!(app.message.as_deref().unwrap().contains("not a file"));

    // Relative to the directory, as Log takes it.
    answer_prompt(&mut app, "sub/c.rs");
    assert!(app.prompt.is_none());
    assert_eq!(
        compared(&app),
        [tmp.path().join("a.rs"), tmp.path().join("sub/c.rs")]
    );
}

#[test]
fn j_in_an_archive_compares_with_a_file_on_the_disk() {
    let (tmp, mut app) = archive_setup();
    alt_f5(&mut app);
    if app.focus == Focus::Tree {
        press(&mut app, KeyCode::Enter);
    }
    let readme = app.file_path(app.files[0]);
    app.file_state.select(Some(0));
    jfc(&mut app);
    let prompt = app.prompt.as_ref().expect("J asks");
    assert!(prompt.label.contains("on this disk"), "{}", prompt.label);
    // The folder the archive is in: a typed path is a path of this disk.
    assert_eq!(prompt.input.text, with_separator(tmp.path()));
    answer_prompt(&mut app, tmp.path().join("a.rs").to_str().unwrap());
    assert_eq!(compared(&app), [readme, tmp.path().join("a.rs")]);
    let view = app.compare.as_ref().unwrap();
    assert_eq!(view.sides[0].text_lines().unwrap().get(0), Some("leia-me"));
    assert_eq!(
        view.sides[1].text_lines().unwrap().get(0),
        Some("fn main() {}")
    );
}

#[test]
fn picker_in_file_mode_chooses_a_file() {
    let (tmp, mut app) = sample();
    press(&mut app, KeyCode::Enter);
    jfc(&mut app);
    assert!(asks_what_to_compare(&app));
    press(&mut app, KeyCode::F(2));
    let picker = app.picker.as_ref().expect("F2 opens the tree");
    assert!(picker.files);
    assert_eq!(picker.pane().current_path(), tmp.path());
    // Enter on a folder goes into it: its files.
    press(&mut app, KeyCode::Down);
    assert_eq!(
        app.picker.as_ref().unwrap().pane().current_path(),
        tmp.path().join("sub")
    );
    press(&mut app, KeyCode::Enter);
    let picker = app.picker.as_ref().expect("still open");
    assert_eq!(picker.pane().focus, Focus::Files);
    // Enter on a file chooses it, into the prompt.
    press(&mut app, KeyCode::Enter);
    assert!(app.picker.is_none());
    let text = tmp.path().join("sub").join("c.rs");
    assert_eq!(
        app.prompt.as_ref().unwrap().input.text,
        text.to_string_lossy()
    );
    press(&mut app, KeyCode::Enter);
    assert_eq!(compared(&app), [tmp.path().join("a.rs"), text]);

    // In a folder prompt, F2 still picks a folder.
    press(&mut app, KeyCode::Esc);
    app.apply(Command::Log);
    press(&mut app, KeyCode::F(2));
    assert!(!app.picker.as_ref().unwrap().files);
}

#[test]
fn keymap_maps_j_in_files_only() {
    let (_tmp, app) = sample();
    let j = KeyEvent::new(KeyCode::Char('j'), KeyModifiers::NONE);
    assert_eq!(app.keymap.lookup(j, Focus::Files), Some(Command::Jfc));
    assert_eq!(app.keymap.lookup(j, Focus::Tree), None);
}

/// Waits for the image the viewer or Autoview decodes.
fn wait_for_the_picture(app: &mut App) {
    let started = std::time::Instant::now();
    while app.reading_table() {
        app.table_tick();
        std::thread::sleep(Duration::from_millis(2));
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "still decoding"
        );
    }
}

fn png(red: bool) -> Vec<u8> {
    use crate::viewer::image::{Format, tests::encoded};
    encoded(Format::Png, 8, 6, move |_, _| {
        if red {
            [255, 0, 0, 255]
        } else {
            [0, 0, 255, 255]
        }
    })
}

#[test]
fn autoview_shows_each_image_the_cursor_passes_over() {
    let tmp = crate::testing::tempdir();
    write(tmp.path().join("a.png"), png(true)).unwrap();
    write(tmp.path().join("b.png"), png(false)).unwrap();
    write(tmp.path().join("c.txt"), "text").unwrap();
    let mut app = App::new(tmp.path().to_path_buf());
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::F(7));
    let name = |app: &App| {
        let v = app.autoview.as_ref().unwrap();
        v.path.file_name().unwrap().to_string_lossy().into_owned()
    };
    assert_eq!(name(&app), "a.png");
    // Being decoded: the screen is asked to look again soon.
    assert!(app.reading_table());
    wait_for_the_picture(&mut app);
    let v = app.autoview.as_ref().unwrap();
    assert_eq!(v.mode, viewer::ViewMode::Image);
    assert!(v.picture().is_some());
    // The next one, and then a text: the picture is gone with its file.
    press(&mut app, KeyCode::Down);
    app.sync_autoview();
    assert_eq!(name(&app), "b.png");
    wait_for_the_picture(&mut app);
    assert!(app.autoview.as_ref().unwrap().picture().is_some());
    press(&mut app, KeyCode::Down);
    app.sync_autoview();
    assert_eq!(name(&app), "c.txt");
    let v = app.autoview.as_ref().unwrap();
    assert_eq!(v.mode, viewer::ViewMode::Text);
    assert!(v.picture().is_none() && !app.reading_table());
}

/// A comic of `pages` pages, each a PNG of its number in width.
fn comic(pages: u32) -> Vec<u8> {
    use crate::viewer::image::{Format, tests::encoded};
    use std::io::Write as _;
    let mut out = std::io::Cursor::new(Vec::new());
    let mut zip = zip::ZipWriter::new(&mut out);
    for n in 1..=pages {
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file(format!("{n}.png"), options).unwrap();
        zip.write_all(&encoded(Format::Png, n, 2, |_, _| [0, 0, 0, 255]))
            .unwrap();
    }
    zip.finish().unwrap();
    out.into_inner()
}

#[test]
fn space_reads_a_tagged_comic_to_its_end_and_goes_on_to_the_next_file() {
    let tmp = crate::testing::tempdir();
    write(tmp.path().join("a.cbz"), comic(2)).unwrap();
    write(tmp.path().join("b.cbz"), comic(3)).unwrap();
    let mut app = App::new(tmp.path().to_path_buf());
    press(&mut app, KeyCode::Enter);
    ctrl(&mut app, 't');
    ctrl(&mut app, 'v');
    let shown = |app: &App| {
        let v = app.viewer.as_ref().unwrap();
        let name = v.path.file_name().unwrap().to_string_lossy().into_owned();
        (name, v.comic_page())
    };
    wait_for_the_picture(&mut app);
    assert_eq!(shown(&app), ("a.cbz".into(), Some((1, 2))));
    press(&mut app, KeyCode::Char(' '));
    wait_for_the_picture(&mut app);
    assert_eq!(shown(&app), ("a.cbz".into(), Some((2, 2))));
    // Past the last page: the next tagged file, no search.
    press(&mut app, KeyCode::Char(' '));
    assert!(app.prompt.is_none());
    wait_for_the_picture(&mut app);
    assert_eq!(shown(&app), ("b.cbz".into(), Some((1, 3))));
    // G asks for a page.
    press(&mut app, KeyCode::Char('g'));
    assert_eq!(app.prompt.as_ref().unwrap().label, "GOTO page (1-3): ");
    type_text(&mut app, "3");
    press(&mut app, KeyCode::Enter);
    wait_for_the_picture(&mut app);
    assert_eq!(shown(&app), ("b.cbz".into(), Some((3, 3))));
    // Alone in the viewer, the last page says so.
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Char('v'));
    wait_for_the_picture(&mut app);
    press(&mut app, KeyCode::End);
    wait_for_the_picture(&mut app);
    press(&mut app, KeyCode::Char(' '));
    let v = app.viewer.as_ref().unwrap();
    assert_eq!(v.note.as_deref(), Some("The last page of the comic"));
    assert!(app.prompt.is_none());
}

#[test]
fn ctrl_v_goes_from_one_tagged_image_to_the_next() {
    let tmp = crate::testing::tempdir();
    write(tmp.path().join("a.png"), png(true)).unwrap();
    write(tmp.path().join("b.png"), png(false)).unwrap();
    let mut app = App::new(tmp.path().to_path_buf());
    press(&mut app, KeyCode::Enter);
    ctrl(&mut app, 't');
    ctrl(&mut app, 'v');
    assert_eq!(app.tagged_view.as_ref().unwrap().items.len(), 2);
    let shown = |app: &App| {
        let v = app.viewer.as_ref().unwrap();
        let name = v.path.file_name().unwrap().to_string_lossy().into_owned();
        (name, v.mode)
    };
    wait_for_the_picture(&mut app);
    assert_eq!(shown(&app), ("a.png".into(), viewer::ViewMode::Image));
    press(&mut app, KeyCode::Char('n'));
    wait_for_the_picture(&mut app);
    assert_eq!(shown(&app), ("b.png".into(), viewer::ViewMode::Image));
    press(&mut app, KeyCode::Char('p'));
    wait_for_the_picture(&mut app);
    assert_eq!(shown(&app), ("a.png".into(), viewer::ViewMode::Image));
    // A picture has nothing to search: Space goes on to the next file, and
    // no prompt opens. `+` and `-` are the zoom of the picture.
    press(&mut app, KeyCode::Char(' '));
    assert!(app.prompt.is_none());
    wait_for_the_picture(&mut app);
    assert_eq!(shown(&app), ("b.png".into(), viewer::ViewMode::Image));
    press(&mut app, KeyCode::Char(' '));
    assert_eq!(
        app.viewer.as_ref().unwrap().note.as_deref(),
        Some("Last tagged file")
    );
    press(&mut app, KeyCode::Char('p'));
    wait_for_the_picture(&mut app);
    assert_eq!(shown(&app), ("a.png".into(), viewer::ViewMode::Image));
    // With one file in the viewer, there is nowhere to go and nothing to
    // look for.
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Char('v'));
    wait_for_the_picture(&mut app);
    for key in [' ', '/', 'f'] {
        press(&mut app, KeyCode::Char(key));
        assert!(app.prompt.is_none(), "{key}");
        assert_eq!(
            app.viewer.as_ref().unwrap().note.as_deref(),
            Some("A picture has nothing to search"),
            "{key}"
        );
    }
}

#[test]
fn the_password_of_a_pdf_is_asked_masked_and_kept_in_no_history() {
    let tmp = crate::testing::tempdir();
    let streams = [(crate::viewer::pdf::testing::SQUARE, false)];
    write(
        tmp.path().join("secret.pdf"),
        crate::viewer::pdf::testing::encrypted(&streams, "sesame"),
    )
    .unwrap();
    let mut app = App::new(tmp.path().to_path_buf());
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('v'));
    wait_for_the_picture(&mut app);
    let prompt = app.prompt.as_ref().expect("the password is asked");
    assert_eq!(prompt.label, "PASSWORD of this PDF: ");
    assert!(prompt.is_secret());
    type_text(&mut app, "sesame");
    press(&mut app, KeyCode::Enter);
    wait_for_the_picture(&mut app);
    let v = app.viewer.as_ref().unwrap();
    assert_eq!(v.comic_page(), Some((1, 1)));
    assert!(
        app.history
            .values()
            .all(|list| list.iter().all(|t| !t.contains("sesame"))),
        "{:?}",
        app.history
    );
    // Esc at the question: its bytes.
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Char('v'));
    wait_for_the_picture(&mut app);
    assert!(app.prompt.is_some());
    press(&mut app, KeyCode::Esc);
    let v = app.viewer.as_ref().unwrap();
    assert_eq!(
        v.note.as_deref(),
        Some("This PDF needs a password: showing its bytes")
    );
}

/// The table the viewer shows: its headers and its rows.
fn shown_table(app: &App) -> (Vec<String>, Vec<Vec<String>>) {
    let t = app
        .viewer
        .as_ref()
        .and_then(|v| v.table.as_ref())
        .expect("a table in the viewer");
    (
        t.headers.clone(),
        t.rows.iter().map(|r| r.cells.clone()).collect(),
    )
}

#[test]
fn w_takes_a_whole_query_and_shows_the_result_as_a_table() {
    let (_tmp, mut app) = sample();
    app.apply(Command::Branch);
    seek_list(
        &mut app,
        "SELECT ext, count(*) AS quantity, sum(size) AS total FROM files \
         GROUP BY ext ORDER BY quantity DESC",
    );
    let (headers, rows) = shown_table(&app);
    assert_eq!(headers, ["ext", "quantity", "total"]);
    assert_eq!(rows, [["rs", "3", "18"], ["txt", "1", "1"]]);
    let note = app.viewer.as_ref().unwrap().note.clone().unwrap();
    assert!(note.starts_with("2 rows from 4 files in "), "{note}");
    // The list is the one there was: a query filters nothing.
    assert!(app.query.is_none());
    assert_eq!(names(&app).len(), 4);
}

#[test]
fn ctrl_w_runs_the_query_over_the_tagged_files() {
    let (_tmp, mut app) = sample();
    seek_in(
        &mut app,
        crate::seek::Universe::Tagged,
        "SELECT name FROM files",
    );
    assert_eq!(app.message.as_deref(), Some("No tagged file to query"));
    assert!(app.viewer.is_none());
    // The box came back with the query: Esc closes it.
    assert!(app.seek.is_some());
    press(&mut app, KeyCode::Esc);

    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('t')); // a.rs
    seek_in(
        &mut app,
        crate::seek::Universe::Tagged,
        "SELECT name, tagged FROM files",
    );
    let (_, rows) = shown_table(&app);
    assert_eq!(rows, [["a.rs", "1"]]);
}

#[test]
fn a_query_that_does_not_run_says_why() {
    let (_tmp, mut app) = sample();
    for (sql, says) in [
        (
            "SELECT colour FROM files",
            "SQL error: no such column: colour",
        ),
        (
            "SELECT name FROM files WHERE size < 0",
            "The query gave no rows",
        ),
        (
            "select 1; select 2",
            "One query at a time: only one statement",
        ),
        (
            "WITH t AS (SELECT 1) DELETE FROM files",
            "SQL error: table files may not be modified",
        ),
    ] {
        seek_list(&mut app, sql);
        assert!(app.viewer.is_none(), "{sql}");
        assert!(
            app.message.as_deref().is_some_and(|m| m.starts_with(says)),
            "{sql}: {:?}",
            app.message
        );
    }
}

#[test]
fn esc_stops_a_query_that_does_not_end() {
    let (_tmp, mut app) = sample();
    press(&mut app, KeyCode::Char('k'));
    type_text(
        &mut app,
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n) SELECT count(*) FROM n",
    );
    press(&mut app, KeyCode::Enter);
    assert!(app.busy());
    for _ in 0..3 {
        app.tick(Duration::from_millis(10));
    }
    // Another key does nothing while it runs.
    press(&mut app, KeyCode::Char('q'));
    assert!(app.select_job.is_some());
    press(&mut app, KeyCode::Esc);
    assert!(app.select_job.is_none());
    assert!(!app.busy());
    assert!(app.viewer.is_none());
    let said = app.message.clone().unwrap();
    assert!(said.starts_with("Query stopped after "), "{said}");
}

#[test]
fn ctrl_t_in_a_result_tags_its_files_in_the_tree() {
    let (_tmp, mut app) = sample();
    app.apply(Command::ExpandAll);
    app.apply(Command::Branch);
    seek_list(
        &mut app,
        "SELECT path, size FROM files WHERE ext = 'rs' ORDER BY path",
    );
    assert_eq!(shown_table(&app).1.len(), 3);
    ctrl(&mut app, 't');
    let note = |app: &App| app.viewer.as_ref().unwrap().note.clone().unwrap();
    assert_eq!(note(&app), "3 files tagged in the tree");
    // Again: nothing new to tag.
    ctrl(&mut app, 't');
    assert_eq!(note(&app), "0 files tagged in the tree, 3 already were");
    press(&mut app, KeyCode::Esc);
    assert!(app.viewer.is_none());
    assert_eq!(tagged(&app), ["a.rs", "a.rs", "c.rs"]);
}

#[test]
fn ctrl_t_in_a_result_tags_only_the_marked_rows() {
    let (_tmp, mut app) = sample();
    app.apply(Command::ExpandAll);
    app.apply(Command::Branch);
    seek_list(
        &mut app,
        "SELECT dir, name FROM files ORDER BY name DESC, dir",
    );
    // The first row is c.rs: marked, it alone is tagged.
    press(&mut app, KeyCode::Char('m'));
    ctrl(&mut app, 't');
    press(&mut app, KeyCode::Esc);
    assert_eq!(tagged(&app), ["c.rs"]);
}

#[test]
fn ctrl_t_in_a_result_with_no_file_says_what_is_missing() {
    let (tmp, mut app) = sample();
    app.apply(Command::Branch);
    seek_list(&mut app, "SELECT ext, count(*) FROM files GROUP BY ext");
    ctrl(&mut app, 't');
    let note = |app: &App| app.viewer.as_ref().unwrap().note.clone().unwrap();
    assert!(note(&app).starts_with("To tag the files, the query must give path"));
    press(&mut app, KeyCode::Esc);
    assert!(tagged(&app).is_empty());

    // A file that left the tree after the query is counted, not tagged.
    seek_list(&mut app, "SELECT path FROM files");
    std::fs::remove_file(tmp.path().join("b.txt")).unwrap();
    app.apply(Command::Relog);
    ctrl(&mut app, 't');
    assert_eq!(
        app.viewer.as_ref().unwrap().note.as_deref(),
        Some("3 files tagged in the tree, 1 no longer in the tree")
    );
}

#[test]
fn alt_v_q_lists_the_ready_made_queries_and_a_digit_runs_one() {
    let (_tmp, mut app) = sample();
    app.apply(Command::Branch);
    alt(&mut app, 'v');
    press(&mut app, KeyCode::Char('q'));
    let menu = app.context_menu.as_ref().expect("the menu of queries");
    assert_eq!(menu.lines.len(), 15);
    // Past the tenth they have letters.
    assert!(matches!(menu.lines.last(), Some(MenuLine::Run { key, .. }) if key == "D"));
    press(&mut app, KeyCode::Char('2'));
    assert!(app.context_menu.is_none());
    while app.busy() {
        app.tick(Duration::from_millis(50));
    }
    let (headers, rows) = shown_table(&app);
    assert_eq!(headers, ["ext", "total", "files", "average"]);
    assert_eq!(
        rows,
        [["rs", "18 B", "3", "6 B"], ["txt", "1 B", "1", "1 B"]]
    );
}

/// Runs `sql` with W and waits for the table of its result.
fn run_query(app: &mut App, sql: &str) {
    seek_list(app, sql);
    shown_table(app);
}

#[test]
fn ctrl_s_keeps_a_query_under_a_title_and_the_menu_lists_it() {
    let (tmp, mut app) = sample();
    let file = tmp.path().join("state/history.toml");
    app.history_file = Some(file.clone());
    app.apply(Command::Branch);
    let sql = "SELECT name FROM files WHERE ext = 'txt'";
    run_query(&mut app, sql);
    ctrl(&mut app, 's');
    // A title is asked for, and one is needed.
    answer_prompt(&mut app, "  ");
    assert!(app.queries.is_empty());
    assert!(app.message.take().unwrap().contains("type one"));
    ctrl(&mut app, 's');
    answer_prompt(&mut app, "The text files");
    assert_eq!(app.queries.len(), 1);
    let note = app.viewer.as_ref().unwrap().note.clone().unwrap();
    assert_eq!(note, "Query kept: Alt+V, Q lists it");
    // It is in the file, beside the history.
    let state = crate::state::load_state(&file);
    assert_eq!(state.queries[0].title, "The text files");
    assert_eq!(state.queries[0].sql, sql);
    assert!(state.history.contains_key("where"));
    // Esc in the table gives the box back; Esc again closes it.
    press(&mut app, KeyCode::Esc);
    assert!(app.seek.is_some());
    press(&mut app, KeyCode::Esc);

    // The menu lists it after the ready-made ones, with the next key.
    app.apply(Command::ViewQueries);
    let menu = app.context_menu.as_ref().unwrap();
    assert_eq!(menu.lines.len(), 17);
    assert!(matches!(&menu.lines[15], MenuLine::Title(t) if t.starts_with("Yours")));
    // E is not a key of the menu: it edits the query under the cursor.
    assert!(matches!(
        &menu.lines[16],
        MenuLine::Run { label, key, .. } if label == "The text files" && key == "F"
    ));
    press(&mut app, KeyCode::Char('f'));
    while app.busy() {
        app.tick(Duration::from_millis(50));
    }
    let (_, rows) = shown_table(&app);
    assert_eq!(rows, [["b.txt"]]);

    // Kept again, the prompt offers its title; the same title replaces.
    ctrl(&mut app, 's');
    assert_eq!(app.prompt.as_ref().unwrap().input.text, "The text files");
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Esc);
    run_query(
        &mut app,
        "SELECT name FROM files WHERE ext = 'rs' ORDER BY path",
    );
    ctrl(&mut app, 's');
    answer_prompt(&mut app, "the TEXT files");
    assert_eq!(app.queries.len(), 1);
    assert!(app.queries[0].sql.contains("'rs'"));
    press(&mut app, KeyCode::Esc);

    // E edits it, as a ready-made one.
    app.apply(Command::ViewQueries);
    press(&mut app, KeyCode::End);
    press(&mut app, KeyCode::Char('e'));
    assert!(app.seek.as_ref().unwrap().input.text.contains("'rs'"));
    press(&mut app, KeyCode::Esc);

    // Del forgets it, after asking.
    app.apply(Command::ViewQueries);
    press(&mut app, KeyCode::Delete);
    assert!(
        app.context_menu.is_some(),
        "Del on a ready-made query does nothing"
    );
    press(&mut app, KeyCode::End);
    press(&mut app, KeyCode::Delete);
    let question = &app.confirm.as_ref().expect("it asks").question;
    assert_eq!(question, "Forget the query \"the TEXT files\"?");
    press(&mut app, KeyCode::Char('n'));
    assert_eq!(app.queries.len(), 1);
    app.apply(Command::ViewQueries);
    press(&mut app, KeyCode::End);
    press(&mut app, KeyCode::Delete);
    press(&mut app, KeyCode::Char('y'));
    assert!(app.queries.is_empty());
    assert_eq!(app.message.as_deref(), Some("Query forgotten"));
    assert!(crate::state::load_state(&file).queries.is_empty());
}

#[test]
fn s_in_a_result_sorts_it_by_the_column_of_the_cursor() {
    let (_tmp, mut app) = sample();
    app.apply(Command::Branch);
    run_query(&mut app, "SELECT name, size, path FROM files ORDER BY path");
    let sizes = |app: &App| -> Vec<String> {
        shown_table(app)
            .1
            .into_iter()
            .map(|r| r[1].clone())
            .collect()
    };
    assert_eq!(sizes(&app), ["13", "1", "1", "4"]);
    press(&mut app, KeyCode::Right);
    press(&mut app, KeyCode::Char('s'));
    assert_eq!(sizes(&app), ["1", "1", "4", "13"]);
    let v = app.viewer.as_ref().unwrap();
    assert_eq!(
        v.note.as_deref(),
        Some("Sorted by size, ascending (s again: the other way)")
    );
    assert_eq!(v.table.as_ref().unwrap().cursor_col, 1);
    press(&mut app, KeyCode::Char('s'));
    assert_eq!(sizes(&app), ["13", "4", "1", "1"]);
    // The files of the rows are those of the sorted rows: the largest,
    // marked, is the only one tagged.
    press(&mut app, KeyCode::Char('m'));
    ctrl(&mut app, 't');
    press(&mut app, KeyCode::Esc);
    let tagged: Vec<u64> = app
        .files
        .iter()
        .map(|&f| app.file(f))
        .filter(|f| f.tagged)
        .map(|f| f.size)
        .collect();
    assert_eq!(tagged, [13]);
}

#[test]
fn a_query_joins_the_list_with_a_table_in_a_file() {
    let (tmp, mut app) = sample();
    std::fs::write(
        tmp.path().join("sub/notes.csv"),
        "name,note\nb.txt,keep\nc.rs,review\n",
    )
    .unwrap();
    // Read before the file was made: the list does not have it. The path is
    // taken from the folder of the list.
    run_query(
        &mut app,
        "SELECT f.name, n.note FROM files f JOIN file('sub/notes.csv') n ON n.name = f.name",
    );
    let (headers, rows) = shown_table(&app);
    assert_eq!(headers, ["name", "note"]);
    assert_eq!(rows, [["b.txt", "keep"]]);
    press(&mut app, KeyCode::Esc);
    // A file that is not there: the prompt says so, and nothing opens.
    seek_list(&mut app, "SELECT * FROM file('nothing.csv')");
    assert!(app.viewer.is_none());
    let said = app.message.clone().unwrap();
    assert!(said.starts_with("file('nothing.csv'): "), "{said}");
}

#[test]
fn only_twenty_queries_are_kept() {
    let (_tmp, mut app) = sample();
    for i in 0..crate::state::QUERIES_MAX {
        app.save_query("SELECT 1".into(), &format!("q{i}")).unwrap();
    }
    let said = app.save_query("SELECT 1".into(), "one more").unwrap_err();
    assert!(said.starts_with("20 queries are kept at most"), "{said}");
    // One that is there can still be changed.
    app.save_query("SELECT 2".into(), "Q3").unwrap();
    assert_eq!(app.queries[3].sql, "SELECT 2");
    // Each has a key in the menu.
    app.apply(Command::ViewQueries);
    let menu = app.context_menu.as_ref().unwrap();
    assert!(matches!(menu.lines.last(), Some(MenuLine::Run { key, .. }) if key == "Z"));
}

#[test]
fn e_on_a_ready_made_query_puts_its_sql_in_the_seek_box() {
    let (_tmp, mut app) = sample();
    app.apply(Command::Branch);
    app.apply(Command::ViewQueries);
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Down); // the 20 largest files
    press(&mut app, KeyCode::Char('e'));
    assert!(app.context_menu.is_none());
    let typed = app.seek.as_ref().expect("the seeK box").input.text.clone();
    assert!(typed.starts_with("SELECT path, human(size)"), "{typed}");
    // Changed and run: the 2 largest.
    press(&mut app, KeyCode::Esc);
    let two = typed.replace("LIMIT 20", "LIMIT 2");
    run_query(&mut app, &two);
    let (_, rows) = shown_table(&app);
    assert_eq!(rows.len(), 2);
    assert!(rows[0][0].ends_with("a.rs"), "{rows:?}");
    assert_eq!(rows[0][1], "13 B");
}

#[test]
fn the_top_folder_of_a_query_is_below_the_branch() {
    let (_tmp, mut app) = sample();
    app.apply(Command::ExpandAll);
    app.apply(Command::Branch);
    seek_list(
        &mut app,
        "SELECT top, count(*), sum(size) FROM files GROUP BY top ORDER BY top",
    );
    // a.rs and b.txt in the root; c.rs and deep/a.rs under sub.
    assert_eq!(shown_table(&app).1, [[".", "2", "14"], ["sub", "2", "5"]]);
}

#[test]
fn a_query_looks_inside_the_files_with_contains() {
    let (_tmp, mut app) = sample();
    app.apply(Command::Branch);
    seek_list(
        &mut app,
        "SELECT name, dir FROM files WHERE contains('deep') OR words('MAIN')",
    );
    let (_, rows) = shown_table(&app);
    let names: Vec<&str> = rows.iter().map(|r| r[0].as_str()).collect();
    assert_eq!(names, ["a.rs", "a.rs"], "{rows:?}");
    assert_ne!(rows[0][1], rows[1][1]);
}

#[test]
fn a_query_looks_inside_the_files_of_an_archive() {
    let (_tmp, mut app) = archive_setup();
    alt_f5(&mut app);
    app.apply(Command::Branch);
    run_query(
        &mut app,
        "SELECT name, contains('fn a'), words('FN') FROM files ORDER BY contains('fn a') DESC, path",
    );
    let (_, rows) = shown_table(&app);
    assert_eq!(rows[0], ["a.rs", "1", "1"], "{rows:?}");
    assert!(rows[1..].iter().all(|r| r[1] != "1"), "{rows:?}");
    // The owner is not asked of an archive.
    press(&mut app, KeyCode::Esc);
    run_query(&mut app, "SELECT DISTINCT owner IS NULL FROM files");
    assert_eq!(shown_table(&app).1, [["1"]]);
}

#[cfg(unix)]
#[test]
fn a_query_looks_inside_the_files_of_another_machine() {
    let Some((_tmp, mut app)) = remote_sample() else {
        return;
    };
    app.apply(Command::Branch);
    while app.busy() {
        app.tick(Duration::from_millis(50));
    }
    let sql = "SELECT name FROM files WHERE contains('deep') OR words('MAIN') ORDER BY path";
    // It asks first, saying the most it may download; no runs nothing.
    seek_list(&mut app, sql);
    let question = app.confirm.as_ref().expect("it asks").question.clone();
    assert_eq!(
        question,
        "The query reads the contents of files through SSH: up to 4 files (19 B) may be \
         downloaded. Run it?"
    );
    assert!(!app.busy());
    press(&mut app, KeyCode::Char('n'));
    assert!(app.viewer.is_none() && !app.busy());
    assert_eq!(app.message.as_deref(), Some("The query was not run"));
    // Yes runs it.
    seek_list(&mut app, sql);
    press(&mut app, KeyCode::Char('y'));
    while app.busy() {
        app.tick(Duration::from_millis(50));
    }
    let (_, rows) = shown_table(&app);
    assert_eq!(rows, [["a.rs"], ["a.rs"]]);
    press(&mut app, KeyCode::Esc);
    // A query that reads no contents does not ask.
    run_query(&mut app, "SELECT count(*) FROM files");
    assert_eq!(shown_table(&app).1, [["4"]]);
}

#[test]
fn a_query_tells_the_type_of_the_files_from_their_bytes() {
    let (_tmp, mut app) = sample();
    seek_list(
        &mut app,
        "SELECT name, type, owner IS NOT NULL FROM files ORDER BY name",
    );
    let (_, rows) = shown_table(&app);
    assert_eq!(rows[0][0], "a.rs");
    assert!(rows[0][1].starts_with("Rust"), "{rows:?}");
    assert_eq!(rows[1][..2], ["b.txt", "ASCII text"]);
    // The owner is known on Unix and, from the security descriptor, on
    // Windows.
    assert_eq!(rows[0][2], "1");
}

#[test]
fn view_only_shows_the_file_and_ends_when_the_viewer_closes() {
    let (tmp, mut app) = sample();
    assert!(
        !app.view_only_over(),
        "the file manager never ends this way"
    );
    app.view_file(tmp.path().join("a.rs"));
    assert!(app.view_only);
    let v = app.viewer.as_ref().expect("the viewer is open");
    assert!(v.path.ends_with("a.rs"));
    assert!(!app.view_only_over());
    // Something that stays in the viewer.
    type_text(&mut app, "h");
    assert!(app.viewer.is_some());
    assert!(!app.view_only_over());
    press(&mut app, KeyCode::Esc);
    assert!(app.viewer.is_none());
    assert!(app.view_only_over());
    assert_eq!(app.message, None, "closed by a key: nothing went wrong");
}

/// The screen, row by row.
fn view_rows(app: &mut App) -> Vec<String> {
    use ratatui::{Terminal, backend::TestBackend};
    let mut term = Terminal::new(TestBackend::new(160, 10)).unwrap();
    term.draw(|f| crate::ui::draw(f, app)).unwrap();
    let buffer = term.backend().buffer();
    (0..10)
        .map(|y| (0..160).map(|x| buffer[(x, y)].symbol()).collect())
        .collect()
}

#[test]
fn view_only_draws_the_text_with_no_frame() {
    let (tmp, mut app) = sample();
    let file = tmp.path().join("b.txt");
    // After V the frame is there, and the text starts after it.
    app.viewer = Some(app.load_viewer(file.clone(), 6).unwrap());
    let rows = view_rows(&mut app);
    assert!(
        rows[1].starts_with('┌') || rows[1].starts_with('╭'),
        "{rows:?}"
    );
    app.viewer = None;
    // With --view the text starts at the first column, and the header says
    // what the frame said.
    app.view_file(file);
    let rows = view_rows(&mut app);
    let text = std::fs::read_to_string(tmp.path().join("b.txt")).unwrap();
    let first = text.lines().next().unwrap();
    assert!(rows[1].starts_with(first), "{rows:?}");
    assert!(rows[0].trim_end().ends_with("TEXT"), "{rows:?}");
    assert!(!rows.concat().contains('│'), "{rows:?}");
    // Hex too: its lines are copied as well.
    type_text(&mut app, "h");
    let rows = view_rows(&mut app);
    assert!(rows[1].starts_with("00000000"), "{rows:?}");
    assert!(rows[0].trim_end().ends_with("HEX"), "{rows:?}");
}

#[test]
fn view_only_space_is_the_next_screen_until_something_is_searched() {
    let (tmp, mut app) = sample();
    let file = tmp.path().join("long.txt");
    let text: String = (1..=200).map(|n| format!("line {n}\n")).collect();
    fs::write(&file, text).unwrap();
    app.view_file(file);
    let _ = view_rows(&mut app);
    type_text(&mut app, " ");
    assert!(app.prompt.is_none(), "no search prompt");
    let rows = view_rows(&mut app);
    assert!(rows[1].starts_with("line 8"), "{rows:?}");
}

#[test]
fn view_only_starts_at_a_line_or_at_a_text_and_marks_a_place() {
    let (tmp, mut app) = sample();
    let file = tmp.path().join("long.txt");
    let text: String = (1..=200)
        .map(|n| format!("line {n}{}\n", if n == 150 { " needle" } else { "" }))
        .collect();
    fs::write(&file, text).unwrap();
    app.view_start = Some(ViewStart::Line(120));
    app.view_file(file.clone());
    let _ = view_rows(&mut app);
    app.apply_view_start();
    assert_eq!(app.view_start, None, "once");
    assert!(view_rows(&mut app)[1].starts_with("line 120"));
    // m keeps the place; ' goes there and back.
    type_text(&mut app, "m");
    press(&mut app, KeyCode::Home);
    assert!(view_rows(&mut app)[1].starts_with("line 1 "));
    type_text(&mut app, "'");
    assert!(view_rows(&mut app)[1].starts_with("line 120"));
    type_text(&mut app, "'");
    assert!(view_rows(&mut app)[1].starts_with("line 1 "));
    // A text: the first line that has it, and Space goes on from there.
    app.viewer = None;
    app.view_start = Some(ViewStart::Text("NEEDLE".into()));
    app.view_file(file);
    let _ = view_rows(&mut app);
    app.apply_view_start();
    let rows = view_rows(&mut app);
    assert!(
        rows.iter().any(|r| r.starts_with("line 150 needle")),
        "{rows:?}"
    );
    assert!(app.search.is_some());
    // With no mark, ' says so and moves nothing.
    type_text(&mut app, "'");
    let v = app.viewer.as_ref().unwrap();
    assert_eq!(v.note.as_deref(), Some("No mark: m sets one"));
}

#[test]
fn view_only_of_files_with_a_long_path_still_says_which_file_it_is() {
    let (tmp, mut app) = sample();
    let deep = tmp.path().join("a-folder-with-a-long-name/".repeat(6));
    fs::create_dir_all(&deep).unwrap();
    let files: Vec<PathBuf> = ["one", "two"]
        .iter()
        .map(|name| {
            let file = deep.join(format!("{name}.txt"));
            fs::write(&file, "text\n").unwrap();
            file
        })
        .collect();
    app.view_files(files);
    let rows = view_rows(&mut app);
    // The path gives way at its start; the name and the count stay.
    assert!(rows[0].contains("[file 1 of 2]"), "{}", rows[0]);
    assert!(rows[0].contains("/one.txt  "), "{}", rows[0]);
    assert!(rows[0].starts_with("View: …"), "{}", rows[0]);
}

#[test]
fn view_only_of_several_files_goes_from_one_to_the_other() {
    let (tmp, mut app) = sample();
    let files: Vec<PathBuf> = ["one", "two", "three"]
        .iter()
        .map(|name| {
            let file = tmp.path().join(format!("{name}.txt"));
            let more = if *name == "three" { "needle\n" } else { "" };
            fs::write(&file, format!("text of {name}\n{more}")).unwrap();
            file
        })
        .collect();
    app.view_files(files);
    let rows = view_rows(&mut app);
    assert!(rows[0].contains("one.txt") && rows[0].contains("[file 1 of 3]"));
    assert!(rows[1].starts_with("text of one"));
    // N and P, as among the tagged files; the edges say so.
    type_text(&mut app, "p");
    let v = app.viewer.as_ref().unwrap();
    assert_eq!(v.note.as_deref(), Some("First file"));
    type_text(&mut app, "n");
    let rows = view_rows(&mut app);
    assert!(rows[0].contains("two.txt") && rows[0].contains("[file 2 of 3]"));
    assert!(rows[1].starts_with("text of two"));
    // U is of the tagged files: here there is no list, and nothing breaks.
    type_text(&mut app, "u");
    // A search that finds nothing here goes on in the files after.
    type_text(&mut app, "p");
    type_text(&mut app, "f");
    type_text(&mut app, "needle");
    press(&mut app, KeyCode::Enter);
    let rows = view_rows(&mut app);
    assert!(rows[0].contains("three.txt"), "{rows:?}");
    type_text(&mut app, "n");
    let v = app.viewer.as_ref().unwrap();
    assert_eq!(v.note.as_deref(), Some("Last file"));
    // Q closes the viewer, and with it the program.
    type_text(&mut app, "q");
    assert!(app.view_only_over());
}

#[test]
fn view_only_of_the_standard_input_names_it_and_refuses_its_path() {
    let (tmp, mut app) = sample();
    app.view_label = Some("(standard input)".into());
    app.view_file(tmp.path().join("b.txt"));
    let rows = view_rows(&mut app);
    assert!(rows[0].starts_with("View: (standard input)"), "{rows:?}");
    assert!(!rows[0].contains("b.txt"), "{rows:?}");
    for action in [ViewerAction::Edit, ViewerAction::CopyPath] {
        app.viewer_action(action);
        let v = app.viewer.as_ref().unwrap();
        assert_eq!(
            v.note.as_deref(),
            Some("Not available for the standard input")
        );
        assert!(app.external.is_none());
    }
}

#[test]
fn view_only_q_closes_too() {
    let (tmp, mut app) = sample();
    app.view_file(tmp.path().join("b.txt"));
    type_text(&mut app, "q");
    assert!(app.view_only_over());
    assert!(!app.should_quit, "no question about quitting is asked");
    assert!(app.confirm.is_none());
}

#[test]
fn view_only_v_and_enter_do_not_close() {
    let (tmp, mut app) = sample();
    app.view_file(tmp.path().join("b.txt"));
    type_text(&mut app, "vV");
    press(&mut app, KeyCode::Enter);
    assert!(app.viewer.is_some(), "no key opened this viewer");
    assert!(!app.view_only_over());
    press(&mut app, KeyCode::Esc);
    assert!(app.view_only_over());
}

#[test]
fn v_and_enter_close_the_viewer_they_opened() {
    for close in ["v", "V", "\n"] {
        let (tmp, mut app) = sample();
        app.view_file(tmp.path().join("b.txt"));
        app.view_only = false; // as after V in the list
        assert!(app.viewer.is_some());
        if close == "\n" {
            press(&mut app, KeyCode::Enter);
        } else {
            type_text(&mut app, close);
        }
        assert!(app.viewer.is_none(), "{close:?} left the viewer open");
    }
}

#[test]
fn view_only_a_file_that_cannot_be_read_leaves_the_reason() {
    let (tmp, mut app) = sample();
    app.view_file(tmp.path().join("gone.txt"));
    assert!(app.viewer.is_none());
    assert!(app.view_only_over());
    let why = app.message.as_deref().unwrap_or_default();
    assert!(why.starts_with("Cannot view file: "), "{why}");
}

#[test]
fn view_only_refuses_what_leaves_the_viewer() {
    let (tmp, mut app) = sample();
    app.view_file(tmp.path().join("a.rs"));
    for action in [ViewerAction::Batch, ViewerAction::ToList] {
        app.viewer_action(action);
        let v = app.viewer.as_ref().expect("the viewer stays");
        assert_eq!(v.note.as_deref(), Some("Not available with --view"));
        assert!(app.prompt.is_none(), "{action:?} asked something");
        app.viewer.as_mut().unwrap().note = None;
    }
    assert!(!app.view_only_over());
}

#[test]
fn view_only_e_hands_the_file_to_the_editor_and_the_viewer_waits() {
    let (tmp, mut app) = sample();
    app.options.editor = "true".into();
    app.view_file(tmp.path().join("a.rs"));
    app.viewer_action(ViewerAction::Edit);
    if app.external.is_some() {
        assert!(!app.view_only_over(), "the editor has the terminal");
        app.external = None;
        app.reload_after_edit();
    }
    assert!(app.viewer.is_some(), "back in the viewer");
    assert!(!app.view_only_over());
}

#[test]
fn every_action_of_the_viewer_has_its_class_in_view_only() {
    use crate::viewer::InViewOnly::{Refused, Stays};
    let from = SearchFrom::Page;
    let classes = [
        (ViewerAction::None, Stays),
        (ViewerAction::Close, Stays),
        (ViewerAction::Edit, Stays),
        (ViewerAction::Diff, Stays),
        (
            ViewerAction::Search {
                forward: true,
                from,
            },
            Stays,
        ),
        (ViewerAction::Continue { forward: None }, Stays),
        (ViewerAction::CopyPath, Stays),
        (ViewerAction::GotoLine, Stays),
        (ViewerAction::FilterSql, Stays),
        (ViewerAction::FilterLines, Stays),
        (ViewerAction::Next, Stays),
        (ViewerAction::Prev, Stays),
        (ViewerAction::First, Stays),
        (ViewerAction::Last, Stays),
        (ViewerAction::Untag, Stays),
        (ViewerAction::NextFile, Stays),
        (ViewerAction::Batch, Refused),
        (ViewerAction::ToList, Refused),
        (ViewerAction::TagResult, Refused),
        (ViewerAction::SaveQuery, Refused),
    ];
    for (action, class) in classes {
        assert_eq!(action.in_view_only(), class, "{action:?}");
    }
}

/// `xy --chooser-file` (docs/plans/chooser-file.md): `sample()` with the
/// chooser on, its key map built as `main` builds it, and no "Quit Xylem?".
fn chooser_sample(nul: bool, one: bool, dir: bool) -> (tempfile::TempDir, App) {
    let (tmp, mut app) = sample();
    chooser_on(&mut app, nul, one, dir);
    (tmp, app)
}

fn chooser_on(app: &mut App, nul: bool, one: bool, dir: bool) {
    app.chooser = Some(crate::chooser::Chooser {
        file: PathBuf::from("unused"),
        nul,
        one,
        dir,
    });
    app.apply_config(&Config::default()).unwrap();
    app.options.confirm_quit = false;
}

#[test]
fn enter_in_the_chooser_chooses_the_file_under_the_cursor() {
    let (tmp, mut app) = chooser_sample(false, false, false);
    press(&mut app, KeyCode::Enter);
    assert_eq!(
        app.focus,
        Focus::Files,
        "Enter in the tree still goes to the files"
    );
    assert!(!app.should_quit);
    press(&mut app, KeyCode::Enter);
    assert!(app.should_quit && app.viewer.is_none());
    assert_eq!(app.chosen, Some(vec![tmp.path().join("a.rs")]));
}

#[test]
fn the_chooser_gives_the_tagged_files_or_with_one_the_cursor() {
    for one in [false, true] {
        let (tmp, mut app) = chooser_sample(false, one, false);
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('t'));
        press(&mut app, KeyCode::Char('t'));
        press(&mut app, KeyCode::Enter);
        assert!(app.should_quit);
        let expected = if one {
            vec![tmp.path().join("b.txt")]
        } else {
            vec![tmp.path().join("a.rs"), tmp.path().join("b.txt")]
        };
        assert_eq!(app.chosen, Some(expected), "one: {one}");
    }
}

#[test]
fn the_chooser_of_a_folder_chooses_in_the_tree() {
    let (tmp, mut app) = chooser_sample(false, false, true);
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.focus, Focus::Tree);
    assert!(app.should_quit);
    assert_eq!(app.chosen, Some(vec![tmp.path().join("sub")]));
}

#[test]
fn esc_in_the_tree_and_q_leave_the_chooser_with_nothing() {
    let (_tmp, mut app) = chooser_sample(false, false, false);
    press(&mut app, KeyCode::Esc);
    assert!(app.should_quit && app.chosen.is_none());

    let (_tmp, mut app) = chooser_sample(false, false, false);
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Esc);
    assert!(!app.should_quit, "in the files, Esc goes back to the tree");
    assert_eq!(app.focus, Focus::Tree);
    press(&mut app, KeyCode::Char('q'));
    assert!(app.should_quit && app.chosen.is_none());
}

#[test]
fn any_other_command_forgets_a_choice_not_carried_out() {
    // As after a quit declined at its question: a later Q hands over nothing.
    let (tmp, mut app) = chooser_sample(false, false, false);
    app.chosen = Some(vec![tmp.path().join("a.rs")]);
    press(&mut app, KeyCode::Down);
    assert!(app.chosen.is_none());
    press(&mut app, KeyCode::Char('q'));
    assert!(app.should_quit && app.chosen.is_none());
}

#[test]
fn without_the_chooser_enter_does_what_it_did() {
    let (_tmp, mut app) = sample();
    app.apply_config(&Config::default()).unwrap();
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.focus, Focus::Files);
    app.apply(Command::Choose);
    assert!(!app.should_quit && app.chosen.is_none());
    assert_eq!(
        app.message.as_deref(),
        Some("Choose is for xy --chooser-file")
    );
}

#[test]
fn the_chooser_refuses_files_inside_an_archive() {
    let (_tmp, mut app) = archive_setup();
    chooser_on(&mut app, false, false, false);
    alt_f5(&mut app);
    assert!(app.archive.is_some());
    app.focus = Focus::Files;
    press(&mut app, KeyCode::Enter);
    assert!(!app.should_quit && app.chosen.is_none());
    assert!(
        app.message
            .as_deref()
            .unwrap()
            .contains("inside an archive"),
        "{:?}",
        app.message
    );
}

#[cfg(unix)]
#[test]
fn the_chooser_refuses_files_of_a_remote_machine() {
    let Some((_tmp, mut app)) = remote_sample() else {
        return;
    };
    chooser_on(&mut app, false, false, false);
    app.focus = Focus::Files;
    press(&mut app, KeyCode::Enter);
    assert!(!app.should_quit && app.chosen.is_none());
    assert!(
        app.message.as_deref().unwrap().contains("another machine"),
        "{:?}",
        app.message
    );
}

#[cfg(unix)]
#[test]
fn a_line_break_in_a_name_needs_chooser_nul() {
    for nul in [false, true] {
        let (tmp, mut app) = chooser_sample(nul, false, false);
        write(tmp.path().join("x\ny"), "").unwrap();
        app.apply(Command::Relog);
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::End);
        assert_eq!(names(&app).last().unwrap(), "x\ny");
        press(&mut app, KeyCode::Enter);
        if nul {
            assert_eq!(app.chosen, Some(vec![tmp.path().join("x\ny")]));
        } else {
            assert!(!app.should_quit && app.chosen.is_none());
            assert!(app.message.as_deref().unwrap().contains("--chooser-nul"));
        }
    }
}

#[test]
fn the_chooser_can_start_on_a_file_of_the_root() {
    let (tmp, mut app) = chooser_sample(false, false, false);
    app.start_at_file(std::ffi::OsStr::new("b.txt"));
    assert_eq!(app.focus, Focus::Files);
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.chosen, Some(vec![tmp.path().join("b.txt")]));

    // A name the list does not have leaves the cursor in the tree.
    let (_tmp, mut app) = chooser_sample(false, false, false);
    app.start_at_file(std::ffi::OsStr::new("c.rs"));
    assert_eq!(app.focus, Focus::Tree, "c.rs is in sub, not in the root");
}

#[test]
fn f1_in_the_chooser_opens_its_section() {
    let (_tmp, mut app) = chooser_sample(false, false, false);
    let topic = app.help_topic();
    assert_eq!(topic, "cli#choosing-files-for-another-program");
    let (page, section) = topic.split_once('#').unwrap();
    let text = crate::help::topic(page).unwrap();
    // By lines: a checkout on Windows may end them with CRLF.
    assert!(
        text.lines()
            .any(|l| l.trim_end() == "## Choosing files for another program")
    );
    assert_eq!(section, "choosing-files-for-another-program");
    // A prompt in front still has its own page.
    press(&mut app, KeyCode::Char('f'));
    assert_eq!(app.help_topic(), "filespec");
}

#[test]
fn ctrl_or_alt_alone_picks_its_menu_and_altgr_none() {
    assert_eq!(App::held_menu(true, false), Some(MenuMode::Ctrl));
    assert_eq!(App::held_menu(false, true), Some(MenuMode::Alt));
    // AltGr arrives as Ctrl+Alt.
    assert_eq!(App::held_menu(true, true), None);
    assert_eq!(App::held_menu(false, false), None);
}

#[test]
fn treespec_keeps_the_whole_path_and_enter_alone_stays() {
    let (_tmp, mut app, root) = treespec_setup();
    // Enter with nothing typed: where it was, nothing kept.
    press(&mut app, KeyCode::Char('\\'));
    press(&mut app, KeyCode::Enter);
    assert!(app.prompt.is_none());
    assert_eq!(app.current(), ROOT);
    assert!(app.history.get("treespec").is_none_or(Vec::is_empty));
    // What is typed goes from here, and the history has the whole path.
    press(&mut app, KeyCode::Char('\\'));
    type_text(&mut app, "Docs/no");
    press(&mut app, KeyCode::Enter);
    assert_eq!(current_name(&app), "notes");
    assert_eq!(
        app.history["treespec"].last().unwrap(),
        &sep(format!("{root}/Docs/no"))
    );
}

#[test]
fn treespec_backspace_after_a_separator_goes_up_a_folder() {
    let (_tmp, mut app, root) = treespec_setup();
    let text = |app: &App| app.prompt.as_ref().unwrap().input.text.clone();
    press(&mut app, KeyCode::Char('\\'));
    type_text(&mut app, "Docs/rust/");
    assert_eq!(current_name(&app), "rust");
    press(&mut app, KeyCode::Backspace);
    assert_eq!(text(&app), sep("Docs/".into()));
    assert_eq!(current_name(&app), "Docs");
    // Inside a name, a letter.
    type_text(&mut app, "no");
    press(&mut app, KeyCode::Backspace);
    assert_eq!(text(&app), sep("Docs/n".into()));
    press(&mut app, KeyCode::Backspace);
    press(&mut app, KeyCode::Backspace);
    assert_eq!(text(&app), "");
    assert_eq!(app.current(), ROOT);
    // Empty: above where it was opened, as a whole path.
    press(&mut app, KeyCode::Backspace);
    let mut parent = std::path::Path::new(&root)
        .parent()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    if !parent.ends_with(std::path::MAIN_SEPARATOR) {
        parent.push(std::path::MAIN_SEPARATOR);
    }
    assert_eq!(text(&app), parent);
}

#[test]
fn rename_puts_the_cursor_before_the_extension() {
    let (_tmp, mut app) = sample();
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('r'));
    let input = &app.prompt.as_ref().unwrap().input;
    assert_eq!(input.text, "a.rs");
    assert_eq!(input.cursor, 1, "before .rs");
    type_text(&mut app, "bc");
    assert_eq!(app.prompt.as_ref().unwrap().input.text, "abc.rs");
}

#[test]
fn tab_completes_the_folder_of_copy_and_log() {
    let (tmp, mut app) = sample();
    create_dir_all(tmp.path().join("Pasta com acentuação")).unwrap();
    create_dir_all(tmp.path().join("pasta2")).unwrap();
    let text = |app: &App| app.prompt.as_ref().unwrap().input.text.clone();
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('c'));
    type_text(&mut app, "pa");
    press(&mut app, KeyCode::Tab);
    assert_eq!(text(&app), "Pasta com acentuação", "case ignored");
    press(&mut app, KeyCode::Tab);
    assert_eq!(text(&app), "pasta2", "the next one at that level");
    press(&mut app, KeyCode::BackTab);
    assert_eq!(text(&app), "Pasta com acentuação");
    // Inside a folder, from its separator.
    type_text(&mut app, std::path::MAIN_SEPARATOR_STR);
    press(&mut app, KeyCode::Tab);
    assert_eq!(
        text(&app),
        sep("Pasta com acentuação/".into()),
        "no folder inside: stays"
    );
    press(&mut app, KeyCode::Esc);
    // Log too (from the tree), with a whole path; files are not offered.
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Char('l'));
    assert!(app.prompt.as_ref().unwrap().label.starts_with("LOG"));
    let root = tmp.path().to_string_lossy().into_owned();
    type_text(&mut app, &sep(format!("{root}/su")));
    press(&mut app, KeyCode::Tab);
    assert_eq!(text(&app), sep(format!("{root}/sub")));
    ctrl(&mut app, 'u');
    type_text(&mut app, "b.t");
    press(&mut app, KeyCode::Tab);
    assert_eq!(text(&app), "b.t", "a file is not a folder");
}

#[test]
fn f2_in_a_destination_starts_on_the_folder_typed() {
    let (tmp, mut app) = sample();
    create_dir_all(tmp.path().join("Pasta com acentuação")).unwrap();
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('c'));
    type_text(&mut app, "Pas");
    press(&mut app, KeyCode::F(2));
    let picker = app.picker.as_ref().expect("the tree");
    let pane = picker.pane();
    assert_eq!(
        pane.tree.path(pane.current()),
        dunce::canonicalize(tmp.path().join("Pasta com acentuação")).unwrap()
    );
    press(&mut app, KeyCode::Esc);
    assert_eq!(app.prompt.as_ref().unwrap().input.text, "Pas", "kept");
}

#[test]
fn create_archive_opens_empty_and_f2_offers_the_name() {
    let (tmp, mut app) = sample();
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::F(5));
    assert_eq!(app.prompt.as_ref().unwrap().input.text, "");
    press(&mut app, KeyCode::F(2));
    let offered = app.prompt.as_ref().unwrap().input.text.clone();
    assert_eq!(
        Path::new(&offered),
        dunce::canonicalize(tmp.path()).unwrap().join("a.rs.tar.gz")
    );
    // On a typed name, F2 is the tree again.
    press(&mut app, KeyCode::F(2));
    assert!(app.picker.is_some());
}

#[cfg(unix)]
#[test]
fn view_on_a_link_to_a_folder_goes_to_the_folder() {
    let (tmp, mut app) = sample();
    std::os::unix::fs::symlink(tmp.path().join("sub"), tmp.path().join("to-sub")).unwrap();
    app.apply(Command::Relog);
    press(&mut app, KeyCode::Enter);
    let i = app
        .files
        .iter()
        .position(|&r| app.file(r).name == "to-sub")
        .expect("the link is listed");
    app.file_state.select(Some(i));
    press(&mut app, KeyCode::Char('v'));
    assert!(app.viewer.is_none());
    assert_eq!(current_name(&app), "sub");
}

/// A folder with a song whose ID3v1 tag gives its title, artist, album
/// and year, a text file, and the app in the file window.
fn songs() -> (tempfile::TempDir, App) {
    let (tmp, _) = sample();
    let mut tag = [0u8; 128];
    tag[..3].copy_from_slice(b"TAG");
    for (at, text) in [
        (3, &b"Night Song"[..]),
        (33, b"The Band"),
        (63, b"First Album"),
        (93, b"1999"),
    ] {
        tag[at..at + text.len()].copy_from_slice(text);
    }
    // 600 frames of MPEG-1 Layer III at 128 kbit/s, 44.1 kHz: 15.6 s.
    let mut data = Vec::new();
    for _ in 0..600 {
        let mut frame = [0u8; 417];
        frame[..4].copy_from_slice(&[0xFF, 0xFB, 0x90, 0x00]);
        data.extend_from_slice(&frame);
    }
    data.extend_from_slice(&tag);
    write(tmp.path().join("song.mp3"), data).unwrap();
    let mut app = App::new(tmp.path().to_path_buf());
    press(&mut app, KeyCode::Enter);
    (tmp, app)
}

fn select(app: &mut App, name: &str) {
    let i = names(app).iter().position(|n| n == name).unwrap();
    app.file_state.select(Some(i));
}

fn mpv_table() -> crate::players::Players {
    crate::players::Players::from_config(&crate::editors::Table(vec![(
        "*.mp3".into(),
        "mpv --no-video".into(),
    )]))
    .unwrap()
}

#[test]
fn p_gives_a_song_to_its_player_with_the_safe_options() {
    let (tmp, mut app) = songs();
    app.players = mpv_table();
    select(&mut app, "song.mp3");
    press(&mut app, KeyCode::Char('p'));
    let ext = app.external.take().expect("the player is asked for");
    assert!(app.playing);
    let (program, args) = ext.program.expect("run without a shell");
    assert_eq!(program, "mpv");
    let song = tmp.path().join("song.mp3");
    assert_eq!(args.last().map(PathBuf::from), Some(song.clone()));
    for safe in [
        "--no-video",
        "--ytdl=no",
        "--load-unsafe-playlists=no",
        "--",
    ] {
        assert!(args.iter().any(|a| a == safe), "{safe} missing: {args:?}");
    }
    assert_eq!(ext.file, Some(song));
}

#[test]
fn ctrl_p_plays_the_tagged_songs_and_leaves_out_the_rest() {
    let (tmp, mut app) = songs();
    ctrl(&mut app, 'p');
    assert!(app.external.is_none());
    assert_eq!(app.message.as_deref(), Some("No tagged files"));
    for name in ["song.mp3", "b.txt"] {
        select(&mut app, name);
        press(&mut app, KeyCode::Char('t'));
    }
    app.message = None;
    ctrl(&mut app, 'p');
    if !crate::shell::in_path("mpv") {
        // A list goes to mpv only: with no mpv, the message says so.
        let msg = app.message.clone().unwrap_or_default();
        assert!(msg.contains("install"), "{msg}");
        return;
    }
    let ext = app.external.take().expect("the player is asked for");
    assert!(app.playing && !app.playing_whole);
    let (program, args) = ext.program.expect("run without a shell");
    assert_eq!(program, "mpv");
    let dash = args
        .iter()
        .position(|a| a == "--")
        .expect("-- before the files");
    assert_eq!(
        args[dash + 1..]
            .iter()
            .map(PathBuf::from)
            .collect::<Vec<_>>(),
        [tmp.path().join("song.mp3")]
    );
    let msg = app.message.clone().unwrap_or_default();
    assert!(msg.contains("left out 1 tagged file"), "{msg}");
}

#[test]
fn p_on_a_file_that_is_no_song_says_what_plays() {
    let (_tmp, mut app) = songs();
    app.players = mpv_table();
    select(&mut app, "b.txt");
    press(&mut app, KeyCode::Char('p'));
    assert!(app.external.is_none());
    assert!(!app.playing);
    let msg = app.message.clone().unwrap_or_default();
    assert!(msg.starts_with("P plays audio and video files"), "{msg}");
}

#[test]
fn the_menu_of_a_song_has_play_and_that_of_a_text_does_not() {
    use crate::app::context_menu::{MenuLine, MenuTarget};
    let (_tmp, mut app) = songs();
    let labels = |app: &App| -> Vec<String> {
        app.menu_lines(MenuTarget::File)
            .into_iter()
            .filter_map(|l| match l {
                MenuLine::Run { label, .. } => Some(label),
                _ => None,
            })
            .collect()
    };
    select(&mut app, "song.mp3");
    assert!(labels(&app).iter().any(|l| l == "Play"));
    select(&mut app, "b.txt");
    assert!(!labels(&app).iter().any(|l| l == "Play"));
}

#[test]
fn the_viewer_shows_a_song_as_a_page_and_p_plays_it() {
    use ratatui::{Terminal, backend::TestBackend};
    let (tmp, mut app) = songs();
    app.players = mpv_table();
    app.view_file(tmp.path().join("song.mp3"));
    let mut term = Terminal::new(TestBackend::new(100, 24)).unwrap();
    term.draw(|f| crate::ui::draw(f, &mut app)).unwrap();
    let buf = term.backend().buffer();
    let text: String = (0..24)
        .map(|y| (0..100).map(|x| buf[(x, y)].symbol()).collect::<String>() + "\n")
        .collect();
    for want in [
        "Audio",
        "Title: Night Song",
        "The Band",
        "First Album",
        "1999",
        "Duration: 0:16",
        "P plays it",
        "Play",
    ] {
        assert!(text.contains(want), "{want} not on screen:\n{text}");
    }
    press(&mut app, KeyCode::Char('p'));
    let ext = app.external.take().expect("P in the viewer plays");
    assert_eq!(ext.file, Some(tmp.path().join("song.mp3")));
    assert!(app.viewer.is_some(), "the viewer waits behind the player");
}

#[test]
fn p_in_the_viewer_of_a_text_only_says_so() {
    let (tmp, mut app) = songs();
    app.view_file(tmp.path().join("b.txt"));
    press(&mut app, KeyCode::Char('p'));
    assert!(app.external.is_none());
    let note = app
        .viewer
        .as_ref()
        .unwrap()
        .note
        .clone()
        .unwrap_or_default();
    assert!(note.starts_with("P plays audio and video files"), "{note}");
}

#[cfg(unix)]
#[test]
fn a_player_in_the_frame_leaves_the_viewer_as_it_was() {
    let (tmp, mut app) = songs();
    let song = tmp.path().join("song.mp3");
    app.view_file(song.clone());
    let ext = crate::players::external("true", &song, tmp.path()).unwrap();
    app.start_framed(ext, true).unwrap();
    assert!(app.editor_pty.as_ref().unwrap().player);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while app.editor_pty.is_some() && std::time::Instant::now() < deadline {
        app.editor_tick();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(app.editor_pty.is_none(), "the player did not end");
    assert!(app.viewer.as_ref().is_some_and(|v| v.media().is_some()));
    assert!(app.message.is_none(), "{:?}", app.message);
}

#[test]
fn a_video_opens_as_a_page_and_alt_p_asks_for_the_whole_terminal() {
    use ratatui::{Terminal, backend::TestBackend};
    let (tmp, mut app) = songs();
    let clip = tmp.path().join("clip.mkv");
    write(&clip, b"not really a video").unwrap();
    app.view_file(clip.clone());
    let mut term = Terminal::new(TestBackend::new(140, 24)).unwrap();
    term.draw(|f| crate::ui::draw(f, &mut app)).unwrap();
    let text: String = term
        .backend()
        .buffer()
        .content()
        .iter()
        .map(|c| c.symbol())
        .collect();
    for want in [
        "Video",
        "Nothing that Xylem reads",
        "Alt+P with the whole terminal",
    ] {
        assert!(text.contains(want), "{want} not on screen:\n{text}");
    }
    app.handle_key(KeyEvent::new(KeyCode::Char('p'), KeyModifiers::ALT));
    // With mpv here, it is asked for the whole terminal; without, said.
    match app.external.take() {
        Some(ext) => {
            assert!(app.playing && app.playing_whole);
            assert_eq!(ext.file, Some(clip));
            let (program, _) = ext.program.unwrap();
            assert_eq!(program, "mpv");
        }
        None => {
            let note = app
                .viewer
                .as_ref()
                .unwrap()
                .note
                .clone()
                .unwrap_or_default();
            assert!(note.contains("install it"), "{note}");
        }
    }
}

#[test]
fn alt_p_on_a_song_says_p_plays_it() {
    let (_tmp, mut app) = songs();
    select(&mut app, "song.mp3");
    app.handle_key(KeyEvent::new(KeyCode::Char('p'), KeyModifiers::ALT));
    assert!(app.external.is_none());
    assert!(!app.playing_whole);
    let msg = app.message.clone().unwrap_or_default();
    assert!(msg.contains("P plays this one"), "{msg}");
}

#[test]
fn up_in_seek_gives_the_searches_of_before_as_in_the_other_boxes() {
    let (_tmp, mut app) = sample();
    app.history.insert(
        "where".into(),
        vec!["size > 100".into(), "readme".into(), "ext = 'rs'".into()],
    );
    press(&mut app, KeyCode::Char('k'));
    // On the first line, ↑ opens the list on the newest.
    press(&mut app, KeyCode::Up);
    let input = &app.seek.as_ref().unwrap().input;
    assert!(input.list_open());
    let list = input.list().unwrap();
    assert_eq!(input.history_entry(list.shown[list.cursor]), "ext = 'rs'");
    // ↑ again goes one older; Enter puts it in the line and searches.
    press(&mut app, KeyCode::Up);
    press(&mut app, KeyCode::Enter);
    let seek = app.seek.as_ref().expect("the box stays");
    assert!(!seek.input.list_open());
    assert_eq!(seek.input.text, "readme");
    settle(&mut app);
    // Del in the list forgets the search, here and in the saved history.
    press(&mut app, KeyCode::Up);
    press(&mut app, KeyCode::Delete);
    press(&mut app, KeyCode::Esc);
    assert_eq!(app.seek.as_ref().unwrap().input.text, "readme");
    assert_eq!(app.history["where"].len(), 2);
    // Esc with the list closed still closes the box.
    press(&mut app, KeyCode::Esc);
    assert!(app.seek.is_none());
}

/// The whole screen as text, at 160 columns.
fn screen(app: &mut App) -> String {
    use ratatui::{Terminal, backend::TestBackend};
    let mut term = Terminal::new(TestBackend::new(160, 30)).unwrap();
    term.draw(|f| crate::ui::draw(f, app)).unwrap();
    term.backend()
        .buffer()
        .content()
        .iter()
        .map(|c| c.symbol())
        .collect()
}

#[test]
fn e_ctrl_e_and_alt_e_extract_inside_an_archive() {
    let (tmp, mut app) = archive_setup();
    alt_f5(&mut app);
    press(&mut app, KeyCode::Enter);
    assert_eq!(names(&app), ["README"]);
    // E: the file, as Copy.
    press(&mut app, KeyCode::Char('e'));
    let prompt = app.prompt.as_ref().expect("the Copy prompt");
    assert!(
        matches!(
            prompt.kind,
            PromptKind::Transfer {
                kind: OpKind::Copy,
                tagged: false,
                paths: false,
                ..
            }
        ),
        "{}",
        prompt.label
    );
    let out = tmp.path().join("out");
    create_dir_all(&out).unwrap();
    answer_prompt(&mut app, &out.to_string_lossy());
    assert_eq!(fs::read_to_string(out.join("README")).unwrap(), "leia-me");
    // Ctrl+E: the tagged files; Alt+E: with their paths.
    press(&mut app, KeyCode::Char('t'));
    ctrl(&mut app, 'e');
    assert!(matches!(
        app.prompt.as_ref().unwrap().kind,
        PromptKind::Transfer {
            tagged: true,
            paths: false,
            ..
        }
    ));
    press(&mut app, KeyCode::Esc);
    alt(&mut app, 'e');
    assert!(matches!(
        app.prompt.as_ref().unwrap().kind,
        PromptKind::Transfer {
            tagged: true,
            paths: true,
            ..
        }
    ));
    press(&mut app, KeyCode::Esc);
    // The menus say Extract, and no Edit.
    let text = screen(&mut app);
    assert!(text.contains("Extract") && !text.contains("Edit"), "{text}");
    app.sticky = MenuMode::Ctrl;
    assert!(screen(&mut app).contains("Extract"));
    app.sticky = MenuMode::Alt;
    assert!(screen(&mut app).contains("Extract"));
}

#[test]
fn extract_outside_an_archive_says_where_it_works() {
    let (_tmp, mut app) = sample();
    press(&mut app, KeyCode::Enter);
    ctrl(&mut app, 'e');
    assert!(app.prompt.is_none());
    assert_eq!(
        app.message.as_deref(),
        Some("Extract is for inside an archive (Alt+F5); here, use Copy")
    );
    // The menus leave it out, and E is still Edit.
    app.message = None;
    app.sticky = MenuMode::Ctrl;
    assert!(!screen(&mut app).contains("Extract"));
    app.sticky = MenuMode::Normal;
    let text = screen(&mut app);
    assert!(text.contains("Edit") && !text.contains("Extract"), "{text}");
}

/// The names in the zip at `path`.
fn zip_names(path: &Path) -> Vec<String> {
    let mut zip = zip::ZipArchive::new(fs::File::open(path).unwrap()).unwrap();
    let mut names: Vec<String> = (0..zip.len())
        .map(|i| zip.by_index(i).unwrap().name().unwrap().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn f4_in_create_archive_moves_the_files_into_it_once_checked() {
    let (tmp, mut app) = sample();
    #[cfg(unix)]
    std::os::unix::fs::symlink(tmp.path().join("sub/c.rs"), tmp.path().join("link")).unwrap();
    app.apply(Command::Relog);
    press(&mut app, KeyCode::Enter);
    ctrl(&mut app, 't');
    app.apply(Command::CreateArchive { tagged: true });
    assert!(app.prompt.as_ref().unwrap().label.starts_with("ARCHIVE "));
    press(&mut app, KeyCode::F(4));
    let label = &app.prompt.as_ref().unwrap().label;
    assert!(label.starts_with("ARCHIVE and DELETE "), "{label}");
    assert!(app.prompt_changes_local_files(&app.prompt.as_ref().unwrap().kind));
    answer_prompt(&mut app, "moved.zip");
    let q = &app.confirm.as_ref().expect("asks first").question;
    let n = if cfg!(unix) { 3 } else { 2 };
    assert!(
        q.starts_with(&format!("ARCHIVE {n} files (")) && q.ends_with("and delete the originals?"),
        "{q}"
    );
    press(&mut app, KeyCode::Char('y'));
    while app.busy() {
        app.tick(Duration::from_millis(30));
    }
    let zip = tmp.path().join("moved.zip");
    let mut want = vec!["a.rs", "b.txt"];
    if cfg!(unix) {
        want.push("link");
    }
    assert_eq!(zip_names(&zip), want);
    assert!(!tmp.path().join("a.rs").exists() && !tmp.path().join("b.txt").exists());
    // The link went, not what it points to.
    assert!(fs::symlink_metadata(tmp.path().join("link")).is_err());
    assert_eq!(
        fs::read_to_string(tmp.path().join("sub/c.rs")).unwrap(),
        "c"
    );
    let m = app.message.as_deref().unwrap();
    assert!(
        m.starts_with(&format!("Archived {n} files into "))
            && m.ends_with(&format!("moved.zip. Deleted {n} of {n} files")),
        "{m}"
    );
    assert!(names(&app).contains(&"moved.zip".to_string()));
}

#[test]
fn f4_in_create_archive_is_not_kept_and_no_deletes_nothing() {
    let (tmp, mut app) = sample();
    press(&mut app, KeyCode::Enter);
    app.apply(Command::CreateArchive { tagged: false });
    press(&mut app, KeyCode::F(4));
    press(&mut app, KeyCode::F(4));
    assert!(
        app.prompt
            .as_ref()
            .unwrap()
            .label
            .starts_with("ARCHIVE a.rs")
    );
    press(&mut app, KeyCode::F(4));
    press(&mut app, KeyCode::Esc);
    // Next time it copies again.
    app.apply(Command::CreateArchive { tagged: false });
    assert!(matches!(
        app.prompt.as_ref().unwrap().kind,
        PromptKind::CreateArchive(_, _, false)
    ));
    // Moving, and No to the question.
    press(&mut app, KeyCode::F(4));
    answer_prompt(&mut app, "kept.tar");
    press(&mut app, KeyCode::Char('n'));
    assert!(!tmp.path().join("kept.tar").exists());
    assert!(tmp.path().join("a.rs").exists());
    // A wrong name is said before the question.
    app.apply(Command::CreateArchive { tagged: false });
    press(&mut app, KeyCode::F(4));
    answer_prompt(&mut app, "kept.rar");
    assert!(app.confirm.is_none());
    assert!(app.message.as_deref().unwrap().contains(".tar.gz or .tgz"));
}

#[test]
fn moving_into_an_archive_to_trash_follows_the_option() {
    let (tmp, mut app) = sample();
    app.options.delete_to_trash = true;
    press(&mut app, KeyCode::Enter);
    app.apply(Command::CreateArchive { tagged: false });
    press(&mut app, KeyCode::F(4));
    answer_prompt(&mut app, "a.tar.gz");
    let q = &app.confirm.as_ref().unwrap().question;
    assert!(q.ends_with("and move the originals to trash?"), "{q}");
    press(&mut app, KeyCode::Char('y'));
    while app.busy() {
        app.tick(Duration::from_millis(30));
    }
    assert!(tmp.path().join("a.tar.gz").is_file());
    assert!(!tmp.path().join("a.rs").exists());
    let m = app.message.as_deref().unwrap();
    assert!(m.ends_with("a.tar.gz. Trashed 1 of 1 files"), "{m}");
    // Oops brings it back.
    ctrl(&mut app, 'z');
    press(&mut app, KeyCode::Char('y'));
    assert!(tmp.path().join("a.rs").exists());
}

#[test]
fn a_move_whose_archive_fails_the_check_deletes_nothing() {
    let (tmp, mut app) = sample();
    let dest = tmp.path().join("bad.tar");
    let items = ["a.rs", "b.txt"]
        .iter()
        .map(|n| ArchiveItem {
            path: tmp.path().join(n),
            name: n.to_string(),
            size: fs::metadata(tmp.path().join(n)).unwrap().len(),
        })
        .collect();
    let mut job = ArchiveJob::new(&dest, items).unwrap();
    // Cuts the archive short once it is closed.
    job.tamper = Some(|path| {
        let f = fs::File::options().write(true).open(path).unwrap();
        f.set_len(600).unwrap();
    });
    app.archive_job = Some(job);
    app.archive_delete = Some(false);
    while app.busy() {
        app.tick(Duration::from_millis(30));
    }
    let m = app.message.as_deref().unwrap();
    assert!(
        m.starts_with("Cannot create archive: ") && m.ends_with("; nothing was deleted"),
        "{m}"
    );
    assert!(!dest.exists());
    assert!(tmp.path().join("a.rs").exists() && tmp.path().join("b.txt").exists());
    assert!(app.op.is_none());
}

#[test]
fn esc_while_moving_into_an_archive_deletes_nothing() {
    let (tmp, mut app) = sample();
    press(&mut app, KeyCode::Enter);
    let dest = tmp.path().join("esc.zip");
    let item = ArchiveItem {
        path: tmp.path().join("a.rs"),
        name: "a.rs".into(),
        size: 13,
    };
    app.archive_job = Some(ArchiveJob::new(&dest, vec![item]).unwrap());
    app.archive_delete = Some(false);
    press(&mut app, KeyCode::Esc);
    assert!(app.archive_job.is_none() && app.archive_delete.is_none());
    let m = app.message.as_deref().unwrap();
    assert!(
        m.ends_with("esc.zip was not created, and nothing was deleted"),
        "{m}"
    );
    assert!(tmp.path().join("a.rs").exists() && !dest.exists());
}

#[test]
fn create_archive_onto_a_file_that_exists_asks_to_replace_it() {
    let (tmp, mut app) = sample();
    let dest = tmp.path().join("old.zip");
    fs::write(&dest, "old").unwrap();
    press(&mut app, KeyCode::Enter);
    app.apply(Command::CreateArchive { tagged: false });
    answer_prompt(&mut app, "old.zip");
    let confirm = app.confirm.as_ref().expect("asks");
    assert!(
        confirm.question.starts_with("old.zip exists: ADD 1 file ("),
        "{}",
        confirm.question
    );
    assert!(
        confirm
            .question
            .contains("to it, or REPLACE it, once checked?")
    );
    assert_eq!(confirm.options, &["Add", "Replace", "No"]);
    // Y is not an answer here: nothing happens.
    press(&mut app, KeyCode::Char('y'));
    assert!(app.confirm.is_none() && app.archive_job.is_none());
    assert_eq!(fs::read_to_string(&dest).unwrap(), "old");
    // R replaces it.
    app.apply(Command::CreateArchive { tagged: false });
    answer_prompt(&mut app, "old.zip");
    press(&mut app, KeyCode::Char('r'));
    while app.busy() {
        app.tick(Duration::from_millis(30));
    }
    assert_eq!(zip_names(&dest), vec!["a.rs"]);
    let m = app.message.as_deref().unwrap();
    assert!(m.ends_with("old.zip, in place of the old one"), "{m}");
    assert!(tmp.path().join("a.rs").exists());
    // With F4 too: the question says both.
    app.apply(Command::CreateArchive { tagged: false });
    press(&mut app, KeyCode::F(4));
    answer_prompt(&mut app, "old.zip");
    let q = &app.confirm.as_ref().unwrap().question;
    assert!(
        q.ends_with("once checked, and delete the originals?"),
        "{q}"
    );
    press(&mut app, KeyCode::Char('n'));
    assert!(tmp.path().join("a.rs").exists());
}

#[test]
fn create_archive_adds_to_an_archive_that_exists() {
    use std::io::{Read as _, Write as _};
    let (tmp, mut app) = sample();
    let dest = tmp.path().join("old.zip");
    {
        let mut zip = zip::ZipWriter::new(fs::File::create(&dest).unwrap());
        let opts = zip::write::SimpleFileOptions::default();
        for name in ["a.rs", "b.txt"] {
            zip.start_file(name, opts).unwrap();
            zip.write_all(b"old").unwrap();
        }
        zip.finish().unwrap();
    }
    press(&mut app, KeyCode::Enter);
    app.apply(Command::CreateArchive { tagged: false });
    answer_prompt(&mut app, "old.zip");
    press(&mut app, KeyCode::Char('a'));
    while app.busy() {
        app.tick(Duration::from_millis(30));
    }
    assert_eq!(zip_names(&dest), vec!["a.rs", "b.txt"]);
    let m = app.message.as_deref().unwrap();
    assert!(m.starts_with("Added 1 file to "), "{m}");
    assert!(
        m.ends_with("old.zip, with its 1 entry. 1 replaced by a new file of the same name"),
        "{m}"
    );
    let mut zip = zip::ZipArchive::new(fs::File::open(&dest).unwrap()).unwrap();
    let mut a = String::new();
    zip.by_name("a.rs").unwrap().read_to_string(&mut a).unwrap();
    assert_ne!(a, "old");

    // Something that is not what its name says is not added to.
    let fake = tmp.path().join("fake.zip");
    fs::write(&fake, "not a zip").unwrap();
    app.apply(Command::CreateArchive { tagged: false });
    answer_prompt(&mut app, "fake.zip");
    press(&mut app, KeyCode::Char('a'));
    let m = app.message.as_deref().unwrap();
    assert!(m.starts_with("Cannot add to "), "{m}");
    assert!(m.contains("it is not a ZIP archive"), "{m}");
    assert!(app.archive_job.is_none());
    assert_eq!(fs::read_to_string(&fake).unwrap(), "not a zip");
}

#[test]
fn create_archive_does_not_replace_a_folder_or_a_link() {
    let (tmp, mut app) = sample();
    fs::create_dir(tmp.path().join("dir.zip")).unwrap();
    press(&mut app, KeyCode::Enter);
    app.apply(Command::CreateArchive { tagged: false });
    answer_prompt(&mut app, "dir.zip");
    assert!(app.confirm.is_none());
    let m = app.message.as_deref().unwrap();
    assert!(
        m.ends_with("dir.zip already exists, and it is not a file"),
        "{m}"
    );
    #[cfg(unix)]
    {
        fs::write(tmp.path().join("real.zip"), "x").unwrap();
        std::os::unix::fs::symlink(tmp.path().join("real.zip"), tmp.path().join("link.zip"))
            .unwrap();
        app.apply(Command::CreateArchive { tagged: false });
        answer_prompt(&mut app, "link.zip");
        assert!(app.confirm.is_none());
        let m = app.message.as_deref().unwrap();
        assert!(
            m.ends_with("link.zip already exists, and it is a symbolic link"),
            "{m}"
        );
        assert_eq!(
            fs::read_to_string(tmp.path().join("real.zip")).unwrap(),
            "x"
        );
    }
}
