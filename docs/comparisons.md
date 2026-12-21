# Comparisons with other programs

How MathBridge's output compares with that of other programs given the same expressions. These comparisons measure agreement, not correctness: the published examples, listed in `docs/coverage.md`, are the primary tests. The figures are from the dates given, and go out of date as either program changes.

## Comparison with ASCIIMathML.js

On 2026-12-12 the reference implementation, version 2.5.2, was run on 607 short inputs (the site's examples, this project's tests, and other scraps) and on 20,000 generated expressions. Its MathML was read with this library's MathML reader, and what would be printed was compared with what the AsciiMath reader found: the characters in order, and what is in each fraction, root, script, and mark. Primes were left out of that, as were differences in how MathML spells one sign. Matrices and other things reported as `unsupported` were not compared.

| | Short inputs | Generated |
|---|---|---|
| Compared | 574 | 19,957 |
| The same | 560 | 15,918 |
| Different, and reported as `ambiguous` or otherwise in doubt | 8 | 3,980 |
| Different, and not reported so | 6 | 59 |

The generated expressions are far stranger than anything anyone would write. Each difference in them is of one of these kinds:

- Where the reference gives up and prints a `^` or a `_` (`x^2^3`, `x^2_1`), this library reads a script, and reports it.
- `y'/2` has only the prime over the line in the reference. This library puts `y'` there, and reports it.
- Vertical bars are paired differently when several stand together. That can also change what is over a fraction line next to one. Fifty of the 59 that are not reported are of this kind.
- `1...n` is a numeral with a point and then two points in the reference, and a numeral and an ellipsis here. They look the same. This is the other nine.

The six among the short inputs are two names for the asterisk, for which the reference uses `∗` and this library `*`; `1...n`; a full stop that the comparison took for a dot (twice); and a lone backslash. (The asterisk has been `∗` here too since then.) The comparison was made by hand with a script that is not in this repository, since the repository holds no copy of the reference implementation.

## Comparison with MathCAT

`tools/mathcat-diff` writes each expression as braille and as MathML with this library, gives the MathML to MathCAT 0.7.8, and compares the two brailles. [The next version](#mathcats-next-version) has since been compared too. The differences listed here are those of the release.

### Nemeth

Over the 577 code-book examples and 85 further expressions, the two programs write the same braille for 533 of 662. Nineteen of the further expressions are the comma and function-name cases where the code book leaves the spacing or an indicator to judgement (see `docs/limitations.md`); MathCAT writes all of them the same way.

One hundred and twenty-four of the 129 differences are code-book examples, and in each the book agrees with this library:

- Example 17-17, a capital letter in a circle. MathCAT writes the double capital indicator, `$c_$,,a]`; the book has one.
- Example 7-3, a Greek letter in boldface type, and two of them: the boldface indicator, the Greek letter indicator, and the letter (`_.a`). MathCAT writes dots 4-6 twice (`_..a`).

- Example 13-25, a fraction whose numerator and denominator are each written with a slash. The book writes it with complex-fraction indicators. MathCAT writes simple-fraction indicators for the MathML this library gives it, in which the slashes are `<mo>/</mo>`; other MathML for the same print might be treated differently.
- Example 8-66, an ellipsis at the end of a radicand. MathCAT leaves a space before the termination indicator; the book does not (Rule 8.8.2).
- Examples 14-114 and 14-115, an ellipsis after a deeper script. The book leaves a space and then states the ellipsis's level (Rule 14.8.6). MathCAT leaves out the level indicator in the first and the space in the second.
- Example 23-36, a triple prime. The book writes three dot 3s. MathCAT, given three `<mo>′</mo>`, writes two dot 3s and a dot 4-6.
- Example 24-22, an absolute value and then an "evaluated at" bar. The book puts a dot 5 between them (Rule 24.1.i). MathCAT does not.
- Examples 21-19, 21-38, and 23-55, a vertical bar that means "such that". The book puts a space on each side (Rules 21.7 and 21.13). MathCAT, given `<mo>∣</mo>`, writes none.
- Examples 21-20 and 23-45, "there exists uniquely". The book writes the exclamation point as a vertical bar (Rule 23.17). MathCAT writes a factorial sign.
- Twenty expressions with a full stop, from the examples listed for Rule 8.2 in `docs/coverage.md` and Examples 8-13, 8-23, and 14-68. The book writes the punctuation indicator and a period. MathCAT, given `<mo>.</mo>`, writes a decimal point. Other MathML for the same print might be treated differently.
- Nine expressions with quotation marks (Examples 3-28, 6-41, 8-5, 8-19, 8-20, 8-22, 8-25, and 8-26; 8-22 counts as two), where MathCAT differs from the book in the punctuation indicators, the baseline indicators, or the spaces beside them. And Example 8-37, a dash between numerals, after which the book has a numeric indicator (Rule 3.3.2) and MathCAT, given `<mtext>–</mtext>`, has none.
- Thirty-five expressions with words or abbreviations, given as `<mtext>`. In them the book writes the literary comma after a word (Rule 8.3.2), the English-letter indicator on an abbreviation of one letter (Rule 10.3), the period of an abbreviation with no punctuation indicator, and a space between an abbreviation and a sign after it (Rule 10.6.1). MathCAT does not, in some or all of them. Four of the 35 are there for a "such that" bar or a full stop.
- Seven expressions with modifiers of a higher order or with more than one bar (Examples 15-34, 15-35, and 15-38 to 15-42). The book writes them as Rules 15.3 and 15.5 say. MathCAT writes the MathML as it is nested, one modified expression inside another.
- Examples 18-4, 18-5, 23-18, and 23-19, a bar over or under `lim` or an integral sign. The book makes it part of the sign. MathCAT writes a modifier.
- Example 14-27, a left superscript that begins a superscript. The book states its level once. MathCAT states the level of the superscript it is in first.
- Examples 15-15 and 15-30, a numeric subscript after a letter with a bar. The book writes the subscript indicator. MathCAT does not.
- Examples 15-53, 15-54, 15-72, 15-80, and 15-81, an arc, an inverted caret, and three or two dots. MathCAT has no braille for the characters that this library writes in MathML for them, and gives their codes.
- Examples 8-3 and 8-15, a full stop after a modified expression, and 15-67, a decimal that begins with a digit with a bar, which MathCAT writes with no numeric indicator.
- Examples 8-31, 10-43, 14-75, 14-76, and 14-107, a phrase in a subscript of `△`. The book states the level again before the second word (Rule 14.8.3). MathCAT does not.
- Examples 17-52, 17-60, 20-13, 24-23, and 24-24, a square that stands for a sign of operation. The book has no spaces around it. MathCAT writes one after it.
- Examples 10-20 and 10-22, a unit of one letter after a square. The book writes the English-letter indicator, and MathCAT does not. And Example 14-77, `△ABC` in a subscript, where MathCAT writes a comma after each letter.
- Examples 8-55, 8-56, 8-59, 8-62, 14-89, and 20-4, a blank to be filled in. The book writes the long dash (Rule 11.1.2). MathCAT, given `<mtext>___</mtext>`, leaves it out. Other MathML for the same print might be treated differently.
- Example 11-8, `5×4=?`. The book writes the general omission symbol. MathCAT does so when something follows the question mark, and here writes the mark of punctuation.
- Example 17-58, `∦`, and Examples 23-49 and 23-50, `∵` and `∴`. The book has a space on each side of the first and after the others. MathCAT has none.

Of the other five, one is a sum that begins with `◊`, after which MathCAT writes a space. Two are further expressions with a "such that" bar and one is `∃!x`, which differ in the same ways as above. The last is `⟹`, which this library writes as an arrow of ordinary length and MathCAT with a long shaft.

### UEB

Over the 154 examples from the UEB documents that are written exactly, and 564 further expressions (those of the Nemeth comparison), the two programs write the same braille for 552 of 718, and for 145 of the 154 published examples. The 166 differences are these:

- Binomial coefficients with more than one item in a part (2), as in `\binom{n+k}{k}`. This library puts grouping indicators around the part, since the vertical juxtaposition indicator joins only the items beside it (GTM 14.3). MathCAT puts none.
- A degree sign with nothing before it (2), as in `°C`. This library writes the degree sign, as RUEB 3.11.1 does. The MathML has it as a script before the letter, and MathCAT writes a superscript ring.
- Quotation marks (13). This library writes marks of one cell, as RUEB 7.6.1 does, and of two only where RUEB 7.6.7 and 7.6.8 ask for them. MathCAT writes two. Some of these expressions have an ellipsis or a full stop too.
- Ellipses (5). This library puts a space on each side. MathCAT puts none.
- Commas in scripts (6). This library leaves out the space after them. MathCAT has one.
- Primes with a subscript or a superscript (7). This library writes a prime straight after what it marks. MathCAT, given MathML with the prime in the superscript, writes a superscript indicator first.
- Scripts that are not simultaneous (2), as in `{x_1}^2`. This library puts grouping indicators around the base. MathCAT writes them as simultaneous.
- A left subscript with a script of its own (2). This library puts grouping indicators around it, as around one on the right. MathCAT puts none.
- A triple prime (1). This library uses a grade 1 word indicator, and MathCAT a symbol indicator.
- An absolute value with a superscript (1). MathCAT puts grouping indicators around it.
- `ar` as two letters (1). MathCAT writes a contraction.
- Capitals with a script on the last (2), as in `CO_3`. This library follows GTM 16.2 and gives each letter its own indicator. MathCAT writes a capitalised word indicator. One of these is a published example, the chemical equation in GTM 1.7.9, which this library writes as the GTM does.
- Function names (20). This library writes them in full, as the 2025 revision of GTM 1.7 has them. MathCAT 0.7.8 writes the contractions of GTM 9 (2014), such as `s9` for `sin` and `>ctan` for `arctan`.
- `mod` before a numeral (1), as in `(mod 4)`. This library writes a space between them, as the example in GTM 3.1.1 has. MathCAT writes none.
- A function name as a superscript (1). This library spells it out in grouping indicators. MathCAT contracts `sin` and uses none.
- Letters in a typeface (6). This library writes a typeform symbol indicator before each letter, and MathCAT one word indicator before two bold Greek letters. For a script letter MathCAT writes a cell more than the indicator of RUEB 9.2 (`@22`). For double-struck and sans-serif letters this library writes transcriber-defined indicators (RUEB 9.5.1); MathCAT writes the script indicator for the first and nothing for the second.
- "Such that" (5). This library puts a space on each side of the bar, as GTM 11.5.6 does. MathCAT puts none.
- `⊄` and `⊈` (2). MathCAT 0.7.8 has no braille for these characters, and writes their code points.
- Many capitals (1). MathCAT writes a capitals passage. This library gives each letter its own indicator, as GTM 10 does in `A ∩ B ⊂ A ∪ B`.
- Full stops (15). This library leaves a space after one. MathCAT has none.
- Colons (2). This library leaves a space after one, as GTM 11.5.5 does, and treats a letter before it as standing alone. MathCAT does neither.
- A ratio sign between letters (1). This library writes a grade 1 indicator before it, as RUEB 2.6.3 asks. MathCAT writes none.
- A bar under a letter (5). This library writes no grade 1 indicator before it, as in GTM 15.6 (`p,:`), one of the published examples. MathCAT does.
- Bars under and over one item (4). This library puts grouping indicators around the item and the first, as GTM 12.2 asks. MathCAT writes the indicators for directly below and directly above, each with a bar after it.
- A prime after a bar (2). MathCAT puts grouping indicators before it.
- The upper and the lower limit (2). This library puts grouping indicators around `lim` for the bar over it, or under it. MathCAT does not.
- Three dots, `⋃`, `∬`, `∭`, and `Ⓐ` (5). MathCAT 0.7.8 has no braille for these characters, and writes their code points.
- Words (11). MathCAT contracts them, as GTM 1.7.6 prefers. This library contracts only the 160 words it has a form for, and spells these out, with grade 1 indicators.
- An exponent on a unit (9), as in `6 m²`. This library writes it straight after the unit, as GTM 7.2 does (`#f m;9#b`). MathCAT puts grouping indicators around the unit.
- Signs of operation after a unit (6). This library spaces them, as GTM 3.1.5 (2018) does. MathCAT does so only with its `UseSpacesAroundAllOperators` option, which spaces every sign of operation and is meant for these; the comparison leaves the option off.
- Double arrows (3). This library writes two cells for the double shaft, as GTM 13.2 does for `⇒`. MathCAT writes one.
- A long arrow (1). MathCAT 0.7.8 has no braille for `⟹`, and writes its code point.
- A shape at the end (7). This library writes no shape terminator there, as before a space (GTM 14.1.1). MathCAT always writes it, and 0.7.8 has no braille for `●`.
- A shape between two letters (3). This library writes it unspaced, as GTM 3.6 does between numerals. MathCAT writes a space after it.
- Blanks (7). This library writes one low line whatever the length in print, as RUEB 7.2.3 says. MathCAT, given three, writes three. One of these is the published example in GTM 3.6.
- A question mark at the beginning (1), in `?+?=10`. This library writes one grade 1 indicator before it, and MathCAT two.
- Double vertical bars (1). This library writes two lines for each, as RUEB 15.1 does. MathCAT writes one.
- `∦` (1). This library puts a space on each side. MathCAT puts none.

`docs/limitations.md` says which of these are judgements.

### MathCAT's next version

On 2026-12-12 the comparison was run against commit `25ee42e2` of MathCAT's public `braille-parser` branch, which calls itself 0.7.9-beta.1. It is not a release, and these figures will go out of date. They are from before the signs and blanks added since, and before the examples from *The Rules of Unified English Braille* were taken out of the tests, so their counts are not those of the sections above. `tools/mathcat-diff` stays on 0.7.8 until there is one.

Braille it writes, from the same MathML as above:

| | 0.7.8 | `25ee42e2` |
| --- | --- | --- |
| Nemeth, all expressions | 465 of 565 | 472 of 565 |
| Nemeth, published examples | 389 of 485 | 396 of 485 |
| UEB, all expressions | 506 of 637 | 488 of 637 |
| UEB, published examples | 138 of 152 | 136 of 152 |

- Eight Nemeth differences are gone: the spacing of abbreviations in Examples 10-29, 10-42, 10-46, 10-48, 20-5, and 20-6, and both expressions in Example 8-22.
- One is new, Example 10-11. The book has no space before the hyphen of `ft.-lbs.`, and this version writes one. It does the same in `watt-hour` (Example 10-56), which differed before for another reason.
- Examples 8-20 and 8-26 differed before. They now also lack the numeric indicator after the opening quotation mark.
- Five UEB differences are gone: double arrows, and capitals before a subscript, as in `Na₂CO₃`.
- Twenty-three in UEB are new, all for one reason: function names are no longer contracted. The commit that changed this (`927bccbc`) cites the note in the 2025 edition of GTM 1.7.5 that they are not words. This library now writes them in full too, so these are no longer differences.

Braille it reads. That branch also reads Nemeth and UEB. It was given the code-book examples and 187 examples from the UEB documents, then every beginning of each, as someone would type it: 8,054 beginnings. What was compared is what is printed and how it is arranged. Differences in how MathML is written were not counted: an `<mi>` for an `<mtext>`, a bar character for another, or an equivalent nesting.

| | Nemeth | UEB |
| --- | --- | --- |
| Finished examples read as published | 457 of 485 | 181 of 187 |
| Beginnings of those that the two programs read alike | 4,508 of 4,769 | 2,776 of 2,777 |

This library reads all of the finished examples as published, but that is no fair contest: it was developed with these examples as its tests, and MathCAT has its own. The expressions are also all within this library's subset.

- There was no panic and no error on any beginning. The first read of each code loads its tables. After that the slowest took under half a millisecond, and half of them took 12 microseconds or less.
- The 28 Nemeth examples read otherwise are nearly all of four kinds. A comma or period after a word or abbreviation is read as a subscript (Examples 3-28, 3-86, 4-29, 8-30, 10-31, 10-34, 10-45, 19-3, and 20-46: `#3.5 ft41 #4 ft4` has `ft` with a subscript 41). Some modifiers are not read as such: second-order ones, several bars, and bars on `lim` and the integral sign (15-35, 15-38, 15-40 to 15-42, 15-72, 18-4, 18-5, 23-18, and 23-19). Scripts end early at a space (10-37, 14-81, 14-82, and 14-114), or on the left are not nested (14-31 and 14-33). And a quoted sign is read otherwise (8-18 and 8-19). The last is 14-54, a decimal subscript.
- The six in UEB are one-cell quotation marks around letters (four), and `s9` with a numeral straight after it, which GTM 9.3.3 has for `sin` (two).
- Of the 261 Nemeth beginnings read differently, 174 differ only in the last cell, where a sign has begun and is not finished. MathCAT shows the cell as a sign of its own or as braille, and this library reports it as incomplete. Thirty-two begin with a left script, most of them with nothing after it yet. Eleven are of Example 16-15, where a nested radical with an index takes the index as part of the radicand until it is closed.
- MathCAT marks a missing item with U+FFFD and keeps cells it cannot place as text. It does not mark a fraction, a radical, or a UEB group that has not been closed: in Nemeth, `?3/x` and `?3/x#` give the same MathML. The MathML this library writes is the same for both too. Its tree and its diagnostics say which it was.
- The comparison found one mistake in this library, now corrected: with nothing after it, the equals sign in `8;x_0 .k` was read as kappa.

MathCAT has changed since. Its commit `96ef3909` (2026-12-13) changes how many of these examples are read, in both codes, and adds them to its tests. That version has not been compared here, so the table above does not describe it.

The program that did the reading part is not in this repository.

### What it shows

This comparison covers only expressions inside this library's subset, which is a small part of what MathCAT handles, and it measures agreement, not correctness: where the two agree they could both be wrong, which is why the published examples are the primary tests. To run it:

```text
cd tools/mathcat-diff
cargo run            # the full report
cargo run -- brief   # only the differences
cargo test           # fails if the differences are not the recorded ones
```
