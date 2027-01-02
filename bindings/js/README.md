# mathbridge for JavaScript

Translation between Nemeth braille, UEB, LaTeX, AsciiMath, UnicodeMath, MathML, and Office Math, that keeps working on unfinished input. It is the Rust library compiled to WebAssembly, in one ES module: there is no second file to serve, no bundler setting, and nothing to start before it is used.

```js
import { translate, Editor } from "mathbridge";

const t = translate("\\frac{1}{2}", "latex", "nemeth");
t.text;      // "⠹⠂⠌⠆⠼"
t.isClean;   // true
t.problems;  // []

translate("⠹⠂⠌", "nemeth", "latex").problems[0].kind; // "incomplete"
```

It runs in browsers, Node 22 and later, Deno, and Bun. Under a content security policy it needs `'wasm-unsafe-eval'` in `script-src`.

## Loading it later

The module is about 370 KB with gzip, more than a page may want to download before anyone asks for braille. Import it when it is wanted, and the page loads as it did:

```js
button.addEventListener("click", async () => {
	const { translate } = await import("mathbridge");
	output.value = translate(input.value, "latex", "nemeth").text;
});
```

## What it offers

`translate(text, from, to, settings?)` gives a `Translation`:

- `text` and `source`: what was written, and what was read.
- `problems`: what was found, as `{ kind, code, message, start?, end?, alternatives }`. `kind` is `incomplete`, `ambiguous`, `unsupported`, or `malformed`. Match on `code`; the wording of `message` may change.
- `isClean`: true if nothing was found.
- `toTarget(offset, after?)` and `toSource(offset, after?)`: where a position in one text is in the other.
- `targetRanges(start, end)` and `sourceRanges(start, end)`: what a selection in one text is in the other, as a list of `{ start, end }`. There can be several, as where MathML has tags between them, or none.

`new Editor(first, second, settings?)` keeps two texts of one expression in step, as on [the web page](https://accessware.org/mathbridge/): an edit to either is carried to the other, which keeps its own spelling where it can. A side is named `"first"`, `"second"`, or by its notation.

- `text(side)`, `notation(side)`
- `setNotation(side, notation)`, which writes that text anew from the other, as when someone changes from Nemeth to UEB.
- `setText(side, text)` and `replace(side, start, end, text)`, which say what happened to the other text: `"none"`, `"merged"`, or `"rewritten"`.
- `restore(first, second)`, as when a document is opened again.
- `problems(side)`, `locate(side, offset)`, `render(side, notation)`.

The notations are `latex`, `mathml`, `nemeth`, `ueb`, `asciimath`, `omml`, and `unicodemath`, in any case; `notations()` lists them. The settings, all optional:

| Setting | What it does |
| --- | --- |
| `asciiBraille` | Write braille in North American Braille ASCII. Braille that is read may be either. |
| `closeUnfinished` | Whether to write the closing signs of what was left open. Left out, braille is written as typed, and LaTeX, AsciiMath, and UnicodeMath are closed. |
| `uebGrade1` | Grade 1 mode is in effect around the UEB already. |
| `omitNamespaces` | Leave the namespace off the MathML and Office Math that are written. |
| `leaveOutTables` | Keep braille on one line by leaving out matrices and definitions by cases, which take several. What is left out is in the problems. |

Offsets count UTF-16 code units, as string indices do. Bad math is never an error: it is in the problems. An unknown notation or side, or an offset outside the text, throws a `RangeError`.

Translations and editors are freed when they are collected. `free()`, or `using`, frees one sooner.

## Building it

It needs Rust with the `wasm32-unknown-unknown` target, and the `wasm-bindgen` program at the version in `Cargo.toml`:

```text
cargo install wasm-bindgen-cli --locked --version 0.2.130
node build.mjs
npm test
```

`dist/mathbridge.js` is the package. Leaving notations out makes it smaller:

```text
node build.mjs --features latex,nemeth
```

| Notations | With gzip |
| --- | --- |
| All seven | about 370 KB |
| LaTeX, Nemeth, UEB | about 275 KB |
| LaTeX, Nemeth | about 235 KB |

A notation that is left out is reported as unsupported.

The WebAssembly is compressed inside the module, and inflated with the platform's `DecompressionStream` when it is imported. In base64 as it is, it would make the download a third larger even with the server's compression.
