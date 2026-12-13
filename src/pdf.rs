//! A small PDF writer with embedded TrueType fonts and Identity-H encoding.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::font::Font;
use crate::shape::ShapedRun;

/// Page size in points.
#[derive(Debug, Clone, Copy)]
pub struct PageSize {
    /// Width in points.
    pub width: f32,
    /// Height in points.
    pub height: f32,
}

impl PageSize {
    /// A4 portrait.
    pub const A4: Self = Self {
        width: 595.0,
        height: 842.0,
    };
}

/// One embedded font and the glyph data collected while drawing.
struct EmbeddedFont {
    name: String,
    bytes: Vec<u8>,
    units_per_em: f32,
    ascent: f32,
    descent: f32,
    unicode: BTreeMap<u16, String>,
    widths: BTreeMap<u16, u16>,
}

/// Builds a PDF document page by page.
pub struct PdfBuilder {
    size: PageSize,
    pages: Vec<String>,
    current: String,
    fonts: Vec<EmbeddedFont>,
}

impl PdfBuilder {
    /// Start a document that embeds `fonts`; index 0 is the primary font.
    pub fn new(fonts: &[&Font], size: PageSize) -> Self {
        let embedded = fonts
            .iter()
            .map(|font| EmbeddedFont {
                name: font.postscript_name().to_string(),
                bytes: font.bytes().to_vec(),
                units_per_em: font.units_per_em(),
                ascent: font.ascender(),
                descent: font.descender(),
                unicode: BTreeMap::new(),
                widths: BTreeMap::new(),
            })
            .collect();
        Self {
            size,
            pages: Vec::new(),
            current: String::new(),
            fonts: embedded,
        }
    }

    /// Begin a new page.
    pub fn begin_page(&mut self) {
        if !self.current.is_empty() {
            self.pages.push(std::mem::take(&mut self.current));
        }
    }

    /// Draw one shaped run with its baseline at `y`, starting at `x`.
    pub fn draw_run(&mut self, x: f32, y: f32, size: f32, run: &ShapedRun) {
        if run.glyphs.is_empty() {
            return;
        }
        let Some(font) = self.fonts.get_mut(run.font_index) else {
            return;
        };
        let resource = format!("F{}", run.font_index + 1);
        let mut array = String::new();
        for glyph in &run.glyphs {
            let _ = write!(array, "<{:04X}>", glyph.id);
            // The pen already moves by the glyph width from /W, so the TJ number
            // is only the difference shaping asked for.
            let delta = if size > 0.0 {
                ((glyph.shaped_advance - glyph.advance) / size * 1000.0).round()
            } else {
                0.0
            };
            let _ = write!(array, " {delta:.0}");
            if !glyph.cluster_text.is_empty() {
                font.unicode
                    .entry(glyph.id)
                    .or_insert_with(|| glyph.cluster_text.clone());
            }
            font.widths
                .entry(glyph.id)
                .or_insert_with(|| width_in_thousandths(glyph.advance, size));
        }
        let _ = writeln!(
            self.current,
            "BT /{resource} {size:.2} Tf 1 0 0 1 {x:.2} {y:.2} Tm [{array}] TJ ET"
        );
    }

    /// Draw a filled rectangle, used for rules and code backgrounds.
    pub fn fill_rect(&mut self, x: f32, y: f32, width: f32, height: f32, gray: f32) {
        let _ = writeln!(
            self.current,
            "{gray:.3} g {x:.2} {y:.2} {width:.2} {height:.2} re f 0 g"
        );
    }

    /// Finish the document and return its bytes.
    #[must_use]
    #[allow(clippy::too_many_lines, clippy::items_after_statements)] // The object table is written in one place so the offsets stay readable.
    pub fn finish(mut self) -> Vec<u8> {
        if !self.current.is_empty() {
            self.pages.push(std::mem::take(&mut self.current));
        }
        if self.pages.is_empty() {
            self.pages.push(String::new());
        }
        let page_count = self.pages.len();
        let mut objects: Vec<Vec<u8>> = Vec::new();
        let first_page_object = 3;
        let font_start = first_page_object + page_count * 2;
        const OBJECTS_PER_FONT: usize = 5;

        let mut font_resources = String::new();
        for index in 0..self.fonts.len() {
            let object = font_start + index * OBJECTS_PER_FONT;
            let _ = write!(font_resources, "/F{} {object} 0 R ", index + 1);
        }

        objects.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
        objects.push(
            format!(
                "<< /Type /Pages /Kids [{}] /Count {page_count} >>",
                page_kids(page_count, first_page_object)
            )
            .into_bytes(),
        );
        for (index, content) in self.pages.iter().enumerate() {
            let page_object = first_page_object + index * 2;
            let content_object = page_object + 1;
            objects.push(
                format!(
                    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.2} {:.2}] /Resources << /Font << {font_resources}>> >> /Contents {content_object} 0 R >>",
                    self.size.width, self.size.height
                )
                .into_bytes(),
            );
            let mut stream = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
            stream.extend_from_slice(content.as_bytes());
            stream.extend_from_slice(b"\nendstream");
            objects.push(stream);
        }

        for (index, font) in self.fonts.iter().enumerate() {
            let base = font_start + index * OBJECTS_PER_FONT;
            let cid_object = base + 1;
            let descriptor_object = base + 2;
            let font_file_object = base + 3;
            let to_unicode_object = base + 4;
            let bbox = format!(
                "[0 {:.0} {:.0} {:.0}]",
                font.descent, font.units_per_em, font.ascent
            );
            objects.push(
                format!(
                    "<< /Type /Font /Subtype /Type0 /BaseFont /{} /Encoding /Identity-H /DescendantFonts [{cid_object} 0 R] /ToUnicode {to_unicode_object} 0 R >>",
                    font.name
                )
                .into_bytes(),
            );
            objects.push(
                format!(
                    "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /{} /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor {descriptor_object} 0 R /DW 1000 /W {} /CIDToGIDMap /Identity >>",
                    font.name,
                    width_array(&font.widths)
                )
                .into_bytes(),
            );
            objects.push(
                format!(
                    "<< /Type /FontDescriptor /FontName /{} /Flags 4 /FontBBox {bbox} /ItalicAngle 0 /Ascent {:.0} /Descent {:.0} /CapHeight {:.0} /StemV 80 /FontFile2 {font_file_object} 0 R >>",
                    font.name, font.ascent, font.descent, font.ascent
                )
                .into_bytes(),
            );
            let mut font_stream = format!(
                "<< /Length {} /Length1 {} >>\nstream\n",
                font.bytes.len(),
                font.bytes.len()
            )
            .into_bytes();
            font_stream.extend_from_slice(&font.bytes);
            font_stream.extend_from_slice(b"\nendstream");
            objects.push(font_stream);
            let cmap = to_unicode_cmap(&font.unicode);
            let mut cmap_stream = format!("<< /Length {} >>\nstream\n", cmap.len()).into_bytes();
            cmap_stream.extend_from_slice(cmap.as_bytes());
            cmap_stream.extend_from_slice(b"\nendstream");
            objects.push(cmap_stream);
        }

        let mut out: Vec<u8> = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec();
        let mut offsets = Vec::with_capacity(objects.len());
        for (index, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n", index + 1).as_bytes());
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
        }
        let xref_start = out.len();
        let mut xref = format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
        for offset in offsets {
            let _ = writeln!(xref, "{offset:010} 00000 n ");
        }
        out.extend_from_slice(xref.as_bytes());
        out.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_start}\n%%EOF\n",
                objects.len() + 1
            )
            .as_bytes(),
        );
        out
    }
}

/// Glyph width in thousandths of an em, clamped to what a PDF width array allows.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn width_in_thousandths(advance: f32, size: f32) -> u16 {
    if size <= 0.0 || !advance.is_finite() {
        return 0;
    }
    let value = (advance / size * 1000.0).round();
    if value <= 0.0 {
        0
    } else {
        value.min(f32::from(u16::MAX)) as u16
    }
}

fn page_kids(count: usize, first: usize) -> String {
    let mut kids = String::new();
    for index in 0..count {
        let _ = write!(kids, "{} 0 R ", first + index * 2);
    }
    kids.trim_end().to_string()
}

fn width_array(widths: &BTreeMap<u16, u16>) -> String {
    let mut out = String::from("[");
    for (glyph, width) in widths {
        let _ = write!(out, "{glyph} [{width}] ");
    }
    out.push(']');
    out
}

fn to_unicode_cmap(unicode: &BTreeMap<u16, String>) -> String {
    let mut out = String::from(
        "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n",
    );
    let entries: Vec<(u16, String)> = unicode
        .iter()
        .map(|(glyph, text)| (*glyph, utf16_hex(text)))
        .collect();
    for chunk in entries.chunks(100) {
        let _ = writeln!(out, "{} beginbfchar", chunk.len());
        for (glyph, hex) in chunk {
            let _ = writeln!(out, "<{glyph:04X}> <{hex}>");
        }
        out.push_str("endbfchar\n");
    }
    out.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
    out
}

fn utf16_hex(text: &str) -> String {
    let mut hex = String::new();
    for unit in text.encode_utf16() {
        let _ = write!(hex, "{unit:04X}");
    }
    hex
}
