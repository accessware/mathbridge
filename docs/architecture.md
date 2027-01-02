# Architecture

This document describes how MathBridge is built, why it is built that way, and which alternatives were considered and set aside. It describes the code as it is; the code's own documentation comments are the detailed reference.

MathBridge is experimental. Nothing here is a promise of stability.

## Contents

1. [Goals that shaped the design](#goals-that-shaped-the-design)
2. [Overview](#overview)
3. [The notation tree](#the-notation-tree)
4. [Segments: the lossless layer](#segments-the-lossless-layer)
5. [Source mapping](#source-mapping)
6. [Diagnostics](#diagnostics)
7. [The notations](#the-notations)
8. [Adding a notation](#adding-a-notation)
9. [Editing sessions](#editing-sessions)
10. [Limits and safety](#limits-and-safety)
11. [Equivalence](#equivalence)
12. [Alternatives considered](#alternatives-considered)
13. [Dependencies](#dependencies)

## Goals that shaped the design

Four requirements decided most of the architecture.

- Input is usually unfinished. A person typing braille or LaTeX passes through many states that are not yet valid. Every one of those states has to produce a useful translation, and none of them may lose what was typed.
- Positions must carry across notations. A cursor in the braille has to be placeable in the LaTeX and the other way round, including next to indicators and delimiters that exist on one side only.
- Braille correctness comes before breadth. Every braille rule in the code has to be traceable to its rulebook, so the rules are written as explicit, commented code that can be read next to the rule, not derived from a generic engine.
- It has to run anywhere. No unsafe code, no dependencies in the library, no reliance on an operating system service, a JavaScript runtime, or an external program.

## Overview

```text
            parse                     render
  text A  --------->  Parsed  ---------------->  Rendered  (text B)
                     - tree                      - text
                     - segments of A             - segments of B
                     - diagnostics               - diagnostics
                          \                         /
                           \------ SourceMap ------/
                         pairs segments of A and B that
                         write the same part of the same node
```

Each notation is a module in `notations/` with two entry points: `parse(&str, &Options) -> Parsed` and `render(&Node, &Options) -> Rendered`. The notation modules do not refer to each other. What they share is the tree (`tree.rs`), the segment and source-map types (`map.rs`), the diagnostic types (`diag.rs`), the helpers that collect segments and diagnostics while parsing and rendering (`sink.rs`), the comparison of what was written with what it reads back as (`notations/read_back.rs`), and what has to be decided alike in every notation: the classes of the operator characters (`symbols.rs`), words (`words.rs`), typefaces (`faces.rs`), what is over and under something (`modified.rs`), which vertical bars are a pair (`bars.rs`), and a few smaller files like these. The cells of the letters, which Nemeth and UEB have in common, are in `letters.rs`, and MathML and Office Math share an XML tokenizer (`xml.rs`).

Because they do not refer to each other, each notation can be a Cargo feature, and `parse` and `render` are the only places that name them all. A notation whose feature is off is not compiled; reading it keeps the input whole as one unknown node, writing it gives nothing, and both report it as unsupported. The settings of every notation stay in `Options` in every build (`notations/options.rs`), and their types can be named from `mathbridge::options`, so that code which sets them compiles whatever features it is built with. The XML reader is built only with MathML or Office Math.

Translation is `parse`, then `render`, then pairing the two segment lists. There is no translation code for any particular pair of notations.

The public API has two layers over the same machinery:

- Stateless: `parse`, `render`, `translate`.
- Stateful: `Session`, which owns a source text, applies `Edit`s to it, and reparses.

## The notation tree

The tree records what is written, not what it means. It has thirteen kinds of node:

| Kind | What it is |
|---|---|
| `Row` | Items written one after another. |
| `Number` | A numeral, as its characters. |
| `Identifier` | A letter (or, from MathML, a name). A letter in a typeface is Unicode's mathematical letter for it, `𝐯` or `ℝ`, so the face goes wherever the letter does and no node needs a field for it. |
| `Text` | Words or abbreviations, as printed, with single spaces between them. |
| `Operator` | A sign of operation or comparison, or a delimiter with no partner. |
| `Group` | An opening delimiter, a body, and a closing delimiter if there is one. |
| `Fraction` | A numerator, a denominator if there is one yet, and whether it was closed. |
| `Stack` | One thing over another with no line between them: what is above, what is below if there is anything yet, and whether it was closed. A binomial coefficient is a `Group` in parentheses with only this in it. |
| `Table` | Rows of cells, each cell a `Row`; the columns, each with where in it its cells are and whether a line follows it; and whether it was closed. Brackets around one are a `Group` with only this in it, and cases are one with a brace on the left and a right delimiter that prints nothing. Rows are as long as they were written, since filling them up could make a tree far larger than its source. |
| `Radical` | An optional index, a radicand, and whether it was closed. |
| `Scripts` | A base with a subscript, a superscript, or both, and which of them is still open, if one is. An empty base means scripts on the left of the next item in the row. |
| `Modified` | A base with something directly under it, over it, or both, and which part of it is still open, if one is. |
| `Unknown` | Input that was not understood, kept as its original text with the notation it came from. |

One thing in it runs against what Unicode says. A single vertical bar is one of two operators. U+2223, which Unicode names DIVIDES, is the bar that means "such that", because that is what `\mid` and MathML give for a bar spaced as a relation. The ASCII `|` is the bar that means "divides" or "given". `symbols::SUCH_THAT` and `symbols::BAR` say so, and `bars.rs` decides which one a bar in print is.

Three properties matter.

It models notation. `x^2` is "a base with something raised after it", not "x squared". There is no node for multiplication, function application, or a derivative. The tree is deliberately close to the token and layout elements of Presentation MathML, because that vocabulary is the one all the notations share. A semantic tree would need to guess meaning that the notations do not carry (is `f(x)` a product?), and the guess would have to be undone to write braille, which is itself presentational.

Incompleteness is in the tree. A group has `close: None` until its closing delimiter is typed. A fraction has `denominator: None` before its fraction line, `Some(empty row)` after the line, and `closed: false` until its end. A script that was enclosed and not finished (`x^{a+`) is named in the `open` field of its node. This is what lets a renderer write `⠹⠂⠌` for `\frac{1}{` and not have to invent or drop anything. A separate pass (`analysis.rs`) turns the gaps in the tree into `Incomplete` diagnostics, so every notation reports them the same way.

Every node has an id. Ids are how text is tied to the tree (see the next section). They are assigned by the parser and mean nothing outside one parse.

The tree's invariants (`Node::check_invariants`) are checked by the tests after every parse: the root is a row, the parts of a fraction, radical, group, and script are rows, a script's base is not a one-item row, and ids are unique.

What is over and under an expression can be said in several ways: MathML may nest `<mover>` in `<munder>` or use `<munderover>`, LaTeX nests commands in either order, and Nemeth counts layers outward. `modified.rs` gives each print one tree. The nearest thing over and the nearest thing under are in the same node, what is farther out is in a node around that one, and bars next to each other are one modifier. Every parser builds these nodes through it.

## Segments: the lossless layer

A parser cuts its whole input into segments: consecutive spans that between them cover every byte exactly once. Each segment names the tree node it belongs to and the part of that node it writes:

| Part | Example |
|---|---|
| `Atom` | The whole text of a letter or sign: `\alpha`, `⠨⠁`, the `x` in `<mi>x</mi>`. |
| `Char(n)` | The nth character of a numeral. Numerals map digit by digit. |
| `Open` | `(`, `\frac`, `⠹`, `<mfrac>`. |
| `Close` | `)`, the last `}` of `\frac{}{}`, `⠼`, `</mfrac>`. |
| `Before(slot)` | What introduces a child: `^`, a level indicator, the fraction line, the `{` before a denominator. |
| `After(slot)` | What ends a child, where a notation has such a thing: the `}` after a numerator. |
| `Extra` | Text with no counterpart elsewhere: spaces, the numeric indicator, a baseline indicator, the tags around a MathML token. |

A renderer does the same for its output. So for any parse or rendering:

- concatenating the segment texts gives back the text exactly, and
- every character can say which node it belongs to and what role it plays.

This is the layer that guarantees nothing typed is ever lost. It does the job a concrete syntax tree would do, without a second tree (see [Alternatives considered](#alternatives-considered)).

## Source mapping

Two segments, one in the source and one in the target, correspond when they have the same node id and the same part. `SourceMap` is that pairing and nothing else; no offset arithmetic is involved. The consequences are the ones the problem demands:

- Unmappable text. A segment may have no counterpart: the Nemeth numeric indicator has none in LaTeX, and a LaTeX brace has none in Nemeth.
- One to many. The boundary between two source segments can correspond to a stretch of target text, when the target has segments between them that the source lacks. In `x^2+1` the position after `2` corresponds, in `⠭⠘⠆⠐⠬⠂`, to both sides of the baseline indicator `⠐`.
- Reordering. LaTeX allows `x^2_1`; Nemeth writes the subscript first. Pairing by node and part is indifferent to order.

Mapping a position (`SourceMap::to_target`, `to_source`) takes an affinity: whether the cursor belongs to the character before it or the one after. Affinity chooses the end of a one-to-many stretch. The result carries a `MapKind` saying how it was reached:

| Kind | Meaning |
|---|---|
| `Exact` | The position is an end of a segment with a counterpart; the result is the same end of the counterpart. |
| `Interior` | The position was inside an indivisible symbol such as `\alpha`; the result is the nearer end of its counterpart. |
| `Snapped` | The position touched only text with no counterpart; the result is the edge of the nearest text that has one. |
| `Unmapped` | Nothing corresponds; the result is a safe default. |

A mapped offset is always on a character boundary of the other text, for every input. The tests check that for every position of every test input.

### Offset units

All offsets in the API are UTF-8 byte offsets, because that is what Rust strings index by. `text::convert_offset` converts to and from UTF-16 code units (for editors and web views) and Unicode scalar values (which, for braille text, are cells). A conversion or an edit given an offset inside a character is refused. The source map has no error for that case: it treats the offset as lying inside an indivisible symbol, and answers with a character boundary and a kind that is not `Exact`.

## Diagnostics

Parsing and rendering never fail; they report. A `Diagnostic` has a code, a message, a span or a node, and sometimes a list of alternative readings. Each code belongs to one of four classes, which is the distinction an editor needs:

| Class | Meaning | Example |
|---|---|---|
| `Incomplete` | Correct so far; something is still to come. | `\frac{1}{`, `x^`, a lone numeric indicator. |
| `Ambiguous` | The input has more than one reading and one was chosen. | A Nemeth radical sign with no termination indicator yet. |
| `Unsupported` | Valid notation outside the supported subset, or output that will be read as something else. | `<menclose>`, a Nemeth arrow with a hook, `\cancel`; `=` alone in Nemeth, which reads as kappa. |
| `Malformed` | The notation's own rules are broken. | A closing parenthesis with nothing to close, a closing indicator at the wrong level. |

Diagnostics come from three places: the parser (things only it can see, such as a misplaced indicator), the shared tree analysis (missing parts and operands), and the renderer (things the target notation cannot write, class `Unsupported`, code `NotRepresentable`; and, from reading back what it wrote, things that will be read as something else, class `Unsupported`, code `ReadOtherwise`: the output is not faithful, and that is the library's shortcoming, not the input's). A renderer that leaves something out always says so.

The number of diagnostics from one parse or rendering is capped (256), so hostile input cannot make the list grow with the input.

## The notations

The files named here are in `src/notations/`. The modules that the notations share are in `src/` itself, except `read_back.rs`, which checks what each of them writes.

### LaTeX

`latex/parser.rs` is a recursive-descent parser that reads tokens as it goes. Braces bound everything, as in TeX. Parentheses and brackets are only characters to TeX, but they are notation, so the parser pairs them into `Group` nodes; one that is never closed stays open in the tree. An argument without braces takes one token, as in TeX (`\frac12`, `x^12`).

`latex/render.rs` is a tree walk. By default it writes the closing braces of unfinished structures, so its output is always loadable LaTeX (`\frac{1}{}`); `Unclosed::AsTyped` leaves them off.

The command table is data (`latex.rs`).

### AsciiMath

`asciimath/lexer.rs` takes the longest name in the table (`asciimath.rs`) that fits. `asciimath/parser.rs` follows the published grammar: simple expressions, those with scripts, and fractions of those. Brackets are read as a `Group` first, and the group is undone if it turns out to be an argument or a part of a fraction, since the line in `(a+b)/c` comes after what is over it. Its segments are then given to the fraction.

`asciimath/render.rs` is a tree walk with one addition. AsciiMath has no mark for the end of a name, so the writer reads its last few symbols again with the lexer, and puts a space where they would be cut differently.

### UnicodeMath

`unicodemath/lexer.rs` turns keywords, shorthands, and escaped characters into characters. The keywords (`unicodemath/keywords.rs`) are the note's appendix B, sorted for a binary search. `unicodemath/parser.rs` is recursive descent by the note's precedence: an element is an n-ary operator, a sign, or operands with fraction lines between them; an operand is factors; a factor is something with its scripts and marks. As in AsciiMath, brackets are read as a `Group` first, and the group is undone if it turns out to be all there is of a fraction's part, a script, or a radicand.

`unicodemath/render.rs` is a tree walk that puts a space wherever two operands would otherwise run together, and `〖 〗` around what would otherwise be taken apart.

### Presentation MathML

`xml.rs` is a small tokenizer for XML that never fails: markup cut off by the end of the input is a `Partial` token, and a `<` that begins nothing is a `Stray` one. It is not a conforming XML parser and does not try to be one.

`mathml/parser.rs` is recursive descent over the tokens. Two things do not fall out of the element structure. `<mrow>` has no printed form, so its children join the row they are in. And MathML has no element for a parenthesised group, so delimiters written as `<mo>` are paired within each row, including the common output of TeX converters in which a script is attached to the closing delimiter alone.

`mathml/render.rs` always writes well-formed MathML. A missing part is an empty `<mrow>`, because `<mfrac>` and the script elements require a fixed number of children; what was incomplete is in the diagnostics.

### Nemeth

Nemeth is the notation where the design matters most, because the same cell means different things in different places and because much of what is written is not content at all but indicators that follow from context.

`nemeth/symbols.rs` holds the symbol tables as data: letters, digits, signs of operation and comparison, and grouping signs. A sign is one entry that both directions use.

`nemeth/parser.rs` reads the cells from left to right with an explicit stack of open constructs. Where what a cell means depends on what follows, it looks ahead, and how far is limited, so that the time taken stays in proportion to the length. A recursive-descent parser fits badly: a level indicator does not open a bracketed region, it states which level is in effect from here on, and one indicator can end several scripts and begin others. The level in effect is the sequence of script frames on the stack. What a cell means is decided by what came before it (the numeric indicator and the closing fraction indicator are the same cell; so are the comparison sign "equals" and the Greek letter kappa after its indicator), and where the choice is a guess the parser says so with an `Ambiguous` diagnostic. `nemeth/parser.rs` holds the stack and the step that decides what each cell is; the files in `nemeth/parser/` read one kind of construct each, such as numerals, fractions, radicals, levels, comparison signs, function names, shapes, spaces, words, and quotation marks.

An expression with something over or under it is the one construct that is only known from its middle. Its first cell, dot 5, has two other uses. The parser notes where each dot 5 was. When a directly-over or directly-under indicator comes, what has been read since the right one becomes the base, and a frame is opened for what is over or under it (`nemeth/parser/modifiers.rs`). A bounded look ahead tells which dot 5 is meant and tells the directly-over indicator from the beginning of a radical's index, which is the same cell.

`nemeth/render.rs` works in two passes. The first walks the tree and produces a flat list of tokens, each tagged with the level it is written at. The second writes the cells and decides, between each pair of neighbouring tokens, which indicators the rules require: level indicators, the baseline indicator, the numeric indicator, the multipurpose indicator, the English-letter indicator, and the spaces around comparison signs. Deciding these between neighbours, after the structure is flat, is what keeps each rule in one place. The first pass is `nemeth/render/linearize.rs`, the second `nemeth/render/emit.rs`, and the tests that both use to decide spaces and to find what would be misread are in `nemeth/render/spacing.rs`.

The Nemeth renderer also reads back what it wrote, as the UEB one does (see below), and reports it if it would be read as something that prints differently.

The two directions are separate programs. They share the symbol tables and nothing else, because the contextual rules do not reverse mechanically: the rule that says when to write a numeric indicator is not the rule that says what dots 3-4-5-6 means when it is read.

Every rule in the reader and the writer cites its number in the code book, and `docs/coverage.md` lists the examples that test it.

### Matrices in braille

A matrix is the one thing in braille that takes several lines, and everything else here is written for one. `spatial.rs` keeps it so, for both codes.

To read, `find` goes through the lines once, looks for enlarged grouping signs under each other, and puts the cells in another order: all the lines of a matrix come together, where its first line is. The parser then reads one line of cells as it always does, and when it comes to such an area it reads the entries one by one. Each cell keeps its span in the source, so segments and cursors need nothing more, and a matrix beside another has pieces of its source on every line. `divide` finds the columns: where every row has a blank cell that is not one an entry needs. `spatial/read.rs` makes the tree, through a trait that each parser implements.

To write, the renderer flattens what is around the matrices, with only their signs in it, and each entry by itself. Each is written as an expression of its own. `lay_out` then pads the entries and puts them on lines. In UEB, whether everything is in a grade 1 passage is decided over all of it together.

If the lines would hold blank cells out of all proportion to what is written, as with a long matrix at the end of a very long line, the matrix is left out, so that the output stays in proportion to the input.

### UEB

UEB encloses things. A fraction has an opening and a closing indicator, and a level indicator applies to the next item, which is one symbol unless something encloses more. So `ueb/parser.rs` is recursive descent, and looks more like the LaTeX parser than the Nemeth one. `ueb/parser.rs` holds the reading of a row and what decides each symbol; the files in `ueb/parser/` read one kind of construct each: numerals, fractions and radicals, scripts, grouping, letters and function names, signs, things over and under, and words.

What is hard is grade 1 mode. Most of the indicators are contractions too (the superscript indicator is `in`), and an indicator has to say where the mathematical meaning is in force. The number and kind of those indicators depend on everything between two spaces, and then on how many such stretches need one. `ueb/render.rs` therefore works in two steps, as the Nemeth renderer does: the tree is flattened into signs (`ueb/render/linearize.rs`), and then the needs are counted and the indicators placed (`ueb/render/emit.rs`).

The renderer then reads its own output back. If that gives another tree, the output carries a `ReadOtherwise` diagnostic, of class `Unsupported`, since the output is then not faithful; if the reader had to guess, an `Ambiguous` one. The Nemeth renderer foresees each such case by itself, and the property tests kept finding ones it had missed. Reading back finds what this library's own reader would stumble on, wherever it compares. What a writer reported as left out is set aside, with whatever its neighbours were read as, and the rest is compared, so one report does not hide another. Braille is always compared. Print is compared where the tree is finished, or where the writer leaves what is unfinished open as it was typed (`Unclosed::AsTyped`); print closed for display, and a tree with something in it that was not understood, are not. The danger is that reading back would also cover for mistakes in the renderer, so the property tests require that generated trees come out with no such diagnostic, apart from the second readings the codes cannot avoid, and count the rest in Nemeth and UnicodeMath against ceilings that may only go down.

The reader always takes the mathematical meaning, since it reads nothing else, and reports where an indicator is missing.

### Office Math

`omml/parser.rs` is recursive descent over the same XML tokens. The structures of Word are elements whose parts have names, so most of it is a table of names. The rest is the text: Word divides it into runs by formatting and history, so the runs that follow one another are read as one text, which is then divided into numerals, letters, and signs.

`omml/render.rs` is a tree walk. Word's sum, integral, and function hold what they apply to, which neither print nor the tree shows. The writer ends a function's argument at the next sign, a sum's at the next plus, minus, or comparison, and an integral's at the next comparison (`argument_end`). A large operator with nothing after it is written as an ordinary sign, since Word's structure would ask for something to go there.

## Adding a notation

A new notation (another national braille code, for instance) needs:

1. A module in `notations/` with `parse` and `render`, its options struct, and its symbol tables.
2. A variant of `Notation`, and its lines in `lib.rs`: its name, its place in `Notation::ALL`, its options, and the two `match` expressions that dispatch on it.
3. Tests for it.

Nothing in the other notations should have to change. If the new notation has notation the tree cannot represent, the tree has to grow, and that is a change to shared code that every renderer then has to answer for (even if only by reporting `NotRepresentable`); see the roadmap for the cases already known.

Braille codes share `braille.rs` (cells, Unicode and ASCII braille) and `letters.rs`, but not rules: the codes differ in exactly the contextual rules that are hard to get right.

`docs/history.md` tells what adding UEB, and each notation after it, showed about this design.

### What the tree does not record yet

These are outside the subset in every notation, or are told only by a diagnostic:

- A radical's index, and a base in grouping indicators, that are cut off before they are closed. These are reported, but the tree does not record them.
- A function name with a capital (`Sin`).

## Editing sessions

`Session` holds the source text, applies edits (`insert`, `delete`, `replace`, with offsets validated against character boundaries), and reparses the whole text after each one. `Edit::transform_offset` carries a cursor position across an edit.

Reparsing everything is a deliberate choice. A single expression is tens or hundreds of bytes, the parsers and writers take time linear in the input (`tests/scaling.rs` holds them to it), and a full parse is far below anything a person could notice. Incremental reparsing would add the most intricate kind of state to the part of the system that most needs to be obviously correct. The session interface does not expose how the parse is obtained, so this can change without changing callers.

Node ids are not stable across reparses; callers should hold positions, not ids.

### Two texts of one expression

`Linked` holds two texts, in two notations, and carries an edit to either over to the other. Writing the other one anew each time would be simpler, and wrong for whoever wrote it: their spacing would go, `\dfrac` would become `\frac`, and `\boldsymbol{v}` would become `\mathbf{v}`. The translation of each text, and how the two go together, are worked out when they are first asked for and kept until an edit, so that a cursor can move through a long expression without either being done again.

So it merges. The edited text is translated as it was and as it is, and the difference between the two translations is made in the other text, as a three-way merge of their segments. Two segments match if they write the same part of the same kind of node, so `\dfrac` matches `\frac`. Where the edit touches something that is the author's own, there are several ways to merge, and they are tried in turn.

The merge knows nothing of any notation's grammar, and does not have to: each result is parsed, and passes only if it has nothing wrong or missing beyond what the author's text had and what the edit brings, and says the same as the new translation in one of the two notations, or translates, with nothing left out, to what reads as just what was typed. The last is for what a translation does not keep, such as `\text{C}` beside a letter `C`. What was typed and cannot be read counts for nothing there if the new translation leaves it out too. If a merge fails, it is tried once more with an indicator wherever braille was found to need one: `2x + 5` in UEB without its `2` has an `x` that stands alone. Of the ways that pass, the one used changes the author's text least, counting first what is not a space, so `10^{}` is chosen over `10^{{}}`. If none passes, the new translation replaces the text, and the caller is told.

`tests/homework.rs` measures this with another rule. Each homework expression has a cell inserted, deleted or replaced at every place in its braille, about 39,000 edits in all. A merge must change the LaTeX no more than writing it anew would, and must leave no doubled space where the author had none. No more than 34 of the edits may rewrite the text. A second test makes one edit at every place in either text, in each code with each print notation, about 53,000 in all, where the other text is spelled as an author might and a translation does not. No more than 28 of those may rewrite it.

An unfinished construct stays open on both sides, so print is written as typed here, and not with its braces closed.

## Limits and safety

- The library forbids unsafe code (`#![forbid(unsafe_code)]` through the workspace lints) and has no dependencies.
- No function in the public API panics on any input; the property tests exercise this with generated and arbitrary text.
- `Limits::max_depth` (64) bounds how deeply constructs may nest. Past it, input is kept as an unknown node and reported, not parsed further.
- `Limits::max_tree_height()` bounds the height of any tree a parser builds. Chains such as `{{x^2}^2}^2...` nest without opening a construct, so the parsers also check height before wrapping a node, and the code that creates nodes checks again as a backstop.
- `Limits::max_input_bytes` (1 MiB) bounds the input. Longer input is not truncated: the whole text becomes one unknown node with one diagnostic.
- The number of diagnostics is capped.
- The parsers' own recursion is bounded by `max_depth`. The methods of `Node`, and dropping or cloning a tree, recurse over the tree; that is bounded for any tree a parser returns. A tree built by hand through `TreeBuilder` can be made deeper than that. `render` measures the tree's height without recursing and refuses a tree taller than `max_tree_height` before anything walks it, and reports it; the tree's own methods do not guard against such a tree.

## Equivalence

"Round trip" means different things, and the tests say which one they check.

- Exact text. The same characters come back. This holds for Nemeth written by this library and read back and written again, and likewise for UEB, LaTeX, and MathML. It does not hold for arbitrary input: `x^{2}` comes back as `x^2`, and `\left( x \right)` as `(x)`.
- Structure. The same tree comes back (`Node::same_structure`, which ignores ids). This holds when a tree is written in a notation without any diagnostic and read back from it, and is what the property tests check. For a table it is but for what the notation does not show: empty cells at the end of a row, and in AsciiMath and UnicodeMath where in a column its cells are.
- Presentation. The two would print the same, though their trees differ. LaTeX `{ab}^2` and `ab^2` print identically; the tree keeps the braces' grouping, Nemeth has no way to write it and no need to, and what comes back from Nemeth is the second form. Two numerals written side by side print as one numeral and are read back as one. Cases like these are listed in `docs/limitations.md`.
- Meaning. Not modelled, and never claimed.

## Alternatives considered

### A semantic tree as the shared representation

Content MathML, or an "intent" tree of the kind speech systems build, would make some translations more idiomatic. It was rejected because the notations are all presentational, incomplete input has no meaning yet to represent, and inferring meaning is a source of confident wrong answers, which is the failure this project most wants to avoid.

### Presentation MathML itself as the shared representation

MathCAT canonicalizes MathML and generates braille from it, and for a one-directional system reading finished MathML that is a sound choice (see `docs/research.md`). It was not adopted here because valid MathML cannot express an unfinished expression, because `<mrow>` nesting carries no notation and would have to be normalized anyway, and because an XML document is an awkward thing to attach node ids, diagnostics, and segment lists to. The tree stays close to MathML's vocabulary so that the mapping to and from it is direct.

### A lossless concrete syntax tree per notation, lowered to a normalized tree

This is the design of modern compiler front ends (a full-fidelity tree holding every token and space, with a typed view over it), and it was the main alternative. Its advantages are real: exact source fidelity, a natural home for trivia, and a path to incremental reparsing.

It was set aside for the proof of concept for three reasons. It needs a concrete grammar and a lowering pass for each notation, roughly doubling the code that has to be correct. For Nemeth a concrete tree is not obvious at all: level indicators do not nest, so the "tree" of the braille text is not the tree of the expression. And the two things a concrete tree was wanted for, losslessness and source mapping, are provided by the segment list at a fraction of the cost. The libraries that implement such trees in Rust also rely on unsafe code internally, which is not disqualifying for a dependency but is one more thing to justify.

If incremental reparsing or source-preserving edits (rewriting part of an expression while keeping the user's own spacing and spelling elsewhere) become requirements, this decision should be revisited. The segment list is a sound base to grow such a tree from.

### Declarative rules instead of code

Rule files, as liblouis tables and MathCAT's YAML rules are, make a translator extensible by people who do not program, and they suit forward translation of finished input. They were adopted here only for the part that is truly declarative: the symbol tables. The contextual rules are code, for two reasons. A forward rule does not determine its inverse, so a bidirectional system written as rules needs two rule sets anyway, with nothing to keep them consistent. And the behaviour on incomplete or ambiguous input is most of the difficulty; it is far easier to state, test, and review as explicit code beside a citation of the rule than as an interaction between rules and a generic engine.

### Parser generators and parser combinators

These were rejected for all the parsers. Error recovery is the main requirement, not an addition, and generated parsers make the recovery behaviour the hardest part to control. Nemeth in particular resists a context-free grammar (see the note on earlier parsing work in `docs/research.md`). The hand-written parsers have no dependencies. They are long: about 1,300 to 1,700 lines each for print, and about 4,600 for Nemeth.

### An existing XML parser

An XML library would be the right choice for reading finished MathML documents. This library has to read MathML that is cut off or being edited, where a conforming parser must stop at the first error. The tokenizer here is about a hundred lines and is fuzzed by the property tests. It does not handle document type declarations, entity declarations, or namespaces beyond ignoring prefixes, and says so.

### Returning errors

`Result`-returning parsers force callers to handle a failure case that, by the requirements, must not exist: there is always a partial result. So parsing and rendering return values that always contain a result and a list of diagnostics. The only fallible operations are those given a position that does not exist (`EditError`, `OffsetOutOfRange`).

## Dependencies

The library has none, and its features (one for each notation) turn on no dependencies. The command-line tool depends only on the library. `proptest` is a development dependency of the library, used by the property tests. MathCAT is used as an optional test oracle by a separate tool in `tools/mathcat-diff`, which is its own workspace so that MathCAT's dependency tree never becomes part of the library's build.
