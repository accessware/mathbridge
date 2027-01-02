# MathBridge

MathBridge (`mathbridge`) is a Rust library that translates mathematical notation between Nemeth braille, Unified English Braille (UEB), LaTeX, AsciiMath, Presentation MathML, Office Math (the XML of an equation in Microsoft Word), and UnicodeMath (what is typed into Word's equation editor), in every direction, and keeps translating while an expression is still being typed.

> Experimental. This is a proof of concept. It handles a small,
> documented subset of each notation, its API will change, and its braille
> has not been reviewed by a certified transcriber. Do not use it to produce
> braille that someone will study or work from. It makes no claim of
> conformance to any standard.

## What it is for

Software that lets someone enter mathematics in braille, or read in braille what someone else is entering in print, has to translate expressions that are not finished yet, and has to know which braille cell corresponds to which part of the print. MathBridge is an attempt to build those two things in from the start:

- Unfinished input is ordinary input. A fraction with no denominator yet, a radical that has not been closed, an indicator typed halfway: each gives a partial translation and a diagnostic saying what is missing. Nothing typed is dropped, and nothing is made up to fill a gap.
- Positions carry across. Every character of the input and of the output is tied to the part of the expression it writes, so a cursor or a selection in one notation can be placed in the other, including next to indicators and delimiters that exist on one side only.
- Problems are classified. Each diagnostic is `incomplete`, `ambiguous`, `unsupported`, or `malformed`, so an editor can tell "keep typing" from "this is wrong".

- Both sides can be edited. `Linked` keeps two texts of one expression, and carries an edit to either over to the other without disturbing how the rest of it was written. The web page in [`web/`](https://github.com/accessware/mathbridge/blob/main/web/README.md) is an editor made with it.

## What it handles

Numbers, letters (English and Greek), the signs `+ − ± ∓ × ⋅ ÷ /` and `= ≠
< > ≤ ≥`, the signs of set notation `∪ ∩ ∖ ∈ ∋ ⊂ ⊃ ⊆ ⊇` with their
negations and `∅`, the quantifiers `∀ ∃ ∃!`, the signs of logic `∧ ∨ ∼ ¬` (`¬` has no symbol in Nemeth), `≡ ≈ ≅ ≃ ∝ ∥ ⟂ ≪ ≫ ∴ ∵` and most of their negations, arrows such as `→`, `⇔`, `↗`, and `⇌`, the vertical bars that mean "such that", "divides", "given", and "evaluated at", primes, the factorial sign, the marks of punctuation `, : ; . ?`, quotation marks `“ ” ‘ ’ « »`, the dashes `– —`, ratio and proportion `∶ ∷`, the ellipsis, twenty-three function names such as `sin` and `lim`, words and abbreviations such as units, parentheses, brackets, braces, absolute values, double vertical bars, blanks and question marks that stand for something left out (`3+?=7`), fractions, binomial coefficients, radicals with and without an index, superscripts and subscripts on either side, bars, hats, dots, arrows, braces, and anything else directly over or under an expression, limits, sums, products, integrals, `∞ ∂ ∇`, percent signs, angles, shapes such as `△` and `□`, whether they name something (`△ABC`) or stand for something left out (`2+□=5`), any nesting of these, and unfinished forms of all of them.

Letters can be in bold, double-struck, script, Fraktur, or sans-serif type, Greek letters in bold, and numerals in bold, double-struck, or sans-serif type. Matrices, determinants, cases, and aligned equations are read and written in print, so Word to LaTeX works. In braille, those with brackets, bars, or a brace around them are laid out on several lines, one for each row; that is new, and will not be called supported until the code books' examples can be in the tests. Others are left out of the braille, and reported. That is all. There are no words in a typeface. UEB covers a little less than Nemeth: it contracts 160 words, spells the others out, and does not read others that are contracted, and it reports and leaves out the few marks it has no sign for, such as a horizontal brace or a star. [`docs/coverage.md`](https://github.com/accessware/mathbridge/blob/main/docs/coverage.md) is the exact statement of the subset, and [`docs/limitations.md`](https://github.com/accessware/mathbridge/blob/main/docs/limitations.md) lists what is missing or uncertain.

## Examples

The same expression in five of the seven notations (the braille is shown as Unicode braille and, in parentheses, as ASCII braille):

| LaTeX | AsciiMath | Nemeth | UEB | MathML |
|---|---|---|---|---|
| `\frac{1}{2}` | `1/2` | `⠹⠂⠌⠆⠼` (`?1/2#`) | `⠼⠁⠌⠃` (`#a/b`) | `<mfrac><mn>1</mn><mn>2</mn></mfrac>` |
| `x^2+1` | `x^2+1` | `⠭⠘⠆⠐⠬⠂` (`x^2"+1`) | `⠭⠰⠔⠼⠃⠐⠖⠼⠁` (`x;9#b"6#a`) | `<msup><mi>x</mi><mn>2</mn></msup><mo>+</mo><mn>1</mn>` |
| `\sqrt[3]{x}` | `root(3)(x)` | `⠣⠒⠜⠭⠻` (`<3>x]`) | `⠰⠰⠩⠔⠼⠉⠭⠬` (`;;%9#cx+`) | `<mroot><mi>x</mi><mn>3</mn></mroot>` |
| `\sum_{k=1}^nk` | `sum_(k=1)^n k` | `⠐⠨⠠⠎⠩⠅⠀⠨⠅⠀⠼⠂⠣⠝⠻⠅` (`".,s%k .k #1<n]k`) | `⠠⠨⠎⠨⠢⠰⠣⠅⠐⠶⠼⠁⠜⠨⠔⠝⠅` (`,.s.5;<k"7#a>.9nk`) | (long) |
| `x=\frac{-b\pm\sqrt{b^2-4ac}}{2a}` | `x=(-b+-sqrt(b^2-4ac))/(2a)` | `⠭⠀⠨⠅⠀⠹⠤⠃⠬⠤⠜⠃⠘⠆⠐⠤⠲⠁⠉⠻⠌⠆⠁⠼` | `⠰⠭⠀⠐⠶⠀⠰⠰⠷⠐⠤⠃⠸⠖⠩⠃⠔⠼⠃⠐⠤⠼⠙⠰⠁⠉⠬⠨⠌⠼⠃⠰⠁⠾` | (long) |

A fraction typed in Nemeth one cell at a time, with the LaTeX after each cell (the output of `mathbridge prefixes`):

```text
⠹  =>  \frac{}{}  (incomplete)
⠹⠂  =>  \frac{1}{}  (incomplete)
⠹⠂⠌  =>  \frac{1}{}  (incomplete)
⠹⠂⠌⠜  =>  \frac{1}{\sqrt{}}  (incomplete, ambiguous)
⠹⠂⠌⠜⠭  =>  \frac{1}{\sqrt{x}}  (incomplete, ambiguous)
⠹⠂⠌⠜⠭⠻  =>  \frac{1}{\sqrt{x}}  (incomplete)
⠹⠂⠌⠜⠭⠻⠼  =>  \frac{1}{\sqrt{x}}  (complete)
```

(The LaTeX has its braces closed so that it can be typeset; an option leaves it exactly as far as the braille has got. "Ambiguous" is there because a radical sign with nothing to end it is also how Nemeth writes a radical sign printed without a bar.)

Input with something wrong is translated as far as it can be, and reported:

```text
$ mathbridge translate --from latex --to nemeth --ascii 'a+b)'
a+b)
malformed at 3..4: this ")" closes nothing

$ mathbridge translate --from latex --to nemeth --ascii '\oiint x'
x
unsupported at 0..6: the command \oiint is not supported
unsupported at 0..6: "\oiint" was not understood as latex and was left out of the braille
```

## Using the library

The library is on crates.io as [`mathbridge`](https://crates.io/crates/mathbridge), and needs Rust 1.95 or later:

```text
cargo add mathbridge
```

```rust
use mathbridge::{translate, Affinity, DiagnosticClass, Notation, Options};

let options = Options::default();

// A complete expression.
let t = translate(r"\frac{1}{2}", Notation::Latex, Notation::Nemeth, &options);
assert_eq!(t.text(), "⠹⠂⠌⠆⠼");
assert!(t.is_clean());

// Half-typed braille still translates, and says what is missing.
let t = translate("⠹⠂⠌", Notation::Nemeth, Notation::Latex, &options);
assert_eq!(t.text(), r"\frac{1}{}");
assert!(t.diagnostics().all(|d| d.class() == DiagnosticClass::Incomplete));

// Where is the end of the braille, in the LaTeX? Inside the empty
// denominator. (Offsets are UTF-8 bytes; a braille cell is three.)
let cursor = t.to_target(9, Affinity::Before).unwrap();
assert_eq!(cursor.offset, 9);
```

There is a stateless interface (`parse`, `render`, and `translate`) and a stateful one (`Session`, which holds a text, applies edits to it, and reparses). Two runnable examples show both:

```text
cargo run -p mathbridge --example translate
cargo run -p mathbridge --example typing
```

The library has no dependencies and forbids unsafe code.

Each notation is a feature, and all seven are on by default. A program that needs only some of them can leave the rest out of its build, which makes it smaller:

```toml
mathbridge = { git = "https://github.com/accessware/mathbridge", default-features = false, features = ["latex", "nemeth", "ueb"] }
```

A notation that is left out is reported as unsupported. The web page has all seven, and its WebAssembly is about 870 KB; with only LaTeX, Nemeth, and UEB it would be about 620 KB.

### From JavaScript, Python, Swift, and Kotlin

`bindings/python` is a Python module, `mathbridge`, on PyPI as `mathbridge-py`, with the same translation and the same two-sided editing, and offsets counted in characters as Python counts them. One build works with every Python from 3.9 on, 32-bit or 64-bit, so an NVDA add-on can use it. See its [README](https://github.com/accessware/mathbridge/blob/main/bindings/python/README.md).

`bindings/uniffi` offers the same to Swift and Kotlin, through UniFFI, with offsets in UTF-16 units. See [bindings/README.md](https://github.com/accessware/mathbridge/blob/main/bindings/README.md).

`bindings/js` is an npm package, `mathbridge`: one ES module with the WebAssembly inside, so it needs no bundler setting and nothing started before it is used, in browsers, Node, Deno, and Bun. A page can import it only when braille is wanted. See its [README](https://github.com/accessware/mathbridge/blob/main/bindings/js/README.md).

## The command-line tool

The tool is on crates.io as [`mathbridge-cli`](https://crates.io/crates/mathbridge-cli), and installs a command called `mathbridge`:

```text
cargo install mathbridge-cli
mathbridge help
```

From a clone of the repository, `cargo run -p mathbridge-cli -- help` does the same.

- `mathbridge translate --from latex --to nemeth '\frac{1}{2}'` writes the translation, with diagnostics on standard error. With `--strict`, it exits with 1 when there are any, so that a script can tell.
- `mathbridge inspect --from nemeth --to latex '⠹⠂⠌⠆⠼'` shows how the input was read: the tree, the diagnostics, every segment of the text and what it belongs to, the translation, and where each cursor position goes.
- `mathbridge prefixes --from latex --to nemeth '\sqrt{x^2+1}'` translates the text as it would be typed, one more character each time.
- `mathbridge edit --from latex --to nemeth` is an interactive demonstration: a small line-oriented editor in which you insert and delete text, move a cursor, and see the translation and the cursor's position in it after every change. It reads and writes plain lines and does not take over the terminal.

Braille is read as Unicode braille or ASCII braille, whichever the text is, and `--ascii` writes ASCII braille. `--grade1` says that the UEB is in grade 1 mode already, so that it needs no grade 1 indicators of its own. A matrix takes several lines of braille; `--no-tables` leaves it out, so that the output is always one line.

`omml` is Office Math: the `<m:oMath>` element that Word keeps an equation in. The library reads and writes that element, and not `.docx` files.

## How it is built

Each notation has its own parser and its own renderer, and they meet in a shared tree that records notation (what is written and how it is laid out), not meaning. Unfinished constructs are unfinished in the tree. Each parser and renderer also cuts its text into segments tied to tree nodes; pairing the segments of two texts gives the source map. Adding a notation means adding a module with a parser and a renderer.

Braille is written and read by explicit code in which each rule cites the rule of the code it implements. The symbol tables are data; the contextual rules are not, because the rule for writing an indicator is not the rule for reading one.

[`docs/architecture.md`](https://github.com/accessware/mathbridge/blob/main/docs/architecture.md) explains the design and the alternatives that were considered.

## Testing

```text
cargo test
```

- Against the code books. 547 examples and parts of examples from *The Nemeth Braille Code for Mathematics and Science Notation 2022* must be written exactly as the book writes them and read back exactly, and so must 18 signs that stand on their own. Another 62 that fall outside the subset or have a second reading must be reported the intended way. The same goes for UEB and 154 examples from ICEB's *Guidelines for Technical Material* and from BANA's guidance, with 3 more that have a second reading and 16 outside the subset. `docs/coverage.md` lists the examples behind each rule.
- Against AsciiMath's own documentation. The tables, special cases, and grammar of <https://asciimath.org> are tests, with what they leave open settled by reading the reference implementation. Its output was then compared with this library's reading of some 20,000 expressions; `docs/comparisons.md` gives the result.
- Against the standard for Office Math. Examples from section 22.1 of ECMA-376 are tests, and what the library writes is checked with the validator in Microsoft's Open XML SDK (`tools/omml-check`). That shows that the XML is well made. Nobody has yet looked at it in Word.
- Against the note that defines UnicodeMath. Examples from each section of Unicode Technical Note 28 are tests. Nobody has yet compared them with what Word builds from them.
- Unfinished and damaged input. Every prefix, every suffix, every single deletion, and every single insertion of representative expressions in each notation, plus generated and arbitrary text, must parse without a panic, lose nothing, and produce valid trees and maps.
- Fuzzing. The targets in `fuzz/` check the same things, for text that changes with an eye to what code it reaches. See [`fuzz/README.md`](https://github.com/accessware/mathbridge/blob/main/fuzz/README.md).
- Round trips, golden translations, and source mapping, each stating what kind of equivalence it checks.
- Against MathCAT. `tools/mathcat-diff` compares this library's braille with [MathCAT](https://github.com/daisy/MathCAT)'s for the same expressions. In Nemeth they agree on 533 of 662. Of the 129 differences, 124 are the book's own examples, and there the book agrees with this library. In UEB they agree on 552 of 718, and on 145 of the 154 published examples compared; most of the differences are places where the rules leave a choice. `docs/comparisons.md` describes them all. The tool is a separate workspace so that MathCAT is never a dependency of the library.

Formatting uses nightly rustfmt (`cargo +nightly fmt --all`), and `cargo clippy --all-targets` is expected to be clean. Continuous integration runs all of this on Linux, macOS, and Windows, and compiles the library for WebAssembly, Android, and iOS.

## Documentation

- [`docs/architecture.md`](https://github.com/accessware/mathbridge/blob/main/docs/architecture.md): the design, and why.
- [`docs/history.md`](https://github.com/accessware/mathbridge/blob/main/docs/history.md): what adding each notation showed about the design.
- [`docs/coverage.md`](https://github.com/accessware/mathbridge/blob/main/docs/coverage.md): what is supported, rule by rule, and the tests behind it.
- [`docs/comparisons.md`](https://github.com/accessware/mathbridge/blob/main/docs/comparisons.md): how the output compares with MathCAT's and with `ASCIIMathML.js`.
- [`docs/limitations.md`](https://github.com/accessware/mathbridge/blob/main/docs/limitations.md): what is missing, and where the library's behaviour is a judgement.
- [`docs/research.md`](https://github.com/accessware/mathbridge/blob/main/docs/research.md): the specifications, the existing systems, the libraries considered, and their licences.
- [`docs/roadmap.md`](https://github.com/accessware/mathbridge/blob/main/docs/roadmap.md): what might come next.
- [`CHANGELOG.md`](https://github.com/accessware/mathbridge/blob/main/CHANGELOG.md): what changed from one version to the next.

## Licence

The code and documentation are under the [MIT licence](https://github.com/accessware/mathbridge/blob/main/LICENSE).

Third-party material. The test files `crates/mathbridge/tests/support/code_book.rs` and `crates/mathbridge/tests/nemeth_spec.rs` quote individual examples from *The Nemeth Braille Code for Mathematics and Science Notation 2022*, © 2022 The Braille Authority of North America, each cited by its number. Those examples are BANA's, are quoted to check this software against the code, and are not covered by the MIT licence; BANA's notice on the book is "This material may be duplicated, but not altered or sold." The book itself is available from
<https://www.brailleauthority.org/nemeth-code>. See
[`docs/research.md`](https://github.com/accessware/mathbridge/blob/main/docs/research.md) for the reasoning.

`crates/mathbridge/tests/support/ueb_book.rs` in the same way quotes examples from the International Council on English Braille's *Guidelines for Technical Material* and from BANA's 2026 guidance on UEB mathematics. Those are theirs and are not covered by the MIT licence either. *The Rules of Unified English Braille*, third edition, © 2024, is licensed under CC BY-NC-ND 2.5 AU; its rules are cited by number, and its examples were taken out of the tests until ICEB says whether they may be quoted.

MathBridge is not affiliated with or endorsed by the Braille Authority of North America, the International Council on English Braille, the MathCAT project, Desmos, or Microsoft.
