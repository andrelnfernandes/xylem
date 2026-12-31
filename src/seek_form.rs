//! Ctrl+F in seeK: a form of a few fields (words, name, text, type, size,
//! date, and any condition) that writes the condition of the box. What is
//! filled in becomes the text of the box as the user types, so the box
//! searches as it does with typing, and the condition written shows how
//! each field is said in SQL.
//!
//! The form opens on the text of the box: each part of a condition it wrote
//! goes back to its field, and any other part to "More", so nothing typed is
//! lost.

use chrono::{Datelike, NaiveDate};

use crate::input::LineInput;
use crate::model::query::words_of;

/// The fields, in the order they are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Words,
    Name,
    Text,
    Type,
    Size,
    Modified,
    More,
}

impl Field {
    pub const ALL: [Field; 7] = [
        Field::Words,
        Field::Name,
        Field::Text,
        Field::Type,
        Field::Size,
        Field::Modified,
        Field::More,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Field::Words => "Words",
            Field::Name => "Name has",
            Field::Text => "Text has",
            Field::Type => "Type",
            Field::Size => "Size",
            Field::Modified => "Modified",
            Field::More => "More (SQL)",
        }
    }

    /// What the field takes, with examples: shown beside it.
    pub fn hint(self) -> &'static str {
        match self {
            Field::Words => "in the name or the text: invoice march",
            Field::Name => "a part, or a pattern: report*.pdf",
            Field::Text => "words of the text, each by its start",
            Field::Type => "extensions: pdf docx",
            Field::Size => "> 1M · < 500k · 1M..5M",
            Field::Modified => "today · week · month · 30 · 2026-03 · >= 2026-01-01",
            Field::More => "SQL: author LIKE '%Machado%' · F1: columns",
        }
    }
}

/// The form: one line of input per field.
pub struct SeekForm {
    pub fields: Vec<LineInput>,
    /// The field the cursor is on.
    pub at: usize,
    /// The field that cannot be written, and why.
    pub error: Option<(Field, String)>,
}

impl SeekForm {
    /// The form for the text of the box, or why it cannot show it (a whole
    /// query).
    pub fn from_text(text: &str) -> Result<SeekForm, String> {
        let mut values: Vec<String> = vec![String::new(); Field::ALL.len()];
        let text = text.trim();
        match crate::seek::mode_of(text) {
            crate::seek::Mode::Select => {
                return Err("A whole query (SELECT) has no form: it stays as typed".into());
            }
            crate::seek::Mode::Words => values[0] = text.to_string(),
            crate::seek::Mode::Condition => {
                let mut words = Vec::new();
                let mut more = Vec::new();
                for part in crate::seek::and_parts(text) {
                    match read_part(&part) {
                        Some((Field::Words, w)) => words.push(w),
                        Some((field, value)) if values[index(field)].is_empty() => {
                            values[index(field)] = value;
                        }
                        _ => more.push(part),
                    }
                }
                values[index(Field::Words)] = words.join(" ");
                values[index(Field::More)] = more.join(" AND ");
            }
        }
        let fields = values.iter().map(|v| LineInput::new(v)).collect();
        // On the first field filled in, or on the words.
        let at = values.iter().position(|v| !v.is_empty()).unwrap_or(0);
        Ok(SeekForm {
            fields,
            at,
            error: None,
        })
    }

    pub fn value(&self, field: Field) -> &str {
        self.fields[index(field)].text.trim()
    }

    /// Moves to the field `by` lines away, without wrapping.
    pub fn move_by(&mut self, by: isize) {
        let last = Field::ALL.len() as isize - 1;
        self.at = (self.at as isize + by).clamp(0, last) as usize;
    }

    /// The text of the box the fields say: the words alone when only they
    /// are filled in (the box reads them as words), else a condition.
    pub fn to_text(&self, today: NaiveDate) -> Result<String, (Field, String)> {
        let others = Field::ALL[1..].iter().any(|&f| !self.value(f).is_empty());
        let words = self.value(Field::Words);
        if !others {
            return Ok(words.to_string());
        }
        let mut parts = Vec::new();
        if let Some(c) = crate::seek::condition(words) {
            parts.push(c);
        }
        let name = self.value(Field::Name);
        if !name.is_empty() {
            parts.push(name_part(name));
        }
        let text = self.value(Field::Text);
        if !text.is_empty() {
            let starts: Vec<String> = words_of(text).iter().map(|w| format!("{w}*")).collect();
            if starts.is_empty() {
                return Err((Field::Text, "Text: words of letters or digits".into()));
            }
            parts.push(format!("words('{}')", starts.join(" ")));
        }
        let ty = self.value(Field::Type);
        if !ty.is_empty() {
            parts.push(type_part(ty).ok_or((Field::Type, "Type: extensions, as pdf docx".into()))?);
        }
        let size = self.value(Field::Size);
        if !size.is_empty() {
            parts.push(
                size_part(size).ok_or((Field::Size, "Size: as > 1M, < 500k or 1M..5M".into()))?,
            );
        }
        let modified = self.value(Field::Modified);
        if !modified.is_empty() {
            parts.push(
                modified_part(modified, today).ok_or((
                    Field::Modified,
                    "Modified: today, week, month, year, a number of days, or a date as 2026-03-31"
                        .into(),
                ))?,
            );
        }
        let more = self.value(Field::More);
        if !more.is_empty() {
            // Its own ORs stay its own.
            if crate::seek::and_parts(more).len() == 1 && has_word(more, "or") {
                parts.push(format!("({more})"));
            } else {
                parts.push(more.to_string());
            }
        }
        Ok(parts.join(" AND "))
    }
}

fn index(field: Field) -> usize {
    Field::ALL.iter().position(|&f| f == field).unwrap_or(0)
}

/// `text` has `word` as a word of its own, in any case, outside quotes.
fn has_word(text: &str, word: &str) -> bool {
    let mut quoted = false;
    let mut current = String::new();
    for c in text.chars().chain(std::iter::once(' ')) {
        if c == '\'' {
            quoted = !quoted;
            current.clear();
        } else if !quoted && c.is_alphanumeric() {
            current.push(c);
        } else {
            if current.eq_ignore_ascii_case(word) {
                return true;
            }
            current.clear();
        }
    }
    false
}

/// A value in quotes, as the condition of the box reads it: a quote is
/// escaped with a backslash, and other backslashes are kept as they are, so
/// one at the end (which would escape the closing quote) is left out.
fn quote(s: &str) -> String {
    format!("'{}'", s.trim_end_matches('\\').replace('\'', "\\'"))
}

/// The text between the quotes of `s`, which is all one value in quotes, as
/// the condition reads it.
fn unquote(s: &str) -> Option<String> {
    let inner = s.strip_prefix('\'')?.strip_suffix('\'')?;
    let mut out = String::new();
    let mut chars = inner.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'\'') => {
                out.push('\'');
                chars.next();
            }
            '\'' => return None,
            c => out.push(c),
        }
    }
    Some(out)
}

/// The name: a part of it, or a pattern with `*` and `?`.
fn name_part(name: &str) -> String {
    if name.contains(['*', '?']) {
        let pattern: String = name
            .chars()
            .map(|c| match c {
                '*' => '%',
                '?' => '_',
                c => c,
            })
            .collect();
        format!("name ILIKE {}", quote(&pattern))
    } else {
        format!("name ILIKE {}", quote(&format!("%{name}%")))
    }
}

fn type_part(types: &str) -> Option<String> {
    let exts: Vec<String> = types
        .split([' ', ',', ';'])
        .map(|e| e.trim().trim_start_matches("*.").trim_start_matches('.'))
        .filter(|e| !e.is_empty())
        .map(str::to_lowercase)
        .collect();
    if exts.is_empty() || exts.iter().any(|e| e.contains(['\'', '\\'])) {
        return None;
    }
    if exts.len() == 1 {
        return Some(format!("ext = {}", quote(&exts[0])));
    }
    let list: Vec<String> = exts.iter().map(|e| quote(e)).collect();
    Some(format!("ext IN ({})", list.join(", ")))
}

/// An operator at the start of `s`, and the rest; `>=` when none.
fn operator(s: &str) -> (&'static str, &str) {
    for op in [">=", "<=", "<>", "!=", ">", "<", "="] {
        if let Some(rest) = s.strip_prefix(op) {
            let op = match op {
                ">=" => ">=",
                "<=" => "<=",
                "<>" | "!=" => "<>",
                ">" => ">",
                "<" => "<",
                _ => "=",
            };
            return (op, rest.trim());
        }
    }
    (">=", s.trim())
}

/// A number of bytes: `1500`, `1.5M`, `500 kb`, `2G` (k, M, G and T count
/// by 1024).
fn bytes(s: &str) -> Option<u64> {
    let s = s.trim().to_lowercase().replace(['_', ' '], "");
    let split = s
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(s.len());
    let (number, unit) = s.split_at(split);
    let number: f64 = number.parse().ok()?;
    let times: u64 = match unit.trim_end_matches("ib").trim_end_matches('b') {
        "" => 1,
        "k" => 1 << 10,
        "m" => 1 << 20,
        "g" => 1 << 30,
        "t" => 1 << 40,
        _ => return None,
    };
    let n = number * times as f64;
    (n.is_finite() && n >= 0.0 && n < u64::MAX as f64).then_some(n.round() as u64)
}

fn size_part(size: &str) -> Option<String> {
    if let Some((low, high)) = size.split_once("..") {
        let (low, high) = (bytes(low)?, bytes(high)?);
        return Some(format!("(size >= {low} AND size <= {high})"));
    }
    let (op, rest) = operator(size.trim());
    Some(format!("size {op} {}", bytes(rest)?))
}

/// A date typed as `2026`, `2026-03` or `2026-03-31`: its first day, and
/// the first day after it.
fn period(s: &str) -> Option<(NaiveDate, NaiveDate)> {
    let parts: Vec<&str> = s.trim().split('-').collect();
    let year: i32 = parts.first()?.parse().ok()?;
    if !(1900..=9999).contains(&year) || parts[0].len() != 4 {
        return None;
    }
    match parts.len() {
        1 => Some((
            NaiveDate::from_ymd_opt(year, 1, 1)?,
            NaiveDate::from_ymd_opt(year + 1, 1, 1)?,
        )),
        2 => {
            let month: u32 = parts[1].parse().ok()?;
            let first = NaiveDate::from_ymd_opt(year, month, 1)?;
            let next = if month == 12 {
                NaiveDate::from_ymd_opt(year + 1, 1, 1)?
            } else {
                NaiveDate::from_ymd_opt(year, month + 1, 1)?
            };
            Some((first, next))
        }
        3 => {
            let day =
                NaiveDate::from_ymd_opt(year, parts[1].parse().ok()?, parts[2].parse().ok()?)?;
            Some((day, day.succ_opt()?))
        }
        _ => None,
    }
}

fn day(d: NaiveDate) -> String {
    format!("'{:04}-{:02}-{:02}'", d.year(), d.month(), d.day())
}

/// The date: a word (`today`, `week`...), a number of days, a period (that
/// period), or a date after an operator (since, before).
fn modified_part(modified: &str, today: NaiveDate) -> Option<String> {
    let m = modified.trim().to_lowercase();
    let days = match m.as_str() {
        "today" => return Some(format!("modified >= {}", day(today))),
        "yesterday" => {
            let yesterday = today.pred_opt()?;
            return Some(format!(
                "(modified >= {} AND modified < {})",
                day(yesterday),
                day(today)
            ));
        }
        "week" => Some(7),
        "month" => Some(30),
        "year" => Some(365),
        other => {
            let n = other
                .trim_end_matches("days")
                .trim_end_matches("day")
                .trim_end_matches('d')
                .trim();
            n.parse::<u32>().ok()
        }
    };
    if let Some(days) = days {
        return Some(format!("age_days <= {days}"));
    }
    if let Some((from, to)) = m.split_once("..") {
        let (from, _) = period(from)?;
        let (_, to) = period(to)?;
        return Some(format!(
            "(modified >= {} AND modified < {})",
            day(from),
            day(to)
        ));
    }
    if m.starts_with(['<', '>', '=']) {
        let (op, rest) = operator(&m);
        let (first, next) = period(rest)?;
        return Some(match op {
            ">=" => format!("modified >= {}", day(first)),
            ">" => format!("modified >= {}", day(next)),
            "<" => format!("modified < {}", day(first)),
            "<=" => format!("modified < {}", day(next)),
            _ => format!("(modified >= {} AND modified < {})", day(first), day(next)),
        });
    }
    let (first, next) = period(&m)?;
    Some(format!(
        "(modified >= {} AND modified < {})",
        day(first),
        day(next)
    ))
}

/// A part of a condition the form wrote: its field and the value to show.
fn read_part(part: &str) -> Option<(Field, String)> {
    let p = part.trim();
    // A word of the words: (name ILIKE '%w%' OR words('w*')).
    if let Some(inner) = p.strip_prefix('(').and_then(|s| s.strip_suffix(')'))
        && let Some((name, words)) = inner.split_once(" OR ")
        && let Some(w) = name
            .strip_prefix("name ILIKE ")
            .and_then(unquote)
            .and_then(|v| v.strip_prefix('%')?.strip_suffix('%').map(String::from))
        && words.starts_with("words(")
        && crate::seek::condition(&w).as_deref() == Some(p)
    {
        return Some((Field::Words, w));
    }
    if let Some(v) = p.strip_prefix("name ILIKE ").and_then(unquote) {
        if let Some(inner) = v.strip_prefix('%').and_then(|s| s.strip_suffix('%'))
            && !inner.contains(['%', '_'])
        {
            return Some((Field::Name, inner.to_string()));
        }
        let glob: String = v
            .chars()
            .map(|c| match c {
                '%' => '*',
                '_' => '?',
                c => c,
            })
            .collect();
        return Some((Field::Name, glob));
    }
    if let Some(v) = p
        .strip_prefix("words(")
        .and_then(|s| s.strip_suffix(')'))
        .and_then(unquote)
    {
        let words: Vec<&str> = v.split_whitespace().collect();
        if words.iter().all(|w| w.ends_with('*')) {
            let plain: Vec<&str> = words.iter().map(|w| w.trim_end_matches('*')).collect();
            return Some((Field::Text, plain.join(" ")));
        }
        return None;
    }
    if let Some(v) = p.strip_prefix("ext = ").and_then(unquote) {
        return Some((Field::Type, v));
    }
    if let Some(list) = p.strip_prefix("ext IN (").and_then(|s| s.strip_suffix(')')) {
        let exts: Option<Vec<String>> = list.split(", ").map(unquote).collect();
        return Some((Field::Type, exts?.join(" ")));
    }
    if let Some(range) = p
        .strip_prefix("(size >= ")
        .and_then(|s| s.strip_suffix(')'))
    {
        let (low, high) = range.split_once(" AND size <= ")?;
        let (low, high): (u64, u64) = (low.parse().ok()?, high.parse().ok()?);
        return Some((Field::Size, format!("{}..{}", human(low), human(high))));
    }
    if let Some(rest) = p.strip_prefix("size ") {
        let (op, n) = operator(rest);
        let n: u64 = n.parse().ok()?;
        return Some((Field::Size, format!("{op} {}", human(n))));
    }
    if let Some(n) = p.strip_prefix("age_days <= ") {
        let value = match n {
            "7" => "week".to_string(),
            "30" => "month".to_string(),
            "365" => "year".to_string(),
            n => {
                n.parse::<u32>().ok()?;
                n.to_string()
            }
        };
        return Some((Field::Modified, value));
    }
    if let Some(d) = p.strip_prefix("modified >= ").and_then(unquote) {
        return Some((Field::Modified, format!(">= {d}")));
    }
    if let Some(d) = p.strip_prefix("modified < ").and_then(unquote) {
        return Some((Field::Modified, format!("< {d}")));
    }
    if let Some(inner) = p
        .strip_prefix("(modified >= ")
        .and_then(|s| s.strip_suffix(')'))
    {
        let (from, to) = inner.split_once(" AND modified < ")?;
        let (from, to) = (unquote(from)?, unquote(to)?);
        return Some((Field::Modified, period_text(&from, &to)?));
    }
    None
}

/// The shortest way to type the period from `from` up to `to`: a year, a
/// month, a day, or both ends.
fn period_text(from: &str, to: &str) -> Option<String> {
    let (a, b) = (
        NaiveDate::parse_from_str(from, "%Y-%m-%d").ok()?,
        NaiveDate::parse_from_str(to, "%Y-%m-%d").ok()?,
    );
    for text in [
        format!("{:04}", a.year()),
        format!("{:04}-{:02}", a.year(), a.month()),
        from.to_string(),
    ] {
        if period(&text) == Some((a, b)) {
            return Some(text);
        }
    }
    Some(format!("{from}..{}", b.pred_opt()?.format("%Y-%m-%d")))
}

/// A number of bytes as typed: `1M` when it is a whole number of M.
fn human(n: u64) -> String {
    for (unit, size) in [("G", 1u64 << 30), ("M", 1 << 20), ("k", 1 << 10)] {
        if n >= size && n.is_multiple_of(size) {
            return format!("{}{unit}", n / size);
        }
    }
    n.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 29).unwrap()
    }

    fn form(values: &[(Field, &str)]) -> SeekForm {
        let mut f = SeekForm::from_text("").unwrap();
        for &(field, v) in values {
            f.fields[index(field)] = LineInput::new(v);
        }
        f
    }

    #[test]
    fn the_words_alone_stay_words() {
        let f = form(&[(Field::Words, "invoice march")]);
        assert_eq!(f.to_text(today()).unwrap(), "invoice march");
    }

    #[test]
    fn each_field_writes_its_part_of_the_condition() {
        let f = form(&[
            (Field::Words, "invoice"),
            (Field::Name, "report*.pdf"),
            (Field::Text, "contract 2026"),
            (Field::Type, ".pdf, DOCX"),
            (Field::Size, "> 1M"),
            (Field::Modified, "month"),
            (Field::More, "author LIKE '%Machado%' OR pages > 10"),
        ]);
        assert_eq!(
            f.to_text(today()).unwrap(),
            "(name ILIKE '%invoice%' OR words('invoice*')) AND name ILIKE 'report%.pdf' \
             AND words('contract* 2026*') AND ext IN ('pdf', 'docx') AND size > 1048576 \
             AND age_days <= 30 AND (author LIKE '%Machado%' OR pages > 10)"
        );
    }

    #[test]
    fn what_the_form_wrote_goes_back_to_its_fields() {
        for values in [
            vec![(Field::Name, "o'brien"), (Field::Type, "pdf")],
            vec![(Field::Words, "invoice march"), (Field::Size, "1M..5M")],
            vec![(Field::Text, "contract"), (Field::Modified, "2026-03")],
            vec![(Field::Modified, ">= 2026-01-01"), (Field::Type, "md txt")],
            vec![(Field::Modified, "yesterday"), (Field::Size, "< 500k")],
            vec![(Field::Name, "x"), (Field::Modified, "2026")],
            vec![(Field::Name, "x"), (Field::Modified, "week")],
        ] {
            let text = form(&values).to_text(today()).unwrap();
            let back = SeekForm::from_text(&text).unwrap();
            assert_eq!(back.to_text(today()).unwrap(), text, "{values:?}");
        }
        let back = SeekForm::from_text("name ILIKE '%o\\'brien%' AND ext = 'pdf'").unwrap();
        assert_eq!(back.value(Field::Name), "o'brien");
        assert_eq!(back.value(Field::Type), "pdf");
    }

    #[test]
    fn a_part_the_form_does_not_know_goes_to_more() {
        let f = SeekForm::from_text("ext = 'pdf' AND (size > 5 OR depth < 2) AND tagged").unwrap();
        assert_eq!(f.value(Field::Type), "pdf");
        assert_eq!(f.value(Field::More), "(size > 5 OR depth < 2) AND tagged");
        assert!(SeekForm::from_text("SELECT name FROM files").is_err());
    }

    #[test]
    fn sizes_and_dates_as_typed() {
        assert_eq!(size_part("1.5M").as_deref(), Some("size >= 1572864"));
        assert_eq!(size_part("<= 500 kb").as_deref(), Some("size <= 512000"));
        assert_eq!(size_part("2 mib").as_deref(), Some("size >= 2097152"));
        assert_eq!(size_part("lots"), None);
        assert_eq!(
            modified_part("today", today()).as_deref(),
            Some("modified >= '2026-12-29'")
        );
        assert_eq!(
            modified_part("10 days", today()).as_deref(),
            Some("age_days <= 10")
        );
        assert_eq!(
            modified_part("2026-02", today()).as_deref(),
            Some("(modified >= '2026-02-01' AND modified < '2026-03-01')")
        );
        assert_eq!(
            modified_part("< 2025", today()).as_deref(),
            Some("modified < '2025-01-01'")
        );
        assert_eq!(
            modified_part("2026-01-01..2026-03-31", today()).as_deref(),
            Some("(modified >= '2026-01-01' AND modified < '2026-04-01')")
        );
        assert_eq!(modified_part("someday", today()), None);
    }

    #[test]
    fn a_field_that_cannot_be_written_says_which() {
        let f = form(&[(Field::Name, "x"), (Field::Size, "big")]);
        assert_eq!(f.to_text(today()).unwrap_err().0, Field::Size);
    }

    #[test]
    fn every_condition_written_is_one_the_box_reads() {
        let f = form(&[
            (Field::Words, "invoice"),
            (Field::Name, "re?ort*"),
            (Field::Text, "contract"),
            (Field::Type, "pdf docx"),
            (Field::Size, "1M..5M"),
            (Field::Modified, "2026-01-01..2026-03-31"),
        ]);
        let text = f.to_text(today()).unwrap();
        assert_eq!(crate::seek::mode_of(&text), crate::seek::Mode::Condition);
        let cond = crate::seek::condition(&text).unwrap();
        crate::model::query::FileQuery::parse(&cond, false).expect("parses");
    }
}
