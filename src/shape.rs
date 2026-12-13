//! Shaping and bidirectional reordering.

use rustybuzz::{Direction, UnicodeBuffer};
use unicode_bidi::BidiInfo;

use crate::error::{Error, Result};
use crate::font::Font;

/// One shaped glyph, positioned by its advance.
#[derive(Debug, Clone)]
pub struct Glyph {
    /// Glyph id in the font.
    pub id: u16,
    /// Advance the font gives this glyph, in text space units.
    pub advance: f32,
    /// Advance shaping asked for, in text space units (kerning included).
    pub shaped_advance: f32,
    /// The characters this glyph stands for, used for text extraction.
    pub cluster_text: String,
}

/// A shaped run of text in visual order.
#[derive(Debug, Clone, Default)]
pub struct ShapedRun {
    /// Glyphs in visual order.
    pub glyphs: Vec<Glyph>,
    /// Total advance in text space units.
    pub width: f32,
    /// Whether the run is right-to-left.
    pub rtl: bool,
    /// Index of the font this run was shaped with.
    pub font_index: usize,
}

impl ShapedRun {
    /// Empty run.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.glyphs.is_empty()
    }
}

/// Shape one line of text into visual runs.
///
/// # Errors
///
/// Returns an error when the font cannot be loaded for shaping.
///
/// Bidirectional levels come from the Unicode algorithm, shaping from `HarfBuzz`,
/// so Arabic and Hebrew join correctly and Latin words inside them stay upright.
#[allow(clippy::too_many_lines)] // The bidi split, the font split and the shaping pass read best together.
pub fn shape_line(text: &str, fonts: &[&Font], size: f32) -> Result<Vec<ShapedRun>> {
    if text.is_empty() || fonts.is_empty() {
        return Ok(Vec::new());
    }
    let bidi = BidiInfo::new(text, None);
    let Some(paragraph) = bidi.paragraphs.first() else {
        return Ok(Vec::new());
    };
    let line = &text[paragraph.range.clone()];
    let levels = &bidi.levels[paragraph.range.clone()];
    let mut runs: Vec<(usize, usize, u8)> = Vec::new();
    let mut start = 0;
    for (index, level) in levels.iter().enumerate() {
        if index == 0 {
            continue;
        }
        if levels[index - 1] != *level {
            runs.push((start, index, levels[index - 1].number()));
            start = index;
        }
    }
    if let Some(last) = levels.last() {
        runs.push((start, levels.len(), last.number()));
    }

    let mut shaped: Vec<ShapedRun> = Vec::with_capacity(runs.len());
    // Split each bidi run again wherever the primary font has no glyph, so a
    // Latin word inside an Arabic sentence is shaped with a font that has it.
    let mut pieces: Vec<(usize, usize, u8)> = Vec::new();
    for (begin, end, level) in runs {
        let slice = &line[begin..end];
        let mut piece_start = begin;
        let mut current_font = pick_font(slice.chars().next().unwrap_or(' '), fonts);
        for (offset, ch) in slice.char_indices() {
            // Whitespace belongs to whichever font is current: breaking there
            // would split a Latin phrase into one piece per word and reverse it.
            if ch.is_whitespace() {
                continue;
            }
            let font = pick_font(ch, fonts);
            if font != current_font {
                pieces.push((piece_start, begin + offset, level));
                piece_start = begin + offset;
                current_font = font;
            }
        }
        pieces.push((piece_start, end, level));
    }
    for (begin, end, level) in pieces {
        let rtl = level % 2 == 1;
        let slice = &line[begin..end];
        if slice.is_empty() {
            continue;
        }
        let font_index = pick_font(slice.chars().next().unwrap_or(' '), fonts);
        let font = fonts[font_index];
        let face = rustybuzz::Face::from_slice(font.bytes(), 0)
            .ok_or_else(|| Error::Shape("font could not be loaded for shaping".to_string()))?;
        let mut buffer = UnicodeBuffer::new();
        buffer.push_str(slice);
        buffer.set_direction(if rtl {
            Direction::RightToLeft
        } else {
            Direction::LeftToRight
        });
        buffer.guess_segment_properties();
        let output = rustybuzz::shape(&face, &[], buffer);
        let infos = output.glyph_infos();
        let positions = output.glyph_positions();
        let mut run = ShapedRun {
            glyphs: Vec::with_capacity(infos.len()),
            width: 0.0,
            rtl,
            font_index,
        };
        // Cluster boundaries: sort the distinct cluster offsets so every glyph
        // knows which characters it stands for. Only the first glyph of a cluster
        // carries the text; the rest map to nothing, which keeps extraction clean.
        let mut boundaries: Vec<usize> = infos.iter().map(|info| info.cluster as usize).collect();
        boundaries.sort_unstable();
        boundaries.dedup();
        let mut seen_clusters: Vec<usize> = Vec::new();
        for (info, position) in infos.iter().zip(positions.iter()) {
            let cluster_start = info.cluster as usize;
            let cluster_end = boundaries
                .iter()
                .copied()
                .find(|boundary| *boundary > cluster_start)
                .unwrap_or(slice.len());
            let first_of_cluster = !seen_clusters.contains(&cluster_start);
            if first_of_cluster {
                seen_clusters.push(cluster_start);
            }
            let cluster_text = if first_of_cluster {
                slice
                    .get(cluster_start..cluster_end.min(slice.len()))
                    .unwrap_or_default()
                    .to_string()
            } else {
                String::new()
            };
            // Advances come from a font whose units fit comfortably in f32.
            #[allow(clippy::cast_precision_loss)]
            let shaped_advance = font.units_to_text_space(position.x_advance as f32, size);
            #[allow(clippy::cast_possible_truncation)] // Glyph ids are u16 by definition.
            let glyph_id = info.glyph_id as u16;
            let advance = font.advance_scaled(glyph_id, size);
            run.glyphs.push(Glyph {
                id: glyph_id,
                advance,
                shaped_advance,
                cluster_text,
            });
            run.width += shaped_advance;
        }
        shaped.push(run);
    }

    // The Unicode algorithm gives visual order per paragraph; runs are already
    // emitted in logical order, so reverse them for a right-to-left paragraph.
    if paragraph.level.is_rtl() {
        shaped.reverse();
    }
    Ok(shaped)
}

/// Whether the paragraph's base direction is right-to-left.
#[must_use]
pub fn is_rtl_paragraph(text: &str) -> bool {
    let bidi = BidiInfo::new(text, None);
    bidi.paragraphs
        .first()
        .is_some_and(|paragraph| paragraph.level.is_rtl())
}

/// First font that has a glyph for `ch`, defaulting to the primary font.
fn pick_font(ch: char, fonts: &[&Font]) -> usize {
    for (index, font) in fonts.iter().enumerate() {
        if font.covers(ch) {
            return index;
        }
    }
    0
}

/// Total width of a shaped line.
#[must_use]
pub fn line_width(runs: &[ShapedRun]) -> f32 {
    runs.iter().map(|run| run.width).sum()
}
