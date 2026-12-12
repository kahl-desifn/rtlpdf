//! Command-line entry point for rtlpdf.

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::{Context, Result};
use clap::Parser;

use rtlpdf::font::Font;
use rtlpdf::layout::{render, LayoutOptions};
use rtlpdf::markdown;
use rtlpdf::pdf::PageSize;

#[derive(Parser)]
#[command(
    name = "rtlpdf",
    version,
    about = "Render Markdown to PDF with correct Arabic, Hebrew and Persian shaping"
)]
struct Cli {
    /// Markdown file to render
    input: PathBuf,
    /// Where to write the PDF
    #[arg(short, long)]
    output: PathBuf,
    /// Primary TrueType font
    #[arg(long, default_value = "fonts/NotoNaskhArabic-Regular.ttf")]
    font: PathBuf,
    /// Fallback font for characters the primary font does not cover
    #[arg(long, default_value = "fonts/DejaVuSans.ttf")]
    fallback: PathBuf,
    /// Body text size in points
    #[arg(long, default_value_t = 12.0)]
    size: f32,
    /// Page margin in points
    #[arg(long, default_value_t = 56.0)]
    margin: f32,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(&cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("rtlpdf: {err:#}");
            ExitCode::from(2)
        }
    }
}

fn run(cli: &Cli) -> Result<()> {
    let source = std::fs::read_to_string(&cli.input)
        .with_context(|| format!("reading {}", cli.input.display()))?;
    let font = Font::load(&cli.font).with_context(|| format!("loading {}", cli.font.display()))?;
    let fallback =
        Font::load(&cli.fallback).with_context(|| format!("loading {}", cli.fallback.display()))?;
    let blocks = markdown::parse(&source);
    let options = LayoutOptions {
        page: PageSize::A4,
        margin: cli.margin,
        body_size: cli.size,
        line_height: 1.55,
    };
    let pdf = render(&blocks, &[&font, &fallback], &options).context("laying out the document")?;
    std::fs::write(&cli.output, &pdf)
        .with_context(|| format!("writing {}", cli.output.display()))?;
    println!(
        "wrote {} ({} blocks, {} bytes)",
        cli.output.display(),
        blocks.len(),
        pdf.len()
    );
    Ok(())
}
