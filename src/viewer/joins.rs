//! The paragraphs a conversion cut (docs/plans/viewer-ebook-graphic.md, "Os
//! parágrafos cortados"): an EPUB made from a PDF often has a paragraph for
//! each piece of text between the page breaks of the original, cut in the
//! middle of a sentence. Both the book to read and its pages join them by
//! this rule, so that they show the same book and keep the same places.

/// The fewest characters of a paragraph that may go on in the next: a verse
/// often ends with no stop and the next begins in small letters, but it is
/// short; a paragraph cut by the page of a PDF is long.
pub const MIN_CHARS: usize = 150;

/// What closes after the stop of a sentence (`."`, `.)`).
const CLOSERS: &[char] = &[
    '"', '\'', '\u{201d}', '\u{2019}', '\u{bb}', '\u{203a}', ')', ']', '}',
];

/// Whether a paragraph `chars` characters long whose text ends with `end`,
/// and the next one, of the same style, whose text starts with `start`, are
/// one paragraph cut in two: the first is long and does not end a sentence
/// (`.` `!` `?` `:` `…`, a closing quote or bracket after them allowed), and
/// the second starts with a small letter.
pub fn cut(end: &str, chars: usize, start: &str) -> bool {
    if chars < MIN_CHARS {
        return false;
    }
    let end = end.trim_end().trim_end_matches(CLOSERS);
    let Some(last) = end.chars().last() else {
        return false;
    };
    if matches!(last, '.' | '!' | '?' | ':' | '\u{2026}') {
        return false;
    }
    start
        .trim_start()
        .chars()
        .next()
        .is_some_and(char::is_lowercase)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn long(end: &str) -> String {
        format!("{}{end}", "word ".repeat(40))
    }

    #[test]
    fn a_long_paragraph_cut_in_a_sentence_goes_on_in_the_next() {
        let first = long("afirmara ter viajado até");
        assert!(cut(
            &first,
            first.chars().count(),
            "o Purgatório (Inferno XXVI)"
        ));
        // A stop ends it, a closing quote or bracket after the stop too.
        for end in [
            "até.",
            "até!",
            "até?",
            "até:",
            "até…",
            "até.\u{201d}",
            "até.)",
            "até.\"  ",
        ] {
            let first = long(end);
            assert!(!cut(&first, first.chars().count(), "o resto"), "{end}");
        }
        // A bracket that closes with no stop before it does not end it.
        let first = long("(século XIX)");
        assert!(cut(&first, first.chars().count(), "e depois"));
        // The next starts with a capital, a number or a mark: not cut.
        for start in ["O resto", "12 de maio", "— disse", "«Sim»", ""] {
            assert!(!cut(&first, first.chars().count(), start), "{start}");
        }
    }

    #[test]
    fn a_verse_is_too_short_to_go_on() {
        let verse = "Nel mezzo del cammin di nostra vita";
        assert!(!cut(
            verse,
            verse.chars().count(),
            "mi ritrovai per una selva oscura"
        ));
        assert!(!cut("", 0, "e"));
    }
}
