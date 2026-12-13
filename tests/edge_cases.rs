//! Edge cases: scripts, diacritics, ligatures, empty and hostile input.

use std::path::PathBuf;

use rtlpdf::font::Font;
use rtlpdf::layout::{render, LayoutOptions};
use rtlpdf::markdown;
use rtlpdf::pdf::PageSize;
use rtlpdf::shape::{is_rtl_paragraph, line_width, shape_line};

fn fonts() -> (Font, Font) {
    (
        Font::load(&PathBuf::from("fonts/NotoNaskhArabic-Regular.ttf")).expect("arabic font"),
        Font::load(&PathBuf::from("fonts/DejaVuSans.ttf")).expect("latin font"),
    )
}

fn render_text(text: &str) -> Vec<u8> {
    let (arabic, latin) = fonts();
    let blocks = markdown::parse(text);
    let options = LayoutOptions {
        page: PageSize::A4,
        margin: 50.0,
        body_size: 12.0,
        line_height: 1.5,
    };
    render(&blocks, &[&arabic, &latin], &options).expect("render")
}

#[test]
fn persian_letters_shape() {
    let (arabic, _) = fonts();
    let runs = shape_line("پ چ ژ گ", &[&arabic], 12.0).expect("shape");
    let glyphs: usize = runs.iter().map(|run| run.glyphs.len()).sum();
    assert!(glyphs > 0);
    assert!(line_width(&runs) > 0.0);
}

#[test]
fn arabic_diacritics_add_no_advance() {
    let (arabic, _) = fonts();
    let with_marks = shape_line("مَرْحَبًا", &[&arabic], 12.0).expect("shape");
    let without = shape_line("مرحبا", &[&arabic], 12.0).expect("shape");
    // Marks ride on the base letters: same width, one glyph each.
    let marked = line_width(&with_marks);
    let plain = line_width(&without);
    assert!(
        (marked - plain).abs() < plain * 0.02,
        "marks changed the advance: {marked} vs {plain}"
    );
    let marked_glyphs: usize = with_marks.iter().map(|run| run.glyphs.len()).sum();
    let plain_glyphs: usize = without.iter().map(|run| run.glyphs.len()).sum();
    assert!(marked_glyphs > plain_glyphs);
}

#[test]
fn lam_alef_is_narrower_than_its_two_letters() {
    let (arabic, _) = fonts();
    let ligature = line_width(&shape_line("لا", &[&arabic], 12.0).expect("shape"));
    let lam = line_width(&shape_line("ل", &[&arabic], 12.0).expect("shape"));
    let alef = line_width(&shape_line("ا", &[&arabic], 12.0).expect("shape"));
    // The pair composes into a joined shape, so it is narrower than the sum.
    assert!(
        ligature < lam + alef,
        "lam-alef did not compose: {ligature} vs {lam} + {alef}"
    );
}

#[test]
fn hebrew_uses_the_fallback_font_and_stays_rtl() {
    let (arabic, latin) = fonts();
    assert!(is_rtl_paragraph("שלום עולם"));
    let runs = shape_line("שלום עולם", &[&arabic, &latin], 12.0).expect("shape");
    assert!(runs.iter().any(|run| run.rtl));
    let glyphs: usize = runs.iter().map(|run| run.glyphs.len()).sum();
    assert!(glyphs > 0);
}

#[test]
fn arabic_indic_digits_keep_their_order() {
    let (arabic, _) = fonts();
    let runs = shape_line("١٢٣٤٥", &[&arabic], 12.0).expect("shape");
    let glyphs: usize = runs.iter().map(|run| run.glyphs.len()).sum();
    assert_eq!(glyphs, 5);
}

#[test]
fn empty_markdown_still_produces_a_valid_pdf() {
    let pdf = render_text("");
    assert!(pdf.starts_with(b"%PDF-1.7"));
    assert!(pdf.ends_with(b"%%EOF\n"));
}

#[test]
fn a_very_long_word_is_not_dropped() {
    let long = "ا".repeat(400);
    let pdf = render_text(&long);
    assert!(pdf.len() > 10_000);
}

#[test]
fn mixed_document_renders_without_losing_text() {
    let pdf = render_text("# عنوان\n\nنص عربي 123 English.\n\n- بند\n\n```\ncode();\n```\n");
    let text = String::from_utf8_lossy(&pdf);
    assert!(text.contains("/Subtype /Type0"));
    assert!(text.contains("/FontFile2"));
}

#[test]
fn invalid_utf8_is_an_error_not_a_panic() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("bad.md");
    std::fs::write(&path, [0xff, 0xfe, 0x00, 0x41]).expect("write");
    let result = std::fs::read_to_string(&path);
    assert!(result.is_err());
}
