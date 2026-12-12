//! Two pages side by side (docs/plans/viewer-comics.md, stage 6): which
//! pages go together, as in print, and the sizes of the pages that tell it.
//!
//! The first page, the cover, is alone; then the pages go two by two, the
//! even one on the left. A page wider than it is high (a double page) is
//! alone, and the next one starts a pair again. A page whose size is not
//! known yet counts as narrow.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

/// The pages shown together: the one on the left (or the only one) and the
/// one on the right.
pub type Spread = (usize, Option<usize>);

/// The spreads of `len` pages, in order; `wide` says which are double pages,
/// and `cover_alone` whether the first page is alone (a PDF may pair them
/// from the first).
pub fn spreads(len: usize, cover_alone: bool, wide: impl Fn(usize) -> bool) -> Vec<Spread> {
    let mut all = Vec::new();
    let mut i = 0;
    while i < len {
        let alone = (i == 0 && cover_alone) || wide(i) || i + 1 >= len || wide(i + 1);
        if alone {
            all.push((i, None));
            i += 1;
        } else {
            all.push((i, Some(i + 1)));
            i += 2;
        }
    }
    all
}

/// The spread that holds page `index` (the last one past the end).
pub fn spread_of(
    index: usize,
    len: usize,
    cover_alone: bool,
    wide: impl Fn(usize) -> bool,
) -> Spread {
    let all = spreads(len, cover_alone, wide);
    all.iter()
        .copied()
        .find(|&(left, right)| left == index || right == Some(index))
        .or_else(|| all.last().copied())
        .unwrap_or((0, None))
}

/// Whether a page of `size` is a double page.
pub fn is_wide(size: Option<(u32, u32)>) -> bool {
    size.is_some_and(|(w, h)| w > h)
}

/// The bytes read of the start of a page to learn its size: enough for the
/// header of a JPEG after its EXIF, as for the pictures of a book.
pub const HEAD: u64 = 64 * 1024;

#[derive(Default)]
struct Known {
    /// Changes each time a size does.
    version: u64,
    by_path: HashMap<PathBuf, (u32, u32)>,
    /// Sizes of pages decoded: what a header said no longer counts.
    decoded: HashSet<PathBuf>,
}

/// The sizes of the pages of a comic, by their path in the archive, as the
/// threads that read it learn them: from the headers, read ahead of the
/// pages, and from each page decoded, which counts more (a header may lie).
#[derive(Clone, Default)]
pub struct Sizes(Arc<Mutex<Known>>);

impl Sizes {
    fn lock(&self) -> MutexGuard<'_, Known> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The size the header of a page says.
    pub fn header_says(&self, path: &Path, size: (u32, u32)) {
        let mut known = self.lock();
        if !known.decoded.contains(path) && known.by_path.get(path) != Some(&size) {
            known.by_path.insert(path.to_path_buf(), size);
            known.version += 1;
        }
    }

    /// The size of a page decoded.
    pub fn page_decoded(&self, path: &Path, size: (u32, u32)) {
        let mut known = self.lock();
        known.decoded.insert(path.to_path_buf());
        if known.by_path.get(path) != Some(&size) {
            known.by_path.insert(path.to_path_buf(), size);
            known.version += 1;
        }
    }

    pub fn version(&self) -> u64 {
        self.lock().version
    }

    /// The sizes of `paths`, in their order.
    pub fn of<'a>(&self, paths: impl Iterator<Item = &'a Path>) -> Vec<Option<(u32, u32)>> {
        let known = self.lock();
        paths.map(|p| known.by_path.get(p).copied()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn of(len: usize, wide: &[usize]) -> Vec<Spread> {
        spreads(len, true, |i| wide.contains(&i))
    }

    #[test]
    fn the_cover_is_alone_and_then_the_pages_go_even_on_the_left() {
        assert_eq!(of(0, &[]), vec![]);
        assert_eq!(of(1, &[]), vec![(0, None)]);
        assert_eq!(of(2, &[]), vec![(0, None), (1, None)]);
        assert_eq!(of(3, &[]), vec![(0, None), (1, Some(2))]);
        // The last page alone, on the left.
        assert_eq!(of(4, &[]), vec![(0, None), (1, Some(2)), (3, None)]);
        assert_eq!(of(5, &[]), vec![(0, None), (1, Some(2)), (3, Some(4))]);
    }

    #[test]
    fn a_pdf_may_pair_the_pages_from_the_first() {
        let from_first = |len| spreads(len, false, |_| false);
        assert_eq!(from_first(1), vec![(0, None)]);
        assert_eq!(from_first(4), vec![(0, Some(1)), (2, Some(3))]);
        assert_eq!(from_first(5), vec![(0, Some(1)), (2, Some(3)), (4, None)]);
        // A double page is alone still.
        assert_eq!(
            spreads(4, false, |i| i == 1),
            vec![(0, None), (1, None), (2, Some(3))]
        );
    }

    #[test]
    fn a_double_page_is_alone_and_the_next_starts_a_pair() {
        // Page 3 (index 2) is a double page: page 2 is left alone before it.
        assert_eq!(
            of(6, &[2]),
            vec![(0, None), (1, None), (2, None), (3, Some(4)), (5, None)]
        );
        assert_eq!(of(4, &[1]), vec![(0, None), (1, None), (2, Some(3))]);
        assert_eq!(of(3, &[0]), vec![(0, None), (1, Some(2))]);
    }

    #[test]
    fn the_spread_of_a_page_is_the_one_that_holds_it() {
        let wide = |_| false;
        assert_eq!(spread_of(0, 5, true, wide), (0, None));
        assert_eq!(spread_of(1, 5, true, wide), (1, Some(2)));
        assert_eq!(spread_of(2, 5, true, wide), (1, Some(2)));
        assert_eq!(spread_of(4, 5, true, wide), (3, Some(4)));
        assert_eq!(spread_of(9, 5, true, wide), (3, Some(4)));
        assert_eq!(spread_of(0, 0, true, wide), (0, None));
    }

    #[test]
    fn a_size_decoded_counts_more_than_a_header() {
        let sizes = Sizes::default();
        let (a, b) = (Path::new("a.jpg"), Path::new("b.jpg"));
        sizes.header_says(a, (10, 5));
        let v = sizes.version();
        sizes.header_says(a, (10, 5));
        assert_eq!(sizes.version(), v, "the same size changes nothing");
        sizes.page_decoded(a, (5, 10));
        sizes.header_says(a, (10, 5));
        assert_eq!(sizes.of([a, b].into_iter()), vec![Some((5, 10)), None]);
        assert!(!is_wide(Some((5, 10))) && is_wide(Some((10, 5))) && !is_wide(None));
    }

    proptest! {
        /// Each page is in exactly one spread, in order, and no double page
        /// is beside another.
        #[test]
        fn every_page_is_in_one_spread(len in 0usize..40, wide in prop::collection::vec(any::<bool>(), 40)) {
            let is = |i: usize| wide[i];
            let all = spreads(len, true, is);
            let pages: Vec<usize> = all
                .iter()
                .flat_map(|&(l, r)| std::iter::once(l).chain(r))
                .collect();
            prop_assert_eq!(pages, (0..len).collect::<Vec<_>>());
            for &(l, r) in &all {
                if let Some(r) = r {
                    prop_assert!(l > 0 && r == l + 1 && !is(l) && !is(r));
                }
            }
            for i in 0..len {
                let (l, r) = spread_of(i, len, true, is);
                prop_assert!(l == i || r == Some(i));
            }
        }
    }
}
