//! The CSS of a book, a subset of it (docs/plans/viewer-ebook-graphic.md,
//! stage 2): its rules matched against the elements of a chapter (by
//! simplecss), in the order of the cascade (Xylem's own sheet for HTML, the
//! book's sheets, then each element's `style`, `!important` last), and the
//! properties a book reads by turned into the style each element is set in.
//! What is not in the subset is passed over, as an ebook reader does.
//!
//! Every number is clamped to a sane range: a hostile `font-size: 1e9px`
//! or a margin of a million pixels does not make a page of nothing.

use simplecss::{AttributeOperator, DeclarationTokenizer, PseudoClass, StyleSheet};

use super::tree::Tree;

/// Xylem's own idea of HTML, before any sheet of the book: what the user
/// agent's sheet of a browser does, with paragraphs as in a printed book.
pub const USER_AGENT: &str = "
html, body, div, p, blockquote, ol, ul, dl, dt, dd, li, h1, h2, h3, h4, h5, h6, pre,
figure, figcaption, section, article, header, footer, aside, nav, main, address, center,
table, thead, tbody, tfoot, tr, td, th, caption, hr, hgroup, details, summary, form,
fieldset, legend, menu, dir { display: block }
li { display: list-item }
head, script, style, title, template, noscript, link, meta, base, area, map, param,
object, embed, video, audio, iframe, svg, math, rt, rp { display: none }
body { line-height: 1.4 }
h1 { font-size: 1.8em; font-weight: bold; margin-top: 1.2em; margin-bottom: 0.6em; line-height: 1.2 }
h2 { font-size: 1.5em; font-weight: bold; margin-top: 1.2em; margin-bottom: 0.6em; line-height: 1.2 }
h3 { font-size: 1.25em; font-weight: bold; margin-top: 1em; margin-bottom: 0.4em; line-height: 1.2 }
h4 { font-size: 1.1em; font-weight: bold; margin-top: 1em; margin-bottom: 0.4em }
h5, h6 { font-size: 1em; font-weight: bold; margin-top: 1em; margin-bottom: 0.4em }
p + p { text-indent: 1.5em }
blockquote { margin-top: 0.5em; margin-bottom: 0.5em; margin-left: 2em; margin-right: 2em }
pre { white-space: pre; font-family: monospace; font-size: 0.9em; margin-top: 0.5em; margin-bottom: 0.5em }
ol, ul { margin-left: 1.5em }
ul { list-style-type: disc }
ol { list-style-type: decimal }
ul ul, ol ul { list-style-type: circle }
ul ul ul, ul ol ul, ol ul ul, ol ol ul { list-style-type: square }
dd { margin-left: 2em }
center { text-align: center }
th { font-weight: bold }
hr { margin-top: 1em; margin-bottom: 1em }
b, strong { font-weight: bold }
i, em, cite, var, dfn, address { font-style: italic }
code, tt, kbd, samp { font-family: monospace }
sup { vertical-align: super; font-size: 0.7em }
sub { vertical-align: sub; font-size: 0.7em }
u, ins { text-decoration: underline }
s, strike, del { text-decoration: line-through }
small { font-size: 0.85em }
big { font-size: 1.2em }
";

/// The most rules of a chapter's sheets, and the most declarations of an
/// element's own `style`.
pub const MAX_RULES: usize = 4000;
pub const MAX_INLINE: usize = 64;
/// The font sizes allowed, in pixels, and the longest length.
pub const MIN_SIZE: f32 = 6.0;
pub const MAX_SIZE: f32 = 200.0;
pub const MAX_LENGTH: f32 = 10_000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Display {
    Block,
    Inline,
    ListItem,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Start,
    End,
    Left,
    Right,
    Center,
    Justify,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LineHeight {
    /// A multiple of the font size.
    Factor(f32),
    /// Pixels.
    Px(f32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Raise {
    Baseline,
    Super,
    Sub,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transform {
    None,
    Upper,
    Lower,
    Capitalize,
}

/// A box set to a side, the text going round it (`float`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Float {
    None,
    Left,
    Right,
}

/// The marker of an item of a list (`list-style-type`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListType {
    None,
    Disc,
    Circle,
    Square,
    Decimal,
    DecimalZero,
    LowerAlpha,
    UpperAlpha,
    LowerRoman,
    UpperRoman,
    LowerGreek,
}

impl ListType {
    /// A keyword of `list-style-type`.
    fn parse(v: &str) -> Option<ListType> {
        Some(match v {
            "none" => ListType::None,
            "disc" => ListType::Disc,
            "circle" => ListType::Circle,
            "square" => ListType::Square,
            "decimal" => ListType::Decimal,
            "decimal-leading-zero" => ListType::DecimalZero,
            "lower-alpha" | "lower-latin" => ListType::LowerAlpha,
            "upper-alpha" | "upper-latin" => ListType::UpperAlpha,
            "lower-roman" => ListType::LowerRoman,
            "upper-roman" => ListType::UpperRoman,
            "lower-greek" => ListType::LowerGreek,
            _ => return None,
        })
    }

    /// The `type` attribute of `ol`, `ul` and `li` (its case matters).
    pub fn from_attribute(v: &str) -> Option<ListType> {
        Some(match v.trim() {
            "1" => ListType::Decimal,
            "a" => ListType::LowerAlpha,
            "A" => ListType::UpperAlpha,
            "i" => ListType::LowerRoman,
            "I" => ListType::UpperRoman,
            other => return ListType::parse(&other.to_ascii_lowercase()),
        })
    }
}

/// The width or height an image is asked to have: pixels of the page, or a
/// share (1 is all) of the width of its block or of the height of the page's
/// text.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Extent {
    Px(f32),
    Share(f32),
}

/// The style an element is set in, its lengths in pixels of the page.
#[derive(Debug, Clone, PartialEq)]
pub struct Style {
    // Inherited.
    /// The families asked for, in order, lower case; generic ones included.
    pub family: Vec<String>,
    pub size: f32,
    pub weight: u16,
    pub italic: bool,
    pub small_caps: bool,
    pub align: Align,
    pub indent: f32,
    pub line_height: LineHeight,
    pub letter_spacing: f32,
    pub transform: Transform,
    pub pre: bool,
    /// Lines under and through the text (they reach the text inside).
    pub underline: bool,
    pub strike: bool,
    /// The marker of an item of a list.
    pub list_type: ListType,
    // Not inherited.
    pub display: Display,
    pub raise: Raise,
    /// Top, right, bottom, left.
    pub margin: [f32; 4],
    /// The padding on the right and on the left: with no border or
    /// background drawn, it moves the text in as a margin does.
    pub padding: [f32; 2],
    pub break_before: bool,
    pub break_after: bool,
    /// The size an image is asked to have; `None` is `auto`.
    pub width: Option<Extent>,
    pub height: Option<Extent>,
    pub float: Float,
}

/// What lengths are measured against: the size of the text of a paragraph
/// (`medium`, 16 pixels of CSS) and the width of the text column.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Base {
    pub size: f32,
    pub column: f32,
    pub justify: bool,
}

impl Style {
    /// The style of the root, before any rule.
    pub fn root(base: Base) -> Style {
        Style {
            family: vec!["serif".into()],
            size: base.size,
            weight: 400,
            italic: false,
            small_caps: false,
            align: if base.justify {
                Align::Justify
            } else {
                Align::Start
            },
            indent: 0.0,
            line_height: LineHeight::Factor(1.4),
            letter_spacing: 0.0,
            transform: Transform::None,
            pre: false,
            underline: false,
            strike: false,
            list_type: ListType::Disc,
            display: Display::Inline,
            raise: Raise::Baseline,
            margin: [0.0; 4],
            padding: [0.0; 2],
            break_before: false,
            break_after: false,
            width: None,
            height: None,
            float: Float::None,
        }
    }

    /// What a child of an element in this style starts from: the inherited
    /// properties, the others reset.
    fn inherit(&self) -> Style {
        Style {
            display: Display::Inline,
            raise: Raise::Baseline,
            margin: [0.0; 4],
            padding: [0.0; 2],
            break_before: false,
            break_after: false,
            width: None,
            height: None,
            float: Float::None,
            ..self.clone()
        }
    }
}

/// An element of the tree, for simplecss to match selectors against.
#[derive(Clone, Copy)]
struct Node<'a> {
    tree: &'a Tree,
    i: usize,
}

impl simplecss::Element for Node<'_> {
    fn parent_element(&self) -> Option<Self> {
        self.tree.elements[self.i]
            .parent
            .map(|i| Node { tree: self.tree, i })
    }

    fn prev_sibling_element(&self) -> Option<Self> {
        self.tree.elements[self.i]
            .prev
            .map(|i| Node { tree: self.tree, i })
    }

    fn has_local_name(&self, name: &str) -> bool {
        self.tree.elements[self.i].name.eq_ignore_ascii_case(name)
    }

    fn attribute_matches(&self, local_name: &str, operator: AttributeOperator<'_>) -> bool {
        self.tree
            .attr(self.i, local_name)
            .is_some_and(|v| operator.matches(v))
    }

    fn pseudo_class_matches(&self, class: PseudoClass<'_>) -> bool {
        match class {
            PseudoClass::FirstChild => self.tree.elements[self.i].prev.is_none(),
            PseudoClass::Lang(lang) => {
                let mut at = Some(self.i);
                while let Some(i) = at {
                    if let Some(l) = self.tree.attr(i, "lang") {
                        return l.eq_ignore_ascii_case(lang)
                            || l.to_ascii_lowercase()
                                .starts_with(&format!("{}-", lang.to_ascii_lowercase()));
                    }
                    at = self.tree.elements[i].parent;
                }
                false
            }
            _ => false,
        }
    }
}

/// The style of every element of `tree`, given the texts of the sheets of
/// the book it uses (in order). Past `deadline`, the book's rules are no
/// longer matched: what is left is set by Xylem's own sheet.
pub fn styles(
    tree: &Tree,
    sheets: &[&str],
    base: Base,
    deadline: std::time::Instant,
) -> Vec<Style> {
    let ua = StyleSheet::parse(USER_AGENT);
    let mut book = StyleSheet::new();
    for css in sheets {
        book.parse_more(css);
        if book.rules.len() > MAX_RULES {
            book.rules.truncate(MAX_RULES);
            break;
        }
    }
    let root = Style::root(base);
    let mut out: Vec<Style> = Vec::with_capacity(tree.elements.len());
    let mut late = false;
    for i in 0..tree.elements.len() {
        if i % 1024 == 0 && std::time::Instant::now() >= deadline {
            late = true;
        }
        let parent = tree.elements[i].parent.map_or(&root, |p| &out[p]);
        let mut style = parent.inherit();
        let node = Node { tree, i };
        // The `width` and `height` attributes of an image, in pixels of CSS
        // or a share: below every sheet.
        let name = tree.elements[i].name.as_str();
        if name.eq_ignore_ascii_case("img") || name.eq_ignore_ascii_case("svg") {
            for property in ["width", "height"] {
                if let Some(v) = tree.attr(i, property).map(str::trim) {
                    let v = v.to_ascii_lowercase();
                    let v = if v.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
                        format!("{v}px")
                    } else {
                        v
                    };
                    apply(&mut style, parent, property, &v, base);
                }
            }
        }
        let mut important: Vec<(&str, &str)> = Vec::new();
        let sheets: &[&StyleSheet] = if late { &[&ua] } else { &[&ua, &book] };
        for (n, sheet) in sheets.iter().enumerate() {
            // The `type` of a list or an item: above Xylem's sheet, below
            // the book's.
            if n == 1
                && matches!(name.to_ascii_lowercase().as_str(), "ol" | "ul" | "li")
                && let Some(t) = tree.attr(i, "type").and_then(ListType::from_attribute)
            {
                style.list_type = t;
            }
            // The `align` of a cell, a row, a paragraph or a division.
            if n == 1
                && matches!(
                    name.to_ascii_lowercase().as_str(),
                    "td" | "th" | "tr" | "p" | "div" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6"
                )
                && let Some(a) = tree.attr(i, "align")
            {
                apply(&mut style, parent, "text-align", a, base);
            }
            for rule in &sheet.rules {
                if rule.selector.matches(&node) {
                    for d in &rule.declarations {
                        if d.important {
                            important.push((d.name, d.value));
                        } else {
                            apply(&mut style, parent, d.name, d.value, base);
                        }
                    }
                }
            }
        }
        if let Some(inline) = tree.attr(i, "style") {
            for d in DeclarationTokenizer::from(inline).take(MAX_INLINE) {
                if d.important {
                    important.push((d.name, d.value));
                } else {
                    apply(&mut style, parent, d.name, d.value, base);
                }
            }
        }
        for (name, value) in important {
            apply(&mut style, parent, name, value, base);
        }
        out.push(style);
    }
    out
}

/// A length in pixels of the page: `em` against `em`, `%` against `share`.
/// CSS pixels are scaled so that 16 of them (`medium`) are the size of a
/// paragraph's text.
pub fn length(value: &str, em: f32, share: f32, base: Base) -> Option<f32> {
    let v = value.trim().to_ascii_lowercase();
    if v == "0" {
        return Some(0.0);
    }
    let px = base.size / 16.0;
    let split = number_end(&v);
    let (number, unit) = v.split_at(split);
    let n: f32 = number.parse().ok()?;
    if !n.is_finite() {
        return None;
    }
    let out = match unit.trim() {
        "px" => n * px,
        "pt" => n * px * 4.0 / 3.0,
        "pc" => n * px * 16.0,
        "in" => n * px * 96.0,
        "cm" => n * px * 96.0 / 2.54,
        "mm" => n * px * 96.0 / 25.4,
        "em" => n * em,
        "rem" => n * base.size,
        "ex" | "ch" => n * em * 0.5,
        "%" => n * share / 100.0,
        _ => return None,
    };
    Some(out.clamp(-MAX_LENGTH, MAX_LENGTH))
}

/// Where the number at the start of `v` ends: digits, a point, a sign, and
/// an exponent (`1e3`), which CSS allows.
fn number_end(v: &str) -> usize {
    let b = v.as_bytes();
    let mut i = 0;
    if matches!(b.first(), Some(b'+' | b'-')) {
        i += 1;
    }
    while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'.') {
        i += 1;
    }
    if i > 0 && matches!(b.get(i), Some(b'e' | b'E')) {
        let mut j = i + 1;
        if matches!(b.get(j), Some(b'+' | b'-')) {
            j += 1;
        }
        if b.get(j).is_some_and(u8::is_ascii_digit) {
            while j < b.len() && b[j].is_ascii_digit() {
                j += 1;
            }
            i = j;
        }
    }
    i
}

/// The first value of a list separated by spaces.
fn words(value: &str) -> Vec<&str> {
    value.split_ascii_whitespace().collect()
}

/// One declaration applied to `style`, its parent's being `parent`.
fn apply(style: &mut Style, parent: &Style, name: &str, value: &str, base: Base) {
    let value = value.trim();
    let lower = value.to_ascii_lowercase();
    let v = lower.as_str();
    if v == "inherit" {
        inherit_one(style, parent, name);
        return;
    }
    match name.to_ascii_lowercase().as_str() {
        "display" => {
            style.display = match v {
                "none" => Display::None,
                "inline" | "inline-block" | "contents" => Display::Inline,
                "list-item" => Display::ListItem,
                "block" | "table" | "table-row" | "table-cell" | "flex" | "grid" | "flow-root"
                | "table-caption" | "table-row-group" | "table-header-group"
                | "table-footer-group" => Display::Block,
                _ => style.display,
            }
        }
        "font-family" => {
            let list: Vec<String> = value
                .split(',')
                .map(|f| {
                    f.trim()
                        .trim_matches(['"', '\''])
                        .trim()
                        .to_ascii_lowercase()
                })
                .filter(|f| !f.is_empty())
                .take(16)
                .collect();
            if !list.is_empty() {
                style.family = list;
            }
        }
        "font-size" => {
            let p = parent.size;
            let size = match v {
                "xx-small" => Some(base.size * 0.6),
                "x-small" => Some(base.size * 0.75),
                "small" => Some(base.size * 0.89),
                "medium" => Some(base.size),
                "large" => Some(base.size * 1.2),
                "x-large" => Some(base.size * 1.5),
                "xx-large" => Some(base.size * 2.0),
                "smaller" => Some(p / 1.2),
                "larger" => Some(p * 1.2),
                _ => length(v, p, p, base),
            };
            if let Some(size) = size {
                style.size = size.clamp(MIN_SIZE, MAX_SIZE);
            }
        }
        "font-weight" => {
            style.weight = match v {
                "normal" => 400,
                "bold" => 700,
                "bolder" => (parent.weight + 300).min(900),
                "lighter" => parent.weight.saturating_sub(300).max(100),
                _ => v
                    .parse::<u16>()
                    .ok()
                    .filter(|w| (1..=1000).contains(w))
                    .unwrap_or(style.weight),
            }
        }
        "font-style" => {
            style.italic = match v {
                "italic" | "oblique" => true,
                "normal" => false,
                _ => style.italic,
            }
        }
        "font-variant" | "font-variant-caps" => {
            style.small_caps = match v {
                "small-caps" | "all-small-caps" => true,
                "normal" | "none" => false,
                _ => style.small_caps,
            }
        }
        "text-align" => {
            style.align = match v {
                "left" => Align::Left,
                "right" => Align::Right,
                "center" => Align::Center,
                "justify" => Align::Justify,
                "start" => Align::Start,
                "end" => Align::End,
                _ => style.align,
            }
        }
        "text-indent" => {
            if let Some(n) = length(v, style.size, base.column, base) {
                style.indent = n.clamp(-base.column, base.column);
            }
        }
        "line-height" => {
            style.line_height = match v {
                "normal" => LineHeight::Factor(1.2),
                _ => match v.parse::<f32>() {
                    Ok(f) if f.is_finite() && f > 0.0 => LineHeight::Factor(f.clamp(0.5, 5.0)),
                    _ => match length(v, style.size, style.size, base) {
                        Some(px) if px > 0.0 => LineHeight::Px(px.clamp(1.0, MAX_SIZE * 5.0)),
                        _ => style.line_height,
                    },
                },
            }
        }
        "letter-spacing" => {
            style.letter_spacing = match v {
                "normal" => 0.0,
                _ => length(v, style.size, style.size, base)
                    .map_or(style.letter_spacing, |n| n.clamp(-style.size, style.size)),
            }
        }
        "text-transform" => {
            style.transform = match v {
                "uppercase" => Transform::Upper,
                "lowercase" => Transform::Lower,
                "capitalize" => Transform::Capitalize,
                "none" => Transform::None,
                _ => style.transform,
            }
        }
        "white-space" => style.pre = matches!(v, "pre" | "pre-wrap" | "pre-line" | "break-spaces"),
        "text-decoration" | "text-decoration-line" => {
            if v.contains("none") {
                style.underline = false;
                style.strike = false;
            }
            if v.contains("underline") {
                style.underline = true;
            }
            if v.contains("line-through") {
                style.strike = true;
            }
        }
        "vertical-align" => {
            style.raise = match v {
                "super" | "text-top" | "top" => Raise::Super,
                "sub" | "text-bottom" | "bottom" => Raise::Sub,
                "baseline" | "middle" => Raise::Baseline,
                _ => match length(v, style.size, style.line_px(), base) {
                    Some(n) if n > 0.0 => Raise::Super,
                    Some(n) if n < 0.0 => Raise::Sub,
                    _ => style.raise,
                },
            }
        }
        "margin" => {
            let w = words(v);
            let m = |s: &str, share: f32| length(s, style.size, share, base);
            let (c, size) = (base.column, style.size);
            let _ = size;
            let values: Vec<Option<f32>> = match w.len() {
                1 => vec![m(w[0], c), m(w[0], c), m(w[0], c), m(w[0], c)],
                2 => vec![m(w[0], c), m(w[1], c), m(w[0], c), m(w[1], c)],
                3 => vec![m(w[0], c), m(w[1], c), m(w[2], c), m(w[1], c)],
                4 => vec![m(w[0], c), m(w[1], c), m(w[2], c), m(w[3], c)],
                _ => Vec::new(),
            };
            for (side, value) in values.into_iter().enumerate() {
                if let Some(n) = value {
                    style.margin[side] = margin_clamp(n, base);
                }
            }
        }
        "padding" => {
            let w = words(v);
            let (right, left) = match w.len() {
                1 => (w[0], w[0]),
                2 | 3 => (w[1], w[1]),
                4 => (w[1], w[3]),
                _ => return,
            };
            for (side, value) in [(0, right), (1, left)] {
                if let Some(n) = length(value, style.size, base.column, base) {
                    style.padding[side] = margin_clamp(n, base).max(0.0);
                }
            }
        }
        "padding-right" | "padding-left" => {
            let side = usize::from(name.eq_ignore_ascii_case("padding-left"));
            if let Some(n) = length(v, style.size, base.column, base) {
                style.padding[side] = margin_clamp(n, base).max(0.0);
            }
        }
        "list-style-type" => {
            if let Some(t) = ListType::parse(v) {
                style.list_type = t;
            }
        }
        "list-style" => {
            if let Some(t) = words(v).into_iter().find_map(ListType::parse) {
                style.list_type = t;
            }
        }
        "margin-top" | "margin-right" | "margin-bottom" | "margin-left" => {
            let side = match name.to_ascii_lowercase().as_str() {
                "margin-top" => 0,
                "margin-right" => 1,
                "margin-bottom" => 2,
                _ => 3,
            };
            if let Some(n) = length(v, style.size, base.column, base) {
                style.margin[side] = margin_clamp(n, base);
            }
        }
        "float" => {
            style.float = match v {
                "left" | "inline-start" => Float::Left,
                "right" | "inline-end" => Float::Right,
                "none" => Float::None,
                _ => style.float,
            }
        }
        "width" => {
            if let Some(e) = extent(v, style.size, base) {
                style.width = e;
            }
        }
        "height" => {
            if let Some(e) = extent(v, style.size, base) {
                style.height = e;
            }
        }
        "page-break-before" | "break-before" => {
            style.break_before =
                matches!(v, "always" | "page" | "left" | "right" | "recto" | "verso")
        }
        "page-break-after" | "break-after" => {
            style.break_after =
                matches!(v, "always" | "page" | "left" | "right" | "recto" | "verso")
        }
        _ => {}
    }
}

/// The longest share of a block an image may ask for (ten times its width).
const MAX_SHARE: f32 = 10.0;

/// A width or height: `Some(None)` for `auto`, `None` when not understood.
fn extent(v: &str, em: f32, base: Base) -> Option<Option<Extent>> {
    if v == "auto" {
        return Some(None);
    }
    if let Some(n) = v.strip_suffix('%') {
        let n: f32 = n.trim().parse().ok().filter(|n: &f32| n.is_finite())?;
        return Some(Some(Extent::Share((n / 100.0).clamp(0.0, MAX_SHARE))));
    }
    let px = length(v, em, 0.0, base)?;
    Some(Some(Extent::Px(px.max(0.0))))
}

/// Margins: a book may set them in thousands of pixels; none is wider than
/// the column, or taller than a few lines of text.
fn margin_clamp(n: f32, base: Base) -> f32 {
    n.clamp(-base.column / 2.0, base.column / 2.0)
        .min(base.size * 20.0)
}

/// `inherit`: the property as the parent has it.
fn inherit_one(style: &mut Style, parent: &Style, name: &str) {
    match name.to_ascii_lowercase().as_str() {
        "font-family" => style.family = parent.family.clone(),
        "font-size" => style.size = parent.size,
        "font-weight" => style.weight = parent.weight,
        "font-style" => style.italic = parent.italic,
        "text-align" => style.align = parent.align,
        "text-indent" => style.indent = parent.indent,
        "line-height" => style.line_height = parent.line_height,
        "margin-top" => style.margin[0] = parent.margin[0],
        "margin-right" => style.margin[1] = parent.margin[1],
        "margin-bottom" => style.margin[2] = parent.margin[2],
        "margin-left" => style.margin[3] = parent.margin[3],
        "list-style-type" | "list-style" => style.list_type = parent.list_type,
        _ => {}
    }
}

impl Style {
    /// The height of a line, in pixels.
    pub fn line_px(&self) -> f32 {
        match self.line_height {
            LineHeight::Factor(f) => f * self.size,
            LineHeight::Px(px) => px,
        }
    }
}

/// A font a sheet declares (`@font-face`): its family, as the sheet names it
/// (lower case), the addresses of its files, and the face it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontFace {
    pub family: String,
    pub sources: Vec<String>,
    pub weight: u16,
    pub italic: bool,
}

/// The most faces read from one sheet.
pub const MAX_FACES: usize = 64;

/// The `@font-face` rules of a sheet (simplecss passes over at-rules).
pub fn font_faces(css: &str) -> Vec<FontFace> {
    let mut out = Vec::new();
    let lower = css.to_ascii_lowercase();
    let mut from = 0;
    while let Some(at) = lower[from..].find("@font-face") {
        let start = from + at;
        let Some(open) = css[start..].find('{').map(|o| start + o + 1) else {
            break;
        };
        let Some(close) = css[open..].find('}').map(|c| open + c) else {
            break;
        };
        from = close + 1;
        let mut face = FontFace {
            family: String::new(),
            sources: Vec::new(),
            weight: 400,
            italic: false,
        };
        for d in DeclarationTokenizer::from(&css[open..close]).take(32) {
            let v = d.value.trim();
            match d.name.to_ascii_lowercase().as_str() {
                "font-family" => {
                    face.family = v.trim_matches(['"', '\'']).trim().to_ascii_lowercase();
                }
                "src" => face.sources = urls(v),
                "font-weight" => {
                    face.weight = match v.to_ascii_lowercase().as_str() {
                        "bold" => 700,
                        "normal" => 400,
                        w => w
                            .parse()
                            .ok()
                            .filter(|w| (1..=1000).contains(w))
                            .unwrap_or(400),
                    }
                }
                "font-style" => {
                    face.italic = matches!(v.to_ascii_lowercase().as_str(), "italic" | "oblique")
                }
                _ => {}
            }
        }
        if !face.family.is_empty() && !face.sources.is_empty() {
            out.push(face);
            if out.len() >= MAX_FACES {
                break;
            }
        }
    }
    out
}

/// The addresses in the `url(...)` of a value, in order.
pub fn urls(value: &str) -> Vec<String> {
    let mut out = Vec::new();
    let lower = value.to_ascii_lowercase();
    let mut from = 0;
    while let Some(at) = lower[from..].find("url(") {
        let start = from + at + 4;
        let Some(end) = value[start..].find(')').map(|e| start + e) else {
            break;
        };
        let url = value[start..end].trim().trim_matches(['"', '\'']).trim();
        if !url.is_empty() && out.len() < 8 {
            out.push(url.to_string());
        }
        from = end + 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::tree;
    use super::*;
    use std::time::{Duration, Instant};

    const BASE: Base = Base {
        size: 20.0,
        column: 500.0,
        justify: true,
    };

    fn later() -> Instant {
        Instant::now() + Duration::from_secs(5)
    }

    fn styled(body: &str, sheet: &str) -> (Tree, Vec<Style>) {
        let t = tree::read(&format!("<html><body>{body}</body></html>"), later()).unwrap();
        let s = styles(&t, &[sheet], BASE, later());
        (t, s)
    }

    fn by_name<'a>(t: &Tree, s: &'a [Style], name: &str) -> Vec<&'a Style> {
        t.elements
            .iter()
            .enumerate()
            .filter(|(_, e)| e.name == name)
            .map(|(i, _)| &s[i])
            .collect()
    }

    #[test]
    fn xylems_own_sheet_sets_html_as_a_book() {
        let (t, s) = styled("<h1>T</h1><p>a</p><p>b <em>c</em> <b>d</b></p>", "");
        let h1 = by_name(&t, &s, "h1")[0];
        assert_eq!(h1.display, Display::Block);
        assert_eq!(h1.size, 36.0);
        assert_eq!(h1.weight, 700);
        let p = by_name(&t, &s, "p");
        assert_eq!((p[0].indent, p[1].indent), (0.0, 30.0), "p + p indented");
        assert_eq!(p[0].align, Align::Justify);
        assert!(by_name(&t, &s, "em")[0].italic);
        assert_eq!(by_name(&t, &s, "b")[0].weight, 700);
        assert_eq!(by_name(&t, &s, "head").len(), 0);
    }

    #[test]
    fn the_books_sheet_wins_by_specificity_order_and_importance() {
        let (t, s) = styled(
            "<p class=\"epigraph\" id=\"e\">a</p><p class=\"x\">b</p><p style=\"text-align: center\">c</p>",
            "p { text-align: left; font-size: 12pt } .epigraph { text-align: right; font-style: italic }
             #e { margin-left: 10% } p.x { text-indent: 0 } .x { text-indent: 2em }
             p { font-family: \"Georgia\", serif } p.x { font-weight: 300 !important } p { font-weight: bold }",
        );
        let p = by_name(&t, &s, "p");
        assert_eq!(p[0].align, Align::Right);
        assert!(p[0].italic);
        assert_eq!(p[0].margin[3], 50.0);
        // 12pt is 16 CSS pixels: the size of a paragraph.
        assert_eq!(p[0].size, 20.0);
        // `p.x` is more specific than `.x`, whatever comes later.
        assert_eq!(p[1].indent, 0.0);
        assert_eq!(p[1].weight, 300, "!important wins");
        assert_eq!(p[2].align, Align::Center, "the element's own style");
        assert_eq!(p[0].family, ["georgia", "serif"]);
    }

    #[test]
    fn lengths_and_inheritance() {
        assert_eq!(length("16px", 20.0, 100.0, BASE), Some(20.0));
        assert_eq!(length("1.5em", 20.0, 100.0, BASE), Some(30.0));
        assert_eq!(length("50%", 20.0, 300.0, BASE), Some(150.0));
        assert_eq!(length("2rem", 10.0, 0.0, BASE), Some(40.0));
        assert_eq!(length("0", 20.0, 0.0, BASE), Some(0.0));
        assert_eq!(length("nonsense", 20.0, 0.0, BASE), None);
        assert_eq!(length("1e30px", 20.0, 0.0, BASE), Some(MAX_LENGTH));
        let (t, s) = styled(
            "<div class=\"big\"><p>a <span>b</span></p></div>",
            ".big { font-size: 1.5em; line-height: 2 } span { font-size: 50% } p { font-size: 1e9px }",
        );
        let p = by_name(&t, &s, "p")[0];
        assert_eq!(p.size, MAX_SIZE, "a hostile size is clamped");
        assert_eq!(p.line_height, LineHeight::Factor(2.0), "inherited");
        assert_eq!(by_name(&t, &s, "span")[0].size, MAX_SIZE / 2.0);
    }

    #[test]
    fn hidden_breaks_and_font_faces() {
        let (t, s) = styled(
            "<div class=\"note\">x</div><h2>T</h2>",
            ".note { display: none } h2 { page-break-before: always; text-transform: uppercase }",
        );
        assert_eq!(by_name(&t, &s, "div")[0].display, Display::None);
        let h2 = by_name(&t, &s, "h2")[0];
        assert!(h2.break_before);
        assert_eq!(h2.transform, Transform::Upper);
        let faces = font_faces(
            "@font-face { font-family: \"Body Text\"; src: url(../fonts/a.otf) format(\"opentype\"); font-weight: bold }
             p { color: red }
             @FONT-FACE { font-family: Other; font-style: italic; src: url('b.ttf'), url(\"c.woff\") }
             @font-face { src: url(d.ttf) }",
        );
        assert_eq!(
            faces,
            [
                FontFace {
                    family: "body text".into(),
                    sources: vec!["../fonts/a.otf".into()],
                    weight: 700,
                    italic: false
                },
                FontFace {
                    family: "other".into(),
                    sources: vec!["b.ttf".into(), "c.woff".into()],
                    weight: 400,
                    italic: true
                }
            ]
        );
    }
}
