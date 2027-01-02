# Roadmap

This is a list of directions, roughly in the order they seem worth taking. None of it is promised, and the order should give way to what braille readers and transcribers say they need.

## First: review by people who read and write braille mathematics

The most valuable next step is not code. Certified transcribers, and braille readers who use Nemeth or UEB for mathematics, should look at the output for the current subset, at the judgements listed in `docs/limitations.md`, and at how unfinished input is presented. Their corrections come before everything below. The web page in `web/` is there to make that easy: it needs no installation, and a link to it can carry an expression. The review packet at [accessware.org/mathbridge/review](https://accessware.org/mathbridge/review/), which `tools/review-packet` writes, asks about 174 expressions and the judgements among them, item by item.

## Widening the subset

In rough order of how often the notation occurs:

1. More contracted words in UEB. 160 are written and read, from a list worked out by hand. Capitalised words, words with an apostrophe or a hyphen, and the rest of English are spelled out.
2. The rest of the omission signs: omitted signs and digits.
3. The style of a fraction line: diagonal and bevelled fractions as something the tree keeps, not only reads.
4. Words and expressions in a typeface. Letters and numerals are done.
5. Aligned work in braille: equations under each other with no brace or brackets around them. They are most of what the OpenStax books have that braille leaves out, in about 3,500 formulas. Matrices, determinants, and cases are read and written. To be called supported they need the code books' examples in the tests, and someone who reads braille mathematics to look at them. After that, matrices in fractions and in other matrices, and wide ones that have to be divided.

Each addition should come with its code-book examples in the tests before it is called supported.

## Other notations

- Word documents: a separate tool that takes the equations out of a `.docx` file and puts them in, so that the library keeps to the equations themselves. Before it, someone with Word should look at what the library writes.
- UnicodeMath in Word. The reader follows Unicode Technical Note 28; what Word itself builds from the same text has still to be compared. Boxes, phantoms, and colour are kept but not read.
- Typst. Its mathematics is a linear notation much like AsciiMath, a reasonable first addition after 0.1:
  - `x^2`, `x_i`, `sqrt(x)`, and `frac(a, b)` are as in AsciiMath, and so is `/` with brackets that are not printed around what it divides, so the AsciiMath reader is the model. Letters by name (`alpha`, `RR`), typefaces as calls (`bold(x)`, `bb(R)`, `cal(A)`), quoted text, and `lr(...)` should fit the tree as it is.
  - The symbol list is large, and its names have variants (`arrow.r`, `arrow.r.double`). With no dependencies, it would be a table generated from Typst's own symbol data, which is Apache-2.0; `docs/research.md` would record it.
  - Typst is not at 1.0, and names have been renamed and deprecated between versions, so the table would need keeping up.
  - Code mode (`#let`, `#set`, calls with `#`, functions an author defines) would be outside the subset and reported.
  - Students write Typst more than transcribers receive it, so it should wait until someone asks for it.
- Other national braille codes (French, Spanish, and others), each from its own authority's specification. UEB was the test of whether a second code fits; `docs/history.md` says what it showed.
- Contracted UEB, so that mathematics and words can be read together.
- Surrounding text: Nemeth inside UEB with the switch indicators, and LaTeX math inside a document. This is a layer above the library as it stands.

## Interactive editing

- Structure-aware editing: operations such as "delete this fraction" or "move to the denominator" that an editor could offer on top of the tree and the source map.
- Stable identity across edits, so that a selection or an annotation can follow a node from one parse to the next.
- Incremental reparsing, if and when expressions get large enough to need it. The session interface already hides how the parse is obtained.
- Offering the alternatives of an ambiguous reading in a form an editor can present and the user can choose between.

## Engineering

- Run the tests on WebAssembly, Android, and iOS, where the library is so far only compiled.
- Fuzzing that runs for long and by itself. The targets are in `fuzz/`.
- Bindings: JavaScript, Python, Swift, and Kotlin are in `bindings/`. A C API would go beside them, on the same layer in `bindings/api`. Those for JavaScript and Python are published; `docs/publishing.md` says what the others still need.
- A larger comparison corpus for the MathCAT tool, and a second oracle.
- The comparison with the AsciiMath reference implementation as a tool that can be run again, as the one for MathCAT can.
- Benchmarks, before any optimization.

## Not planned

- Meaning. The library translates notation, and will not try to decide what an expression means.
- Speech. Other projects do this well.
- Typesetting or rendering.
