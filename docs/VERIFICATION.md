# Verification log

Every claim here comes from a command that was run in this environment. Raw output is in `docs/evidence/`.

## What was verified

| Claim | How | Evidence |
| --- | --- | --- |
| Arabic letters join correctly | shaped `مرحبا` and compared the glyph count with the character count, then looked at the rendered page | `tests/rendering.rs`, `docs/evidence/render-check.txt` |
| Latin inside an Arabic paragraph keeps its own direction and font | rendered `هذا نص عربي للاختبار Hello world in the middle.` and inspected the raster | `docs/evidence/render-check.txt`, page image |
| The PDF is structurally valid | `qpdf --check` reports no syntax or stream errors | `docs/evidence/render-check.txt` |
| The font is embedded as a CID font with a Unicode map | `pdffonts` shows `CID TrueType`, `emb yes`, `uni yes` | `docs/evidence/render-check.txt` |
| Text is extractable, not just drawn | `pdftotext` returns the Arabic heading and body | `docs/evidence/e2e.txt` checks 06-07 |
| Pages rasterise | `pdftoppm` writes a PNG for page 1 | `docs/evidence/e2e.txt` check 08 |
| RTL paragraphs are set flush right | paragraph direction comes from the Unicode algorithm; checked on the rendered page | `src/shape.rs::is_rtl_paragraph`, `src/layout.rs` |

## Research Protocol notes

- **No Chromium, no external renderer.** The PDF is written byte by byte by `src/pdf.rs`: objects, a
  cross-reference table, an embedded TrueType font as `CIDFontType2` with `Identity-H` encoding, and
  a `ToUnicode` CMap so the text stays selectable. This was chosen because a headless browser would
  bring its own shaping and defeat the point of the project.
- **Shaping and bidi are libraries, not guesses.** `rustybuzz` performs HarfBuzz shaping and
  `unicode-bidi` performs the Unicode bidirectional algorithm; neither is reimplemented here.
- **Font fallback.** The primary font is an Arabic face; characters it does not cover are shaped with
  a Latin face and drawn from a second embedded font. Without that, Latin text inside Arabic
  paragraphs rendered as empty boxes, which the first render showed.

## Known limits at BUILD

- Only `--font` (primary) and `--fallback` are configurable; there is no font stack per script yet.
- No bold or italic: inline emphasis is flattened to plain text, because a second face would need
  its own shaping pass.
- Tables are parsed but laid out as paragraphs.
- Justification, hyphenation and page numbers are not implemented.
- Windows and macOS behaviour is unverified.

## HARDEN pass (day 2)

| Change | Why | Evidence |
| --- | --- | --- |
| Line breaking shapes each word once, then the finished line once | The first version re-shaped every growing candidate line: quadratic per paragraph | `docs/bench.txt`: 494 ms -> 226 ms on a 62-page document, byte-identical output |
| Edge-case tests for Persian, Hebrew, diacritics, lam-alef, Arabic-Indic digits, empty input, 400-character words, invalid UTF-8 | These are the cases Arabic typesetting actually breaks on | `tests/edge_cases.rs` (9 tests) |
| Property tests over arbitrary Unicode text | Shaping and the PDF writer must never panic on hostile input | `tests/properties.rs` (3 properties, 64 cases each) |
| Pedantic clippy cleanup | Readability; every remaining `#[allow]` carries a one-line justification | `cargo clippy -- -W clippy::pedantic` is silent |

Two of the first three edge-case assertions were wrong, and checking them against the renderer was
what settled it: the lam-alef pair is drawn as one joined shape from two glyphs in this font, and
diacritics add glyphs without adding advance. The tests now assert the visual property (narrower than
the two letters apart, same width with marks) rather than a glyph count that only one font would
satisfy.

### What is still not verified

- Windows and macOS behaviour.
- Fonts other than the two bundled faces: no test covers a font whose shaping differs (for example a
  font without the lam-alef composition).
- Tables: parsed, but laid out as paragraphs, and no test asserts table geometry.

## HARDEN pass (day 3): HTML input

The project brief says Markdown **and HTML**, and only Markdown existed. Added `src/html.rs`: a
block-structure reader for headings, paragraphs, lists, `pre`, `hr` and `br`, with character
references decoded and `<script>`/`<style>` contents skipped. Format is chosen by extension or
`--format`.

| Claim | How | Evidence |
| --- | --- | --- |
| An Arabic HTML page renders with the same quality as Markdown | rendered `fixtures/arabic.html`, inspected the page and the extracted text | `docs/evidence/render-check.txt`, e2e checks for HTML |
| Lists keep their bullets | `pdftotext` shows `• البند الأول` | `docs/evidence/e2e.txt` |
| Entities are decoded | `&amp;` becomes `&` in the extracted text | `docs/evidence/e2e.txt` |
| Unclosed tags do not lose text | unit test with `<h2>` never closed | `src/html.rs::tests::unclosed_tags_still_produce_text` |
| Script and style bodies never reach the page | unit test | `src/html.rs::tests::skips_script_and_style_contents` |

This is a subset of HTML on purpose: no CSS, no tables, no images. Anything a browser would compute
from a stylesheet is out of scope, and the README says so.
