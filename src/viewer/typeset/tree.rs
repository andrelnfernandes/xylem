//! The XHTML of a chapter as a tree of elements and texts, for the CSS of the
//! book to be matched against: a selector looks at an element's parents and
//! its sibling before it. Read by the reader of the other ebooks (no DTD, a
//! limit on its nesting and on its time), with a ceiling on its elements and
//! its text.

use std::time::Instant;

use crate::viewer::package::{Ev, Xml, attr};

/// The most elements of a chapter, and the most bytes of its text.
pub const MAX_ELEMENTS: usize = 200_000;
pub const MAX_TEXT: usize = 8 << 20;
/// The most style sheets a chapter names, and the most bytes of its own
/// `<style>` elements.
pub const MAX_SHEETS: usize = 64;
pub const MAX_INLINE_CSS: usize = 1 << 20;

/// An element: its name (lower case, without a prefix), its attributes, and
/// where it stands.
#[derive(Debug, Clone)]
pub struct Element {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub parent: Option<usize>,
    /// The element just before it under the same parent.
    pub prev: Option<usize>,
    pub children: Vec<Child>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Child {
    Element(usize),
    Text(String),
}

/// A style sheet the chapter uses, in the order it names them.
#[derive(Debug, Clone, PartialEq)]
pub enum Sheet {
    /// `<link rel="stylesheet" href="...">`: the address, as written.
    Link(String),
    /// The text of a `<style>` element.
    Inline(String),
}

/// A chapter's elements (the first is the root) and its style sheets.
#[derive(Debug, Clone, Default)]
pub struct Tree {
    pub elements: Vec<Element>,
    pub sheets: Vec<Sheet>,
    /// The ceilings cut the chapter short.
    pub cut: bool,
}

impl Tree {
    /// An attribute of element `i`, by its local name.
    pub fn attr(&self, i: usize, name: &str) -> Option<&str> {
        attr(&self.elements[i].attrs, name)
    }
}

/// The tree of a chapter, or why its XHTML cannot be read.
pub fn read(xhtml: &str, deadline: Instant) -> Result<Tree, String> {
    let mut xml = Xml::html(xhtml, deadline);
    let mut tree = Tree::default();
    // The elements open, the innermost last.
    let mut open: Vec<usize> = Vec::new();
    let mut text = 0usize;
    let mut inline_css = 0usize;
    // Inside a `<style>`, its text so far.
    let mut style: Option<String> = None;
    while let Some(ev) = xml.next()? {
        match ev {
            Ev::Start(name, attrs) | Ev::Empty(name, attrs)
                if tree.elements.len() >= MAX_ELEMENTS =>
            {
                let _ = (name, attrs);
                tree.cut = true;
                break;
            }
            Ev::Start(name, attrs) => {
                let name = name.to_ascii_lowercase();
                if name == "style" {
                    style = Some(String::new());
                }
                let i = add(&mut tree, &open, name, attrs);
                open.push(i);
            }
            Ev::Empty(name, attrs) => {
                let name = name.to_ascii_lowercase();
                let i = add(&mut tree, &open, name, attrs);
                if tree.elements[i].name == "link" {
                    let stylesheet = tree.attr(i, "rel").is_some_and(|r| {
                        r.split_ascii_whitespace()
                            .any(|w| w.eq_ignore_ascii_case("stylesheet"))
                    });
                    if stylesheet
                        && tree.sheets.len() < MAX_SHEETS
                        && let Some(href) = tree.attr(i, "href")
                    {
                        let href = href.to_string();
                        tree.sheets.push(Sheet::Link(href));
                    }
                }
            }
            Ev::End(name) => {
                let name = name.to_ascii_lowercase();
                if name == "style"
                    && let Some(css) = style.take()
                    && tree.sheets.len() < MAX_SHEETS
                {
                    tree.sheets.push(Sheet::Inline(css));
                }
                // Up to the element it closes; one never opened is passed over.
                if let Some(at) = open.iter().rposition(|&i| tree.elements[i].name == name) {
                    open.truncate(at);
                }
            }
            Ev::Text(t) => {
                if let Some(css) = &mut style {
                    if inline_css + t.len() <= MAX_INLINE_CSS {
                        inline_css += t.len();
                        css.push_str(&t);
                    }
                    continue;
                }
                if text + t.len() > MAX_TEXT {
                    tree.cut = true;
                    break;
                }
                text += t.len();
                if let Some(&parent) = open.last() {
                    tree.elements[parent].children.push(Child::Text(t));
                }
            }
        }
    }
    Ok(tree)
}

/// A new element under the innermost one open.
fn add(tree: &mut Tree, open: &[usize], name: String, attrs: Vec<(String, String)>) -> usize {
    let i = tree.elements.len();
    let parent = open.last().copied();
    let prev = parent.and_then(|p| {
        tree.elements[p]
            .children
            .iter()
            .rev()
            .find_map(|c| match c {
                Child::Element(e) => Some(*e),
                Child::Text(_) => None,
            })
    });
    tree.elements.push(Element {
        name,
        attrs,
        parent,
        prev,
        children: Vec::new(),
    });
    if let Some(p) = parent {
        tree.elements[p].children.push(Child::Element(i));
    }
    i
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn later() -> Instant {
        Instant::now() + Duration::from_secs(5)
    }

    #[test]
    fn a_chapter_reads_into_elements_texts_and_sheets() {
        let xhtml = "<html><head><link rel=\"stylesheet\" href=\"../css/a.css\"/>\
                     <style>p { color: red }</style></head>\
                     <body><h1 class=\"t\">Title</h1><p>One <em>two</em></p><p>Three</p></body></html>";
        let t = read(xhtml, later()).unwrap();
        assert_eq!(
            t.sheets,
            [
                Sheet::Link("../css/a.css".into()),
                Sheet::Inline("p { color: red }".into())
            ]
        );
        let names: Vec<&str> = t.elements.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "html", "head", "link", "style", "body", "h1", "p", "em", "p"
            ]
        );
        let (h1, p1, p2) = (5, 6, 8);
        assert_eq!(t.elements[p1].prev, Some(h1));
        assert_eq!(t.elements[p2].prev, Some(p1));
        assert_eq!(t.elements[h1].prev, None);
        assert_eq!(t.elements[7].parent, Some(p1));
        assert_eq!(t.attr(h1, "class"), Some("t"));
        assert_eq!(
            t.elements[p1].children,
            [Child::Text("One ".into()), Child::Element(7)]
        );
        // The text of a <style> is not text of the chapter.
        assert!(t.elements[3].children.is_empty());
    }

    #[test]
    fn a_chapter_keeps_to_its_ceilings() {
        let many = "<i>x</i>".repeat(MAX_ELEMENTS + 10);
        let t = read(&format!("<html><body>{many}</body></html>"), later()).unwrap();
        assert!(t.cut);
        assert!(t.elements.len() <= MAX_ELEMENTS);
        let sheets = "<link rel=\"stylesheet\" href=\"a.css\"/>".repeat(MAX_SHEETS + 5);
        let t = read(&format!("<html><head>{sheets}</head></html>"), later()).unwrap();
        assert_eq!(t.sheets.len(), MAX_SHEETS);
    }
}
