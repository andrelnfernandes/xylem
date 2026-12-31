//! The seeK box (K): where it looks, who answers for the text of the files,
//! the results, and the line typed with how it is read. Each of these has
//! its own row, so the whole state is on the screen at once.

use super::*;
use crate::seek::{Mode, Seek, Universe};
use crate::seek_form::Field;

/// Width of the labels on the left ("Where", "Text").
const LABEL: usize = 7;

/// A line of keys and what they do: `Enter: in the list · Tab: where`.
fn keys_line(pairs: &[(&str, &str)]) -> Line<'static> {
    let t = theme();
    let key = Style::new().fg(t.key).add_modifier(Modifier::BOLD);
    let dim = Style::new().fg(t.dim);
    let mut spans = vec![Span::raw(" ")];
    for (i, (k, what)) in pairs.iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled(" · ", dim));
        }
        spans.push(Span::styled((*k).to_string(), key));
        spans.push(Span::styled(format!(": {what}"), dim));
    }
    Line::from(spans)
}

fn label(text: &str) -> Span<'static> {
    let t = theme();
    Span::styled(
        format!(" {text:<width$}", width = LABEL - 1),
        Style::new().fg(t.key).add_modifier(Modifier::BOLD),
    )
}

/// The five places, the one searched marked; where they do not fit side by
/// side, the one searched and where Tab goes.
fn where_line(sb: &Seek, width: u16) -> Line<'static> {
    let t = theme();
    let dim = Style::new().fg(t.dim);
    let on = highlight(true).add_modifier(Modifier::BOLD);
    let mut spans = vec![label("Where")];
    for u in Universe::ALL {
        let style = if u == sb.universe { on } else { dim };
        spans.push(Span::styled(format!(" {} ", u.label()), style));
        spans.push(Span::raw(" "));
    }
    spans.push(Span::styled(
        "F2",
        Style::new().fg(t.key).add_modifier(Modifier::BOLD),
    ));
    spans.push(Span::styled(" other folder", dim));
    let used: usize = spans.iter().map(Span::width).sum();
    if used <= usize::from(width) {
        return Line::from(spans);
    }
    Line::from(vec![
        label("Where"),
        Span::styled(format!(" {} ", sb.universe.label()), on),
        Span::styled(format!(" · Tab: {}", sb.universe.next(true).label()), dim),
        Span::styled(" · F2: other folder", dim),
    ])
}

/// How many files the place has, and which folder it is; on the whole
/// disk, how far the walk got.
fn place_line(sb: &Seek, root: &str, width: u16) -> Line<'static> {
    let t = theme();
    let dim = Style::new().fg(t.dim);
    let select = sb.mode == Mode::Select;
    let later = select && !matches!(sb.universe, Universe::Tagged | Universe::Visible);
    let indent = Span::raw(" ".repeat(LABEL + 1));
    if let Some(d) = &sb.disk
        && (sb.reading || sb.done())
    {
        let folders = d
            .walk
            .as_ref()
            .map_or(0, crate::disk_walk::DiskWalk::folders);
        let top = home_short(&d.top);
        let text = match (&d.catalog, d.made) {
            (Some(_), Some(made)) => format!(
                "{top} · from the catalog of {}: {} files",
                crate::catalog::date(made),
                fmt_num(sb.candidates as u64)
            ),
            (None, Some(made)) if d.catalog_broken.is_none() => format!(
                "{top} · {} the disk since the catalog of {}: {} folders, {} new files",
                if sb.reading { "checking" } else { "checked" },
                crate::catalog::date(made),
                fmt_num(folders as u64),
                fmt_num(sb.candidates.saturating_sub(d.from_catalog) as u64)
            ),
            _ if sb.reading => format!(
                "{top} · reading the disk: {} folders, {} files (Esc stops)",
                fmt_num(folders as u64),
                fmt_num(sb.candidates as u64)
            ),
            _ => format!(
                "{top} · {} folders, {} files",
                fmt_num(folders as u64),
                fmt_num(sb.candidates as u64)
            ),
        };
        return Line::from(vec![indent, Span::styled(text, dim)]);
    }
    let files = if sb.candidates == 1 { "file" } else { "files" };
    let count = if later {
        "files counted when Enter runs it".to_string()
    } else {
        format!("{} {files}", fmt_num(sb.candidates as u64))
    };
    let folder = match sb.universe {
        Universe::Folder | Universe::Branch => Some(root.to_string()),
        Universe::Disk => Some(
            sb.disk
                .as_ref()
                .map(|d| home_short(&d.top))
                .unwrap_or_else(|| home_short(&crate::disk_walk::top_of(Path::new(root)))),
        ),
        Universe::Tagged | Universe::Visible => None,
    };
    let room = usize::from(width).saturating_sub(LABEL + 1 + count.chars().count() + 3);
    let text = match folder {
        Some(f) if room > 3 => format!("{} · {count}", fit_tail(&f, room)),
        _ => count,
    };
    Line::from(vec![indent, Span::styled(text, dim)])
}

/// Who answers for the text of the files: the index, the files read from
/// the disk, or nobody yet (asked first). The question of a big reading is
/// here, as it is about the same thing.
fn text_line(sb: &Seek, typed: &str) -> Line<'static> {
    let t = theme();
    let dim = Style::new().fg(t.dim);
    let plain = Style::new().fg(t.text);
    let ask = Style::new().fg(t.key).add_modifier(Modifier::BOLD);
    let mut spans = vec![label("Text")];
    let indexes = || -> String {
        match sb.index_roots.as_slice() {
            [one] if *one == sb.origin_path => "the index of this folder".to_string(),
            [one] => format!("the index of {}", home_short(one)),
            many => format!("{} indexes", many.len()),
        }
    };
    let make = crate::index::available();
    let mut say = |text: String, style: Style| spans.push(Span::styled(text, style));
    if let Some(broken) = &sb.broken_index {
        spans.push(Span::styled(broken.clone(), Style::new().fg(t.error)));
        return Line::from(spans);
    }
    if typed.is_empty() {
        if !sb.index_roots.is_empty() {
            say(format!("words are looked up in {}", indexes()), dim);
        } else if make {
            say(
                "no index here: words are looked for in the files themselves · ".into(),
                dim,
            );
            say("Alt+W".into(), ask);
            say(" indexes this folder".into(), dim);
        } else {
            say("words are looked for in the files themselves".into(), dim);
        }
        return Line::from(spans);
    }
    if sb.mode == Mode::Select {
        say(
            "a whole query reads what it needs when Enter runs it".into(),
            dim,
        );
        return Line::from(spans);
    }
    if sb.error.is_some() || sb.stale() && sb.index_wait.is_none() {
        return Line::from(spans);
    }
    if !sb.reads_text {
        say(
            "not needed: names, dates and sizes answer at once".into(),
            dim,
        );
        return Line::from(spans);
    }
    if sb.index_wait.is_some() {
        say(
            format!("◷ looking up the words in {}… (typing goes on)", indexes()),
            plain,
        );
        return Line::from(spans);
    }
    let offer = |spans: &mut Vec<Span<'static>>| {
        if make {
            spans.push(Span::styled(" · ", dim));
            spans.push(Span::styled("Alt+W", ask));
            spans.push(Span::styled(" indexes this folder", dim));
        }
    };
    if let Some(d) = &sb.disk {
        let top = home_short(&d.top);
        if sb.confirming {
            say(
                format!(
                    "○ Enter reads the text of every file of the whole disk {top}; Esc does not"
                ),
                ask,
            );
        } else if !sb.index_roots.is_empty() {
            say(
                format!(
                    "◐ {} answers for what it has; the rest is read from the disk",
                    indexes()
                ),
                dim,
            );
        } else {
            say(
                "○ no index: the text of each file is read from the disk".into(),
                dim,
            );
        }
        return Line::from(spans);
    }
    let (done, total) = sb.job.as_ref().map_or((0, 0), |j| (j.done(), j.total()));
    let answered = sb.from_index;
    let why = match (&sb.unindexed_in, sb.index_roots.is_empty()) {
        (_, true) => ", no index here".to_string(),
        (Some(folder), false) => format!(", most in {folder}{}", std::path::MAIN_SEPARATOR),
        (None, false) => String::new(),
    };
    let mark = if answered > 0 { "◐" } else { "○" };
    let by_index = if answered > 0 {
        format!("{} answered for {} · ", indexes(), fmt_num(answered as u64))
    } else {
        String::new()
    };
    if sb.confirming {
        say(format!("{mark} {by_index}"), dim);
        say(
            format!(
                "Enter reads the text of {} files ({}){why}; Esc does not",
                fmt_num(total as u64),
                crate::usage::size(sb.bytes_left())
            ),
            ask,
        );
        return Line::from(spans);
    }
    if sb.reading {
        let then = if sb.apply_when_done {
            ", then the list"
        } else {
            ""
        };
        say(
            format!(
                "{mark} {by_index}reading the text: {} of {}{then} (Esc stops)",
                fmt_num(done as u64),
                fmt_num(total as u64)
            ),
            plain,
        );
        return Line::from(spans);
    }
    if sb.stopped && done < total {
        say(
            format!(
                "■ {by_index}stopped after {} of {} files: Enter reads the rest",
                fmt_num(done as u64),
                fmt_num(total as u64)
            ),
            plain,
        );
        return Line::from(spans);
    }
    match (total, answered) {
        (0, 0) => say("● nothing to read".into(), dim),
        (0, n) => say(
            format!(
                "● {} answered for all {} files",
                indexes(),
                fmt_num(n as u64)
            ),
            dim,
        ),
        (m, 0) => {
            say(
                format!("○ {} files read from the disk{why}", fmt_num(m as u64)),
                dim,
            );
            offer(&mut spans);
        }
        (m, n) => {
            say(
                format!(
                    "◐ {} answered for {} · {} read from the disk{why}",
                    indexes(),
                    fmt_num(n as u64),
                    fmt_num(m as u64)
                ),
                dim,
            );
            offer(&mut spans);
        }
    }
    Line::from(spans)
}

/// The results: name, folder, date, and the line where the words are.
fn result_lines(sb: &Seek) -> Vec<Line<'static>> {
    let t = theme();
    let dim = Style::new().fg(t.dim);
    let plain = Style::new().fg(t.text);
    let start = sb.scroll;
    let end = (sb.scroll + sb.page).min(sb.results.len());
    let name_col_width = 22;
    let dir_col_width = 24;
    let mut lines = Vec::new();
    for (row_idx, res) in sb.results[start..end].iter().enumerate() {
        let is_selected = start + row_idx == sb.selected;
        let tag_span = if res.tagged {
            Span::styled("* ", Style::new().fg(t.tagged))
        } else {
            Span::raw("  ")
        };
        // `fit` pads to the width in screen columns; `format!` would pad
        // again by characters, two too many for each CJK letter.
        let name_fitted = fit(&res.name.to_string_lossy(), name_col_width);
        let name_span = Span::styled(
            format!("{name_fitted} "),
            Style::new().fg(t.text).add_modifier(Modifier::BOLD),
        );
        // From the folder looked in, as the list will show it.
        let rel = res.dir.strip_prefix(&sb.origin_path).unwrap_or(&res.dir);
        let dir_str = if rel.as_os_str().is_empty() {
            ".".into()
        } else {
            rel.to_string_lossy()
        };
        let dir_fitted = fit_tail(&dir_str, dir_col_width);
        let dir_span = Span::styled(format!("{} ", pad(&dir_fitted, dir_col_width)), dim);
        let date_str = res.modified.map_or(String::new(), fmt_time);
        let date_span = Span::styled(format!("{:<16} ", date_str), dim);
        let divider_span = Span::styled("│ ", Style::new().fg(t.border));
        let mut spans = vec![tag_span, name_span, dir_span, date_span, divider_span];
        if let Some(snip) = &res.snippet
            && !snip.is_empty()
        {
            if let Some(line) = res.line {
                spans.push(Span::styled(format!("L{line}: "), dim));
            }
            spans.push(Span::styled(snip.clone(), plain));
        }
        let line = Line::from(spans);
        lines.push(if is_selected {
            line.style(highlight(true))
        } else {
            line
        });
    }
    lines
}

/// What the results area says when there are no results to show.
fn empty_lines(sb: &Seek, typed: &str) -> Vec<Line<'static>> {
    let t = theme();
    let dim = Style::new().fg(t.dim);
    let said = Style::new().fg(t.message).add_modifier(Modifier::BOLD);
    let plain = Style::new().fg(t.text);
    let mut lines = Vec::new();
    if typed.is_empty() {
        for (text, style) in [
            (
                "  Words find files by their name or by the text inside them:",
                plain,
            ),
            ("      invoice march", said),
            (
                "  A condition in SQL finds them by what is known of each one:",
                plain,
            ),
            ("      ext = 'pdf' AND size > 1000000", said),
            (
                "      modified >= '2026-01-01' AND name LIKE 'report%'",
                said,
            ),
            (
                "      ext IN ('md', 'txt') AND content LIKE '%invoice%'",
                said,
            ),
            (
                "  Columns: name ext path dir depth size disk modified created age_days",
                dim,
            ),
            (
                "           mode kind tagged owner group_name git type dup content",
                dim,
            ),
            (
                "           title author pages width height camera taken artist album",
                dim,
            ),
            ("           year duration", dim),
            (
                "  Ctrl+F opens a form that writes the condition for you.",
                plain,
            ),
            (
                "  Enter shows what was found in the file list, to copy, move,",
                plain,
            ),
            ("  delete or rename it.", plain),
        ] {
            lines.push(Line::styled(text, style));
        }
    } else if let Some(error) = &sb.error {
        lines.push(Line::styled(format!("  {error}"), said));
        if sb.mode == Mode::Condition {
            lines.push(Line::styled(
                "  Read as a SQL condition. Words alone (no = < > or quotes) look in names and texts.",
                dim,
            ));
        }
    } else if sb.mode == Mode::Select {
        lines.push(Line::styled(
            "  A whole query: Enter runs it and shows its table.",
            plain,
        ));
    } else if sb.stale() {
        let text = if sb.loading {
            "  Reading the folders from the disk..."
        } else {
            "  Looking..."
        };
        lines.push(Line::styled(text, dim));
    } else if sb.reading || sb.confirming || sb.index_wait.is_some() {
        lines.push(Line::styled("  Nothing found yet.", dim));
    } else {
        lines.push(Line::styled("  Nothing found.", said));
        for e in &sb.explanation {
            lines.push(Line::styled(format!("  {e}"), plain));
        }
    }
    lines
}

/// The form (Ctrl+F): a field per line, the one being typed in marked, and
/// what it takes beside it. Returns where the cursor goes.
fn draw_form(frame: &mut Frame, sb: &Seek, area: Rect) -> Option<(u16, u16)> {
    let form = sb.form.as_ref()?;
    let t = theme();
    let dim = Style::new().fg(t.dim);
    let key = Style::new().fg(t.key).add_modifier(Modifier::BOLD);
    let wrong = Style::new().fg(t.error).add_modifier(Modifier::BOLD);
    let label_w = 12;
    let value_w = (usize::from(area.width) / 4).clamp(12, 30);
    let mut cursor = None;
    for (i, field) in Field::ALL.iter().enumerate() {
        if i as u16 >= area.height {
            break;
        }
        let row = Rect {
            y: area.y + i as u16,
            height: 1,
            ..area
        };
        let at = i == form.at;
        let input = &form.fields[i];
        let bad = form.error.as_ref().is_some_and(|(f, _)| f == field);
        let label_style = match (bad, at) {
            (true, _) => wrong,
            (false, true) => key,
            (false, false) => Style::new().fg(t.text),
        };
        let marker = if at { "▸ " } else { "  " };
        // The end of a long value, where the cursor is.
        let before: String = input.text.chars().take(input.cursor).collect();
        let before_w: usize = before.chars().map(char_width).sum();
        let skip = before_w.saturating_sub(value_w.saturating_sub(1));
        let shown: String = {
            let mut w = 0;
            input
                .text
                .chars()
                .skip_while(|c| {
                    let keep = w >= skip;
                    if !keep {
                        w += char_width(*c);
                    }
                    !keep
                })
                .collect()
        };
        let value_style = if at {
            highlight(true)
        } else {
            Style::new().fg(t.text).add_modifier(Modifier::UNDERLINED)
        };
        let line = Line::from(vec![
            Span::styled(marker, key),
            Span::styled(pad(field.label(), label_w), label_style),
            Span::styled(pad(&fit(&shown, value_w), value_w), value_style),
            Span::styled(format!("  {}", field.hint()), dim),
        ]);
        frame.render_widget(line, row);
        if at {
            let x = row.x + 2 + label_w as u16 + (before_w - skip) as u16;
            cursor = Some((x.min(row.right().saturating_sub(1)), row.y));
        }
    }
    cursor
}

pub(super) fn draw_seek(frame: &mut Frame, sb: &mut Seek, root: &str, screen: Rect) {
    let t = theme();
    let width = (screen.width * 88 / 100).clamp(60, 128).min(screen.width);
    let height = (screen.height * 80 / 100).clamp(16, 36).min(screen.height);
    let area = Rect {
        x: screen.x + (screen.width.saturating_sub(width)) / 2,
        y: screen.y + (screen.height.saturating_sub(height)) / 2,
        width,
        height,
    };
    frame.render_widget(Clear, area);
    let typed = sb.input.text.trim().to_string();
    let count_text = if typed.is_empty() {
        String::new()
    } else {
        format!(" {} found ", fmt_num(sb.found() as u64))
    };
    let block = panel(" seeK ", true).title_top(Line::from(count_text).right_aligned());
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let roomy = inner.height >= 16;
    let rule = u16::from(roomy);
    let [
        where_area,
        place_area,
        text_area,
        rule_top,
        results_area,
        rule_bottom,
        input_area,
        reading_area,
        footer_area,
    ] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(rule),
        Constraint::Min(3),
        Constraint::Length(rule),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(inner);

    let dim = Style::new().fg(t.dim);
    let line_of = |w: u16| Line::styled("─".repeat(usize::from(w)), Style::new().fg(t.border));
    frame.render_widget(where_line(sb, where_area.width), where_area);
    frame.render_widget(place_line(sb, root, place_area.width), place_area);
    frame.render_widget(text_line(sb, &typed), text_area);
    if roomy {
        frame.render_widget(line_of(rule_top.width), rule_top);
        frame.render_widget(line_of(rule_bottom.width), rule_bottom);
    }

    // The form, and below it the results when there is room.
    let mut form_cursor = None;
    let mut list_area = results_area;
    if sb.form.is_some() {
        let form_rows = Field::ALL.len() as u16;
        let form_area = Rect {
            height: form_rows.min(results_area.height),
            ..results_area
        };
        form_cursor = draw_form(frame, sb, form_area);
        let left = results_area.height.saturating_sub(form_rows + 1);
        if left >= 3 {
            frame.render_widget(
                line_of(results_area.width),
                Rect {
                    y: results_area.y + form_rows,
                    height: 1,
                    ..results_area
                },
            );
            list_area = Rect {
                y: results_area.y + form_rows + 1,
                height: left,
                ..results_area
            };
        } else {
            list_area = Rect {
                height: 0,
                ..results_area
            };
        }
    }
    sb.page = usize::from(list_area.height).max(1);
    if list_area.height > 0 {
        let spot = Spot::Item {
            list: mouse::Own::SearchResults,
            offset: sb.scroll,
            len: sb.results.len(),
        };
        hit(list_area, spot);
        sb.keep_visible();
        sb.ensure_snippets();
        // The lines that explain are wrapped; the results are cut.
        let paragraph = if sb.results.is_empty() {
            Paragraph::new(empty_lines(sb, &typed)).wrap(ratatui::widgets::Wrap { trim: false })
        } else {
            Paragraph::new(result_lines(sb))
        };
        frame.render_widget(paragraph, list_area);
    }

    // The line typed, after how it is read.
    // As typed now: the search, and `sb.mode`, wait for a pause.
    let (mode_label, mode_style) = match (typed.is_empty(), crate::seek::mode_of(&typed)) {
        (true, _) => (
            " seeK ▸ ",
            Style::new().fg(t.key).add_modifier(Modifier::BOLD),
        ),
        (false, Mode::Words) => (
            " Words ▸ ",
            Style::new().fg(t.key).add_modifier(Modifier::BOLD),
        ),
        (false, Mode::Condition) => (
            " SQL ▸ ",
            Style::new().fg(t.message).add_modifier(Modifier::BOLD),
        ),
        (false, Mode::Select) => (
            " SELECT ▸ ",
            Style::new().fg(t.message).add_modifier(Modifier::BOLD),
        ),
    };
    let text_style = if sb.form.is_some() {
        dim
    } else if sb.selected_text {
        highlight(true)
    } else {
        Style::new().fg(t.text)
    };
    let label_w = Span::raw(mode_label).width() as u16;
    let room = usize::from(input_area.width.saturating_sub(label_w + 1));
    let before: String = sb.input.text.chars().take(sb.input.cursor).collect();
    let before_w: usize = before.chars().map(char_width).sum();
    // A text longer than the line shows its end, where the cursor is.
    let skip = before_w.saturating_sub(room.saturating_sub(1));
    let mut w = 0;
    let shown: String = sb
        .input
        .text
        .chars()
        .skip_while(|c| {
            let keep = w >= skip;
            if !keep {
                w += char_width(*c);
            }
            !keep
        })
        .collect();
    let form_ok = sb.form.as_ref().is_some_and(|f| f.error.is_none());
    if form_ok {
        // The condition the form writes, whole, over two lines.
        let both = Rect {
            height: 2,
            ..input_area
        };
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(mode_label, mode_style),
                Span::styled(sb.input.text.clone(), Style::new().fg(t.text)),
            ]))
            .wrap(ratatui::widgets::Wrap { trim: false }),
            both,
        );
    } else {
        frame.render_widget(
            Line::from(vec![
                Span::styled(mode_label, mode_style),
                Span::styled(shown, text_style),
            ]),
            input_area,
        );
    }

    // How the line is read, or what is wrong with it.
    let wrong = Style::new().fg(t.error);
    let reading = if let Some((_, why)) = sb.form.as_ref().and_then(|f| f.error.as_ref()) {
        Line::styled(format!("   ✗ {why}"), wrong)
    } else if let Some(error) = &sb.error {
        Line::styled(format!("   ✗ {error}"), wrong)
    } else if form_ok {
        Line::default()
    } else if typed.is_empty() {
        Line::styled(
            "   ↳ words, a condition in SQL, or a whole SELECT: examples above",
            dim,
        )
    } else {
        Line::styled(format!("   ↳ {}", crate::seek::reading(&typed)), dim)
    };
    if !form_ok {
        frame.render_widget(reading, reading_area);
    }

    let footer = if let Some(list) = sb.input.list() {
        // Drawn at the end, over everything: see [`draw_frame`].
        list.anchor.set(Some(input_area.y));
        keys_line(&[
            ("↑↓", "choose"),
            ("Enter", "in the line"),
            ("Del", "forget"),
            ("Esc", "close"),
            ("type", "filter"),
        ])
    } else if sb.confirm_reroot {
        let top = sb
            .disk
            .as_ref()
            .map(|d| d.top.display().to_string())
            .unwrap_or_default();
        Line::styled(
            format!(
                " Enter: {top} becomes the tree of this window, to list the results; its tags are lost. Esc: no "
            ),
            Style::new().fg(t.key).add_modifier(Modifier::BOLD),
        )
    } else if sb.form.is_some() {
        keys_line(&[
            ("↑↓", "field"),
            ("Enter", "in the list"),
            ("Tab", "where"),
            ("Ctrl+F", "back to the line"),
            ("Esc", "close"),
        ])
    } else if typed.is_empty() {
        keys_line(&[
            ("Enter", "the list shows everything"),
            ("Tab", "where"),
            ("Ctrl+F", "form"),
            ("↑", "searches of before"),
            ("Alt+N", "indexes"),
        ])
    } else if sb.mode == Mode::Select {
        keys_line(&[("Enter", "the table"), ("Tab", "where"), ("↑", "before")])
    } else {
        keys_line(&[
            ("Enter", "in the list"),
            ("Tab", "where"),
            ("Ctrl+F", "form"),
            ("Ctrl+V", "view"),
            ("↑", "before"),
            ("Alt+N", "indexes"),
        ])
    };
    frame.render_widget(footer, footer_area);

    let cursor = form_cursor.unwrap_or_else(|| {
        let x = input_area.x + label_w + (before_w - skip) as u16;
        (x.min(input_area.right().saturating_sub(1)), input_area.y)
    });
    frame.set_cursor_position(cursor);
}
