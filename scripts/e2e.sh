#!/usr/bin/env bash
# End-to-end checks against the real release binary and real PDF tooling.
set -uo pipefail

BIN="${BIN:-target/release/rtlpdf}"
FONT="${FONT:-fonts/NotoNaskhArabic-Regular.ttf}"
WORK="$(mktemp -d)"
CHECKS=0
FAILS=0
STATUS=0
OUT=""

run() {
  set +e
  OUT="$("$@" 2>&1)"
  STATUS=$?
  set -e
}

check() {
  CHECKS=$((CHECKS + 1))
  if eval "$2"; then
    printf 'ok %02d  %s\n' "$CHECKS" "$1"
  else
    printf 'FAIL %02d  %s\n' "$CHECKS" "$1"
    printf '        exit=%s output=%s\n' "$STATUS" "$(printf '%s' "$OUT" | head -3 | tr '\n' '|')"
    FAILS=$((FAILS + 1))
  fi
}

set -e
echo "binary: $("$BIN" --version)"

run "$BIN" fixtures/arabic.md -o "$WORK/arabic.pdf" --font "$FONT"
check "renders the Arabic fixture" '[ "$STATUS" -eq 0 ] && [ -s "$WORK/arabic.pdf" ]'
check "output starts with a PDF header" 'head -c 5 "$WORK/arabic.pdf" | grep -q "%PDF-"'

if command -v qpdf >/dev/null 2>&1; then
  run qpdf --check "$WORK/arabic.pdf"
  check "qpdf finds no syntax errors" 'printf "%s" "$OUT" | grep -q "No syntax or stream encoding errors"'
else
  echo "skip     qpdf not installed"
fi

if command -v pdffonts >/dev/null 2>&1; then
  run pdffonts "$WORK/arabic.pdf"
  check "the font is embedded" 'printf "%s" "$OUT" | grep -q " yes "'
  check "the font is a CID TrueType font" 'printf "%s" "$OUT" | grep -q "CID TrueType"'
else
  echo "skip     pdffonts not installed"
fi

if command -v pdftotext >/dev/null 2>&1; then
  run pdftotext "$WORK/arabic.pdf" -
  check "text extraction returns the Arabic heading" 'printf "%s" "$OUT" | grep -q "مرحبا"'
  check "text extraction keeps the body text" 'printf "%s" "$OUT" | grep -q "عربي"'
else
  echo "skip     pdftotext not installed"
fi

if command -v pdftoppm >/dev/null 2>&1; then
  run pdftoppm -r 72 -png -f 1 -l 1 "$WORK/arabic.pdf" "$WORK/page"
  check "the page rasterises" 'ls "$WORK"/page-1.png >/dev/null 2>&1'
else
  echo "skip     pdftoppm not installed"
fi


run "$BIN" fixtures/arabic.html -o "$WORK/html.pdf" --font "$FONT"
check "renders the HTML fixture" '[ "$STATUS" -eq 0 ] && [ -s "$WORK/html.pdf" ]'
if command -v pdftotext >/dev/null 2>&1; then
  run pdftotext "$WORK/html.pdf" -
  check "HTML heading survives extraction" 'printf "%s" "$OUT" | grep -q "عنوان الصفحة"'
  check "HTML list items keep their bullets" 'printf "%s" "$OUT" | grep -q "• البند الأول"'
  check "HTML entities are decoded" 'printf "%s" "$OUT" | grep -q "&"'
fi

echo "----"
echo "e2e: $CHECKS checks, $FAILS failures"
rm -rf "$WORK"
[ "$FAILS" -eq 0 ]
