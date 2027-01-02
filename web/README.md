# The web page

An editor with two boxes, the braille and the print of one expression. The braille is Nemeth or UEB, with a line for each row of a matrix, and the print is LaTeX, AsciiMath, UnicodeMath, MathML, or Office Math. Either can be edited, and the other follows. It is a static page: the library runs in the browser, as WebAssembly, and nothing that is typed is sent anywhere.

- `src/lib.rs` is what the page uses of the library, through the editor that the bindings share, `bindings/api`.
- `site/` is the page. `site/app.js` connects it to the library, and `site/input.js` is braille input: ASCII braille, and the keys S D F J K L.
- `site/pkg/` is made by the build, and is not in the repository.

## Building it

```text
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --locked --version 0.2.130
sh build.sh
```

The version of `wasm-bindgen-cli` has to be the one in `Cargo.toml`. Browsers do not load WebAssembly from a file, so a local server is needed to look at it:

```text
python -m http.server --directory site
```

`cargo test` tests the part in Rust, and `npm test` tests `input.js`. No test opens the page in a browser.

## Links

A link can carry an expression, after the `#`, which browsers do not send to the server: `#code=ueb&latex=\frac{1}{2}`. `code` is `nemeth` or `ueb`. The print is under the name of its notation, `latex`, `asciimath`, `unicodemath`, `mathml`, or `omml`, and there can be the print, `braille`, or both. The page leaves the braille out when it is just the translation of the print.

## Publishing it

`.github/workflows/pages.yml` publishes `site/` with GitHub Pages when `main` changes.
