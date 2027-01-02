# Changelog

What changed from one version to the next, for those who use the library, the command-line tool, or the bindings. From 0.2.0 on, all of them have the same version: the library and the tool on crates.io, `mathbridge-py` on PyPI, and `mathbridge` on npm.

Before 1.0, a new minor version (0.2, 0.3) can break code that uses the library.

## Unreleased

### Added

- Matrices, determinants, cases, and aligned equations, in print. LaTeX's environments (`pmatrix`, `cases`, `array`, `aligned`, and the rest of `amsmath`'s), `<mtable>`, AsciiMath's `[[a,b],[c,d]]`, Office Math's `<m:m>` and `<m:eqArr>`, and UnicodeMath's `■`, `█`, `Ⓒ`, and their like are read, and each can be written in the others. They were reported and kept as they were written.
- Matrices, determinants, cases, and systems of equations in Nemeth and UEB, if they have brackets, bars, or a brace around them. Each row is on a line of its own, with enlarged grouping signs, and is read back from that. This is a draft: it follows the rules, but is not called supported until the code books' examples can be in the tests. Aligned equations with nothing around them, and a matrix in a fraction, a radical, a superscript, or another matrix, are left out and reported.
- `NemethOptions::tables` and `UebOptions::tables`, which keep braille on one line with `Tables::LeaveOut`. In the bindings that is the setting `leave_out_tables` (`leaveOutTables` in JavaScript, Swift, and Kotlin), and on the command line `--no-tables`.
- `NodeKind::Table`, with `Slot::Cell`, `tree::Column`, and `tree::Align`, and `TreeBuilder::table` to build one.

### Breaking: what is written

- Braille can have line breaks in it, for a matrix or cases. For it to be read, show each line from its first cell on, in cells of one width, and do not wrap it. Code that needs one line can set `Tables::LeaveOut`. In a document, the codes have a blank line before and after such an arrangement, which is left to the caller.

### Changed: what is read

- In Nemeth and UEB, `(#1 #2)` and `"<#a #b">` are matrices with one row. The space was reported and passed over.
- In AsciiMath, `([n],[k])` is a column vector. It was read as a binomial coefficient, which `((n),(k))` still is.
- In AsciiMath, brackets that make a matrix are kept where brackets would only group: `([a],[b])/2` and `sqrt([a],[b])`.

### Fixed

- `\pmatrix` in UnicodeMath stood for the wrong character.

## 0.2.0, 2026-12-30

The first version with breaking changes. They were collected so that there is one such release and not several. Code that uses the Python or the npm package goes on working, but what they write and report changes as the library's does.

### Breaking: the library's interface

- What a source map depends on is read through methods and cannot be changed. `Parsed` has `source()`, `tree()`, and `segments()`; `Rendered` has `text()`, `into_text()`, and `segments()`; `Translation` has `parsed()`, `rendered()`, `map()`, and `into_parts()`, and is made with `Translation::new`. These were public fields. `Parsed::diagnostics` and `Rendered::diagnostics` still are.
- The number of a `NodeId` is read with `index()`, and an id cannot be made up.
- The public structs, and the enums that may grow, are `#[non_exhaustive]`. A `match` on `NodeKind`, `Slot`, `DiagnosticClass`, and others needs a `_` arm. Options are set on a default value: `let mut options = Options::default(); options.ueb.grade1 = true;`.
- `TreeBuilder::scripts` takes a `SubSup`, and `TreeBuilder::modified` an `UnderOver`, in place of two `Option`s, so that a node with nothing on either side cannot be asked for.
- `Node::children()` gives an iterator, not a `Vec`.
- There is a new kind of node, `NodeKind::Stack`, with `Slot::Upper` and `Slot::Lower`: one thing over another with no line, as in a binomial coefficient.
- An `Edit` whose range ends before it begins gives `EditError::Reversed`. It gave `OutOfRange`.
- No longer public: `Cell::ascii`, which panicked on a byte that is not braille (`Cell::from_ascii` does not), `SourceMap::new`, `NodeIds`, and the helper functions of `symbols`.

### Breaking: diagnostics

- `ReadOtherwise`, which says that the output will be read as something else, is of the class `Unsupported`. It was `Ambiguous`, which is for input that has two readings.
- A vertical bar whose partner may still come has a code of its own, `BarMayOpen`. It was `AmbiguousSymbol`.
- Braille that mixes Unicode and ASCII braille is reported as `MixedBraille`. It was `InvalidCharacter`.
- Messages quote what was written as it was written, with one backslash and not two. As before, match on codes and not on messages.

### Breaking: what is read

- A point after a numeral at the very end of the input is a full stop in every print notation, and is reported. It was a decimal point in LaTeX, AsciiMath, and Office Math. With an empty group after it (`3.{}`, `3.{::}`, `3.〖〗`) it is a decimal point, and one is written so.
- Braille is read a character at a time, as Unicode or ASCII braille, unless the options say which it is. One Unicode cell in ASCII braille made all of the rest invalid.
- Binomial coefficients are read in every notation, as `NodeKind::Stack`: `\binom`, `\genfrac` with no line, `<mfrac linethickness="0">`, Office Math's fraction with no bar, `¦` in UnicodeMath, and `((n),(k))` in AsciiMath.
- Floor and ceiling brackets are delimiters, and `&` is a sign.
- `mod` is a function name in every notation.
- `\mathit`, `\mathtt`, and AsciiMath's `mathit` and `tt` are read as plain letters or as a word. `\mathtt` and `tt` are reported.
- `mathvariant="bold-fraktur"`, `bold-script`, and `bold-sans-serif` are read as the typeface without the bold, and reported. They were plain letters.
- Primes and degree signs go on the same thing in MathML and Office Math.
- A LaTeX environment, such as `pmatrix`, is one thing that was not understood, from its `\begin` to its `\end`. The letters of its name and of its cells went into the braille. `equation`, `equation*`, `displaymath`, and `math` are passed over around the whole input, as `$` is.
- In LaTeX, `\label` is passed over with its name, as are `\nonumber` and `\notag`, and `\tag` is one thing that was not understood, with what is in its braces. The letters of a label or a tag went into the braille.

### Breaking: what is written

- `<merror>` in MathML says which notation its text is in, with `data-notation`, and is read back as that.
- Words with a slash between them are one text in print: `\text{km/h}`, and not `\text{km}/\text{h}`.

### Added

- `\operatorname`, `\pmod`, `\bmod`, `\mod`, `\lfloor`, `\lceil`, and `\&` in LaTeX.
- The characters that are scripts or fractions, such as `²`, `₁`, and `½`, in every print notation.
- What is in a text besides words is read as the notation it is, and written in braille, where the whole text was left out before: numerals, ordinals, ranges, units with exponents, chemical formulas, brackets, degree signs, and signs such as `=` and `-`.
- Every name that HTML and MathML have for a character the library has, such as `&infin;` and `&sum;`.
- The limits of a pasted `∑`, `∏`, and the like go over and under it, as those of `\sum` do.
- Word's form of "evaluated at" in Office Math.
- `DiagnosticCode::name()`, which is stable, and `DiagnosticCode::ALL`.
- `mathbridge::options`, which has the options of every notation, whichever features are on.
- `Linked::translation`.
- The command-line tool has `--strict`, to exit with 1 when anything is reported.
- In the bindings, an `Editor` can change the notation of one side and keep the text of the other: `set_notation` in Python, `setNotation` in JavaScript, Swift, and Kotlin.
- In the bindings, a `Translation` can say what a selection in one text is in the other: `target_ranges` and `source_ranges` in Python, `targetRanges` and `sourceRanges` in the others. In Rust, that is `target_spans` and `source_spans` of its `map()`, as before.

### Fixed

- A tree built by hand and nested thousands deep overflowed the stack when it was written. It is refused, and reported.
- MathML and Office Math output is well-formed XML for any input.
- An edit to one of two linked texts rewrites the other as a whole about half as often in homework-like expressions, and moving the cursor no longer translates the expression again.
- Words that begin or end with a function name, such as "cousin" and "limit", are read as words in braille.
- Runs of commas before a letter in Nemeth, and the tool's `inspect`, take time in proportion to the input.
- Output that will be read as something else is reported in unfinished expressions too, and in Nemeth where something else was left out, and the report says what will be read.
- In Python, an offset below zero, or too large to count with, raises `MathBridgeError`, as the documentation says. It raised `OverflowError`.
- The command-line tool stops quietly when its output is closed, and its editor puts the cursor after what was typed.

## 0.1.1, 2026-12-18

- The README on crates.io has full links.
- A pair of double bars after a single bar is written in LaTeX as `\lVert` and `\rVert`.

## 0.1.0, 2026-12-18

The first version on crates.io. The first versions of the Python package, `mathbridge-py`, and of the npm package, `mathbridge`, which are also 0.1.0, go with 0.1.1 of the library.
