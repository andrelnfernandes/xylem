//! Screen drawing in the classic XTree layout:
//!
//! ```text
//! ┌ current path ───────────────────────────┐
//! │ tree                        │ stats     │
//! ├─────────────────────────────┤           │
//! │ directory files             │           │
//! └─────────────────────────────┴───────────┘
//!  command menu (2 lines)
//! ```

use std::ops::Range;
use std::path::Path;
use std::time::SystemTime;

use chrono::{DateTime, Local};
use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, List, ListItem, ListState, Paragraph};

use crate::app::{self, App, BookmarksView, FileView, Focus, KbyteShow, MenuMode, Pane};
use crate::charset::Charset;
use crate::config::{
    self, IconStyle, TerminalTheme, Theme, formats, group_digits, one_decimal, theme,
};
use crate::git::StatusCache;
use crate::help::{self, Help};
use crate::icons::{DirKind, SLOT_WIDTH};
use crate::input::{Command, HistoryList, LineInput};
use crate::model::tree::{FileEntry, FileKind, NodeId};
use crate::mouse::{self, HitMap, Owner, Spot};
use crate::ops::{Conflict, Facts, Operation};
use crate::pane::{Count, FileDisplay, FileRef};
use crate::platform;
use crate::session::{ADMIN_LABEL, Session};
use crate::settings::{self, Settings};
use crate::term::{self, Terminal};
use crate::viewer::table::TableGrid;
use crate::viewer::{self, ViewMode, Viewer};

const STATS_WIDTH: u16 = 28;
/// The small file window under the tree is a quarter of the height (8 rows,
/// 6 files, on an ordinary 34-row screen), so that it keeps its share of a
/// tall terminal or a short one; never under this (3 files).
const SMALL_FILE_WINDOW: u16 = 5;
/// Below this height, the tree is shown without the small file window.
const MIN_TREE_WITH_FILES: u16 = 12;

thread_local! {
    /// The spots of the frame being drawn (`mouse::HitMap`): each part of
    /// the screen says what it is as it is drawn, and the map goes to
    /// `App::hits` at the end, for the clicks on what is on screen.
    static HITS: std::cell::RefCell<HitMap> = std::cell::RefCell::default();
    /// Xylem runs as root (or an elevated Administrator): every window of
    /// the frame being drawn has red borders. Set from `App::session` at the
    /// start of [`draw`].
    static ADMIN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// `area` of this frame is `spot`, over what was added before.
fn hit(area: Rect, spot: Spot) {
    HITS.with_borrow_mut(|h| h.add(area, spot));
}

/// The footer `lines`, as drawn in `area`: its keys become spots.
fn hit_footer(lines: &[Line], area: Rect, mods: KeyModifiers) {
    HITS.with_borrow_mut(|h| h.add_footer(lines, area, mods));
}

/// Draws a footer and makes its keys spots.
fn render_footer(frame: &mut Frame, lines: Vec<Line<'static>>, area: Rect, mods: KeyModifiers) {
    hit_footer(&lines, area, mods);
    frame.render_widget(Paragraph::new(lines), area);
}

pub fn draw(frame: &mut Frame, app: &mut App) {
    HITS.with_borrow_mut(|h| *h = HitMap::default());
    ADMIN.set(app.session.admin);
    draw_frame(frame, app);
    app.hits = HITS.take();
}

fn draw_frame(frame: &mut Frame, app: &mut App) {
    // The line whose history list (↑) is open: a prompt's or seeK's.
    fn input(app: &App) -> Option<&LineInput> {
        app.prompt
            .as_ref()
            .map(|p| &p.input)
            .or(app.seek.as_ref().map(|s| &s.input))
            .filter(|i| i.list_open())
    }
    if let Some(list) = input(app).and_then(LineInput::list) {
        list.anchor.set(None);
    }
    draw_screen(frame, app);
    // F1 over the search box or a context menu: the help takes the screen,
    // and they wait under it for Esc.
    // F2 in the box picks a folder in a tree of its own, over the box.
    if app.help.is_none() && app.picker.is_none() {
        let root = app
            .seek
            .as_ref()
            .map(|s| home_short(&app.tree.path(s.origin)));
        if let (Some(sb), Some(root)) = (&mut app.seek, root) {
            draw_seek(frame, sb, &root, frame.area());
        }
        if let Some(menu) = &app.context_menu {
            draw_context_menu(frame, menu);
        }
    }
    // Over the prompt or the seeK box it belongs to, drawn before it.
    if let Some(input) = input(app)
        && let Some(list) = input.list()
        && let Some(row) = list.anchor.get()
    {
        draw_history_list(frame, input, list, row);
    }
    if app.splash.is_some() {
        draw_splash(frame, &theme());
    }
    // Last step, after every early return: no bidi or control character
    // may reach the terminal, whatever drew it.
    crate::bidi::sanitize(frame.buffer_mut(), Style::new().fg(theme().error));
}

fn draw_screen(frame: &mut Frame, app: &mut App) {
    let base = Style::new().fg(theme().text).bg(theme().background);
    frame.render_widget(Block::new().style(base), frame.area());

    if let Some(help) = &mut app.help {
        draw_help(frame, help);
        return;
    }
    if app.editor_pty.is_some() {
        draw_editor(frame, app);
        return;
    }
    if app.compare.is_some() {
        draw_compare(frame, app);
        return;
    }
    if app.viewer.is_some() {
        draw_viewer(frame, app);
        return;
    }
    // `xy --view` with the file still being read: what is said about it,
    // and never the list of files.
    if app.view_only {
        let text = app.message.clone().unwrap_or_default();
        frame.render_widget(Paragraph::new(text).style(base), frame.area());
        return;
    }
    if let Some(settings) = &app.settings {
        draw_settings(frame, settings);
        return;
    }
    // The picker of F2 over the indexes draws itself as the windows do.
    if let Some(ix) = app.indexes.as_ref().filter(|_| app.picker.is_none()) {
        draw_indexes(frame, app, ix);
        return;
    }
    if let Some(view) = &app.bookmarks_view {
        draw_bookmarks(frame, app, view);
        return;
    }
    if let Some(view) = &app.scan {
        draw_scan(frame, app, view);
        return;
    }
    if let Some(view) = &app.timeline {
        draw_timeline(frame, app, view);
        return;
    }

    // The Usage view has three lines of keys of its own.
    let footer = if app.usage.is_some() {
        3
    } else {
        footer_height(app, frame.area().width as usize)
    };
    let [header, main, menu] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(5),
        Constraint::Length(footer),
    ])
    .areas(frame.area());

    draw_header(frame, app, header);
    if app.picker.is_some() {
        draw_picker(frame, app, main, menu);
        return;
    }
    draw_menu(frame, app, menu);
    let git_borrow = app.git_status.borrow();
    let git = app.options.git.then_some(&*git_borrow);

    // Alt+X: the terminal takes the bottom of the screen; the tree stays
    // above it, following the shell's `cd`s. Alt+Z: the whole screen.
    let main = if app.terminal_focus
        && let Some(term) = &mut app.terminal
    {
        if app.terminal_full {
            draw_terminal(frame, term, app.options.terminal_theme, main);
            return;
        }
        let [top, bottom] =
            Layout::vertical([Constraint::Percentage(45), Constraint::Percentage(55)]).areas(main);
        draw_terminal(frame, term, app.options.terminal_theme, bottom);
        top
    } else {
        main
    };

    if app.autoview.is_some() {
        // F7: list on the left, contents of the selected file on the right.
        let [list, view] =
            Layout::horizontal([Constraint::Percentage(40), Constraint::Percentage(60)])
                .areas(main);
        let active = app.active;
        let (list, results) = fuzzy_split(app, list);
        draw_files(
            frame,
            &mut app.panes[active],
            Owner::Main(active),
            true,
            list,
            git,
            app.options.icons,
        );
        draw_fuzzy(frame, app.prompt.as_mut(), &app.panes[app.active], results);
        if let Some(v) = &mut app.autoview {
            let name = v
                .path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            // With no footer of its own, the frame says what the picture is.
            let picture = v.image_info().filter(|_| v.mode == ViewMode::Image);
            let title = match (&v.note, picture) {
                (Some(note), _) => format!(" Autoview: {name} — {note} "),
                (None, Some(info)) => format!(" Autoview: {name} — {} ", info.describe()),
                (None, None) => format!(" Autoview: {name} "),
            };
            draw_viewer_body(frame, v, title, view, false);
        }
    } else if app.is_split() {
        // Two windows side by side; the statistics panel goes away to make room.
        let halves: [Rect; 2] =
            Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)])
                .areas(main);
        let active = app.active;
        let mut halves = halves;
        let (top, results) = fuzzy_split(app, halves[active]);
        halves[active] = top;
        for (i, (pane, area)) in app.panes.iter_mut().zip(halves).enumerate() {
            let owner = Owner::Main(i);
            draw_pane(
                frame,
                pane,
                owner,
                i == active,
                true,
                area,
                git,
                app.options.icons,
            );
        }
        draw_fuzzy(frame, app.prompt.as_mut(), &app.panes[app.active], results);
    } else {
        let [left, stats] =
            Layout::horizontal([Constraint::Min(20), Constraint::Length(STATS_WIDTH)]).areas(main);
        let (left, results) = fuzzy_split(app, left);
        // The pane first: the Usage view leaves its selected row for the panel.
        draw_pane(
            frame,
            &mut app.panes[0],
            Owner::Main(0),
            true,
            false,
            left,
            git,
            app.options.icons,
        );
        draw_fuzzy(frame, app.prompt.as_mut(), &app.panes[app.active], results);
        draw_stats(frame, app, stats);
    }
}

/// Rows of results of the `|` prompt, at most.
const FUZZY_ROWS: u16 = 12;

/// With the `|` prompt open, the bottom of the active window holds its
/// results, and the window gets what is left above them: the cursor that
/// follows the chosen result stays in sight.
fn fuzzy_split(app: &App, area: Rect) -> (Rect, Option<Rect>) {
    if app.prompt.as_ref().and_then(app::Prompt::fuzzy).is_none() {
        return (area, None);
    }
    let rows = (area.height / 2).min(FUZZY_ROWS + 2);
    if rows < 3 {
        return (area, None);
    }
    let [top, bottom] =
        Layout::vertical([Constraint::Min(1), Constraint::Length(rows)]).areas(area);
    (top, Some(bottom))
}

/// The results of the `|` prompt, the best first, with the letters that
/// matched marked.
fn draw_fuzzy(
    frame: &mut Frame,
    prompt: Option<&mut app::Prompt>,
    pane: &Pane,
    area: Option<Rect>,
) {
    let Some(area) = area else { return };
    let Some(fz) = prompt.and_then(app::Prompt::fuzzy_mut) else {
        return;
    };
    let t = theme();
    let what = match fz.source() {
        crate::fuzzy::Source::Folders => " Fuzzy find: folders ",
        crate::fuzzy::Source::Files { .. } => " Fuzzy find: files ",
    };
    let found = fz.found();
    let count = if fz.query().is_empty() {
        " type pieces of a name ".to_string()
    } else if !fz.is_done() {
        let (seen, total) = fz.progress();
        format!(
            " {} found · searching {}% ",
            fmt_num(found as u64),
            seen * 100 / total.max(1)
        )
    } else if found == 0 {
        " nothing matches ".to_string()
    } else if found > fz.results.len() {
        format!(
            " {} best of {} ",
            fmt_num(fz.results.len() as u64),
            fmt_num(found as u64)
        )
    } else {
        format!(" {} ", fmt_num(found as u64))
    };
    let block = panel(what, true).title_top(Line::from(count).right_aligned());
    let inner = block.inner(area);
    frame.render_widget(Clear, area);
    frame.render_widget(block, area);
    // What the last Ctrl+T or Alt+T did, whole, under the results: it may
    // name the option to turn on, which must not be cut.
    let note: Vec<String> = fz
        .note
        .as_deref()
        .map(|n| wrap(n, usize::from(inner.width).saturating_sub(2)))
        .unwrap_or_default();
    let note_rows = (note.len() as u16)
        .min(3)
        .min(inner.height.saturating_sub(1));
    let [inner, note_area] =
        Layout::vertical([Constraint::Min(1), Constraint::Length(note_rows)]).areas(inner);
    let note: Vec<Line> = note
        .into_iter()
        .take(usize::from(note_rows))
        .map(|l| Line::styled(format!(" {l}"), Style::new().fg(t.message)))
        .collect();
    frame.render_widget(Paragraph::new(note), note_area);

    fz.page = usize::from(inner.height);
    fz.keep_visible();
    hit(
        inner,
        Spot::Item {
            list: mouse::Own::FuzzyResults,
            offset: fz.scroll,
            len: fz.results.len(),
        },
    );
    // A space, then `*` before a tagged file, then the path.
    let width = usize::from(inner.width).saturating_sub(3);
    let (mut text, mut scratch) = (String::new(), Vec::new());
    let mut lines = Vec::new();
    for (i, r) in fz.results.iter().enumerate().skip(fz.scroll).take(fz.page) {
        let selected = i == fz.selected;
        let Some(name) =
            crate::fuzzy::result_text(&pane.tree, &pane.files, fz.source(), r.id, &mut text)
        else {
            lines.push(Line::raw(""));
            continue;
        };
        let positions = fz
            .query()
            .matches(&text, name, &mut scratch)
            .map(|m| m.positions)
            .unwrap_or_default();
        let (base, mark) = if selected {
            (
                Style::new(),
                Style::new().add_modifier(Modifier::BOLD | Modifier::UNDERLINED),
            )
        } else {
            (
                Style::new().fg(t.text),
                Style::new().fg(t.key).add_modifier(Modifier::BOLD),
            )
        };
        // A tagged file gets `*`; a folder, how many of its files are tagged.
        let (star, tagged_files) = match fz.source() {
            crate::fuzzy::Source::Files { .. } => {
                let tagged = pane.files.get(r.id).is_some_and(|&f| pane.file(f).tagged);
                (tagged, 0)
            }
            crate::fuzzy::Source::Folders => {
                let n = pane
                    .tree
                    .node(r.id)
                    .files
                    .iter()
                    .filter(|f| f.tagged)
                    .count();
                (false, n)
            }
        };
        let tail = if tagged_files > 0 {
            format!("  {}*", fmt_num(tagged_files as u64))
        } else {
            String::new()
        };
        let room = width.saturating_sub(tail.chars().count());
        let tag_style = Style::new().fg(t.tagged);
        let mut spans = vec![Span::raw(" ")];
        spans.push(if star {
            Span::styled("*", tag_style)
        } else {
            Span::raw(" ")
        });
        spans.extend(match_spans(&text, &positions, room, base, mark));
        if !tail.is_empty() {
            spans.push(Span::styled(tail, tag_style));
        }
        let line = Line::from(spans);
        lines.push(if selected {
            line.style(highlight(true))
        } else {
            line
        });
    }
    frame.render_widget(Paragraph::new(lines), inner);
}

/// `text` in at most `width` characters, cut on the left (`…/xylem/docs`) so
/// that the name stays, with the characters at `positions` (indexes of
/// characters, sorted) in `mark`.
fn match_spans(
    text: &str,
    positions: &[usize],
    width: usize,
    base: Style,
    mark: Style,
) -> Vec<Span<'static>> {
    let len = text.chars().count();
    let cut = if len > width {
        len + 1 - width.max(1)
    } else {
        0
    };
    let mut spans = Vec::new();
    if cut > 0 {
        spans.push(Span::styled("…", base));
    }
    let mut run = String::new();
    let mut marked = false;
    for (i, c) in text.chars().enumerate().skip(cut) {
        let here = positions.binary_search(&i).is_ok();
        if here != marked && !run.is_empty() {
            let style = if marked { mark } else { base };
            spans.push(Span::styled(std::mem::take(&mut run), style));
        }
        marked = here;
        run.push(c);
    }
    if !run.is_empty() {
        spans.push(Span::styled(run, if marked { mark } else { base }));
    }
    spans
}

/// Width of the bars of the Usage view (less on a narrow screen).
const USAGE_BAR: usize = 16;

/// Alt+U: the folders and files of a directory by the space they take, and
/// a line with the totals at the bottom.
fn draw_usage(frame: &mut Frame, pane: &mut Pane, index: usize, active: bool, area: Rect) {
    use crate::usage::{self, Item};
    let Some(view) = pane.usage.as_mut() else {
        return;
    };
    let tree = &pane.tree;
    let width = area.width.saturating_sub(2) as usize;
    let rows = view.rows(tree);
    let path = tree.path(view.dir);
    let counter = position(view.list.selected(), rows.len());
    // Room for " Usage: ", the counter and a bit of border between them.
    let room = width.saturating_sub(12 + counter.width());
    let title = format!(" Usage: {} ", fit_tail(&path.to_string_lossy(), room));
    let block = panel(title, active).title_top(counter);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let [list_area, footer] =
        Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(inner);
    view.page = list_area.height as usize;

    let total = view.total(tree);
    let whole = if view.apparent {
        total.apparent
    } else {
        total.disk
    };
    let largest = rows
        .iter()
        .filter(|r| r.mark != '>')
        .map(|r| r.size)
        .max()
        .unwrap_or(0);
    let bar_width = USAGE_BAR.min(width.saturating_sub(40) / 2).max(4);
    let dim = Style::new().fg(theme().dim);
    let items: Vec<ListItem> = rows
        .iter()
        .map(|r| {
            let weight = usage::weight(r.size, whole);
            let (size, bar, pct) = if r.mark == '>' {
                // Another file system: what it uses, not part of this one.
                let other = match r.item {
                    Item::Dir(id) => crate::platform::disk_space(&tree.path(id))
                        .map(|d| usage::size(d.total.saturating_sub(d.free)))
                        .unwrap_or_default(),
                    Item::File(_) => String::new(),
                };
                (other, String::new(), "-".to_string())
            } else {
                (
                    usage::size(r.size),
                    usage::bar(r.size, largest, bar_width),
                    usage::percent(r.size, whole),
                )
            };
            let name = match r.item {
                Item::Dir(_) => format!("/{}", r.name),
                Item::File(_) => format!(" {}", r.name),
            };
            let tag = match r.tagged {
                0 => " ",
                n if n >= r.files => "■",
                _ => "□",
            };
            let mut spans = vec![
                Span::styled(tag, Style::new().fg(theme().tagged)),
                Span::styled(format!("{} ", r.mark), Style::new().fg(theme().key)),
                Span::raw(format!("{size:>10} ")),
            ];
            if r.mark == '>' {
                spans.push(Span::raw(" ".repeat(bar_width)));
            } else {
                spans.extend(bar_spans(bar, bar_width, weight));
            }
            spans.push(Span::styled(format!(" {pct:>6}"), dim));
            if view.counts {
                spans.push(Span::styled(format!(" {:>10}", fmt_num(r.files)), dim));
            }
            let style = if r.mark == '>' {
                dim
            } else if r.tagged > 0 {
                Style::new().fg(theme().tagged)
            } else {
                Style::new()
            };
            spans.push(Span::styled(format!("  {name}"), style));
            ListItem::new(Line::from(spans))
        })
        .collect();
    if view.list.selected().is_none_or(|i| i >= rows.len()) {
        view.list.select(Some(rows.len().saturating_sub(1)));
    }
    view.shown = view.list.selected().and_then(|i| rows.get(i).cloned());
    let list = List::new(items).highlight_style(highlight(active));
    frame.render_stateful_widget(list, list_area, &mut view.list);
    let spot = Spot::Item {
        list: mouse::Own::Usage(index),
        offset: view.list.offset(),
        len: rows.len(),
    };
    hit(list_area, spot);

    // The totals, and how much of the disk they are.
    let mut parts = Vec::new();
    if total.tagged > 0 {
        let bytes = if view.apparent {
            total.tagged_apparent
        } else {
            total.tagged_disk
        };
        parts.push(format!(
            "{} tagged, {}",
            fmt_num(total.tagged),
            usage::size(bytes)
        ));
    }
    parts.extend([
        format!("{} on disk", usage::size(total.disk)),
        format!("{} apparent", usage::size(total.apparent)),
        format!("{} files", fmt_num(total.files)),
    ]);
    if let Some(d) = crate::platform::disk_space(&path) {
        let used = d.total.saturating_sub(d.free);
        let at_top = crate::info::mount_of(&path).is_some_and(|m| m.point == path);
        let of_used = usage::percent(total.disk, used);
        parts.push(if at_top {
            format!("{of_used} of the disk's used space found")
        } else {
            format!("{of_used} of used")
        });
        parts.push(format!("{} of disk", usage::percent(total.disk, d.total)));
    }
    let unreadable = tree
        .subtree(view.dir)
        .into_iter()
        .filter(|&id| tree.node(id).error.is_some())
        .count();
    if unreadable > 0 {
        parts.push(format!(
            "{} folders could not be read",
            fmt_num(unreadable as u64)
        ));
    }
    if view.order != usage::Order::Size {
        parts.push(format!("sorted by {}", view.order.label()));
    }
    frame.render_widget(
        Line::from(Span::styled(fit(&parts.join(" · "), width), dim)),
        footer,
    );
}

/// "1 group", "2 groups".
fn count(n: usize, what: &str) -> String {
    let plural = if n == 1 { "" } else { "s" };
    format!("{} {what}{plural}", fmt_num(n as u64))
}

/// Alt+D: the groups of equal files or folders, and a line about them.
fn draw_duplicates(frame: &mut Frame, pane: &mut Pane, index: usize, active: bool, area: Rect) {
    use crate::duplicates::Row;
    use crate::usage;
    let Some(view) = pane.duplicates.as_mut() else {
        return;
    };
    let width = area.width.saturating_sub(2) as usize;
    let rows = view.rows();
    let counter = position(Some(view.at), rows.len());
    let room = width.saturating_sub(17 + counter.width());
    let path = view.root.to_string_lossy();
    let what = if view.show_folders {
        "folders"
    } else {
        "files"
    };
    let title = format!(" Duplicate {what}: {} ", fit_tail(&path, room));
    let block = panel(title, active).title_top(counter);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let [list_area, footer] =
        Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(inner);
    view.page = list_area.height as usize;

    // Only what is on screen is drawn: there may be many thousands of rows.
    let height = view.page.max(1);
    view.at = view.at.min(rows.len().saturating_sub(1));
    if view.at < view.offset {
        view.offset = view.at;
    } else if view.at >= view.offset + height {
        view.offset = view.at + 1 - height;
    }
    let dim = Style::new().fg(theme().dim);
    let groups = view.groups();
    let items: Vec<ListItem> = rows
        .iter()
        .skip(view.offset)
        .take(height)
        .map(|row| match *row {
            Row::Group(g) => {
                let group = &groups[g];
                let text = format!(
                    "── {} × {} ({} to free) ",
                    group.items.len(),
                    usage::size(group.items[0].size),
                    usage::size(group.free),
                );
                let line = "─".repeat(width.saturating_sub(text.chars().count()));
                ListItem::new(Line::from(Span::styled(format!("{text}{line}"), dim)))
            }
            Row::Item(g, i) => {
                let item = &groups[g].items[i];
                let mark = match (item.tagged, item.shared) {
                    (true, _) => "T",
                    (false, true) => "s",
                    (false, false) => " ",
                };
                let date = item.modified.map(fmt_time).unwrap_or_default();
                let path = item.path.strip_prefix(&view.root).unwrap_or(&item.path);
                let mut name = path.to_string_lossy().into_owned();
                if item.snapshot.is_some() {
                    name.push('/');
                }
                ListItem::new(Line::from(vec![
                    Span::styled(format!(" {mark} "), Style::new().fg(theme().key)),
                    Span::raw(format!("{:>10}  ", usage::size(item.size))),
                    Span::styled(format!("{date}  "), dim),
                    Span::raw(name),
                ]))
            }
        })
        .collect();
    let mut state = ratatui::widgets::ListState::default();
    state.select(Some(view.at - view.offset));
    let list = List::new(items).highlight_style(highlight(active));
    frame.render_stateful_widget(list, list_area, &mut state);
    let spot = Spot::Item {
        list: mouse::Own::Duplicates(index),
        offset: view.offset,
        len: rows.len(),
    };
    hit(list_area, spot);

    let (tagged, bytes) = view.tagged();
    let free: u64 = groups.iter().map(|g| g.free).sum();
    let mut parts = vec![
        count(groups.len(), "group"),
        format!("{} to free", usage::size(free)),
    ];
    if tagged > 0 {
        parts.push(format!(
            "{} tagged, {}",
            fmt_num(tagged),
            usage::size(bytes)
        ));
    }
    let other = if view.show_folders {
        view.files.len()
    } else {
        view.folders.len()
    };
    if other > 0 {
        let name = if view.show_folders {
            "files"
        } else {
            "folders"
        };
        parts.push(format!("{} of {name} (G)", count(other, "group")));
    }
    let not_read = view.notes.unreadable + view.notes.changed;
    if not_read > 0 {
        parts.push(format!("{} not compared", fmt_num(not_read)));
    }
    if view.notes.no_hash > 0 {
        parts.push(format!("{} without a hash", fmt_num(view.notes.no_hash)));
    }
    if let Some(cloud) = &view.cloud {
        parts.push("by the service's hashes".into());
        if view.notes.same_name > 0 {
            parts.push(format!(
                "{} names repeated in a folder: rclone dedupe {}",
                fmt_num(view.notes.same_name),
                cloud.spec
            ));
        }
    }
    frame.render_widget(
        Line::from(Span::styled(fit(&parts.join(" · "), width), dim)),
        footer,
    );
}

/// One window: tree on top and files below, or just the files.
/// With a split screen, the tree title shows the current directory.
#[allow(clippy::too_many_arguments)]
fn draw_pane(
    frame: &mut Frame,
    pane: &mut Pane,
    owner: Owner,
    active: bool,
    split: bool,
    area: Rect,
    git: Option<&StatusCache>,
    icons: IconStyle,
) {
    // Their own lists: the wheel stands for their ↑ and ↓ (stage 2 points
    // at their rows).
    let index = match owner {
        Owner::Main(i) | Owner::Picker(i) => i,
    };
    if pane.usage.is_some() {
        hit(area, Spot::Window(mouse::List::Files(owner)));
        draw_usage(frame, pane, index, active, area);
        return;
    }
    if pane.duplicates.is_some() {
        hit(area, Spot::Window(mouse::List::Files(owner)));
        draw_duplicates(frame, pane, index, active, area);
        return;
    }
    if pane.focus == Focus::Files {
        draw_files(frame, pane, owner, active, area, git, icons);
        return;
    }
    let width = area.width.saturating_sub(4) as usize;
    let title = if split {
        format!(
            " {} ",
            fit_tail(&pane.current_path().to_string_lossy(), width)
        )
    } else if let Some(archive) = &pane.archive {
        let name = archive.file_name().unwrap_or_default().to_string_lossy();
        format!(" Archive: {name} (read-only) ")
    } else if let Some(remote) = &pane.remote {
        format!(" Remote: {} ", remote.address.destination())
    } else {
        " Tree ".to_string()
    };
    // Too low for both (e.g. above the terminal's panel): the tree alone,
    // rather than a tree of one or two lines.
    if area.height < MIN_TREE_WITH_FILES {
        draw_tree(frame, pane, owner, active, title, area, icons);
        return;
    }
    let [tree, files] = Layout::vertical([
        Constraint::Min(3),
        Constraint::Length(small_file_window(area.height)),
    ])
    .areas(area);
    draw_tree(frame, pane, owner, active, title, tree, icons);
    draw_files(frame, pane, owner, false, files, git, icons);
}

/// Height of the small file window for a tree area of `height` rows.
fn small_file_window(height: u16) -> u16 {
    height.div_ceil(4).max(SMALL_FILE_WINDOW)
}

fn panel(title: impl Into<Line<'static>>, active: bool) -> Block<'static> {
    panel_with(&theme(), ADMIN.get(), title, active)
}

/// A window in theme `t`. As root (`admin`), every border is in the error
/// color, and the one with the focus is thick, still apart from the others.
fn panel_with(
    t: &Theme,
    admin: bool,
    title: impl Into<Line<'static>>,
    active: bool,
) -> Block<'static> {
    let (border, kind) = match (admin, active) {
        (true, true) => (t.error, BorderType::Thick),
        (true, false) => (t.error, border_type(t)),
        (false, true) => (t.active_border, border_type(t)),
        (false, false) => (t.border, border_type(t)),
    };
    Block::bordered()
        .border_type(kind)
        .border_style(Style::new().fg(border))
        .title(title)
}

/// Rounded in the modern themes (or by the option `borders`).
fn border_type(t: &Theme) -> BorderType {
    if t.rounded {
        BorderType::Rounded
    } else {
        BorderType::Plain
    }
}

/// The name in block letters (the shadow in box drawing characters).
const SPLASH_ART: [&str; 6] = [
    "██╗  ██╗██╗   ██╗██╗     ███████╗███╗   ███╗",
    "╚██╗██╔╝╚██╗ ██╔╝██║     ██╔════╝████╗ ████║",
    " ╚███╔╝  ╚████╔╝ ██║     █████╗  ██╔████╔██║",
    " ██╔██╗   ╚██╔╝  ██║     ██╔══╝  ██║╚██╔╝██║",
    "██╔╝ ██╗   ██║   ███████╗███████╗██║ ╚═╝ ██║",
    "╚═╝  ╚═╝   ╚═╝   ╚══════╝╚══════╝╚═╝     ╚═╝",
];

/// The start screen: the name over the screen, centered, in the colors of the
/// theme. Nothing in a terminal too small for it.
fn draw_splash(frame: &mut Frame, t: &Theme) {
    const WIDTH: u16 = 44 + 2 * 6 + 2;
    const HEIGHT: u16 = SPLASH_ART.len() as u16 + 7;
    let area = frame.area();
    if area.width < WIDTH || area.height < HEIGHT {
        return;
    }
    let rect = Rect {
        x: area.x + (area.width - WIDTH) / 2,
        y: area.y + (area.height - HEIGHT) / 2,
        width: WIDTH,
        height: HEIGHT,
    };
    let block = Style::new()
        .fg(t.active_border)
        .add_modifier(Modifier::BOLD);
    let shadow = Style::new().fg(t.dim);
    let mut lines = vec![Line::raw("")];
    lines.extend(SPLASH_ART.iter().map(|row| {
        // Runs of the same style, not one span per character.
        let mut spans: Vec<Span> = Vec::new();
        let mut run = String::new();
        let mut solid = None;
        for c in row.chars() {
            let this = c == '█';
            if solid.is_some_and(|s| s != this) {
                let style = if solid == Some(true) { block } else { shadow };
                spans.push(Span::styled(std::mem::take(&mut run), style));
            }
            solid = Some(this);
            run.push(c);
        }
        let style = if solid == Some(true) { block } else { shadow };
        spans.push(Span::styled(run, style));
        Line::from(spans)
    }));
    lines.push(Line::raw(""));
    lines.push(Line::styled(
        "F I L E   M A N A G E R",
        Style::new().fg(t.text).add_modifier(Modifier::BOLD),
    ));
    lines.push(Line::raw(""));
    lines.push(Line::styled(
        concat!("v", env!("CARGO_PKG_VERSION")),
        Style::new().fg(t.dim),
    ));
    frame.render_widget(Clear, rect);
    frame.render_widget(
        Paragraph::new(lines).centered().block(
            Block::bordered()
                .border_type(border_type(t))
                .border_style(Style::new().fg(t.border))
                .style(Style::new().fg(t.text).bg(t.background)),
        ),
        rect,
    );
}

fn highlight(active: bool) -> Style {
    if active {
        Style::new()
            .fg(theme().highlight_text)
            .bg(theme().highlight)
    } else {
        Style::new()
            .fg(theme().highlight_text)
            .bg(theme().inactive_highlight)
    }
}

/// The header's clock: the date format, with seconds if so configured.
fn clock_pattern(seconds: bool) -> String {
    let date = formats().date.pattern();
    if seconds {
        format!("{date}:%S")
    } else {
        date.to_string()
    }
}

fn draw_header(frame: &mut Frame, app: &App, area: Rect) {
    let path = app.tree.path(app.header_dir());
    let clock = Local::now()
        .format(&clock_pattern(app.options.clock_seconds))
        .to_string();
    // The name and the version before the date, as XTreeGold did, while there
    // is room left for the path.
    let name = concat!("Xylem v", env!("CARGO_PKG_VERSION"), "  ");
    let mut right_spans = Vec::new();
    if area.width >= 72 {
        right_spans.push(Span::styled(
            "Xylem",
            Style::new().fg(theme().key).add_modifier(Modifier::BOLD),
        ));
        right_spans.push(Span::styled(
            &name["Xylem".len()..],
            Style::new().fg(theme().dim),
        ));
    }
    // A newer version, when one was found (docs/plans/update-check.md).
    if let Some(newer) = app.update.as_ref().and_then(|u| u.newer())
        && area.width >= 90
    {
        right_spans.push(Span::styled(
            format!("{newer} is out  "),
            Style::new().fg(theme().key),
        ));
    }
    right_spans.push(Span::raw(clock));
    // Root and SSH first: they are about the session, not the path, and the
    // clock gives way to them.
    let mut spans = session_spans(&app.session);
    // Picking for another program (xy --chooser-file): said before all else,
    // since Enter does not do what it usually does.
    if app.chooser.is_some() {
        spans.push(session_badge("CHOOSING", theme().key));
        spans.push(Span::raw(" "));
    }
    let lead: usize = spans.iter().map(|s| s.content.chars().count()).sum();
    let mut width: usize = right_spans.iter().map(|s| s.content.chars().count()).sum();
    if lead > 0 && (area.width as usize) < lead + width + 1 {
        right_spans.clear();
        width = 0;
    }
    let [left, right] =
        Layout::horizontal([Constraint::Min(1), Constraint::Length(width as u16)]).areas(area);
    spans.push(Span::styled("Path: ", Style::new().fg(theme().key)));
    // On a remote machine or a container: its name stands out first, so that
    // where a change goes is never in doubt; then the path there.
    let (text, separator) = match &app.remote {
        Some(remote) => {
            let badge = format!(" {} ", remote.address.destination());
            spans.push(Span::styled(
                badge,
                Style::new()
                    .fg(theme().background)
                    .bg(theme().key)
                    .add_modifier(Modifier::BOLD),
            ));
            spans.push(Span::raw(" "));
            let there = String::from_utf8_lossy(&remote.remote_path(&path)).into_owned();
            (there, '/')
        }
        None => (home_short(&path), std::path::MAIN_SEPARATOR),
    };
    let used: usize = spans.iter().map(|s| s.content.chars().count()).sum();
    let room = (left.width as usize).saturating_sub(used + 1);
    spans.extend(path_spans(&fit_tail(&text, room), separator));
    frame.render_widget(Line::from(spans), left);
    frame.render_widget(Line::from(right_spans), right);
}

/// The badges of the session: root (or an elevated Administrator) and the
/// SSH session, each followed by a space.
fn session_spans(session: &Session) -> Vec<Span<'static>> {
    let mut spans = Vec::new();
    if session.admin {
        spans.push(session_badge(ADMIN_LABEL, theme().error));
        spans.push(Span::raw(" "));
    }
    if let Some(host) = &session.ssh {
        let text = if host.is_empty() {
            "SSH".to_string()
        } else {
            format!("SSH {host}")
        };
        spans.push(session_badge(&text, theme().special));
        spans.push(Span::raw(" "));
    }
    spans
}

/// Before a question that `changes` files of this machine, as root: the root
/// badge and a space. Nothing otherwise.
fn root_lead(app: &App, changes: bool) -> Vec<Span<'static>> {
    if app.session.admin && changes {
        vec![session_badge(ADMIN_LABEL, theme().error), Span::raw(" ")]
    } else {
        Vec::new()
    }
}

/// `text` with a space on each side, in [`badge_style`].
fn session_badge(text: &str, color: Color) -> Span<'static> {
    Span::styled(format!(" {text} "), badge_style(&theme(), color))
}

/// The theme's background on `color`, bold; without colors (mono), reversed.
fn badge_style(t: &Theme, color: Color) -> Style {
    let bold = Style::new().add_modifier(Modifier::BOLD);
    if color == Color::Reset {
        bold.add_modifier(Modifier::REVERSED)
    } else {
        bold.fg(t.background).bg(color)
    }
}

mod seek_box;
use seek_box::draw_seek;

/// `path` with the home directory as `~`.
pub(crate) fn home_short(path: &Path) -> String {
    let text = path.to_string_lossy().into_owned();
    let Some(home) = platform::home_dir().filter(|h| h.parent().is_some()) else {
        return text;
    };
    match path.strip_prefix(&home) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".into(),
        Ok(rest) => format!("~{}{}", std::path::MAIN_SEPARATOR, rest.display()),
        Err(_) => text,
    }
}

/// A path with the folders before the last one dim and the last one bold.
fn path_spans(text: &str, separator: char) -> Vec<Span<'static>> {
    let dim = Style::new().fg(theme().dim);
    let last = Style::new().fg(theme().text).add_modifier(Modifier::BOLD);
    match text.rfind(separator) {
        Some(i) if i + separator.len_utf8() < text.len() => {
            let cut = i + separator.len_utf8();
            vec![
                Span::styled(text[..cut].to_string(), dim),
                Span::styled(text[cut..].to_string(), last),
            ]
        }
        _ => vec![Span::styled(text.to_string(), last)],
    }
}

/// What the directory of a tree row is, for its icon.
fn dir_kind(pane: &Pane, id: NodeId) -> DirKind {
    let root = id == crate::model::tree::ROOT;
    if root && pane.archive.is_some() {
        DirKind::Archive
    } else if root && pane.remote.is_some() {
        DirKind::Remote
    } else if pane.tree.has_git(id) {
        DirKind::Repo
    } else if pane.tree.node(id).expanded {
        DirKind::Open
    } else {
        DirKind::Closed
    }
}

fn draw_tree(
    frame: &mut Frame,
    pane: &mut Pane,
    owner: Owner,
    active: bool,
    title: String,
    area: Rect,
    icons: IconStyle,
) {
    pane.tree_page = area.height.saturating_sub(2) as usize;

    let (range, mut state) = visible_window(&mut pane.tree_state, pane.rows.len(), pane.tree_page);
    // Alt+K: size, file count or share to the right of each directory.
    let kbyte = pane.kbyte;
    let percent = kbyte.show == KbyteShow::Percent;
    let totals = (kbyte.show != KbyteShow::None).then(|| {
        pane.tree
            .dir_totals(kbyte.branch || percent, kbyte.tagged_only)
    });
    // Percent: the largest subdirectory of each parent, for the bars.
    let largest = |parent: NodeId, totals: &[(u64, u64)]| {
        let tree = &pane.tree;
        tree.node(parent)
            .children
            .iter()
            .filter(|&&c| tree.show_hidden || !tree.node(c).hidden)
            .map(|&c| totals[c].1)
            .max()
            .unwrap_or(0)
    };
    let width = area.width.saturating_sub(2) as usize;
    let guides = if active {
        path_guides(pane, range.clone())
    } else {
        vec![Vec::new(); range.len()]
    };
    let items: Vec<ListItem> = pane.rows[range]
        .iter()
        .zip(guides)
        .map(|(row, guides)| {
            let node = pane.tree.node(row.id);
            let name = node.name.to_string_lossy().into_owned();
            let name_style = if node.error.is_some() {
                Style::new().fg(theme().error)
            } else {
                Style::new()
            };
            // Only with icons on: the repository check looks through the
            // subdirectories and files of the row.
            let icon = match icons {
                IconStyle::None => None,
                _ => crate::icons::dir_icon(dir_kind(pane, row.id), icons),
            };
            let mut spans = prefix_spans(&theme(), &row.prefix, &guides);
            if let Some(ic) = icon {
                let ic_style = if node.error.is_some() {
                    Style::new().fg(theme().error)
                } else {
                    Style::new().fg(theme().key)
                };
                spans.push(Span::styled(ic, ic_style));
            }
            spans.push(Span::styled(name.clone(), name_style));
            if let Some(totals) = &totals {
                let (count, bytes) = totals[row.id];
                let icon_len = if icon.is_some() { SLOT_WIDTH } else { 0 };
                let used = row.prefix.chars().count() + icon_len + name.chars().count();
                let mut bar = None;
                let value = match (node.scanned, kbyte.show) {
                    (false, _) => "?".to_string(),
                    (_, KbyteShow::Size) => format!("{}K", fmt_num(bytes.div_ceil(1024))),
                    (_, KbyteShow::Percent) => {
                        let (whole, top) = match node.parent {
                            Some(p) => (totals[p].1, largest(p, totals)),
                            None => (bytes, bytes),
                        };
                        let (b, pct) = share(bytes, whole, top, width.saturating_sub(used + 1));
                        bar = b;
                        pct
                    }
                    _ => fmt_num(count),
                };
                let bar_len = bar.as_ref().map_or(0, |_| SHARE_BAR + 1);
                let pad = width.saturating_sub(used + bar_len + value.chars().count() + 1);
                spans.push(Span::raw(" ".repeat(pad + 1)));
                if let Some(bar) = bar {
                    let whole = node.parent.map_or(bytes, |p| totals[p].1);
                    let weight = crate::usage::weight(bytes, whole);
                    spans.extend(bar_spans(bar, SHARE_BAR, weight));
                    spans.push(Span::raw(" "));
                }
                spans.push(Span::styled(value, Style::new().fg(theme().dim)));
            }
            ListItem::new(Line::from(spans))
        })
        .collect();

    let title = match kbyte.show {
        KbyteShow::None => title,
        _ => format!("{} · {} ", title.trim_end(), kbyte.describe()),
    };
    // As in ZTreeWin: line of the cursor / lines in the tree.
    let position = position(pane.tree_state.selected(), pane.rows.len());
    let list = List::new(items)
        .block(panel(title, active).title_top(position))
        .highlight_style(highlight(active));
    frame.render_stateful_widget(list, area, &mut state);
    let offset = pane.tree_state.offset();
    let tree = mouse::List::Tree(owner);
    hit(area, Spot::Window(tree));
    let rows = Spot::Rows {
        list: tree,
        offset,
        len: pane.rows.len(),
    };
    let inner = Block::bordered().inner(area);
    hit(inner, rows);
    // The mark before each folder: `+` expands, `?` logs, `─` collapses.
    for (y, row) in pane
        .rows
        .iter()
        .enumerate()
        .skip(offset)
        .take(usize::from(inner.height))
    {
        let width = row.prefix.chars().count() as u16;
        if width == 0 || width > inner.width {
            continue;
        }
        let mark = Rect::new(inner.x + width - 1, inner.y + (y - offset) as u16, 1, 1);
        hit(mark, Spot::Marker { list: tree, row: y });
    }
    hit_scrollbar(area, tree, pane.rows.len(), pane.tree_page, offset, 1);
    draw_scroll_thumb(frame, area, pane.rows.len(), pane.tree_page, offset, active);
}

/// The thumb of a scroll bar: its first row in the track (under the top
/// border) and its length. `None` when it all fits.
fn thumb(area: Rect, len: usize, page: usize, offset: usize) -> Option<(usize, usize)> {
    let track = area.height.saturating_sub(2) as usize;
    if len <= page || page == 0 || track < 3 || area.width < 2 {
        return None;
    }
    let size = (track * page / len).clamp(1, track - 1);
    let last = len - page;
    let start = (track - size) * offset.min(last) / last;
    Some((start, size))
}

/// The scroll bar of `list` (on the right border of `area`) as a spot, when
/// there is one: `len` rows of `cols` items each.
fn hit_scrollbar(
    area: Rect,
    list: mouse::List,
    len: usize,
    page: usize,
    offset: usize,
    cols: usize,
) {
    let Some((start, size)) = thumb(area, len, page, offset) else {
        return;
    };
    let track = Rect::new(area.right() - 1, area.y + 1, 1, area.height - 2);
    let bar = Spot::Scrollbar {
        list,
        len,
        page,
        cols,
        thumb: (start as u16, size as u16),
    };
    hit(track, bar);
}

/// Where a long list is: a thumb on the right border, as long as the share
/// of the list on screen, at its place. Nothing when it all fits.
fn draw_scroll_thumb(
    frame: &mut Frame,
    area: Rect,
    len: usize,
    page: usize,
    offset: usize,
    active: bool,
) {
    let Some((start, size)) = thumb(area, len, page, offset) else {
        return;
    };
    let (symbol, color) = thumb_cell(&theme(), ADMIN.get(), active);
    let x = area.right() - 1;
    let buf = frame.buffer_mut();
    for i in start..start + size {
        let y = area.y + 1 + i as u16;
        buf[(x, y)].set_symbol(symbol).set_fg(color);
    }
}

/// The symbol and color of the scroll thumb on the border of a window of
/// [`panel_with`]`(t, admin, _, active)`: a thick stroke on the thin border,
/// a block on the thick one (as root, with the focus), where a stroke would
/// vanish into it in a theme whose focus color is the error color (light)
/// or that has no colors (mono).
fn thumb_cell(t: &Theme, admin: bool, active: bool) -> (&'static str, Color) {
    let color = if active { t.active_border } else { t.border };
    let symbol = if admin && active { "█" } else { "┃" };
    (symbol, color)
}

/// The lines from the root to the cursor, for the rows in `range`: for each
/// row, the levels of its prefix that are on that way (each level is 3
/// characters), and whether the whole connector is (the row of a folder on the
/// way) or only its vertical stroke (a row between two folders on the way).
fn path_guides(pane: &Pane, range: Range<usize>) -> Vec<Vec<(usize, bool)>> {
    let mut out = vec![Vec::new(); range.len()];
    let Some(sel) = pane.tree_state.selected().filter(|&s| s < pane.rows.len()) else {
        return out;
    };
    // The folders on the way, root first, and the row of each one: they are
    // all above the cursor, in that order.
    let mut way = vec![pane.rows[sel].id];
    while let Some(parent) = pane.tree.node(*way.last().unwrap()).parent {
        way.push(parent);
    }
    way.reverse();
    let mut at = Vec::with_capacity(way.len());
    let mut next = 0;
    for (i, row) in pane.rows[..=sel].iter().enumerate() {
        if way.get(next) == Some(&row.id) {
            at.push(i);
            next += 1;
        }
    }
    if at.len() != way.len() {
        return out; // a folder on the way is not shown: nothing to draw
    }
    for level in 0..at.len() - 1 {
        let (parent, child) = (at[level], at[level + 1]);
        for r in (parent + 1)..=child {
            if range.contains(&r) {
                out[r - range.start].push((level, r == child));
            }
        }
    }
    out
}

/// The prefix of a tree row (`│  ├──`), dim, with the strokes on the way to the
/// cursor in the color of the active border.
fn prefix_spans(t: &Theme, prefix: &str, guides: &[(usize, bool)]) -> Vec<Span<'static>> {
    let dim = Style::new().fg(t.dim);
    let lit = Style::new().fg(t.active_border);
    let mut spans: Vec<Span<'static>> = Vec::new();
    let mut run = String::new();
    let mut run_style = dim;
    for (i, c) in prefix.chars().enumerate() {
        let (level, offset) = (i / 3, i % 3);
        let on_way = guides
            .iter()
            .any(|&(l, whole)| l == level && (whole || offset == 0));
        let style = if on_way { lit } else { dim };
        if style != run_style && !run.is_empty() {
            spans.push(Span::styled(std::mem::take(&mut run), run_style));
        }
        run_style = style;
        run.push(c);
    }
    if !run.is_empty() {
        spans.push(Span::styled(run, run_style));
    }
    spans
}

/// Width of the Alt+K Percent bars.
const SHARE_BAR: usize = 8;

/// `part` as a whole percentage of `whole` (0 for an empty whole).
fn percent_of(part: u64, whole: u64) -> u64 {
    if whole == 0 {
        0
    } else {
        (part as u128 * 100 / whole as u128) as u64
    }
}

/// A bar of `part` of `whole` across `width`, with the percentage after it
/// (and `what`, if it fits): `████████░░░ 73% used`. `None` if too narrow.
fn ratio_line(
    part: u64,
    whole: u64,
    width: usize,
    weight: crate::usage::Weight,
    what: &str,
) -> Option<Line<'static>> {
    let pct = percent_of(part, whole).min(100);
    let mut text = format!(" {pct}%");
    if !what.is_empty() && width >= text.len() + what.len() + 9 {
        text.push(' ');
        text.push_str(what);
    }
    let bar_width = width.checked_sub(text.len())?;
    if bar_width < 4 || whole == 0 {
        return None;
    }
    let filled = crate::usage::bar(part.min(whole), whole, bar_width);
    let mut spans = bar_spans(filled, bar_width, weight);
    spans.push(Span::styled(text, Style::new().fg(theme().dim)));
    Some(Line::from(spans))
}

/// Alt+K Percent: `bytes` as a share of `whole` ("41%", "5.8%", "<0.1%"), and a bar
/// of `bytes` against `largest` (the biggest sibling fills it), in eighths
/// of a character. Without `room` for both, only the share.
fn share(bytes: u64, whole: u64, largest: u64, room: usize) -> (Option<String>, String) {
    let pct = if whole == 0 {
        0.0
    } else {
        bytes as f64 * 100.0 / whole as f64
    };
    let text = if pct > 0.0 && pct < 0.05 {
        "<0.1%".to_string()
    } else if pct == 0.0 || pct >= 9.95 {
        format!("{pct:.0}%")
    } else {
        format!("{}%", one_decimal(pct))
    };
    let text = format!("{text:>5}");
    if room < SHARE_BAR + 1 + text.len() {
        return (None, text);
    }
    (Some(crate::usage::bar(bytes, largest, SHARE_BAR)), text)
}

/// A bar for the Alt+K Percent and the Usage view: the filled part in the
/// color of its weight (the theme's bar_low, bar_mid, bar_high), on a track
/// that shows the whole width.
fn bar_spans(filled: String, width: usize, weight: crate::usage::Weight) -> Vec<Span<'static>> {
    use crate::usage::Weight;
    let color = match weight {
        Weight::Light => theme().bar_low,
        Weight::Medium => theme().bar_mid,
        Weight::Heavy => theme().bar_high,
    };
    let track = width.saturating_sub(filled.chars().count());
    vec![
        Span::styled(filled, Style::new().fg(color)),
        Span::styled("░".repeat(track), Style::new().fg(theme().border)),
    ]
}

/// `7/2,027` on a window's border: the cursor's line and how many there are.
fn position(selected: Option<usize>, len: usize) -> Line<'static> {
    let at = if len == 0 {
        0
    } else {
        selected.unwrap_or(0).min(len - 1) + 1
    };
    Line::from(format!("{}/{}", fmt_num(at as u64), fmt_num(len as u64))).right_aligned()
}

/// F2 in a prompt: the tree to pick a folder from, with the prompt's question
/// in the footer. Picking a file (J), the files of the folder below it.
fn draw_picker(frame: &mut Frame, app: &mut App, main: Rect, menu: Rect) {
    // The prompt as it is, with what was typed: Esc goes back to it.
    let question = app
        .prompt
        .as_ref()
        .map(|p| format!("{}{}", p.label, p.input.text))
        .unwrap_or_default();
    let Some(picker) = &mut app.picker else {
        return;
    };
    let owner = Owner::Picker(picker.active);
    let windows = picker.panes.len();
    let width = main.width.saturating_sub(4) as usize;
    let path = picker.pane().current_path();
    let title = format!(
        " Folder: {} ",
        fit_tail(&path.to_string_lossy(), width.saturating_sub(10))
    );
    let (files, icons) = (picker.files, app.options.icons);
    let pane = picker.pane_mut();
    let in_files = files && pane.focus == Focus::Files;
    if in_files {
        draw_files(frame, pane, owner, true, main, None, icons);
    } else if files && main.height >= MIN_TREE_WITH_FILES {
        let [tree, list] = Layout::vertical([
            Constraint::Min(3),
            Constraint::Length(small_file_window(main.height)),
        ])
        .areas(main);
        draw_tree(frame, pane, owner, true, title, tree, icons);
        draw_files(frame, pane, owner, false, list, None, icons);
    } else {
        draw_tree(frame, pane, owner, true, title, main, icons);
    }

    let mut keys = if in_files {
        vec![("↑↓", "move"), ("Enter", "choose"), ("Esc", "folders")]
    } else if files {
        vec![
            ("↑↓", "move"),
            ("←→", "close/open"),
            ("Enter", "its files"),
            ("Esc", "back"),
        ]
    } else {
        vec![
            ("↑↓", "move"),
            ("←→", "close/open"),
            ("Enter", "choose"),
            ("Esc", "back"),
        ]
    };
    if windows > 1 {
        keys.push(("Tab", "other window"));
    }
    let lines = vec![
        menu_line(if files { "FILE" } else { "FOLDER" }, &keys),
        Line::from(Span::styled(
            format!("{:9}{}", "", question.trim_end()),
            Style::new().fg(theme().dim),
        )),
    ];
    let lines: Vec<_> = lines
        .into_iter()
        .map(|l| fit_menu(l, menu.width as usize))
        .collect();
    render_footer(frame, lines, menu, KeyModifiers::NONE);
}

/// With `git`, files in a repository show their status before the name.
fn draw_files(
    frame: &mut Frame,
    pane: &mut Pane,
    owner: Owner,
    active: bool,
    area: Rect,
    git: Option<&StatusCache>,
    icons: IconStyle,
) {
    let git = git.filter(|g| {
        pane.archive.is_none() && pane.remote.is_none() && g.in_repo(&pane.current_path())
    });
    let git_reading = git.is_some_and(|g| g.is_reading(&pane.current_path()));
    // Status letters of a file in the repository ("  " if unchanged).
    let marker =
        |pane: &Pane, f: FileRef| git.map(|g| g.marker(&pane.file_path(f)).unwrap_or(*b"  "));
    let kind = match pane.view {
        FileView::Dir => "Files",
        FileView::Branch(_) => "Branch",
        FileView::Showall => "Showall",
    };
    let kind = if pane.tags_only {
        format!("{kind} (tagged)")
    } else {
        kind.to_string()
    };
    // The condition of W, after the filespec: the list is what meets both.
    let query = pane.query.as_ref().map_or(String::new(), |q| {
        let tagged = if q.tagged() { "tagged, " } else { "" };
        format!(" where {tagged}{}", q.text())
    });
    // A choice made in a view (Alt+V), on top of the rest.
    let query = match &pane.pick {
        Some(pick) => format!("{query} [{}]", pick.label),
        None => query,
    };
    let seek = pane.query.as_ref().and_then(|q| q.seek.clone());
    let mut title = match &seek {
        // What seeK found: what was typed there and where it looked.
        // A long condition is cut, so that where it looked stays.
        // and the place on the left, so that both stay in sight.
        Some(shown) => {
            let tail = format!(
                " ({}) {} ",
                fmt_num(pane.files.len() as u64),
                pane.sort.label()
            );
            let room = usize::from(area.width)
                .saturating_sub(tail.chars().count() + " seeK: ".len() + " · ".len() + 4);
            let place_w = shown.place.chars().count().min(room / 2);
            let typed_w = shown
                .typed
                .chars()
                .count()
                .min(room.saturating_sub(place_w));
            let place_w = shown
                .place
                .chars()
                .count()
                .min(room.saturating_sub(typed_w));
            format!(
                " seeK: {} · {}{tail}",
                fit(&shown.typed, typed_w.max(8)).trim_end(),
                fit_tail(&shown.place, place_w.max(8)).trim_end()
            )
        }
        None => format!(
            " {}{kind}: {}{query} ({}) {} ",
            crate::icons::view_icon(pane.view, icons).unwrap_or_default(),
            pane.filespec.text(),
            fmt_num(pane.files.len() as u64),
            pane.sort.label()
        ),
    };
    // Not empty: on its way, from a cloud mount.
    if pane.view == FileView::Dir && pane.tree.is_reading(pane.current()) {
        title.push_str("reading... ");
    }
    // The status of a big repository on a slow disk, on its way.
    if git_reading {
        title.push_str("git status... ");
    }
    let error = match pane.view {
        FileView::Dir => pane.tree.node(pane.current()).error.is_some(),
        _ => false,
    };
    let files = mouse::List::Files(owner);
    hit(area, Spot::Window(files));
    if pane.display.multi_column() && !pane.files.is_empty() && !error {
        draw_file_columns(frame, pane, files, active, area, title, &marker, icons);
        return;
    }
    pane.file_cols = 1;
    pane.file_page = area.height.saturating_sub(2) as usize;

    let width = area.width.saturating_sub(2) as usize;
    let (range, mut state) = visible_window(&mut pane.file_state, pane.files.len(), pane.file_page);
    let error = match pane.view {
        FileView::Dir => pane.tree.node(pane.current()).error.as_ref(),
        _ => None,
    };
    let has_error = error.is_some();
    // Not read until asked for (+ or *): nothing of it is known.
    let not_logged = pane.view == FileView::Dir
        && !pane.tree.node(pane.current()).scanned
        && !pane.tree.is_reading(pane.current());
    let items: Vec<ListItem> = if let Some(err) = error {
        vec![ListItem::new(Span::styled(
            format!("Cannot read directory: {err}"),
            Style::new().fg(theme().error),
        ))]
    } else if not_logged {
        vec![ListItem::new(Span::styled(
            "Not logged",
            Style::new().fg(theme().dim),
        ))]
    } else if pane.files.is_empty() {
        vec![ListItem::new(Span::styled(
            "No matching files",
            Style::new().fg(theme().dim),
        ))]
    } else {
        let visible = pane.files[range].to_vec();
        let details: Vec<Detail> = visible.iter().map(|&f| file_detail(pane, f)).collect();
        // What seeK found in many folders: the folder of each, from where
        // it looked.
        let base = match (&seek, pane.view) {
            (Some(_), FileView::Branch(id)) => Some(pane.tree.path(id)),
            (Some(_), FileView::Showall) => Some(pane.tree.path(crate::model::tree::ROOT)),
            _ => None,
        };
        let folders: Vec<Option<String>> = visible
            .iter()
            .map(|&f| {
                base.as_ref().map(|base| {
                    let dir = pane.tree.path(f.dir);
                    let rel = dir.strip_prefix(base).unwrap_or(&dir);
                    if rel.as_os_str().is_empty() {
                        ".".to_string()
                    } else {
                        rel.to_string_lossy().into_owned()
                    }
                })
            })
            .collect();
        // As wide as the longest folder shown, up to a third of the line.
        let folder_w = folders
            .iter()
            .flatten()
            .map(|f| f.chars().map(char_width).sum::<usize>())
            .max()
            .unwrap_or(0)
            .clamp(1, (width / 3).max(8));
        visible
            .iter()
            .zip(details)
            .zip(folders)
            .map(|((&f, detail), folder)| {
                file_line_in(
                    pane.file(f),
                    width,
                    detail,
                    marker(pane, f),
                    icons,
                    folder.as_deref().map(|d| (d, folder_w)),
                )
            })
            .collect()
    };

    let position = position(pane.file_state.selected(), pane.files.len());
    let mut block = panel(title, active).title_bottom(position);
    if seek.is_some() {
        block = block.title_bottom(
            Line::from(vec![
                Span::raw(" "),
                Span::styled(
                    "Esc",
                    Style::new().fg(theme().key).add_modifier(Modifier::BOLD),
                ),
                Span::raw(" back to the folder · "),
                Span::styled(
                    "K",
                    Style::new().fg(theme().key).add_modifier(Modifier::BOLD),
                ),
                Span::raw(" change the search "),
            ])
            .left_aligned(),
        );
    }
    let list = List::new(items)
        .block(block)
        .highlight_style(highlight(active));
    frame.render_stateful_widget(list, area, &mut state);
    let offset = pane.file_state.offset();
    // An error or "Not logged" in the window: no file to point at.
    let len = if has_error || not_logged {
        0
    } else {
        pane.files.len()
    };
    let rows = Spot::Rows {
        list: files,
        offset,
        len,
    };
    hit(Block::bordered().inner(area), rows);
    hit_scrollbar(area, files, pane.files.len(), pane.file_page, offset, 1);
    draw_scroll_thumb(
        frame,
        area,
        pane.files.len(),
        pane.file_page,
        offset,
        active,
    );
}

/// Adjusts the scroll of `state` so the selected item stays visible.
/// Returns the range of items that fits in `height` lines and the state to use
/// to draw only that range (large lists are not built in full).
fn visible_window(state: &mut ListState, len: usize, height: usize) -> (Range<usize>, ListState) {
    let height = height.max(1);
    let sel = state.selected().unwrap_or(0).min(len.saturating_sub(1));
    let mut offset = state.offset().min(sel);
    if sel >= offset + height {
        offset = sel + 1 - height;
    }
    // No empty space at the end when the list shrinks.
    offset = offset.min(len.saturating_sub(height));
    *state.offset_mut() = offset;
    let range = offset..(offset + height).min(len);
    (
        range,
        ListState::default().with_selected(Some(sel - offset)),
    )
}

/// Longer names are cut with `…` in the column modes, so that several columns
/// fit (as in XTree, with fixed-width columns).
const MAX_COLUMN_NAME: usize = 20;

/// Multi-column modes (Alt+F): files run left to right and then onto the next
/// row down, as in XTree.
#[allow(clippy::too_many_arguments)]
fn draw_file_columns(
    frame: &mut Frame,
    pane: &mut Pane,
    list: mouse::List,
    active: bool,
    area: Rect,
    title: String,
    marker: &dyn Fn(&Pane, FileRef) -> Option<[u8; 2]>,
    icons: IconStyle,
) {
    let git_w = if pane
        .files
        .first()
        .is_some_and(|&f| marker(pane, f).is_some())
    {
        3
    } else {
        0
    };
    let icon_w = if icons == IconStyle::None {
        0
    } else {
        SLOT_WIDTH
    };
    let block = panel(title, active);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let (width, height) = (inner.width as usize, (inner.height as usize).max(1));
    let with_size = pane.display == FileDisplay::NamesSize;

    let n = pane.files.len();
    let name_len = |f: &FileEntry| {
        f.name.to_string_lossy().chars().count() + usize::from(f.kind == FileKind::Symlink)
    };
    let name_w = pane
        .files
        .iter()
        .map(|&f| name_len(pane.file(f)))
        .max()
        .unwrap_or(1)
        .min(MAX_COLUMN_NAME);
    // Tag mark + git + icon + name + (size and permissions) + space between columns.
    let cell_w = 2 + git_w + icon_w + name_w + if with_size { 23 } else { 0 } + 1;
    let cols = (width / cell_w).max(1);
    pane.file_cols = cols;
    pane.file_page = height * cols;

    // Scroll by rows, with the selected file always visible.
    let sel = pane.file_state.selected().unwrap_or(0).min(n - 1);
    let rows = n.div_ceil(cols);
    let sel_row = sel / cols;
    let mut top = pane.file_state.offset().min(sel_row);
    if sel_row >= top + height {
        top = sel_row + 1 - height;
    }
    top = top.min(rows.saturating_sub(height));
    *pane.file_state.offset_mut() = top;

    let lines: Vec<Line> = (top..(top + height).min(rows))
        .map(|r| {
            let mut spans = Vec::new();
            for i in r * cols..(r * cols + cols).min(n) {
                let git = marker(pane, pane.files[i]);
                let f = pane.file(pane.files[i]);
                let mut name = f.name.to_string_lossy().into_owned();
                if f.kind == FileKind::Symlink {
                    name.push('@');
                }
                let icon = crate::icons::file_icon(
                    &f.name,
                    f.kind,
                    crate::platform::is_executable(&f.name, f.mode),
                    icons,
                )
                .unwrap_or_default();
                let mut cell = format!(
                    "{}{}{}{}",
                    if f.tagged { "■ " } else { "  " },
                    git.map(|xy| git_text(&xy)).unwrap_or_default(),
                    icon,
                    fit(&name, name_w)
                );
                if with_size {
                    cell.push_str(&format!(
                        " {:>11} {}",
                        fmt_num(f.size),
                        fmt_mode(f.mode, f.kind)
                    ));
                }
                cell.push(' ');
                let style = if i == sel {
                    highlight(active)
                } else {
                    file_style(&theme(), f)
                };
                spans.push(Span::styled(cell, style));
            }
            Line::from(spans)
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), inner);
    let grid = Spot::Grid {
        list,
        top,
        cols,
        cell: cell_w as u16,
        len: n,
    };
    hit(inner, grid);
    hit_scrollbar(area, list, rows, height, top, cols);
    draw_scroll_thumb(frame, area, rows, height, top, active);
}

/// Name color by file type (and whether it is tagged): tagged, link,
/// special and executable first, then the kind of file its name says.
fn file_style(t: &Theme, f: &FileEntry) -> Style {
    match f.kind {
        _ if f.tagged => Style::new().fg(t.tagged).add_modifier(Modifier::BOLD),
        FileKind::Symlink => Style::new().fg(t.symlink),
        FileKind::Other => Style::new().fg(t.special),
        FileKind::File if crate::platform::is_executable(&f.name, f.mode) => {
            Style::new().fg(t.executable)
        }
        FileKind::File if t.type_colors => match crate::filetype::category(&f.name) {
            Some(category) => Style::new().fg(category_color(t, category)),
            None => Style::new(),
        },
        FileKind::File => Style::new(),
    }
}

fn category_color(t: &Theme, category: crate::filetype::Category) -> Color {
    use crate::filetype::Category;
    match category {
        Category::Archive => t.archive,
        Category::Image => t.image,
        Category::Media => t.media,
        Category::Document => t.document,
        Category::Code => t.code,
        Category::Data => t.data,
    }
}

/// One row of the files window: name, size, date and permissions (or just
/// the name, in long-names mode).
/// `M ` → `"M  "`: the two status letters and a space.
fn git_text(xy: &[u8; 2]) -> String {
    format!("{}{} ", char::from(xy[0]), char::from(xy[1]))
}

/// What the one-column file window shows after each name (Alt+F).
enum Detail {
    /// Size, date and permissions.
    Standard,
    NamesOnly,
    /// "user:group" ("-" where unknown: inside archives, on Windows).
    Owner(String),
    /// What the file is ("PNG image, 800 x 600").
    Type(String),
}

/// The detail of file `f` in the current display mode. Owner and Type are
/// worked out here, for the visible files only (types are remembered).
fn file_detail(pane: &mut Pane, f: FileRef) -> Detail {
    match pane.display {
        FileDisplay::LongNames => Detail::NamesOnly,
        FileDisplay::Owner => {
            let owner = match (&pane.remote, &pane.archive) {
                (Some(remote), _) => remote.owner(&pane.file_path(f)),
                (None, Some(_)) => None,
                (None, None) => platform::owner(&pane.file_path(f)),
            };
            Detail::Owner(owner.unwrap_or_else(|| "-".into()))
        }
        FileDisplay::Type => {
            let path = pane.file_path(f);
            let e = pane.file(f);
            Detail::Type(pane.describe_file(&path, e))
        }
        _ => Detail::Standard,
    }
}

#[cfg(test)]
fn file_line(
    f: &FileEntry,
    width: usize,
    detail: Detail,
    git: Option<[u8; 2]>,
    icons: IconStyle,
) -> ListItem<'static> {
    file_line_in(f, width, detail, git, icons, None)
}

/// [`file_line`], with the folder of the file after its name (what seeK
/// found in a branch), in a column of the width given, cut on the left;
/// the permissions make room for it on a line under 110 columns.
fn file_line_in(
    f: &FileEntry,
    width: usize,
    detail: Detail,
    git: Option<[u8; 2]>,
    icons: IconStyle,
    folder: Option<(&str, usize)>,
) -> ListItem<'static> {
    let size = fmt_num(f.size);
    let mode = fmt_mode(f.mode, f.kind);
    let dim = Style::new().fg(theme().dim);
    let t = theme();
    let size_style = size_style(&t, f.size);
    let date_style = date_style(&t, f.modified, SystemTime::now());
    // In narrow windows (split screen), the least useful columns are dropped.
    let standard = matches!(detail, Detail::Standard);
    let details: Vec<Span<'static>> = match detail {
        Detail::NamesOnly => Vec::new(),
        Detail::Standard => {
            let date = f.modified.map(fmt_time).unwrap_or_default();
            if width >= 72 {
                vec![
                    Span::styled(format!(" {size:>15}"), size_style),
                    Span::styled(format!(" {date:16}"), date_style),
                    Span::styled(format!(" {mode}"), dim),
                ]
            } else if width >= 50 {
                vec![
                    Span::styled(format!(" {size:>13}"), size_style),
                    Span::styled(format!(" {date:16}"), date_style),
                ]
            } else {
                vec![Span::styled(format!(" {size:>13}"), size_style)]
            }
        }
        Detail::Owner(owner) => {
            let owner = fit(&owner, 17);
            if width >= 72 {
                vec![
                    Span::styled(format!(" {size:>15}"), size_style),
                    Span::styled(format!(" {owner} {mode}"), dim),
                ]
            } else if width >= 50 {
                vec![
                    Span::styled(format!(" {size:>13}"), size_style),
                    Span::styled(format!(" {owner}"), dim),
                ]
            } else {
                vec![Span::styled(format!(" {owner}"), dim)]
            }
        }
        // Up to almost half of the line, the rest for the name.
        Detail::Type(what) => vec![Span::styled(
            format!(" {}", fit(&what, (width * 45 / 100).clamp(12, 50))),
            dim,
        )],
    };
    let mut details = details;
    if let Some((folder, room)) = folder {
        if width < 110 && details.len() == 3 && standard {
            details.pop();
        }
        let shown = fit_tail(folder, room);
        details.insert(
            0,
            Span::styled(format!(" {}", pad(&shown, room)), Style::new().fg(t.dim)),
        );
    }
    let details_len: usize = details.iter().map(|s| s.content.chars().count()).sum();

    // 2 columns for the tag mark, 3 for the Git status, then the icon.
    let git = git.map(|xy| git_text(&xy));
    let icon = crate::icons::file_icon(
        &f.name,
        f.kind,
        crate::platform::is_executable(&f.name, f.mode),
        icons,
    );
    let icon_len = if icon.is_some() { SLOT_WIDTH } else { 0 };
    let marks = 2 + git.as_ref().map_or(0, String::len) + icon_len;
    let name_width = width.saturating_sub(details_len + marks).max(8);
    let mut name: String = f.name.to_string_lossy().into_owned();
    if f.kind == FileKind::Symlink {
        name.push('@');
    }
    let name = fit(&name, name_width);

    let style = file_style(&t, f);
    let mark = if f.tagged { "■ " } else { "  " };
    let mut spans = vec![Span::styled(mark, Style::new().fg(theme().tagged))];
    if let Some(git) = git {
        spans.push(Span::styled(
            git,
            Style::new().fg(theme().key).add_modifier(Modifier::BOLD),
        ));
    }
    if let Some(ic) = icon {
        spans.push(Span::styled(ic, style));
    }
    spans.push(Span::styled(name, style));
    spans.extend(details);
    ListItem::new(Line::from(spans))
}

/// A size by how much it is: under a MiB as dim as the other details, up to
/// a GiB in the color of the text, more in bold. A big file stands out without
/// reading the numbers.
fn size_style(t: &Theme, size: u64) -> Style {
    const MIB: u64 = 1 << 20;
    const GIB: u64 = 1 << 30;
    match size {
        s if s < MIB => Style::new().fg(t.dim),
        s if s < GIB => Style::new().fg(t.text),
        _ => Style::new().fg(t.text).add_modifier(Modifier::BOLD),
    }
}

/// A date changed in the last 24 hours in the color of the text, any other
/// as dim as the other details.
fn date_style(t: &Theme, modified: Option<SystemTime>, now: SystemTime) -> Style {
    let recent = modified
        .and_then(|m| now.duration_since(m).ok())
        .is_some_and(|age| age.as_secs() < 24 * 60 * 60);
    Style::new().fg(if recent { t.text } else { t.dim })
}

/// The panel on the right, as in ZTreeWin: three boxes (FILE, DISK, DISK
/// Statistics) separated by lines.
fn draw_stats(frame: &mut Frame, app: &App, area: Rect) {
    let block = panel("", false);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let width = inner.width as usize;

    let label = |s: String| Span::styled(s, Style::new().fg(theme().key));
    let bold = |s: String| Span::styled(s, Style::new().add_modifier(Modifier::BOLD));
    // "Logged", "Current Directory"...: centered.
    let heading = |s: &str| Line::from(label(s.to_string())).centered();
    // Name on the left, number on the right; the number goes to the next
    // line when both don't fit (e.g. "Available" and a disk in terabytes).
    let value = |k: &str, v: u64| -> Vec<Line<'static>> {
        let v = fmt_num(v);
        let (k_len, v_len) = (k.chars().count(), v.chars().count());
        if k_len + 1 + v_len <= width {
            let pad = " ".repeat(width - k_len - v_len);
            vec![Line::from(vec![Span::raw(format!("{k}{pad}")), bold(v)])]
        } else {
            vec![heading(k), Line::from(bold(v)).right_aligned()]
        }
    };
    let count = |c: Count| [value("Files", c.files), value("Bytes", c.bytes)].concat();

    let id = app.header_dir();
    let path = app.tree.path(id);
    let file = vec![Line::from(vec![
        label("FILE ".into()),
        bold(fit(app.filespec.text(), width.saturating_sub(5))),
    ])];

    let mut disk = Vec::new();
    let mut total_lines = 0;
    if let Some(space) = crate::platform::disk_space(&path) {
        let mount = crate::info::mount_of(&path);
        match mount.as_ref().and_then(crate::rclone::of) {
            // A cloud service mounted by rclone: its name, then the remote.
            Some(remote) => {
                let service = remote.service.as_deref().unwrap_or("rclone");
                disk.push(Line::from(vec![
                    label("DISK ".into()),
                    bold(fit(service, width.saturating_sub(5))),
                ]));
                disk.push(Line::from(fit(&format!("rclone {}", remote.spec), width)));
            }
            None => {
                let point = mount
                    .map(|m| m.point.to_string_lossy().into_owned())
                    .unwrap_or_default();
                disk.push(Line::from(vec![
                    label("DISK ".into()),
                    Span::raw(fit_tail(&point, width.saturating_sub(5))),
                ]));
            }
        }
        disk.extend(value("Available", space.available));
        // Lines of "Total": one, or two when the number goes below.
        let total = value("Total", space.total);
        total_lines = total.len();
        disk.extend(total);
        // How full the disk is, as df says it (the blocks kept for root are
        // neither used nor available): green, yellow from 75%, red from 90%.
        let used = space.total.saturating_sub(space.free);
        let whole = used + space.available;
        let weight = match percent_of(used, whole) {
            p if p < 75 => crate::usage::Weight::Light,
            p if p < 90 => crate::usage::Weight::Medium,
            _ => crate::usage::Weight::Heavy,
        };
        if let Some(line) = ratio_line(used, whole, width, weight, "used") {
            disk.push(line);
            total_lines += 1;
        }
    }

    // The statistics of the disk shown above: on this machine, only what is
    // on it (other file systems mounted inside are out); in an archive or on
    // a remote machine, everything logged.
    let (stats, _) = app.disk_stats_at(&path);
    let node = app.tree.node(id);
    let here = node
        .files
        .iter()
        .filter(|f| app.tree.show_hidden || !f.is_hidden())
        .fold(Count::default(), |c, f| Count {
            files: c.files + 1,
            bytes: c.bytes + f.size,
        });
    // Just the name, also for the tree's root ("/" for the root of the disk).
    let name = path
        .file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned();
    let mut statistics = vec![
        Line::from(label("DISK Statistics".into())),
        heading("Logged"),
    ];
    statistics.extend(count(stats.logged));
    statistics.push(heading("Matching"));
    statistics.extend(count(stats.matching));
    statistics.push(heading("Tagged"));
    statistics.extend(count(stats.tagged));
    // The tagged part of what matches, once something is tagged.
    if stats.tagged.bytes > 0
        && let Some(line) = ratio_line(
            stats.tagged.bytes,
            stats.matching.bytes,
            width,
            crate::usage::Weight::Light,
            "",
        )
    {
        statistics.push(line);
    }
    statistics.push(heading("Current Directory"));
    statistics.push(Line::from(bold(fit(&name, width))));
    statistics.extend(count(here));
    if let Ok(meta) = std::fs::metadata(&path) {
        let mode = format!(
            "d{}",
            crate::platform::format_mode(crate::platform::mode(&meta))
        );
        let k = if cfg!(windows) { "Attributes" } else { "Perms" };
        let pad = " ".repeat(width.saturating_sub(k.len() + mode.chars().count()));
        statistics.push(Line::from(vec![Span::raw(format!("{k}{pad}")), bold(mode)]));
    }

    // Alt+D: the whole path and date of the item under the cursor.
    if let Some(item) = app.duplicates.as_ref().and_then(|v| v.selected().cloned()) {
        let mut lines = vec![Line::from(label("DUPLICATE".into()))];
        let path = item.path.to_string_lossy().into_owned();
        let chars: Vec<char> = path.chars().collect();
        for part in chars.chunks(width.max(1)) {
            lines.push(Line::from(bold(part.iter().collect::<String>())));
        }
        let text = |k: &str, v: String| {
            let pad = width.saturating_sub(k.chars().count() + v.chars().count());
            Line::from(vec![Span::raw(format!("{k}{}", " ".repeat(pad))), bold(v)])
        };
        if item.shared {
            lines.push(Line::from("Shared with you: deleting it frees nothing"));
        }
        lines.push(text("Size", crate::usage::size(item.size)));
        lines.push(text("On disk", crate::usage::size(item.disk)));
        if let Some(m) = item.modified {
            lines.push(text("Modified", fmt_time(m)));
        }
        frame.render_widget(Paragraph::new(lines), inner);
        return;
    }

    // Alt+U: what the row under the cursor takes, in place of the statistics.
    if let Some(row) = app.usage.as_ref().and_then(|u| u.shown.clone()) {
        use crate::usage;
        let text = |k: &str, v: String| {
            let pad = width.saturating_sub(k.chars().count() + v.chars().count());
            Line::from(vec![Span::raw(format!("{k}{}", " ".repeat(pad))), bold(v)])
        };
        let mut lines = vec![
            Line::from(label("USAGE".into())),
            Line::from(bold(fit(&row.name, width))),
            text("On disk", usage::size(row.disk)),
            text("Apparent", usage::size(row.apparent)),
            text("Files", fmt_num(row.files)),
        ];
        if let Some(m) = row.modified {
            lines.push(text("Modified", fmt_time(m)));
        }
        if let Some(d) = crate::platform::disk_space(&path) {
            let used = d.total.saturating_sub(d.free);
            lines.push(text("Of used", usage::percent(row.disk, used)));
            lines.push(text("Of disk", usage::percent(row.disk, d.total)));
        }
        let note = match row.mark {
            '>' => "Another disk: Enter analyzes it",
            '!' => "Could not be read",
            '.' => "Something inside could not be read: it may take more",
            'H' => "Another hard link of a file already counted",
            '@' => "A link or special file, not followed",
            'e' => "Empty",
            _ => "",
        };
        if !note.is_empty() {
            lines.push(Line::from(""));
            for chunk in wrap(note, width) {
                lines.push(Line::from(Span::styled(
                    chunk,
                    Style::new().fg(theme().dim),
                )));
            }
        }
        statistics = lines;
    }

    // Short screens: without the "DISK Statistics" title, then without the
    // total size of the disk, so that the current directory still fits.
    let needed =
        |file: &[Line], disk: &[Line], stats: &[Line]| file.len() + disk.len() + stats.len() + 2;
    let room = inner.height as usize;
    if needed(&file, &disk, &statistics) > room {
        statistics.remove(0);
    }
    if needed(&file, &disk, &statistics) > room {
        disk.truncate(disk.len() - total_lines);
    }

    let separator =
        Line::from(format!("├{}┤", "─".repeat(width))).style(Style::new().fg(theme().border));
    let mut y = inner.y;
    for (i, section) in [file, disk, statistics].into_iter().enumerate() {
        if section.is_empty() || y >= inner.bottom() {
            continue;
        }
        if i > 0 {
            let row = Rect::new(area.x, y, area.width, 1);
            frame.render_widget(separator.clone(), row);
            y += 1;
        }
        let height = (section.len() as u16).min(inner.bottom().saturating_sub(y));
        frame.render_widget(
            Paragraph::new(section),
            Rect::new(inner.x, y, inner.width, height),
        );
        y += height;
    }
}

fn draw_menu(frame: &mut Frame, app: &App, area: Rect) {
    let bold = Style::new().add_modifier(Modifier::BOLD);
    // The modifier of the words of the menu, for the mouse: a click on Copy
    // in the Ctrl menu is Ctrl+C.
    let mut mods = KeyModifiers::NONE;
    let lines = if let Some(prompt) = &app.prompt {
        let lead = root_lead(app, app.prompt_changes_local_files(&prompt.kind));
        let mut lines = prompt_lines(frame, prompt, area, lead);
        // J's prompt says why it is still open, or that the tags were not two.
        if let (true, Some(msg), Some(keys)) = (prompt.picks_file(), &app.message, lines.get_mut(1))
        {
            // The message first; the way to the tree stays on the line, so a
            // long message (a long path, Windows' longer errors) is cut.
            let hint: Vec<Span> = menu_line("", &[("F2", "tree")])
                .spans
                .into_iter()
                .skip(1)
                .collect();
            let room = usize::from(area.width)
                .saturating_sub(hint.iter().map(Span::width).sum::<usize>() + 4);
            let mut spans = vec![Span::styled(
                format!(" {}   ", fit(msg, room).trim_end()),
                Style::new()
                    .fg(theme().message)
                    .add_modifier(Modifier::BOLD),
            )];
            spans.extend(hint);
            *keys = Line::from(spans);
        }
        lines
    } else if app.terminal_focus {
        let key_for = |cmd| app.keymap.key_for(cmd).unwrap_or_default();
        let remote = app.terminal.as_ref().is_some_and(term::Terminal::is_remote);
        let (back, full, tagged) = (
            key_for(Command::Terminal),
            key_for(Command::TerminalFull),
            key_for(Command::TerminalTagged),
        );
        let mut keys = vec![
            (back.as_str(), "back to Xylem"),
            (
                full.as_str(),
                if app.terminal_full {
                    "panel"
                } else {
                    "full screen"
                },
            ),
        ];
        if !remote {
            keys.push((tagged.as_str(), "type the tagged files"));
        }
        keys.push(("Shift+PgUp/PgDn", "scroll back"));
        let about = if remote {
            "a shell on the remote machine; the tree follows its cd if the shell reports it (OSC 7); exit ends the session"
        } else if cfg!(windows) {
            // cmd reports no directory and has no arrays (windows.md).
            "entering it takes the shell to the tree's directory; exit closes the shell"
        } else {
            "the tree follows the shell's cd; $XY_TAGGED has the tagged files; exit closes the shell"
        };
        vec![
            menu_line("TERMINAL", &keys),
            match &app.message {
                // E.g. the shell went outside the tree.
                Some(msg) => Line::from(Span::styled(
                    format!("{:9}{msg}", ""),
                    Style::new()
                        .fg(theme().message)
                        .add_modifier(Modifier::BOLD),
                )),
                None => menu_line("", &[("", about)]),
            },
        ]
    } else if let Some(log) = &app.cloud_log {
        use std::sync::atomic::Ordering;
        let entries = log.job.progress.entries.load(Ordering::Relaxed);
        let refused = log.job.progress.refused.load(Ordering::Relaxed);
        let refused = if refused > 0 {
            format!(", {} requests refused", fmt_num(refused))
        } else {
            String::new()
        };
        vec![
            Line::from(vec![
                Span::styled("Asking rclone for the whole tree... ", bold),
                Span::raw(format!("{} files and folders{refused}", fmt_num(entries))),
            ]),
            menu_line("", &[("Esc", "cancel")]),
        ]
    } else if let Some(job) = &app.duplicates_job {
        use std::sync::atomic::Ordering;
        let listing = job.progress.listing.load(Ordering::Relaxed);
        let listed = job.progress.listed.load(Ordering::Relaxed);
        let read = job.progress.read.load(Ordering::Relaxed);
        let total = job.progress.total.load(Ordering::Relaxed).max(read);
        let name = job
            .progress
            .current
            .lock()
            .map(|c| c.clone())
            .unwrap_or_default();
        let what = if listing {
            format!(
                "Asking the service for its hashes: {} files",
                fmt_num(listed)
            )
        } else {
            format!(
                "Comparing {} of {}: ",
                crate::usage::size(read),
                crate::usage::size(total)
            )
        };
        vec![
            Line::from(vec![Span::styled(what, bold), Span::raw(name)]),
            menu_line("", &[("Esc", "cancel")]),
        ]
    } else if app.duplicates.is_some()
        && app.job.is_none()
        && app.confirm.is_none()
        && app.op.is_none()
    {
        vec![
            menu_line(
                "COPIES",
                &[
                    ("T", "tag"),
                    ("K", "keep this"),
                    ("A", "all but one"),
                    ("F", "keep this folder"),
                    ("U", "untag"),
                    ("D", "delete"),
                    ("M", "move"),
                ],
            ),
            match &app.message {
                Some(msg) => Line::from(Span::styled(
                    format!("{:9}{msg}", ""),
                    Style::new()
                        .fg(theme().message)
                        .add_modifier(Modifier::BOLD),
                )),
                None => menu_line(
                    "",
                    &[
                        ("G", "files/folders"),
                        ("V", "view"),
                        ("E", "export"),
                        ("\\", "to the tree"),
                        ("F3", "again"),
                        ("Esc", "close"),
                    ],
                ),
            },
        ]
    } else if app.usage.is_some() && app.job.is_none() && app.confirm.is_none() && app.op.is_none()
    {
        let about = "> other disk  ! unreadable  . incomplete  H hard link  @ link  e empty";
        vec![
            menu_line(
                "USAGE",
                &[
                    ("Enter", "open"),
                    ("←", "back"),
                    ("T", "tag"),
                    ("Del", "delete"),
                    ("Alt+P", "prune"),
                    ("V", "view"),
                    ("D", "duplicates"),
                    ("\\", "to the tree"),
                    ("Esc", "close"),
                ],
            ),
            match &app.message {
                Some(msg) => Line::from(Span::styled(
                    format!("{:9}{msg}", ""),
                    Style::new()
                        .fg(theme().message)
                        .add_modifier(Modifier::BOLD),
                )),
                None => menu_line(
                    "",
                    &[
                        ("A", "disk/apparent"),
                        ("C", "files"),
                        ("S", "sort"),
                        ("F3", "reread"),
                        ("", about),
                    ],
                ),
            },
            menu_line(
                "",
                &[
                    ("Ctrl+T/U", "tag/untag the whole folder"),
                    ("Ctrl+D", "delete the tagged"),
                    ("Shift+Del", "without trash"),
                ],
            ),
        ]
    } else if let Some(job) = &app.archive_job {
        let (first, done, total) = if job.checking() {
            let (done, total) = job.check_progress();
            let name = job.dest.file_name().unwrap_or_default().to_string_lossy();
            (
                Line::from(vec![
                    Span::styled("Checking the archive: ", bold),
                    Span::raw(name.into_owned()),
                ]),
                done,
                total,
            )
        } else {
            (
                Line::from(vec![
                    Span::styled(
                        format!(
                            "Archiving {} of {}: ",
                            (job.done() + 1).min(job.total()),
                            job.total()
                        ),
                        bold,
                    ),
                    Span::raw(job.current().unwrap_or("").to_string()),
                ]),
                job.done_bytes,
                job.total_bytes,
            )
        };
        vec![
            first,
            menu_line(
                "",
                &[
                    (
                        "",
                        &format!("{} of {} bytes", fmt_num(done), fmt_num(total)),
                    ),
                    ("Esc", "cancel"),
                ],
            ),
        ]
    } else if let Some(job) = &app.index_job {
        vec![
            Line::from(vec![
                Span::styled(format!("{}: ", index_progress(job)), bold),
                Span::raw(job.root.to_string_lossy().into_owned()),
            ]),
            menu_line("", &[("Esc", "stop: what was indexed stays")]),
        ]
    } else if let Some(job) = &app.catalog_job {
        vec![
            Line::from(vec![
                Span::styled(
                    format!(
                        "Cataloging {} folders, {} files: ",
                        fmt_num(job.folders() as u64),
                        fmt_num(job.files() as u64)
                    ),
                    bold,
                ),
                Span::raw(job.top.to_string_lossy().into_owned()),
            ]),
            menu_line("", &[("Esc", "stop: the catalog of before stays")]),
        ]
    } else if let Some(job) = &app.hash_job {
        let read = job.read.load(std::sync::atomic::Ordering::Relaxed);
        let percent = (read * 100).checked_div(job.size).unwrap_or(100).min(100);
        vec![
            Line::from(vec![
                Span::styled(format!("{} of ", job.algo.name()), bold),
                Span::raw(format!(
                    "{}: {percent}% of {}, {} s",
                    job.name,
                    crate::usage::size(job.size),
                    job.started.elapsed().as_secs()
                )),
            ]),
            menu_line("", &[("Esc", "stop")]),
        ]
    } else if let Some(job) = &app.select_job {
        let head = if job.reading() {
            format!(
                "Reading the disk for the query: {} folders, {} files, {} s: ",
                fmt_num(job.folders() as u64),
                fmt_num(job.files() as u64),
                job.started.elapsed().as_secs()
            )
        } else {
            format!(
                "Query over {} {}, {} s: ",
                fmt_num(job.files() as u64),
                job.of,
                job.started.elapsed().as_secs()
            )
        };
        vec![
            Line::from(vec![Span::styled(head, bold), Span::raw(job.sql.clone())]),
            menu_line("", &[("Esc", "stop the query")]),
        ]
    } else if let Some((job, _, true)) = &app.content_job {
        let name = job
            .current()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        vec![
            Line::from(vec![
                Span::styled(
                    format!(
                        "No index: reading {} of {} ({} of {}): ",
                        fmt_num(job.done() as u64 + 1),
                        fmt_num(job.total() as u64),
                        crate::usage::size(job.bytes_done),
                        crate::usage::size(job.bytes_total)
                    ),
                    bold,
                ),
                Span::raw(name),
                Span::styled(
                    format!("   {} found", fmt_num(job.found() as u64)),
                    Style::new().fg(theme().dim),
                ),
            ]),
            menu_line("", &[("Esc", "stop: the list shows what was found")]),
        ]
    } else if let Some(job) = &app.search_job {
        let name = job
            .current()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        vec![
            Line::from(vec![
                Span::styled(
                    format!("Searching {} of {}: ", job.done() + 1, job.total()),
                    bold,
                ),
                Span::raw(name),
                Span::styled(
                    format!("   {} found", job.found),
                    Style::new().fg(theme().dim),
                ),
            ]),
            menu_line("", &[("Esc", "cancel")]),
        ]
    } else if let Some(confirm) = &app.confirm {
        // Question on one line and options on the other, so long paths don't
        // push the options off the screen.
        let mut options = menu_words("", confirm.options);
        options.spans.extend(
            menu_line("", &[("Esc", "cancel")])
                .spans
                .into_iter()
                .skip(1),
        );
        let mut first = root_lead(app, app.confirm_changes_local_files(&confirm.kind));
        first.push(Span::styled(confirm.question.clone(), bold));
        vec![Line::from(first), options]
    } else if let Some(op) = &app.op {
        op_lines(
            op,
            root_lead(app, op.conflict.is_some() && op.changes_local_files()),
            area.width,
        )
    } else if let Some(job) = &app.job {
        let counts = format!(
            "{} dirs, {} waiting  ",
            fmt_num(job.log.dirs),
            fmt_num(job.log.waiting() as u64)
        );
        let room = (area.width as usize).saturating_sub("Logging... ".len() + counts.len());
        let next = job.log.next().map_or(String::new(), |id| {
            let path = app.panes[job.pane].tree.path(id);
            fit_tail(&crate::bidi::escape(&path.to_string_lossy()), room)
        });
        vec![
            Line::from(vec![
                Span::styled("Logging... ", bold),
                Span::raw(counts),
                Span::raw(next),
            ]),
            // Why it is reading folder by folder, when it was not asked to.
            match &app.message {
                Some(msg) => {
                    let mut line = menu_line("", &[("Esc", "cancel")]);
                    line.spans.push(Span::raw(format!("  {msg}")));
                    line
                }
                None => menu_line("", &[("Esc", "cancel")]),
            },
        ]
    } else {
        mods = match app.menu_mode() {
            MenuMode::Ctrl => KeyModifiers::CONTROL,
            MenuMode::Alt => KeyModifiers::ALT,
            MenuMode::Normal | MenuMode::Git => KeyModifiers::NONE,
        };
        let mut lines = idle_menu(app, area.width as usize);
        let first = match &app.message {
            Some(msg) => Line::from(Span::styled(
                msg.clone(),
                Style::new()
                    .fg(theme().message)
                    .add_modifier(Modifier::BOLD),
            )),
            None if app.selected_name_has_bidi() => Line::from(Span::styled(
                "Name has hidden bidirectional characters: it may not be what it looks like",
                Style::new().fg(theme().error),
            )),
            None => lines[0].clone(),
        };
        lines[0] = first;
        lines
    };
    let lines: Vec<_> = lines
        .into_iter()
        .map(|l| fit_menu(l, area.width as usize))
        .collect();
    render_footer(frame, lines, area, mods);
}

/// A footer menu as data: the words (each with its highlighted letter), the
/// hints and the other keys. Each word and key says what it binds, so the
/// menu leaves out what cannot run here and a test can check that no command
/// is missing from the menus.
struct MenuSpec {
    /// The window it is for: its keys are looked up there.
    focus: Focus,
    title: &'static str,
    /// The modifier of the words' letters: "", "ctrl+" or "alt+".
    mods: &'static str,
    words: Vec<&'static str>,
    hints: Vec<&'static str>,
    /// Label, description and the keys it stands for (none: a hint).
    keys: Vec<(String, &'static str, Vec<&'static str>)>,
}

/// The key a word of a menu stands for: its highlighted letter.
fn word_key(word: &str) -> char {
    word.chars()
        .find(|c| c.is_uppercase())
        .or_else(|| word.chars().next())
        .unwrap_or(' ')
        .to_ascii_lowercase()
}

const DIR_WORDS: &[&str] = &[
    "Available",
    "Branch",
    "Compare",
    "Delete",
    "Filespec",
    "Invert",
    "seeK",
    "Log",
    "Makedir",
    "New date",
    "Oops",
    "Rename",
    "Showall",
    "Tag",
    "Untag",
    "eXecute",
    "Yank",
    "Quit",
];
const FILE_WORDS: &[&str] = &[
    "Attributes",
    "Branch",
    "Copy",
    "Delete",
    "Edit",
    "Filespec",
    "Hash",
    "Invert",
    "Jfc",
    "seeK",
    "Move",
    "New date",
    "Open",
    "Play",
    "Rename",
    "Showall",
    "Tag",
    "Untag",
    "View",
    "eXecute",
    "Yank",
    "Quit",
];
const CTRL_TREE_WORDS: &[&str] = &[
    "Attributes",
    "Bookmark",
    "Copy",
    "Delete",
    "Extract",
    "Git",
    "seeK",
    "Move",
    "Rename",
    "Showall",
    "Tag",
    "Untag",
    "Yank",
];
const CTRL_FILE_WORDS: &[&str] = &[
    "Attributes",
    "Batch",
    "Copy",
    "Delete",
    "Extract",
    "Git",
    "seeK",
    "Move",
    "New date",
    "Open",
    "Play",
    "Rename",
    "Search",
    "Tag",
    "Untag",
    "View",
    "Yank",
];
const ALT_TREE_WORDS: &[&str] = &[
    "Bookmarks",
    "Compare",
    "Duplicates",
    "File display",
    "Graft",
    "Help",
    "Info",
    "Kbyte",
    "Log",
    "Prune",
    "Quit here",
    "Release",
    "Sort",
    "Usage",
    "Views",
    "Yank",
];
const ALT_FILE_WORDS: &[&str] = &[
    "Bookmarks",
    "Copy",
    "Duplicates",
    "Extract",
    "File display",
    "Help",
    "Info",
    "Log",
    "Move",
    "Play whole",
    "Quit here",
    "Sort",
    "Usage",
    "Views",
    "Yank",
];

/// Footer menu when nothing is in progress: the normal one or the Ctrl/Alt
/// one, depending on the key held down (or chosen with F4).
fn idle_menu_spec(app: &App, focus: Focus, mode: MenuMode) -> MenuSpec {
    let tree = focus == Focus::Tree;
    // With F4, the next letter gets the modifier: tell how to back out. The
    // footer shows F4, as in ZTreeWin; F9 still works, unannounced.
    let sticky = app.held.is_none() && app.sticky != MenuMode::Normal;
    let next = if sticky {
        ("Esc".to_string(), "cancel", vec![])
    } else {
        ("F4".to_string(), "next menu", vec![])
    };
    let help_key = help_key(app);
    let help_bind = if help_key == "F1" { "f1" } else { "alt+h" };
    let key = |label: &str, desc: &'static str, binds: &[&'static str]| {
        (label.to_string(), desc, binds.to_vec())
    };
    match mode {
        MenuMode::Git => MenuSpec {
            focus,
            title: "GIT",
            mods: "",
            words: crate::git::MENU.to_vec(),
            hints: vec![if tree {
                "on this directory (or the tagged files)"
            } else {
                "on the tagged files (or this one)"
            }],
            keys: vec![key("Esc", "cancel", &[])],
        },
        MenuMode::Normal => {
            let title = if app.remote.is_some() {
                "REMOTE"
            } else if app.archive.is_some() {
                "ARCHIVE"
            } else if tree {
                "DIR"
            } else {
                "FILE"
            };
            let mut keys = vec![key(&help_key, "help", &[help_bind])];
            // xy --chooser-file: Enter chooses where it is bound to, the
            // footer drops the keys of the menu that refuses it (an archive,
            // a remote machine).
            if let Some(chooser) = &app.chooser {
                let chooses = app.keymap.lookup_text("enter", focus) == Some(Command::Choose);
                let what = match (chooser.dir, chooser.one) {
                    (true, _) => "choose this folder",
                    (false, true) => "choose this file",
                    (false, false) => "choose (tagged or this)",
                };
                if chooses {
                    keys.push(key("Enter", what, &["enter"]));
                }
                if tree && app.archive.is_none() {
                    keys.push(key("Esc", "cancel", &[]));
                }
            }
            if tree {
                keys.push(key("*", "log branch", &["*"]));
            } else {
                keys.push(key("Esc", "tree", &[]));
            }
            if tree && app.archive.is_some() {
                keys.push(key("Esc", "close archive", &[]));
            }
            keys.push(key("?", "stats", &["?"]));
            keys.push(key("\\", "treespec", &["\\"]));
            keys.push(key("|", "fuzzy", &["|"]));
            keys.push(key("F3", "relog", &["f3"]));
            if tree && app.chooser.as_ref().is_none_or(|c| !c.dir) {
                keys.push(key("Enter", "files", &["enter"]));
            } else if !tree {
                keys.push(key("F5", "archive", &["f5"]));
                keys.push(key("F7", "autoview", &["f7"]));
            }
            keys.push(key("F8", "split", &["f8"]));
            keys.push(key("F4", "menus", &[]));
            MenuSpec {
                focus,
                title,
                mods: "",
                words: (if tree { DIR_WORDS } else { FILE_WORDS })
                    .iter()
                    // In an archive E extracts, as in XTreeGold and ZTreeWin.
                    .map(|&w| match w {
                        "Edit" if app.archive.is_some() => "Extract",
                        _ => w,
                    })
                    .collect(),
                hints: vec![],
                keys,
            }
        }
        MenuMode::Ctrl => {
            let mut keys = if tree {
                vec![key(
                    "Ctrl+F7/F8/F9",
                    "tag/untag/invert branch",
                    &["ctrl+f7", "ctrl+f8", "ctrl+f9"],
                )]
            } else {
                vec![key("Ctrl+F5", "archive them", &["ctrl+f5"])]
            };
            keys.push(next);
            MenuSpec {
                focus,
                title: "CTRL",
                mods: "ctrl+",
                words: (if tree {
                    CTRL_TREE_WORDS
                } else {
                    CTRL_FILE_WORDS
                })
                .to_vec(),
                hints: if tree {
                    vec![
                        "on tagged files here",
                        "Showall/Tag/Untag: all logged",
                        "Yank: paths to clipboard",
                    ]
                } else {
                    vec![
                        "on tagged files in list",
                        "Copy/Move: no paths",
                        "Yank: paths to clipboard",
                    ]
                },
                keys,
            }
        }
        // As in ZTreeWin, Alt is the other version of a command: the branch
        // in the tree, the tagged files with their paths in the file window,
        // and the tools. Alt+X and Alt+O have no word with their letter;
        // Alt+Z (full screen) is in the terminal's own menu.
        MenuMode::Alt => {
            let mut keys = vec![
                key("X", "terminal", &["alt+x"]),
                key("O", "type tagged files in terminal", &["alt+o"]),
            ];
            if !tree {
                keys.push(key("Alt+F5", "open archive", &["alt+f5"]));
            }
            keys.push(key("F12", "setup", &["f12"]));
            keys.push(next);
            let hints = if app.archive.is_some() {
                vec!["read-only archive: Copy or Extract takes files out"]
            } else if tree {
                vec![
                    "Compare/Duplicates/Prune/Release/Usage: the whole branch",
                    "Log: this directory as the root",
                    "iNdex: the branch, so that seeK finds words at once",
                ]
            } else {
                vec![
                    "Copy/Move: the tagged files, with their paths",
                    "Log: this directory as the root",
                    "iNdex: this folder's branch, so that seeK finds words at once",
                ]
            };
            MenuSpec {
                focus,
                title: "ALT",
                mods: "alt+",
                words: (if tree { ALT_TREE_WORDS } else { ALT_FILE_WORDS }).to_vec(),
                hints,
                keys,
            }
        }
    }
}

impl MenuSpec {
    /// Leaves out what does not run here: keys not bound (Git with its menu
    /// off) and what this window refuses (writing in an archive; Edit or
    /// Batch on a remote machine).
    fn only_what_runs(mut self, app: &App) -> Self {
        if self.title == "GIT" {
            return self;
        }
        let git = app.options.git && app.archive.is_none() && app.remote.is_none();
        // Ctrl+G follows the option (the key map leaves it out while off).
        let focus = self.focus;
        let runs = |bind: &str| match app.keymap.lookup_text(bind, focus) {
            _ if bind == "ctrl+g" => git,
            Some(Command::Git) => git,
            Some(cmd) => app.refusal(cmd).is_none(),
            None => false,
        };
        let mods = self.mods;
        self.words
            .retain(|w| runs(&format!("{mods}{}", word_key(w))));
        self.keys
            .retain(|(_, _, binds)| binds.is_empty() || binds.iter().any(|b| runs(b)));
        self
    }

    /// The words on one line, and the keys on another with the hints
    /// before them (left out, as only explanations, when they do not fit).
    fn two_lines(&self, width: usize) -> Vec<Line<'static>> {
        let keys: Vec<(&str, &str)> = self.keys.iter().map(|(k, d, _)| (k.as_str(), *d)).collect();
        let hint = self.hints.join(" · ");
        let mut with_hints = keys.clone();
        if !hint.is_empty() {
            with_hints.insert(0, ("", &hint));
        }
        let second = menu_line("", &with_hints);
        let second = if fits(&second.spans, width) {
            second
        } else {
            menu_line("", &keys)
        };
        vec![menu_words(self.title, &self.words), second]
    }

    /// Whether the menu fits in two lines of `width` columns (the hints may
    /// go).
    fn fits_in_two(&self, width: usize) -> bool {
        let keys: Vec<(&str, &str)> = self.keys.iter().map(|(k, d, _)| (k.as_str(), *d)).collect();
        fits(&menu_words(self.title, &self.words).spans, width)
            && fits(&menu_line("", &keys).spans, width)
    }

    /// The footer's three lines: the words over one or two lines (two, in
    /// alphabetical order, when there are no hints), the hints, the keys.
    fn lines(&self) -> Vec<Line<'static>> {
        let mut lines = Vec::new();
        if self.hints.is_empty() {
            let (first, second) = split_words(&self.words);
            lines.push(menu_words(self.title, first));
            lines.push(menu_words("", second));
        } else {
            lines.push(menu_words(self.title, &self.words));
            lines.push(menu_line("", &[("", &self.hints.join(" · "))]));
        }
        let keys: Vec<(&str, &str)> = self.keys.iter().map(|(k, d, _)| (k.as_str(), *d)).collect();
        lines.push(menu_line("", &keys));
        lines
    }
}

/// Splits the words in two lines of about the same width, keeping their
/// order.
fn split_words<'a>(words: &'a [&'static str]) -> (&'a [&'static str], &'a [&'static str]) {
    let total: usize = words.iter().map(|w| w.chars().count() + 1).sum();
    let mut used = 0;
    for (i, w) in words.iter().enumerate() {
        used += w.chars().count() + 1;
        if used * 2 >= total {
            return words.split_at(i + 1);
        }
    }
    (words, &[])
}

fn idle_menu(app: &App, width: usize) -> Vec<Line<'static>> {
    let menu = idle_menu_spec(app, app.focus, app.menu_mode()).only_what_runs(app);
    if footer_height(app, width) == 2 {
        menu.two_lines(width)
    } else {
        menu.lines()
    }
}

/// The footer's height for a screen `width` columns wide: 2 when every menu
/// (DIR, FILE, CTRL and ALT, in the tree and in the file window) fits in two
/// lines, 3 otherwise. The same for all of them, so that holding Ctrl or
/// moving between windows never moves the tree.
fn footer_height(app: &App, width: usize) -> u16 {
    let all_fit = [Focus::Tree, Focus::Files].into_iter().all(|focus| {
        [MenuMode::Normal, MenuMode::Ctrl, MenuMode::Alt]
            .into_iter()
            .all(|mode| {
                idle_menu_spec(app, focus, mode)
                    .only_what_runs(app)
                    .fits_in_two(width)
            })
    });
    if all_fit { 2 } else { 3 }
}

/// Footer prompt: the label, the typed text (with the cursor) and the keys.
/// The prompt's line and its keys. `lead` goes before the label (the root
/// badge, [`root_lead`]); the cursor and the clicks move past it.
fn prompt_lines(
    frame: &mut Frame,
    prompt: &app::Prompt,
    area: Rect,
    lead: Vec<Span<'static>>,
) -> Vec<Line<'static>> {
    let bold = Style::new().add_modifier(Modifier::BOLD);
    use unicode_width::UnicodeWidthStr;
    // Columns, not characters: a wide letter before the cursor moves it two.
    let before = lead.iter().map(|s| s.content.width()).sum::<usize>() + prompt.label.width();
    let typed: String = if prompt.is_secret() {
        "•".repeat(prompt.input.cursor)
    } else {
        prompt
            .input
            .text
            .chars()
            .take(prompt.input.cursor)
            .collect()
    };
    let col = area.x + (before + typed.width()) as u16;
    frame.set_cursor_position((col.min(area.right().saturating_sub(1)), area.y));
    let start = area.x + before as u16;
    hit(
        Rect::new(area.x, area.y, area.width, 1),
        Spot::Prompt { start },
    );
    let help = if let Some(list) = prompt.input.list() {
        // Drawn at the end, over everything: see [`draw`].
        list.anchor.set(Some(area.y));
        vec![
            ("↑↓ PgUp PgDn", "choose"),
            ("Enter", "put in the line"),
            ("Del", "forget"),
            ("Esc", "close"),
            ("type", "filter"),
        ]
    } else if prompt.fuzzy().is_some() {
        vec![
            ("↑↓ PgUp PgDn", "choose"),
            ("Enter", "go"),
            ("Esc", "back"),
            ("Ctrl+T", "tag"),
            ("Alt+T", "tag the list"),
            ("Ctrl+U", "clear"),
        ]
    } else if prompt.is_bookmark_jump() {
        vec![
            ("0-9, a-z", "jump"),
            ("' / Enter", "list"),
            ("+", "bookmark here"),
            ("Esc", "cancel"),
        ]
    } else if prompt.is_bookmark_set() {
        vec![("0-9, a-z", "assign key"), ("Esc", "cancel")]
    } else if prompt.is_bookmark_name() {
        vec![("Enter", "save"), ("Esc", "cancel"), ("Ctrl+U", "clear")]
    } else if let Some(guide) = prompt.batch_guide() {
        if guide.reading.is_some() {
            vec![
                ("↑↓ PgUp PgDn", "scroll"),
                ("Enter", "use it"),
                ("F3 Esc", "back"),
            ]
        } else if guide.templates.is_empty() {
            vec![
                ("Enter", "preview"),
                ("Esc", "cancel"),
                ("Ctrl+U", "clear"),
                ("↑", "history"),
                ("F1", "help"),
            ]
        } else {
            vec![
                ("Enter", "preview"),
                ("Esc", "cancel"),
                ("↑↓", "template"),
                ("F3", "read it"),
                ("PgUp", "history"),
                ("F1", "help"),
            ]
        }
    } else if prompt.is_rename_tagged() {
        vec![
            ("Enter", "rename"),
            ("F2", "case"),
            ("↑", "history"),
            ("Esc", "cancel"),
            ("e.g.", "*.jpg  new_*.*  %03d  s/a/b/"),
        ]
    } else {
        let mut help = vec![("Enter", "accept"), ("Esc", "cancel"), ("Ctrl+U", "clear")];
        if prompt.is_rename_one() {
            help.push(("Tab", "case"));
        }
        if prompt.input.has_history() {
            help.push(("↑", "history"));
        }
        if prompt.offered_name().is_some() {
            help.push(("F2", "offered name"));
        } else if prompt.picks_folder() {
            help.push(("F2", "tree"));
        }
        if prompt.is_treespec() {
            help.push(("F2", "this folder"));
            help.push(("Ctrl+←→", "folder up/back"));
        }
        if prompt.picks_bookmark() {
            help.push(("F11", "bookmarks"));
        }
        if prompt.toggles_paths() {
            help.push(("F6", "with/without paths"));
            help.push(("F7", "paths from"));
        }
        if prompt.is_search() {
            help.push(("F2", "match case"));
            if prompt.is_viewer_search() {
                help.push(("F3", "direction"));
            }
            if prompt.is_viewer_search() {
                help.push(("F4", "text/regex/hex"));
                if prompt.is_regex_search() {
                    help.push(("F1", "regex help"));
                }
            } else {
                help.push(("F4", "Unicode/text/hex"));
            }
        }
        if prompt.is_line_filter() {
            help.push(("F1", "regex help"));
            help.push(("F2", "match case"));
            help.push(("F3", "invert"));
            help.push(("F4", "text/regex"));
        }
        if prompt.is_create_archive() {
            help.push(("F4", "copy/move"));
        }
        if prompt.is_filespec() {
            help.push(("F2", "current"));
            help.push(("e.g.", "*.rs -*.bak >TODAY-7 >s1M"));
        }
        help
    };
    let mut first = lead;
    first.push(Span::styled(prompt.label.clone(), bold));
    let text = if prompt.is_secret() {
        "•".repeat(prompt.input.text.chars().count())
    } else {
        prompt.input.text.clone()
    };
    // A suggestion that typing replaces looks selected.
    first.push(if prompt.input.is_offered() {
        Span::styled(text, Style::new().add_modifier(Modifier::REVERSED))
    } else {
        Span::raw(text)
    });
    vec![Line::from(first), menu_line("", &help)]
}

/// The prompt's history as a list (↑), just above it, over whatever is on
/// screen: the newest entry at the bottom, next to the line. Its entries come
/// from a file, but the last step of [`draw`] makes the whole screen safe.
fn draw_history_list(frame: &mut Frame, input: &LineInput, list: &HistoryList, prompt_row: u16) {
    let t = theme();
    let screen = frame.area();
    // Above the prompt, below the header row.
    let room = prompt_row.saturating_sub(screen.y + 1);
    let longest = list
        .shown
        .iter()
        .map(|&i| input.history_entry(i).chars().count())
        .max()
        .unwrap_or(0);
    let width =
        (longest.saturating_add(4).clamp(40, usize::from(u16::MAX)) as u16).min(screen.width);
    let wanted = (list.shown.len().max(1).saturating_add(2)).min(usize::from(u16::MAX)) as u16;
    let height = wanted.min(room);
    if width < 12 || height < 3 {
        return;
    }
    let rect = Rect {
        x: screen.x,
        y: prompt_row - height,
        width,
        height,
    };
    let title = if list.shown.is_empty() {
        " History: nothing has this text ".to_string()
    } else {
        format!(
            " History: {} of {} ",
            fmt_num(list.shown.len() as u64),
            fmt_num(input.history_len() as u64)
        )
    };
    let block = panel(title, true);
    let inner = block.inner(rect);
    let rows = usize::from(inner.height).max(1);
    let mut scroll = list.scroll.get();
    if list.cursor < scroll {
        scroll = list.cursor;
    } else if list.cursor >= scroll + rows {
        scroll = list.cursor + 1 - rows;
    }
    // A short list sits at the bottom, next to the line.
    scroll = scroll.min(list.shown.len().saturating_sub(rows));
    list.scroll.set(scroll);
    let spot = Spot::Item {
        list: mouse::Own::History,
        offset: scroll,
        len: list.shown.len(),
    };
    hit(inner, spot);
    let text_width = usize::from(inner.width).saturating_sub(1);
    let lines: Vec<Line> = list
        .shown
        .iter()
        .enumerate()
        .skip(scroll)
        .take(rows)
        .map(|(row, &i)| {
            let text = format!(" {}", fit(input.history_entry(i), text_width).trim_end());
            if row == list.cursor {
                Line::styled(text, highlight(true))
            } else {
                Line::raw(text)
            }
        })
        .collect();
    frame.render_widget(Clear, rect);
    frame.render_widget(
        Paragraph::new(lines)
            .block(block)
            .style(Style::new().fg(t.text).bg(t.background)),
        rect,
    );
}

/// The context menu (right button, Menu key, Shift+F10), with its corner
/// at `menu.at`, moved up and left as needed to stay on the screen. Each
/// line has its key on the right.
fn draw_context_menu(frame: &mut Frame, menu: &app::ContextMenu) {
    let screen = frame.area();
    let label_w = |l: &app::MenuLine| match l {
        app::MenuLine::Run { label, key, .. } => label.chars().count() + key.chars().count() + 4,
        app::MenuLine::Title(t) => t.chars().count() + 2,
        app::MenuLine::Separator => 0,
    };
    let inner_w = menu.lines.iter().map(label_w).max().unwrap_or(10).max(16);
    let width = (inner_w as u16 + 2).min(screen.width);
    let height = (menu.lines.len() as u16 + 2).min(screen.height);
    let x = menu.at.0.min(screen.right().saturating_sub(width));
    // Below the row clicked, or above it when there is no room.
    let below = menu.at.1.saturating_add(1);
    let y = if below + height <= screen.bottom() {
        below
    } else {
        menu.at.1.saturating_sub(height).max(screen.y)
    };
    let area = Rect::new(x, y, width, height).intersection(screen);
    let t = theme();
    let inner_w = usize::from(area.width.saturating_sub(2));
    let lines: Vec<Line> = menu
        .lines
        .iter()
        .enumerate()
        .map(|(i, line)| match line {
            app::MenuLine::Run { label, key, .. } => {
                let pad = inner_w.saturating_sub(label.chars().count() + key.chars().count() + 3);
                let text = format!(" {label}{} ", " ".repeat(pad));
                let mut spans = vec![
                    Span::raw(text),
                    Span::styled(key.clone(), Style::new().fg(t.key)),
                ];
                spans.push(Span::raw(" "));
                let line = Line::from(spans);
                if i == menu.selected {
                    line.style(highlight(true))
                } else {
                    line
                }
            }
            app::MenuLine::Title(title) => Line::styled(
                format!(" {title}"),
                Style::new().fg(t.dim).add_modifier(Modifier::BOLD),
            ),
            app::MenuLine::Separator => {
                Line::styled("─".repeat(inner_w), Style::new().fg(t.border))
            }
        })
        .collect();
    frame.render_widget(Clear, area);
    frame.render_widget(
        Paragraph::new(lines)
            .block(panel("", true))
            .style(Style::new().fg(t.text).bg(t.background)),
        area,
    );
    // Over everything: a click off the menu only closes it.
    hit(screen, Spot::Outside);
    hit(area, Spot::Scroll);
    let spot = Spot::Item {
        list: mouse::Own::Menu,
        offset: 0,
        len: menu.lines.len(),
    };
    hit(Block::bordered().inner(area), spot);
}

/// The seeK box (K / Ctrl+K): the results, or what to type, or why nothing
/// was found; where it looks; and the line typed.
/// Footer during Copy/Move/Delete: current file and progress bar,
/// or the conflict question with the size and date of both files, after
/// `lead` (the root badge, [`root_lead`]).
fn op_lines(op: &Operation, lead: Vec<Span<'static>>, width: u16) -> Vec<Line<'static>> {
    let bold = Style::new().add_modifier(Modifier::BOLD);
    let name = |p: &std::path::Path| {
        p.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    };

    let first = match &op.conflict {
        Some(c) => Line::from(vec![
            Span::styled(
                format!("{} already exists. Overwrite? ", name(&c.dst)),
                bold,
            ),
            key("Y"),
            Span::raw("es  "),
            key("N"),
            Span::raw("o  "),
            key("A"),
            Span::raw("ll  "),
            key("S"),
            Span::raw("kip all  "),
            key("Esc"),
            Span::raw(" cancel"),
        ]),
        None => Line::from(vec![
            Span::styled(
                format!(
                    "{} {} of {}: ",
                    if op.to_trash {
                        "Trashing"
                    } else {
                        op.verb.unwrap_or(op.kind.verb())
                    },
                    (op.done_files + op.skipped + op.errors.len() + 1).min(op.total_files()),
                    op.total_files()
                ),
                bold,
            ),
            Span::raw(op.current().map(name).unwrap_or_default()),
        ]),
    };

    if let Some(c) = &op.conflict {
        let mut question = lead;
        question.extend(first.spans);
        return vec![Line::from(question), conflict_facts(c)];
    }

    const BAR: usize = 30;
    let fraction = if op.total_bytes == 0 {
        0.0
    } else {
        op.done_bytes as f64 / op.total_bytes as f64
    };
    let filled = ((fraction * BAR as f64) as usize).min(BAR);
    let estimate = op.estimate();
    let rate = estimate
        .and_then(|e| e.rate)
        .map(|r| format!("{}/s  ", crate::usage::size(r)));
    let left = estimate.map(|e| format!("{} left   ", crate::ops::pace::clock(e.left)));
    let second = |rate: Option<&String>, left: Option<&String>| {
        Line::from(vec![
            Span::raw(format!("{:9}", "")),
            Span::styled("█".repeat(filled), Style::new().fg(theme().key)),
            Span::styled("░".repeat(BAR - filled), Style::new().fg(theme().dim)),
            Span::raw(format!(
                " {:>3}%  {} of {} bytes   {}{}",
                (fraction * 100.0) as u32,
                fmt_num(op.done_bytes),
                fmt_num(op.total_bytes),
                rate.map_or("", |s| s),
                left.map_or("", |s| s),
            )),
            key("Esc"),
            Span::raw(" cancel"),
        ])
    };
    // On a narrow screen the rate goes first and then the time left, so
    // the line is never longer than it was without them.
    let second = [
        second(rate.as_ref(), left.as_ref()),
        second(None, left.as_ref()),
    ]
    .into_iter()
    .find(|line| line.width() <= width as usize)
    .unwrap_or_else(|| second(None, None));
    vec![first, second]
}

/// "new: 3 bytes, 2026-10-12 13:02   existing: 16 bytes, 2026-09-30 08:15
/// (older, larger)": what is being copied against what is already there.
fn conflict_facts(c: &Conflict) -> Line<'static> {
    use std::cmp::Ordering::*;
    let facts = |f: &Facts| {
        let date = f.modified.map_or_else(|| "date unknown".into(), fmt_time);
        format!("{} bytes, {date}", fmt_num(f.size))
    };
    let when = match (c.existing.modified, c.new.modified) {
        (Some(existing), Some(new)) => match existing.cmp(&new) {
            Greater => "newer",
            Less => "older",
            Equal => "same date",
        },
        _ => "date unknown",
    };
    let size = match c.existing.size.cmp(&c.new.size) {
        Greater => "larger",
        Less => "smaller",
        Equal => "same size",
    };
    Line::from(vec![
        Span::raw(format!("{:9}", "")),
        Span::styled("new: ", Style::new().fg(theme().dim)),
        Span::raw(format!("{}   ", facts(&c.new))),
        Span::styled("existing: ", Style::new().fg(theme().dim)),
        Span::raw(format!("{} ", facts(&c.existing))),
        Span::styled(
            format!("({when}, {size})"),
            Style::new().add_modifier(Modifier::BOLD),
        ),
    ])
}

/// Before a word of `menu_words` that has no key: it is only named.
const NO_KEY: char = '~';

/// XTree-style menu line: the key of each word is the first uppercase
/// letter ("Copy" → C, "eXecute" → X). A word after [`NO_KEY`] has none.
fn menu_words(title: &str, words: &[&str]) -> Line<'static> {
    let mut spans = vec![Span::styled(
        format!("{title:<9}"),
        Style::new().add_modifier(Modifier::BOLD),
    )];
    spans.push(entry_end());
    for word in words {
        if let Some(plain) = word.strip_prefix(NO_KEY) {
            spans.push(Span::raw(format!("{plain} ")));
            spans.push(word_end());
            continue;
        }
        let (at, c) = word
            .char_indices()
            .find(|(_, c)| c.is_uppercase())
            .unwrap_or((0, word.chars().next().unwrap_or(' ')));
        let after = at + c.len_utf8();
        if at > 0 {
            spans.push(Span::raw(word[..at].to_string()));
        }
        spans.push(key(&word[at..after]));
        spans.push(Span::raw(format!("{} ", &word[after..])));
        spans.push(word_end());
    }
    Line::from(spans)
}

/// Configuration screen: the page's options, with letter, description and
/// value; with F4, the theme list on top.
fn draw_settings(frame: &mut Frame, s: &Settings) {
    let [header, body, menu] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(3),
        Constraint::Length(2),
    ])
    .areas(frame.area());
    let bold = Style::new().add_modifier(Modifier::BOLD);
    let (title, items) = settings::PAGES[s.page];

    frame.render_widget(
        Line::from(vec![
            Span::styled("Xylem configuration", bold),
            Span::raw(format!(
                "   page {} of {}: {title}",
                s.page + 1,
                settings::PAGES.len()
            )),
            Span::styled(
                if s.dirty() { "   (modified)" } else { "" },
                Style::new().fg(theme().message),
            ),
        ]),
        header,
    );

    let block = panel(format!(" {title} "), true);
    let inner = block.inner(body);
    frame.render_widget(block, body);
    hit(body, Spot::Scroll);
    if s.editing.is_none() && s.picker.is_none() {
        let spot = Spot::Item {
            list: mouse::Own::Settings,
            offset: 0,
            len: items.len(),
        };
        hit(inner, spot);
    }
    let width = inner.width as usize;
    let mut lines: Vec<Line> = items
        .iter()
        .enumerate()
        .map(|(i, (letter, label, opt))| {
            let value = opt.value(&s.config);
            let fill = width.saturating_sub(label.chars().count() + value.chars().count() + 8);
            let line = Line::from(vec![
                Span::raw("  "),
                key(&letter.to_string()),
                Span::raw(format!("  {label} {} ", ".".repeat(fill))),
                Span::styled(value, bold),
            ]);
            if i == s.selected {
                line.style(highlight(true))
            } else {
                line
            }
        })
        .collect();
    lines.push(Line::default());
    lines.push(Line::from(vec![
        Span::raw("  Theme: "),
        Span::styled(s.config.theme.clone(), bold),
        Span::styled("  (F4 to choose)", Style::new().fg(theme().dim)),
    ]));
    if items.get(s.selected).map(|item| item.2) == Some(settings::Opt::GitTrusted) {
        lines.push(Line::default());
        for text in [
            "  DANGER: in these folders, just walking into a repository lets Git",
            "  run what it names (hooks, filters, external diffs). Never extract",
            "  or download anything from others there.",
        ] {
            lines.push(Line::styled(text, Style::new().fg(theme().error)));
        }
    }
    frame.render_widget(Paragraph::new(lines), inner);

    if let Some(picker) = &s.picker {
        let height = (config::THEMES.len() + 2) as u16;
        let area = Rect {
            x: inner.x + 4,
            y: inner.y + 1,
            width: 30.min(inner.width.saturating_sub(4)),
            height: height.min(inner.height),
        }
        .intersection(inner);
        let items: Vec<ListItem> = config::THEMES
            .iter()
            .map(|(name, _)| ListItem::new(format!(" {name}")))
            .collect();
        let mut state = ListState::default().with_selected(Some(picker.index));
        frame.render_widget(Clear, area);
        frame.render_stateful_widget(
            List::new(items)
                .block(panel(" Theme ", true))
                .style(Style::new().fg(theme().text).bg(theme().background))
                .highlight_style(highlight(true)),
            area,
            &mut state,
        );
        let spot = Spot::Item {
            list: mouse::Own::Theme,
            offset: state.offset(),
            len: config::THEMES.len(),
        };
        hit(Block::bordered().inner(area), spot);
    }

    let lines = if let Some((opt, input)) = &s.editing {
        let label = match opt {
            settings::Opt::Opener => "Open with: ",
            settings::Opt::BinaryEditor => "Binary editor: ",
            settings::Opt::GitTrusted => "Trusted Git folders: ",
            _ => "Editor: ",
        };
        let hint = match (&s.message, opt) {
            (Some(message), _) => message.as_str(),
            (None, settings::Opt::GitTrusted) => "; between folders, empty = trust none",
            (None, _) => "empty = default",
        };
        let col = menu.x + (label.len() + input.cursor) as u16;
        frame.set_cursor_position((col.min(menu.right().saturating_sub(1)), menu.y));
        let start = menu.x + label.len() as u16;
        hit(
            Rect::new(menu.x, menu.y, menu.width, 1),
            Spot::Prompt { start },
        );
        vec![
            Line::from(vec![
                Span::styled(label, bold),
                Span::raw(input.text.clone()),
            ]),
            menu_line("", &[("Enter", "accept"), ("Esc", "cancel"), ("", hint)]),
        ]
    } else if s.picker.is_some() {
        vec![
            menu_line(
                "THEME",
                &[("↑↓", "preview"), ("Enter", "choose"), ("Esc", "cancel")],
            ),
            Line::default(),
        ]
    } else {
        let first = match &s.message {
            Some(m) => Line::styled(
                m.clone(),
                Style::new()
                    .fg(theme().message)
                    .add_modifier(Modifier::BOLD),
            ),
            None => menu_line(
                "CONFIG",
                &[
                    ("A-Z", "change"),
                    ("↑↓ Enter", "select/change"),
                    ("PgUp/PgDn 1-5", "page"),
                    ("F4", "theme"),
                ],
            ),
        };
        vec![first, menu_line("", &[("F3", "save"), ("Esc", "cancel")])]
    };
    let lines: Vec<_> = lines
        .into_iter()
        .map(|l| fit_menu(l, menu.width as usize))
        .collect();
    render_footer(frame, lines, menu, KeyModifiers::NONE);
}

fn draw_bookmarks(frame: &mut Frame, app: &App, view: &BookmarksView) {
    let [header, body, menu] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(3),
        Constraint::Length(2),
    ])
    .areas(frame.area());
    let bold = Style::new().add_modifier(Modifier::BOLD);

    frame.render_widget(
        Line::from(vec![
            Span::styled("Xylem bookmarks", bold),
            Span::raw(format!(
                "   {} bookmark{}",
                app.bookmarks.len(),
                if app.bookmarks.len() == 1 { "" } else { "s" }
            )),
        ]),
        header,
    );

    let title = if view.pick {
        " Bookmarks: choose a place for the prompt (F11) "
    } else {
        " Directory Bookmarks (Alt+B / F11) "
    };
    let block = panel(title, true);
    let inner = block.inner(body);
    frame.render_widget(block, body);
    hit(body, Spot::Scroll);

    let home = platform::home_dir();
    let format_path = |p: &std::path::Path| -> String {
        if let Some(h) = &home
            && let Ok(rel) = p.strip_prefix(h)
        {
            format!("~/{}", rel.display())
        } else {
            p.display().to_string()
        }
    };
    // Where a bookmark goes, always shown next to its name: the folder, or
    // the address of a remote one.
    let place = |bm: &crate::state::Bookmark| match bm.address() {
        Some(address) => address.to_string(),
        None => format_path(&bm.path),
    };

    let mut lines: Vec<Line> = Vec::new();
    if app.bookmarks.is_empty() {
        lines.push(Line::default());
        lines.push(Line::from(Span::styled(
            "  No bookmarks defined yet.",
            bold,
        )));
        lines.push(Line::default());
        if view.pick {
            lines.push(Line::from(vec![
                Span::raw("  "),
                key("Ctrl+F11"),
                Span::raw(" saves the current directory as one, once this prompt is closed."),
            ]));
        } else {
            lines.push(Line::from(vec![
                Span::raw("  Press "),
                key("Ins"),
                Span::raw(", "),
                key("+"),
                Span::raw(" or "),
                key("m"),
                Span::raw(" to bookmark the current directory:"),
            ]));
            lines.push(Line::from(vec![
                Span::raw("    "),
                Span::styled(
                    format_path(&app.current_path()),
                    Style::new().fg(theme().key).add_modifier(Modifier::BOLD),
                ),
            ]));
        }
    } else {
        // "▶ [k] " before each one.
        let width = (inner.width as usize).saturating_sub(6);
        let labels: Vec<Option<String>> = app.bookmarks.values().map(|b| b.label()).collect();
        // The names in a column, which never takes more than half the line:
        // the place always shows, cut at the end if it must be.
        let name_width = labels
            .iter()
            .flatten()
            .map(|l| l.chars().count())
            .max()
            .map_or(0, |w| w.min(width / 2));
        let spot = Spot::Item {
            list: mouse::Own::Bookmarks,
            offset: 0,
            len: app.bookmarks.len(),
        };
        hit(inner, spot);
        for (i, ((k, bm), label)) in app.bookmarks.iter().zip(&labels).enumerate() {
            let missing = view.missing.contains(k);
            let cursor = if i == view.selected { "▶ " } else { "  " };
            let mut spans = vec![Span::raw(cursor), key(&format!("[{k}]")), Span::raw(" ")];
            let mut room = width;
            if name_width > 0 {
                let name = label.as_deref().unwrap_or("");
                spans.push(Span::styled(fit(name, name_width), bold));
                spans.push(Span::raw("  "));
                room = room.saturating_sub(name_width + 2);
            }
            let status = if missing { " [not found]" } else { "" };
            let place = place(bm);
            let place_width = room.saturating_sub(status.chars().count());
            spans.push(Span::raw(if place.chars().count() > place_width {
                fit(&place, place_width)
            } else {
                place
            }));
            if missing {
                spans.push(Span::styled(status, Style::new().fg(theme().message)));
            }
            let line = Line::from(spans);
            if i == view.selected {
                lines.push(line.style(highlight(true)));
            } else {
                lines.push(line);
            }
        }
        lines.push(Line::default());
        lines.push(Line::from(vec![
            Span::styled("  Current directory: ", bold),
            Span::raw(format_path(&app.current_path())),
        ]));
    }

    frame.render_widget(Paragraph::new(lines), inner);

    // The name of a bookmark is typed here, over the list.
    if let Some(prompt) = app.prompt.as_ref().filter(|p| p.is_bookmark_name()) {
        let lines = prompt_lines(frame, prompt, menu, Vec::new());
        render_footer(frame, lines, menu, KeyModifiers::NONE);
        return;
    }
    let keys: &[(&str, &str)] = if view.pick {
        &[
            ("Enter / key", "put it in the prompt"),
            ("↑↓ / j k", "navigate"),
            ("Esc", "back"),
        ]
    } else {
        &[
            ("Enter / key", "jump"),
            ("F2", "name"),
            ("Ins / +", "add current dir"),
            ("Del / d", "remove"),
            ("↑↓ / j k", "navigate"),
            ("Esc", "exit"),
        ]
    };
    let line = fit_menu(menu_line("", keys), menu.width as usize);
    render_footer(frame, vec![line], menu, KeyModifiers::NONE);
}

/// Alt+N in seeK: the indexes of words and the catalogs of disks, one line
/// each, and what W, F and F2 will act on.
fn draw_indexes(frame: &mut Frame, app: &App, ix: &crate::indexes::Indexes) {
    use crate::indexes::{Detail, What};
    let [header, body, menu] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(3),
        Constraint::Length(3),
    ])
    .areas(frame.area());
    let t = theme();
    let bold = Style::new().add_modifier(Modifier::BOLD);
    let dim = Style::new().fg(t.dim);
    let home = platform::home_dir();
    let show = |p: &std::path::Path| -> String {
        let text = match &home {
            Some(h) if p != h.as_path() && p.starts_with(h) => {
                format!("~/{}", p.strip_prefix(h).unwrap_or(p).display())
            }
            _ => p.display().to_string(),
        };
        crate::bidi::escape(&text)
    };
    frame.render_widget(
        Line::from(vec![
            Span::styled("seeK indexes", bold),
            Span::raw(match ix.entries.len() {
                0 => "   no index kept in Xylem's cache".to_string(),
                1 => "   1 index kept in Xylem's cache".to_string(),
                n => format!("   {n} indexes kept in Xylem's cache"),
            }),
        ]),
        header,
    );
    let block = panel(" Indexes (Alt+N) ", true);
    let inner = block.inner(body);
    frame.render_widget(block, body);
    let width = inner.width as usize;

    let mut lines: Vec<Line> = vec![
        Line::styled(
            "  An index of words makes words and words() answer at once; a catalog of a disk",
            dim,
        ),
        Line::styled(
            "  makes seeK on the whole disk answer in seconds. seeK checks the disk either way.",
            dim,
        ),
        Line::default(),
    ];
    // A job going on shows on its line, or on a line of its own when the
    // index is new.
    let words_job = app
        .index_job
        .as_ref()
        .map(|j| (j.root.clone(), index_progress(j)));
    let disk_job = app.catalog_job.as_ref().map(|j| {
        (
            j.top.clone(),
            format!(
                "Cataloging: {} folders, {} files",
                fmt_num(j.folders() as u64),
                fmt_num(j.files() as u64)
            ),
        )
    });
    let mut rows: Vec<(What, std::path::PathBuf, String, String)> = ix
        .entries
        .iter()
        .map(|e| {
            let busy = match e.what {
                What::Words => words_job.as_ref(),
                What::Disk => disk_job.as_ref(),
            }
            .filter(|(p, _)| *p == e.path)
            .map(|(_, text)| text.clone());
            let detail = busy.unwrap_or_else(|| match &e.detail {
                Detail::Bytes(b) => crate::usage::size(*b),
                Detail::Files(n) => format!("{} files", fmt_num(*n)),
                Detail::Damaged(_) => "damaged: Enter makes it again".into(),
            });
            let made = e.made.map(crate::catalog::date).unwrap_or_default();
            (e.what, e.path.clone(), detail, made)
        })
        .collect();
    for (what, job) in [(What::Words, &words_job), (What::Disk, &disk_job)] {
        if let Some((path, text)) = job
            && ix.position(what, path).is_none()
        {
            rows.push((what, path.clone(), text.clone(), String::new()));
        }
    }
    if rows.is_empty() {
        lines.push(Line::styled("  No index yet: W, F or F2 makes one.", bold));
    }
    for (i, (what, path, detail, made)) in rows.iter().enumerate() {
        let label = match what {
            What::Words => "Words of the files",
            What::Disk => "Files of the disk ",
        };
        let selected = i == ix.selected && i < ix.entries.len();
        let cursor = if selected { "▶ " } else { "  " };
        let right = format!("  {detail:>18}  {made:<16}");
        let room = width.saturating_sub(2 + label.len() + 2 + right.chars().count());
        let line = Line::from(vec![
            Span::raw(cursor),
            Span::styled(label, bold),
            Span::raw("  "),
            Span::raw(format!("{:<room$}", fit_tail(&show(path), room))),
            Span::raw(right),
        ]);
        lines.push(if selected {
            line.style(highlight(true))
        } else {
            line
        });
    }
    frame.render_widget(Paragraph::new(lines), inner);

    // The footer: a question, else what each key acts on, written out.
    let footer = if let Some(confirm) = &app.confirm {
        vec![
            Line::styled(confirm.question.clone(), bold),
            menu_words("", confirm.options),
        ]
    } else if app.index_job.is_some() || app.catalog_job.is_some() {
        vec![
            Line::styled(
                app.message.clone().unwrap_or_default(),
                Style::new().fg(t.message),
            ),
            menu_line("", &[("Esc", "stop: what was done stays")]),
        ]
    } else {
        // The two paths share what the words around them leave.
        let fixed = "  W words of    F files of the disk  ".len();
        let room = ((menu.width as usize).saturating_sub(fixed) / 2).max(10);
        let origin = fit_tail(&show(&ix.origin), room);
        let top = fit_tail(&show(&crate::disk_walk::top_of(&ix.origin)), room);
        let make = format!("words of {origin}");
        let disk = format!("files of the disk {top}");
        let first = fit_menu(
            menu_line("", &[("W", make.as_str()), ("F", disk.as_str())]),
            menu.width as usize,
        );
        let second = fit_menu(
            menu_line(
                "",
                &[
                    ("F2", "words of another folder"),
                    ("Enter", "update"),
                    ("Del", "delete"),
                    ("Esc", "back to seeK"),
                    ("F1", "help"),
                ],
            ),
            menu.width as usize,
        );
        vec![
            Line::styled(
                app.message.clone().unwrap_or_default(),
                Style::new().fg(t.message),
            ),
            first,
            second,
        ]
    };
    render_footer(frame, footer, menu, KeyModifiers::NONE);
}

/// Alt+V, S: the Scan, its categories with their counts, or the hits of one.
fn draw_scan(frame: &mut Frame, app: &App, view: &app::ScanView) {
    let [header, body, menu] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(3),
        Constraint::Length(2),
    ])
    .areas(frame.area());
    let bold = Style::new().add_modifier(Modifier::BOLD);
    let t = theme();
    let width = usize::from(header.width);
    let folders = if view.folders == 1 {
        "folder"
    } else {
        "folders"
    };
    let files = if view.files == 1 { "file" } else { "files" };
    frame.render_widget(
        Line::from(vec![
            Span::styled("Xylem scan   ", bold),
            Span::raw(fit(
                &format!(
                    "{}: {} {files}, {} {folders}",
                    view.what,
                    fmt_num(view.files as u64),
                    fmt_num(view.folders as u64)
                ),
                width.saturating_sub(13),
            )),
        ]),
        header,
    );
    let block = panel(" Scan (Alt+V) ", true);
    let inner = block.inner(body);
    frame.render_widget(block, body);
    let room = usize::from(inner.width);
    let rows = usize::from(inner.height);
    let mut lines: Vec<Line> = Vec::new();

    if let Some((cat, found)) = view.open_hits() {
        lines.push(Line::styled(
            fit(
                &format!(" {} ({})", cat.title(), fmt_num(found.count() as u64)),
                room,
            ),
            bold,
        ));
        let list_rows = rows.saturating_sub(2);
        let top = view.hit.saturating_sub(list_rows.saturating_sub(1));
        let path_w = (room.saturating_sub(4) * 3 / 5).max(10);
        for (i, hit) in found.hits.iter().enumerate().skip(top).take(list_rows) {
            let cursor = if i == view.hit { "▶ " } else { "  " };
            let mut path = hit.path.display().to_string();
            if hit.dir {
                path.push('/');
            }
            let why_w = room.saturating_sub(path_w + 4);
            let line = Line::from(vec![
                Span::raw(cursor),
                Span::raw(pad(&fit_tail(&path, path_w), path_w)),
                Span::raw("  "),
                Span::styled(fit(&hit.why, why_w), Style::new().fg(t.message)),
            ]);
            lines.push(if i == view.hit {
                line.style(highlight(true))
            } else {
                line
            });
        }
        if found.more > 0 {
            lines.push(Line::styled(
                format!("  ... and {} more, not listed", fmt_num(found.more as u64)),
                Style::new().fg(t.dim),
            ));
        }
    } else {
        lines.push(Line::default());
        for (i, (cat, found)) in view.found.iter().enumerate() {
            let cursor = if i == view.selected { "▶ " } else { "  " };
            let count = found.count();
            let count_style = if count > 0 {
                Style::new().fg(t.error).add_modifier(Modifier::BOLD)
            } else {
                Style::new().fg(t.dim)
            };
            let line = Line::from(vec![
                Span::raw(cursor),
                Span::styled(format!("{:>7}", fmt_num(count as u64)), count_style),
                Span::raw("  "),
                Span::raw(fit(cat.title(), room.saturating_sub(11))),
            ]);
            lines.push(if i == view.selected {
                line.style(highlight(true))
            } else {
                line
            });
            if let Some(note) = &found.note {
                lines.push(Line::styled(
                    fit(&format!("           {note}"), room),
                    Style::new().fg(t.dim),
                ));
            }
        }
        lines.push(Line::default());
        if let Some(job) = &view.job {
            lines.push(Line::styled(
                format!(
                    "  Looking at the disk: {} of {}... (Esc stops)",
                    fmt_num(job.done() as u64),
                    fmt_num(job.total as u64)
                ),
                Style::new().fg(t.message),
            ));
        } else if let Some((done, total)) = view.stopped {
            lines.push(Line::styled(
                format!(
                    "  Stopped: {} of {} looked at on the disk; R scans again",
                    fmt_num(done as u64),
                    fmt_num(total as u64)
                ),
                Style::new().fg(t.message),
            ));
        }
        lines.push(Line::styled(
            fit(
                "  Not an antivirus: the Scan points at what deserves a look, \
                 and does not say the rest is safe.",
                room,
            ),
            Style::new().fg(t.dim),
        ));
    }
    frame.render_widget(Paragraph::new(lines), inner);

    if let Some(message) = &app.message {
        let [msg, keys] =
            Layout::vertical([Constraint::Length(1), Constraint::Length(1)]).areas(menu);
        frame.render_widget(
            Line::styled(
                fit(message, usize::from(msg.width)),
                Style::new().fg(t.message),
            ),
            msg,
        );
        let line = fit_menu(menu_line("", &scan_keys(view)), keys.width as usize);
        render_footer(frame, vec![line], keys, KeyModifiers::NONE);
        return;
    }
    let line = fit_menu(menu_line("", &scan_keys(view)), menu.width as usize);
    render_footer(frame, vec![line], menu, KeyModifiers::NONE);
}

/// Alt+V, T: the Timeline, a histogram of the list by date.
fn draw_timeline(frame: &mut Frame, app: &App, view: &app::TimelineView) {
    let [header, body, menu] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(8),
        Constraint::Length(2),
    ])
    .areas(frame.area());
    let bold = Style::new().add_modifier(Modifier::BOLD);
    let t = theme();
    let line = &view.line;
    let files = if line.files() == 1 { "file" } else { "files" };
    frame.render_widget(
        Line::from(vec![
            Span::styled("Xylem timeline   ", bold),
            Span::raw(fit(
                &format!(
                    "{}: {} {files} with a date",
                    view.what,
                    fmt_num(line.files() as u64)
                ),
                usize::from(header.width).saturating_sub(17),
            )),
        ]),
        header,
    );
    let what = if view.bytes { "bytes" } else { "files" };
    let block = panel(
        format!(" Timeline (Alt+V): by {}, {what} ", line.scale.name()),
        true,
    );
    let inner = block.inner(body);
    frame.render_widget(block, body);
    let cols = usize::from(inner.width.saturating_sub(2));
    let n = line.bars.len().max(1);
    let bar_w = (cols / n).clamp(1, 4);
    let visible = (cols / bar_w).max(1);
    let mut offset = view.offset.get().min(n.saturating_sub(1));
    if view.cursor < offset {
        offset = view.cursor;
    } else if view.cursor >= offset + visible {
        offset = view.cursor + 1 - visible;
    }
    view.offset.set(offset);
    let shown: Vec<usize> = (offset..(offset + visible).min(line.bars.len())).collect();
    let value = |i: usize| {
        let b = &line.bars[i];
        if view.bytes { b.bytes } else { b.files }
    };
    let max = (0..line.bars.len()).map(value).max().unwrap_or(0).max(1);
    let chart_h = usize::from(inner.height).saturating_sub(5).max(2);
    let (a, b) = view.chosen();

    let mut lines: Vec<Line> = Vec::new();
    let (sum_files, sum_bytes) = view.chosen_sum();
    let file_word = if sum_files == 1 { "file" } else { "files" };
    lines.push(Line::from(vec![
        Span::raw(" "),
        Span::styled(view.chosen_label(), bold),
        Span::raw(format!(
            ": {} {file_word}, {}",
            fmt_num(sum_files),
            crate::usage::size(sum_bytes)
        )),
    ]));
    lines.push(Line::default());
    // The classic Windows console's font has only the half (`usage::fine_blocks`).
    const EIGHTHS: [char; 9] = [' ', '▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    const HALVES: [char; 9] = [' ', ' ', ' ', ' ', '▄', '▄', '▄', '▄', '█'];
    let blocks = if crate::usage::fine_blocks() {
        EIGHTHS
    } else {
        HALVES
    };
    for row in (0..chart_h).rev() {
        let mut spans = vec![Span::raw(" ")];
        for &i in &shown {
            let v = value(i);
            let mut eighths = (v as u128 * chart_h as u128 * 8).div_ceil(max as u128) as usize;
            if v > 0 {
                eighths = eighths.max(1);
            }
            let fill = eighths.saturating_sub(row * 8).min(8);
            let cell: String = std::iter::repeat_n(blocks[fill], bar_w.saturating_sub(1).max(1))
                .chain((bar_w > 1).then_some(' '))
                .collect();
            let edge = line.bars[i].span != crate::timeline::Span::Older
                && line.bars[i].span != crate::timeline::Span::Future;
            let style = if i >= a && i <= b {
                Style::new().fg(t.key).add_modifier(Modifier::BOLD)
            } else if edge {
                Style::new().fg(t.bar_mid)
            } else {
                Style::new().fg(t.message)
            };
            spans.push(Span::styled(cell, style));
        }
        lines.push(Line::from(spans));
    }
    // The cursor under its bar, and the marks of the axis where they fit.
    let mut cursor_row = String::from(" ");
    for &i in &shown {
        let mark = if i == view.cursor { '▲' } else { ' ' };
        cursor_row.push(mark);
        cursor_row.extend(std::iter::repeat_n(' ', bar_w - 1));
    }
    lines.push(Line::styled(cursor_row, Style::new().fg(t.key)));
    let mut axis: Vec<char> = vec![' '; cols + 1];
    let mut free = 0;
    for (k, &i) in shown.iter().enumerate() {
        let x = 1 + k * bar_w;
        let tick = line.tick(i);
        if x >= free && x + tick.chars().count() <= axis.len() {
            for (j, c) in tick.chars().enumerate() {
                axis[x + j] = c;
            }
            free = x + tick.chars().count() + 2;
        }
    }
    lines.push(Line::styled(
        axis.into_iter().collect::<String>(),
        Style::new().fg(t.dim),
    ));
    if line.undated > 0 {
        lines.push(Line::styled(
            format!(
                " {} files have no date and are not in the chart",
                fmt_num(line.undated)
            ),
            Style::new().fg(t.dim),
        ));
    }
    frame.render_widget(Paragraph::new(lines), inner);

    let keys: &[(&str, &str)] = &[
        ("Enter", "list them"),
        ("← →", "move"),
        ("Shift+← →", "range"),
        ("+ -", "scale"),
        ("B", "files/bytes"),
        ("Esc", "back"),
    ];
    if let Some(message) = &app.message {
        let [msg, keys_area] =
            Layout::vertical([Constraint::Length(1), Constraint::Length(1)]).areas(menu);
        frame.render_widget(
            Line::styled(
                fit(message, usize::from(msg.width)),
                Style::new().fg(t.message),
            ),
            msg,
        );
        let line = fit_menu(menu_line("", keys), keys_area.width as usize);
        render_footer(frame, vec![line], keys_area, KeyModifiers::NONE);
        return;
    }
    let line = fit_menu(menu_line("", keys), menu.width as usize);
    render_footer(frame, vec![line], menu, KeyModifiers::NONE);
}

fn scan_keys(view: &app::ScanView) -> Vec<(&'static str, &'static str)> {
    if view.open.is_some() {
        vec![
            ("Enter", "go to it in the list"),
            ("V", "view"),
            ("↑↓", "move"),
            ("Esc", "categories"),
        ]
    } else if view.running() {
        vec![("Enter", "list"), ("↑↓", "move"), ("Esc", "stop")]
    } else {
        vec![
            ("Enter", "list"),
            ("↑↓", "move"),
            ("R", "scan again"),
            ("Esc", "back"),
        ]
    }
}

/// The help key to show in the footer: F1, unless the terminal is one of
/// those that keep F1 for their own help (VTE: GNOME Terminal, Ptyxis,
/// Terminator, Tilix) and Alt+H also opens it.
fn help_key(app: &App) -> String {
    let alt_h = KeyEvent::new(KeyCode::Char('h'), KeyModifiers::ALT);
    let vte = std::env::var_os("VTE_VERSION").is_some();
    if vte && app.keymap.lookup(alt_h, app.focus) == Some(Command::Help) {
        "Alt+H".into()
    } else {
        app.keymap
            .key_for(Command::Help)
            .unwrap_or_else(|| "F1".into())
    }
}

/// The help (F1 / Alt+H): a topic of the manual, with its links.
fn draw_help(frame: &mut Frame, help: &mut Help) {
    let [header, body, menu] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(1),
        Constraint::Length(2),
    ])
    .areas(frame.area());
    frame.render_widget(
        Line::from(vec![
            Span::styled("Help: ", Style::new().fg(theme().key)),
            Span::styled(help.title(), Style::new().add_modifier(Modifier::BOLD)),
            Span::styled(
                format!("  [{} · {}]", help.lang, help::language_label(&help.lang)),
                Style::new().fg(theme().dim),
            ),
        ]),
        header,
    );

    let block = panel("", true);
    let inner = block.inner(body);
    frame.render_widget(block, body);
    hit(body, Spot::Scroll);
    help.height = inner.height as usize;
    let selected = help.selected;
    // Laying out the page first: it may scroll to a section.
    help.page(inner.width as usize);
    let scroll = help.scroll;
    let page = help.page(inner.width as usize);
    let total = page.lines.len();
    let style = |kind: help::Kind| match kind {
        help::Kind::Text => Style::new(),
        help::Kind::Heading => Style::new().fg(theme().key).add_modifier(Modifier::BOLD),
        help::Kind::Strong => Style::new().add_modifier(Modifier::BOLD),
        help::Kind::Code => Style::new().fg(theme().key),
        help::Kind::Link(id) if Some(id) == selected => highlight(true),
        help::Kind::Link(_) => Style::new().add_modifier(Modifier::UNDERLINED),
    };
    let lines: Vec<Line> = page
        .lines
        .iter()
        .skip(scroll)
        .take(inner.height as usize)
        .map(|pieces| {
            Line::from(
                pieces
                    .iter()
                    .map(|p| Span::styled(p.text.clone(), style(p.kind)))
                    .collect::<Vec<_>>(),
            )
        })
        .collect();
    // Each link a spot, where it is on screen.
    for (row, pieces) in page
        .lines
        .iter()
        .skip(scroll)
        .take(inner.height as usize)
        .enumerate()
    {
        let mut x = 0u16;
        for p in pieces {
            let width = Line::raw(p.text.as_str()).width() as u16;
            if let help::Kind::Link(id) = p.kind {
                let area = Rect::new(inner.x + x, inner.y + row as u16, width, 1);
                hit(area.intersection(inner), Spot::Link(id));
            }
            x = x.saturating_add(width);
        }
    }
    frame.render_widget(Paragraph::new(lines), inner);

    let percent = ((scroll + inner.height as usize).min(total.max(1)) * 100) / total.max(1);
    let keys = |pairs: &[(&str, &str)]| {
        let mut spans = vec![Span::raw(format!("{:9}", ""))];
        for (k, what) in pairs {
            spans.push(key(k));
            spans.push(Span::raw(format!(" {what}   ")));
        }
        Line::from(spans)
    };
    render_footer(
        frame,
        vec![
            {
                let mut first = keys(&[
                    ("Tab", "link"),
                    ("Enter", "follow"),
                    ("Backspace", "back"),
                    ("I", "index"),
                    ("K", "keys"),
                    ("L", "lang"),
                    ("Esc", "close"),
                ]);
                first.spans[0] = Span::styled(
                    format!("{:<9}", "HELP"),
                    Style::new().add_modifier(Modifier::BOLD),
                );
                first
            },
            Line::from(Span::styled(
                format!("{:9}{percent}%", ""),
                Style::new().fg(theme().dim),
            )),
        ],
        menu,
        KeyModifiers::NONE,
    );
}

fn draw_viewer(frame: &mut Frame, app: &mut App) {
    let tagged = app
        .tagged_view
        .as_ref()
        .map(|tv| (tv.index + 1, tv.items.len()));
    // Ctrl+D: diff of a changed file (Git on), or back from the diff.
    let diff = app
        .viewer
        .as_ref()
        .is_some_and(|v| v.behind.is_some() || (v.on_disk && app.can_diff(&v.path)));
    let frameless = app.view_only;
    let label = app.view_label.clone();
    let remote = app.remote.clone();
    let Some(v) = &mut app.viewer else { return };
    if v.focused() && app.prompt.is_none() {
        draw_focused_book(frame, v);
        return;
    }
    let [header, body, menu] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(1),
        Constraint::Length(2),
    ])
    .areas(frame.area());
    hit(body, Spot::Scroll);

    let mut title = vec![
        Span::styled("View: ", Style::new().fg(theme().key)),
        // A file of a remote machine: its path there, with its separators.
        Span::raw(label.unwrap_or_else(|| match &remote {
            Some(remote) => remote.display(&v.path),
            None => v.path.to_string_lossy().into_owned(),
        })),
        Span::styled(
            format!("  {} bytes", fmt_num(v.size)),
            Style::new().fg(theme().dim),
        ),
    ];
    // An image of a book: the part of the book it is. The name comes from
    // the book, so nothing in it goes to the screen as it came.
    // A page of a comic: its name in the archive, which came from the file.
    if let Some(name) = v.comic_page_name().filter(|_| v.mode == ViewMode::Image) {
        let name: String = name.chars().take(200).collect();
        title.insert(
            2,
            Span::raw(format!(
                ": {}",
                crate::viewer::table::TableGrid::sanitize_cell(&name)
            )),
        );
    }
    if let Some((_, _, part)) = v.book_picture() {
        let part: String = part.chars().take(200).collect();
        title.insert(
            2,
            Span::raw(format!(
                ": {}",
                crate::viewer::table::TableGrid::sanitize_cell(&part)
            )),
        );
    }
    if let Some((kind, _)) = v.compression {
        title.push(Span::styled(
            format!("  {} → {} bytes", kind.name(), fmt_num(v.data_len())),
            Style::new().fg(theme().dim),
        ));
    }
    if v.charset() != Charset::Utf8 {
        title.push(Span::styled(
            format!("  {}", v.charset().name()),
            Style::new().fg(theme().dim),
        ));
    }
    // The table says what of it is shown: the text's cut is not its own.
    if v.truncated() && v.mode != ViewMode::Table {
        // The hex view shows every byte read: the line budget cuts only
        // the text.
        let shown = if v.partial() {
            // The start, while the table is being read.
            Some(format!("{} KiB", v.data_len() >> 10))
        } else if v.lines_cut() && v.mode == ViewMode::Text {
            Some(format!("{} lines", fmt_num(v.total_lines() as u64)))
        } else if !v.bytes_cut() {
            None
        } else if v.compression.is_some() {
            Some(format!("{} bytes decompressed", fmt_num(v.data_len())))
        } else {
            Some(format!("{} MiB", v.limit() >> 20))
        };
        if let Some(shown) = shown {
            title.push(Span::styled(
                format!("  (showing first {shown})"),
                Style::new().fg(theme().error),
            ));
        }
    }
    if v.rendered_cut() {
        title.push(Span::styled(
            "  (rendered only the start)",
            Style::new().fg(theme().error),
        ));
    }
    if v.mode == ViewMode::Table
        && let Some(cut) = v.table.as_ref().and_then(|t| t.cut.as_ref())
    {
        title.push(Span::styled(
            format!("  ({cut})"),
            Style::new().fg(theme().error),
        ));
    }
    if v.mode == ViewMode::Table
        && let Some(problem) = v
            .table
            .as_ref()
            .and_then(|t| t.window.as_ref())
            .and_then(|w| w.problem.as_ref())
    {
        title.push(Span::styled(
            format!(
                "  ({})",
                crate::viewer::table::TableGrid::sanitize_cell(problem)
            ),
            Style::new().fg(theme().error),
        ));
    }
    if v.text_changed() && v.mode != ViewMode::Table {
        title.push(Span::styled(
            "  (the file changed: R reloads)",
            Style::new().fg(theme().error),
        ));
    }
    if let Some(problem) = v.problem() {
        title.push(Span::styled(
            format!("  ({problem})"),
            Style::new().fg(theme().error),
        ));
    }
    // A picture shows no text for such a character to be in.
    if v.bidi_count() > 0 && !matches!(v.mode, ViewMode::Table | ViewMode::Image) {
        title.push(Span::styled(
            format!(
                "  {} bidirectional control character{} (shown as ·)",
                v.bidi_count(),
                if v.bidi_count() == 1 { "" } else { "s" }
            ),
            Style::new().fg(theme().error),
        ));
    }
    if v.mode == ViewMode::Text
        && let Some(spec) = v.line_filter()
    {
        title.push(Span::styled(
            format!(
                "  [filter {}: {} of {} lines]",
                spec.text,
                fmt_num(v.line_count() as u64),
                fmt_num(v.total_lines() as u64)
            ),
            Style::new().fg(theme().key),
        ));
    }
    if v.mode == ViewMode::Tree
        && let Some(t) = &v.tree
    {
        if t.dups > 0 {
            title.push(Span::styled(
                format!(
                    "  {} repeated key{} (marked dup key)",
                    t.dups,
                    if t.dups == 1 { "" } else { "s" }
                ),
                Style::new().fg(theme().error),
            ));
        }
        if t.cut {
            title.push(Span::styled(
                "  (tree of the start only)",
                Style::new().fg(theme().error),
            ));
        }
    }
    if v.mode == ViewMode::Text && v.ansi_removed() > 0 {
        title.push(Span::styled(
            format!("  [ANSI: {} removed]", v.ansi_removed()),
            Style::new().fg(theme().key),
        ));
    }
    if v.mode == ViewMode::Text && v.following() {
        title.push(Span::styled("  [FOLLOW]", Style::new().fg(theme().key)));
    }
    if v.mode == ViewMode::Text
        && let Some(summary) = v.patch_summary()
    {
        title.push(Span::styled(
            format!("  [{summary}]"),
            Style::new().fg(theme().key),
        ));
    }
    if let Some((i, n)) = tagged {
        title.push(Span::styled(
            if frameless {
                format!("  [file {i} of {n}]")
            } else {
                format!("  [tagged {i} of {n}]")
            },
            Style::new().fg(theme().key),
        ));
    }
    let mode = match v.mode {
        ViewMode::Text => " TEXT ".to_string(),
        ViewMode::Hex => " HEX ".to_string(),
        ViewMode::Dump => " DUMP ".to_string(),
        ViewMode::Strings => " STRINGS ".to_string(),
        ViewMode::Rendered => " RENDERED ".to_string(),
        ViewMode::Image => " PICTURE ".to_string(),
        ViewMode::Tree => v.tree.as_ref().map_or(" TREE ".to_string(), |t| {
            format!(" TREE: {} ", t.format.name())
        }),
        ViewMode::Table => v
            .table
            .as_ref()
            .map_or_else(|| " TABLE ".to_string(), table_frame_title),
    };
    // With no frame to carry it, the header says what the screen is.
    let bare = frameless && frameless_mode(v.mode);
    if bare {
        title.push(Span::styled(
            format!("  {}", mode.trim()),
            Style::new().fg(theme().dim),
        ));
    }
    fit_title_path(&mut title, header.width as usize);
    frame.render_widget(Line::from(title), header);
    match &app.batch_preview {
        Some(preview) => draw_batch_preview(frame, preview, body),
        None => draw_viewer_body(frame, v, mode, body, bare),
    }
    if let (Some(list), Some(grid)) = (&mut v.sheet_list, &v.table) {
        let word = if sheet_word(&v.path) == "table" {
            "Table"
        } else {
            "Sheet"
        };
        let mark = |i: usize| grid.view_mark(i);
        draw_sheet_list(
            frame,
            list,
            &grid.sheets,
            grid.current_sheet,
            &mark,
            word,
            body,
        );
    }
    let (names, current) = v.patch_list_names();
    if let Some(list) = &mut v.patch_list {
        draw_sheet_list(frame, list, &names, current, &|_| "", "File", body);
    }
    if v.reader.as_ref().is_some_and(|r| r.contents.is_some()) {
        let (names, current, marks) = v.contents_names();
        let mark = |i: usize| marks.get(i).copied().unwrap_or("");
        if let Some(list) = v.reader.as_mut().and_then(|r| r.contents.as_mut()) {
            draw_sheet_list(frame, list, &names, current, &mark, "Chapter", body);
        }
    }
    if v.pdf_contents.is_some() {
        let (names, current) = v.pdf_contents_names();
        if let Some(list) = &mut v.pdf_contents {
            draw_sheet_list(frame, list, &names, current, &|_| "", "Chapter", body);
        }
    }
    if let Some((notes, scroll)) = v.reader.as_mut().and_then(|r| r.notes_view.as_mut()) {
        draw_notes(frame, notes, scroll, body);
    }
    if let Some(view) = &mut v.structure_view {
        draw_structure(frame, view, body);
    }
    if let Some((at, row, bytes)) = v.inspected() {
        draw_inspector(frame, at, row, &bytes, body);
    }
    if let (Some(view), Some(grid)) = (&mut v.record_view, &v.table) {
        draw_record(frame, view, grid, body);
    }
    if let Some(guide) = app.prompt.as_ref().and_then(app::Prompt::batch_guide) {
        match &guide.reading {
            Some(reading) => draw_template_reading(frame, reading, body),
            None => draw_batch_guide(frame, guide, body),
        }
    }

    let total = v.line_count().max(1);
    let position = match v.mode {
        ViewMode::Text => format!(
            "Line {} of {}{}",
            fmt_num(v.top_line() as u64 + 1),
            fmt_num(v.total_lines().max(1) as u64),
            // The lines of a big file are still being counted.
            if v.counting_lines() {
                "+ (counting…)"
            } else {
                ""
            }
        ),
        ViewMode::Rendered if v.guide_position().is_some() => {
            v.guide_position().unwrap_or_default()
        }
        ViewMode::Rendered => format!(
            "Line {} of {}",
            fmt_num(v.rendered_line() as u64 + 1),
            fmt_num(v.total_lines().max(1) as u64)
        ),
        ViewMode::Image => {
            let what = v
                .image_info()
                .map(crate::viewer::image::Info::describe)
                .unwrap_or_default();
            // Enlarged: how much, in pixels of the screen for each of the
            // image.
            let view = v.picture_view();
            let what = match v.picture_zoom() {
                Some(percent) if view.width && view.scale.is_none() => {
                    format!("{what}  ·  width {percent}%")
                }
                Some(percent) => format!("{what}  ·  {percent}%"),
                None => what,
            };
            let page = v.comic_page().map(|(n, of)| {
                let part = if v.comic_grid() { "part" } else { "panel" };
                let pages = match (v.comic_right(), v.pdf_page_label()) {
                    (Some(right), _) => format!("pages {n}–{right} of {of}"),
                    // A PDF's own name for its page: `page iv (4 of 320)`.
                    (None, Some(label)) => format!("page {label} ({n} of {of})"),
                    (None, None) => format!("page {n} of {of}"),
                };
                let pages = match v.comic_panel() {
                    Some((p, ps)) => format!("{pages}, {part} {p} of {ps}"),
                    None => pages,
                };
                let mut pages = if v.comic_rtl() {
                    format!("{pages}  ·  right to left")
                } else {
                    pages
                };
                // A PDF turned, cropped or at night says so.
                for word in v.pdf_view_words() {
                    pages.push_str("  ·  ");
                    pages.push_str(&word);
                }
                pages
            });
            match page {
                Some(page) if what.is_empty() => page,
                Some(page) => format!("{page}  ·  {what}"),
                None => what,
            }
        }
        ViewMode::Hex => format!("Offset {:08X}", v.top * viewer::HEX_WIDTH),
        ViewMode::Dump => format!("Offset {:08X}", v.top * viewer::DUMP_WIDTH),
        ViewMode::Strings => {
            let (row, of) = (v.top + 1, v.line_count());
            match of {
                0 => "No runs of text".to_string(),
                _ => format!(
                    "Run {} of {}",
                    fmt_num(row.min(of) as u64),
                    fmt_num(of as u64)
                ),
            }
        }
        ViewMode::Tree => {
            let rows = v.tree.as_ref().map_or(0, |t| t.rows().len());
            format!(
                "Row {} of {}",
                fmt_num(v.tree_cursor as u64 + 1),
                fmt_num(rows.max(1) as u64)
            )
        }
        ViewMode::Table => {
            if let Some(t) = &v.table {
                let cell_col_letter = crate::viewer::tabular_loader::column_letter(t.cursor_col);
                let marked = if t.marked.is_empty() {
                    String::new()
                } else {
                    format!(", {} marked", fmt_num(t.marked.len() as u64))
                };
                let row = t.cursor_file_row();
                let total = t.total_text();
                let matched = if t.active_filter.is_some() {
                    format!(
                        ", match {} of {}",
                        fmt_num((t.cursor_row + 1).min(t.visible_row_count()) as u64),
                        fmt_num(t.visible_row_count() as u64)
                    )
                } else {
                    String::new()
                };
                format!(
                    "Cell {cell_col_letter}{row} (Row {} of {total}{matched}{marked})",
                    fmt_num(row as u64)
                )
            } else {
                "Table".to_string()
            }
        }
    };
    // A table scrolls by its own rows, not the viewer's lines.
    let top = match (&v.table, v.mode) {
        (Some(t), ViewMode::Table) => t.scroll_row,
        _ => v.top,
    };
    let percent = ((top + v.page).min(total) * 100) / total;
    let note = v.note.clone();
    let lines = if let Some(prompt) = &app.prompt {
        prompt_lines(frame, prompt, menu, Vec::new())
    } else if let (Some(_), Some(t)) = (&v.record_view, &v.table) {
        let second = note.unwrap_or_else(|| {
            format!(
                "Record {} of {}",
                fmt_num(t.cursor_file_row() as u64),
                t.total_text()
            )
        });
        vec![
            menu_line(
                "RECORD",
                &[
                    ("← →", "record"),
                    ("↑↓", "field"),
                    ("c", "copy record"),
                    ("C", "numbered"),
                    ("y", "copy field"),
                    ("Esc", "back"),
                ],
            ),
            Line::styled(
                format!("{:9}{second}", ""),
                Style::new().fg(theme().message),
            ),
        ]
    } else if v.structure_view.is_some() {
        vec![menu_line(
            "COLUMNS",
            &[
                ("↑↓ PgUp PgDn", "scroll"),
                ("c", "copy structure"),
                ("Esc", "back"),
            ],
        )]
    } else if v.patch_list.is_some() {
        vec![menu_line(
            "FILES",
            &[
                ("↑↓", "move"),
                ("letters", "narrow the list"),
                ("Enter", "go to"),
                ("Esc", "back"),
            ],
        )]
    } else if v.sheet_list.is_some() {
        let title = format!("{}S", sheet_word(&v.path).to_uppercase());
        vec![menu_line(
            &title,
            &[
                ("↑↓", "move"),
                ("letters", "narrow the list"),
                ("Enter", "open"),
                ("Esc", "back"),
            ],
        )]
    } else if v.reader.as_ref().is_some_and(|r| r.contents.is_some()) || v.pdf_contents.is_some() {
        vec![menu_line(
            "CONTENTS",
            &[
                ("↑↓", "move"),
                ("letters", "narrow the list"),
                ("Enter", "go"),
                ("Esc", "back"),
            ],
        )]
    } else if v.reader.as_ref().is_some_and(|r| r.notes_view.is_some()) {
        vec![menu_line("NOTES", &[("↑↓", "scroll"), ("Esc", "back")])]
    } else if let Some((n, of, _)) = v.book_picture() {
        let first = menu_line(
            "PICTURE",
            &[
                ("+ -", "zoom"),
                ("0", "fit"),
                ("1", "actual size"),
                ("] [", "picture"),
                ("Esc", "book"),
            ],
        );
        let second = match note {
            Some(n) => Line::styled(
                format!("{:9}{n}", ""),
                Style::new()
                    .fg(theme().message)
                    .add_modifier(Modifier::BOLD),
            ),
            None => Line::from(format!("{:9}{position}  ·  {n} of {of}", "")),
        };
        vec![first, second]
    } else if v.reading() {
        let first = menu_line(
            "BOOK",
            &[
                ("Space", "page"),
                ("] [", "chapter"),
                ("Tab", "contents"),
                ("Enter", "notes"),
                ("A", "picture"),
                ("g", "go to %"),
                ("R", "remember"),
                ("I", "report"),
                ("Z", "focus"),
                ("Esc", "close"),
            ],
        );
        let second = match note {
            Some(n) => Line::styled(
                format!("{:9}{n}", ""),
                Style::new()
                    .fg(theme().message)
                    .add_modifier(Modifier::BOLD),
            ),
            None => Line::from(format!(
                "{:9}{}",
                "",
                book_progress_line(v, menu.width as usize)
            )),
        };
        vec![first, second]
    } else if app.batch_preview.is_some() {
        vec![menu_line(
            "BATCH",
            &[
                ("Enter", "write the file"),
                ("Esc", "cancel"),
                ("F1", "help"),
            ],
        )]
    } else {
        // Find, the colors, Wrap, the line numbers and the codepage do
        // nothing in the grid, so a table goes without them. B (Find
        // backward) works as before, but F3 in Find turns the direction.
        let table = v.mode == ViewMode::Table;
        // The other views of the file, each with its key; one that no key
        // reaches straight from here is listed in lower case, with none.
        let views: Vec<String> = v
            .other_views()
            .iter()
            .map(|o| match o.key {
                Some(_) => o.word.to_string(),
                None => format!("{NO_KEY}{}", o.word.to_lowercase()),
            })
            .collect();
        // Nor does a picture have lines to find, color, wrap or number, nor
        // the page of a song.
        let picture = v.mode == ViewMode::Image;
        let song = v.media().is_some() && v.mode == ViewMode::Rendered;
        let mut words: Vec<&str> = if table || picture || song {
            vec![]
        } else {
            vec!["Find"]
        };
        words.extend(views.iter().map(String::as_str));
        if table {
            words.extend(["Goto", "Edit"]);
        } else if picture || song {
            words.push("Edit");
        } else {
            words.extend(["Colors", "Wrap", "#Num", "Goto", "Edit", "cOdepage"]);
        }
        // P plays a song, out of Ctrl+V, where it goes to the previous file.
        if tagged.is_some() {
            words.extend(["Next", "Prev", "Untag"]);
        } else if v.media().is_some() {
            words.push("Play");
        }
        let mut first = menu_words("VIEW", &words);
        let mut keys = if (v.mode == ViewMode::Table
            && v.table.as_ref().is_some_and(TableGrid::file_changed))
            || (v.mode != ViewMode::Table && v.text_changed())
        {
            vec![("R", "reload"), ("Esc", "close")]
        } else if picture && v.is_pdf() && v.comic_page().is_some() {
            // All in 120 columns; Space, `0`, `+` `-`, `I` and `>` `<` (turn)
            // are as in a comic or in the manual.
            vec![
                ("Tab", "contents"),
                ("] [", "chapter"),
                ("W", "width"),
                ("R", "remember"),
                ("X", "crop"),
                ("N", "night"),
                ("g", "go to"),
                ("Esc", "close"),
            ]
        } else if picture && v.comic_page().is_some() {
            // All in 120 columns; `+` and `-` are those of any picture.
            vec![
                ("Space", "page"),
                ("] [", "panel"),
                ("2468", "grid"),
                ("W", "width"),
                ("0", "fit"),
                ("g", "go to"),
                ("I", "report"),
                ("R", "remember"),
                ("Esc", "close"),
            ]
        } else if picture && tagged.is_some() {
            vec![
                ("+ -", "zoom"),
                ("0", "fit"),
                ("1", "actual size"),
                ("Space", "next"),
                ("Esc", "close"),
            ]
        } else if picture {
            vec![
                ("+ -", "zoom"),
                ("0", "fit"),
                ("1", "actual size"),
                ("Esc", "close"),
            ]
        } else if v.mode == ViewMode::Tree {
            vec![
                ("← →", "fold"),
                ("*", "open all"),
                ("k c", "copy"),
                ("Space", "next hit"),
                ("Esc", "close"),
            ]
        } else if v.inspecting() {
            vec![
                ("← → ↑ ↓", "byte"),
                ("I", "inspector off"),
                ("H", "dump"),
                ("Esc", "inspector off"),
            ]
        } else if v.follows_links() && v.is_book() {
            vec![
                ("] [", "chapter"),
                ("Tab", "link"),
                ("Enter", "follow"),
                ("Backspace", "back"),
                ("Esc", "close"),
            ]
        } else if v.follows_links() && v.guide_position().is_some() {
            vec![
                ("Tab", "link"),
                ("Enter", "follow"),
                ("] [", "entry"),
                ("Backspace", "back"),
                ("Esc", "close"),
            ]
        } else if v.md_follows() {
            // A Markdown file: each key only when it has something to do.
            let mut keys = Vec::new();
            if v.md_has_links() {
                keys.push(("Tab", "link"));
            }
            if v.md_link_chosen() {
                keys.push(("Enter", "follow"));
            }
            if v.can_go_back() {
                keys.push(("Backspace", "back"));
            }
            keys.push(("Esc", "close"));
            keys
        } else if v.follows_links() {
            vec![
                ("Tab", "link"),
                ("Enter", "follow"),
                ("Backspace", "back"),
                ("Esc", "close"),
            ]
        } else if v.patch_summary().is_some() && v.mode == ViewMode::Text {
            vec![
                ("] [", "file"),
                ("} {", "hunk"),
                ("Tab", "files"),
                ("Esc", "close"),
            ]
        } else if v.mode == ViewMode::Table {
            vec![
                ("Enter", "record"),
                ("&", "SQL"),
                ("i", "structure"),
                ("m", "mark"),
                ("Ctrl+B", "batch"),
                ("Esc", "close"),
            ]
        } else {
            vec![
                ("&", "grep"),
                ("/ \\", "find here"),
                ("Space", "next hit"),
                ("Esc", "close"),
            ]
        };
        // The result of a query: its rows are files of the tree.
        if v.result.is_some() && v.mode == ViewMode::Table {
            keys.insert(keys.len() - 1, ("s", "sort"));
            keys.insert(keys.len() - 1, ("Ctrl+T", "tag files"));
            keys.insert(keys.len() - 1, ("Ctrl+S", "keep query"));
            // A whole query of seeK: Esc gives its box back, to correct it.
            if app
                .select_back
                .as_ref()
                .is_some_and(|b| v.path == std::path::Path::new(&b.sql))
                && let Some(last) = keys.last_mut()
            {
                *last = ("Esc", "back to seeK");
            }
        }
        // Ctrl+D: D is Dump, so the diff key is spelled out.
        if diff {
            keys.insert(0, ("Ctrl+D", "diff"));
        }
        first
            .spans
            .extend(menu_line("", &keys).spans.into_iter().skip(1));
        let second = match note {
            Some(n) => Line::styled(
                format!("{:9}{n}", ""),
                Style::new()
                    .fg(theme().message)
                    .add_modifier(Modifier::BOLD),
            ),
            None => {
                let mut language = v
                    .language()
                    .map(|l| format!("{l}  ·  "))
                    .unwrap_or_default();
                if v.mode == ViewMode::Text
                    && let Some(at) = v.patch_position()
                {
                    language.push_str(&format!("{at}  ·  "));
                }
                if let Some(path) = v.tree_path() {
                    language = format!("{path}  ·  ");
                }
                if let Some(at) = v.chapter_position() {
                    language.push_str(&format!("{at}  ·  "));
                }
                let wrap_badge = if v.wrap { "[Wrap] " } else { "" };
                let num_badge = if v.line_numbers { "[#] " } else { "" };
                let sheets = match (&v.mode, &v.table) {
                    (ViewMode::Table, Some(t)) => format!("{TABLE_ENDS}{}", sheet_keys(t, &v.path)),
                    _ => String::new(),
                };
                if picture {
                    Line::from(format!("{:9}{position}", ""))
                } else {
                    Line::from(format!(
                        "{:9}{wrap_badge}{num_badge}{language}{position}  ({percent}%){sheets}",
                        ""
                    ))
                }
            }
        };
        vec![first, second]
    };
    let lines: Vec<_> = lines
        .into_iter()
        .map(|l| fit_menu(l, menu.width as usize))
        .collect();
    render_footer(frame, lines, menu, KeyModifiers::NONE);
}

/// J: the two files side by side (docs/plans/jfc.md, "A tela"): a header
/// for each, the lines in two columns, and under them what the comparison
/// found and the keys.
fn draw_compare(frame: &mut Frame, app: &mut App) {
    let Some(view) = &mut app.compare else { return };
    let [header, body, rule, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(1),
        Constraint::Length(1),
        Constraint::Length(2),
    ])
    .areas(frame.area());
    let half = body.width.saturating_sub(1) / 2;
    let [head_left, head_bar, head_right] = compare_columns(header, half);
    let [left, bar, right] = compare_columns(body, half);
    let lens = view
        .sides
        .each_ref()
        .map(|v| v.text_lines().map_or(0, viewer::lines::Lines::len));
    // Both sides number their lines in as many columns.
    let digits = lens[0].max(lens[1]).max(1).to_string().len();
    // The keys page by these, as they do in V.
    for (v, area) in view.sides.iter_mut().zip([left, right]) {
        v.page = body.height as usize;
        v.width = (area.width as usize).saturating_sub(digits + 1);
    }
    let view = &*view;
    let t = theme();

    for (i, area) in [head_left, head_right].into_iter().enumerate() {
        let line = compare_header(
            &view.sides[i],
            view.modified[i],
            i == view.focus,
            area.width,
        );
        frame.render_widget(line, area);
    }
    let bar_style = Style::new().fg(t.border);
    for area in [head_bar, bar] {
        let bars = vec![Line::styled("│", bar_style); area.height as usize];
        frame.render_widget(Paragraph::new(bars), area);
    }
    let [l, r] = compare_body(view, digits, body.height as usize);
    frame.render_widget(Paragraph::new(l), left);
    frame.render_widget(Paragraph::new(r), right);

    frame.render_widget(
        Line::styled("─".repeat(rule.width as usize), bar_style),
        rule,
    );
    let lines = if let Some(prompt) = &app.prompt {
        prompt_lines(frame, prompt, footer, Vec::new())
    } else {
        let status = match &app.message {
            Some(message) => Line::styled(format!(" {message}"), Style::new().fg(t.message)),
            None => compare_status(view),
        };
        let keys = menu_line(
            "COMPARE",
            &[
                ("}", "next"),
                ("{", "previous"),
                ("Tab", "side"),
                ("S", "swap"),
                ("Esc", ""),
            ],
        );
        vec![status, keys]
    };
    let lines: Vec<_> = lines
        .into_iter()
        .map(|l| fit_menu(l, footer.width as usize))
        .collect();
    frame.render_widget(Paragraph::new(lines), footer);
}

/// `area` split into the left side, `half` columns wide, the bar between
/// the sides, and the right side.
fn compare_columns(area: Rect, half: u16) -> [Rect; 3] {
    let half = half.min(area.width);
    let bar = Rect {
        x: area.x + half,
        width: 1.min(area.width - half),
        ..area
    };
    let right = Rect {
        x: bar.x + bar.width,
        width: area.width - half - bar.width,
        ..area
    };
    [
        Rect {
            width: half,
            ..area
        },
        bar,
        right,
    ]
}

/// A side's header: its name, size and date, its codepage when not UTF-8,
/// and what it hides (a cut, bidi controls). The side in focus stands out.
fn compare_header(
    v: &Viewer,
    modified: Option<SystemTime>,
    focused: bool,
    width: u16,
) -> Line<'static> {
    let t = theme();
    let date = modified.map_or(String::new(), |m| format!(", {}", fmt_time(m)));
    let mut rest = vec![Span::styled(
        format!("  ({}{date})", crate::info::human(v.size)),
        Style::new().fg(t.dim),
    )];
    if v.charset() != Charset::Utf8 {
        rest.push(Span::styled(
            format!("  {}", v.charset().name()),
            Style::new().fg(t.dim),
        ));
    }
    if v.was_cut() {
        rest.push(Span::styled(
            "  (read only the start)",
            Style::new().fg(t.error),
        ));
    }
    if v.bidi_count() > 0 {
        rest.push(Span::styled(
            format!("  {} bidi (shown as ·)", v.bidi_count()),
            Style::new().fg(t.error),
        ));
    }
    let used: usize = rest.iter().map(Span::width).sum();
    // The name gives way first, down to its last few letters.
    let room = (width as usize).saturating_sub(used + 1).max(6);
    let name = Style::new().fg(if focused { t.key } else { t.text });
    let name = if focused {
        name.add_modifier(Modifier::BOLD)
    } else {
        name
    };
    let mut spans = vec![
        Span::raw(" "),
        Span::styled(fit_tail(&home_short(&v.path), room), name),
    ];
    spans.extend(rest);
    Line::from(spans)
}

/// The screen lines of both sides, `height` of them from the view's top
/// row: aligned by the diff, or line by line while there is none. Wrapped,
/// a row takes the height of its taller side, the other one padded.
fn compare_body(view: &app::CompareView, digits: usize, height: usize) -> [Vec<Line<'static>>; 2] {
    use crate::compare::{self, Kind, Row};
    let texts = [view.sides[0].text_lines(), view.sides[1].text_lines()];
    let lens = texts.map(|l| l.map_or(0, viewer::lines::Lines::len));
    let rows = view.rows();
    let row_at = |r: usize| match &view.result {
        app::CompareState::Lines(d) => d.rows.get(r).copied(),
        _ => (r < rows).then(|| Row {
            left: (r < lens[0]).then_some(r),
            right: (r < lens[1]).then_some(r),
            kind: Kind::Same,
        }),
    };
    // Padding where a side has no line, but only once the diff says so.
    let aligned = matches!(view.result, app::CompareState::Lines(_));
    // The word diff of the changed rows on screen, under a budget for the
    // whole frame: past it, a changed line is marked whole.
    let budget = std::time::Instant::now() + compare::INLINE_BUDGET;
    let mut out = [Vec::new(), Vec::new()];
    let (mut r, mut skip) = (view.top, view.sub_top);
    while out[0].len() < height {
        let Some(row) = row_at(r) else { break };
        let index = [row.left, row.right];
        let text = |s: usize| index[s].and_then(|i| texts[s]?.get(i));
        let inline = match (text(0), text(1)) {
            (Some(a), Some(b))
                if row.kind == Kind::Changed && std::time::Instant::now() < budget =>
            {
                compare::inline(a, b, std::time::Instant::now() + compare::INLINE_TIME)
                    // What differs is not on screen (a tab, a control, a
                    // bidi control, a line end): the whole line is marked.
                    .filter(|w| !w.left.is_empty() || !w.right.is_empty())
            }
            _ => None,
        };
        let room = height - out[0].len();
        let parts = [0, 1].map(|s| {
            let side = CompareSide {
                text: text(s),
                line: index[s],
                differs: row.kind != Kind::Same,
                color: if s == 0 { Color::Red } else { Color::Green },
                words: inline
                    .as_ref()
                    .map(|w| if s == 0 { &w.left[..] } else { &w.right[..] }),
                marks: view.sides[s].bidi_marks(),
                found: view
                    .hit
                    .filter(|h| h.row == r && h.side == s)
                    .map(|h| h.start..h.end),
                digits,
                width: view.sides[s].width.max(1),
            };
            if side.text.is_none() {
                // Padding: on the row's first screen line.
                return if aligned && skip == 0 {
                    vec![Line::from(vec![
                        Span::raw(format!("{:>digits$} ", "")),
                        Span::styled("┄", Style::new().fg(theme().dim)),
                    ])]
                } else {
                    Vec::new()
                };
            }
            side.lines(view.wrap, view.left, skip, room)
        });
        let tall = parts
            .iter()
            .map(Vec::len)
            .max()
            .unwrap_or(0)
            .max(1)
            .min(room);
        for (o, mut p) in out.iter_mut().zip(parts) {
            p.resize(tall, Line::default());
            o.extend(p);
        }
        r += 1;
        skip = 0;
    }
    out
}

/// One side of a row, as `compare_body` draws it.
struct CompareSide<'a> {
    text: Option<&'a str>,
    /// Its line index, for the number and the bidi marks.
    line: Option<usize>,
    /// The row differs: this side's text takes `color`, all of it or the
    /// `words` the word diff found (byte ranges, in order).
    differs: bool,
    color: Color,
    words: Option<&'a [Range<usize>]>,
    marks: &'a [(usize, usize)],
    /// The characters of the search's match.
    found: Option<Range<usize>>,
    digits: usize,
    /// Columns for the text, after the number.
    width: usize,
}

impl CompareSide<'_> {
    /// The screen lines of this side: one, from column `left`, or wrapped,
    /// at most `room` of them after the first `skip`.
    fn lines(&self, wrap: bool, left: usize, skip: usize, room: usize) -> Vec<Line<'static>> {
        let Some(text) = self.text else {
            return Vec::new();
        };
        // (first character, its byte offset, the characters) of each line.
        let chunks: Vec<(usize, usize, Vec<char>)> = if wrap && self.differs {
            // Cut by cells, never at a space: those that differ must show.
            viewer::CellRows::new(text, self.width)
                .skip(skip)
                .take(room)
                .map(|w| {
                    (
                        w.chars.start,
                        w.bytes.start,
                        text[w.bytes].chars().collect(),
                    )
                })
                .collect()
        } else if wrap {
            viewer::WrapRows::new(text, self.width)
                .skip(skip)
                .take(room)
                .map(|w| {
                    (
                        w.chars.start,
                        w.bytes.start,
                        text[w.bytes].chars().collect(),
                    )
                })
                .collect()
        } else {
            let from = text.char_indices().nth(left).map_or(text.len(), |(b, _)| b);
            vec![(left, from, viewer::visible_chars(text, left, self.width))]
        };
        let digits = self.digits;
        chunks
            .into_iter()
            .enumerate()
            .map(|(k, (first, from, chars))| {
                let number = match self.line {
                    Some(i) if k == 0 && skip == 0 => format!("{:>digits$} ", i + 1),
                    _ => format!("{:>digits$} ", ""),
                };
                let mut spans = vec![Span::styled(number, Style::new().fg(theme().dim))];
                spans.extend(self.spans(text, first, from, chars));
                Line::from(spans)
            })
            .collect()
    }

    /// The characters `chars` of `text`, the first of them character
    /// `first` at byte `from`, in their colors.
    fn spans(&self, text: &str, first: usize, from: usize, chars: Vec<char>) -> Vec<Span<'static>> {
        // Where the spaces at the end begin: shown on a line that differs.
        let end = from + chars.iter().map(|c| c.len_utf8()).sum::<usize>();
        let trailing = if self.differs {
            trailing_from(text, from, end)
        } else {
            usize::MAX
        };
        let words = self.words.unwrap_or(&[]);
        let mut word = 0;
        let mut spans: Vec<Span<'static>> = Vec::new();
        let mut byte = from;
        for (j, c) in chars.into_iter().enumerate() {
            while words.get(word).is_some_and(|w| w.end <= byte) {
                word += 1;
            }
            let in_word = words.get(word).is_some_and(|w| w.start <= byte);
            let mut style = match (self.differs, self.words) {
                (false, _) => Style::new(),
                (true, None) => Style::new().fg(self.color),
                (true, Some(_)) if in_word => {
                    Style::new().fg(self.color).add_modifier(Modifier::REVERSED)
                }
                (true, Some(_)) => Style::new(),
            };
            byte += c.len_utf8();
            let c = if c == ' ' && byte > trailing {
                style = style.fg(self.color);
                '·'
            } else {
                c
            };
            if self
                .line
                .is_some_and(|i| self.marks.binary_search(&(i, first + j)).is_ok())
            {
                style = style.fg(theme().error);
            }
            if self
                .found
                .as_ref()
                .is_some_and(|f| f.contains(&(first + j)))
            {
                style = highlight(true).add_modifier(Modifier::BOLD);
            }
            match spans.last_mut() {
                Some(last) if last.style == style => last.content.to_mut().push(c),
                _ => spans.push(Span::styled(c.to_string(), style)),
            }
        }
        spans
    }
}

/// How far past what is drawn `trailing_from` looks for the end of a run
/// of spaces: a longer run counts as trailing.
const TRAIL_LOOK: usize = 4096;

/// Where the spaces at the end of `text` begin, for the characters drawn,
/// bytes `from..end`: past `end`, no more than `TRAIL_LOOK` bytes are
/// looked at, so a line of megabytes costs no more than a short one. Past
/// the end of `text` when nothing drawn is trailing.
fn trailing_from(text: &str, from: usize, end: usize) -> usize {
    let bytes = text.as_bytes();
    let ahead = bytes.get(end..bytes.len().min(end.saturating_add(TRAIL_LOOK)));
    if ahead.is_none_or(|a| a.iter().any(|&b| b != b' ')) {
        return usize::MAX;
    }
    text.get(from..end)
        .map_or(usize::MAX, |drawn| from + drawn.trim_end_matches(' ').len())
}

/// What the comparison found, or where it is.
fn compare_status(view: &app::CompareView) -> Line<'static> {
    use crate::compare::{Bytes, Only};
    let mut text = match &view.result {
        app::CompareState::Working => "Comparing…".to_string(),
        app::CompareState::Stopped => view
            .note
            .clone()
            .unwrap_or_else(|| "Comparison stopped".into()),
        app::CompareState::Lines(d) if d.identical() => format!(
            "Files are identical ({} line{})",
            fmt_num(d.rows.len() as u64),
            if d.rows.len() == 1 { "" } else { "s" }
        ),
        // The text hides what differs: never "identical".
        app::CompareState::Lines(d) if d.same_text() => {
            "Same text; the bytes differ (BOM, final newline or encoding)".to_string()
        }
        app::CompareState::Lines(d) => {
            let n = d.hunks.len();
            let mut s = format!(
                "{} difference{}: −{} +{} ~{}",
                fmt_num(n as u64),
                if n == 1 { "" } else { "s" },
                fmt_num(d.removed as u64),
                fmt_num(d.added as u64),
                fmt_num(d.changed as u64)
            );
            match d.only {
                Some(Only::LineEnds) => s.push_str("  Identical except line ends (CRLF/LF)"),
                Some(Only::TrailingSpace) => s.push_str("  Identical except trailing spaces"),
                None => {}
            }
            if d.approximate {
                s.push_str("  (approximate: took too long)");
            }
            if let Some((l, r)) = d.horizon {
                // The line where the cut side stops; both, when that is
                // not clear.
                let cut = view.sides.each_ref().map(Viewer::was_cut);
                let at = match cut {
                    _ if l == r => Some(l),
                    [true, false] => Some(l),
                    [false, true] => Some(r),
                    _ => None,
                };
                s.push_str(&match at {
                    Some(n) => format!(
                        "  (compared up to line {}: a side was cut)",
                        fmt_num(n as u64)
                    ),
                    None => format!(
                        "  (compared up to lines {} and {}: a side was cut)",
                        fmt_num(l as u64),
                        fmt_num(r as u64)
                    ),
                });
            }
            s
        }
        app::CompareState::Bytes(Bytes::Equal { size }) => {
            format!("Binary files are identical ({} bytes)", fmt_num(*size))
        }
        app::CompareState::Bytes(Bytes::Differ { at, left, right }) => format!(
            "Binary files differ at byte {} (sizes {} and {})",
            fmt_num(*at),
            fmt_num(*left),
            fmt_num(*right)
        ),
        app::CompareState::Bytes(Bytes::Stopped { at }) => {
            format!("Comparison stopped (at byte {})", fmt_num(*at))
        }
    };
    // A note of its own (a search, say) goes after what was found.
    if !matches!(view.result, app::CompareState::Stopped)
        && let Some(note) = &view.note
    {
        text.push_str(&format!("  {note}"));
    }
    Line::styled(
        format!(" {text}"),
        Style::new()
            .fg(theme().message)
            .add_modifier(Modifier::BOLD),
    )
}

/// The most of a sheet's name that the frame shows.
const SHEET_NAME_CHARS: usize = 40;

/// The frame of a table: with more than one sheet, which one this is. The names
/// come from the file, and were made safe for the screen when it was read.
fn table_frame_title(t: &TableGrid) -> String {
    if let Some(query) = &t.query {
        let query = TableGrid::sanitize_cell(query);
        return format!(" QUERY: {} ", fit(&query, SHEET_NAME_CHARS));
    }
    if t.sheets.len() < 2 {
        return " TABLE ".to_string();
    }
    let name = t.sheets.get(t.current_sheet).map_or("", String::as_str);
    let mut shown: String = name.chars().take(SHEET_NAME_CHARS).collect();
    if name.chars().count() > SHEET_NAME_CHARS {
        shown.push('…');
    }
    format!(
        " TABLE [{}/{}: {shown}{}] ",
        t.current_sheet + 1,
        t.sheets.len(),
        t.view_mark(t.current_sheet)
    )
}

/// The keys to the ends of a table, on the line of where the cursor is.
const TABLE_ENDS: &str = "  ·  Ctrl+Home Ctrl+End first, last row";

/// The keys that change the sheet, when there is another one to go to.
fn sheet_keys(t: &TableGrid, path: &Path) -> String {
    if t.sheets.len() < 2 {
        return String::new();
    }
    format!("  ·  Tab list  ·  [ ] other {}", sheet_word(path))
}

/// What this file calls its parts.
fn sheet_word(path: &Path) -> &'static str {
    if viewer::tabular_loader::is_sqlite(path) {
        "table"
    } else {
        "sheet"
    }
}

/// The list of sheets or tables, over the grid. Only the rows on screen are built:
/// a hostile file can have any number of names. They were made safe when read.
/// The list of a table's sheets, or of a patch's files (Tab): `names`, with
/// `current` the one open and `mark` what follows a name.
/// How far the reading of a book went: the chapter, a bar of the whole
/// book, and the time left at the reading speed of F12.
fn book_progress_line(v: &Viewer, width: usize) -> String {
    let Some(p) = v.book_progress() else {
        return "The title page: ] goes to the first chapter, Tab to the contents".into();
    };
    let o = &v.reader_options;
    let g = crate::viewer::reader::glyphs(o.nerd);
    // The speed measured of this book, else the one of F12.
    let wpm = v.reader.as_ref().and_then(|r| r.speed).unwrap_or(o.wpm);
    let title = TableGrid::sanitize_cell(&p.title);
    let title: String = title.chars().take(50).collect();
    let percent = (p.done * 100.0).floor() as usize;
    let time = format!(
        "{}{} left in chapter · {} in book",
        g.clock,
        crate::viewer::reader::time_left(p.words_left_in_chapter, wpm),
        crate::viewer::reader::time_left(p.words_left, wpm),
    );
    let mut chapter = format!(
        "{}Chapter {} of {}: {title}",
        g.book,
        p.chapter + 1,
        p.chapters
    );
    if let Some(r) = v.reader.as_ref().filter(|r| r.remembered) {
        let kept = if o.nerd { "\u{f02e}" } else { "[R]" }; // fa-bookmark
        chapter = match &r.clock {
            Some(c) => format!(
                "{kept} {chapter} · {} this time",
                crate::reading::duration(c.session_seconds())
            ),
            None => format!("{kept} {chapter}"),
        };
    }
    let bar_cells = 12;
    let bar = crate::viewer::reader::bar(p.done, bar_cells, &g);
    let full = format!("{chapter}   {bar} {percent}%  ·  {time}");
    if Span::raw(full.as_str()).width() + 9 <= width {
        full
    } else {
        format!("{chapter}   {bar} {percent}%")
    }
}

/// A book in focus (Z): only its text, and a line of how far the reading
/// went, or the note of the moment.
fn draw_focused_book(frame: &mut Frame, v: &mut Viewer) {
    let [body, line] =
        Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(frame.area());
    hit(body, Spot::Scroll);
    draw_viewer_body(frame, v, String::new(), body, false);
    if v.reader.as_ref().is_some_and(|r| r.contents.is_some()) {
        let (names, current, marks) = v.contents_names();
        let mark = |i: usize| marks.get(i).copied().unwrap_or("");
        if let Some(list) = v.reader.as_mut().and_then(|r| r.contents.as_mut()) {
            draw_sheet_list(frame, list, &names, current, &mark, "Chapter", body);
        }
    }
    if let Some((notes, scroll)) = v.reader.as_mut().and_then(|r| r.notes_view.as_mut()) {
        draw_notes(frame, notes, scroll, body);
    }
    let width = usize::from(line.width);
    let text = match &v.note {
        Some(n) => n.clone(),
        None => book_progress_line(v, width + 9),
    };
    let margin = v.doc_margin();
    frame.render_widget(
        Line::styled(
            fit(&format!("{:margin$}{text}", ""), width),
            Style::new().fg(theme().dim),
        ),
        line,
    );
}

/// The notes called on the screen of a book, over its text.
fn draw_notes(frame: &mut Frame, notes: &[(String, String)], scroll: &mut usize, area: Rect) {
    let t = theme();
    let width = 72.min(area.width.saturating_sub(4));
    let inner_width = usize::from(width.saturating_sub(2)).max(1);
    let mut lines: Vec<Line> = Vec::new();
    for (call, text) in notes {
        let call = TableGrid::sanitize_cell(call);
        let text = TableGrid::sanitize_cell(text);
        let head = format!("{call}  ");
        let mut first = true;
        for row in wrap(
            &text,
            inner_width.saturating_sub(head.chars().count()).max(8),
        ) {
            let lead = if first {
                head.clone()
            } else {
                " ".repeat(head.chars().count())
            };
            let mut spans = vec![Span::styled(lead, Style::new().fg(t.key))];
            spans.push(Span::raw(row));
            lines.push(Line::from(spans));
            first = false;
        }
        lines.push(Line::raw(""));
    }
    lines.pop();
    let height = (lines.len() as u16 + 2)
        .min(area.height.saturating_sub(2))
        .max(3);
    let rows = usize::from(height.saturating_sub(2)).max(1);
    *scroll = (*scroll).min(lines.len().saturating_sub(rows));
    let rect = Rect {
        x: area.x + (area.width.saturating_sub(width)) / 2,
        y: area.y + (area.height.saturating_sub(height)) / 2,
        width,
        height,
    };
    let title = if notes.len() == 1 {
        " Note ".to_string()
    } else {
        format!(" {} notes ", notes.len())
    };
    let shown: Vec<Line> = lines.into_iter().skip(*scroll).take(rows).collect();
    frame.render_widget(Clear, rect);
    frame.render_widget(
        Paragraph::new(shown)
            .block(panel(title, true))
            .style(Style::new().fg(t.text).bg(t.background)),
        rect,
    );
}

fn draw_sheet_list(
    frame: &mut Frame,
    list: &mut crate::viewer::table::SheetList,
    names: &[String],
    current: usize,
    mark: &dyn Fn(usize) -> &'static str,
    word: &str,
    area: Rect,
) {
    let t = theme();
    let width = 60.min(area.width.saturating_sub(4));
    let wanted = list
        .shown
        .len()
        .saturating_add(3)
        .min(usize::from(u16::MAX)) as u16;
    let height = wanted.max(4).min(area.height.saturating_sub(2));
    if width < 12 || height < 4 {
        return;
    }
    let rect = Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + (area.height - height) / 2,
        width,
        height,
    };
    let block = panel(
        format!(
            " {word}s: {} of {} ",
            fmt_num(list.shown.len() as u64),
            fmt_num(names.len() as u64)
        ),
        true,
    );
    let inner = block.inner(rect);
    let rows = usize::from(inner.height.saturating_sub(1)).max(1);
    if list.cursor < list.scroll {
        list.scroll = list.cursor;
    } else if list.cursor >= list.scroll + rows {
        list.scroll = list.cursor + 1 - rows;
    }
    let name_width = usize::from(inner.width).saturating_sub(2);
    let mut lines = vec![Line::styled(
        fit(&format!("Find: {}_", list.query), usize::from(inner.width)),
        Style::new().fg(t.key),
    )];
    if list.shown.is_empty() {
        lines.push(Line::styled(
            format!(" No {} has this name", word.to_lowercase()),
            Style::new().fg(t.dim),
        ));
    }
    for (row, &sheet) in list.shown.iter().enumerate().skip(list.scroll).take(rows) {
        let name = names.get(sheet).map_or("", String::as_str);
        let open = if sheet == current { '*' } else { ' ' };
        let mark = mark(sheet);
        let name = fit(name, name_width.saturating_sub(mark.len()));
        let text = format!("{open} {}{mark}", name.trim_end());
        lines.push(if row == list.cursor {
            Line::styled(text, highlight(true))
        } else {
            Line::raw(text)
        });
    }
    frame.render_widget(Clear, rect);
    frame.render_widget(
        Paragraph::new(lines)
            .block(block)
            .style(Style::new().fg(t.text).bg(t.background)),
        rect,
    );
}

/// The widest a column of the structure gets: a Parquet type can be long.
const STRUCTURE_CELL_CHARS: usize = 40;

/// The data inspector of the hex mode (`I`), over the bytes: what those at
/// the cursor are as numbers and as dates, in the two byte orders. It
/// stands at the bottom, or at the top when the row of the cursor is there.
fn draw_inspector(frame: &mut Frame, at: usize, row: usize, bytes: &[u8], area: Rect) {
    const LABEL: usize = 14;
    const VALUE: usize = 30;
    let t = theme();
    let rows = crate::viewer::inspect::rows(bytes);
    let width = ((LABEL + VALUE * 2 + 4) as u16).min(area.width);
    let height = rows.len() as u16 + 3;
    if area.width < 50 || area.height < height + 4 {
        return;
    }
    // The inside of the body, where the rows of bytes are.
    let top = area.y + 1;
    let below = area.y + area.height - 1 - height;
    let y = if top + row as u16 >= below {
        top
    } else {
        below
    };
    let rect = Rect {
        x: area.x + area.width - 1 - width,
        y,
        width,
        height,
    };
    let block = panel(format!(" Offset {at:08X}  ({}) ", fmt_num(at as u64)), true);
    let inner = usize::from(block.inner(rect).width);
    let value = (inner.saturating_sub(LABEL + 1)) / 2;
    let mut lines = vec![Line::styled(
        fit(
            &format!(" {:<LABEL$}{:<value$}{}", "", "little-endian", "big-endian"),
            inner,
        ),
        Style::new().fg(t.key).add_modifier(Modifier::BOLD),
    )];
    for (label, le, be) in rows {
        lines.push(Line::raw(fit(
            &format!(" {label:<LABEL$}{le:<value$}{be}"),
            inner,
        )));
    }
    frame.render_widget(Clear, rect);
    frame.render_widget(
        Paragraph::new(lines)
            .block(block)
            .style(Style::new().fg(t.text).bg(t.background)),
        rect,
    );
}

/// The structure of the table (`i`), over the grid: what the file says of the
/// whole, then a row per column, numbered. Its texts were made safe when read.
fn draw_structure(frame: &mut Frame, view: &mut crate::viewer::table::StructureView, area: Rect) {
    let t = theme();
    let s = &view.structure;
    let mut table =
        crate::viewer::table::TableGrid::structure_lines(s, STRUCTURE_CELL_CHARS).into_iter();
    let titles = table.next().unwrap_or_default();
    let rows_text: Vec<String> = table.collect();
    let wanted_width = s
        .about
        .iter()
        .map(|a| a.chars().count())
        .chain([titles.chars().count(), 24])
        .max()
        .unwrap_or(0)
        .saturating_add(4)
        .min(usize::from(u16::MAX)) as u16;
    let width = wanted_width.min(area.width.saturating_sub(4));
    let fixed = s.about.len() + 2;
    let wanted = (fixed + s.columns.len().max(1) + 2).min(usize::from(u16::MAX)) as u16;
    let height = wanted.min(area.height.saturating_sub(2));
    if width < 12 || height < 5 {
        return;
    }
    let rect = Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + (area.height - height) / 2,
        width,
        height,
    };
    let block = panel(
        format!(" Structure: {} columns ", fmt_num(s.columns.len() as u64)),
        true,
    );
    let inner = block.inner(rect);
    let inner_width = usize::from(inner.width);
    let fixed = fixed.min(usize::from(inner.height).saturating_sub(1));
    let rows = usize::from(inner.height).saturating_sub(fixed).max(1);
    view.scroll = view.scroll.min(s.columns.len().saturating_sub(rows));
    let mut lines: Vec<Line> = s
        .about
        .iter()
        .map(|a| Line::raw(fit(a, inner_width).trim_end().to_string()))
        .collect();
    lines.push(Line::raw(""));
    lines.push(Line::styled(
        fit(&titles, inner_width).trim_end().to_string(),
        Style::new().fg(t.key).add_modifier(Modifier::BOLD),
    ));
    lines.truncate(fixed);
    for text in rows_text.iter().skip(view.scroll).take(rows) {
        lines.push(Line::raw(fit(text, inner_width).trim_end().to_string()));
    }
    frame.render_widget(Clear, rect);
    frame.render_widget(
        Paragraph::new(lines)
            .block(block)
            .style(Style::new().fg(t.text).bg(t.background)),
        rect,
    );
}

/// The widest a field's name gets in the record's form.
const RECORD_NAME_CHARS: usize = 32;

/// The lines of a value in the record's form, `width` characters each, cut at
/// `most` lines; an empty value is one empty line.
fn record_value_lines(value: &str, width: usize, most: usize) -> Vec<String> {
    let chars: Vec<char> = value.chars().collect();
    let mut lines: Vec<String> = chars
        .chunks(width.max(1))
        .take(most.max(1))
        .map(|c| c.iter().collect())
        .collect();
    if lines.is_empty() {
        lines.push(String::new());
    }
    if chars.len() > width.max(1) * most.max(1)
        && let Some(last) = lines.last_mut()
    {
        last.pop();
        last.push('…');
    }
    lines
}

/// The record under the cursor (Enter), over the grid: a field per line, the
/// names lined up, and a long value going on in the lines under it. The texts
/// were made safe when the table was read.
fn draw_record(
    frame: &mut Frame,
    view: &mut crate::viewer::table::RecordView,
    grid: &TableGrid,
    area: Rect,
) {
    let t = theme();
    // As wide as the longest name and value need, within the screen.
    let wanted_width = grid.cursor_record().map_or(40, |record| {
        let names = record
            .iter()
            .map(|(n, _)| n.chars().count())
            .max()
            .unwrap_or(0);
        let values = record
            .iter()
            .map(|(_, v)| v.chars().count())
            .max()
            .unwrap_or(0);
        names.min(RECORD_NAME_CHARS) + values + 6
    });
    let width = (wanted_width.clamp(40, 120) as u16).min(area.width.saturating_sub(4));
    let height = area.height.saturating_sub(2);
    if width < 20 || height < 4 {
        return;
    }
    let total = grid.total_text();
    let title = format!(
        " Record {} of {total} ",
        fmt_num(grid.cursor_file_row() as u64)
    );
    let Some(record) = grid.cursor_record() else {
        let rect = Rect {
            x: area.x + (area.width - width) / 2,
            y: area.y + (area.height - 3) / 2,
            width,
            height: 3,
        };
        frame.render_widget(Clear, rect);
        frame.render_widget(
            Paragraph::new(" Reading the record…")
                .block(panel(title, true))
                .style(Style::new().fg(t.dim).bg(t.background)),
            rect,
        );
        return;
    };
    view.field = view.field.min(record.len().saturating_sub(1));
    let inner_width = usize::from(width.saturating_sub(2));
    let name_width = record
        .iter()
        .map(|(name, _)| name.chars().count())
        .max()
        .unwrap_or(0)
        .min(RECORD_NAME_CHARS)
        .min(inner_width / 2);
    let value_width = inner_width.saturating_sub(name_width + 4).max(1);
    let rows = usize::from(height.saturating_sub(2)).max(1);
    let fields: Vec<Vec<String>> = record
        .iter()
        .map(|(_, value)| record_value_lines(value, value_width, rows))
        .collect();
    // The highlighted field is all on screen, from the top if need be.
    if view.field < view.scroll {
        view.scroll = view.field;
    }
    while view.scroll < view.field
        && fields[view.scroll..=view.field]
            .iter()
            .map(Vec::len)
            .sum::<usize>()
            > rows
    {
        view.scroll += 1;
    }
    let wanted = fields.iter().map(Vec::len).sum::<usize>().min(rows) + 2;
    let height = height.min(wanted as u16);
    let rect = Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + (area.height - height) / 2,
        width,
        height,
    };
    let mut lines = Vec::new();
    for (i, ((name, _), values)) in record.iter().zip(&fields).enumerate().skip(view.scroll) {
        for (n, value) in values.iter().enumerate() {
            if lines.len() == rows {
                break;
            }
            let label = if n == 0 {
                fit(name, name_width)
            } else {
                " ".repeat(name_width)
            };
            let colon = if n == 0 { ':' } else { ' ' };
            let text = format!(" {label} {colon} {value}");
            lines.push(if i == view.field {
                Line::styled(fit(&text, inner_width), highlight(true))
            } else {
                Line::from(vec![
                    Span::styled(format!(" {label} {colon} "), Style::new().fg(t.dim)),
                    Span::raw(value.clone()),
                ])
            });
        }
    }
    frame.render_widget(Clear, rect);
    frame.render_widget(
        Paragraph::new(lines)
            .block(panel(title, true))
            .style(Style::new().fg(t.text).bg(t.background)),
        rect,
    );
}

/// The most templates the guide of a Batch shows at a time.
const GUIDE_TEMPLATES: usize = 12;

/// Above the mask prompt of a Batch, over the end of what is open: what to type
/// there, with what works on this file, and the templates to choose from.
fn draw_batch_guide(frame: &mut Frame, guide: &app::BatchGuide, area: Rect) {
    let t = theme();
    let error = Style::new().fg(t.error);
    let code = Style::new().fg(t.key);
    let dim = Style::new().fg(t.dim);
    let width = usize::from(area.width.saturating_sub(2)).max(1);

    let mut lines = Vec::new();
    for warning in [&guide.problem, &guide.open_template].into_iter().flatten() {
        lines.push(Line::styled(warning.clone(), error));
        lines.push(Line::raw(""));
    }
    if guide.marked > 0 {
        lines.push(Line::styled(
            format!(
                "Only the {} marked records are written (M in the table clears the marks).",
                fmt_num(guide.marked as u64)
            ),
            code,
        ));
        lines.push(Line::raw(""));
    }
    lines.push(Line::raw(
        "A mask says what to write for each record, for example:",
    ));
    lines.push(Line::styled(format!("    {}", guide.example), code));
    lines.push(Line::raw(format!("Fields here: {}", guide.fields)));
    if guide.whole {
        lines.push(Line::raw("Empty: whole records. @a,b: only those fields."));
    }
    lines.push(Line::raw(""));
    if guide.templates.is_empty() {
        lines.push(Line::raw("Or a template, which writes a whole file:"));
        let dir = guide
            .template_dir
            .as_ref()
            .map_or("the configuration folder".to_string(), |d| {
                d.display().to_string()
            });
        lines.push(Line::styled(
            format!("    none yet: put name.tpl files in {dir}"),
            dim,
        ));
    } else {
        lines.push(Line::raw(
            "Or a template, which writes a whole file (↑↓ choose, F3 read it):",
        ));
    }
    let end = Line::raw("Enter shows the first lines before anything is written.");
    // A line that wraps at words can take one more than its length says.
    let rows = |lines: &[Line]| -> usize {
        lines
            .iter()
            .map(|l| match l.width() {
                w if w <= width => 1,
                w => w.div_ceil(width) + 1,
            })
            .sum()
    };

    // The list takes what the rest leaves, and keeps the chosen one in sight.
    let others = rows(&lines) + 2 + 2;
    let room = usize::from(area.height).saturating_sub(others).max(1);
    let shown = guide.templates.len().min(GUIDE_TEMPLATES).min(room);
    let selected = guide.selected.unwrap_or(0);
    let start = (selected + 1).saturating_sub(shown);
    let name_width = guide
        .templates
        .iter()
        .map(|i| i.name.chars().count() + 1)
        .max()
        .unwrap_or(0)
        .min(24);
    for (i, template) in guide.templates.iter().enumerate().skip(start).take(shown) {
        let chosen = guide.selected == Some(i);
        let name = format!(":{}", template.name);
        let mark = if chosen { "> " } else { "  " };
        let row = format!("  {mark}{}  ", fit(&name, name_width));
        let about = width.saturating_sub(row.chars().count());
        let style = if chosen {
            code.add_modifier(Modifier::BOLD)
        } else {
            code
        };
        lines.push(Line::from(vec![
            Span::styled(row, style),
            Span::styled(fit(&template.about, about), dim),
        ]));
    }
    if guide.templates.len() > shown {
        lines.push(Line::styled(
            format!(
                "    {} of {} (↑↓ for the others)",
                shown,
                guide.templates.len()
            ),
            dim,
        ));
    }
    lines.push(Line::raw(""));
    lines.push(end);

    let height = u16::try_from(rows(&lines) + 2)
        .unwrap_or(u16::MAX)
        .min(area.height);
    let box_area = Rect {
        y: area.bottom() - height,
        height,
        ..area
    };
    frame.render_widget(Clear, box_area);
    let title = format!(" Batch into {} ", guide.file);
    frame.render_widget(
        Paragraph::new(lines)
            .wrap(ratatui::widgets::Wrap { trim: false })
            .block(panel(title, true)),
        box_area,
    );
}

/// A template, whole, as the file has it: what it says about itself is only a
/// comment, and this is what it will do.
fn draw_template_reading(frame: &mut Frame, reading: &app::TemplateReading, area: Rect) {
    let t = theme();
    let lines: Vec<Line> = reading
        .lines
        .iter()
        .skip(reading.top)
        .take(usize::from(area.height))
        .map(|line| {
            if line.starts_with("%%#") {
                Line::styled(line.clone(), Style::new().fg(t.dim))
            } else if line.starts_with("%%") {
                Line::styled(line.clone(), Style::new().fg(t.key))
            } else {
                Line::raw(line.clone())
            }
        })
        .collect();
    let title = format!(
        " Template :{} (line {} of {}) ",
        reading.name,
        reading.top + 1,
        reading.lines.len().max(1)
    );
    frame.render_widget(Clear, area);
    frame.render_widget(
        Paragraph::new(lines)
            .wrap(ratatui::widgets::Wrap { trim: false })
            .block(panel(title, true)),
        area,
    );
}

/// What a Batch of the viewer would write, for the user to look at first.
fn draw_batch_preview(frame: &mut Frame, preview: &app::BatchPreview, area: Rect) {
    let t = theme();
    let found = &preview.preview;
    let scanned = fmt_num(found.scanned);
    let count = if let Some(record) = found.stopped {
        format!("%%stop ends it at record {}", fmt_num(record))
    } else if found.complete {
        format!("{scanned} records")
    } else {
        format!("{scanned} records looked at; the rest are read when writing")
    };
    let mut lines = vec![Line::styled(count, Style::new().fg(t.key))];
    if found.cut {
        lines.push(Line::styled(
            "The viewer read only part of this file: the rest will not be written",
            Style::new().fg(t.error),
        ));
    }
    if let Some(warning) = found.stats.warning() {
        lines.push(Line::styled(warning, Style::new().fg(t.error)));
    }
    if !found.environment.is_empty() {
        lines.push(Line::styled(
            format!(
                "Reads from the environment: {}",
                found.environment.join(", ")
            ),
            Style::new().fg(t.error),
        ));
    }
    if !found.unseen.is_empty() {
        lines.push(Line::styled(
            format!("No record looked at took: {}", found.unseen.join(", ")),
            Style::new().fg(t.error),
        ));
    }
    lines.push(Line::raw(""));
    lines.extend(found.lines.iter().map(|l| Line::raw(l.clone())));
    let title = format!(" Batch: {} ", app::fit_name(&preview.file));
    frame.render_widget(Paragraph::new(lines).block(panel(title, true)), area);
}

fn draw_editor(frame: &mut Frame, app: &mut App) {
    let colors = if app.options.editor_theme {
        TerminalTheme::Xylem
    } else {
        TerminalTheme::Native
    };
    let Some(ed) = &mut app.editor_pty else {
        return;
    };
    let [header, body, menu] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(1),
        Constraint::Length(2),
    ])
    .areas(frame.area());

    let (word, label) = if ed.player {
        ("Play: ", "PLAY")
    } else {
        ("Edit: ", "EDIT")
    };
    let title = vec![
        Span::styled(word, Style::new().fg(theme().key)),
        Span::raw(ed.path.to_string_lossy().into_owned()),
    ];
    frame.render_widget(Line::from(title), header);

    let title = format!(" {} (external program) ", ed.program);
    draw_terminal_panel(frame, &mut ed.term, colors, title, body);

    let first = Line::from(vec![
        Span::styled(
            format!("{label:<9}"),
            Style::new().add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!(
                "{} is a separate program, with its own keys: Esc may not close it",
                ed.program
            ),
            Style::new().fg(theme().dim),
        ),
    ]);
    let second = Line::styled(
        format!("{:9}To return to Xylem: {}", "", quit_keys(&ed.program)),
        Style::new().fg(theme().message),
    );
    frame.render_widget(Paragraph::new(vec![first, second]), menu);
}

/// How far the indexing of words is: the walk of the branch counts what it
/// finds, then the reading counts what it read.
fn index_progress(job: &crate::index::IndexJob) -> String {
    if job.done() == 0 {
        format!("Indexing: {} files found", fmt_num(job.total() as u64))
    } else {
        format!(
            "Indexing {} of {}",
            fmt_num(job.done() as u64),
            fmt_num(job.total() as u64)
        )
    }
}

/// How to leave the usual editors. Xylem cannot close them for you, as a key
/// could lose what was being edited.
fn quit_keys(program: &str) -> &'static str {
    match program {
        "hexedit" => {
            "Ctrl+X saves and quits, Ctrl+C quits without saving (on Unknown command, Space first)"
        }
        "vi" | "vim" | "nvim" | "view" | "bvi" => "Esc, then :q (:q! quits without saving)",
        "nano" => "Ctrl+X",
        "mpv" => "q (Space pauses, ← → go back and on, < > the files, 9 0 the volume)",
        "micro" => "Ctrl+Q",
        "emacs" => "Ctrl+X, then Ctrl+C",
        _ => "quit this program",
    }
}

fn draw_terminal(frame: &mut Frame, term: &mut Terminal, colors: TerminalTheme, area: Rect) {
    draw_terminal_panel(frame, term, colors, " Terminal ", area);
}

fn draw_terminal_panel(
    frame: &mut Frame,
    term: &mut Terminal,
    colors: TerminalTheme,
    title: impl Into<Line<'static>>,
    area: Rect,
) {
    let block = panel(title, true);
    let inner = block.inner(area);
    term.resize(inner.height, inner.width);
    hit(inner, Spot::Pty);
    // Starts from the terminal's own colors, so that `apply_theme` sees the
    // cells the shell has not painted as default ones.
    frame.render_widget(Clear, inner);
    let parser = term.parser();
    let screen = parser.screen();
    let mut cursor = tui_term::widget::Cursor::default();
    cursor.hide();
    frame.render_widget(
        tui_term::widget::PseudoTerminal::new(screen)
            .block(block)
            .cursor(cursor),
        area,
    );
    let t = theme();
    term::apply_theme(frame.buffer_mut(), inner, colors, t.text, t.background);
    // The real cursor, where the shell left it (not while looking back).
    if !screen.hide_cursor() && screen.scrollback() == 0 {
        let (row, col) = screen.cursor_position();
        frame.set_cursor_position((inner.x + col, inner.y + row));
    }
}

/// With `xy --view`, the modes drawn with no frame (docs/plans/cli-view.md):
/// those of lines of text, which a selection of the terminal copies. A table
/// keeps its grid and a picture its frame.
fn frameless_mode(mode: ViewMode) -> bool {
    !matches!(mode, ViewMode::Table | ViewMode::Image)
}

/// `frameless`: no frame around the lines, which start at the first column
/// of the screen, so the terminal's own selection copies the text alone.
fn draw_viewer_body(frame: &mut Frame, v: &mut Viewer, title: String, area: Rect, frameless: bool) {
    let bare = v.focused() || (frameless && frameless_mode(v.mode));
    let inner = if bare {
        area
    } else {
        panel("", false).inner(area)
    };
    v.page = inner.height as usize;
    v.width = inner.width as usize;

    if v.mode == ViewMode::Table
        && let Some(t) = &mut v.table
    {
        t.show_cursor_col(v.width);
        draw_table_grid(frame, t, title, area);
        return;
    }
    if v.mode == ViewMode::Image {
        if !bare {
            frame.render_widget(panel(title, true), area);
        }
        // The contents of a PDF cover the page: no picture under them, which
        // the terminal's graphics would draw over the list.
        let shown = v
            .picture()
            .filter(|_| v.pdf_contents.is_none())
            .filter(|_| !v.reader.as_ref().is_some_and(|r| r.notes_view.is_some()))
            .and_then(|picture| {
                // A page is text and lines, which a terminal that paints
                // pictures is sent exact; a photograph, in fewer bytes.
                let kind = if v.is_pdf() || v.is_book() {
                    crate::graphics::Kind::Page
                } else {
                    crate::graphics::Kind::Photo
                };
                draw_picture(frame.buffer_mut(), picture, inner, v.picture_view(), kind)
            });
        if v.picture().is_some() {
            v.set_picture_shown(shown);
            // The pixels of a cell: the terminal's, or two to a cell, one
            // over the other, in half blocks.
            let cell = crate::graphics::cell().unwrap_or((1, 2));
            v.set_picture_place(shown.map(|_| crate::viewer::PicturePlace {
                area: (inner.x, inner.y, inner.width, inner.height),
                cell,
            }));
        }
        // The part being picked with the mouse: its border, over the cells
        // of the picture.
        if let Some((x, y, w, h)) = v.picking() {
            let part = Rect::new(x, y, w, h).intersection(inner);
            if !part.is_empty() {
                let t = theme();
                frame.render_widget(
                    Block::bordered().border_style(Style::new().fg(t.active_border)),
                    part,
                );
            }
        }
        return;
    }
    let mark = highlight(true).add_modifier(Modifier::BOLD);
    let digits = v.total_lines().to_string().len().max(1);
    let show_numbers =
        v.line_numbers && matches!(v.mode, ViewMode::Text | ViewMode::Rendered | ViewMode::Tree);
    let t = theme();
    let lines: Vec<Line> = v
        .styled(inner.height as usize)
        .into_iter()
        .map(|row| {
            let mut spans = Vec::new();
            if show_numbers {
                match row.line_num {
                    Some(num) => {
                        spans.push(Span::styled(
                            format!("{num:>digits$} "),
                            Style::new().fg(t.dim),
                        ));
                    }
                    None => {
                        spans.push(Span::styled(
                            format!("{:>digits$} ", ""),
                            Style::new().fg(t.dim),
                        ));
                    }
                }
                spans.push(Span::styled("│ ", Style::new().fg(t.border)));
            }
            for (text, color, marked, modifier) in row.segments {
                let plain = Style::new().add_modifier(modifier);
                spans.push(match (marked, color) {
                    (true, _) => Span::styled(text, mark),
                    (false, Some(c)) => Span::styled(text, plain.fg(c)),
                    (false, None) => Span::styled(text, plain),
                });
            }
            Line::from(spans)
        })
        .collect();
    // The links of a guide, where they are on screen: a click follows one.
    let gutter = if show_numbers { digits as u16 + 3 } else { 0 };
    for (id, row, from, to) in v.jumps_on_screen() {
        let x = inner.x.saturating_add(gutter).saturating_add(from as u16);
        let width = (to - from) as u16;
        let spot = Rect::new(x, inner.y + row as u16, width, 1);
        hit(spot.intersection(inner), Spot::Link(id));
    }
    if bare {
        frame.render_widget(Paragraph::new(lines), area);
    } else {
        frame.render_widget(Paragraph::new(lines).block(panel(title, true)), area);
    }
    // The images of a book, inside its lines and as figures: the terminal
    // holds each one, and the cells the page reserved for it say which part
    // of it to draw. One not decoded yet leaves its cells empty, and is
    // asked for.
    v.set_picture_ink(ink_color(theme().text));
    for p in v.pictures_on_screen() {
        let x = usize::from(inner.x) + usize::from(gutter) + p.col;
        let y = usize::from(inner.y) + p.row;
        if x + usize::from(p.cols) > usize::from(inner.right()) || y >= usize::from(inner.bottom())
        {
            continue;
        }
        let Some(picture) = v.page_picture(p.index, (p.cols, p.rows)) else {
            continue;
        };
        let cells = (p.cols, p.rows);
        // The rows of it inside the frame.
        let shown = p.shown.min(inner.bottom() - y as u16);
        let Some(fill) = crate::graphics::show_small(
            picture.key,
            &picture.rgba,
            picture.size,
            cells,
            (x as u16, y as u16),
            (p.first, shown),
            behind(),
        ) else {
            continue;
        };
        for row in 0..shown {
            for col in 0..p.cols {
                if let Some(cell) = frame
                    .buffer_mut()
                    .cell_mut((x as u16 + col, y as u16 + row))
                {
                    fill_cell(cell, fill, col, p.first + row);
                }
            }
        }
    }
}

/// The color a formula of a book is drawn in, for the color of the text: the
/// color itself when the theme gives it in RGB; for one of the terminal's
/// own colors, the tone most terminals show for it, since Xylem cannot know
/// the one this terminal has. It need not be exact: it is the text's color
/// more or less, on the same background the text is read on. `None` for the
/// terminal's default color, which may be anything.
fn ink_color(text: Color) -> Option<[u8; 3]> {
    const ANSI: [[u8; 3]; 16] = [
        [0, 0, 0],
        [205, 49, 49],
        [13, 188, 121],
        [229, 229, 16],
        [36, 114, 200],
        [188, 63, 188],
        [17, 168, 205],
        [204, 204, 204],
        [118, 118, 118],
        [241, 76, 76],
        [35, 209, 139],
        [245, 245, 67],
        [59, 142, 234],
        [214, 112, 214],
        [41, 184, 219],
        [242, 242, 242],
    ];
    let indexed = |n: u8| match n {
        0..=15 => ANSI[usize::from(n)],
        16..=231 => {
            let n = n - 16;
            let level = |v: u8| if v == 0 { 0 } else { 55 + 40 * v };
            [level(n / 36), level(n / 6 % 6), level(n % 6)]
        }
        _ => [8 + 10 * (n - 232); 3],
    };
    Some(match text {
        Color::Rgb(r, g, b) => [r, g, b],
        Color::Indexed(n) => indexed(n),
        Color::Black => ANSI[0],
        Color::Red => ANSI[1],
        Color::Green => ANSI[2],
        Color::Yellow => ANSI[3],
        Color::Blue => ANSI[4],
        Color::Magenta => ANSI[5],
        Color::Cyan => ANSI[6],
        Color::Gray => ANSI[7],
        Color::DarkGray => ANSI[8],
        Color::LightRed => ANSI[9],
        Color::LightGreen => ANSI[10],
        Color::LightYellow => ANSI[11],
        Color::LightBlue => ANSI[12],
        Color::LightMagenta => ANSI[13],
        Color::LightCyan => ANSI[14],
        Color::White => ANSI[15],
        Color::Reset => return None,
    })
}

/// The color of the theme behind a picture, for a terminal that paints it:
/// exact when the theme gives it in RGB, else the tone most terminals show
/// for the color it names (black for the terminal's own default).
fn behind() -> crate::graphics::Behind {
    let background = theme().background;
    crate::graphics::Behind {
        color: ink_color(background).unwrap_or([0, 0, 0]),
        exact: matches!(background, Color::Rgb(..)),
    }
}

/// Makes `cell` one of a picture the terminal draws: the cell of column `col`
/// and row `row` of the picture, filled as `fill` says.
fn fill_cell(cell: &mut ratatui::buffer::Cell, fill: crate::graphics::Fill, col: u16, row: u16) {
    use ratatui::buffer::CellDiffOption;
    match fill {
        crate::graphics::Fill::Placeholders([r, g, b]) => {
            cell.set_symbol(&crate::graphics::placeholder(col, row))
                .set_fg(Color::Rgb(r, g, b))
                .set_diff_option(CellDiffOption::ForcedWidth(std::num::NonZeroU16::MIN));
        }
        crate::graphics::Fill::Skip => {
            cell.set_diff_option(CellDiffOption::Skip);
        }
    }
}

/// A picture, with the terminal's graphics where it has them (see
/// `graphics`), else in half blocks: each cell shows two pixels, the upper one in the
/// color of the character and the lower one in the color behind it. Where the
/// picture is transparent, or ends in half a row, the screen behind shows,
/// whatever its color is. Only the characters and the colors go to the
/// terminal, never a byte of the file.
fn draw_picture(
    buf: &mut ratatui::buffer::Buffer,
    picture: &crate::viewer::image::Picture,
    area: Rect,
    view: crate::viewer::image::View,
    kind: crate::graphics::Kind,
) -> Option<crate::viewer::image::Shown> {
    use crate::viewer::image;
    let bg = match theme().background {
        Color::Rgb(r, g, b) => [r, g, b],
        _ => [0, 0, 0],
    };
    let rgb = |[r, g, b]: [u8; 3]| Color::Rgb(r, g, b);
    // With the terminal's graphics. By Kitty's protocol the image is in the
    // terminal, and each cell says which part of it to draw there: the
    // cells are text like any other, so a menu drawn over them hides only
    // those. Painted (Sixel, iTerm2's protocol), the cells are left alone,
    // and `graphics` sees which of them a menu took.
    let frame = (area.width, area.height);
    if let Some((plan, shown, fill)) =
        crate::graphics::show(picture, (area.x, area.y), frame, view, behind(), kind)
    {
        for row in 0..plan.rows {
            for col in 0..plan.cols {
                let at = (area.x + plan.x + col, area.y + plan.y + row);
                if let Some(cell) = buf.cell_mut(at) {
                    fill_cell(cell, fill, col, row);
                }
            }
        }
        return Some(shown);
    }
    // In half blocks: two pixels to a cell.
    let frame = (u32::from(area.width), u32::from(area.height) * 2);
    let fit = image::blocks_fit(picture.original(), frame);
    let shown = image::layout(picture.original(), picture.size(), frame, fit, view)?;
    // In sextants or octants, when the option says so: twice the columns
    // and more rows, two colors a cell.
    let grid = crate::graphics::grid();
    if grid != crate::graphics::Grid::Half {
        let cells = (area.width, area.height);
        let mosaic = crate::graphics::mosaic(picture, cells, bg, shown.part, shown.out, grid);
        for row in 0..mosaic.rows {
            for col in 0..mosaic.cols {
                let at = (area.x + mosaic.x + col, area.y + mosaic.y + row);
                if let (Some(cell), Some((character, front, behind))) =
                    (buf.cell_mut(at), mosaic.tile(col, row))
                {
                    let mut text = [0u8; 4];
                    cell.set_symbol(character.encode_utf8(&mut text))
                        .set_fg(rgb(front))
                        .set_bg(rgb(behind));
                }
            }
        }
        return Some(shown);
    }
    let fitted = if !view.enlarged() {
        picture.fit(area.width, area.height, bg)
    } else {
        picture.fit_part(area.width, area.height, bg, shown.part, shown.out)
    };
    for row in 0..fitted.rows {
        for col in 0..fitted.cols {
            let at = (area.x + fitted.x + col, area.y + fitted.y + row);
            if let Some(cell) = buf.cell_mut(at) {
                match fitted.cell(col, row) {
                    (Some(upper), Some(lower)) => {
                        cell.set_symbol("▀").set_fg(rgb(upper)).set_bg(rgb(lower));
                    }
                    (Some(upper), None) => {
                        cell.set_symbol("▀").set_fg(rgb(upper));
                    }
                    (None, Some(lower)) => {
                        cell.set_symbol("▄").set_fg(rgb(lower));
                    }
                    (None, None) => {}
                }
            }
        }
    }
    Some(shown)
}

/// How wide a column of the grid is drawn when it starts at `used`: its width,
/// or None when it does not fit. The first one shown is cut to the screen
/// instead, so that a column wider than the screen still shows its start.
fn grid_column_width(
    grid: &crate::viewer::table::TableGrid,
    col: usize,
    used: usize,
    width: usize,
) -> Option<usize> {
    let w = grid.col_widths.get(col).copied().unwrap_or(8);
    if used + w <= width {
        Some(w)
    } else if col == grid.scroll_col && width > used + 1 {
        Some(width - used - 1)
    } else {
        None
    }
}

/// Render the tabular grid view for spreadsheets, CSV, DBF and SQLite.
fn draw_table_grid(
    frame: &mut Frame,
    grid: &crate::viewer::table::TableGrid,
    title: String,
    area: Rect,
) {
    let t = theme();
    let inner = panel("", false).inner(area);
    if inner.height < 2 || inner.width < 4 {
        return;
    }

    let page_rows = usize::from(inner.height).saturating_sub(viewer::TABLE_CHROME);
    let total_rows = grid.visible_row_count();
    let col_count = grid.headers.len();
    let row_num_width = grid.row_number_width();

    let mut lines = Vec::new();

    // 1. Column Headers Line
    let mut header_spans = Vec::new();
    header_spans.push(Span::styled(
        format!("{:>width$} │ ", "#", width = row_num_width),
        Style::new().fg(t.border),
    ));

    let mut current_width = row_num_width + 3;
    let max_avail_width = inner.width as usize;

    for col_idx in grid.scroll_col..col_count {
        let Some(w) = grid_column_width(grid, col_idx, current_width, max_avail_width) else {
            break;
        };
        let header_name = grid.headers.get(col_idx).map(|s| s.as_str()).unwrap_or("");
        let is_selected_col = col_idx == grid.cursor_col;
        let style = if is_selected_col {
            Style::new().fg(t.key).add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(t.dim)
        };
        header_spans.push(Span::styled(format!("{} ", fit(header_name, w)), style));
        header_spans.push(Span::styled("│ ", Style::new().fg(t.border)));
        current_width += w + 2;
    }
    lines.push(Line::from(header_spans));

    // 2. Data Rows
    for r_offset in 0..page_rows {
        let display_row_idx = grid.scroll_row + r_offset;
        if display_row_idx >= total_rows {
            break;
        }
        let Some(real_row_idx) = grid.file_row(display_row_idx) else {
            break;
        };
        // A row the window has not read yet shows as `…` until it comes.
        let row_data = grid.row(real_row_idx);
        let is_cursor_row = display_row_idx == grid.cursor_row;

        let mut row_spans = Vec::new();
        let is_marked = grid.marked.contains(&real_row_idx);
        let num_style = if is_marked {
            Style::new().fg(t.key).add_modifier(Modifier::BOLD)
        } else if is_cursor_row {
            Style::new().fg(t.key)
        } else {
            Style::new().fg(t.dim)
        };

        row_spans.push(Span::styled(
            format!(
                "{:>width$}{}│ ",
                real_row_idx + 1,
                if is_marked { "*" } else { " " },
                width = row_num_width
            ),
            num_style,
        ));

        let mut cur_w = row_num_width + 3;
        for col_idx in grid.scroll_col..col_count {
            let Some(w) = grid_column_width(grid, col_idx, cur_w, max_avail_width) else {
                break;
            };
            let cell_text = match row_data {
                Some(row) => row.cells.get(col_idx).map_or("", |s| s.as_str()),
                None if col_idx == grid.scroll_col => "…",
                None => "",
            };
            let is_active_cell = is_cursor_row && col_idx == grid.cursor_col;

            let cell_style = if is_active_cell {
                highlight(true).add_modifier(Modifier::BOLD)
            } else if is_cursor_row {
                Style::new().fg(t.text)
            } else {
                Style::new().fg(t.dim)
            };

            let formatted_cell = format!("{} ", fit(cell_text, w));
            row_spans.push(Span::styled(formatted_cell, cell_style));
            row_spans.push(Span::styled("│ ", Style::new().fg(t.border)));
            let cell = Rect::new(
                inner.x.saturating_add(cur_w as u16),
                inner.y + 1 + r_offset as u16,
                (w + 2) as u16,
                1,
            );
            let spot = Spot::Cell {
                row: display_row_idx,
                col: col_idx,
            };
            hit(cell.intersection(inner), spot);
            cur_w += w + 2;
        }
        lines.push(Line::from(row_spans));
    }

    // 3. Status / Active Cell Full Content at Bottom
    let active_content = grid.active_cell().unwrap_or("");
    let filter_notice = grid
        .filter_text()
        .map_or_else(String::new, |f| format!(" [{f}] "));

    let bottom_text = format!(
        "Cell: {}{} │ Content: {}{}",
        crate::viewer::tabular_loader::column_letter(grid.cursor_col),
        grid.cursor_file_row(),
        active_content,
        filter_notice
    );
    lines.push(Line::from(Span::styled(
        fit(&bottom_text, max_avail_width),
        Style::new().fg(t.key),
    )));

    frame.render_widget(Paragraph::new(lines).block(panel(title, true)), area);
}

/// The style of a key in the footers. It also carries `mouse::KEY_MARK`,
/// which shows nothing, for the mouse to tell the keys by whatever the theme.
pub fn key_style() -> Style {
    Style::new()
        .fg(theme().key)
        .add_modifier(Modifier::BOLD)
        .remove_modifier(mouse::KEY_MARK)
}

fn key(k: &str) -> Span<'static> {
    Span::styled(k.to_string(), key_style())
}

fn menu_line(title: &str, entries: &[(&str, &str)]) -> Line<'static> {
    let mut spans = vec![Span::styled(
        format!("{title:<9}"),
        Style::new().add_modifier(Modifier::BOLD),
    )];
    for (k, desc) in entries {
        if !k.is_empty() {
            spans.push(key(k));
        }
        // Each part of a long hint is an entry of its own, so that a narrow
        // screen loses its last parts and not the whole hint.
        for (i, part) in desc.split(" · ").enumerate() {
            if i > 0 {
                spans.push(entry_end());
            }
            let sep = if i > 0 { " · " } else { " " };
            spans.push(Span::raw(format!("{sep}{part}")));
        }
        spans.push(Span::raw("   "));
        spans.push(entry_end());
    }
    Line::from(spans)
}

/// Marks the end of an entry in a menu line: where `fit_menu` may cut it.
fn entry_end() -> Span<'static> {
    Span::raw("")
}

/// Marks the end of a word of `menu_words`, which `fit_menu` may shorten.
/// Empty, so the style only tells it apart.
fn word_end() -> Span<'static> {
    Span::styled("", Style::new().add_modifier(Modifier::HIDDEN))
}

/// The fewest letters a shortened word keeps (fewer than this reads as noise).
const WORD_FLOOR: usize = 3;

/// Makes a menu line fit in `width` columns, never cutting an entry by
/// accident: first the words of `menu_words` are shortened, all to the same
/// number of letters and never losing their key; then entries go from the end,
/// with a `…` where they were. In a line of keys the last entry (F4, Esc)
/// stays. A line that does not end with an entry (a message added to it) is
/// left as it is.
fn fit_menu(line: Line<'static>, width: usize) -> Line<'static> {
    let ends_with_entry = line.spans.last().is_some_and(|s| s.content.is_empty());
    if fits(&line.spans, width) || !ends_with_entry {
        return line;
    }
    // The entries, each with its end marker.
    let mut entries: Vec<Vec<Span<'static>>> = Vec::new();
    let mut current = Vec::new();
    for span in line.spans {
        let end = span.content.is_empty();
        current.push(span);
        if end {
            entries.push(std::mem::take(&mut current));
        }
    }
    let is_word = |e: &[Span]| e.last().is_some_and(|s| s.style == word_end().style);
    let words = entries.iter().any(|e| is_word(e));

    if words {
        let longest = entries
            .iter()
            .filter(|e| is_word(e))
            .map(|e| word_label(e).chars().count())
            .max()
            .unwrap_or(0);
        let mut limit = longest;
        while limit > WORD_FLOOR {
            limit -= 1;
            let short: Vec<Vec<Span<'static>>> = entries
                .iter()
                .map(|e| {
                    if is_word(e) {
                        shorten_word(e, limit)
                    } else {
                        e.clone()
                    }
                })
                .collect();
            entries = short;
            if fits(&entries.concat(), width) {
                return Line::from(entries.concat());
            }
        }
    }

    // Entries go from the end; the first (the title) always stays, and so does
    // the last of a line of keys when it is a key (F4, Esc), not a legend.
    let starts_with_key = |e: &[Span]| e.first().is_some_and(|s| s.style == key("x").style);
    let keep_last =
        !words && entries.len() > 2 && entries.last().is_some_and(|e| starts_with_key(e));
    let last = keep_last.then(|| entries.pop()).flatten();
    let mut keep = entries.len();
    while keep > 1 {
        keep -= 1;
        let mut spans = entries[..keep].concat();
        // Apart from what comes before it: a hint has no space at its end.
        let spaced = spans
            .iter()
            .rev()
            .find(|s| !s.content.is_empty())
            .is_none_or(|s| s.content.ends_with(' '));
        let more = if spaced { "… " } else { " … " };
        spans.push(Span::styled(more, Style::new().fg(theme().dim)));
        if let Some(last) = &last {
            spans.extend(last.iter().cloned());
        }
        if fits(&spans, width) {
            return Line::from(spans);
        }
    }
    Line::from(entries[..1].concat())
}

/// Whether `spans` fit in `width` columns; the spaces at the end may go past
/// the edge.
fn fits(spans: &[Span], width: usize) -> bool {
    let text: String = spans.iter().map(|s| s.content.as_ref()).collect();
    Line::raw(text.trim_end()).width() <= width
}

/// The text of a word of `menu_words`, as it reads: "eXecute", "usage (W)".
fn word_label(entry: &[Span]) -> String {
    let text: String = entry.iter().map(|s| s.content.as_ref()).collect();
    text.trim_end().trim_start_matches("· ").to_string()
}

/// A word of `menu_words` cut to `limit` letters, keeping its key: "Compare
/// branch" → "Compar", "eXecute" → "eXecu", "· usage (W)" → "· us(W)" or "· (W)".
fn shorten_word(entry: &[Span<'static>], limit: usize) -> Vec<Span<'static>> {
    if word_label(entry).chars().count() <= limit {
        return entry.to_vec();
    }
    // [prefix], key, suffix (with its space), end marker.
    let (prefix, key, suffix, end) = match entry {
        [k, s, e] => (None, k, s, e),
        [p, k, s, e] => (Some(p), k, s, e),
        _ => return entry.to_vec(),
    };
    // A second word goes whole ("Compare branch" → "Compare", never
    // "Compare bra"); only the first one is cut letter by letter.
    let cut = |text: &str, n: usize| -> String {
        let text = text.trim_end();
        if text.chars().count() <= n {
            return text.to_string();
        }
        let t: String = text.chars().take(n).collect();
        match t.split_once(' ') {
            Some((head, _)) => head.to_string(),
            None => t,
        }
    };
    let mut out = Vec::new();
    match prefix {
        // "· usage (" + W + ") ": the name shrinks, the key stays in parentheses.
        Some(p) if p.content.ends_with('(') => {
            let deco = if p.content.starts_with("· ") {
                "· "
            } else {
                ""
            };
            let name = p.content[deco.len()..p.content.len() - 1].trim_end();
            let name = cut(name, limit.saturating_sub(3));
            out.push(Span::styled(format!("{deco}{name}("), p.style));
            out.push(key.clone());
            out.push(Span::styled(") ", suffix.style));
        }
        // "e" + X + "ecute ": what comes after the key shrinks.
        Some(p) => {
            let room = limit.saturating_sub(p.content.chars().count() + 1);
            out.push(p.clone());
            out.push(key.clone());
            out.push(Span::styled(
                format!("{} ", cut(&suffix.content, room)),
                suffix.style,
            ));
        }
        // C + "ompare branch ".
        None => {
            out.push(key.clone());
            let room = limit.saturating_sub(1);
            out.push(Span::styled(
                format!("{} ", cut(&suffix.content, room)),
                suffix.style,
            ));
        }
    }
    out.push(end.clone());
    out
}

/// Splits `text` into lines of at most `width` columns, at spaces.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(line) if line.chars().count() + 1 + word.chars().count() <= width => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_string()),
        }
    }
    lines
}

/// Cuts or pads with spaces to fit `width` columns.
fn fit(s: &str, width: usize) -> String {
    use unicode_width::UnicodeWidthStr;
    // Columns on the screen, not characters: an emoji or a CJK letter takes
    // two, and counting it as one pushed the rest of the line out.
    let len = s.width();
    if len <= width {
        return format!("{s}{}", " ".repeat(width - len));
    }
    let mut out = String::new();
    let mut used = 0;
    for c in s.chars() {
        let w = char_width(c);
        if used + w > width.saturating_sub(1) {
            break;
        }
        out.push(c);
        used += w;
    }
    out.push('…');
    used += 1;
    // A wide letter that did not fit leaves a column: a space keeps the width.
    out.push_str(&" ".repeat(width.saturating_sub(used)));
    out
}

/// Pads with spaces to `width` columns on the screen, which `format!`'s
/// `{:<width$}` does not do: it counts characters, and a CJK letter or an
/// emoji takes two columns.
fn pad(s: &str, width: usize) -> String {
    use unicode_width::UnicodeWidthStr;
    format!("{s}{}", " ".repeat(width.saturating_sub(s.width())))
}

/// Shortens the path of the viewer's header (its second span) from the
/// left when the header does not fit, so that what comes after it (which
/// file of several, a filter, a problem) stays on the screen: a long path
/// cut on the right hid `[file 1 of 2]`. The file's name, at the end, is
/// the last to go.
fn fit_title_path(title: &mut [Span<'static>], width: usize) {
    use unicode_width::UnicodeWidthStr;
    let total: usize = title.iter().map(|s| s.content.width()).sum();
    let Some(path) = title.get_mut(1) else { return };
    if total <= width {
        return;
    }
    let path_width = path.content.width();
    // Never less than a few columns of it, if the rest is very long.
    let room = width.saturating_sub(total - path_width).max(16);
    if room < path_width {
        path.content = fit_tail(&path.content, room).into();
    }
}

/// Like `fit`, but keeps the end of the text: "…/projetos/xt".
fn fit_tail(s: &str, width: usize) -> String {
    use unicode_width::UnicodeWidthStr;
    if s.width() <= width {
        return s.to_string();
    }
    let room = width.saturating_sub(1);
    let mut tail = Vec::new();
    let mut used = 0;
    for c in s.chars().rev() {
        let w = char_width(c);
        if used + w > room {
            break;
        }
        tail.push(c);
        used += w;
    }
    let tail: String = tail.into_iter().rev().collect();
    format!("…{tail}")
}

/// Columns a character takes: none for a control character, as ratatui
/// draws it.
fn char_width(c: char) -> usize {
    unicode_width::UnicodeWidthChar::width(c).unwrap_or(0)
}

/// Number with the configured thousands separator.
fn fmt_num(n: u64) -> String {
    group_digits(n, formats().number.separator())
}

/// 1234567 -> "1,234,567" (with `,`).
fn fmt_time(t: SystemTime) -> String {
    DateTime::<Local>::from(t)
        .format(formats().date.pattern())
        .to_string()
}

/// Permissions in `ls -l` format, e.g.: "-rwxr-xr-x" (on Windows, the
/// attributes: "-r--a").
fn fmt_mode(mode: u32, kind: FileKind) -> String {
    let mut s = String::with_capacity(10);
    s.push(match kind {
        FileKind::File => '-',
        FileKind::Symlink => 'l',
        FileKind::Other => '?',
    });
    s.push_str(&crate::platform::format_mode(mode));
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_says_the_rate_and_the_time_left_where_they_fit() {
        use crate::ops::{OpKind, Source};
        use std::time::Duration;
        let tmp = crate::testing::tempdir();
        let file = tmp.path().join("big.bin");
        std::fs::write(&file, vec![0; 4096]).unwrap();
        let to = tmp.path().join("to");
        std::fs::create_dir(&to).unwrap();
        let source = Source {
            path: file,
            size: 4096,
        };
        let mut op = Operation::transfer(OpKind::Copy, vec![source], &to, None).unwrap();
        let second = |op: &Operation, width| op_lines(op, Vec::new(), width)[1].to_string();

        let before = second(&op, 200);
        assert!(before.ends_with("bytes   Esc cancel"), "{before}");

        op.show_estimate(Duration::from_secs(85), Some(12 * 1024 * 1024));
        let wide = second(&op, 200);
        assert!(
            wide.ends_with("bytes   12.0 MiB/s  1:25 left   Esc cancel"),
            "{wide}"
        );
        // The rate goes first, then the time left.
        let narrower = second(&op, wide.chars().count() as u16 - 1);
        assert!(
            narrower.ends_with("bytes   1:25 left   Esc cancel"),
            "{narrower}"
        );
        assert_eq!(second(&op, narrower.chars().count() as u16 - 1), before);
        assert_eq!(second(&op, 10), before, "as before, cut by the screen");

        // A Move that renames has a time and no rate.
        op.show_estimate(Duration::from_secs(3700), None);
        let renames = second(&op, 200);
        assert!(
            renames.ends_with("bytes   1:01:40 left   Esc cancel"),
            "{renames}"
        );
    }

    #[test]
    fn formats_numbers() {
        let comma = Some(',');
        assert_eq!(group_digits(0, comma), "0");
        assert_eq!(group_digits(999, comma), "999");
        assert_eq!(group_digits(1000, comma), "1,000");
        assert_eq!(group_digits(1234567, comma), "1,234,567");
        assert_eq!(group_digits(1234567, Some('.')), "1.234.567");
        assert_eq!(group_digits(1234567, None), "1234567");
    }

    #[cfg(unix)]
    #[test]
    fn formats_modes() {
        assert_eq!(fmt_mode(0o755, FileKind::File), "-rwxr-xr-x");
        assert_eq!(fmt_mode(0o640, FileKind::Symlink), "lrw-r-----");
    }

    #[test]
    fn fits_names() {
        assert_eq!(fit("abc", 5), "abc  ");
        assert_eq!(fit("abcdef", 4), "abc…");
    }

    #[test]
    fn fits_tails() {
        assert_eq!(fit_tail("/a/b", 10), "/a/b");
        assert_eq!(fit_tail("/home/andre/xt", 6), "…re/xt");
        assert_eq!(fit_tail("/fotos/日本語", 6), "…本語");
    }

    #[test]
    fn wide_letters_take_two_columns() {
        use unicode_width::UnicodeWidthStr;
        // The rest of the line stays where it is (size, date, attributes).
        assert_eq!(fit("emoji 🎉.txt", 14), "emoji 🎉.txt  ");
        assert_eq!(fit("emoji 🎉.txt", 14).width(), 14);
        assert_eq!(fit("日本語.txt", 6), "日本… ");
        // A wide letter that does not fit leaves a space in its place.
        assert_eq!(fit("a日本語", 5), "a日… ");
        assert_eq!(fit("a日本語", 5).width(), 5);
    }

    #[test]
    fn window_follows_selection() {
        let mut state = ListState::default().with_selected(Some(0));
        let (range, local) = visible_window(&mut state, 100, 10);
        assert_eq!((range, local.selected()), (0..10, Some(0)));

        state.select(Some(15));
        let (range, local) = visible_window(&mut state, 100, 10);
        assert_eq!((range, local.selected()), (6..16, Some(9)));

        // Moving up inside the window, it doesn't move.
        state.select(Some(8));
        assert_eq!(visible_window(&mut state, 100, 10).0, 6..16);

        // The list shrank: the window moves back.
        state.select(Some(2));
        assert_eq!(visible_window(&mut state, 5, 10).0, 0..5);
        assert_eq!(visible_window(&mut state, 0, 10).0, 0..0);
    }

    #[test]
    fn menu_highlights_first_uppercase_letter() {
        let line = menu_words("", &["Copy", "eXecute"]);
        let keys: Vec<&str> = line
            .spans
            .iter()
            // The key letters are the bold parts (the theme may
            // be getting switched by another test at the same time).
            .filter(|s| {
                s.style.add_modifier.contains(Modifier::BOLD) && !s.content.trim().is_empty()
            })
            .map(|s| s.content.as_ref())
            .collect();
        assert_eq!(keys, ["C", "X"]);
        let text: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
        assert_eq!(text.trim(), "Copy eXecute");
    }

    #[test]
    fn splash_shows_the_name_in_the_middle() {
        use ratatui::{Terminal, backend::TestBackend};
        let t = Theme::classic();
        let screen = |w: u16, h: u16| {
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            term.draw(|f| draw_splash(f, &t)).unwrap();
            term.backend().buffer().clone()
        };
        let buf = screen(80, 24);
        let row = |y: u16| {
            let line: String = (0..80).map(|x| buf[(x, y)].symbol()).collect();
            line.trim_matches(|c| c == ' ' || c == '│').to_string()
        };
        // 13 rows centered in 24: the box starts at row 5, the art at row 7.
        assert!(row(5).starts_with("┌─"));
        assert_eq!(row(7), SPLASH_ART[0]);
        let x = (0..80).find(|&x| buf[(x, 7)].symbol() == "█").unwrap();
        assert_eq!(x, (80 - 44) / 2);
        assert_eq!(buf[(x, 7)].fg, t.active_border);
        assert_eq!(buf[(x + 2, 7)].symbol(), "╗");
        assert_eq!(buf[(x + 2, 7)].fg, t.dim);
        assert_eq!(row(14), "F I L E   M A N A G E R");
        assert_eq!(row(16), concat!("v", env!("CARGO_PKG_VERSION")));
        // Too small for it: nothing.
        let small = screen(57, 24);
        assert!(small.content().iter().all(|c| c.symbol() == " "));
        let low = screen(80, 12);
        assert!(low.content().iter().all(|c| c.symbol() == " "));
    }

    #[test]
    fn the_help_is_drawn_over_the_seek_box() {
        use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        use ratatui::{Terminal, backend::TestBackend};
        let tmp = crate::testing::tempdir();
        let mut app = App::new(tmp.path().to_path_buf());
        let screen = |app: &mut App| {
            let mut term = Terminal::new(TestBackend::new(100, 30)).unwrap();
            term.draw(|f| draw(f, app)).unwrap();
            let buf = term.backend().buffer().clone();
            buf.content().iter().map(|c| c.symbol()).collect::<String>()
        };
        let press = |app: &mut App, code| app.handle_key(KeyEvent::new(code, KeyModifiers::NONE));
        press(&mut app, KeyCode::Char('k'));
        assert!(app.seek.is_some());
        assert!(screen(&mut app).contains("Tab: where"));
        press(&mut app, KeyCode::F(1));
        assert!(app.help.is_some());
        assert!(
            !screen(&mut app).contains("Tab: where"),
            "the help is on top"
        );
        press(&mut app, KeyCode::Esc);
        assert!(screen(&mut app).contains("Tab: where"), "and it comes back");
    }

    #[test]
    fn the_seek_box_shows_what_to_type_where_it_looks_and_why_nothing() {
        use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        use ratatui::{Terminal, backend::TestBackend};
        let tmp = crate::testing::tempdir();
        // No index of this machine answers here.
        crate::index::TEST_BASE.with_borrow_mut(|b| *b = Some(tmp.path().join(".ix")));
        std::fs::write(tmp.path().join("a.txt"), "x").unwrap();
        let mut app = App::new(tmp.path().to_path_buf());
        let screen = |app: &mut App| {
            while app.busy() {
                app.tick(std::time::Duration::from_millis(20));
            }
            let mut term = Terminal::new(TestBackend::new(120, 30)).unwrap();
            term.draw(|f| draw(f, app)).unwrap();
            let buf = term.backend().buffer().clone();
            buf.content().iter().map(|c| c.symbol()).collect::<String>()
        };
        let press = |app: &mut App, code| app.handle_key(KeyEvent::new(code, KeyModifiers::NONE));
        press(&mut app, KeyCode::Char('k'));
        let empty = screen(&mut app);
        assert!(empty.contains("Words find files by their name or by the text inside them"));
        assert!(empty.contains("ext = 'pdf' AND size > 1000000"));
        // The five places side by side, and the folder with its files.
        assert!(
            empty.contains(
                "Where  tagged   the list   this folder   folder and subfolders   the whole disk"
            ),
            "{empty}"
        );
        assert!(empty.contains(" · 1 file "), "{empty}");
        // Who answers for the words: no index here, and how to make one.
        assert!(
            empty.contains("Text  no index here: words are looked for in the files themselves"),
            "{empty}"
        );
        assert!(empty.contains("Alt+W indexes this folder"));
        assert!(empty.contains(" seeK ▸ "));
        for c in "ext = 'exe'".chars() {
            press(&mut app, KeyCode::Char(c));
        }
        let none = screen(&mut app);
        assert!(none.contains("Nothing found."), "{none}");
        assert!(none.contains("No file here meets: ext = 'exe'"));
        assert!(none.contains("The extensions here: txt (1)"));
        // How the line is read, before it.
        assert!(none.contains(" SQL ▸ ext = 'exe'"), "{none}");
        assert!(none.contains("↳ a condition in SQL on what is known of each file"));
        assert!(none.contains("Text  not needed: names, dates and sizes answer at once"));
        // A whole query runs on the list: its files, not the folder's.
        for _ in 0.."ext = 'exe'".len() {
            press(&mut app, KeyCode::Backspace);
        }
        for c in "SELECT name FROM files".chars() {
            press(&mut app, KeyCode::Char(c));
        }
        let select = screen(&mut app);
        // In folder and subfolders, the files are read when Enter runs it.
        assert!(select.contains(" SELECT ▸ SELECT name"), "{select}");
        assert!(
            select.contains(" · files counted when Enter runs it"),
            "{select}"
        );
        press(&mut app, KeyCode::Tab);
        let disk = screen(&mut app);
        assert!(
            disk.contains(" · files counted when Enter runs it"),
            "{disk}"
        );
        press(&mut app, KeyCode::Tab);
        press(&mut app, KeyCode::Tab);
        let list = screen(&mut app);
        assert!(list.contains("1 file"), "{list}");
        assert_eq!(
            app.seek.as_ref().unwrap().universe,
            crate::seek::Universe::Visible
        );
    }

    #[test]
    fn the_indexes_show_each_index_and_what_each_key_acts_on() {
        use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        use ratatui::{Terminal, backend::TestBackend};
        let tmp = crate::testing::tempdir();
        crate::catalog::TEST_BASE.with_borrow_mut(|b| *b = Some(tmp.path().join(".cat")));
        crate::index::TEST_BASE.with_borrow_mut(|b| *b = Some(tmp.path().join(".ix")));
        crate::disk_walk::TEST_TOP.with_borrow_mut(|t| *t = Some(tmp.path().to_path_buf()));
        let folder = tmp.path().join("work");
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(folder.join("a.txt"), "x").unwrap();
        let mut app = App::new(folder.clone());
        let screen = |app: &mut App| {
            while app.busy() {
                app.tick(std::time::Duration::from_millis(20));
            }
            // Wide: the temporary folder on Windows is a long path.
            let mut term = Terminal::new(TestBackend::new(200, 30)).unwrap();
            term.draw(|f| draw(f, app)).unwrap();
            let buf = term.backend().buffer().clone();
            buf.content().iter().map(|c| c.symbol()).collect::<String>()
        };
        let press = |app: &mut App, code| app.handle_key(KeyEvent::new(code, KeyModifiers::NONE));
        press(&mut app, KeyCode::Char('k'));
        assert!(screen(&mut app).contains("Alt+N: indexes"));
        app.handle_key(KeyEvent::new(KeyCode::Char('n'), KeyModifiers::ALT));
        let empty = screen(&mut app);
        assert!(empty.contains("Indexes (Alt+N)"), "{empty}");
        assert!(empty.contains("No index yet: W, F or F2 makes one."));
        // The paths are written out (under the home folder, with ~).
        assert!(empty.contains("W words of "), "{empty}");
        assert!(
            empty.contains(&format!(
                "{}work   F files of the disk ",
                std::path::MAIN_SEPARATOR
            )),
            "{empty}"
        );
        assert!(empty.contains("F2 words of another folder"));
        assert!(empty.contains("Esc back to seeK"));
        press(&mut app, KeyCode::Char('f'));
        let made = screen(&mut app);
        assert!(made.contains("Files of the disk"), "{made}");
        assert!(made.contains("2 files"), "{made}");
        assert!(made.contains("1 index kept"), "{made}");
        crate::disk_walk::TEST_TOP.with_borrow_mut(|t| *t = None);
    }

    #[test]
    fn a_cjk_name_in_the_seek_list_keeps_the_divider_in_line() {
        use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        use ratatui::{Terminal, backend::TestBackend};
        let tmp = crate::testing::tempdir();
        std::fs::write(tmp.path().join("中文.txt"), "x").unwrap();
        std::fs::write(tmp.path().join("a.txt"), "x").unwrap();
        let mut app = App::new(tmp.path().to_path_buf());
        let press = |app: &mut App, code| app.handle_key(KeyEvent::new(code, KeyModifiers::NONE));
        press(&mut app, KeyCode::Char('k'));
        for c in "ext = 'txt'".chars() {
            press(&mut app, KeyCode::Char(c));
        }
        while app.busy() {
            app.tick(std::time::Duration::from_millis(20));
        }
        let mut term = Terminal::new(TestBackend::new(120, 30)).unwrap();
        term.draw(|f| draw(f, &mut app)).unwrap();
        let buf = term.backend().buffer();
        let line = |y: u16| (0..120).map(|x| buf[(x, y)].symbol()).collect::<String>();
        // The screen column of the divider after the date, on each result
        // line of the box (the file list behind it has its own bars).
        let dividers: Vec<u16> = (0..30)
            .filter(|&y| line(y).contains(".txt"))
            .filter_map(|y| (40..100).find(|&x| buf[(x, y)].symbol() == "│"))
            .collect();
        assert_eq!(dividers.len(), 2, "{dividers:?}");
        assert_eq!(dividers[0], dividers[1]);
    }

    #[test]
    fn header_shows_the_name_and_version_when_there_is_room() {
        use ratatui::{Terminal, backend::TestBackend};
        let tmp = crate::testing::tempdir();
        let mut app = App::new(tmp.path().to_path_buf());
        let header = |app: &mut App, width: u16| {
            let mut term = Terminal::new(TestBackend::new(width, 20)).unwrap();
            term.draw(|f| draw(f, app)).unwrap();
            let buf = term.backend().buffer();
            (0..width).map(|x| buf[(x, 0)].symbol()).collect::<String>()
        };
        let name = concat!("Xylem v", env!("CARGO_PKG_VERSION"), "  ");
        assert!(header(&mut app, 100).contains(name));
        assert!(!header(&mut app, 60).contains("Xylem"));
        assert!(!header(&mut app, 100).contains("is out"));
        app.update = Some(crate::update::UpdateCheck::known(crate::update::Version(
            999, 0, 0,
        )));
        assert!(header(&mut app, 100).contains("999.0.0 is out"));
        assert!(!header(&mut app, 80).contains("is out"), "only with room");
    }

    /// Row 0 of a screen `width` columns wide and 20 high: as text, and the
    /// cells.
    fn header_row(app: &mut App, width: u16) -> (String, Vec<ratatui::buffer::Cell>) {
        use ratatui::{Terminal, backend::TestBackend};
        let mut term = Terminal::new(TestBackend::new(width, 20)).unwrap();
        term.draw(|f| draw(f, app)).unwrap();
        let buf = term.backend().buffer();
        let cells: Vec<_> = (0..width).map(|x| buf[(x, 0)].clone()).collect();
        (cells.iter().map(|c| c.symbol()).collect(), cells)
    }

    #[test]
    fn header_shows_root_and_ssh_before_the_path() {
        use crate::session::{ADMIN_LABEL, Session};
        let tmp = crate::testing::tempdir();
        let mut app = App::new(tmp.path().to_path_buf());
        let t = theme();
        app.session = Session {
            admin: true,
            ssh: Some("srv01".into()),
        };
        let (text, cells) = header_row(&mut app, 100);
        assert!(
            text.starts_with(&format!(" {ADMIN_LABEL}   SSH srv01  Path: ")),
            "{text:?}"
        );
        // The cells of each badge: text in `background` on `error` / `special`.
        assert_eq!((cells[1].fg, cells[1].bg), (t.background, t.error));
        let s = text.find("SSH").unwrap();
        assert_eq!((cells[s].fg, cells[s].bg), (t.background, t.special));
        app.session = Session {
            admin: false,
            ssh: Some(String::new()),
        };
        assert!(header_row(&mut app, 100).0.starts_with(" SSH  Path: "));
        app.session = Session::default();
        assert!(header_row(&mut app, 100).0.starts_with("Path: "));
    }

    #[test]
    fn header_keeps_root_whole_on_a_narrow_screen() {
        use crate::session::{ADMIN_LABEL, Session};
        let tmp = crate::testing::tempdir();
        let mut app = App::new(tmp.path().to_path_buf());
        app.session = Session {
            admin: true,
            ssh: Some("a-long-machine-name".into()),
        };
        for width in [12, 22, 30, 40] {
            let (text, _) = header_row(&mut app, width);
            assert!(
                text.starts_with(&format!(" {ADMIN_LABEL} ")),
                "{width}: {text:?}"
            );
        }
    }

    #[test]
    fn root_borders_are_red_and_the_focus_thick() {
        use ratatui::{Terminal, backend::TestBackend};
        let corner = |t: &Theme, admin: bool, active: bool| {
            let mut term = Terminal::new(TestBackend::new(10, 3)).unwrap();
            term.draw(|f| f.render_widget(panel_with(t, admin, "", active), f.area()))
                .unwrap();
            let c = term.backend().buffer()[(0, 0)].clone();
            (c.symbol().to_string(), c.fg)
        };
        for t in [
            Theme::classic(),
            Theme::light(),
            Theme::nord(),
            Theme::mono(),
        ] {
            assert_eq!(corner(&t, true, true), ("┏".into(), t.error));
            let normal = if border_type(&t) == BorderType::Rounded {
                "╭"
            } else {
                "┌"
            };
            assert_eq!(corner(&t, true, false), (normal.into(), t.error));
            // Without root, nothing changes.
            assert_eq!(corner(&t, false, true), (normal.into(), t.active_border));
            assert_eq!(corner(&t, false, false), (normal.into(), t.border));
        }
    }

    /// As root, the focused border is thick (`┃`) and red: in `light` (red
    /// focus) and `mono` (no colors) a `┃` thumb in the focus color would be
    /// the border itself.
    #[test]
    fn the_scroll_thumb_stands_out_from_every_border() {
        use ratatui::{Terminal, backend::TestBackend};
        for t in [
            Theme::classic(),
            Theme::light(),
            Theme::nord(),
            Theme::mono(),
        ] {
            for admin in [false, true] {
                for active in [false, true] {
                    let mut term = Terminal::new(TestBackend::new(5, 10)).unwrap();
                    term.draw(|f| f.render_widget(panel_with(&t, admin, "", active), f.area()))
                        .unwrap();
                    let side = term.backend().buffer()[(4, 2)].clone();
                    let (symbol, color) = thumb_cell(&t, admin, active);
                    assert_ne!(
                        (symbol, color),
                        (side.symbol(), side.fg),
                        "{:?} admin={admin} active={active}",
                        t.background
                    );
                }
            }
        }
    }

    #[test]
    fn the_drawn_screen_follows_the_session() {
        use ratatui::{Terminal, backend::TestBackend};
        let tmp = crate::testing::tempdir();
        let mut app = App::new(tmp.path().to_path_buf());
        // (0, 1): the top left corner of the tree, under the header.
        let corner = |app: &mut App| {
            let mut term = Terminal::new(TestBackend::new(100, 20)).unwrap();
            term.draw(|f| draw(f, app)).unwrap();
            let c = term.backend().buffer()[(0, 1)].clone();
            (c.symbol().to_string(), c.fg)
        };
        app.session.admin = true;
        assert_eq!(corner(&mut app), ("┏".into(), theme().error));
        app.session.admin = false;
        assert_ne!(corner(&mut app).0, "┏");
    }

    #[test]
    fn badges_in_mono_are_reversed() {
        let mono = Theme::mono();
        assert!(
            badge_style(&mono, mono.error)
                .add_modifier
                .contains(Modifier::REVERSED)
        );
        let classic = Theme::classic();
        let style = badge_style(&classic, classic.error);
        assert_eq!(
            (style.fg, style.bg),
            (Some(classic.background), Some(classic.error))
        );
        assert!(!style.add_modifier.contains(Modifier::REVERSED));
    }

    #[cfg(unix)]
    #[test]
    fn session_badges_come_before_the_remote_one() {
        use crate::session::{ADMIN_LABEL, Session};
        let tmp = crate::testing::tempdir();
        let Some(remote) = crate::remote::for_tests(tmp.path()) else {
            return;
        };
        let mut app = App::new(tmp.path().to_path_buf());
        app.panes[0] = Pane::from_remote(remote);
        app.session = Session {
            admin: true,
            ssh: Some("srv01".into()),
        };
        let (text, _) = header_row(&mut app, 120);
        let at = |s: &str| text.find(s).unwrap_or_else(|| panic!("{s} in {text:?}"));
        assert!(at(ADMIN_LABEL) < at("SSH srv01") && at("SSH srv01") < at("Path: "));
        assert!(at("Path: ") < at("test@testhost"), "{text:?}");
    }

    /// The footer's rows on a screen `width` columns wide and 20 high.
    #[test]
    fn the_chooser_says_so_in_the_header_and_its_keys_in_the_footer() {
        let tmp = crate::testing::tempdir();
        std::fs::write(tmp.path().join("a.txt"), "a").unwrap();
        let mut app = App::new(tmp.path().to_path_buf());
        app.chooser = Some(crate::chooser::Chooser {
            file: std::path::PathBuf::from("unused"),
            nul: false,
            one: false,
            dir: false,
        });
        app.apply_config(&crate::config::Config::default()).unwrap();
        assert!(header_row(&mut app, 100).0.starts_with(" CHOOSING  Path: "));
        let tree = footer_rows(&mut app, 160).join("\n");
        assert!(tree.contains("Esc cancel"), "{tree}");
        assert!(tree.contains("Enter files"), "{tree}");
        assert!(!tree.contains("choose"), "{tree}");
        app.focus = Focus::Files;
        let files = footer_rows(&mut app, 160).join("\n");
        assert!(files.contains("Enter choose (tagged or this)"), "{files}");

        // A folder: Enter chooses it in the tree, and no longer goes to the files.
        app.chooser.as_mut().unwrap().dir = true;
        app.apply_config(&crate::config::Config::default()).unwrap();
        app.focus = Focus::Tree;
        let tree = footer_rows(&mut app, 160).join("\n");
        assert!(tree.contains("Enter choose this folder"), "{tree}");
        assert!(!tree.contains("Enter files"), "{tree}");
    }

    fn footer_rows(app: &mut App, width: u16) -> Vec<String> {
        use ratatui::{Terminal, backend::TestBackend};
        let mut term = Terminal::new(TestBackend::new(width, 20)).unwrap();
        term.draw(|f| draw(f, app)).unwrap();
        let rows = if app.usage.is_some() {
            3
        } else {
            footer_height(app, width as usize)
        };
        let buf = term.backend().buffer();
        (20 - rows..20)
            .map(|y| (0..width).map(|x| buf[(x, y)].symbol()).collect())
            .collect()
    }

    /// An app on a folder with one file, `b.txt`, the focus on the files.
    fn one_file_app() -> (tempfile::TempDir, App) {
        let tmp = crate::testing::tempdir();
        std::fs::write(tmp.path().join("b.txt"), "b").unwrap();
        let mut app = App::new(tmp.path().to_path_buf());
        app.handle_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        (tmp, app)
    }

    #[test]
    fn j_prompt_says_why_and_its_tree_shows_files() {
        let (tmp, mut app) = one_file_app();
        let key = |app: &mut App, code| app.handle_key(KeyEvent::new(code, KeyModifiers::NONE));
        key(&mut app, KeyCode::Char('j'));
        key(&mut app, KeyCode::Char('x'));
        key(&mut app, KeyCode::Enter);
        // The prompt is still there, saying what was wrong with the path.
        let rows = footer_rows(&mut app, 120);
        assert!(rows[0].contains("COMPARE b.txt with: "), "{rows:?}");
        assert!(rows[1].contains("Cannot compare with"), "{rows:?}");
        // The way to the tree stays on the line.
        assert!(rows[1].contains("F2"), "{rows:?}");
        // F2: the folders, and the files of the one under the cursor.
        key(&mut app, KeyCode::F(2));
        let text = draw_text(&mut app);
        assert!(text.contains("FILE"), "{text}");
        assert!(text.contains("b.txt"), "{text}");
        assert!(text.contains("its files"), "{text}");
        drop(tmp);
    }

    #[test]
    fn a_long_j_message_keeps_f2_on_the_line() {
        let (tmp, mut app) = one_file_app();
        let key = |app: &mut App, code| app.handle_key(KeyEvent::new(code, KeyModifiers::NONE));
        key(&mut app, KeyCode::Char('j'));
        for _ in 0..150 {
            key(&mut app, KeyCode::Char('x'));
        }
        key(&mut app, KeyCode::Enter);
        let rows = footer_rows(&mut app, 120);
        assert!(rows[1].contains("Cannot compare with"), "{rows:?}");
        assert!(rows[1].contains('…'), "{rows:?}");
        assert!(rows[1].contains("F2"), "{rows:?}");
        drop(tmp);
    }

    #[test]
    fn root_badge_leads_the_delete_question() {
        let label = crate::session::ADMIN_LABEL;
        let (_tmp, mut app) = one_file_app();
        app.handle_key(KeyEvent::new(KeyCode::Char('d'), KeyModifiers::NONE));
        assert!(app.confirm.is_some());
        app.session.admin = true;
        let rows = footer_rows(&mut app, 120);
        assert!(
            rows[0].starts_with(&format!(" {label}  DELETE ")),
            "{rows:?}"
        );
        app.session.admin = false;
        assert!(footer_rows(&mut app, 120)[0].starts_with("DELETE "));
    }

    #[test]
    fn root_badge_is_not_on_the_filespec() {
        let (_tmp, mut app) = one_file_app();
        app.apply(Command::Filespec);
        assert!(app.prompt.is_some());
        app.session.admin = true;
        let rows = footer_rows(&mut app, 120);
        assert!(rows[0].starts_with("FILESPEC"), "{rows:?}");
        assert!(!rows[0].contains(crate::session::ADMIN_LABEL), "{rows:?}");
    }

    #[test]
    fn root_badge_moves_the_prompt_cursor() {
        use ratatui::{Terminal, backend::TestBackend};
        let (_tmp, mut app) = one_file_app();
        app.handle_key(KeyEvent::new(KeyCode::Char('r'), KeyModifiers::NONE));
        assert!(app.prompt.is_some());
        let cursor = |app: &mut App| {
            let mut term = Terminal::new(TestBackend::new(120, 20)).unwrap();
            term.draw(|f| draw(f, app)).unwrap();
            term.get_cursor_position().unwrap().x
        };
        app.session.admin = false;
        let plain = cursor(&mut app);
        app.session.admin = true;
        // " ROOT " and the space after it.
        let lead = crate::session::ADMIN_LABEL.len() as u16 + 3;
        assert_eq!(cursor(&mut app), plain + lead);
    }

    #[test]
    fn the_footer_has_two_lines_when_every_menu_fits() {
        let tmp = crate::testing::tempdir();
        let mut app = App::new(tmp.path().to_path_buf());
        assert_eq!(footer_height(&app, 120), 3);
        assert_eq!(footer_height(&app, 250), 2);
        // Holding Ctrl or moving to the file window keeps the height.
        app.held = Some(MenuMode::Ctrl);
        app.focus = Focus::Files;
        assert_eq!(footer_height(&app, 120), 3);
        assert_eq!(footer_height(&app, 250), 2);
        // Two lines: the words, then the hints and the keys.
        let rows = footer_rows(&mut app, 250);
        assert!(rows[0].starts_with("CTRL "), "{rows:?}");
        assert!(rows[0].contains("New date"), "{rows:?}");
        assert!(rows[1].contains("on tagged files in list"), "{rows:?}");
        assert!(rows[1].contains("F4 next menu"), "{rows:?}");
    }

    #[test]
    fn footer_shows_menu_for_mode() {
        let tmp = crate::testing::tempdir();
        let mut app = App::new(tmp.path().to_path_buf());
        let footer = |app: &mut App| footer_rows(app, 140)[0].clone();
        assert!(footer(&mut app).starts_with("DIR "));
        app.held = Some(MenuMode::Ctrl);
        assert!(footer(&mut app).starts_with("CTRL "));
        app.held = None;
        app.sticky = MenuMode::Alt;
        assert!(footer(&mut app).starts_with("ALT "));
        // Each word has its own letter, and the tools come apart.
        let alt = footer(&mut app);
        assert!(
            alt.contains("Prune Quit here Release Sort Usage"),
            "{alt:?}"
        );
        assert!(!alt.contains('('), "{alt:?}");
    }

    #[test]
    fn each_shortcut_is_in_the_menu_of_its_modifier() {
        let tmp = crate::testing::tempdir();
        let mut app = App::new(tmp.path().to_path_buf());
        app.options.git = true;
        let footer = |app: &mut App| footer_rows(app, 200);
        for focus in [Focus::Tree, Focus::Files] {
            app.focus = focus;
            app.held = None;
            let normal = footer(&mut app).join("\n");
            for other in ["Alt+X", "Alt+B", "Ctrl+G"] {
                assert!(!normal.contains(other), "{other} in {normal:?}");
            }
            app.held = Some(MenuMode::Ctrl);
            let ctrl = footer(&mut app);
            assert!(ctrl[0].contains(" Git "), "{ctrl:?}");
            app.held = Some(MenuMode::Alt);
            let alt = footer(&mut app);
            // Alt+X is the terminal, not eXecute (that is X alone).
            assert!(!alt[0].contains("eXecute"), "{alt:?}");
            assert!(alt.last().unwrap().contains("X terminal"), "{alt:?}");
            assert!(alt[0].contains("Bookmarks"), "{alt:?}");
        }
        // Without the Git menu, Ctrl+G does nothing: it is not offered.
        app.options.git = false;
        app.held = Some(MenuMode::Ctrl);
        assert!(!footer(&mut app)[0].contains("Git"));
    }

    /// No command is invisible: each default key's command is in a footer
    /// menu (DIR, FILE, CTRL or ALT) of the window where it works, except
    /// moving around and second keys of commands shown elsewhere.
    #[test]
    fn every_command_is_in_a_menu() {
        use crate::input::Command as C;
        let tmp = crate::testing::tempdir();
        let mut app = App::new(tmp.path().to_path_buf());
        app.options.git = true;
        app.keymap = crate::keymap::Keymap::from_config(&Default::default(), &app.options).unwrap();
        // Moving around, and what has a menu of its own (the terminal's full
        // screen, the Delete confirmation that switches to permanent, the
        // bookmarks list that jumps).
        let exempt = [
            C::Up,
            C::Down,
            C::PageUp,
            C::PageDown,
            C::Home,
            C::End,
            C::Expand,
            C::Collapse,
            C::SwitchPane,
            C::Parent,
            C::Left,
            C::Right,
            C::Back,
            C::TerminalFull,
            C::BookmarkJump,
            // Alt+N moved into seeK: in the windows it only says so.
            C::IndexBranch,
            // Only inside an archive, where the menus show it.
            C::Extract {
                tagged: true,
                paths: false,
            },
            C::Extract {
                tagged: true,
                paths: true,
            },
            C::Delete {
                tagged: false,
                permanent: true,
            },
            C::Delete {
                tagged: true,
                permanent: true,
            },
        ];
        let mut shown: [Vec<C>; 2] = Default::default();
        for (i, focus) in [Focus::Tree, Focus::Files].into_iter().enumerate() {
            app.focus = focus;
            for mode in [MenuMode::Normal, MenuMode::Ctrl, MenuMode::Alt] {
                app.held = Some(mode);
                let menu = idle_menu_spec(&app, focus, mode).only_what_runs(&app);
                let mut binds: Vec<String> = menu
                    .words
                    .iter()
                    .map(|w| format!("{}{}", menu.mods, word_key(w)))
                    .collect();
                for (_, _, b) in &menu.keys {
                    binds.extend(b.iter().map(|b| b.to_string()));
                }
                for b in binds {
                    if let Some(cmd) = app.keymap.lookup_text(&b, focus) {
                        shown[i].push(cmd);
                    }
                }
            }
        }
        let mut missing = Vec::new();
        for (key, focus, cmd) in crate::keymap::default_bindings() {
            if exempt.contains(&cmd) {
                continue;
            }
            let ok = match focus {
                Some(Focus::Tree) => shown[0].contains(&cmd),
                Some(Focus::Files) => shown[1].contains(&cmd),
                None => shown[0].contains(&cmd) || shown[1].contains(&cmd),
            };
            if !ok {
                missing.push(format!("{key} ({cmd:?})"));
            }
        }
        assert!(missing.is_empty(), "not in any menu: {missing:?}");
    }

    #[test]
    fn the_clock_shows_seconds_only_when_asked() {
        let at = chrono::NaiveDate::from_ymd_opt(2026, 11, 13)
            .unwrap()
            .and_hms_opt(9, 5, 7)
            .unwrap();
        let date = formats().date;
        assert_eq!(
            at.format(&clock_pattern(false)).to_string(),
            at.format(date.pattern()).to_string()
        );
        assert!(
            at.format(&clock_pattern(true))
                .to_string()
                .ends_with("09:05:07")
        );
    }

    #[test]
    fn the_small_file_window_grows_with_the_screen() {
        // 8 rows on an ordinary screen, as always; a quarter of a tall or a
        // short one, the tree keeping the most; at least 3 files.
        assert_eq!(small_file_window(31), 8);
        assert_eq!(small_file_window(97), 25);
        assert_eq!(small_file_window(16), SMALL_FILE_WINDOW);
        assert_eq!(small_file_window(12), SMALL_FILE_WINDOW);
    }

    fn text_of(line: &Line) -> String {
        line.spans.iter().map(|s| s.content.as_ref()).collect()
    }

    #[test]
    fn a_menu_too_wide_shortens_its_words_and_then_loses_the_last() {
        let line = menu_words(
            "ALT",
            &[
                "Attributes",
                "Compare branch",
                "eXecute",
                "Sort",
                "· usage (W)",
            ],
        );
        let full = text_of(&line);
        assert_eq!(text_of(&fit_menu(line.clone(), 100)), full);
        // Room for the last word but not its space keeps it all.
        let end = full.trim_end().chars().count();
        assert_eq!(text_of(&fit_menu(line.clone(), end)), full);
        // A little less: the longest words shrink first, all to the same
        // length; a second word goes whole; the key always stays.
        assert_eq!(
            text_of(&fit_menu(line.clone(), end - 7)).trim_end(),
            "ALT      Attributes Compare eXecute Sort · usage (W)"
        );
        assert_eq!(
            text_of(&fit_menu(line.clone(), end - 8)).trim_end(),
            "ALT      Attribute Compare eXecute Sort · usage (W)"
        );
        assert_eq!(
            text_of(&fit_menu(line.clone(), end - 14)).trim_end(),
            "ALT      Attrib Compar eXecut Sort · usa(W)"
        );
        // At the floor, every word has 3 letters; one with its key in
        // parentheses keeps only that.
        let floor = "ALT      Att Com eXe Sor · (W)";
        assert_eq!(
            text_of(&fit_menu(line.clone(), floor.chars().count())).trim_end(),
            floor
        );
        // Less than that: the last words go, and … says so.
        assert_eq!(
            text_of(&fit_menu(line, 22)).trim_end(),
            "ALT      Att Com eXe …"
        );

        // A legend at the end, with no key, goes first.
        let legend = menu_line("", &[("F3", "reread"), ("", "> other disk  ! unreadable")]);
        assert_eq!(
            text_of(&fit_menu(legend, 30)).trim_end(),
            "         F3 reread   …"
        );

        // A long hint loses its last parts, not all of it, and F4 stays.
        let hint = menu_line(
            "",
            &[
                ("", "on tagged files · Copy/Move: no paths"),
                ("F4", "next menu"),
            ],
        );
        assert_eq!(
            text_of(&fit_menu(hint, 50)).trim_end(),
            "          on tagged files … F4 next menu"
        );
    }

    #[test]
    fn a_menu_with_a_message_is_not_cut_by_entries() {
        let mut line = menu_line("", &[("Esc", "cancel")]);
        line.spans
            .push(Span::raw("  a long message that goes past the edge"));
        let full = text_of(&line);
        assert_eq!(text_of(&fit_menu(line, 20)), full);
    }

    /// `word` is one of `words`, the `…` marker, or one of them shortened
    /// on purpose: at least 3 letters, or its key ("eX", "us(W)", "(W)").
    fn is_whole_or_short(word: &str, words: &[&str]) -> bool {
        if word == "…" || words.contains(&word) {
            return true;
        }
        let (stem, key) = match word.find('(') {
            Some(i) => (&word[..i], Some(&word[i..])),
            None => (word, None),
        };
        let stem_ok = stem.is_empty() && key.is_some()
            || words.iter().any(|w| {
                w.starts_with(stem)
                    && (stem.chars().count() >= 3 || stem.chars().any(|c| c.is_uppercase()))
            });
        stem_ok && key.is_none_or(|k| words.contains(&k))
    }

    #[test]
    fn a_narrow_footer_never_cuts_a_word() {
        let tmp = crate::testing::tempdir();
        let mut app = App::new(tmp.path().to_path_buf());
        // Two lines when wide, three when narrow: every word of the narrow
        // footer is a word of the wide one, whole or shortened on purpose.
        for mode in [MenuMode::Normal, MenuMode::Ctrl, MenuMode::Alt] {
            app.held = Some(mode);
            let wide = footer_rows(&mut app, 250).join(" ");
            let words: Vec<&str> = wide.split_whitespace().collect();
            for narrow in footer_rows(&mut app, 60) {
                for word in narrow.split_whitespace() {
                    assert!(
                        is_whole_or_short(word, &words),
                        "{word:?} cut in {narrow:?}"
                    );
                }
            }
        }
        let footer = |app: &mut App, width: u16| {
            use ratatui::{Terminal, backend::TestBackend};
            let mut term = Terminal::new(TestBackend::new(width, 20)).unwrap();
            term.draw(|f| draw(f, app)).unwrap();
            let buf = term.backend().buffer();
            [17, 18, 19].map(|y| (0..width).map(|x| buf[(x, y)].symbol()).collect::<String>())
        };
        // The bookmarks screen has a footer of its own, in its last two rows.
        app.held = None;
        app.bookmarks_view = Some(BookmarksView::default());
        let wide = footer(&mut app, 250);
        for (narrow, wide) in footer(&mut app, 60).iter().zip(&wide).skip(1) {
            let words: Vec<&str> = wide.split_whitespace().collect();
            for word in narrow.split_whitespace() {
                assert!(
                    is_whole_or_short(word, &words),
                    "{word:?} cut in {narrow:?}"
                );
            }
        }
    }

    #[test]
    fn an_archive_menu_leaves_out_what_writes() {
        let tmp = crate::testing::tempdir();
        let mut app = App::new(tmp.path().to_path_buf());
        let footer = |app: &mut App| footer_rows(app, 200)[0].clone();
        app.held = Some(MenuMode::Ctrl);
        assert!(footer(&mut app).contains("Delete"));
        app.archive = Some(tmp.path().join("p.zip"));
        for mode in [MenuMode::Ctrl, MenuMode::Alt] {
            app.held = Some(mode);
            let menu = footer(&mut app);
            for word in ["Attributes", "Delete", "Rename", "Prune", "eXecute"] {
                assert!(!menu.contains(word), "{word} in {menu:?}");
            }
            let kept = if mode == MenuMode::Ctrl {
                "Tag"
            } else {
                "Bookmarks"
            };
            assert!(menu.contains(kept), "{menu:?}");
        }
    }

    fn draw_row0(app: &mut App) -> String {
        draw_row0_at_width(app, 120)
    }

    fn draw_row0_at_width(app: &mut App, width: u16) -> String {
        use ratatui::{Terminal, backend::TestBackend};
        let mut term = Terminal::new(TestBackend::new(width, 20)).unwrap();
        term.draw(|f| draw(f, app)).unwrap();
        let buf = term.backend().buffer();
        (0..width).map(|x| buf[(x, 0)].symbol()).collect()
    }

    fn draw_text(app: &mut App) -> String {
        use ratatui::{Terminal, backend::TestBackend};
        let mut term = Terminal::new(TestBackend::new(140, 20)).unwrap();
        term.draw(|f| draw(f, app)).unwrap();
        let buf = term.backend().buffer();
        (0..20)
            .flat_map(|y| (0..140).map(move |x| (x, y)))
            .map(|(x, y)| buf[(x, y)].symbol())
            .collect()
    }

    /// The cells of the picture on a screen: each row's first cell says
    /// column 0 and they go on with no gap, in the middle of the frame.
    fn picture_cells_hold_together(buf: &ratatui::buffer::Buffer, width: u16, height: u16) {
        let mut rows = 0;
        for y in 0..height {
            let xs: Vec<u16> = (0..width)
                .filter(|&x| buf[(x, y)].symbol().starts_with('\u{10EEEE}'))
                .collect();
            let Some(&first) = xs.first() else { continue };
            rows += 1;
            for (i, &x) in xs.iter().enumerate() {
                assert_eq!(x, first + i as u16, "a gap in row {y}");
                let row = buf[(x, y)].symbol().chars().nth(1).unwrap();
                let expected = crate::graphics::placeholder(i as u16, 0);
                let col = expected.chars().nth(2).unwrap();
                assert_eq!(
                    buf[(x, y)].symbol().chars().nth(2),
                    Some(col),
                    "row {y}, cell {i}"
                );
                let _ = row;
            }
            let (left, right) = (first, width - (first + xs.len() as u16));
            assert!(
                left.abs_diff(right) <= 2,
                "row {y}: {left} cells left, {right} right"
            );
        }
        assert!(rows > 0, "no picture");
    }

    #[test]
    fn a_comic_page_zoomed_moved_and_fitted_again_is_drawn_whole_in_the_middle() {
        use crate::viewer::{LoadOptions, ViewMode, Viewer};
        use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        use ratatui::{Terminal, backend::TestBackend};
        use std::io::Write as _;
        crate::graphics::on_for_test((10, 20));
        let tmp = crate::testing::tempdir();
        let mut app = App::new(tmp.path().to_path_buf());
        let page = |w: u32| {
            crate::viewer::image::tests::encoded(
                crate::viewer::image::Format::Png,
                w,
                150,
                |x, _| [(x % 256) as u8, 0, 0, 255],
            )
        };
        let mut out = std::io::Cursor::new(Vec::new());
        let mut zip = zip::ZipWriter::new(&mut out);
        for (name, w) in [("1.png", 100), ("2.png", 95)] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(&page(w)).unwrap();
        }
        zip.finish().unwrap();
        let path = tmp.path().join("c.cbz");
        std::fs::write(&path, out.into_inner()).unwrap();
        app.viewer = Some(Viewer::open(path, LoadOptions::view(1 << 20)).unwrap());
        let settle = |app: &mut App| {
            let v = app.viewer.as_mut().unwrap();
            let started = std::time::Instant::now();
            while v.table_busy() {
                v.poll_table();
                std::thread::sleep(std::time::Duration::from_millis(2));
                assert!(started.elapsed() < std::time::Duration::from_secs(60));
            }
        };
        settle(&mut app);
        assert_eq!(app.viewer.as_ref().unwrap().mode, ViewMode::Image);
        let (w, h) = (160, 40);
        let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
        let mut frame = |app: &mut App| {
            crate::graphics::begin_frame();
            term.draw(|f| draw(f, app)).unwrap();
            term.backend().buffer().clone()
        };
        frame(&mut app);
        picture_cells_hold_together(&frame(&mut app), w, h);
        let keys = [
            KeyCode::Char('+'),
            KeyCode::Char('+'),
            KeyCode::Right,
            KeyCode::Right,
            KeyCode::Down,
            KeyCode::Char('+'),
            KeyCode::Left,
            KeyCode::Char(' '),
            KeyCode::Char(' '),
            KeyCode::Char(' '),
            KeyCode::Char(' '),
            KeyCode::Char(' '),
            KeyCode::Char('+'),
            KeyCode::Right,
            KeyCode::PageUp,
            KeyCode::PageUp,
        ];
        for key in keys {
            let v = app.viewer.as_mut().unwrap();
            v.handle_key(KeyEvent::new(key, KeyModifiers::NONE));
            settle(&mut app);
            frame(&mut app);
        }
        // Back to the whole page.
        for _ in 0..12 {
            let v = app.viewer.as_mut().unwrap();
            v.handle_key(KeyEvent::new(KeyCode::Char('-'), KeyModifiers::NONE));
            frame(&mut app);
        }
        let v = app.viewer.as_ref().unwrap();
        assert_eq!(v.note.as_deref(), Some("The whole picture shows already"));
        assert_eq!(v.picture_zoom(), None);
        picture_cells_hold_together(&frame(&mut app), w, h);
    }

    #[test]
    fn what_seek_found_says_so_in_the_list_with_the_folder_of_each_file() {
        use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        use ratatui::{Terminal, backend::TestBackend};
        let tmp = crate::testing::tempdir();
        std::fs::create_dir_all(tmp.path().join("src/deep")).unwrap();
        std::fs::write(tmp.path().join("src/deep/a.rs"), "x").unwrap();
        std::fs::write(tmp.path().join("b.txt"), "x").unwrap();
        let mut app = App::new(tmp.path().to_path_buf());
        let press = |app: &mut App, code| app.handle_key(KeyEvent::new(code, KeyModifiers::NONE));
        press(&mut app, KeyCode::Char('k'));
        for c in "ext = 'rs'".chars() {
            press(&mut app, KeyCode::Char(c));
        }
        while app.busy() {
            app.tick(std::time::Duration::from_millis(20));
        }
        press(&mut app, KeyCode::Enter);
        let mut term = Terminal::new(TestBackend::new(120, 30)).unwrap();
        term.draw(|f| draw(f, &mut app)).unwrap();
        let buf = term.backend().buffer();
        let rows: Vec<String> = (0..30)
            .map(|y| (0..120).map(|x| buf[(x, y)].symbol()).collect())
            .collect();
        let all = rows.join("\n");
        // The place is cut from the left when it is long (the temporary
        // folder on Windows), so its end is what stays.
        assert!(all.contains(" seeK: ext = 'rs' · "), "{all}");
        assert!(all.contains(" and subfolders (1) "), "{all}");
        assert!(
            all.contains("Esc back to the folder · K change the search"),
            "{all}"
        );
        let row = rows.iter().find(|r| r.contains("a.rs")).expect("the file");
        assert!(
            row.contains(&format!("src{}deep", std::path::MAIN_SEPARATOR)),
            "{row}"
        );
    }

    #[test]
    fn the_form_of_seek_shows_its_fields_and_the_condition_it_writes() {
        use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        use ratatui::{Terminal, backend::TestBackend};
        let tmp = crate::testing::tempdir();
        std::fs::write(tmp.path().join("a.txt"), "x").unwrap();
        let mut app = App::new(tmp.path().to_path_buf());
        app.handle_key(KeyEvent::new(KeyCode::Char('k'), KeyModifiers::NONE));
        app.handle_key(KeyEvent::new(KeyCode::Char('f'), KeyModifiers::CONTROL));
        for _ in 0..3 {
            app.handle_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
        }
        for c in "pdf".chars() {
            app.handle_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
        }
        let mut term = Terminal::new(TestBackend::new(120, 34)).unwrap();
        term.draw(|f| draw(f, &mut app)).unwrap();
        let screen: String = term
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|c| c.symbol())
            .collect();
        for field in [
            "Words",
            "Name has",
            "Text has",
            "▸ Type",
            "Size",
            "Modified",
            "More (SQL)",
        ] {
            assert!(screen.contains(field), "{field}: {screen}");
        }
        assert!(screen.contains("extensions: pdf docx"));
        assert!(screen.contains(" SQL ▸ ext = 'pdf'"), "{screen}");
        assert!(screen.contains("Ctrl+F: back to the line"));
    }

    #[test]
    fn up_in_seek_draws_the_searches_of_before_over_the_box() {
        use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        use ratatui::{Terminal, backend::TestBackend};
        let tmp = crate::testing::tempdir();
        let mut app = App::new(tmp.path().to_path_buf());
        app.history
            .insert("where".into(), vec!["size > 100".into(), "readme".into()]);
        for code in [KeyCode::Char('k'), KeyCode::Up] {
            app.handle_key(KeyEvent::new(code, KeyModifiers::NONE));
        }
        let (w, h) = (100, 30);
        let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
        term.draw(|f| draw(f, &mut app)).unwrap();
        let buf = term.backend().buffer();
        let rows: Vec<String> = (0..h)
            .map(|y| (0..w).map(|x| buf[(x, y)].symbol()).collect())
            .collect();
        let line = rows
            .iter()
            .position(|r| r.contains(" seeK ▸ "))
            .expect("the line of the box");
        let title = rows
            .iter()
            .position(|r| r.contains("History: 2 of 2"))
            .expect("the list is drawn");
        let newest = rows.iter().position(|r| r.contains("readme")).unwrap();
        assert!(title < newest && newest < line, "{rows:#?}");
    }

    #[test]
    fn the_history_list_shows_above_the_prompt_newest_at_the_bottom() {
        use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        use ratatui::{Terminal, backend::TestBackend};
        let tmp = crate::testing::tempdir();
        let mut app = App::new(tmp.path().to_path_buf());
        app.history.insert(
            "log".into(),
            vec!["/srv/older".into(), "/srv/\u{1b}[31mnewer".into()],
        );
        for code in [KeyCode::Char('l'), KeyCode::Up] {
            app.handle_key(KeyEvent::new(code, KeyModifiers::NONE));
        }
        let (w, h) = (100, 24);
        let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
        term.draw(|f| draw(f, &mut app)).unwrap();
        let buf = term.backend().buffer();
        let rows: Vec<String> = (0..h)
            .map(|y| (0..w).map(|x| buf[(x, y)].symbol()).collect())
            .collect();
        let prompt = rows
            .iter()
            .position(|r| r.starts_with("LOG directory"))
            .expect("prompt");
        let older = rows
            .iter()
            .position(|r| r.contains("/srv/older"))
            .expect("older");
        let newer = rows
            .iter()
            .position(|r| r.contains("newer"))
            .expect("newer");
        assert!(older < newer && newer < prompt, "{rows:#?}");
        assert!(rows[older - 1].contains("History: 2 of 2"), "{rows:#?}");
        assert!(
            !rows.concat().contains('\u{1b}'),
            "no escape reaches the terminal"
        );
        assert!(rows[prompt + 1].contains("forget"), "{rows:#?}");
    }

    #[test]
    fn viewer_header_tells_what_was_cut() {
        use crate::viewer::{LoadOptions, Viewer};
        let tmp = crate::testing::tempdir();
        let mut app = App::new(tmp.path().to_path_buf());
        let load = LoadOptions::view(1 << 20);
        // Lines long enough for the line budget: these are cut by bytes.
        let text = format!("{}\n", "0123456789abcdef".repeat(4)).repeat(1 << 15);
        let raw = text.as_bytes()[..1 << 20].to_vec();
        app.viewer = Some(Viewer::from_file(
            "x.txt".into(),
            text.len() as u64,
            raw,
            load,
        ));
        let row0 = draw_row0(&mut app);
        assert!(row0.contains("(showing first 1 MiB)"), "{row0}");
        let gz = crate::decompress::test_util::gz(text.as_bytes());
        let n = gz.len() as u64;
        app.viewer = Some(Viewer::from_file("x.txt.gz".into(), n, gz, load));
        let row0 = draw_row0(&mut app);
        assert!(
            row0.contains(&format!(
                "(showing first {} bytes decompressed)",
                fmt_num(1 << 20)
            )),
            "{row0}"
        );
        assert!(row0.contains("gzip → 1"), "{row0}");
    }

    /// The note goes away at the first key; the header keeps saying that
    /// the compressed file was damaged, so it never looks complete.
    #[test]
    fn viewer_header_keeps_a_decompression_failure() {
        use crate::viewer::{LoadOptions, Viewer};
        let tmp = crate::testing::tempdir();
        let mut app = App::new(tmp.path().to_path_buf());
        let load = LoadOptions::view(1 << 20);
        let down = ratatui::crossterm::event::KeyEvent::new(
            ratatui::crossterm::event::KeyCode::Down,
            ratatui::crossterm::event::KeyModifiers::NONE,
        );
        let mut gz = crate::decompress::test_util::gz(&b"line of text\n".repeat(10_000));
        gz.truncate(gz.len() / 2);
        for (raw, shown) in [
            (gz, "(truncated or corrupt)"),
            (
                b"\x1F\x8B".to_vec(),
                "(not decompressed: truncated or corrupt)",
            ),
        ] {
            let n = raw.len() as u64;
            let mut v = Viewer::from_file("x.txt.gz".into(), n, raw, load);
            assert!(v.note.is_some());
            v.handle_key(down);
            assert_eq!(v.note, None);
            app.viewer = Some(v);
            let row0 = draw_row0(&mut app);
            assert!(row0.contains(shown), "{row0}");
        }
    }

    #[test]
    fn the_structure_shows_over_the_table_and_the_footer_has_its_keys() {
        use crate::viewer::{LoadOptions, Viewer};
        use ratatui::crossterm::event::{KeyCode, KeyEvent};
        let tmp = crate::testing::tempdir();
        let mut app = App::new(tmp.path().to_path_buf());
        let path = tmp.path().join("d.csv");
        std::fs::write(&path, "code,name\n7,Ana\n12,Rui\n").unwrap();
        app.viewer = Some(Viewer::open(path, LoadOptions::view(1 << 20)).unwrap());
        let screen = draw_text(&mut app);
        assert!(screen.contains("i structure"), "{screen}");
        assert!(screen.contains("& SQL"), "{screen}");
        assert!(
            !screen.contains("Find") && !screen.contains("Wrap"),
            "what does nothing in a grid is not offered: {screen}"
        );
        assert!(screen.contains("Ctrl+End first, last row"), "{screen}");
        let v = app.viewer.as_mut().unwrap();
        v.handle_key(KeyEvent::from(KeyCode::Char('i')));
        let screen = draw_text(&mut app);
        assert!(screen.contains("Structure: 2 columns"), "{screen}");
        assert!(
            screen.contains("#  Column  Values seen  Widest"),
            "{screen}"
        );
        assert!(
            screen.contains("1  code    integer           2"),
            "{screen}"
        );
        assert!(
            screen.contains("2  name    text              3"),
            "{screen}"
        );
        assert!(screen.contains("COLUMNS  ↑↓ PgUp PgDn scroll"), "{screen}");
        assert!(screen.contains("c copy structure"), "{screen}");
        // As text, the same file has Find and the line filter, as grep.
        let v = app.viewer.as_mut().unwrap();
        v.handle_key(KeyEvent::from(KeyCode::Esc));
        v.handle_key(KeyEvent::from(KeyCode::Char('t')));
        let screen = draw_text(&mut app);
        assert!(screen.contains("& grep"), "{screen}");
        assert!(screen.contains("Find"), "{screen}");
        assert!(
            !screen.contains("Backward"),
            "F3 in Find turns it: {screen}"
        );
    }

    #[test]
    fn the_record_shows_a_field_per_line_and_wraps_a_long_value() {
        use crate::viewer::{LoadOptions, Viewer};
        use ratatui::crossterm::event::{KeyCode, KeyEvent};
        let tmp = crate::testing::tempdir();
        let mut app = App::new(tmp.path().to_path_buf());
        let path = tmp.path().join("d.csv");
        let long = "x".repeat(150);
        std::fs::write(&path, format!("code,description\n7,{long}y\n")).unwrap();
        app.viewer = Some(Viewer::open(path, LoadOptions::view(1 << 20)).unwrap());
        let screen = draw_text(&mut app);
        assert!(screen.contains("Enter record"), "{screen}");
        let v = app.viewer.as_mut().unwrap();
        v.handle_key(KeyEvent::from(KeyCode::Enter));
        let screen = draw_text(&mut app);
        assert!(screen.contains("Record 1 of 1"), "{screen}");
        assert!(screen.contains(" code        : 7 "), "{screen}");
        assert!(screen.contains(" description : xxxx"), "{screen}");
        assert!(
            screen.contains("xy "),
            "the rest on the next line: {screen}"
        );
        assert!(screen.contains("RECORD   ← → record"), "{screen}");
        assert!(screen.contains("c copy record"), "{screen}");
    }

    #[test]
    fn a_long_value_is_cut_at_the_lines_there_are() {
        assert_eq!(record_value_lines("", 5, 3), [""]);
        assert_eq!(record_value_lines("abcdefg", 5, 3), ["abcde", "fg"]);
        assert_eq!(
            record_value_lines(&"a".repeat(20), 5, 2),
            ["aaaaa", "aaaa…"]
        );
    }

    /// Cut by the line budget, not by the bytes read: the header counts lines.
    #[test]
    fn viewer_header_counts_the_lines_the_budget_kept() {
        use crate::viewer::{LoadOptions, Viewer};
        let tmp = crate::testing::tempdir();
        let mut app = App::new(tmp.path().to_path_buf());
        let raw = vec![b'\n'; 1 << 20];
        let v = Viewer::from_file("nl.txt".into(), 1 << 20, raw, LoadOptions::view(1 << 20));
        let lines = format!("(showing first {} lines)", fmt_num(v.line_count() as u64));
        app.viewer = Some(v);
        let row0 = draw_row0(&mut app);
        assert!(row0.contains(&lines), "{row0}");
        assert!(!row0.contains("MiB)"), "{row0}");
        // The hex view shows every byte: nothing was cut there.
        app.viewer
            .as_mut()
            .unwrap()
            .handle_key(ratatui::crossterm::event::KeyEvent::new(
                ratatui::crossterm::event::KeyCode::Char('h'),
                ratatui::crossterm::event::KeyModifiers::NONE,
            ));
        let row0 = draw_row0(&mut app);
        assert!(!row0.contains("(showing first"), "{row0}");
    }

    #[test]
    fn viewer_header_names_the_charset_before_the_cut() {
        use crate::viewer::{LoadOptions, Viewer};
        let tmp = crate::testing::tempdir();
        let mut app = App::new(tmp.path().to_path_buf());
        let text = "ação\n".repeat(1 << 18);
        let mut raw = crate::charset::test_util::encode(&text, &crate::charset::CP850);
        raw.truncate(1 << 20);
        app.viewer = Some(Viewer::from_file(
            "x.txt".into(),
            text.len() as u64,
            raw,
            LoadOptions::view(1 << 20),
        ));
        let row0 = draw_row0(&mut app);
        let at = row0.find("CP850").unwrap_or_else(|| panic!("{row0}"));
        assert!(at < row0.find("(showing first").unwrap(), "{row0}");
        let all = draw_text(&mut app);
        assert!(all.contains("cOdepage") || all.contains("Odepage"), "{all}");
    }

    #[test]
    fn autoview_title_shows_the_note() {
        let tmp = crate::testing::tempdir();
        std::fs::write(
            tmp.path().join("big.xz"),
            crate::decompress::test_util::xz_header_with_dict_props(40),
        )
        .unwrap();
        let mut app = App::new(tmp.path().to_path_buf());
        app.handle_key(ratatui::crossterm::event::KeyEvent::new(
            ratatui::crossterm::event::KeyCode::F(7),
            ratatui::crossterm::event::KeyModifiers::NONE,
        ));
        let text = draw_text(&mut app);
        assert!(text.contains("(V to view)"), "{text}");
    }

    /// The screen of the new viewers: what the header, the frame and the
    /// footer say.
    #[test]
    fn the_new_viewers_say_what_they_show() {
        use ratatui::{Terminal, backend::TestBackend};
        let tmp = crate::testing::tempdir();
        let mut app = App::new(tmp.path().to_path_buf());
        let screen = |app: &mut App| -> Vec<String> {
            let mut term = Terminal::new(TestBackend::new(120, 20)).unwrap();
            term.draw(|f| draw(f, app)).unwrap();
            let buf = term.backend().buffer();
            (0..20)
                .map(|y| (0..120).map(|x| buf[(x, y)].symbol()).collect())
                .collect()
        };
        // The files have short names, not the path of the temporary folder:
        // the header starts with the path, and a long one (XDG_CACHE_HOME
        // somewhere deep) would push the notes out of the 120 columns.
        let load = crate::viewer::LoadOptions::view(1 << 20);
        // A tree: its frame, the repeated key, and the path in the footer.
        let json = r#"{"k": {"x": 1}, "k": 2}"#;
        let mut v =
            crate::viewer::Viewer::from_file("a.json".into(), json.len() as u64, json.into(), load);
        v.handle_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
        app.viewer = Some(v);
        let rows = screen(&mut app);
        let all = rows.join("\n");
        assert!(rows[0].contains("1 repeated key (marked dup key)"), "{all}");
        assert!(all.contains(" TREE: JSON "), "{all}");
        assert!(all.contains("▾ k: {"), "{all}");
        assert!(all.contains(".k  ·  Row 2 of"), "{all}");
        // A patch: the summary in the header and the file in the footer.
        let text = "diff --git a/x b/x\nnew mode 100755\n--- a/x\n+++ b/x\n@@ -1 +1 @@\n-a\n+b\n";
        app.viewer = Some(crate::viewer::Viewer::from_bytes(
            "f.patch".into(),
            text.len() as u64,
            text.into(),
        ));
        let rows = screen(&mut app);
        let all = rows.join("\n");
        assert!(rows[0].contains("[1 file, +1 −1, 1 to check]"), "{all}");
        assert!(all.contains("Patch  ·  1/1 x"), "{all}");
        assert!(all.contains("] [") && all.contains("hunk"), "{all}");
        // A log with ANSI: the count of what was taken out.
        let log = "INFO \x1b[2Jok\n";
        app.viewer = Some(crate::viewer::Viewer::from_file(
            "a.log".into(),
            log.len() as u64,
            log.into(),
            load,
        ));
        let rows = screen(&mut app);
        assert!(rows[0].contains("[ANSI: 1 removed]"), "{}", rows.join("\n"));
    }

    #[test]
    fn viewer_header_counts_bidi_controls() {
        use ratatui::{Terminal, backend::TestBackend};
        let tmp = crate::testing::tempdir();
        let mut app = App::new(tmp.path().to_path_buf());
        app.viewer = Some(crate::viewer::Viewer::from_bytes(
            "x.txt".into(),
            6,
            "a\u{202E}b\u{2066}c".as_bytes().to_vec(),
        ));
        let mut term = Terminal::new(TestBackend::new(100, 20)).unwrap();
        term.draw(|f| draw(f, &mut app)).unwrap();
        let buf = term.backend().buffer();
        let row0: String = (0..100).map(|x| buf[(x, 0)].symbol()).collect();
        assert!(
            row0.contains("2 bidirectional control characters (shown as ·)"),
            "{row0}"
        );
        app.viewer = Some(crate::viewer::Viewer::from_bytes(
            "x.txt".into(),
            3,
            "a\u{202E}b".as_bytes().to_vec(),
        ));
        term.draw(|f| draw(f, &mut app)).unwrap();
        let buf = term.backend().buffer();
        let row0: String = (0..100).map(|x| buf[(x, 0)].symbol()).collect();
        assert!(
            row0.contains("1 bidirectional control character (shown as ·)"),
            "{row0}"
        );
    }

    #[test]
    fn bidi_in_names_never_reaches_the_terminal() {
        use ratatui::{Terminal, backend::TestBackend};
        let tmp = crate::testing::tempdir();
        std::fs::write(tmp.path().join("fatura\u{202E}fdp.sh"), "").unwrap();
        let mut app = App::new(tmp.path().to_path_buf());
        app.apply(crate::input::Command::SwitchWindow);
        let mut term = Terminal::new(TestBackend::new(80, 20)).unwrap();
        term.draw(|f| draw(f, &mut app)).unwrap();
        let buf = term.backend().buffer();
        assert!(
            buf.content
                .iter()
                .all(|c| !crate::bidi::has_bidi(c.symbol()))
        );
        let screen: String = buf.content.iter().map(|c| c.symbol()).collect();
        assert!(screen.contains("faturafdp.sh"), "{screen}");
    }

    #[test]
    fn footer_warns_about_a_name_with_hidden_bidi() {
        use ratatui::{Terminal, backend::TestBackend};
        let tmp = crate::testing::tempdir();
        std::fs::write(tmp.path().join("fatura\u{202E}fdp.sh"), "").unwrap();
        let mut app = App::new(tmp.path().to_path_buf());
        app.apply(crate::input::Command::SwitchWindow);
        let mut term = Terminal::new(TestBackend::new(100, 20)).unwrap();
        term.draw(|f| draw(f, &mut app)).unwrap();
        let buf = term.backend().buffer();
        let row: String = (0..100).map(|x| buf[(x, 17)].symbol()).collect();
        assert!(
            row.contains("Name has hidden bidirectional characters"),
            "{row}"
        );
    }

    #[test]
    fn renders_files_in_columns() {
        use ratatui::{Terminal, backend::TestBackend};
        let tmp = crate::testing::tempdir();
        for name in ["aa", "bb", "cc", "dd", "ee"] {
            std::fs::write(tmp.path().join(name), "").unwrap();
        }
        let mut app = App::new(tmp.path().to_path_buf());
        app.apply(crate::input::Command::SwitchWindow);
        app.display = FileDisplay::Names;
        let mut term = Terminal::new(TestBackend::new(60, 12)).unwrap();
        term.draw(|f| draw(f, &mut app)).unwrap();
        let buf = term.backend().buffer();
        let row: String = (0..60).map(|x| buf[(x, 2)].symbol()).collect();
        assert!(
            row.contains("aa") && row.contains("bb") && row.contains("cc"),
            "{row}"
        );
        assert!(app.file_cols > 1);
    }

    #[test]
    fn renders_split_panes() {
        use ratatui::{Terminal, backend::TestBackend};
        let tmp = crate::testing::tempdir();
        std::fs::create_dir(tmp.path().join("left-dir")).unwrap();
        let mut app = App::new(tmp.path().to_path_buf());
        app.apply(crate::input::Command::Split);
        for (w, h) in [(120, 30), (30, 10)] {
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            term.draw(|f| draw(f, &mut app)).unwrap();
        }
        let mut term = Terminal::new(TestBackend::new(120, 30)).unwrap();
        term.draw(|f| draw(f, &mut app)).unwrap();
        let screen = format!("{:?}", term.backend().buffer());
        assert_eq!(screen.matches("left-dir").count(), 2, "one per pane");
        assert!(
            !screen.contains("DISK Statistics"),
            "no stats panel when split"
        );
    }

    #[test]
    fn share_and_bar() {
        // The largest sibling fills the bar; half of it, half the bar.
        assert_eq!(
            share(30, 100, 30, 40),
            (Some("████████".into()), "  30%".into())
        );
        assert_eq!(
            share(15, 100, 30, 40),
            (Some("████".into()), "  15%".into())
        );
        // Eighths of a character: 1/16 of the largest is one cell.
        assert_eq!(share(2, 100, 32, 40).0.as_deref(), Some("▌"));
        assert_eq!(share(1, 1000, 30, 40).1, " 0.1%");
        assert_eq!(share(58, 1000, 30, 40).1, " 5.8%");
        // Something, but too little to show: not "0.0%".
        assert_eq!(share(1, 100_000, 30, 40).1, "<0.1%");
        assert_eq!(share(0, 0, 0, 40), (Some(String::new()), "   0%".into()));
        // No room for the bar: only the share.
        assert_eq!(share(30, 100, 30, 10), (None, "  30%".into()));
    }

    #[test]
    fn alt_k_percent_in_the_tree() {
        use ratatui::{Terminal, backend::TestBackend};
        let tmp = crate::testing::tempdir();
        for (dir, size) in [("big", 3000), ("small", 1000)] {
            std::fs::create_dir(tmp.path().join(dir)).unwrap();
            std::fs::write(tmp.path().join(dir).join("f"), vec![0u8; size]).unwrap();
        }
        let mut app = App::new(tmp.path().to_path_buf());
        app.apply(crate::input::Command::ExpandAll);
        while app.busy() {
            app.tick(std::time::Duration::from_millis(50));
        }
        app.kbyte.show = KbyteShow::Percent;
        let mut term = Terminal::new(TestBackend::new(100, 30)).unwrap();
        term.draw(|f| draw(f, &mut app)).unwrap();
        let buf = term.backend().buffer();
        let line = |name: &str| {
            (0..30)
                .map(|y| (0..100).map(|x| buf[(x, y)].symbol()).collect::<String>())
                .find(|l| l.contains(name))
                .unwrap_or_default()
        };
        assert!(line("big").contains("████████   75%"), "{}", line("big"));
        // The classic Windows console draws the bar by halves.
        let small = if crate::usage::fine_blocks() {
            "██▋░░░░░   25%"
        } else {
            "██▌░░░░░   25%"
        };
        assert!(line("small").contains(small), "{}", line("small"));
        assert!(line("% of parent").contains("Tree"));
    }

    #[test]
    fn renders_without_panicking() {
        use ratatui::{Terminal, backend::TestBackend};
        let tmp = crate::testing::tempdir();
        std::fs::create_dir(tmp.path().join("sub")).unwrap();
        std::fs::write(tmp.path().join("file.txt"), "hi").unwrap();

        let mut app = App::new(tmp.path().to_path_buf());
        for (w, h) in [(100, 30), (40, 12), (10, 5)] {
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            term.draw(|f| draw(f, &mut app)).unwrap();
        }
        let mut term = Terminal::new(TestBackend::new(100, 30)).unwrap();
        term.draw(|f| draw(f, &mut app)).unwrap();
        let screen = format!("{:?}", term.backend().buffer());
        assert!(screen.contains("sub"));
        assert!(screen.contains("file.txt"));
    }

    #[test]
    fn renders_bookmarks_modal() {
        use ratatui::{Terminal, backend::TestBackend};
        let tmp = crate::testing::tempdir();
        let mut app = App::new(tmp.path().to_path_buf());

        // Empty bookmarks view
        app.bookmarks_view = Some(BookmarksView::default());
        let mut term = Terminal::new(TestBackend::new(100, 30)).unwrap();
        term.draw(|f| draw(f, &mut app)).unwrap();
        let screen = format!("{:?}", term.backend().buffer());
        assert!(screen.contains("Directory Bookmarks"));
        assert!(screen.contains("No bookmarks defined yet"));

        // With bookmarks
        app.set_bookmark("1".into(), tmp.path().to_path_buf());
        app.set_bookmark("x".into(), tmp.path().join("sub"));
        term.draw(|f| draw(f, &mut app)).unwrap();
        let screen = format!("{:?}", term.backend().buffer());
        assert!(screen.contains("[1]"));
        assert!(screen.contains("[x]"));
        assert!(screen.contains("2 bookmarks"));

        // A name before the place, which always shows; a folder that is gone
        // is marked, a remote one is never checked.
        app.set_bookmark("o".into(), "ssh://oracle@db01/u01/app".into());
        app.name_bookmark("o", "Servidor do Oracle").unwrap();
        app.bookmarks.get_mut("x").unwrap().label = Some("ev\u{202E}il".into());
        app.open_bookmarks();
        let text = |term: &Terminal<TestBackend>| {
            let buf = term.backend().buffer();
            (0..buf.area.height)
                .map(|y| {
                    (0..buf.area.width)
                        .map(|x| buf[(x, y)].symbol().to_string())
                        .collect::<String>()
                })
                .collect::<Vec<_>>()
        };
        term.draw(|f| draw(f, &mut app)).unwrap();
        let rows = text(&term);
        let row = |k: &str| rows.iter().find(|r| r.contains(k)).unwrap().clone();
        let oracle = row("[o]");
        assert!(
            oracle.contains("Servidor do Oracle  ssh://oracle@db01/u01/app"),
            "{oracle}"
        );
        assert!(!oracle.contains("[not found]"), "{oracle}");
        assert!(row("[x]").contains("ev·il"), "{}", row("[x]"));
        assert!(row("[x]").contains("[not found]"), "{}", row("[x]"));
        assert!(!row("[1]").contains("[not found]"), "{}", row("[1]"));

        // Narrow: the place is cut at its end, never left out.
        let mut narrow = Terminal::new(TestBackend::new(40, 30)).unwrap();
        narrow.draw(|f| draw(f, &mut app)).unwrap();
        let oracle = text(&narrow)
            .into_iter()
            .find(|r| r.contains("[o]"))
            .unwrap();
        assert!(oracle.contains("ssh://"), "{oracle}");
        assert!(oracle.contains('…'), "{oracle}");

        // The name is typed over the list.
        app.handle_key(KeyEvent::new(KeyCode::F(2), KeyModifiers::NONE));
        term.draw(|f| draw(f, &mut app)).unwrap();
        assert!(
            text(&term)
                .iter()
                .any(|r| r.contains("NAME of bookmark '1'"))
        );
    }

    #[test]
    fn icons_switch_in_file_list() {
        let tmp = crate::testing::tempdir();
        std::fs::write(tmp.path().join("main.rs"), "fn main() {}").unwrap();
        let mut app = App::new(tmp.path().to_path_buf());
        app.options.icons = IconStyle::None;
        let screen_none = draw_text(&mut app);
        assert!(!screen_none.contains("\u{e7a8}"));

        app.options.icons = IconStyle::NerdFonts;
        let screen_icons = draw_text(&mut app);
        assert!(screen_icons.contains("\u{e7a8}"));
    }

    fn entry(name: &str) -> FileEntry {
        FileEntry {
            name: name.into(),
            size: 10,
            disk: 10,
            link: None,
            modified: None,
            mode: 0o644,
            kind: FileKind::File,
            tagged: false,
        }
    }

    /// The row as the terminal shows it, `width` columns wide.
    fn item_text(item: ListItem<'static>, width: u16) -> String {
        use ratatui::{Terminal, backend::TestBackend};
        let mut term = Terminal::new(TestBackend::new(width, 1)).unwrap();
        term.draw(|f| f.render_widget(List::new([item]), f.area()))
            .unwrap();
        let buf = term.backend().buffer();
        (0..width).map(|x| buf[(x, 0)].symbol()).collect()
    }

    #[test]
    fn an_editor_in_the_frame_says_it_is_another_program_and_how_to_leave() {
        use ratatui::{Terminal, backend::TestBackend};
        let tmp = crate::testing::tempdir();
        let mut app = App::new(tmp.path().to_path_buf());
        let file = tmp.path().join("a.bin");
        std::fs::write(&file, [0u8, 1]).unwrap();
        // Waits for a line that never comes, so that it is on screen.
        let ext = crate::shell::editor_command("cat", &file, tmp.path());
        app.start_framed_editor(ext).unwrap();
        app.editor_pty.as_mut().unwrap().program = "hexedit".into();
        let mut term = Terminal::new(TestBackend::new(120, 20)).unwrap();
        term.draw(|f| draw(f, &mut app)).unwrap();
        let buf = term.backend().buffer();
        let text: String = (0..20)
            .flat_map(|y| (0..120).map(move |x| (x, y)))
            .map(|(x, y)| buf[(x, y)].symbol())
            .collect();
        assert!(text.contains("hexedit (external program)"), "{text}");
        assert!(text.contains("Esc may not close it"), "{text}");
        assert!(text.contains("Ctrl+C quits without saving"), "{text}");
        assert_eq!(quit_keys("heh"), "quit this program");
    }

    #[test]
    fn a_player_in_the_frame_says_play_and_how_to_leave() {
        let tmp = crate::testing::tempdir();
        let mut app = App::new(tmp.path().to_path_buf());
        let file = tmp.path().join("a.mp3");
        std::fs::write(&file, [0u8, 1]).unwrap();
        let ext = crate::shell::editor_command("cat", &file, tmp.path());
        app.start_framed(ext, true).unwrap();
        app.editor_pty.as_mut().unwrap().program = "mpv".into();
        let text = draw_text(&mut app);
        assert!(text.contains("Play: "), "{text}");
        assert!(text.contains("PLAY"), "{text}");
        assert!(!text.contains("EDIT"), "{text}");
        assert!(text.contains("mpv (external program)"), "{text}");
        assert!(
            text.contains("To return to Xylem: q (Space pauses"),
            "{text}"
        );
    }

    #[test]
    fn the_list_of_sheets_scrolls_through_hundreds_of_them() {
        use crate::viewer::{LoadOptions, Viewer};
        use ratatui::crossterm::event::{KeyCode, KeyEvent};
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("many.csv");
        std::fs::write(&path, "id\n1\n").unwrap();
        let mut app = App::new(tmp.path().to_path_buf());
        let mut v = Viewer::open(path, LoadOptions::view(1 << 20)).unwrap();
        v.table.as_mut().unwrap().sheets = (0..300).map(|i| format!("part{i:03}")).collect();
        v.handle_key(KeyEvent::from(KeyCode::Tab));
        app.viewer = Some(v);

        let text = draw_text(&mut app);
        assert!(text.contains("Sheets: 300 of 300"), "{text}");
        assert!(text.contains("* part000"), "{text}");
        assert!(text.contains("SHEETS"), "{text}");

        let v = app.viewer.as_mut().unwrap();
        v.handle_key(KeyEvent::from(KeyCode::End));
        let text = draw_text(&mut app);
        assert!(text.contains("part299"), "{text}");
        assert!(!text.contains("* part000"), "{text}");

        // Typing narrows, and the list says when nothing is left.
        let v = app.viewer.as_mut().unwrap();
        for c in "t29".chars() {
            v.handle_key(KeyEvent::from(KeyCode::Char(c)));
        }
        let text = draw_text(&mut app);
        assert!(text.contains("Find: t29_"), "{text}");
        assert!(text.contains("Sheets: 10 of 300"), "{text}");
        let v = app.viewer.as_mut().unwrap();
        v.handle_key(KeyEvent::from(KeyCode::Char('x')));
        let text = draw_text(&mut app);
        assert!(text.contains("No sheet has this name"), "{text}");
    }

    #[test]
    fn a_wide_table_scrolls_to_the_cursor_column() {
        use crate::viewer::table::TableRow;
        use ratatui::{Terminal, backend::TestBackend};
        // 12 columns of 10 characters: about 5 fit in 60.
        let headers: Vec<String> = (0..12).map(|i| format!("COLUMN_{i:02}")).collect();
        let row = TableRow {
            cells: (0..12).map(|i| format!("value_{i:02}")).collect(),
        };
        let mut t = TableGrid::new("t".into(), headers, vec![row]);
        let draw = |t: &mut TableGrid| {
            let mut term = Terminal::new(TestBackend::new(60, 8)).unwrap();
            term.draw(|f| {
                let area = f.area();
                t.show_cursor_col(panel("", false).inner(area).width.into());
                draw_table_grid(f, t, String::new(), area);
            })
            .unwrap();
            let buf = term.backend().buffer();
            (0..60).map(|x| buf[(x, 1)].symbol()).collect::<String>()
        };
        assert!(draw(&mut t).contains("COLUMN_00"));
        // Right to the last column: the view follows it.
        for _ in 0..11 {
            t.handle_key(KeyCode::Right, 4);
        }
        let header = draw(&mut t);
        assert!(header.contains("COLUMN_11"), "{header}");
        assert!(!header.contains("COLUMN_00"), "{header}");
        // End and Home too.
        t.handle_key(KeyCode::Home, 4);
        assert!(draw(&mut t).contains("COLUMN_00"));
        t.handle_key(KeyCode::End, 4);
        assert!(draw(&mut t).contains("COLUMN_11"));
        // Back left, one column at a time, it stays in view.
        for _ in 0..11 {
            t.handle_key(KeyCode::Left, 4);
            let header = draw(&mut t);
            assert!(
                header.contains(&format!("COLUMN_{:02}", t.cursor_col)),
                "{header}"
            );
        }
    }

    #[test]
    fn a_cjk_name_keeps_the_column_bars_in_line() {
        use crate::viewer::table::TableRow;
        use ratatui::{Terminal, backend::TestBackend};
        let rows = ["中文.txt", "a.txt"].map(|name| TableRow {
            cells: vec![name.into(), "3".into()],
        });
        let headers = vec!["名前".into(), "size".into()];
        let t = TableGrid::new("t".into(), headers, rows.to_vec());
        let mut term = Terminal::new(TestBackend::new(40, 8)).unwrap();
        term.draw(|f| draw_table_grid(f, &t, String::new(), f.area()))
            .unwrap();
        let buf = term.backend().buffer();
        // The screen columns of the bars on a line, the border's excluded:
        // the header and both rows have them at the same places.
        let bars =
            |y: u16| -> Vec<u16> { (1..39).filter(|&x| buf[(x, y)].symbol() == "│").collect() };
        assert_eq!(bars(1).len(), 3, "{:?}", bars(1));
        assert_eq!(bars(2), bars(1));
        assert_eq!(bars(3), bars(1));
    }

    #[test]
    fn pad_counts_screen_columns() {
        use unicode_width::UnicodeWidthStr;
        assert_eq!(pad("中文", 6), "中文  ");
        assert_eq!(pad("a", 3), "a  ");
        assert_eq!(pad("long", 2), "long");
        assert_eq!(pad(&fit_tail("/fotos/日本語", 6), 6).width(), 6);
    }

    #[test]
    fn a_column_wider_than_the_screen_still_shows_its_start() {
        use crate::viewer::table::TableRow;
        use ratatui::{Terminal, backend::TestBackend};
        let row = TableRow {
            cells: vec!["x".repeat(40), "a lot of text here, more than fits".into()],
        };
        let mut t = TableGrid::new("t".into(), vec!["A".into(), "B".into()], vec![row]);
        t.handle_key(KeyCode::Right, 4);
        let mut term = Terminal::new(TestBackend::new(30, 8)).unwrap();
        term.draw(|f| {
            let area = f.area();
            t.show_cursor_col(panel("", false).inner(area).width.into());
            draw_table_grid(f, &t, String::new(), area);
        })
        .unwrap();
        let buf = term.backend().buffer();
        let row: String = (0..30).map(|x| buf[(x, 2)].symbol()).collect();
        assert!(row.contains("a lot of"), "{row}");
    }

    #[test]
    fn a_table_with_sheets_says_which_one_and_how_to_change_it() {
        let mut t = TableGrid::new(String::new(), Vec::new(), Vec::new());
        t.sheets = vec!["only".into()];
        assert_eq!(table_frame_title(&t), " TABLE ");
        assert_eq!(sheet_keys(&t, Path::new("a.xlsx")), "");

        t.sheets = vec!["customers".into(), "clients".into()];
        t.current_sheet = 1;
        assert_eq!(table_frame_title(&t), " TABLE [2/2: clients] ");
        assert_eq!(
            sheet_keys(&t, Path::new("a.xlsx")),
            "  ·  Tab list  ·  [ ] other sheet"
        );
        assert_eq!(
            sheet_keys(&t, Path::new("a.DB")),
            "  ·  Tab list  ·  [ ] other table"
        );

        t.first_view = 1;
        assert_eq!(table_frame_title(&t), " TABLE [2/2: clients (view)] ");
        t.first_view = usize::MAX;

        // A long name does not take the frame.
        t.sheets[1] = "é".repeat(50);
        let title = table_frame_title(&t);
        assert_eq!(
            title.chars().filter(|&c| c == 'é').count(),
            SHEET_NAME_CHARS
        );
        assert!(title.ends_with("…] "), "{title}");
    }

    #[test]
    fn icons_keep_the_details_column_with_git_status() {
        // Unchanged, modified, untracked and a mix: the size, date and
        // permissions start in the same column on every row.
        for xy in [*b"  ", *b" M", *b"??", *b"AM"] {
            let item = file_line(
                &entry("main.rs"),
                80,
                Detail::Standard,
                Some(xy),
                IconStyle::NerdFonts,
            );
            assert_eq!(item.width(), 80, "{}", String::from_utf8_lossy(&xy));
        }
    }

    #[test]
    fn git_status_letters_stay_with_icons() {
        // Index and work tree apart: " M" is not "M ".
        for xy in [*b" M", *b"M ", *b"??"] {
            let item = file_line(
                &entry("main.rs"),
                80,
                Detail::Standard,
                Some(xy),
                IconStyle::NerdFonts,
            );
            let text = item_text(item, 80);
            let letters = String::from_utf8_lossy(&xy);
            assert!(
                text.starts_with(&format!("  {letters} \u{e7a8} main.rs")),
                "{text}"
            );
        }
    }

    #[test]
    fn branch_title_is_not_a_git_branch() {
        // B is XTree's branch view (the files of a subtree), not Git's.
        let tmp = crate::testing::tempdir();
        std::fs::create_dir(tmp.path().join("sub")).unwrap();
        let mut app = App::new(tmp.path().to_path_buf());
        app.options.icons = IconStyle::NerdFonts;
        app.panes[0].set_view(FileView::Branch(crate::model::tree::ROOT));
        let screen = draw_text(&mut app);
        assert!(screen.contains("\u{f0645} Branch: "), "{screen}");
        assert!(!screen.contains('\u{e725}'));
    }

    #[test]
    fn tags_only_title_says_tagged() {
        let tmp = crate::testing::tempdir();
        std::fs::write(tmp.path().join("a"), "a").unwrap();
        std::fs::write(tmp.path().join("b"), "b").unwrap();
        let mut app = App::new(tmp.path().to_path_buf());
        app.panes[0]
            .tree
            .file_mut(crate::model::tree::ROOT, 0)
            .tagged = true;
        app.panes[0].set_view_tagged(FileView::Showall);
        let spec = app.panes[0].filespec.text().to_string();
        let screen = draw_text(&mut app);
        let title = format!("Showall (tagged): {spec} (1)");
        assert!(screen.contains(&title), "{screen}");
    }

    #[test]
    fn tree_marks_git_repositories() {
        let tmp = crate::testing::tempdir();
        std::fs::create_dir_all(tmp.path().join("proj").join(".git")).unwrap();
        // A worktree or submodule: `.git` is a file.
        std::fs::create_dir(tmp.path().join("wt")).unwrap();
        std::fs::write(tmp.path().join("wt").join(".git"), "gitdir: ../x").unwrap();
        std::fs::create_dir(tmp.path().join("plain")).unwrap();
        let mut app = App::new(tmp.path().to_path_buf());
        app.apply(crate::input::Command::ExpandAll);
        while app.busy() {
            app.tick(std::time::Duration::from_millis(50));
        }
        app.options.icons = IconStyle::NerdFonts;
        let screen = draw_text(&mut app);
        assert!(screen.contains("\u{e5fb} proj"), "{screen}");
        assert!(screen.contains("\u{e5fb} wt"), "{screen}");
        assert!(!screen.contains("\u{e5fb} plain"), "{screen}");
    }

    fn file_entry(name: &str, size: u64, mode: u32) -> FileEntry {
        FileEntry {
            name: name.into(),
            size,
            disk: size,
            link: None,
            modified: None,
            mode,
            kind: FileKind::File,
            tagged: false,
        }
    }

    #[test]
    fn file_names_take_the_color_of_their_type() {
        let t = Theme::classic();
        let fg = |f: &FileEntry| file_style(&t, f).fg;
        assert_eq!(fg(&file_entry("backup.tar.gz", 1, 0o644)), Some(t.archive));
        assert_eq!(fg(&file_entry("photo.jpg", 1, 0o644)), Some(t.image));
        assert_eq!(fg(&file_entry("main.rs", 1, 0o644)), Some(t.code));
        assert_eq!(fg(&file_entry("README", 1, 0o644)), None);
        // Tagged, then executable, come before the type.
        let mut tagged = file_entry("photo.jpg", 1, 0o644);
        tagged.tagged = true;
        assert_eq!(fg(&tagged), Some(t.tagged));
        #[cfg(unix)]
        assert_eq!(fg(&file_entry("build.sh", 1, 0o755)), Some(t.executable));
        // The classic look, by the option.
        let plain = Theme {
            type_colors: false,
            ..Theme::classic()
        };
        assert_eq!(
            file_style(&plain, &file_entry("photo.jpg", 1, 0o644)).fg,
            None
        );
    }

    #[test]
    fn big_sizes_and_recent_dates_stand_out() {
        let t = Theme::classic();
        assert_eq!(size_style(&t, 1000).fg, Some(t.dim));
        assert_eq!(size_style(&t, 5 << 20).fg, Some(t.text));
        let gib = size_style(&t, 3 << 30);
        assert!(gib.add_modifier.contains(Modifier::BOLD));
        let now = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);
        let ago = |s: u64| Some(now - std::time::Duration::from_secs(s));
        assert_eq!(date_style(&t, ago(3600), now).fg, Some(t.text));
        assert_eq!(date_style(&t, ago(3 * 86_400), now).fg, Some(t.dim));
        assert_eq!(date_style(&t, None, now).fg, Some(t.dim));
    }

    #[test]
    fn the_way_to_the_cursor_is_lit_in_the_tree() {
        let tmp = crate::testing::tempdir();
        for dir in ["a/b", "m", "z/y"] {
            std::fs::create_dir_all(tmp.path().join(dir)).unwrap();
        }
        let mut pane = Pane::new(tmp.path().to_path_buf());
        pane.tree.expand_all(crate::model::tree::ROOT);
        pane.rows = pane.tree.visible_rows();
        let names: Vec<String> = pane
            .rows
            .iter()
            .map(|r| pane.tree.node(r.id).name.to_string_lossy().into_owned())
            .collect();
        assert_eq!(&names[1..], ["a", "b", "m", "z", "y"]);
        pane.tree_state.select(Some(5)); // y, inside z
        let guides = path_guides(&pane, 0..6);
        // From the root to z: the stroke of level 0 on the rows between,
        // the whole connector on z's row; then z's connector to y.
        assert_eq!(guides[1], [(0, false)]);
        assert_eq!(guides[2], [(0, false)]);
        assert_eq!(guides[3], [(0, false)]);
        assert_eq!(guides[4], [(0, true)]);
        assert_eq!(guides[5], [(1, true)]);
        // Only the rows asked for.
        assert_eq!(path_guides(&pane, 4..6), [vec![(0, true)], vec![(1, true)]]);

        let t = Theme::classic();
        let spans = prefix_spans(&t, &pane.rows[2].prefix, &guides[2]);
        let parts: Vec<(&str, Option<Color>)> = spans
            .iter()
            .map(|s| (s.content.as_ref(), s.style.fg))
            .collect();
        assert_eq!(
            parts,
            [("│", Some(t.active_border)), ("  └──", Some(t.dim))]
        );
    }

    #[test]
    fn ratio_bars_fit_their_width() {
        use crate::usage::Weight;
        let line = ratio_line(50, 100, 20, Weight::Light, "used").unwrap();
        let text: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
        assert_eq!(text.chars().count(), 20, "{text}");
        assert!(text.ends_with(" 50% used"), "{text}");
        assert!(text.starts_with("█████"), "{text}");
        // Narrow: the word goes first, then the bar.
        let line = ratio_line(1, 4, 10, Weight::Light, "used").unwrap();
        let text: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
        assert!(
            text.ends_with(" 25%") && text.chars().count() == 10,
            "{text}"
        );
        assert!(ratio_line(1, 4, 6, Weight::Light, "").is_none());
        assert!(ratio_line(1, 0, 20, Weight::Light, "").is_none());
    }

    #[test]
    fn a_scroll_thumb_only_when_the_list_does_not_fit() {
        use ratatui::{Terminal, backend::TestBackend};
        let mut term = Terminal::new(TestBackend::new(10, 12)).unwrap();
        let thumbs = |term: &mut Terminal<TestBackend>, len, offset| {
            term.draw(|f| {
                let area = f.area();
                f.render_widget(Block::bordered(), area);
                draw_scroll_thumb(f, area, len, 10, offset, true);
            })
            .unwrap();
            let buf = term.backend().buffer();
            (0..12)
                .filter(|&y| buf[(9, y)].symbol() == "┃")
                .collect::<Vec<u16>>()
        };
        assert!(thumbs(&mut term, 10, 0).is_empty(), "it all fits");
        assert_eq!(thumbs(&mut term, 100, 0), [1]);
        assert_eq!(thumbs(&mut term, 100, 90), [10], "the end of the list");
        // Half the list on screen: half the track.
        assert_eq!(thumbs(&mut term, 20, 10), [6, 7, 8, 9, 10]);
    }

    #[test]
    fn the_header_shortens_home_and_stresses_the_last_folder() {
        if let Some(home) = platform::home_dir().filter(|h| h.parent().is_some()) {
            let sep = std::path::MAIN_SEPARATOR;
            assert_eq!(home_short(&home), "~");
            assert_eq!(home_short(&home.join("x")), format!("~{sep}x"));
        }
        let parts = |text: &str| -> Vec<String> {
            path_spans(text, '/')
                .into_iter()
                .map(|s| s.content.into_owned())
                .collect()
        };
        assert_eq!(parts("~/projects/xylem"), ["~/projects/", "xylem"]);
        assert_eq!(parts("/"), ["/"]);
        assert_eq!(parts("~"), ["~"]);
    }

    #[cfg(unix)]
    #[test]
    fn the_header_names_the_remote_machine() {
        let tmp = crate::testing::tempdir();
        std::fs::create_dir(tmp.path().join("srv")).unwrap();
        let Some(remote) = crate::remote::for_tests(tmp.path()) else {
            return;
        };
        let mut app = App::new(tmp.path().to_path_buf());
        app.panes[0] = Pane::from_remote(remote);
        let real = tmp.path().canonicalize().unwrap().display().to_string();
        // The remote folder is the temporary one, whose path is as long as
        // XDG_CACHE_HOME makes it, and the header shortens a path that does
        // not fit: the 120 columns of the other tests, plus the path.
        let width = u16::try_from(120 + real.len()).unwrap();
        let row = draw_row0_at_width(&mut app, width);
        assert!(row.starts_with("Path:  test@testhost "), "{row}");
        assert!(row.contains(&real), "{row}");
    }

    #[test]
    fn borders_follow_the_theme_and_the_option() {
        assert_eq!(border_type(&Theme::nord()), BorderType::Rounded);
        assert_eq!(border_type(&Theme::classic()), BorderType::Plain);
        let with = |theme: &str, borders: &str| {
            let text = format!(
                "theme = \"{theme}\"\n[options]\nborders = \"{borders}\"\ntype_colors = false"
            );
            let config = crate::config::Config::parse(&text).unwrap();
            Theme::from_config(&config).unwrap()
        };
        assert_eq!(border_type(&with("nord", "plain")), BorderType::Plain);
        assert_eq!(
            border_type(&with("classic", "rounded")),
            BorderType::Rounded
        );
        assert_eq!(border_type(&with("gruvbox", "theme")), BorderType::Rounded);
        assert!(!with("classic", "theme").type_colors);
    }

    /// The manual's command pages list the words of each menu, in the
    /// menu's order and with its key: a word added to a menu needs its row.
    #[test]
    fn the_manual_lists_every_menu_word_in_order() {
        // The 5-column rows of a page: key, command, tree, files, text.
        fn rows(topic: &str) -> Vec<Vec<String>> {
            let md = crate::help::topic(topic).unwrap_or_else(|| panic!("no topic {topic}"));
            md.lines()
                .filter(|l| l.starts_with("| "))
                .map(|l| {
                    l.trim_matches('|')
                        .split('|')
                        .map(|c| c.trim().to_string())
                        .collect::<Vec<_>>()
                })
                .filter(|cells| cells.len() == 5 && cells[0] != "Key" && !cells[0].starts_with('-'))
                .collect()
        }
        let pages: [(&str, &str, &[&str], &[&str]); 3] = [
            ("commands", "", DIR_WORDS, FILE_WORDS),
            ("commands-ctrl", "Ctrl+", CTRL_TREE_WORDS, CTRL_FILE_WORDS),
            ("commands-alt", "Alt+", ALT_TREE_WORDS, ALT_FILE_WORDS),
        ];
        for (topic, mods, tree, files) in pages {
            let rows = rows(topic);
            for (column, words) in [(2, tree), (3, files)] {
                let listed: Vec<&str> = rows
                    .iter()
                    .filter(|r| r[column] == "yes")
                    .map(|r| r[1].as_str())
                    .collect();
                assert_eq!(listed, words, "{topic}.md, column {column}");
            }
            for row in &rows {
                let key = word_key(&row[1]).to_ascii_uppercase();
                let want = if mods.is_empty() {
                    format!("`{key}`")
                } else {
                    format!("{mods}{key}")
                };
                assert_eq!(row[0], want, "{topic}.md: the key of {}", row[1]);
            }
        }
    }

    #[test]
    fn fuzzy_results_are_cut_on_the_left_with_their_marks_in_place() {
        let (base, mark) = (Style::new(), Style::new().add_modifier(Modifier::BOLD));
        let marked = |spans: &[Span]| -> String {
            spans
                .iter()
                .map(|s| {
                    if s.style == mark {
                        s.content.to_uppercase()
                    } else {
                        s.content.to_string()
                    }
                })
                .collect()
        };
        // It fits: the marks where the letters are.
        let spans = match_spans("docs/plans", &[0, 5], 20, base, mark);
        assert_eq!(marked(&spans), "Docs/Plans");
        // It does not: cut on the left, the name kept, the marks moved along.
        let spans = match_spans("docs/xylem/plans", &[0, 5, 11], 10, base, mark);
        assert_eq!(marked(&spans), "…lem/Plans");
        assert_eq!(
            spans
                .iter()
                .map(|s| s.content.chars().count())
                .sum::<usize>(),
            10
        );
        // Marks on letters cut off are not drawn, nor do they shift the rest.
        let spans = match_spans("abcdef", &[0, 1, 5], 4, base, mark);
        assert_eq!(marked(&spans), "…deF");
    }

    /// Two files compared as J compares them, the diff worked out.
    fn compared(left: &str, right: &str) -> (tempfile::TempDir, App) {
        let tmp = crate::testing::tempdir();
        let (a, b) = (tmp.path().join("a.txt"), tmp.path().join("b.txt"));
        std::fs::write(&a, left).unwrap();
        std::fs::write(&b, right).unwrap();
        let mut app = App::new(tmp.path().to_path_buf());
        app.open_compare((0, a, left.len() as u64), (0, b, right.len() as u64));
        for _ in 0..1000 {
            app.poll_compare();
            let view = app.compare.as_ref().expect("the comparison is open");
            if !matches!(view.result, app::CompareState::Working) {
                return (tmp, app);
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("the comparison did not finish");
    }

    fn compare_screen(app: &mut App, width: u16, height: u16) -> ratatui::buffer::Buffer {
        use ratatui::{Terminal, backend::TestBackend};
        let mut term = Terminal::new(TestBackend::new(width, height)).unwrap();
        term.draw(|f| draw(f, app)).unwrap();
        term.backend().buffer().clone()
    }

    /// Row `y` of `buf`, columns `xs`.
    fn cells(buf: &ratatui::buffer::Buffer, y: u16, xs: Range<u16>) -> String {
        xs.map(|x| buf[(x, y)].symbol()).collect()
    }

    fn screen_text(buf: &ratatui::buffer::Buffer) -> String {
        let area = buf.area;
        (0..area.height)
            .map(|y| cells(buf, y, 0..area.width) + "\n")
            .collect()
    }

    // At 80 columns: the left side is columns 0..39, the bar 39, the right
    // side 40..80. Files of under 10 lines: a line number takes 2 columns.

    #[test]
    fn draws_two_columns_with_padding() {
        let (tmp, mut app) = compared(
            "server {\n    listen 80;\n    root /var/www;\n}\n",
            "server {\n    listen 443 ssl;\n}\n",
        );
        let buf = compare_screen(&mut app, 80, 10);
        let text = screen_text(&buf);
        // Each header: the name, then the size and the date.
        for (name, xs) in [("a.txt", 0..39), ("b.txt", 40..80)] {
            let meta = std::fs::metadata(tmp.path().join(name)).unwrap();
            let facts = format!(
                "({}, {})",
                crate::info::human(meta.len()),
                fmt_time(meta.modified().unwrap())
            );
            let head = cells(&buf, 0, xs);
            assert!(head.contains(name) && head.contains(&facts), "{head}");
        }
        assert_eq!(cells(&buf, 1, 0..12).trim_end(), "1 server {");
        assert_eq!(cells(&buf, 1, 40..52).trim_end(), "1 server {");
        assert_eq!(cells(&buf, 2, 0..20).trim_end(), "2     listen 80;");
        assert_eq!(cells(&buf, 2, 40..64).trim_end(), "2     listen 443 ssl;");
        // The removed line, and nothing beside it.
        assert_eq!(cells(&buf, 3, 0..24).trim_end(), "3     root /var/www;");
        assert_eq!(cells(&buf, 3, 40..50).trim_end(), "  ┄");
        // The sides meet again.
        assert_eq!(cells(&buf, 4, 0..5).trim_end(), "4 }");
        assert_eq!(cells(&buf, 4, 40..45).trim_end(), "3 }");
        for y in 1..5 {
            assert_eq!(buf[(39, y)].symbol(), "│", "{text}");
        }
        // Colors: the removed line in red; in the changed one, only the
        // words that changed, in red and green with a background.
        assert_eq!(buf[(6, 3)].fg, Color::Red);
        let marked = |x: u16, y: u16| buf[(x, y)].modifier.contains(Modifier::REVERSED);
        assert_eq!(buf[(13, 2)].fg, Color::Red);
        assert!(marked(13, 2) && marked(14, 2) && !marked(15, 2));
        assert!(!marked(6, 2));
        assert_ne!(buf[(6, 2)].fg, Color::Red);
        assert_eq!(buf[(53, 2)].fg, Color::Green);
        assert!((53..60).all(|x| marked(x, 2)));
        assert!(!marked(46, 2));
        assert!(text.contains("1 difference: −1 +0 ~1"), "{text}");
        assert!(text.contains("} next"), "{text}");
        assert!(text.contains("{ previous"), "{text}");
        assert!(text.contains("S swap"), "{text}");
    }

    #[test]
    fn the_same_text_in_other_bytes_is_not_identical() {
        let (_tmp, mut app) = compared("a\nb", "a\nb\n");
        let text = screen_text(&compare_screen(&mut app, 100, 10));
        assert!(!text.contains("Files are identical"), "{text}");
        assert!(
            text.contains("Same text; the bytes differ (BOM, final newline or encoding)"),
            "{text}"
        );
        assert!(!text.contains("difference"), "{text}");
    }

    #[test]
    fn identical_says_so() {
        let (_tmp, mut app) = compared("a\nb\nc\n", "a\nb\nc\n");
        let text = screen_text(&compare_screen(&mut app, 80, 10));
        assert!(text.contains("Files are identical (3 lines)"), "{text}");
        assert!(!text.contains("difference"), "{text}");
    }

    #[test]
    fn trailing_space_on_a_changed_line_is_visible() {
        let (_tmp, mut app) = compared("x = 1\nend\n", "x = 1  \nend\n");
        let buf = compare_screen(&mut app, 80, 10);
        let text = screen_text(&buf);
        assert_eq!(cells(&buf, 1, 40..50).trim_end(), "1 x = 1··");
        assert_eq!(buf[(47, 1)].fg, Color::Green);
        assert_eq!(buf[(48, 1)].fg, Color::Green);
        // Both are the changed words, marked as such.
        let marked = |x: u16| buf[(x, 1)].modifier.contains(Modifier::REVERSED);
        assert!(marked(47) && marked(48));
        // Spaces inside a line stay spaces, and so do those on equal lines.
        assert_eq!(buf[(43, 1)].symbol(), " ");
        assert!(text.contains("Identical except trailing spaces"), "{text}");
    }

    #[test]
    fn the_search_hit_is_highlighted_on_its_side() {
        let (_tmp, mut app) = compared("alpha\nbeta\n", "alpha\nbeta needle\n");
        // Drawn once, so that the sides know their page.
        compare_screen(&mut app, 80, 10);
        for c in ['f', 'n', 'e', 'e', 'd', 'l', 'e', '\n'] {
            let code = if c == '\n' {
                KeyCode::Enter
            } else {
                KeyCode::Char(c)
            };
            app.handle_key(KeyEvent::new(code, KeyModifiers::NONE));
        }
        let buf = compare_screen(&mut app, 80, 10);
        let bold = |x: u16| buf[(x, 2)].modifier.contains(Modifier::BOLD);
        // "2 beta needle": the right side starts at column 40.
        assert_eq!(cells(&buf, 2, 40..53), "2 beta needle");
        assert!(!bold(44) && !bold(46) && bold(47) && bold(52), "hit marked");
        assert!(!buf[(2, 2)].modifier.contains(Modifier::BOLD));
    }

    #[test]
    fn bidi_control_shows_as_dot() {
        let (_tmp, mut app) = compared("a\u{202E}b\nz\n", "ab\nz\n");
        let buf = compare_screen(&mut app, 80, 10);
        let text = screen_text(&buf);
        assert_eq!(cells(&buf, 1, 0..5), "1 a·b", "{text}");
        assert_eq!(buf[(3, 1)].fg, theme().error);
        assert!(!text.contains('\u{202E}'));
    }

    #[test]
    fn wrap_keeps_rows_aligned() {
        let long = "aaaa bbbb cccc dddd eeee ffff gggg hhhh iiii jjjj kkkk llll";
        let (_tmp, mut app) = compared(&format!("{long}\nnext\n"), "short\nnext\n");
        app.compare.as_mut().unwrap().wrap = true;
        // At 60 columns: the left side is 0..29 (27 for text), the bar 29,
        // the right side 30..60.
        let buf = compare_screen(&mut app, 60, 12);
        let text = screen_text(&buf);
        let tall = crate::viewer::WrapRows::new(long, 27).count();
        assert!(tall >= 3, "{tall}");
        let y = 1 + tall as u16;
        assert_eq!(cells(&buf, y, 0..6).trim_end(), "2 next", "{text}");
        assert_eq!(cells(&buf, y, 30..36).trim_end(), "2 next", "{text}");
        assert_eq!(cells(&buf, 1, 30..37).trim_end(), "1 short", "{text}");
        for y in 2..y {
            assert_eq!(cells(&buf, y, 30..60).trim(), "", "{text}");
            assert_eq!(buf[(29, y)].symbol(), "│", "{text}");
        }
    }

    #[test]
    fn while_working_the_sides_show_line_by_line() {
        let (_tmp, mut app) = compared("a\nb\nc\n", "a\nc\n");
        app.compare.as_mut().unwrap().result = app::CompareState::Working;
        let buf = compare_screen(&mut app, 80, 10);
        let text = screen_text(&buf);
        assert_eq!(cells(&buf, 2, 0..5).trim_end(), "2 b");
        assert_eq!(cells(&buf, 2, 40..45).trim_end(), "2 c");
        assert_eq!(cells(&buf, 3, 0..5).trim_end(), "3 c");
        assert_eq!(cells(&buf, 3, 40..45).trim_end(), "");
        assert!(text.contains("Comparing…"), "{text}");
        assert!(!text.contains('┄'), "{text}");
    }

    #[test]
    fn the_notes_say_what_the_comparison_found() {
        use crate::compare::Bytes;
        let (_tmp, mut app) = compared("a\n", "b\n");
        let note = |app: &mut App, state: app::CompareState| {
            app.compare.as_mut().unwrap().result = state;
            screen_text(&compare_screen(app, 100, 10))
        };
        let text = note(
            &mut app,
            app::CompareState::Bytes(Bytes::Differ {
                at: 5,
                left: 10,
                right: 12,
            }),
        );
        assert!(
            text.contains("Binary files differ at byte 5 (sizes 10 and 12)"),
            "{text}"
        );
        let text = note(&mut app, app::CompareState::Bytes(Bytes::Equal { size: 7 }));
        assert!(
            text.contains("Binary files are identical (7 bytes)"),
            "{text}"
        );
        let diff = crate::compare::Diff {
            approximate: true,
            horizon: Some((40, 40)),
            changed: 1,
            hunks: vec![0],
            ..Default::default()
        };
        let text = note(&mut app, app::CompareState::Lines(diff));
        assert!(text.contains("(approximate: took too long)"), "{text}");
        assert!(
            text.contains("(compared up to line 40: a side was cut)"),
            "{text}"
        );
        let diff = crate::compare::Diff {
            horizon: Some((40, 30)),
            changed: 1,
            hunks: vec![0],
            ..Default::default()
        };
        let text = note(&mut app, app::CompareState::Lines(diff));
        assert!(
            text.contains("(compared up to lines 40 and 30: a side was cut)"),
            "{text}"
        );
        app.compare.as_mut().unwrap().note = Some("Comparison stopped".into());
        let text = note(&mut app, app::CompareState::Stopped);
        assert!(text.contains("Comparison stopped"), "{text}");
    }

    #[test]
    fn drawing_sets_the_page_of_both_sides() {
        let (_tmp, mut app) = compared("a\n", "b\n");
        compare_screen(&mut app, 80, 10);
        let view = app.compare.as_ref().unwrap();
        // Ten rows less the header, the rule and the two footer lines.
        assert_eq!(view.sides.each_ref().map(|s| s.page), [6, 6]);
        // The columns for the text, after the line numbers.
        assert_eq!(view.sides.each_ref().map(|s| s.width), [37, 38]);
    }

    #[test]
    fn wrap_keeps_trailing_spaces_visible() {
        let (_tmp, mut app) = compared("aaaa  \nz\n", "aaaa\nz\n");
        app.compare.as_mut().unwrap().wrap = true;
        // At 13 columns: each side 6 wide, 4 for the text.
        let buf = compare_screen(&mut app, 13, 10);
        let text = screen_text(&buf);
        assert_eq!(cells(&buf, 1, 0..6), "1 aaaa", "{text}");
        assert_eq!(cells(&buf, 2, 0..6).trim_end(), "  ··", "{text}");
        assert_eq!(buf[(2, 2)].fg, Color::Red);
        assert_eq!(cells(&buf, 2, 7..13).trim(), "", "{text}");
        assert_eq!(cells(&buf, 3, 0..6).trim_end(), "2 z", "{text}");
        assert_eq!(cells(&buf, 3, 7..13).trim_end(), "2 z", "{text}");
    }

    #[test]
    fn wrap_of_a_changed_line_counts_cells() {
        let (_tmp, mut app) = compared("日本語日本語\nz\n", "日本語日本\nz\n");
        app.compare.as_mut().unwrap().wrap = true;
        // At 13 columns: each side 6 wide, 4 cells for the text, two wide
        // characters a row.
        let buf = compare_screen(&mut app, 13, 10);
        let text = screen_text(&buf);
        let row = |y: u16| cells(&buf, y, 2..6).replace(' ', "");
        assert_eq!(row(1), "日本", "{text}");
        assert_eq!(row(2), "語日", "{text}");
        assert_eq!(row(3), "本語", "{text}");
        assert_eq!(cells(&buf, 4, 0..6).trim_end(), "2 z", "{text}");
    }

    #[test]
    fn differences_the_screen_hides_still_count() {
        let pairs = [
            ("a\u{202E}b\nz\n", "a\u{202D}b\nz\n"),
            ("x\u{1}\nz\n", "x\u{2}\nz\n"),
            ("\tx\nz\n", "        x\nz\n"),
            ("a\r\nz\r\n", "a\nz\n"),
        ];
        for (left, right) in pairs {
            let (_tmp, mut app) = compared(left, right);
            match &app.compare.as_ref().unwrap().result {
                app::CompareState::Lines(d) => {
                    assert!(!d.identical(), "{left:?}");
                    assert_eq!(d.rows[0].kind, crate::compare::Kind::Changed, "{left:?}");
                }
                _ => panic!("not a line diff"),
            }
            let buf = compare_screen(&mut app, 80, 10);
            let text = screen_text(&buf);
            assert!(!text.contains("Files are identical"), "{text}");
            if left.contains('\r') {
                assert!(
                    text.contains("Identical except line ends (CRLF/LF)"),
                    "{text}"
                );
            }
            // The line looks the same on both sides: all of it is marked.
            assert_eq!(buf[(2, 1)].fg, Color::Red, "{text}");
            assert_eq!(buf[(42, 1)].fg, Color::Green, "{text}");
        }
    }

    #[test]
    fn horizontal_scroll_moves_both_columns() {
        let (_tmp, mut app) = compared("abcdefghij\nsame\n", "abcdefghijk\nsame\n");
        app.compare.as_mut().unwrap().left = 3;
        let buf = compare_screen(&mut app, 80, 10);
        assert_eq!(cells(&buf, 1, 0..12).trim_end(), "1 defghij");
        assert_eq!(cells(&buf, 1, 40..53).trim_end(), "1 defghijk");
        assert_eq!(cells(&buf, 2, 0..6).trim_end(), "2 e");
        assert_eq!(cells(&buf, 2, 40..46).trim_end(), "2 e");
    }

    #[test]
    fn a_hostile_changed_line_draws_quickly() {
        let spaces = " ".repeat(2 << 20);
        let (_tmp, mut app) = compared(
            &format!("{spaces}\n{spaces}x\n"),
            &format!("a\ny{spaces}\n"),
        );
        let started = std::time::Instant::now();
        let buf = compare_screen(&mut app, 80, 10);
        // A line of spaces that changed: all of it shows, as `·`.
        assert_eq!(cells(&buf, 1, 0..8), "1 ······");
        assert_eq!(buf[(2, 1)].fg, Color::Red);
        app.compare.as_mut().unwrap().left = 1 << 20;
        compare_screen(&mut app, 80, 10);
        app.compare.as_mut().unwrap().left = 0;
        app.compare.as_mut().unwrap().wrap = true;
        let buf = compare_screen(&mut app, 80, 10);
        assert_eq!(cells(&buf, 1, 0..8), "1 ······");
        assert!(
            started.elapsed() < std::time::Duration::from_secs(2),
            "{:?}",
            started.elapsed()
        );
    }

    #[test]
    fn a_message_shows_over_the_compare_view() {
        let (_tmp, mut app) = compared("a\n", "b\n");
        app.message = Some("Something to say".into());
        let text = screen_text(&compare_screen(&mut app, 80, 10));
        assert!(text.contains("Something to say"), "{text}");
    }

    #[test]
    fn a_picture_is_drawn_in_half_blocks_in_the_middle_of_its_frame() {
        use crate::viewer::image::{self as pictures, Format};
        let data = pictures::tests::encoded(Format::Png, 4, 4, |_, y| {
            if y < 2 {
                [255, 0, 0, 255]
            } else {
                [0, 0, 255, 255]
            }
        });
        let (_, picture) = pictures::decode(&data, pictures::VIEW).unwrap();
        // A frame of 6 by 2 cells at (3, 1): 4 by 4 pixels take 4 by 2 cells,
        // one cell in from the left.
        let area = Rect::new(3, 1, 6, 2);
        let mut buf = ratatui::buffer::Buffer::empty(Rect::new(0, 0, 12, 4));
        draw_picture(
            &mut buf,
            &picture,
            area,
            pictures::View::default(),
            crate::graphics::Kind::Photo,
        );
        let (red, blue) = (Color::Rgb(255, 0, 0), Color::Rgb(0, 0, 255));
        for x in 4..8 {
            let top = &buf[(x, 1)];
            assert_eq!((top.symbol(), top.fg, top.bg), ("▀", red, red));
            let bottom = &buf[(x, 2)];
            assert_eq!((bottom.symbol(), bottom.fg, bottom.bg), ("▀", blue, blue));
        }
        // Nothing drawn around it.
        for at in [(3, 1), (8, 1), (4, 0), (4, 3)] {
            assert_eq!(buf[at].symbol(), " ", "{at:?}");
        }

        // Three rows of pixels, the first column transparent above: the last
        // row is half a cell, and what is transparent is not painted, so the
        // screen behind shows in its own color.
        let data = pictures::tests::encoded(Format::Png, 2, 3, |x, y| match (x, y) {
            (0, 0) => [0, 0, 0, 0],
            _ => [255, 0, 0, 255],
        });
        let (_, picture) = pictures::decode(&data, pictures::VIEW).unwrap();
        let mut buf = ratatui::buffer::Buffer::empty(Rect::new(0, 0, 2, 2));
        draw_picture(
            &mut buf,
            &picture,
            Rect::new(0, 0, 2, 2),
            pictures::View::default(),
            crate::graphics::Kind::Photo,
        );
        let cell = |at: (u16, u16)| (buf[at].symbol().to_string(), buf[at].fg, buf[at].bg);
        assert_eq!(cell((0, 0)), ("▄".to_string(), red, Color::Reset));
        assert_eq!(cell((1, 0)), ("▀".to_string(), red, red));
        assert_eq!(cell((0, 1)), ("▀".to_string(), red, Color::Reset));
        assert_eq!(cell((1, 1)), ("▀".to_string(), red, Color::Reset));
    }

    #[test]
    fn a_small_image_of_a_book_is_drawn_inside_its_line() {
        use crate::viewer::image::{self as pictures, Format};
        use crate::viewer::{LoadOptions, Viewer};
        use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        let tmp = crate::testing::tempdir();
        let mut app = App::new(tmp.path().to_path_buf());
        let eq = pictures::tests::encoded(Format::Png, 13, 30, |_, _| [0, 0, 0, 255]);
        let book = crate::viewer::epub::test_books::picture_book(
            "<p>The inverse <img src=\"../Images/eq.png\"/> of a number.</p>",
            &[("OEBPS/Images/eq.png", &eq)],
        );
        let n = book.len() as u64;
        crate::graphics::on_for_test((9, 22));
        let v = Viewer::from_file("book.epub".into(), n, book, LoadOptions::view(1 << 20));
        app.viewer = Some(v);
        let key = KeyEvent::new(KeyCode::Char(']'), KeyModifiers::NONE);
        app.viewer.as_mut().unwrap().handle_key(key);
        // The first frame asks for the image: its cells are empty.
        crate::graphics::begin_frame();
        let screen = draw_text(&mut app);
        assert!(screen.contains("The inverse"), "{screen}");
        assert!(!screen.contains("[image:"), "{screen}");
        assert!(!screen.contains('\u{10EEEE}'), "{screen}");
        let started = std::time::Instant::now();
        while app.viewer.as_ref().unwrap().table_busy() {
            app.viewer.as_mut().unwrap().poll_table();
            assert!(started.elapsed() < std::time::Duration::from_secs(60));
        }
        // Then it is in the terminal, and its two cells say which part of it
        // each one draws.
        crate::graphics::begin_frame();
        let screen = draw_text(&mut app);
        let row = screen
            .lines()
            .find(|l| l.contains("The inverse"))
            .unwrap_or_else(|| panic!("{screen}"));
        let cells = row.matches('\u{10EEEE}').count();
        assert_eq!(cells, 2, "{row:?}");
        assert!(row.contains("of a number."), "{row:?}");
    }

    #[test]
    fn the_ink_of_a_formula_is_the_color_of_the_text_when_it_can_be_told() {
        assert_eq!(ink_color(Color::Rgb(1, 2, 3)), Some([1, 2, 3]));
        // The colors of the terminal: the tone most terminals show.
        assert_eq!(ink_color(Color::White), Some([242, 242, 242]));
        assert_eq!(ink_color(Color::Gray), Some([204, 204, 204]));
        assert_eq!(ink_color(Color::Black), Some([0, 0, 0]));
        assert_eq!(ink_color(Color::Indexed(15)), ink_color(Color::White));
        assert_eq!(ink_color(Color::Indexed(16)), Some([0, 0, 0]));
        assert_eq!(ink_color(Color::Indexed(231)), Some([255, 255, 255]));
        assert_eq!(ink_color(Color::Indexed(196)), Some([255, 0, 0]));
        assert_eq!(ink_color(Color::Indexed(232)), Some([8, 8, 8]));
        assert_eq!(ink_color(Color::Indexed(255)), Some([238, 238, 238]));
        // The default color of the terminal may be anything.
        assert_eq!(ink_color(Color::Reset), None);
        // Every built-in theme but the one of the terminal's own colors
        // gives a color to draw with.
        assert!(ink_color(crate::config::Theme::classic().text).is_some());
        assert!(ink_color(crate::config::Theme::dark().text).is_some());
    }

    #[test]
    fn a_figure_of_a_book_is_drawn_between_its_paragraphs() {
        use crate::viewer::image::{self as pictures, Format};
        use crate::viewer::{LoadOptions, Viewer};
        use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        let tmp = crate::testing::tempdir();
        let mut app = App::new(tmp.path().to_path_buf());
        let figure = pictures::tests::encoded(Format::Png, 90, 66, |_, _| [0, 0, 0, 255]);
        let book = crate::viewer::epub::test_books::picture_book(
            "<p>Before it.</p><p><img src=\"../Images/f.png\"/></p><p>After it.</p>",
            &[("OEBPS/Images/f.png", &figure)],
        );
        let n = book.len() as u64;
        crate::graphics::on_for_test((9, 22));
        let v = Viewer::from_file("book.epub".into(), n, book, LoadOptions::view(1 << 20));
        app.viewer = Some(v);
        let key = KeyEvent::new(KeyCode::Char(']'), KeyModifiers::NONE);
        app.viewer.as_mut().unwrap().handle_key(key);
        crate::graphics::begin_frame();
        draw_text(&mut app);
        let started = std::time::Instant::now();
        while app.viewer.as_ref().unwrap().table_busy() {
            app.viewer.as_mut().unwrap().poll_table();
            assert!(started.elapsed() < std::time::Duration::from_secs(60));
        }
        crate::graphics::begin_frame();
        let screen = draw_text(&mut app);
        // 90 by 66 pixels grown by a tenth: 99 by 73, eleven cells by four.
        assert_eq!(screen.matches('\u{10EEEE}').count(), 44, "{screen}");
        let before = screen.find("Before it.").expect("the text before");
        let after = screen.find("After it.").expect("the text after");
        let first = screen.find('\u{10EEEE}').unwrap();
        assert!(before < first && first < after, "{screen}");
        assert!(!screen.contains("[image:"), "{screen}");
    }

    #[test]
    fn an_image_of_a_book_says_its_part_and_its_place_among_the_others() {
        use crate::viewer::image::{self as pictures, Format};
        use crate::viewer::{LoadOptions, ViewMode, Viewer};
        use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        let tmp = crate::testing::tempdir();
        let mut app = App::new(tmp.path().to_path_buf());
        let png = pictures::tests::encoded(Format::Png, 40, 20, |_, _| [0, 0, 255, 255]);
        // A name with a control and a text direction character in it.
        let name = "OEBPS/Images/a\u{202e}b\u{7}.png";
        let book = crate::viewer::epub::test_books::picture_book(
            "<p><img src=\"../Images/a&#x202e;b&#7;.png\"/></p><p><img src=\"x.png\"/></p>",
            &[(name, &png)],
        );
        let n = book.len() as u64;
        let mut v = Viewer::from_file("book.epub".into(), n, book, LoadOptions::view(1 << 20));
        app.viewer = Some(v);
        // The book offers the key.
        let screen = draw_text(&mut app);
        assert!(screen.contains("A picture"), "{screen}");
        let press = |app: &mut App, c: char| {
            let key = KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
            app.viewer.as_mut().unwrap().handle_key(key);
        };
        press(&mut app, ']');
        press(&mut app, 'a');
        let started = std::time::Instant::now();
        v = app.viewer.take().unwrap();
        while v.reading_table() {
            v.poll_table();
            assert!(started.elapsed() < std::time::Duration::from_secs(60));
        }
        assert_eq!(v.mode, ViewMode::Image, "{:?}", v.note);
        app.viewer = Some(v);
        let screen = draw_text(&mut app);
        assert!(screen.contains(" PICTURE "), "{screen}");
        assert!(
            screen.contains("book.epub: OEBPS/Images/a·b·.png"),
            "{screen}"
        );
        assert!(screen.contains("PNG 40 x 20, RGBA  ·  1 of 2"), "{screen}");
        assert!(
            screen.contains("] [ picture") && screen.contains("Esc book"),
            "{screen}"
        );
        assert!(screen.contains("▀"), "{screen}");
        for absent in ["Hex", "Dump", "Edit", "Find", "BOOK"] {
            assert!(!screen.contains(absent), "{absent}: {screen}");
        }
        // The zoom is the picture's.
        press(&mut app, '1');
        let screen = draw_text(&mut app);
        assert!(
            screen.contains("1 of 2") && screen.contains('%'),
            "{screen}"
        );
    }

    #[test]
    fn the_viewer_of_a_picture_names_it_and_offers_only_what_it_has() {
        use crate::viewer::image::{self as pictures, Format};
        use crate::viewer::{LoadOptions, ViewMode, Viewer};
        let tmp = crate::testing::tempdir();
        let mut app = App::new(tmp.path().to_path_buf());
        // Bytes that hold a bidi control as text would: a picture has none.
        let data = pictures::tests::encoded(Format::Bmp, 40, 20, |x, _| {
            if x < 20 {
                // BMP keeps blue first: the bytes are E2 80 AE.
                [0xae, 0x80, 0xe2, 255]
            } else {
                [0, 0, 255, 255]
            }
        });
        let n = data.len() as u64;
        let mut v = Viewer::from_file("a.bmp".into(), n, data, LoadOptions::view(1 << 20));
        let started = std::time::Instant::now();
        while v.reading_table() {
            v.poll_table();
            assert!(started.elapsed() < std::time::Duration::from_secs(60));
        }
        assert_eq!(v.mode, ViewMode::Image);
        assert!(v.bidi_count() > 0);
        app.viewer = Some(v);
        let screen = draw_text(&mut app);
        assert!(screen.contains(" PICTURE "), "{screen}");
        assert!(screen.contains("BMP 40 x 20, RGB"), "{screen}");
        assert!(screen.contains("▀"), "{screen}");
        assert!(screen.contains("Hex Dump Edit"), "{screen}");
        for absent in ["Find", "Wrap", "cOdepage", "grep", "bidirectional", "%)"] {
            assert!(!screen.contains(absent), "{absent}: {screen}");
        }
        // The keys of the picture, and no zoom to speak of while it is fitted.
        assert!(
            screen.contains("+ - zoom") && screen.contains("0 fit"),
            "{screen}"
        );
        assert!(!screen.contains('%'), "{screen}");
        // Enlarged: the footer says how much, and the screen shows a part.
        let plus = ratatui::crossterm::event::KeyEvent::new(
            ratatui::crossterm::event::KeyCode::Char('1'),
            ratatui::crossterm::event::KeyModifiers::NONE,
        );
        app.viewer.as_mut().unwrap().handle_key(plus);
        let screen = draw_text(&mut app);
        assert!(screen.contains("BMP 40 x 20, RGB  ·  100%"), "{screen}");
        assert!(screen.contains("▀"), "{screen}");
    }

    #[test]
    fn with_the_terminals_graphics_a_picture_is_placeholder_cells() {
        use crate::viewer::image::{self as pictures, Format};
        crate::graphics::on_for_test((10, 20));
        // 40 by 40 pixels in cells of 10 by 20: four cells by two.
        let data = pictures::tests::encoded(Format::Png, 40, 40, |_, _| [255, 0, 0, 255]);
        let (_, picture) = pictures::decode(&data, pictures::VIEW).unwrap();
        let mut buf = ratatui::buffer::Buffer::empty(Rect::new(0, 0, 12, 6));
        draw_picture(
            &mut buf,
            &picture,
            Rect::new(2, 1, 8, 4),
            pictures::View::default(),
            crate::graphics::Kind::Photo,
        );
        // In the middle of the frame: from (4, 2).
        let id = Color::Rgb(0x58, 0x59, 0x4c);
        for row in 0..2u16 {
            for col in 0..4u16 {
                let cell = &buf[(4 + col, 2 + row)];
                assert_eq!(cell.symbol(), crate::graphics::placeholder(col, row));
                assert_eq!((cell.fg, cell.bg), (id, Color::Reset));
            }
        }
        assert_eq!(buf[(4, 2)].symbol(), "\u{10EEEE}\u{305}\u{305}");
        assert_eq!(buf[(7, 3)].symbol(), "\u{10EEEE}\u{30D}\u{310}");
        // No half block anywhere, and nothing around the picture.
        for y in 0..6 {
            for x in 0..12 {
                let inside = (4..8).contains(&x) && (2..4).contains(&y);
                assert_eq!(buf[(x, y)].symbol() == " ", !inside, "{x},{y}");
            }
        }
    }
}
