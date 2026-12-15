# rtlpdf

Markdown or HTML to PDF with correct Arabic, Hebrew and Persian shaping and bidirectional layout, and
no headless Chromium anywhere in the pipeline. HarfBuzz shapes the glyphs, the Unicode algorithm
orders them, and the PDF is written byte by byte with the font embedded.

```console
$ rtlpdf document.md -o document.pdf --font fonts/NotoNaskhArabic-Regular.ttf
wrote document.pdf (7 blocks, 938612 bytes)
```

## Quick start

```console
$ cargo build --release
$ ./target/release/rtlpdf page.html -o page.pdf
$ ./target/release/rtlpdf page.md  -o page.pdf --size 13 --margin 64
```

Two fonts ship in `fonts/`: Noto Naskh Arabic as the primary face and DejaVu Sans as the fallback for
characters the Arabic face does not cover. Point `--font` and `--fallback` at any TrueType faces you
prefer; nothing else needs configuring.

## What it handles

- **Markdown**: headings, paragraphs, lists, fenced code, rules. Inline emphasis is flattened to text.
- **HTML**: headings, paragraphs, lists, `pre`, `hr`, `br`, character references; `<script>` and
  `<style>` contents are skipped. This is a block-structure reader, not a browser.
- **Bidirectional text**: base direction comes from the Unicode algorithm, so Arabic, Hebrew and
  Persian paragraphs are set flush right and a Latin phrase inside them keeps its own order.
- **Font fallback**: characters the primary font lacks are shaped with the fallback face and drawn
  from a second embedded font.
- **Selectable text**: the PDF carries a `ToUnicode` map, so `pdftotext` returns the original
  characters instead of glyph soup.

## Benchmarks

Machine: 1 vCPU, 1 GB RAM, Linux 7.3.4, rustc 1.100.1, release profile (`lto = "thin"`,
`codegen-units = 1`). Best of 3 runs, peak RSS from `VmHWM`. Full method and raw numbers in
[`docs/bench.txt`](docs/bench.txt).

| document | blocks | pages | time | peak RSS |
| --- | --- | --- | --- | --- |
| `fixtures/arabic.md` | 4 | 1 | 5 ms | 7.4 MB |
| 60 KB Arabic document with mixed Latin and digits | 401 | 62 | 226 ms | 10.5 MB |

## Accuracy

Every claim below is checked by `scripts/e2e.sh` against real PDF tooling, and the raw output is in
`docs/evidence/`.

| case | result |
| --- | --- |
| Arabic joining | `مرحبا` shapes into joined glyphs and renders connected |
| Latin inside an Arabic sentence | keeps its own direction and face |
| Persian letters پ چ ژ گ | shape with non-zero advance |
| Arabic diacritics | add glyphs but no advance (same width within 2%) |
| lam-alef لا | composes into a narrower joined shape than the two letters apart |
| Arabic-Indic digits ١٢٣٤٥ | five glyphs, order preserved |
| Hebrew | detected as RTL, shaped with the fallback face |
| empty document | still a valid PDF |
| invalid UTF-8 input | an error, never a panic |
| PDF structure | `qpdf --check`: no syntax or stream errors |
| font embedding | `pdffonts`: CID TrueType, embedded, with a Unicode map |
| text extraction | `pdftotext` returns `مرحبا بالعالم` and `• البند الأول` |
| rasterisation | `pdftoppm` renders every page |

## CLI

| flag | default | meaning |
| --- | --- | --- |
| `<INPUT>` | required | Markdown or HTML file |
| `-o, --output <PATH>` | required | Where to write the PDF |
| `--font <PATH>` | `fonts/NotoNaskhArabic-Regular.ttf` | Primary TrueType face |
| `--fallback <PATH>` | `fonts/DejaVuSans.ttf` | Face for characters the primary lacks |
| `--format <markdown\|html>` | from the extension | Force the input format |
| `--size <POINTS>` | 12 | Body text size |
| `--margin <POINTS>` | 56 | Page margin |

Exit codes: `0` written, `2` error (unreadable input, bad font, shaping failure).

## Architecture

```mermaid
flowchart LR
    CLI[main.rs<br/>clap] --> MD[markdown.rs<br/>pulldown-cmark]
    CLI --> HT[html.rs<br/>block reader]
    MD --> LY[layout.rs<br/>wrap + paginate]
    HT --> LY
    LY --> SH[shape.rs<br/>bidi + rustybuzz]
    SH --> FD[font.rs<br/>metrics + coverage]
    LY --> PDF[pdf.rs<br/>objects, xref, CID font]
    PDF --> OUT[(document.pdf)]
```

`shape.rs` asks `unicode-bidi` for the paragraph level and the run levels, splits runs again wherever
the primary font has no glyph, shapes each piece with `rustybuzz`, and hands visual-order runs to
`pdf.rs`. The writer emits a Type0/CIDFontType2 pair with `Identity-H` encoding, a `W` width array, an
embedded `FontFile2` and a `ToUnicode` CMap.

## Examples

```console
$ rtlpdf article.md -o article.pdf                       # defaults are Arabic-first
$ rtlpdf report.html -o report.pdf --size 11 --margin 48
$ rtlpdf doc.md -o doc.pdf --font /path/to/Amiri-Regular.ttf --fallback /path/to/DejaVuSans.ttf
```

## Roadmap

- Bold and italic runs (a second face per style, shaped separately).
- Tables laid out as tables instead of paragraphs.
- Justification, hyphenation, page numbers and running headers.
- Font subsetting so a 62-page document is smaller than the 1.6 MB it is now.

## Limitations

- HTML is a subset: no CSS, no tables, no images, no inline styling beyond flattening to text.
- Only the fonts you pass are used; there is no per-script font stack yet.
- Everything is laid out left-to-right or right-to-left per paragraph; there is no column layout.
- Windows and macOS behaviour is unverified; only Linux was exercised.
- The bundled fonts are the ones the tests use. Other faces are supported but their shaping is not
  covered by tests.

## UNVERIFIED

- Windows and macOS builds.
- Fonts whose shaping differs from the two bundled faces.

## License

MIT for the code. The bundled fonts keep their own licences: Noto Naskh Arabic and DejaVu Sans are
both under the SIL Open Font License 1.1, see `fonts/OFL.txt`.
