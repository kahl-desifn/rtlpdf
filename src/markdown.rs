//! Markdown to styled blocks.

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

/// A block of content ready for layout.
#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    /// A heading with its level.
    Heading {
        /// Level from 1 to 6.
        level: u8,
        /// Heading text.
        text: String,
    },
    /// A paragraph of running text.
    Paragraph(String),
    /// A list item, with its nesting depth.
    ListItem {
        /// Nesting depth, starting at zero.
        depth: usize,
        /// Item text.
        text: String,
    },
    /// A fenced or indented code block.
    Code(String),
    /// A horizontal rule.
    Rule,
}

/// Parse Markdown into blocks.
///
/// Inline formatting is flattened to text: shaping is the interesting part here,
/// and bold or italic runs would need a second font. Emphasis is kept in the
/// document text so nothing is lost.
#[must_use]
#[allow(clippy::match_same_arms, clippy::items_after_statements)] // The event arms mirror pulldown-cmark's shape; splitting them would hide the mapping.
pub fn parse(source: &str) -> Vec<Block> {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TABLES);
    let parser = Parser::new_ext(source, options);
    let mut blocks = Vec::new();
    let mut buffer = String::new();
    let mut heading: Option<u8> = None;
    let mut code: Option<String> = None;
    let mut list_depth = 0usize;
    for event in parser {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                heading = Some(level as u8);
                buffer.clear();
            }
            Event::End(TagEnd::Heading(_)) => {
                if let Some(level) = heading.take() {
                    blocks.push(Block::Heading {
                        level,
                        text: buffer.trim().to_string(),
                    });
                }
                buffer.clear();
            }
            Event::Start(Tag::CodeBlock(_)) => {
                code = Some(String::new());
            }
            Event::End(TagEnd::CodeBlock) => {
                if let Some(text) = code.take() {
                    blocks.push(Block::Code(text.trim_end().to_string()));
                }
            }
            Event::Start(Tag::List(_)) => {
                list_depth += 1;
            }
            Event::End(TagEnd::List(_)) => {
                list_depth = list_depth.saturating_sub(1);
            }
            Event::Start(Tag::Item) => {
                buffer.clear();
            }
            Event::End(TagEnd::Item) => {
                let text = buffer.trim().to_string();
                if !text.is_empty() {
                    blocks.push(Block::ListItem {
                        depth: list_depth.saturating_sub(1),
                        text,
                    });
                }
                buffer.clear();
            }
            Event::Start(Tag::Paragraph) => {
                buffer.clear();
            }
            Event::End(TagEnd::Paragraph) => {
                let text = buffer.trim().to_string();
                if !text.is_empty() && heading.is_none() && code.is_none() {
                    blocks.push(Block::Paragraph(text));
                }
                buffer.clear();
            }
            #[allow(clippy::match_same_arms)] // Text and inline code are both literal text here.
            Event::Text(text) => {
                if let Some(code) = code.as_mut() {
                    code.push_str(&text);
                } else {
                    buffer.push_str(&text);
                }
            }
            Event::Code(text) => {
                if let Some(code) = code.as_mut() {
                    code.push_str(&text);
                } else {
                    buffer.push_str(&text);
                }
            }
            Event::SoftBreak | Event::HardBreak => {
                if let Some(code) = code.as_mut() {
                    code.push('\n');
                } else {
                    buffer.push(' ');
                }
            }
            Event::Rule => blocks.push(Block::Rule),
            _ => {}
        }
    }
    if let Some(text) = code {
        blocks.push(Block::Code(text.trim_end().to_string()));
    }
    blocks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_headings_and_paragraphs() {
        let blocks = parse("# Title\n\nSome text.\n");
        assert_eq!(
            blocks,
            vec![
                Block::Heading {
                    level: 1,
                    text: "Title".to_string()
                },
                Block::Paragraph("Some text.".to_string())
            ]
        );
    }

    #[test]
    fn parses_arabic_text_without_losing_characters() {
        let blocks = parse("## مرحبا بالعالم\n\nهذا نص عربي.\n");
        assert_eq!(
            blocks,
            vec![
                Block::Heading {
                    level: 2,
                    text: "مرحبا بالعالم".to_string()
                },
                Block::Paragraph("هذا نص عربي.".to_string())
            ]
        );
    }

    #[test]
    fn parses_lists_and_code() {
        let blocks = parse("- one\n- two\n\n```\nlet x = 1;\n```\n");
        assert_eq!(
            blocks,
            vec![
                Block::ListItem {
                    depth: 0,
                    text: "one".to_string()
                },
                Block::ListItem {
                    depth: 0,
                    text: "two".to_string()
                },
                Block::Code("let x = 1;".to_string())
            ]
        );
    }
}
