//! The paragraphs a conversion cut (docs/plans/viewer-ebook-graphic.md, "Os
//! parágrafos cortados"): an EPUB made from a PDF often has a paragraph for
//! each piece of text between the page breaks of the original, cut in the
//! middle of a sentence. Both the book to read and its pages join them by
//! this rule, so that they show the same book and keep the same places.

/// The fewest characters of two paragraphs that may be one: a verse often
/// ends with no stop and the next begins in small letters, but two verses
/// are short; a paragraph cut by the page of a PDF is long, though either
/// of its pieces may be short (it began at the foot of the page, or ended
/// at the top of the next).
pub const MIN_CHARS: usize = 150;

/// What closes after the stop of a sentence (`."`, `.)`).
const CLOSERS: &[char] = &[
    '"', '\'', '\u{201d}', '\u{2019}', '\u{bb}', '\u{203a}', ')', ']', '}',
];

/// Whether a paragraph whose text ends with `end`, `first` characters long,
/// and the next one, of the same style, whose text starts with `start`,
/// `second` characters long, are one paragraph cut in two: see [`goes_on`],
/// and the two have [`MIN_CHARS`] together.
pub fn cut(end: &str, first: usize, start: &str, second: usize) -> bool {
    first + second >= MIN_CHARS && goes_on(end, start)
}

/// Whether a paragraph whose text ends with `end` may go on in the next,
/// whose text starts with `start`: the first does not end a sentence (`.`
/// `!` `?` `:` `…`, a closing quote or bracket after them allowed), and the
/// second starts with a small letter.
pub fn goes_on(end: &str, start: &str) -> bool {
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

    /// `cut` with the lengths of the texts given.
    fn joins(first: &str, second: &str) -> bool {
        cut(first, first.chars().count(), second, second.chars().count())
    }

    #[test]
    fn a_long_paragraph_cut_in_a_sentence_goes_on_in_the_next() {
        let first = long("afirmara ter viajado até");
        assert!(joins(&first, "o Purgatório (Inferno XXVI)"));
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
            assert!(!joins(&long(end), "o resto"), "{end}");
        }
        // A bracket that closes with no stop before it does not end it.
        let first = long("(século XIX)");
        assert!(joins(&first, "e depois"));
        // The next starts with a capital, a number or a mark: not cut.
        for start in ["O resto", "12 de maio", "— disse", "«Sim»", ""] {
            assert!(!joins(&first, start), "{start}");
        }
    }

    #[test]
    fn two_verses_are_too_short_to_be_one() {
        let verse = "Nel mezzo del cammin di nostra vita";
        assert!(!joins(verse, "mi ritrovai per una selva oscura"));
        assert!(!joins("", "e"));
    }

    #[test]
    fn a_short_piece_goes_on_in_a_long_one() {
        // The paragraph began at the foot of the page of the PDF.
        let first = "Apesar de ter dado nome aos personagens e lugares, é preciso";
        let second = long("conhecê-los para que seja possível entender o que fazem.");
        assert!(joins(first, &second));
        // Or it ended at the top of the next.
        assert!(joins(
            &long("e as almas sofrem cumprindo penas"),
            "que tem como objetivo."
        ));
    }
}
