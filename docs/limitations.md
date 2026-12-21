# Known limitations

MathBridge is an experimental proof of concept. This document lists what it does not do, where its behaviour is a judgement and not a rule, and what is known to be imperfect. `docs/coverage.md` is the positive statement of what is supported; anything not there is not.

## It has not been reviewed by a braille transcriber

Every braille rule the library implements is tested against published examples where there are any, and its output agrees with MathCAT's on most of the expressions compared (see `docs/comparisons.md`). A fluent Nemeth reader, who is not a certified transcriber, has looked over a few of the outputs and found them right, and agreed with the judgements about commas and function names listed below, as does MathCAT. That is evidence, not certification. Nobody qualified in Nemeth transcription has reviewed the output, the spot check was not systematic, and nobody has used the library for real work. The UEB is newer, and no UEB reader has looked at it yet. It should not be used to produce braille for someone to study or work from.

## The subset is small

Not supported in any notation:

- An apostrophe or a hyphen outside a word, quotation marks of other shapes (`„`, `‹`, and ones that do not say which way they face, where braille has a sign for that), and an exclamation point that is not a factorial sign.
- Contracted words in UEB, apart from the 160 on the library's list (see the judgements below). Other words are written spelled out, and other contracted ones in the input are reported and kept as unknown braille.
- Text with anything in it but English letters, spaces, the marks `, ; : ?`, full stops, hyphens, and apostrophes, in braille, apart from the numerals, units, and chemical formulas that are read as such (see `\text{}` in `docs/coverage.md`). Digits in a word with letters, a hyphen, or brackets, as in `\text{1st}`, `\text{a 3-day trip}`, and `\text{(2 of 3)}`, are reported and left out, with the words around them up to the next numeral. So is a text with two numerals side by side, or with a numeral at the end that has an operand after it, as in `\text{Step 1 }x`: divided, that would print as `Step 1x`. So are possessives of letters (`x's`) and a degree sign in words. One in mathematics is read.
- A slash in a text with something other than a letter on either side of it, as in `\text{miles / hour}`, and one between words in a text of several, as in `\text{if a/b then}`. Braille writes no slash inside a word, so the text is reported and left out. Between units, as in `\text{ m/s}`, and between numerals, as in `\text{1/2 cup}`, the slash is a sign; see `docs/coverage.md`.
- Function names other than the twenty-three in `docs/coverage.md`. `\limsup` and `\liminf` are not among those: the upper and lower limits are read and written as `\varlimsup` and `\varliminf`. In braille, a name that is not listed is read as letters, so `arcsec` is read as the letters a, r, c and the function name `sec`.
- `⊢` and `⊨`, `⊊` and `⊋`, `≺` and `≻`, `⊘` and `⊚`, and every other sign of operation or comparison that is not in `docs/coverage.md`.
- The signs `‰`, `∡`, and `▽`. An inverted triangle is the same braille as del in Nemeth (Example 17-54), and the library does not read one print sign as the other.
- Shapes other than those in `docs/coverage.md`: polygons of seven sides or more, shaded ones, ones with something inside them other than a sign of operation, a letter, or a numeral in a circle, and right, acute, and isosceles ones (Rules 17.3 to 17.6). Nor the plural of a shape (Rule 17.9).
- Arrows other than those in `docs/coverage.md`: curved, bold, and circular ones, slanting ones that point both ways, and ones with two heads, a hook, or a tail (`↠`, `↪`, `↣`), which the Nemeth Code has no components for.
- `¬` in Nemeth. The Nemeth Code has no symbol for it, so it is left out and reported. The sign the code gives for "not" is the tilde (Rule 20.9). The library does not put one sign in place of the other.
- In UEB, a hat upside down, an arc under an expression or curving up, and horizontal braces and brackets. The GTM has no signs for them. They are reported and left out, and what they are over or under is kept.
- Large operators other than the six, and integral signs other than the three, in `docs/coverage.md`, such as `∯` and `⨁`.
- In Nemeth, a bar, an arrow, or a tilde directly over or under a sign of comparison, other than those that make `≤ ≥ ⊆ ⊇ ≅ ≦ ≧ ≲ ≳ ⫅ ⫆`, and a bar over or under `∪ ∩ ∧ ∨`. They make a new sign of comparison with it (Rules 20.4, 20.5, and 21.9). The writer writes a modifier and says that it is not right.
- In Nemeth, one thing over another with no line between them and no parentheses around them, as in `\genfrac{}{}{0pt}{}{a}{b}`. Rule 15.6 is only about binomial coefficients. The writer puts the second directly under the first and says that it is not right.
- Signs printed one on another (Rule 15.9).
- `\prescript` and `\sideset` in LaTeX. Left scripts are read and written as `{}_a^b x`.
- Matrices, tables, aligned equations, and every spatial arrangement.
- Typefaces other than bold, double-struck, script, Fraktur, and sans serif: italic as a distinction (Rule 7.4.3 and RUEB 9.1.1 leave it out, and so does the library), monospace, and two at once, such as bold Fraktur. Greek letters only in bold. Numerals only in bold, double-struck, and sans-serif type, which are all that Unicode has digits for (so not the script numeral of Example 7-8), and only all in one: a numeral with digits in two typefaces (Example 7-11) is read as two numerals. A UEB symbol indicator before a numeral of more than one digit sets only the first, and is reported. Words and expressions in a typeface (7-13 to 7-23), which take other indicators.
- An omitted sign of comparison or operation (`16 ? 4`), an omitted digit inside a numeral, a gap in print, which UEB has the visible space for, and omission signs in spatial arrangements. A `?` between two operands is read as punctuation and reported as `ambiguous`. A dash is always read as a dash, also where it stands for something left out; a blank has to be written with low lines.
- Numbers other than ASCII digits with at most one decimal point and commas grouping the whole part.
- More than one expression, and any surrounding text. Switching between Nemeth and UEB, with the indicators that mark the switch, is outside the library.
- Any braille code other than Nemeth and UEB.

## Judgements where the code book does not decide

These are the places where the library does something the book does not spell out. Each could turn out to be wrong.

- A question mark, by where it stands. Where an operand is due it is taken to stand for something left out, and after an operand it is punctuation. Nemeth writes the first as `=` and the second as `_8`.
- A shape that stands for something left out. Rule 17.10.2 spaces it as what was left out would be, and print does not say what that was. Where an operand is due, the shape is taken to stand for one. After an operand it is written without spaces, as a sign of operation, and reported as `ambiguous`, except for `∠`, and for `△` before a capital letter.
- The euro sign and the membership sign. Rule 23.13 gives the euro sign the cells of the membership sign, `⠈⠑`. The membership sign relates two things and is spaced, so the library reads those cells as it only where something comes before them and a space or the end comes after. Anywhere else they are the euro sign, which is unspaced from what it applies to. A euro sign written where the membership sign would be read is reported.
- A degree is a superscript. The tree holds a degree as TeX writes it, a ring in a superscript (`90^\circ`), and Rule 23.11 writes it so. Every reader takes `°` as that, on what comes before it, or on nothing after a sign of operation or comparison (`1+°C`), and Rule 10.6 puts the baseline indicator before a letter after it.
- `.$` with nothing after it in Nemeth is read as `∇` and reported as `ambiguous`, since Example 17-54 has an inverted triangle there.
- The length of a blank. Both codes write one sign for a blank of any length (Rule 11.1.2, RUEB 7.2.3), so the tree does not keep the length, and print always gets three low lines.
- A dot 5 between any two of `+ − ± ∓` side by side. Rule 20.6 and its examples put a dot 5 between plus and minus signs printed side by side. The library also puts one between `±` or `∓` and a plus or minus sign next to it. The book has no example of that.
- Scripts that are not simultaneous, above the baseline. Rule 14.11.2 separates such scripts with the baseline indicator, and its examples are all on the baseline. For a base that is itself in a script the library writes the scripts as if simultaneous and reports that the distinction was lost.
- Invisible grouping. LaTeX `{ab}^2` puts the superscript on the group, and prints exactly as `ab^2` does. Nemeth has no way to write the difference and no need to. The library writes `ab^2`, and reading that back gives the second tree. The round trip is equal in print, not in structure.
- Numerals side by side. Two numerals that are separate in the tree (`1 2` in LaTeX, or two `<mn>` elements) print as one numeral. Nemeth writes them as one, and reads them back as one.
- A radical with no termination indicator. While it is being typed, this is an unfinished radical. It is also how the book writes a radical sign printed without a bar (Rule 16.1.2). The library reads it as unfinished and says, with a diagnostic of class `ambiguous`, that there is another reading.
- Dots 4-6, 2 after a left grouping sign. These cells are the sign "greater than" and also the numeral `.1`, which takes no numeric indicator there. The library reads the numeral unless the cells are spaced like a comparison sign with an operand after them, and reports the other reading when they stand alone.
- Dots 4-6, 1-3 with nothing before it. These cells are the equals sign and the Greek letter kappa after its indicator. The same approach is taken.
- A script after scripts. `x^a` followed directly by a subscript on the baseline could be a later subscript of `x` (Rule 14.11.2) or a left subscript of what follows (Rule 14.5.2). With an operand after it the library reads the second, and reports the first as an alternative. With nothing after it, or a sign, only the first is possible.
- A left script after an operand. Rule 14.5.2 puts a dot 5 between a right script and a left one. It has no example of a left script after an operand with no scripts of its own (`2{}^3y`), where the braille is that of a right script. The library writes it and reports that it will be read as one. A left script after the scripts of a base that is itself in a script has no form either, and is reported like the scripts above.
- A letter followed by digits at a script level. Rule 14.6 lets a numeric subscript on a letter go without an indicator on the baseline. At other levels the library reads a letter and then a numeral.
- A German `l` is the cells of the identity sign `≡` (Rule 21). The reader takes them for the sign, and the writer reports a German `l` as `ambiguous`.
- A letter in a typeface among plain ones. Rule 7.2.1 puts the English-letter indicator after every typeform indicator. The library does not count a letter in a typeface as one of the letters around a plain letter that decide whether it stands alone (Rule 6.3), and it keeps the numeric subscript of Rule 14.6 for it, as Example 14-38 does for a German letter.
- Variant Greek letters. The book gives one braille symbol for epsilon and one for phi, and reserves an indicator for texts that use two forms with different meanings (Rule 6.2.2). Unicode and LaTeX each have two of both. The library writes both forms as the one symbol and reads it back as the standard form, so `\varepsilon` becomes `\epsilon` after a round trip.
- Words or letters side by side. `rate` is the same braille as r, a, t, and e multiplied together. The reader takes letters for a word where a space shows it, as in `#3 ft`. Where none does, as in `(five+seven)`, it goes by two lists of words and abbreviations in `words.rs` and by whether the letters look like a word, and reports the reading as `ambiguous`, unless they spell a listed word of five letters or more. The lists are the library's own and come from no braille code. The writer reports text that will be read as something else.
- A hyphen in a word is the same cell as a minus sign. The reader takes it for a hyphen between words, and reports it.
- An abbreviation of one letter in a script. Rule 10.3 gives it the English-letter indicator, which there would be read as a subscript indicator. The library leaves it out, and reports that the letter will be read as a variable.
- The space between a numeral and a group of units, as in `1 (kg·m²/s²)` in Example 10-57, is not written.
- Print spacing around words is not kept. Each writer puts spaces where its notation needs them.
- The English-letter indicator. Within the subset, a letter stands alone next to punctuation, next to a word, or when it is the whole expression. Whether it "stands alone" also depends on the text around the expression, which the library never sees. Inside a superscript or subscript the library never writes the indicator, since the contracted comma there has no space after it.
- No space after a function name before a closing sign. Rule 18.4.3 leaves the spacing after a function name to the other rules, and Example 18-21 shows no space before a closing fraction indicator. The library also writes no space before a closing grouping sign, a fraction line, the radical sign after an index, or a termination indicator, by analogy.
- Letters and function names. A function name is written as its letters (Rule 18.1), so `sin` and the letters s, i, n side by side are the same braille. The reader takes letters for a function name only where one could stand: before a space, a script, a comma, a closing sign, or the end. It reports the reading as `ambiguous` unless the space that Rule 18.4.1 requires has come. The writer reports letters that will be taken for a function name.
- Two function names, one inside the other's script. When a function name ends a superscript or subscript of another function name, the space after that script reads as the inner name's. Both sides report it.
- Enclosed lists being typed. Whether grouping signs enclose a list (Rule 3.5) depends on all of their contents. The writer judges a group that is still open by what it holds so far, and the reader checks the numeric indicators at the start of items only when the group closes.
- A comma at the end of a numerator or denominator. Dot 6 before a fraction line or a closing fraction indicator is a complex-fraction indicator. The library writes the comma, and reports that it will be read the other way.
- A comma with nothing after it. No space is written after a comma at the end of the expression or before a closing sign. While braille is being typed, dot 6 at the very end may also become a capital letter or a complex-fraction indicator, and the reading says so.
- The space after a mark of punctuation. The Nemeth Code follows print for it, and the tree does not keep the spacing of print. The library leaves one space after `;`, `.`, `?`, and `:`, except before another mark or a closing sign. After a colon it also leaves none between two numerals, as in a time of day (Example 8-49), or before an opening grouping sign (Example 8-47). It reads either.
- Punctuation inside a script. The punctuation indicator returns to the baseline (Rule 14.8.2), so the library states the level again before it, as Example 14-67 does before an apostrophe, and leaves no space after the mark, since a space would return to the baseline too.
- A mark with nothing before it. Rule 8.3.1 uses no punctuation indicator there, so the mark is the same braille as a digit. The library writes it so and reports it.
- `:=` has no example in the book. The library writes a colon and an equals sign, and reports it.
- An ellipsis that ends a script. Rule 14.8.6 says the space after an ellipsis keeps the level in effect, so a space there cannot also end the script. Where the script ends after the ellipsis, the library writes the level indicator straight after it (`x^a+ '''"+b`). The book has no example of this.
- An ellipsis beside the scripts of a function name. A space next to the ellipsis there and the space after a function name's script (Rule 18.4.1) are the same braille, and do different things to the level. The reader takes such a space for the function name's, and both sides report it.
- A numeral after a prime. Example 14-39 reads a numeral straight after a primed letter as its subscript. Where it is not one, the library writes the multipurpose indicator, as Rule 24.1.b does after a letter (`x'"2`). The book has no example of this.
- Primes on a sign, and scripts on a base that ends in primes. Dot 3s are read as primes only straight after an operand, and `x''` cannot show whether the second prime marks `x′`. The writer reports both as `ambiguous`.
- Which way a vertical bar faces. The two bars of an absolute value are the same sign, in print and in braille. The readers go from left to right: a bar closes if a pair is open directly around it and an operand comes before it, and opens otherwise. `|a|b|c|` is read as `|a|`, `b`, and `|c|`, and reported, since it may be the absolute value of `a|b|c`; `2|x|+3|y|` is not reported, because the other pairing there makes no ordinary sense. LaTeX and MathML output keep the pairing in every case. Nemeth cannot, and the writer reports bars that will be read another way.
- A vertical bar with no partner yet. `a|b` may be "a divides b", or the beginning of `a` times an absolute value. It is read as the first, and reported as `ambiguous`. If something around the bar closes first, as in `(a|b)`, it was not one of a pair, and nothing is reported.
- What a single vertical bar means, in print. Nemeth and UEB put a space on each side of "such that" and none around "divides" and "given". Print does not show the difference. Rule 21.7 says that "such that" is usually within braces, so the library takes the first single bar directly inside braces for that and every other for the unspaced kind. It reports a bar in braces with no condition after it, and one elsewhere with a sign of comparison after it (`P(X|Y=1)`), as `ambiguous`. Both kinds are written `\mid` in LaTeX and `∣` in MathML, and the writer reports one that will be read as the other kind.
- Single bars that braille will pair. Two unspaced single bars in a row (`a∣b∣c`) are the same braille as an absolute value. The writer reports them.
- A bar between spaces. A right bar has no space before it, so after a single bar, a bar with a space on each side is read as "such that" (`{2∣n ∣ n<10}`). After a function name or an ellipsis, which have a space of their own, it is not certain. The book has no example of either.
- What a tilde means. The Nemeth Code uses the same cells for a tilde that means "not", unspaced (Rule 20.9), and for one that relates two things, spaced (Rule 21.6). Print does not show the difference. The library takes a tilde after an operand for the second, and any other for the first. UEB is written the same way, though the GTM has no example of a tilde that means "not".
- Sums and sigmas. Nemeth writes `∑`, `∏`, `⋂`, `⋃`, `⋀`, and `⋁` with the cells of `Σ`, `Π`, `∩`, `∪`, `∧`, and `∨`. The library reads the large one where a limit is directly over or under the sign, and the ordinary one otherwise. The writer reports a large one with no limits, or with limits at its side, as `ambiguous`.
- Limits in LaTeX. What follows `\sum` or `\lim` is printed over and under it in a displayed formula, and at its side in running text. LaTeX math alone does not say which it is. The library takes it to be displayed. `\nolimits` says otherwise, and is written where the limits are at the side.
- Order of what is over and what is under. `\overline{\underline{x}}` and `\underline{\overline{x}}` print the same, and are the same tree.
- The multipurpose indicator. Dot 5 announces a modified expression, returns to the baseline, and keeps signs apart, and only the cells after it show which it does. The reader looks ahead, by at most 1024 cells. While an expression is being typed, a dot 5 that nothing else explains is reported as `incomplete`, and one that could be something else is not.
- "Not" before kappa. In Nemeth these are the same cells as a tilde with an equals sign under it, which is not supported. The writer says so where the two will be read that way.
- "There exists uniquely". Nemeth writes the exclamation point of `∃!` as a vertical bar (Rule 23.17). The library reads a bar straight after `∃` as that exclamation point, so a true bar there is written and reported as `ambiguous`.
- A bar after a quantified variable. Rule 21.7 says that "such that" also occurs with the quantifiers. So in print, a single bar straight after what `∃` introduces (`∃x`, `∃!x`, or `∃x∈A`) is read as "such that". After a comma, as in `∃n, 2∣n`, it is not, and neither is one after `∀`.
- The arrow `↦` in Nemeth is put together by the rules for arrowheads and shafts (Rules 22.2 and 22.3), and so are `↕`, `⇐`, and `⇔` in UEB (GTM 13.2 and 13.3). The documents have no example of these. MathCAT writes `↦` the same way.
- The empty set or a closing quotation mark. In Nemeth they are the same cells (Rules 23.7 and 8.2). The library reads the quotation mark if an opening one came before it and something stands between them, or if a comma is straight before it (an empty set would have a space there), and the empty set otherwise, which it reports as `ambiguous` directly after anything. After a space, or where the same cells follow once more, it is the empty set.
- An opening quotation mark or the digit 8. In Nemeth they are the same cell. A numeral at the beginning, after a space, or after a mark of punctuation has the numeric indicator (Rules 3.3.1 and 3.3.2), so without it the library reads the quotation mark, unless what follows could not be in quotation marks. If nothing closes it, that is reported as `ambiguous`.
- An equals sign in quotation marks. Example 8-19 writes it with the cells of a kappa in quotation marks. The library reads the equals sign and reports it as `ambiguous`.
- Spaces around quotation marks and dashes. Braille follows print there, and the tree does not keep it. The library puts a space between a quotation and an operand or a word next to it, and none around a dash. So `the score was 4 – 3` loses its spaces, and the `s` in `“no”s` gets one.
- The length of a dash, and the shape of a double quotation mark. Nemeth has one short dash for `–` and `—`, and one pair of marks for `“ ”` and `« »`. They are read as `–` and as `“ ”`. UEB has a long dash too, which is written only where print has both lengths (RUEB 7.2.4). A dash of either length is never written as the long dash of Nemeth, which stands for something left out.
- An en dash in mathematics. Print often has one for a minus sign. In LaTeX, AsciiMath, and MathML, a `–` that is not in text is read as a dash and reported as `ambiguous`, and so is a `’` outside text with no `‘` before it, which may be a prime.
- A straight quotation mark in print opens or closes by where it stands. UEB has a sign for one that has no direction (RUEB 7.6.5), which is not supported.
- Dots 4-5-6, 1-6. LaTeX's `\backslash` and `\setminus` print alike, and both are read as the set difference.
- Vertical bars of different lengths. Rule 24.1.i also puts a dot 5 between a longer and a shorter bar (Example 24-21). The reader reports this as `unsupported`, and pairs the bars as if they were alike, which leaves some of them without a partner.
- Two pairs of vertical bars side by side in a script. Rule 24.1.i puts a dot 5 between them, but in a superscript or subscript dot 5 is the baseline indicator. The library leaves it out there and reports it. The book has no example of this.
- Kappa or an equals sign. Where either could come (at the start, after a left grouping sign or a comma, after a function name or an ellipsis), dots 4-6, 1-3 is read as an equals sign only if a space and an operand follow it. Where nothing settles it, the reader says so, and the writer reports a kappa that will be read as an equals sign.
- The midline ellipsis. Rule 8.8 writes every ellipsis as three dot 3s. `\cdots` is written that way and read back as `\ldots`.
- `1,000` in LaTeX. TeX sets it as two numbers with a comma between, and the library reads it that way, with a diagnostic of class `ambiguous`. `1{,}000` is one numeral.
- Braille that breaks the rules. What the reader does with malformed braille (see `docs/coverage.md`) is the library's own choice throughout.
- A negated right-pointing arrow is `/$o`, with the contracted arrow: Rule 22.1 writes the arrow uncontracted when it is modified, and the negation sign is written before it, not on it. `/$33o` is read as well. MathCAT writes the arrows of `↛` and `⇏` as superposed signs.
- `⇋` is an arrow with its upper barb over one with its lower barb, `$@[33$33,o`, as the GTM's example of it is in UEB and as the code has `⇌`. MathCAT gives the lower arrow its upper barb.
- Signs compounded vertically. The Rule 21 list has `≤`, `≥`, the inclusion signs with a bar or an equals sign under them, and a few more. `≲` and `≳`, a tilde under a less-than or greater-than sign, are put together from Rule 21.9 in the same way, from the top down: `"k@:`.
- One sign, however it is printed. A less-than sign with a bar under it is `≤`, and an equals sign with a question mark over it is `≟`, whether the print has the character or the sign with its marks. The tree has the character, so `\underline{<}` comes back from braille as `\le`.

## Judgements where the UEB documents do not decide

- A ring alone in a superscript is the degree sign. RUEB 3.11 writes `⠘⠚` after what it is on, with no level indicator. The library writes any superscript that is only a ring so, since the tree holds a degree that way, and reads the degree sign back as that superscript. A ring that means something else in a superscript, such as the interior of a set, comes out as a degree.
- Typefaces UEB has no indicator for. RUEB 9.2 has bold and script, and RUEB 9.5.1 asks for a transcriber-defined typeform for the rest, listed on a special symbols page. The library writes double-struck letters with the first (`⠈⠼⠆`) and sans-serif ones with the second (`⠘⠼⠆`), and reads them back so. A transcriber may well choose otherwise; MathCAT writes double-struck letters as script.
- Fraktur in UEB. RUEB 9.2.1 writes a Fraktur `ℜ` ("the set of real numbers") with the script indicator, so the library does the same, reports it as `ambiguous`, and reads the indicator as script.
- A typeform indicator to a letter. Each letter in a typeface gets its own symbol indicator (`⠘⠆⠠⠁⠘⠆⠠⠃` for bold `AB`), and none of them shares a capitalised word indicator with the others. A word indicator (RUEB 9.3) would be shorter for several, and is not written or read.
- Grouping indicators around a base. A base of several items (`{ab}^2`), or one that has scripts of its own (`{x_1}^2`), gets braille grouping indicators, as GTM 12.1 does for what a bar covers. The GTM has no example of it for a level indicator. An absolute value gets none, though GTM 7.1 does not list vertical bars among the brackets that make an item.
- Left scripts after an operand or a radical sign. The indicators are those of a right script, or of the index of the root (GTM 8.2). The library writes them and reports that they will be read as that.
- Large operators. GTM 7.9 writes a sum as a capital sigma. The library writes `∏` as a capital pi in the same way, and `⋂ ⋃ ⋀ ⋁` as the signs of ordinary size. A sum with no limits is read back as a sigma, and that is reported.
- Signs in a circle in UEB. GTM 14.3.1 gives only the circled plus. The library puts `⊖`, `⊗`, and `⊙` together in the same way, from the circle, the indicator for what it encloses, and the minus sign, the cross, or the dot of GTM 3.
- A sign in a circle that stands alone. Physics uses `⊙` and `⊗` for a vector out of the page and into it, with nothing on either side. The tree has them as signs of operation, as the Nemeth Code lists them, so one that stands alone is reported as having nothing before or after it, as a lone `+` would be. The braille is the same either way.
- Double and triple integrals. The GTM has only the single sign. The library writes two or three of them, and reads two or three as one `∬` or `∭`.
- Limits of an integral. GTM 11.5.2 treats them as a subscript and a superscript, and so does the library where print has them at the side. Where they are printed under and over the sign (`\int\limits`), it uses the indicators for that.
- Three dots over something, and a ring. GTM 12.1 writes two dots as `.9<44>`. The library writes three as `.9<444>`, where an ellipsis would be the same, and a ring as the hollow dot of GTM 11.
- Scripts and primes after a bar. A script on something with a bar takes grouping indicators (`<x:>5#a`), by GTM 12.2, which has no example of just that. A prime takes none (`x:7`). An absolute value under a bar takes none either, as with a script.
- Grade 1 indicators before marks. `^:` and `":` are contractions and take one, as `:` does in the GTM. The marks that go under begin with dot 6, and take none, as in GTM 15.6 (`p,:`).
- Only listed words are contracted. GTM 1.7.6 prefers words contracted, "where possible". But which contractions a word takes depends on how it is divided and pronounced (RUEB 10.7.3 and 10.11), which its letters do not say, and the library would rather write correct grade 1 than guess. So it contracts the 160 words in `src/notations/ueb/contractions.rs`, whose forms were worked out by hand from RUEB 10 and checked against its examples where it has them, and reads them back in the same forms. A word not on the list that could have a contraction counts as needing grade 1 mode: `5 min` is `#e ;;min`, where a transcriber would write `#e m9`. Words and units that have none, such as `cm`, `ft`, and `is`, are the same either way. The library looks for letters that some rule contracts, and does not ask whether the rule applies, so it sometimes writes an indicator that is not needed, which is correct (RUEB 5.10).
- Which words are left spelled out. These are the library's choices, not rules of UEB, which would contract them, and the list should not be taken for a reference of what UEB contracts. Words whose contraction is a letter, as `x` is for `it`, or letters, as `ab` is for `about`, since the reader would take those for letters that stand for quantities. Words in a script, though GTM 1.7.9 does write `cone` in `V_cone` in full. Words with a capital, an apostrophe, or a hyphen. And every word in a symbols-sequence or a passage that is in grade 1 mode, which is a rule.
- Where a contraction stands alone. The shortforms, such as `2c` for `because`, and the strong wordsign `:` for `which` are used only where the word stands alone (RUEB 2.6, 10.9.1), and spelled out elsewhere. So is the shortform inside a longer word (RUEB 10.9.2): `greater` is `grt]` on its own and `gr1t]` after a fraction indicator. The strong contractions for `and`, `for`, `of`, `the`, and `with` may be used anywhere (RUEB 10.3.1). The library uses those for `and`, `for`, and `the` wherever a space, a mark of punctuation, or the end comes after them, as in `;(! sum./n;)`, and those for `of` and `with` only where the word stands alone, since `(` and `)` are also the fraction indicators, which the reader finds without their grade 1 indicators. Elsewhere the word is spelled out.
- Symbol indicators rather than a word indicator. Where a symbols-sequence has contracted words in it and only signs that take a symbol indicator each, those indicators are written and the words kept contracted, as GTM 1.7.5 (a) has `spe$ "7 ;(di/.e./"t;)`. With any more, the sequence takes a word indicator and its words are spelled out.
- `con` and `dis` at the beginning of a word. RUEB 10.6.2 uses the lower groupsigns only at the beginning of a word: after a space, a hyphen, or a dash, with perhaps the punctuation and indicators of RUEB 2.6.2 between. An opening fraction indicator is not one of those, and GTM 1.7.5 (a) writes `;(di/.e` for `distance`. The library uses them after a space or an opening bracket or quotation mark, as in `4t.e`.
- Words or letters side by side, in UEB. As in Nemeth, the cells are the same. A space that nothing else accounts for shows a word. Without one, the reader goes by the spelling, and reports a word of fewer than five letters, unless another word has come before it. `S` with the subscript `max` is read with the function name, and initials such as `SD` as letters. The writer reports what will be read so. A word that begins or ends as a function name does, such as `single`, is told from a name with the space beside it left out, such as `sinab`, by whether what is left without the name still looks like part of a word.
- A space before a mark of punctuation in a text, in UEB. It is written, and is not there when that is read: `if .` comes back as `if.`.
- Signs of operation after a unit are spaced, as in both examples of GTM 3.1.5 (2018), which says that they may be. GTM 3.1 (2014) has `#b cm"6#d cm` unspaced, which is read too. The slash and the dot between units are not spaced.
- A capital delta before a word has no space after it, as in GTM 1.7.9.
- The shape terminator. GTM 14.1 asks for it before anything but a space, and does not speak of a shape with nothing after it. The library writes none there.
- A lone grouping indicator. The tree does not record grouping indicators that are not closed, so when such input is written again a word next to one may be read as something else.
- The space around an ellipsis. RUEB 7.3.1 says to follow print, and to space it where print does not settle it. The tree does not keep the spacing, so the library always spaces it, except beside a sign of operation or inside a bracket. It is read either way.
- Colons and ratio signs. They are the same cell. The examples have no space after a ratio sign (GTM 3.1.1) and one after a colon (GTM 11.5.5), so the library writes them that way, except in a time of day. It reads an unspaced one between two operands as a ratio sign, and reports it unless there is a proportion sign beside it.
- A full stop after a numeral is the same cell as a decimal point. At the end of a numeral the library reads a full stop if nothing but closing signs, other punctuation, or a space follows, and reports it either way.
- Single vertical bars. GTM 11.5.6 spaces the one that means "such that". The library writes "divides" and "given" with no spaces, as a sign of operation. The GTM has no example of those.
- Negated set signs. They are written as the sign and then the indicator for a line through it, as GTM 12 does for other signs. The GTM has no example with a sign of set notation.
- No space after a comma in a script. GTM 3.1.3 leaves out the spaces around signs of comparison there. The library treats commas the same way.
- Function names in full. The 2025 revision of GTM 1.7 says, in 1.7.5, that "mathematical function abbreviations such as sin, arctan and min are not considered words", and its example `x√sin θ` writes `sin` in full. GTM 9 (2014), which has not been revised, writes `sin` as `s9`, as RUEB 10.12.2 would for an abbreviation. The note can be read as being only about where grade 1 indicators go, but the library takes it, as MathCAT's author does, to mean that function names are never contracted: `x sin 60` is `;x sin#fj`, where GTM 9.3.3 has `;x s9#fj`. The contracted forms of `sin`, `sinh`, `cosh`, `coth`, `arg`, `arcsin`, `arccos`, and `arctan` are still read.
- A triple prime is counted as two symbols, a double prime and a prime, when grade 1 indicators are chosen. UEB lists only those two.
- Primes without a grade 1 indicator. GTM 11.3 says that the prime sign needs one, and the library writes it. But RUEB 2.6.3 prints `X′` without, and the cells are a contraction only between letters (RUEB 10.6.5). So the reader reports a missing indicator only there.
- Longer words. A run of letters is checked against the alphabetic wordsigns and the shortforms, but not against every longer word that a shortform may be part of (RUEB Appendix 1).
- The brackets of a floor and a ceiling. Neither the GTM nor the RUEB lists a sign for them, so they are left out in UEB, and that is reported as `unsupported`.
- Angle brackets and the signs of less-than and greater-than. They are the same cells. The library reads an opening angle bracket where the sign has no space after it and a closing one follows later with no space before it, and less-than otherwise; and it reads a closing one only where an angle bracket is open. In a script, where signs of comparison have no spaces, `a<b>c` is read as `a` and a bracket, and the library reports that when it writes it.
- A hyphen is read as a minus sign and reported as `ambiguous`, and so is a less-than sign that may be an opening angle bracket, and a decimal point that may be a full stop. A less-than sign with a mark under or over it is not taken for a bracket.
- Signs of comparison UEB has no sign for. The GTM lists `≅` and RUEB Appendix 3 lists `≑`. The others, such as `≦`, `≲`, and `≟`, are written as the sign with what is under and over it (GTM 12), `@<.5"7`, and are read back as one sign.

## Things that are read, but not kept

- The length of an arrow. `⟶`, `⟹`, and the other long arrows stay long in the tree, in LaTeX, and in MathML. In braille they are written as arrows of ordinary length, since both codes show the length only where it means something (Rule 22.5.3, GTM 13.2), and they are read back as such. Braille arrows with a short or a long shaft are kept and reported as `unsupported`.
- Diagonal fraction lines. A fraction written with a slanted line inside fraction indicators is read as an ordinary fraction and reported. The tree has no place for the style of the line.
- Spacing. LaTeX spacing commands, and spaces in Nemeth other than those around comparison signs, after commas, and after function names, are passed over. In Nemeth the latter are reported, because a space there can carry meaning.
- `\left` and `\right`, `\dfrac` and `\tfrac`. Sizing is not kept, though `\left|` and `\right|` do say which way a bar faces.
- MathML attributes. All are ignored except the two on `<mfrac>` that make it something other than a fraction with a horizontal line, and `mathvariant` on a letter or a numeral. A `mathvariant` this library does not keep is reported; the rest are not.
- The argument of an unsupported LaTeX command is reported with the command, and then read as it is.
- `\mathrm` and `\mathit`. Around a word of two letters or more, they are the word, as `\text` has it, which is how units and names are typed (`5\,\mathrm{kg}`, `\mathit{rate}`). So `\mathit{AB}` is a name and not A times B. Around anything else their letters are the plain ones, so `\mathrm{d}x` is `dx` and `\mathrm{H_2O}` is `H_2O`. A word comes back as `\text`.
- A command or mathematics inside `\text` keeps the whole of it as unknown input, and reports it.

## Unfinished input

- The diagnostics say what is missing. They do not predict what will be typed, and a partial translation shows only what has been entered.
- Nemeth output for an unfinished fraction or radical is, by default, unfinished too: `\frac{1}{` becomes the opening indicator, the numerator, and the fraction line. An option closes such constructs instead.
- LaTeX output closes braces by default, so that it can be typeset, and MathML output is always well formed, with an empty `<mrow>` for a missing part. Neither invents content, but both are more complete in form than their source. The diagnostics are the record of what was actually entered.
- In Nemeth, what a cell means can depend on the cells after it. A prefix such as `(.k` followed by a space, or half an ellipsis, is read as well as it can be, and may be written back as something else.
- `\frac{1}` (no second argument yet) and `\frac{1}{` (second argument begun) are different trees and different braille: only the second has a fraction line.
- In TeX, `x^+1` has `+` as the superscript. So does the tree, and so does the braille. Input that is passing through such a state while being edited is translated as what it is at that moment.

## Source mapping

- Positions map between the two texts of one translation. There is no mapping across edits other than `Edit::transform_offset`, and node ids are not stable from one parse to the next.
- A position next to text with no counterpart is resolved by rules of thumb (stay with the same node; stay inside the part an indicator bounds; otherwise follow the affinity). These give sensible answers for the cases tested and are not derived from any standard.
- Offsets are bytes, UTF-16 units, or Unicode scalar values. Grapheme clusters are not considered. Within the subset this matters in one place: UnicodeMath has a combining mark after what it is over or under (`x̂`, `x⃗`), and an offset can fall between the two. A caller that moves a caret by grapheme cluster has to do that itself.

## Two texts of one expression

- `Linked` keeps what an author wrote where an edit to the other text does not touch it. Where it does, such as a space beside what was deleted, what stays is a guess.
- Braces that print nothing are not in the tree. After `\mathbb{R}`, which is not supported, what is added in braille goes after the brace, and what is added inside cannot be told from that.
- If no way to merge an edit says the right thing, the other text is written anew, and what was its author's own is lost. `Change::Rewritten` reports it. This happens mostly around input that is not supported.
- It is for two texts in one program. It does not merge edits that two people make at the same time.

## MathML

- The reader is not a conforming XML parser. It does not process document type declarations or entity declarations, does not check that names are valid, and does not resolve namespaces: a prefix is ignored, and an element of the right local name in a foreign namespace would be read as MathML. CDATA sections are reported, not read.
- Of the names that HTML and MathML have for characters, only those of characters the library has are decoded; they are listed in `mathml.rs`. Others, such as `&Bumpeq;` and `&eacute;`, are reported and kept as they are written.
- Delimiters are recognised by their characters, not by the operator dictionary's `fence` property or by `form` attributes.
- `<mfenced>` is not read.
- A token with more than one sign in it, as in `<mo>).</mo>` or `<mo>= −</mo>`, is read as one unknown sign. Signs and punctuation are split off a number or a name, not off each other.
- One ASCII letter in `<mtext>` with no typeface is kept as words, as in `<mtext>F</mtext>` after a degree sign. The braille codes write it as a letter, so it is read back as one.
- `cis`, as in `r cis θ`, is not a function name here: GTM 9.8 lists it, but the Nemeth Code does not, and LaTeX has no command for it.

## LaTeX

- The reader handles the mathematics inside math mode and nothing else. It does not expand macros, has no notion of environments, and does not process `%` comments or `\begin` and `\end`.
- Unicode characters are accepted for the letters, signs, scripts, and fractions in the subset (`α`, `×`, `≤`, `²`, `½`). Other characters are reported.
- A capital Greek letter that has no LaTeX command because it looks like a Latin letter (capital alpha, for instance) is written as the character itself and reported.
- A letter in a typeface is written with one command to a letter (`\mathbf{A}\mathbf{B}`), and `\mathcal` for script, which standard LaTeX defines for capitals only. `\mathbf{AB}` is read, and kept when the other text of `Linked` is edited. `\boldsymbol{v}`, bold italic in print, is read as bold.

## AsciiMath

- The reader was compared once with the output of the reference implementation (see `docs/comparisons.md`), and not with what a browser shows. The comparison is not repeated by the tests.
- `P(x)/2` puts only the `x` over the line, as the reference does. Only `f`, `g`, and names such as `sin` take their brackets with them. `f'(x)/2` puts only the `x` over the line too, and that is reported.
- `a/b/c` is a fraction and then a solidus, as in the reference, and is reported.
- Vertical bars are paired by the rule that the LaTeX reader uses, which is not the one in the reference. For bars within bars, such as `|x+|y||`, the groups can differ. The characters printed are the same, but what is over a fraction line next to such a bar can differ too.
- Matrices are read as brackets and commas, and reported.
- `tt(ab)`, and anything else applied with a symbol that is not supported, keeps its argument without the brackets, so it is written back as `tt ab`.
- The long arrows have no names of their own and are written as ordinary ones.
- Line breaks, backquotes around mathematics in a page, and options that a page can set, such as a comma for the decimal point, are not known to the reader.

## UnicodeMath

- Nothing here has been typed into Word. The reader follows the note, and where Word does otherwise, Word is what people will meet.
- Matrices, equation arrays, boxes, phantoms, smashes, colour, and sizes are kept as they are written, not read.
- A space between operands is not printed, so `a b` is read as `ab`, as the note says. Spaces for their own sake, such as `\thinsp`, are not kept.
- Function names are only the ones the library knows. The note lets a document add more.
- Unusual combinations, such as a bar over an equals sign or a prime on `lim` that has a limit, are sometimes written in a way that would be read back as something else. That is reported each time as `ambiguous`, but the property test that checks for no such reports on ordinary trees leaves UnicodeMath out for now.
- Scripts directly after a sign are on the sign, as in LaTeX: `=_2` is a subscript on the equals sign. Scripts on the left after a sign need a space first.

## Office Math

- Nothing here has been opened in Word. The reader and the writer follow the standard, and the validator in Microsoft's Open XML SDK accepts what is written. That does not show how Word displays it, or that Word writes everything as the standard says.
- Only the element `<m:oMath>` is read and written, not `.docx` files or the linear format that can be typed in Word.
- How far a sum, an integral, or a function goes is not seen in print, and the library chooses by a rule of its own. In Word this can change which characters are selected together or the space around a sign. It is not reported, since the characters are the same.
- Where the limits of a sum go if the formula does not say is a setting of the document. The reader takes the usual one.
- Boxes, spacing, alignment, breaks, sizes, and fonts are not kept.
- The prefix `m` is written, with `w` for anything kept from Word's own elements. A reader of the output that looks only for other prefixes would not find it.

## Robustness and resources

- Parsers bound nesting depth (64 by default), tree height, input length (1 MiB by default), and the number of diagnostics. Past the depth limit input is kept as an unknown node, not parsed.
- A tree built by hand, not by a parser, can be arbitrarily tall. The renderers stop at the height limit, but the tree's own methods, and dropping the tree, recurse and can exhaust the stack on a tree thousands of levels tall.
- The whole input is reparsed after every edit. That is fast for single expressions and has not been measured for anything larger.
- The time to read is in proportion to the length, with exceptions: tens of thousands of primes in a row in UEB take time in proportion to the square of their number, and so do as many upright letters in a row in Office Math that are not a word.
- At the deepest nesting it reads, the library takes up to about 270 KB of stack when it is optimised, a quarter of the 1 MB that Windows gives a program's main thread and that WebAssembly has. Without optimisation the LaTeX reader takes more than 1 MB, so a debug build may need a thread with a larger stack.
- Each writer reads back what it wrote, and reports it if it would be read as something else. Except in UEB, that is not done for what nests too deeply to be read at the limit that the caller set.
- Fuzzing has been done by hand, for minutes and not for days, and is not run continuously. `fuzz/README.md` says how.

## Other

- The API is unstable and will change.
- Bindings for JavaScript, Python, Swift, and Kotlin are in `bindings/`, but none is published to a package registry yet, and there is no C API.
- The tests run on Linux, macOS, and Windows in continuous integration. The library has no dependencies, forbids unsafe code, and uses nothing specific to an operating system. It is also compiled there for WebAssembly (`wasm32-unknown-unknown`), Android (64-bit and 32-bit ARM), and iOS, but it has not been run on any of those, so nothing shows that the tests pass on them.
- The comparison with MathCAT covers only this library's subset.
