//! Integration tests for the PDF writer and the shaping pipeline.

use std::path::PathBuf;

use rtlpdf::font::Font;
use rtlpdf::layout::{render, LayoutOptions};
use rtlpdf::markdown;
use rtlpdf::pdf::PageSize;
use rtlpdf::shape::{is_rtl_paragraph, line_width, shape_line};

fn arabic_font() -> Font {
    Font::load(&PathBuf::from("fonts/NotoNaskhArabic-Regular.ttf")).expect("font loads")
}

fn latin_font() -> Font {
    Font::load(&PathBuf::from("fonts/DejaVuSans.ttf")).expect("font loads")
}

#[test]
fn shapes_arabic_into_joined_glyphs() {
    let font = arabic_font();
    let runs = shape_line("مرحبا", &[&font], 12.0).expect("shaping works");
    let glyphs: usize = runs.iter().map(|run| run.glyphs.len()).sum();
    // Six letters, joined into fewer glyphs than characters by shaping.
    assert!((3..=6).contains(&glyphs), "unexpected glyph count {glyphs}");
    assert!(line_width(&runs) > 0.0);
    assert!(runs.iter().any(|run| run.rtl));
}

#[test]
fn detects_paragraph_direction() {
    assert!(is_rtl_paragraph("هذا نص عربي"));
    assert!(!is_rtl_paragraph("this is latin"));
}

#[test]
fn renders_a_pdf_with_an_embedded_font() {
    let arabic = arabic_font();
    let latin = latin_font();
    let blocks = markdown::parse("# عنوان\n\nنص عربي مع English inside.\n");
    let options = LayoutOptions {
        page: PageSize::A4,
        margin: 50.0,
        body_size: 12.0,
        line_height: 1.5,
    };
    let pdf = render(&blocks, &[&arabic, &latin], &options).expect("render works");
    assert!(pdf.starts_with(b"%PDF-1.7"));
    assert!(pdf.ends_with(b"%%EOF\n"));
    let text = String::from_utf8_lossy(&pdf);
    assert!(text.contains("/Subtype /Type0"));
    assert!(text.contains("/FontFile2"));
    assert!(text.contains("/ToUnicode"));
}
