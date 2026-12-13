//! Font loading: metrics, glyph lookup and the raw bytes PDF needs.

use std::cell::RefCell;
use std::fs;
use std::path::Path;

use ttf_parser::{Face, GlyphId};

use crate::error::{io, Error, Result};

/// A TrueType font loaded once and reused for shaping and PDF embedding.
pub struct Font {
    bytes: Vec<u8>,
    units_per_em: f32,
    ascender: f32,
    descender: f32,
    name: String,
    advances: RefCell<Vec<Option<u16>>>,
}

impl Font {
    /// Load a font from disk.
    ///
    /// # Errors
    ///
    /// Returns an error when the file cannot be read or is not a TrueType font.
    pub fn load(path: &Path) -> Result<Self> {
        let bytes = fs::read(path).map_err(|err| io(path, err))?;
        let face = Face::parse(&bytes, 0).map_err(|err| Error::Font(err.to_string()))?;
        let name = face
            .names()
            .into_iter()
            .find(|entry| entry.name_id == ttf_parser::name_id::POST_SCRIPT_NAME)
            .and_then(|entry| entry.to_string())
            .unwrap_or_else(|| "RTLFont".to_string());
        let units_per_em = f32::from(face.units_per_em());
        let ascender = f32::from(face.ascender());
        let descender = f32::from(face.descender());
        Ok(Self {
            bytes,
            units_per_em,
            ascender,
            descender,
            name,
            advances: RefCell::new(Vec::new()),
        })
    }

    /// PostScript name used in the PDF font dictionary.
    pub fn postscript_name(&self) -> &str {
        &self.name
    }

    /// Raw font file bytes for embedding.
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Font units per em.
    pub fn units_per_em(&self) -> f32 {
        self.units_per_em
    }

    /// Ascender in font units.
    pub fn ascender(&self) -> f32 {
        self.ascender
    }

    /// Descender in font units (negative).
    pub fn descender(&self) -> f32 {
        self.descender
    }

    /// Advance width of a glyph in font units, cached.
    pub fn advance(&self, glyph: u16) -> f32 {
        let index = usize::from(glyph);
        {
            let mut advances = self.advances.borrow_mut();
            if index >= advances.len() {
                advances.resize(index + 1, None);
            }
            if let Some(advance) = advances[index] {
                return f32::from(advance);
            }
        }
        let Ok(face) = Face::parse(&self.bytes, 0) else {
            return 0.0;
        };
        let advance = face.glyph_hor_advance(GlyphId(glyph)).unwrap_or_default();
        self.advances.borrow_mut()[index] = Some(advance);
        f32::from(advance)
    }

    /// Advance width of a glyph in text space units.
    pub fn advance_scaled(&self, glyph: u16, size: f32) -> f32 {
        self.advance(glyph) / self.units_per_em * size
    }

    /// Whether this font has a glyph for `ch`.
    pub fn covers(&self, ch: char) -> bool {
        match Face::parse(&self.bytes, 0) {
            Ok(face) => face.glyph_index(ch).is_some(),
            Err(_) => false,
        }
    }

    /// Convert a value in font units into text space units.
    pub fn units_to_text_space(&self, units: f32, size: f32) -> f32 {
        if self.units_per_em <= 0.0 {
            return 0.0;
        }
        units / self.units_per_em * size
    }

    /// Number of glyphs the font defines.
    pub fn glyph_count(&self) -> u16 {
        Face::parse(&self.bytes, 0)
            .map(|face| face.number_of_glyphs())
            .unwrap_or_default()
    }
}
