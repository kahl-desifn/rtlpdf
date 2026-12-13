//! Property tests: hostile text must never panic the shaping or the writer.

use std::path::PathBuf;

use proptest::prelude::*;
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

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn shaping_never_panics(text in "[\\PC]{0,120}") {
        let (arabic, latin) = fonts();
        let runs = shape_line(&text, &[&arabic, &latin], 12.0).expect("shape");
        prop_assert!(line_width(&runs) >= 0.0);
    }

    #[test]
    fn direction_detection_is_total(text in "[\\PC]{0,40}") {
        let _ = is_rtl_paragraph(&text);
    }

    #[test]
    fn rendering_never_panics(markdown_text in "[\\PC\\n]{0,300}") {
        let (arabic, latin) = fonts();
        let blocks = markdown::parse(&markdown_text);
        let options = LayoutOptions {
            page: PageSize::A4,
            margin: 50.0,
            body_size: 12.0,
            line_height: 1.5,
        };
        let pdf = render(&blocks, &[&arabic, &latin], &options).expect("render");
        prop_assert!(pdf.starts_with(b"%PDF-1.7"));
        prop_assert!(pdf.ends_with(b"%%EOF\n"));
    }
}
