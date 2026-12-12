//! Page layout: wrap shaped text and place it on pages.

use crate::error::Result;
use crate::font::Font;
use crate::markdown::Block;
use crate::pdf::{PageSize, PdfBuilder};
use crate::shape::{is_rtl_paragraph, line_width, shape_line, ShapedRun};

/// Page geometry and typography settings.
#[derive(Debug, Clone)]
pub struct LayoutOptions {
    /// Page size.
    pub page: PageSize,
    /// Margin on every side in points.
    pub margin: f32,
    /// Body text size in points.
    pub body_size: f32,
    /// Line height multiplier.
    pub line_height: f32,
}

impl Default for LayoutOptions {
    fn default() -> Self {
        Self {
            page: PageSize::A4,
            margin: 56.0,
            body_size: 12.0,
            line_height: 1.55,
        }
    }
}

/// A line ready to draw: its shaped runs and the size they were shaped at.
pub struct Line {
    /// Shaped runs in visual order.
    pub runs: Vec<ShapedRun>,
    /// Font size the runs were shaped at.
    pub size: f32,
}

/// Render blocks into a finished PDF.
pub fn render(blocks: &[Block], fonts: &[&Font], options: &LayoutOptions) -> Result<Vec<u8>> {
    let mut pdf = PdfBuilder::new(fonts, options.page);
    pdf.begin_page();
    let mut cursor = options.page.height - options.margin;

    for block in blocks {
        let (text, size, indent) = match block {
            Block::Heading { level, text } => {
                let size = match level {
                    1 => options.body_size * 2.0,
                    2 => options.body_size * 1.6,
                    3 => options.body_size * 1.3,
                    _ => options.body_size * 1.15,
                };
                (text.clone(), size, 0.0)
            }
            Block::Paragraph(text) => (text.clone(), options.body_size, 0.0),
            Block::ListItem { depth, text } => (
                format!("• {text}"),
                options.body_size,
                options.body_size * (*depth as f32 + 0.5),
            ),
            Block::Code(text) => (text.clone(), options.body_size * 0.9, options.body_size),
            Block::Rule => {
                let height = options.body_size * 0.8;
                cursor -= height;
                if cursor < options.margin {
                    pdf.begin_page();
                    cursor = options.page.height - options.margin;
                }
                pdf.fill_rect(
                    options.margin,
                    cursor,
                    options.page.width - options.margin * 2.0,
                    0.75,
                    0.6,
                );
                cursor -= options.body_size * 0.4;
                continue;
            }
        };

        let max_width = options.page.width - options.margin * 2.0 - indent;
        let lines = wrap(&text, fonts, size, max_width)?;
        // Right-to-left paragraphs are set flush right, the way Arabic and
        // Hebrew documents are actually read.
        let right_aligned = is_rtl_paragraph(&text);
        for line in lines {
            let line_height = size * options.line_height;
            if cursor - line_height < options.margin {
                pdf.begin_page();
                cursor = options.page.height - options.margin;
            }
            cursor -= line_height;
            let baseline = cursor + size * 0.28;
            let mut x = if right_aligned {
                options.page.width - options.margin - indent - line_width(&line.runs)
            } else {
                options.margin + indent
            };
            for run in &line.runs {
                pdf.draw_run(x, baseline, line.size, run);
                x += run.width;
            }
        }
        // Space after a block.
        cursor -= options.body_size * 0.55;
    }
    Ok(pdf.finish())
}

/// Break text into lines that fit `max_width`, shaping each line separately.
pub fn wrap(text: &str, fonts: &[&Font], size: f32, max_width: f32) -> Result<Vec<Line>> {
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        let mut current = String::new();
        for word in paragraph.split_whitespace() {
            let candidate = if current.is_empty() {
                word.to_string()
            } else {
                format!("{current} {word}")
            };
            let runs = shape_line(&candidate, fonts, size)?;
            if line_width(&runs) <= max_width || current.is_empty() {
                current = candidate;
            } else {
                let runs = shape_line(&current, fonts, size)?;
                lines.push(Line { runs, size });
                current = word.to_string();
            }
        }
        if !current.is_empty() {
            let runs = shape_line(&current, fonts, size)?;
            lines.push(Line { runs, size });
        }
    }
    Ok(lines)
}
