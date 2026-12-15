# Contributing

```console
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all
cargo build --release
./scripts/e2e.sh
```

All five must pass; CI runs the same commands and installs `qpdf` and `poppler-utils` for the e2e
checks.

## Rules

- A change to shaping or layout needs a test that fails without it, plus a rendered page you actually
  looked at. The e2e script asserts on tool output, but only your eyes catch a glyph in the wrong
  place.
- Never weaken a test to make it pass. Two of the first edge-case tests here asserted a glyph count
  only one font would satisfy; they were rewritten to assert the visual property instead.
- Numbers in `docs/bench.txt` must come from a run on the machine described there.
- Keep the PDF writer dependency-free: no PDF crates, no headless browser. The point of the project is
  that the bytes are ours.
