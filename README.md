# rtlpdf

Markdown to PDF with correct Arabic, Hebrew and Persian shaping and bidirectional layout, with no
headless Chromium anywhere in the pipeline. Glyphs are shaped by HarfBuzz, ordered by the Unicode
bidirectional algorithm, and written straight into a PDF with the font embedded.

```
rtlpdf document.md -o document.pdf --font fonts/NotoNaskhArabic-Regular.ttf
```

MIT licensed. Built and verified by running the real binary and checking the output with qpdf,
pdffonts, pdftotext and pdftoppm; see `scripts/e2e.sh` and `docs/VERIFICATION.md`.
