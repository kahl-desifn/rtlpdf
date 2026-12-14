# rtlpdf

Markdown to PDF with correct Arabic, Hebrew and Persian shaping and bidirectional layout, with no
headless Chromium anywhere in the pipeline. Glyphs are shaped by HarfBuzz, ordered by the Unicode
bidirectional algorithm, and written straight into a PDF with the font embedded.

```
rtlpdf document.md -o document.pdf --font fonts/NotoNaskhArabic-Regular.ttf
rtlpdf page.html -o page.pdf          # format is guessed from the extension
rtlpdf page.txt -o page.pdf --format html
```

## What it handles

- **Markdown**: headings, paragraphs, lists, fenced code, rules. Inline emphasis is flattened to text.
- **HTML**: headings, paragraphs, lists, `pre`, `hr`, `<br>`, character references; `<script>` and
  `<style>` contents are skipped. This is a block-structure reader, not a browser.
- **Bidirectional text**: base direction comes from the Unicode algorithm, so Arabic, Hebrew and
  Persian paragraphs are set flush right and a Latin phrase inside them keeps its own order.
- **Font fallback**: characters the primary font lacks are shaped with the fallback face and drawn
  from a second embedded font.

MIT licensed. Built and verified by running the real binary and checking the output with qpdf,
pdffonts, pdftotext and pdftoppm; see `scripts/e2e.sh` and `docs/VERIFICATION.md`.
