//! A small HTML reader: block structure only, inline tags flattened to text.
//!
//! This is deliberately not a full HTML parser. It handles the tags that change
//! the shape of a document (headings, paragraphs, lists, preformatted blocks,
//! rules), decodes character references, and treats everything else as inline
//! markup to be dropped.

use crate::markdown::Block;

/// Parse a subset of HTML into the same blocks Markdown produces.
#[must_use]
pub fn parse(source: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut text = String::new();
    let mut heading: Option<u8> = None;
    let mut in_pre = false;
    let mut pre = String::new();
    let mut list_depth = 0usize;
    let mut chars = source.char_indices().peekable();

    while let Some((_, ch)) = chars.next() {
        if ch != '<' {
            if in_pre {
                pre.push(ch);
            } else {
                text.push(ch);
            }
            continue;
        }
        // Collect the tag body up to '>'.
        let mut tag = String::new();
        for (_, next) in chars.by_ref() {
            if next == '>' {
                break;
            }
            tag.push(next);
        }
        let trimmed = tag.trim();
        let closing = trimmed.starts_with('/');
        let name = trimmed
            .trim_start_matches('/')
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        match (name.as_str(), closing) {
            ("h1", false) => start_heading(&mut heading, &mut text, 1),
            ("h2", false) => start_heading(&mut heading, &mut text, 2),
            ("h3", false) => start_heading(&mut heading, &mut text, 3),
            ("h4", false) => start_heading(&mut heading, &mut text, 4),
            ("h5", false) => start_heading(&mut heading, &mut text, 5),
            ("h6", false) => start_heading(&mut heading, &mut text, 6),
            ("h1" | "h2" | "h3" | "h4" | "h5" | "h6", true) => {
                if let Some(level) = heading.take() {
                    push_text(&mut blocks, &mut text, Some(level), 0);
                }
            }
            ("p" | "div", false) => {
                flush_paragraph(&mut blocks, &mut text, heading, 0);
                // An unclosed heading ends where the next block begins.
                heading = None;
            }
            ("p" | "div", true) => flush_paragraph(&mut blocks, &mut text, heading, 0),
            ("li", false) => {
                flush_paragraph(&mut blocks, &mut text, heading, list_depth);
            }
            ("li", true) => {
                push_text(&mut blocks, &mut text, None, list_depth);
            }
            ("ul" | "ol", false) => list_depth += 1,
            ("ul" | "ol", true) => list_depth = list_depth.saturating_sub(1),
            ("pre", false) => {
                in_pre = true;
                pre.clear();
            }
            ("pre", true) => {
                in_pre = false;
                blocks.push(Block::Code(pre.trim_end().to_string()));
                pre.clear();
            }
            ("br", _) => {
                if in_pre {
                    pre.push('\n');
                } else {
                    text.push(' ');
                }
            }
            ("hr", _) => {
                flush_paragraph(&mut blocks, &mut text, heading, 0);
                blocks.push(Block::Rule);
            }
            ("script" | "style", false) => {
                // Skip the whole element, contents included.
                skip_element(&mut chars, &name);
            }
            _ => {}
        }
    }
    if in_pre && !pre.trim().is_empty() {
        blocks.push(Block::Code(pre.trim_end().to_string()));
    }
    flush_paragraph(&mut blocks, &mut text, heading, 0);
    blocks
}

fn start_heading(heading: &mut Option<u8>, text: &mut String, level: u8) {
    *heading = Some(level);
    text.clear();
}

fn flush_paragraph(blocks: &mut Vec<Block>, text: &mut String, heading: Option<u8>, depth: usize) {
    push_text(blocks, text, heading, depth);
}

fn push_text(blocks: &mut Vec<Block>, text: &mut String, heading: Option<u8>, depth: usize) {
    let cleaned = collapse_whitespace(&decode_entities(text));
    text.clear();
    if cleaned.is_empty() {
        return;
    }
    match heading {
        Some(level) => blocks.push(Block::Heading {
            level,
            text: cleaned,
        }),
        None if depth > 0 => blocks.push(Block::ListItem {
            depth: depth - 1,
            text: cleaned,
        }),
        None => blocks.push(Block::Paragraph(cleaned)),
    }
}

fn skip_element(chars: &mut std::iter::Peekable<std::str::CharIndices<'_>>, name: &str) {
    let closing = format!("</{name}");
    let mut window = String::new();
    for (_, ch) in chars.by_ref() {
        window.push(ch.to_ascii_lowercase());
        if window.len() > closing.len() {
            window.remove(0);
        }
        if window == closing {
            // Consume up to the closing '>'.
            for (_, next) in chars.by_ref() {
                if next == '>' {
                    break;
                }
            }
            return;
        }
    }
}

/// Collapse runs of whitespace to single spaces.
#[must_use]
pub fn collapse_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Decode the character references that appear in real documents.
pub fn decode_entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(index) = rest.find('&') {
        out.push_str(&rest[..index]);
        rest = &rest[index..];
        let Some(end) = rest.find(';') else {
            out.push_str(rest);
            return out;
        };
        let entity = &rest[1..end];
        let decoded = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            _ => entity
                .strip_prefix('#')
                .and_then(|number| {
                    if let Some(hex) = number
                        .strip_prefix('x')
                        .or_else(|| number.strip_prefix('X'))
                    {
                        u32::from_str_radix(hex, 16).ok()
                    } else {
                        number.parse::<u32>().ok()
                    }
                })
                .and_then(char::from_u32),
        };
        if let Some(ch) = decoded {
            out.push(ch);
            rest = &rest[end + 1..];
        } else {
            out.push('&');
            rest = &rest[1..];
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_headings_and_paragraphs() {
        let blocks = parse("<h1>عنوان</h1><p>نص عربي</p>");
        assert_eq!(
            blocks,
            vec![
                Block::Heading {
                    level: 1,
                    text: "عنوان".to_string()
                },
                Block::Paragraph("نص عربي".to_string())
            ]
        );
    }

    #[test]
    fn flattens_inline_markup() {
        let blocks = parse("<p>مرحبا <strong>بالعالم</strong> <em>Hello</em></p>");
        assert_eq!(
            blocks,
            vec![Block::Paragraph("مرحبا بالعالم Hello".to_string())]
        );
    }

    #[test]
    fn decodes_entities() {
        assert_eq!(
            decode_entities("a &amp; b &lt;c&gt; &#1605;"),
            "a & b <c> م"
        );
        assert_eq!(decode_entities("&unknown; stays"), "&unknown; stays");
    }

    #[test]
    fn parses_lists_and_pre() {
        let blocks = parse("<ul><li>أول</li><li>ثاني</li></ul><pre>let x = 1;</pre>");
        assert_eq!(
            blocks,
            vec![
                Block::ListItem {
                    depth: 0,
                    text: "أول".to_string()
                },
                Block::ListItem {
                    depth: 0,
                    text: "ثاني".to_string()
                },
                Block::Code("let x = 1;".to_string())
            ]
        );
    }

    #[test]
    fn skips_script_and_style_contents() {
        let blocks = parse("<p>قبل</p><script>var x = 1;</script><style>p{}</style><p>بعد</p>");
        assert_eq!(
            blocks,
            vec![
                Block::Paragraph("قبل".to_string()),
                Block::Paragraph("بعد".to_string())
            ]
        );
    }

    #[test]
    fn unclosed_tags_still_produce_text() {
        let blocks = parse("<h2>عنوان غير مغلق<p>نص");
        assert!(blocks
            .iter()
            .any(|block| matches!(block, Block::Heading { text, .. } if text == "عنوان غير مغلق")));
        assert!(blocks
            .iter()
            .any(|block| matches!(block, Block::Paragraph(text) if text == "نص")));
    }
}
