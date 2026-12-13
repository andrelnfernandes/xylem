//! The fonts of a book that brings none of its own (decision 2 of
//! docs/plans/viewer-ebook-graphic.md): Noto Serif, in its four styles,
//! embedded in Xylem (OFL; `assets/fonts/OFL.txt`). No font of the system is
//! ever read: the book looks the same on any machine, a server reached by
//! SSH too.

use std::sync::Arc;

use parley::fontique::{Blob, Collection, CollectionOptions, GenericFamily, SourceCache};
use parley::{FontContext, LayoutContext};

/// The family the reader's text is set in.
pub const SERIF: &str = "Noto Serif";

const NOTO_SERIF: [&[u8]; 4] = [
    include_bytes!("../../../assets/fonts/NotoSerif-Regular.ttf"),
    include_bytes!("../../../assets/fonts/NotoSerif-Italic.ttf"),
    include_bytes!("../../../assets/fonts/NotoSerif-Bold.ttf"),
    include_bytes!("../../../assets/fonts/NotoSerif-BoldItalic.ttf"),
];

/// The fonts and the scratch space of the layout, made once for a book.
pub struct Fonts {
    pub fonts: FontContext,
    pub layout: LayoutContext<()>,
}

impl Fonts {
    /// Xylem's own fonts, and no others: every generic family (`serif`,
    /// `sans-serif`, `monospace`...) and every fallback is Noto Serif for now.
    pub fn new() -> Self {
        let mut collection = Collection::new(CollectionOptions {
            shared: false,
            system_fonts: false,
        });
        let mut families = Vec::new();
        for data in NOTO_SERIF {
            let blob = Blob::new(Arc::new(data));
            for (family, _) in collection.register_fonts(blob, None) {
                if !families.contains(&family) {
                    families.push(family);
                }
            }
        }
        for generic in [
            GenericFamily::Serif,
            GenericFamily::SansSerif,
            GenericFamily::Monospace,
            GenericFamily::SystemUi,
            GenericFamily::UiSerif,
        ] {
            collection.set_generic_families(generic, families.iter().copied());
        }
        Fonts {
            fonts: FontContext {
                collection,
                source_cache: SourceCache::default(),
            },
            layout: LayoutContext::new(),
        }
    }
}

impl Default for Fonts {
    fn default() -> Self {
        Self::new()
    }
}
