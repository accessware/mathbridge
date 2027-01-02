# Notation coverage

This document says exactly what MathBridge reads and writes in each notation, which rules of the braille codes it implements, and which tests stand behind each of them. Anything not listed here is not supported. Unsupported input is never dropped silently: it is kept in the tree as an unknown node and reported with a diagnostic of class `unsupported`.

The subset is small on purpose. See `docs/limitations.md` for what is missing and for the places where the library's reading of a rule is its own, and `docs/roadmap.md` for what might come next.

## What the shared tree can hold

| Construct | Notes |
|---|---|
| Numbers | ASCII digits with at most one decimal point, which may come first (`.5`) or last (`3.`), and with commas grouping the digits before the point (`1,000`). Every notation in print reads a point after the digits as a decimal point where something follows it, and at the very end of the input as a full stop, which is reported as `ambiguous`; a decimal point at the end is written with an empty group after it where the notation has one (`3.{}` in LaTeX, `3.{::}` in AsciiMath, `3.〖〗` in UnicodeMath), and MathML and Office Math, which have none, report it. |
| Identifiers | English letters, lower case and capital, and Greek letters, lower case and capital, one letter each; `∞`, `∂`, and `∇`; the currency signs `$`, `¢`, `£`, `¥`, `€`, `₣`, and `₦`; and the function names `arccos arcsin arctan arg cos cosh cot coth csc det exp inf lim ln log max min mod sec sin sinh sup tan tanh`. |
| Letters in a typeface | English letters in bold, double-struck, script, Fraktur, and sans-serif type, and Greek letters in bold, held as Unicode's mathematical letters (`𝐯`, `ℝ`, `ℒ`, `𝔤`, `𝗁`, `𝛂`). A letter in italic is the plain letter, and one in bold italic the bold one, since letters in mathematics are italic anyway. Numerals in bold, double-struck, and sans-serif type, with their digits as Unicode's mathematical digits (`𝟎`, `𝟙`, `𝟣`) and their decimal point and commas plain; Unicode has no script or Fraktur digits. Not bold script or Fraktur, or monospace. |
| Shapes | `∠`, `△`, `□`, `○`, `⬠`, `⬡`, `▭`, `▱`, `◊`, `☆`, the filled `▲`, `■`, and `●`, and a circle with a letter or a numeral up to twenty in it (`Ⓐ`, `ⓐ`, `⓪`, `①` to `⑳`). They are identifiers in the tree, whether they name something (`△ABC`) or stand for something left out (`2+□=5`). UEB has no sign for `▭`, `◊`, or `☆`. |
| Signs of operation | `+`, `−`, `±`, `∓`, `×`, `⋅`, `÷`, `/`, `∪`, `∩`, `∖`, `∧`, `∨`, `∗`, the signs in a circle `⊕ ⊖ ⊗ ⊙`, and the single vertical bar `\|` that means "divides" or "given". |
| Signs of comparison | `=`, `≠`, `<`, `>`, `≤`, `≥`, `∈`, `∉`, `∋`, `∌`, `⊂`, `⊄`, `⊃`, `⊅`, `⊆`, `⊈`, `⊇`, `⊉`, `≡`, `≈`, `≅`, `≃`, `∝`, `∥`, `⟂`, `≪`, `≫`, the compounded and modified signs `≦ ≧ ≲ ≳ ⫅ ⫆ ≐ ≑ ≗ ≜ ≟`, which are the same whether print gives the character or the sign with its marks (`\underset{=}{<}`, `\overset{?}{=}`), the negations `≢ ≉ ≇ ≄ ≁ ∦ ≮ ≯ ≰ ≱`, `∴` and `∵`, which need nothing before them, the arrows `→ ← ↔ ↑ ↓ ↕ ⇒ ⇐ ⇔ ⇑ ⇓ ⇕ ↗ ↘ ↖ ↙ ⇄ ⇆ ⇉ ⇇ ⇌ ⇋ ⇀ ⇁ ↼ ↽ ↦ ↤`, the negated arrows `↛ ↚ ↮ ⇏ ⇍ ⇎`, and the long forms `⟶ ⟵ ⟷ ⟹ ⟸ ⟺ ⟼ ⟻`, ratio `∶` and proportion `∷`, `∼` after an operand, and the single vertical bar `∣` that means "such that". |
| Signs before an operand | `∀`, `∃`, `∄`, `¬`, `∼` with no operand before it (it means "not"), and the `!` of `∃!`. |
| Punctuation | `,`, `:`, `;`, `.`, and `?`. |
| Something left out | A blank to be filled in, `_` in the tree, whatever its length in print, and a `?` where an operand would be. |
| Quotation marks and dashes | `“ ”`, `‘ ’`, `« »`, `–`, and `—`, each a sign of its own. Two marks that go together are not a group. |
| Words | Words and abbreviations: English letters, with single spaces, full stops, hyphens, and apostrophes. In UEB, 160 words are contracted and the rest spelled out. |
| Other signs | `∅`; `!` (factorial) and `%` after an operand; `…` and `⋯` (ellipses), which stand where an operand would. |
| Groups | `( )`, `[ ]`, `{ }`, `⟨ ⟩`, `⌊ ⌋`, `⌈ ⌉`, a pair of vertical bars (an absolute value), and a pair of double ones `‖ ‖`, closed or still open. |
| Fractions | A numerator over a denominator, with a horizontal line. |
| Radicals | Square roots and roots with an index. |
| Scripts | A superscript, a subscript, or both, on the right of a base. The base may be a single vertical bar, which then means "evaluated at". |
| Modified expressions | Anything printed directly over an expression, under it, or both, to any number of layers: one or more bars, `^ ˇ ∼ ˙ ¨ ⃛ ∘ ⌒ ⌣`, the arrows `→ ← ↔`, `?`, a brace or a bracket on its side, or an expression, such as a limit. UEB has no sign for a few of the marks. |
| Large operators | `∑ ∏ ⋂ ⋃ ⋀ ⋁` and `∫ ∬ ∭`, with limits over and under them or at the side. |
| Primes | `′`, `″`, and `‴`. As in TeX, primes are the first items of a superscript: `x′²` is `x` with the superscript `′2`. |
| Nesting | Any of the above inside any other, to a depth of 64. |
| Tables | Matrices, determinants, cases, and aligned equations: rows of cells. Each column is set at the left, in the middle, or at the right, and can have a line after it. The rows need not be equally long. Brackets, bars, or a brace around one are a group with the table in it. Braille has those with delimiters around them, on a line for each row; see [Nemeth](#nemeth) and [UEB](#ueb) for what is left out. |
| Unfinished forms | Each of the above with a part missing or not yet closed. |

## LaTeX

### Read

| Input | Read as |
|---|---|
| Digits and `.` | A number. Under a script or as an unbraced argument, one digit, as in TeX. |
| Letters | One identifier each. |
| `+ - * / = < >` | Operators. `-` is read as the minus sign U+2212. `*` is the asterisk `∗`. |
| `\pm \mp \times \cdot \div` | Signs of operation. |
| `'`, `\prime` | A prime. As in TeX, `'` begins the superscript, and a `^` straight after primes continues it (`x'^2`). |
| `!`, `\ldots`, `\dots`, `\cdots` | The factorial sign; the ellipsis (`\ldots` and `\dots`) and the midline ellipsis. |
| `\le \leq \ge \geq \ne \neq \lt \gt` | Signs of comparison. |
| `\leqq \geqq \lesssim \gtrsim \subseteqq \supseteqq \doteq \doteqdot \Doteq \circeq \triangleq` | Signs of comparison. `≟` has no command, and is written `\overset{?}{=}`. |
| `\equiv \approx \cong \ncong \simeq \nsim \propto \varpropto \parallel \nparallel \perp \bot \nless \ngtr \nleq \ngeq \ll \gg \therefore \because` | Signs of comparison. |
| `\cup \cap \setminus \smallsetminus \backslash` | Signs of operation. |
| `\in \notin \ni \owns \subset \supset \subseteq \supseteq \nsubseteq \nsupseteq` | Signs of comparison. |
| `\forall`, `\exists`, `\nexists`, `\neg`, `\lnot` | Quantifiers and "not". `\exists!` is `∃` and then `!`. |
| `\land \wedge \lor \vee` | Signs of operation. |
| `\oplus \ominus \otimes \odot` | Signs of operation in a circle. |
| `\sim`, `~` as a character in MathML | A tilde. |
| `\to \rightarrow \leftarrow \gets \leftrightarrow \uparrow \downarrow \updownarrow \Rightarrow \Leftarrow \Leftrightarrow \mapsto` | Arrows. |
| `\Uparrow \Downarrow \Updownarrow \nearrow \searrow \nwarrow \swarrow \rightleftarrows \rightleftharpoons` | Arrows. |
| `\leftrightarrows \rightrightarrows \leftleftarrows \leftrightharpoons \rightharpoonup \rightharpoondown \leftharpoonup \leftharpoondown \mapsfrom \longmapsfrom` | Arrows. |
| `\nrightarrow \nleftarrow \nleftrightarrow \nRightarrow \nLeftarrow \nLeftrightarrow` | Negated arrows. `\not` before an arrow or `\exists` gives the same sign. |
| `\_`, one or more, also in `\text`; and `\underline{\quad}`, `\underline{\hspace{1cm}}`, and others with nothing but space in them | A blank to be filled in. |
| `\\|`, `\Vert`, `\lVert`, `\rVert` | Double vertical bars, paired as single ones are. |
| `\longrightarrow \longleftarrow \longleftrightarrow \Longrightarrow \implies \Longleftarrow \impliedby \iff \Longleftrightarrow \longmapsto` | Long arrows. |
| `\not` | The negation of the sign after it, if that is a sign of comparison whose negation is in the table above. Before anything else it is `unsupported`. |
| `\emptyset`, `\varnothing` | The empty set. |
| `\alpha` to `\omega`, `\varepsilon`, `\varphi`, and the capital Greek letters that have commands | Identifiers. |
| `\mathbf`, `\boldsymbol`, `\bm`, `\mathbb`, `\mathcal`, `\mathscr`, `\mathfrak`, `\mathsf` | The letters and numerals of the argument in the typeface. Anything else in it is read as it is, and that is reported. Written: `\mathbf`, `\boldsymbol` for a Greek letter, `\mathbb`, `\mathcal`, `\mathfrak`, `\mathsf`, one command to a letter or a numeral. |
| `\sin`, `\log`, and the other function names above | Function names. |
| `,` | A comma between items. Directly between one to three digits and exactly three digits, as in `1,000`, it is still read that way, as TeX sets it, and reported as `ambiguous`. |
| `{,}` between two digits | A comma inside the numeral. |
| `;`, `?`, `.` | Marks of punctuation. A `.` straight after a digit is a decimal point, except at the very end of the input, where it is a full stop and reported as `ambiguous` (see Numbers above); `3{.}` is a numeral and a full stop anywhere, and `3.{}` a numeral with a decimal point. |
| `:` | Between two numerals, or in a row with `::`, a ratio sign, and otherwise a colon. Where it could be the other, that is reported as `ambiguous`: it is not directly in braces (`\{x: x>0\}`) or in a row with an arrow (`f: X\to Y`). |
| `\colon` | A colon, never a ratio sign. |
| `::` | A proportion sign. |
| `“ ” ‘ ’ « »`, `"`, `` ` `` | Quotation marks. A `"` opens or closes by what is before it. |
| `–`, `—` | Dashes. Outside `\text`, a `–` is reported as `ambiguous`, since it may be a minus sign. Two hyphens are two minus signs. |
| `( ) [ ]`, `\{ \}`, `\lbrace \rbrace \lbrack \rbrack \lparen \rparen`, `\langle \rangle`, `\lfloor \rfloor`, `\lceil \rceil` | Delimiters, paired into groups. |
| `\pmod`, `\bmod`, `\mod` | The function name `mod`, which `\pmod` puts in parentheses with its argument. So is text that says only "mod". Written: `\pmod{n}` for `(mod n)`, and `\bmod` elsewhere. |
| `\|`, `\vert` | A vertical bar. Read from left to right, it closes a pair if one is open directly around it and an operand comes before it, and opens one otherwise. Pairings that could be otherwise are reported as `ambiguous`. A bar after an operand that gets no partner is a single one: see below. |
| `\mid` | A single vertical bar. |
| `\lvert`, `\rvert` | A left and a right vertical bar. |
| `\left`, `\right` | A pair: `\left` begins a group that only its own `\right` closes, and a bracket inside pairs with another or with none, as in TeX. `.` is a delimiter that prints nothing, which the tree keeps as `""`: `\left\{ x \right.` is a brace closed by nothing. `\left. x^2 \right|_0^1` is `x^2` and a bar that carries the scripts, as without `\left.`. A `\right` with no `\left` sizes the delimiter after it. The writer uses them only where a delimiter prints nothing or something left open inside would take the closing one. |
| `{ ... }` | Invisible grouping. It is kept only where it changes what a script attaches to. |
| `\frac{}{}`, `\dfrac`, `\tfrac` | A fraction. The size variants are read as `\frac`. |
| `\binom{}{}`, `\dbinom`, `\tbinom` | A binomial coefficient: a pair of parentheses with one thing over another in it. |
| `\genfrac` | One thing over another with no line, if the thickness is zero, in parentheses, brackets, braces, or nothing. With no thickness and no delimiters it is a fraction. Any other is `unsupported`. |
| `\sqrt{}`, `\sqrt[]{}` | A radical. |
| `^`, `_` | Scripts. With nothing before them, as in `{}^{14}C`, they are left scripts of what comes next. |
| `²`, `₁`, `½`, and the other characters that are scripts or fractions | What they stand for: `x²` is `x^2`, and `½` is `\frac{1}{2}`. In `\text` they are so in a unit or a chemical formula, and are otherwise characters like others. |
| `°`, `\degree` | A degree: `^\circ`, as it is written in TeX. After a sign of operation or comparison, as in `1+°C`, it is on nothing. |
| `\bar \overline \underline`, `\hat \widehat`, `\check`, `\tilde \widetilde`, `\dot \ddot \dddot`, `\mathring`, `\vec \overrightarrow \overleftarrow \overleftrightarrow`, and the same with `under`, `\overbrace \underbrace \overbracket \underbracket` | A mark over or under the argument. `\bar` and `\overline` are the same. A `^` after `\overbrace`, or a `_` after `\underbrace`, puts a label beyond it. |
| `\overset{}{}`, `\stackrel{}{}`, `\underset{}{}` | The first argument over or under the second. |
| `\underaccent{\hat}{}`, and with any other accent | The accent under the second argument. |
| `\sum \prod \bigcap \bigcup \bigwedge \bigvee`, `\lim \max \min \sup \inf \det`, `\varlimsup \varliminf` | `^` and `_` after these are limits over and under them, as in a displayed formula, and so are those after `∑` and the other signs themselves; `\nolimits` puts them at the side. |
| `\int \iint \iiint \oint` | Integral signs, the last with a circle over it. `^` and `_` after these are scripts, unless `\limits` comes between. |
| `\infty`, `\circ`, `\frown`, `\smile` | `∞`, `∘`, and the arcs `⌢` and `⌣`. |
| `\partial`, `\nabla`, `\%`, `\&` | `∂`, `∇`, `%`, and `&`. A `%` with no backslash begins a comment in TeX, and is reported. |
| `\$`, `\pounds`, `\yen` | `$`, `£`, and `¥`. The other currency signs have no command for mathematics, and are read and written as characters, which is reported when they are written. |
| `\angle`, `\triangle`, `\square \Box`, `\bigcirc`, `\lozenge \Diamond`, `\blacktriangle`, `\blacksquare` | Shapes. The others have no command, and are read and written as characters, which is reported when they are written. |
| `\operatorname{}` | Around letters and nothing else, one name of those letters, as a multi-letter `<mi>` is (`\operatorname{Var}`). A name of several letters that is not a known function name is written this way. Around anything else, reported as unsupported. |
| `\mathrm{}`, `\mathup{}`, `\mathit{}` | Around two letters or more and nothing else, a word, as `\text` has it (`\mathrm{cm}`, `\mathit{rate}`). Around anything else, what is in it, with its letters plain (`\mathrm{d}x`, `\mathrm{H_2O}`). |
| `\mathtt{}` | The same, reported as `unsupported`: neither braille code has a sign for this typeface. |
| `\text{}`, `\textrm{}`, `\mbox{}` | Words. Spaces at either end are passed over. With a command or mathematics inside, the whole is `unsupported`. Quotation marks and dashes inside, with the ligatures ``` `` '' ` ' -- --- ```, are operators as they are outside, and an apostrophe in a word is part of it. A slash with a letter on each side, in a text that is one word, is a sign between two words, so `\text{ m/s}` is read as `\text{ m}/\text{s}`, and a script after the text is on the last of them. A text with something over or under it is divided in the same way, and what is over or under it is over all of the pieces. Print writes two such words and the slash as one text again, `\text{ m/s}`, whichever way they were typed. So is a dot, as in `\text{N·m}`. A script that is a character is one on the unit before it, so `\text{m²}` is `\text{m}^2`, and a chemical formula is letters, so `\text{H₂O}` is `\mathrm{H_2O}`. This is so in every notation with text, since braille writes no slash inside a word (GTM 2.10; Nemeth Examples 4-15, 20-46, and 20-48). A text of several words is prose, as in `\text{if a/b then}`, and keeps its slash, unless a numeral is before the units, as in `\text{at 60 km/h}`. A numeral among the words is a number, so `\text{for 2 days}` is `\text{for }2\text{ days}`, with a fraction (`½`, `1/2`), an exponent that is a character, a currency sign, `%`, or a mark of punctuation next to it. One that is a word with letters is a number and a text with no space between them: `\text{1st}` is `1\text{st}`, `\text{3-day}` is `3\text{-day}`, and `\text{type-2}` is `\text{type-}2`. The hyphen between two numerals is a sign of its own, U+2010, which is not a minus sign: `\text{10-20}` is `10\text{-}20`. Brackets around words are brackets, so `\text{(2 of 3)}` is `(2\text{ of }3)`, also where the two are in different texts, as in `\text{(if }x\text{)}`; after an operand they stay in the text, except those of `\text{(mod 7)}`, which is `\pmod{7}`. A degree sign after a numeral is one, so `\text{20 °C}` is `20^\circ C`. Letters straight after a numeral are its unit, so `\text{20yr}` is `20\text{ yr}`, and a name of up to three letters with digits is letters and numerals, so `\text{x2}` is `x2` and `\text{H2O}` is `H2O`. Signs of operation and comparison are signs, and a letter next to one is a letter, so `\text{if x = 2}` is `\text{if }x=2`; in such a text a hyphen or a slash with spaces around it is a sign too. |
| Spaces, `\,` `\:` `\;` `\!` `\ ` `\quad` `\qquad` | Passed over. |
| `$ ... $`, `$$ ... $$` around the whole input | Passed over. |
| `\begin{equation} ... \end{equation}` around the whole input, and the same with `equation*`, `displaymath`, and `math` | Passed over. Without the `\end`, reported as `incomplete`. |
| `\label{}`, `\nonumber`, `\notag` | Passed over, with the name in the braces. |
| `\tag{}`, `\tag*{}` | One thing that was not understood, with what is in the braces, reported as `unsupported`. |
| `matrix`, `pmatrix`, `bmatrix`, `Bmatrix`, `vmatrix`, `Vmatrix`, `smallmatrix` and the same with delimiters, `cases`, `dcases`, `rcases`, `drcases`, `array`, `aligned`, `align`, `flalign`, `split`, `eqnarray`, `gathered`, `gather`, and those with `*`, in `\begin{} ... \end{}` | A table, in the delimiters that the environment prints. `&` begins a cell, and `\\` or `\cr` a row; a `\\` with nothing after it but the `\end` begins none. `\\[2pt]` and `\\*` are passed over as `\\` is. In the argument of `array`, `l`, `c`, `r`, `\|` between columns, `*{3}{c}`, and `@{}` with nothing in it or only space are read. A line at the side of the table, `\hline`, `\cline`, `\multicolumn`, `\intertext`, and any other kind of column are `unsupported`. |
| `\begin{} ... \end{}` otherwise | Not read. The whole, with what is in it, is one thing that was not understood, reported as `unsupported`; without its `\end`, it goes on to the end of the braces it is in or of the input, and is `incomplete` as well. An `\end` with nothing to end is `malformed`. |

Print does not show which kind a single vertical bar is. The first one directly inside braces, after an operand, is read as "such that", so is one straight after what `∃` introduces (`∃x∣`, `∃x∈A∣`), and every other as the unspaced bar ("divides", "given"). The reading is reported as `ambiguous` if it is in doubt: in braces, if no condition seems to follow; elsewhere, if a sign of comparison does. A bar whose partner could still come is reported as `ambiguous` too. MathML is read the same way.

Anything else is reported. A command that is not known is `unsupported`, unless the input ends with it and it is the beginning of a known command, in which case it is `incomplete`.

### Written

`\frac` and `\sqrt` always have braces. A script is written without braces only when it is a single digit, letter, or Greek-letter command. `≤`, `≥`, and `≠` are written `\le`, `\ge`, and `\ne`. A function name is written as its command, followed by a space when what comes next is a letter, a digit, or a command (`\sin x`, `\sin^2 x`). A comma inside a numeral is written `{,}`. A single vertical bar of either kind is written `\mid`, and `|` where it has scripts; if print would be read as the other kind, that is reported. A colon is written `\colon` where `:` would be read as a ratio sign or be in doubt, and a full stop after a numeral `{.}`. Quotation marks and dashes are written as text, with TeX's ligatures (``\text{``}``, `\text{--}`), and `«` and `»` as themselves. A negated sign is written with `\not`, except for `\ne` and `\notin`. Primes that begin a superscript are written `'`. Vertical bars are written `|`, or `\lvert` and `\rvert` where `|` would be read as facing the other way or is still without its partner. Double ones are written `\|`, or `\lVert` and `\rVert` in the same way. A blank is written `\_\_\_`. By default, braces that the source left open are closed (`Unclosed::Close`); parentheses never are.

## AsciiMath

The language is the one described at <https://asciimath.org>. Where that leaves something open, the reader does what the reference implementation, `ASCIIMathML.js` 2.5.2, does. See [`docs/comparisons.md`](comparisons.md#comparison-with-asciimathmljs) for how far the two agree.

### Read

| Input | Read as |
|---|---|
| Names and signs | The longest name that fits, as in the reference: `sinx` is `sin` and `x`. A backslash before a name is passed over, and the TeX names that the site lists are read too. |
| Digits and `.` | A number, all of it one symbol, so that `x^12` is x to the twelfth. |
| `"1,000"` | A number with commas. Without the quotation marks the comma is a comma, and that is reported as `ambiguous`. |
| `+ - * ** // \\ xx -: @ +- -+ nn uu ^^ vv` | Signs of operation. |
| `o+ oplus o- ominus ox otimes o. odot` | Signs of operation in a circle. |
| `= != < > <= >= in !in sub sup sube supe`, and `!` before the last four | Signs of comparison. |
| `-= !-= ~= ~~ prop _\|_ mlt mgt ll gg :. :'` | Signs of comparison. |
| `-> rarr larr harr uarr darr => <=> rArr lArr hArr dArr rightleftharpoons \|->` | Arrows. |
| `AA EE not ~ O/ oo ... cdots` | Quantifiers, "not", the tilde, the empty set, infinity, and the ellipses. |
| `alpha` to `omega`, and the capital Greek letters that have names | Identifiers. `epsilon` and `varepsilon` are both `ε`; the reference prints `ɛ` for the second. |
| `mathit`, `italic`, `tt`, `mathtt` | The argument, with its letters plain. For `tt` and `mathtt` that is reported as `unsupported`. |
| `bb`, `mathbf`, `bbb`, `mathbb`, `cc`, `mathcal`, `fr`, `mathfrak`, `sf`, `mathsf` | The letters and numerals of the argument in the typeface, as in LaTeX. Written with the first of each pair, and with brackets: `bb(v)`, `bb(0)`. |
| `CC NN QQ RR ZZ` | `ℂ ℕ ℚ ℝ ℤ`, which are written so. |
| `sin`, `log`, and the other function names of the site that the tree has | Function names. One goes with what comes after it, so `sin x/2` is a fraction with `sin x` over the line. `f` and `g` do so only before a bracket. |
| `( ) [ ] { }`, `(: :)`, `<< >>`, `langle rangle` | Delimiters. The last three are angle brackets. Around an argument, a script, or a part of a fraction, they only group, and are not in the tree. |
| `floor`, `ceil`, `\|__ __\|`, `lfloor rfloor`, `\|~ ~\|`, `lceiling rceiling` | A floor and a ceiling, which stay in the tree wherever they are. Written: `floor(x)` and `ceil(x)`. The brackets are signs to AsciiMath, which puts only the first of them under the line of `1/\|__x__\|`; here they enclose what is between them. |
| `{: :}` | Invisible brackets. They group, and `:}` can stand for a right bracket that is not printed. |
| `\|`, `\|:`, `:\|`, `:\|:`, `abs(x)` | Vertical bars: one to be paired, a left one, a right one, and a single one; and an absolute value. |
| `norm(x)` | Double vertical bars. |
| `"___"` | A blank to be filled in: low lines in text, of any number. Outside text `_` begins a subscript. |
| `a/b`, `frac(a)(b)` | A fraction. |
| `[[a,b],[c,d]]`, `((a,b),(c,d))`, `\|[a,b],[c,d]\|` | A table in those brackets: rows in `( )` or `[ ]`, with commas between them, and as many cells in each. In the other brackets, such as `{ }`, only rows in `[ ]` or rows before `:}` are. A column with only a bar in every row is a line between the two beside it. The cells are centred, or at the left before `:}`. One row in parentheses, as in `((a,b))`, is reported as `ambiguous`. |
| `{[a,b],[c,d]:}`, `{:[a,b],[c,d]:}` | A table with a brace before it and nothing after it, as cases have, and one with nothing around it. |
| `((n),(k))`, `{:(n),(k):}` | A matrix of two rows with one entry in each, in parentheses: one thing over another, in parentheses or in nothing. In parentheses it is reported as `ambiguous`, since it may be a column vector, which `([n],[k])` is. |
| `sqrt x`, `root(3)(x)` | Radicals. |
| `^`, `_`, `'` | Scripts and primes. A minus sign straight after `^`, `_`, or `/` goes with what follows it (`x^-1`). |
| `²`, `₁`, `½`, and the other characters that are scripts or fractions | What they stand for: `x²` is `x^2`, and `½` is `1/2` as one thing. |
| `°` | A degree: a ring in a superscript, which is written `^@`. After a sign of operation or comparison it is on nothing. |
| `$` and the other currency signs | Identifiers, which are written as the characters. |
| `del`, `grad`, `/_`, `/_\`, `square`, `%` | `∂`, `∇`, `∠`, `△`, `□`, and the percent sign. The other shapes have no name, and are read and written as characters. |
| `sum prod nnn uuu ^^^ vvv lim min max` | `_` and `^` after these, and after `∑` and the other signs themselves, are limits under and over them. |
| `int`, `oint` | `_` and `^` after them are scripts. |
| `hat bar ul vec tilde dot ddot overarc ubrace obrace` | A mark over or under the argument. |
| `overset(a)(b)`, `stackrel(a)(b)`, `underset(a)(b)` | The first argument over or under the second. |
| `dx`, `dy`, `dz`, `dt` | Two letters that stay together, as in `dy/dx`. |
| `"..."`, `text(...)` | Words. In quotation marks, a function name is still a function name. |
| `“ ” ‘ ’ « » – —` | Quotation marks and dashes, also in text. The straight `"` is taken by text. |
| `and`, `or`, `if` | Words. |
| The characters themselves, such as `≤` or `α` | The same signs and letters. |

These are kept and reported as `unsupported`: the typefaces `bbsf`, `bbfr`, `bbcc`, `sfit`, `bbit`, and `bbsfit`, `color`, `cancel`, and every symbol of the site that is not in the tree, such as `ox` and `gcd`.

A few things are not read as the reference implementation prints them, because what it prints cannot have been meant. `x^2_1` is read as `x_1^2`, `y'/2` as a fraction with the whole of `y'` over the line, and `^2` with nothing before it as a script with no base. Each is reported.

### Written

As few spaces and brackets as will be read back the same: `x^2`, `a_(n+1)`, `(a+b)/c`, `2 pi r`. Names in letters (`xx`, `in`, `nn`) and arrows have a space on both sides. Roots and marks always have brackets (`sqrt(x)`). A single vertical bar is `|` if it is the only one within the brackets around it, and `:|:` otherwise. `{: :}` goes around what would be taken by a function name before it or could not carry a script (`sin{:x/2:}`, `{:1/2:}^2`), and an empty pair goes before brackets within brackets that would be printed as a matrix (`({::}(a,b))`). The rows of a table are in `[ ]`, and one with fewer cells than the others is filled up with empty ones. A table of one cell is reported, and only what is in it is written. A sign with no name is written as the character itself. What the source left open is closed by default; `Unclosed::AsTyped` leaves it open.

## UnicodeMath

UnicodeMath is the linear format of Word's equation editor, the text that is typed before it is built up: Unicode Technical Note 28, version 3.3. Where the note leaves something open, the reader does what UnicodeMathML, the implementation it points to, does.

### Read

| Input | Read as |
|---|---|
| Letters and digits side by side | One operand. A space ends one, and is not printed. |
| `a/b`, `⁄` | A fraction of the operands on each side. Brackets that are all there is of a part are not printed; two pairs leave one. Fractions go from left to right: `a/b/c` has `a/b` over the second line. |
| `a¦b`, `\atop` | One thing over another with no line. `(n¦k)` is a binomial coefficient. |
| `\/` | A solidus that is not a fraction line. |
| `_`, `^` | Scripts. A script is an operand or what brackets hold; scripts go from right to left, so `a^b^c` is a to the b to the c. `a^b_c` is the same as `a_c^b`. A `,` or `.` with a letter or a digit after it belongs to a subscript, as in `a_i,j`. |
| `_2^4 He`, `(_2^4)He` | Scripts on the left. |
| `²`, `₁` and the other script characters | Scripts. |
| `½` and the other characters that are fractions | Fractions. |
| `'`, `″`, `‴` | Primes. |
| `°` | A degree: a ring in a superscript, on what is before or on nothing. It is written so, before any subscript, as a prime is. |
| `┬`, `┴` | Something under or over what is before. |
| `√x`, `√(x+1)`, `∛x`, `∜x`, `√(n&x)`, `\root n\of x` | Radicals. |
| `∑ ∏ ⋃` and the other large operators, `lim`, `max`, `min` | Their `_` and `^` are under and over them. What they apply to follows `▒` or a space. |
| `∫ ∬ ∮` and the other integrals | Their `_` and `^` are scripts. |
| `sin`, `log`, and the other function names | A name, when the letters are exactly the name. What it applies to follows U+2061, a space, or brackets, and is one operand with it: `sin x/2` has `sin x` over the line. |
| `( ) [ ] { } ⟨ ⟩ ⌊ ⌋ ⌈ ⌉` | Brackets. They need not match: `[0,1)`. |
| `├`, `┤` | Make what follows them a left or a right bracket, or with a space, none. |
| `〖 〗` | Brackets that are not printed. |
| `\|`, `‖` | Vertical bars, paired as in AsciiMath. A bar with scripts is "evaluated at". |
| `x̂`, `x⃗`, and the other combining marks | A mark over or under what is before. |
| `¯x`, `▁x`, `⏞ ⏟ ⎴ ⎵ ⏜ ⏝` | A bar over or under, and a brace or a bracket over or under, what follows. Scripts after a brace are its labels. |
| `⒜x` | An absolute value. |
| `\alpha`, `\le`, and the other keywords of the note's appendix B | The characters they stand for. A space after one is taken with it. |
| `<= >= /= +- -+ -> << >> ~= ::` | The signs they stand for. A `/` before a sign puts a stroke through it. |
| `\` before a sign | Only that sign: `a+\-b` is a plus and a minus. |
| `"..."` | Words. `\"` is a quotation mark in them. |
| `■(a&b@c&d)`, and `⒨`, `ⓢ`, `Ⓢ`, `⒱`, `⒩` | A table, with nothing around it, or in `( )`, `[ ]`, `{ }`, `\| \|`, or `‖ ‖`. `&` begins a cell and `@` a row. |
| `█(a&=b@c&=d)` | Equations one under another: a table whose columns are at the right and at the left by turns. |
| `Ⓒ(a&b@c&d)`, `{■(a&b@c&d)┤` | A table with a brace before it and nothing after it, as cases have. |
| `ⅆ ⅇ ⅈ ⅉ ⅅ` | The letters d, e, i, j, D. |
| Math italic letters, U+2212 | Letters and a minus sign, as Word writes them. |

Kept as they are written and reported as unsupported: boxes (`□`, `▭`), phantoms and smashes, colour, sizes, `#` labels, and keywords that are not in the appendix.

### Written

As few spaces and brackets as will be read back the same: `x^2`, `x_(n+1)`, `(a+b)/2`, `x^2 y`. `∛` and `∜` for those indices, `√(n&x)` for others. A fraction after a function name is in `〖 〗`. The signs of the shorthands, a solidus, and bars that would be read otherwise are written with a backslash. Letters that would spell a function name have a space of no width between them. A table is written with `■`, aligned equations with `█`, and cases with `Ⓒ`. What the source left open is closed by default; `Unclosed::AsTyped` leaves it open.

## Office Math

Office Math, or OMML, is the XML in which Word keeps an equation: section 22.1 of ECMA-376 Part 1 (ISO/IEC 29500-1). One `<m:oMath>` is read and written. Files are not.

### Read

| Element | Read as |
|---|---|
| `<m:oMath>`, `<m:oMathPara>` | The formula. A second one is kept and reported. |
| `<m:r>`, `<m:t>` | Text, divided into numerals, letters, and signs. Runs that follow one another are one text. Delimiters, bars, primes, the degree sign, and characters such as `²` and `½` in it are read as in LaTeX. |
| `<m:sty m:val="p"/>` | Upright. A function name is one identifier, and other letters side by side are words if they can be. |
| `<m:sty m:val="b"/>`, `<m:sty m:val="bi"/>` | Letters and numerals in bold. Unicode's mathematical digits in a run are a numeral in their typeface. |
| `<m:scr>` | Letters in double-struck, script, Fraktur, or sans-serif type. With bold as well, the bold is left out and reported; `monospace` is reported, and the letters read as plain. |
| `<m:nor/>` | Words. |
| `<m:lit/>` | The characters do not join a numeral or a name. |
| `<m:f>` | A fraction, with the type `noBar` one thing over another with no line, and with the type `lin` two things with a solidus between them. |
| `<m:rad>` | A radical. It is a square root if the degree is hidden or not there. |
| `<m:sSup>`, `<m:sSub>`, `<m:sSubSup>`, `<m:sPre>` | Scripts, on the right and on the left. |
| `<m:nary>` | A large operator with its scripts or limits, and then what it applies to. Where the limits go, if it is not said, is beside an integral and over and under the rest. |
| `<m:func>` | The name, and then what it applies to. |
| `<m:d>` | A group. Several parts have the separator between them, a vertical bar if none is named. With no right delimiter the group is not closed. An empty left delimiter prints nothing, as `\left.` does in LaTeX; with a bar on the right and scripts on the group, as Word writes it, it is "evaluated at". |
| `<m:acc>`, `<m:bar>`, `<m:groupChr>`, `<m:limLow>`, `<m:limUpp>` | Something over or under an expression. |
| `<m:m>` | A table. `<m:mcJc>` says where in a column its cells are, and the middle is usual. |
| `<m:eqArr>` | A table with a row for each line. `&` in a line begins a cell, and the columns are at the right and at the left by turns. |
| `<m:box>` | What is in it. |

An element of Word's own in a formula is passed over if it marks a place (a bookmark or a comment). An insertion that is being tracked is read, and a deletion is left out and reported. Properties that only concern looks, such as fonts and alignment, are passed over silently.

Kept and reported as unsupported: boxes with lines, phantoms, and fractions with a slanted line.

### Written

The structures above, with nothing about fonts. A part that is missing is an empty element, which the standard calls an empty argument. An unclosed group is an `<m:d>` with an empty right delimiter. A table is an `<m:m>`, and aligned equations are an `<m:eqArr>`; a line between two columns is left out and reported. Marks other than accents, bars, braces, and arrows are written with `<m:limLow>` and `<m:limUpp>`. How far a sum, an integral, or a function goes is decided by the rule in `docs/architecture.md`.

## Presentation MathML

### Read

| Element | Read as |
|---|---|
| `<math>`, `<mrow>` | A row. `<mrow>` has no printed form and its children join the row around it. |
| `<mstyle>`, `<mpadded>`, `<semantics>` | What is in them, as if they were not there. A `mathvariant` on `<mstyle>` is the face of the letters in it, but not of its numerals: converters put a whole formula in a bold `<mstyle>` for a bold heading. The `<annotation>` and `<annotation-xml>` of `<semantics>` are passed over. |
| `<mspace>`, `<mphantom>` | Nothing: they print nothing. |
| `<mn>` | A number. Commas inside it are kept. |
| `<mi>` | An identifier. A function name such as `<mi>sin</mi>` is one identifier; other names of more than one letter are kept and reported by the renderers. `mathvariant` puts one letter in bold, double-struck, script, Fraktur, or sans-serif type; `bold-italic` is bold, and `sans-serif-italic` sans serif. `bold-fraktur`, `bold-script`, `bold-sans-serif`, and `sans-serif-bold-italic` are the face without the bold, which is reported, as Office Math's bold with another face is. Any other variant is reported. On `<mn>`, it puts the numeral in bold, double-struck, or sans-serif type, as Unicode's mathematical digits in it do. |
| `<mo>` | An operator or a delimiter. Delimiters are paired into groups within a row. Vertical bars are paired as in LaTeX, except that one at the end of a row closes the pair that is open. `∥` on both sides of something is read as double vertical bars, which MathJax writes that way. |
| `<mtext>` | Words. Quotation marks and dashes in it are operators, as they are in `<mo>`. Low lines are a blank to be filled in, also in `<mo>` and `<mi>`. |
| What converters put in tokens | What the content is decides how a token is read, whatever its element: a numeral in `<mo>`, `<mi>`, or `<mtext>` is a number; a `<mn>` with no digits is a letter or a sign; a letter in `<mo>` is a letter; a function name in `<mtext>` is one, unless it has a `mathvariant` or is `min` or `sec` after a number with nothing after it to apply to (`5 min`); and one letter in `<mtext>` in a typeface, as in `<mstyle mathvariant="bold"><mtext>v</mtext></mstyle>`, is a letter in it. A sign before a number (`<mn>−2</mn>`, also with a hyphen or an en dash, `±`, or `$`) is a sign of its own, and so are punctuation, `%`, and `°` after a number or a name (`<mn>2,</mn>`, `<mi>P.</mi>`, `<mn>45°</mn>`). A point after a number is split off only at the end of the expression, where it is read as a full stop and reported as perhaps a decimal point. A zero-width space is white space. |
| `′`, `″`, `‴`, in `<mo>` | Primes: one, two, or three. After something, they are a superscript on it, as `<msup>` would make them, unless it is a sign of operation or comparison, a mark of punctuation, or something that opens; more primes on something with primes already are added to them. Office Math reads primes and the degree sign by the same rules. |
| `〈 〉` and `〈 〉`, in `<mo>` | The angle brackets `⟨ ⟩`. Converters write these older ones, which Unicode has since told apart from those of mathematics. |
| `²`, `₁`, `½`, and the other characters that are scripts or fractions | What they stand for, in an element of their own or with other characters, as in `<mi>x²</mi>` and `<mn>3½</mn>`. In an `<mtext>` with words they are characters like others, except in a unit, a chemical formula, or a numeral, as in `<mtext>2½ cups</mtext>`. |
| `°`, in `<mo>` or `<mi>`, and `º`, which converters use for it | A degree: a ring in a superscript on what is before it, as `<msup>` with `∘` is, or on nothing, also inside brackets. On its own, as a script, it is the ring. |
| `<mfrac>` | A fraction. With `linethickness="0"` it is one thing over another with no line. With `bevelled="true"` it has a slanted line and is reported as unsupported. |
| `<msqrt>`, `<mroot>` | A radical. |
| `<msub>`, `<msup>`, `<msubsup>` | Scripts. |
| `<mmultiscripts>`, with `<mprescripts/>` and `<none/>` | Scripts on either side. Several pairs on one side are scripts that are not simultaneous. A script that is an empty row is not there. |
| `<mtable>`, `<mtr>`, `<mtd>` | A table, with `columnalign` on any of the three, and `columnlines`, in which `solid` and `dashed` are both a line. A cell that takes more than one row or column is reported. |
| `<munder>`, `<mover>`, `<munderover>` | Something over or under an expression. The spacing and combining forms of a mark are read as one, and so are two dots and `¨`. |

Namespace prefixes are ignored. Character references (`&#x3B1;`, `&#945;`) and the entity names in the table in `mathml.rs` (the predefined XML entities, and every name that HTML and MathML have for a character in this subset, such as `&oplus;`, `&CirclePlus;`, and `&Ropf;`) are decoded; a reference to a character that XML does not allow, such as `&#x1;`, is not. An attribute value may be in quotation marks or, as HTML allows, without them. All attributes are ignored but those on `<mfrac>` and in tables above, `mathvariant` on a token or on `<mstyle>`, and the `data-notation` that this library writes on `<merror>`. An element that is not supported is passed over up to its own end tag, though something in it is left open.

Reported as unsupported: `<ms>`, `<mglyph>`, `<mfenced>`, `<menclose>`, `<mlabeledtr>`, `<mtr>` and `<mtd>` outside a table, `<maction>`, and `<annotation>` and `<annotation-xml>` outside `<semantics>`. Any other element name is reported as unknown. Content MathML is not read. `<merror>` is reported too; where it holds only text and says, in `data-notation`, what notation that is in, as this crate writes it, it is read as that notation's text, so that LaTeX this crate could not read comes back through MathML as it was.

The reader is tolerant: input may stop anywhere, including inside a tag. It is not a conforming XML parser (see `docs/limitations.md`).

### Written

Always well formed. The root is `<math>` with the MathML namespace (an option turns the attribute off). An element that was not read is written again as it was, with its prefix left off, its attribute values in quotation marks, and its text escaped; if that cannot be done, it is shown inside `<merror>`. So is what was not understood in another notation, with `data-notation` saying which. A character that XML does not allow is written as U+FFFD, and reported. A group is `<mrow><mo>(</mo>...<mo>)</mo></mrow>`. A part that is missing is written as an empty `<mrow>`. Words that are a function name, such as `sec` for seconds, are written `<mtext mathvariant="normal">`, so that they are not read as the name.

## Nemeth

The authority is *The Nemeth Braille Code for Mathematics and Science Notation 2022* (Braille Authority of North America), with the errata approved in October 2025. Rule and example numbers below are that book's. The braille is read and written without the opening and closing Nemeth Code indicators that surround Nemeth inside UEB text; switching between codes is outside this library.

Braille may be given as Unicode braille patterns or as ASCII braille, and is written as either. Unless the encoding is given, each character is read as what it is, so a Unicode blank in a BRF file spoils nothing; input that mixes the two encodings is reported, since print may have been meant. A line break where no space belongs is read as a run-over line and passed over, except between the rows of a matrix.

### Rules implemented, and the examples that test them

Each row names a rule, what the library does about it, and the code-book examples in the test suite that exercise it. The examples are the table in `crates/mathbridge/tests/support/code_book.rs`. For every one of them the tests in `tests/nemeth_spec.rs` require that the print is written as exactly the book's braille, that the book's braille is read as exactly that print, and that neither direction gives any diagnostic.

The section given for each example is the section of the book it appears under, found by a script over the book's text. If a section number here is wrong, the script is wrong; the example number is the reference.

| Rule | What is implemented | Examples tested |
|---|---|---|
| 3.2 | Digits in the lower part of the cell; the decimal point. | 3-5, 3-6 |
| 3.3 | The numeric indicator: at the start, after a space (including the spaces after commas and function names), and after a minus sign in either of those places; after a mark of punctuation (3.3.2); not after a grouping sign. | 3-11, 3-12, 3-14, 3-15, 3-17, 3-19, 3-20, 3-22, 3-24, 3-25, 3-31, 3-46, 3-85 |
| 3.2, 8.6.2 | The comma inside a numeral: dot 6, with no space. | 3-48 and 8-50 (the numerals only), 14-52, 14-70 |
| 3.5 | Enclosed lists: grouping signs around items separated by commas, with no sign of comparison and no other mark of punctuation anywhere inside. No numeric indicator at the start of an item. | 3-65, 3-66, 3-67, 3-68, 3-72, 3-73, 6-23, 6-24; 3-84 and 6-30 are not lists |
| 3.3.9, 3.7 | The numeric indicator after a hyphen that follows a word. The ending of an ordinal, unspaced from its numeral and not contracted. | None from the code book. Tested in `tests/regressions.rs` |
| 3.4.1, 3.4.4 | No numeric indicator elsewhere, such as after the hyphen between two numerals. | 3-49, 3-50, 3-51, 3-52, 3-53, 3-54 |
| 4.6.5 | A fraction inside grouping signs. | 4-30 |
| 4.6.8, 20.1.2 | Words, uncontracted, spaced from letters and numerals and unspaced from signs of operation. | 4-24, 4-45, 8-2, 14-45, 18-1, 19-4, 19-7, 20-16, 20-17, 20-18, 20-46, 20-48, 23-9, 23-57 |
| 5.1 | The capitalization indicator before a capital letter. | 5-2, 14-43, 14-44 |
| 5.3.2 | Two capitalization indicators before an abbreviation in capitals. | 5-5, 10-4 |
| 6.2 | The Greek-letter indicator; the Greek alphabet. | 6-1 (three letters), 6-6 |
| 6.2 | The German-letter indicator, for a letter in Fraktur. A German `l` is the identity sign's cells, is read as that, and is reported as `ambiguous` when it is written. | 6-2 (two letters), 6-7, 14-38 |
| 7.2.1 | Typeform indicators for a letter in boldface, barred (double-struck), script, or sans-serif type, then the English-letter or the Greek-letter indicator. Italic is left out (7.4.3); see the note under "Letters in a typeface" above. | 7-2, 7-3 (five of its six; the sixth is a Russian letter), 7-4, 7-5 |
| 7.2, 3.5.3 | A numeral in boldface, barred, or sans-serif type: the typeform indicator and the numeric indicator before it, also in an enclosed list, and the numeric indicator alone before a numeral in regular type after it. | 7-7, 7-9, 7-12, 3-71 (in `tests/regressions.rs`) |
| 6.3.1, 6.4 | The English-letter indicator for a letter on the baseline that stands alone between marks of punctuation, or between one and the beginning or end of the expression; capitals included. Not after a function name (6.4.2), for an item of an enclosed list (6.4.5), next to a comparison sign (6.4.7), or touching grouping signs on both sides (6.4.8); a grouping sign on one side only is looked through (6.4.9). | 6-8, 6-15, 6-16, 6-23, 6-24, 6-30, 6-31, 6-33, 6-44, 21-37, 3-85. See the note below. |
| 8.2, 8.3 | The punctuation indicator before a colon, semicolon, period, or question mark, and not before the second of two marks side by side (8.3.4). | 8-4, 8-11, 8-12, 8-65; 3-102, 4-64, 6-9, 9-7, 25-72, 26-7, 26-10, 26-12 (from each, a line or two) |
| 8.2, 8.3.1 to 8.3.4, 3.3.2 | Quotation marks: the punctuation indicator before one, except at the beginning, after a space, a word, or another mark, and a numeral after one takes the numeric indicator. | 3-28, 3-29, 6-28, 6-41, 8-5, 8-20, 8-25, 8-26, and the mathematics of 8-18, 8-27, and 21-39 |
| 8.7, 8.3.3, 8.2.16 | The short dash, unspaced, with no punctuation indicator before it and the one after it decided by what is before the dash. | 8-26, 8-37 |
| 8.2.9, 8.3.2 | Literary punctuation straight after a word, also in an enclosed list, and the punctuation indicator when the word is in a script. | 3-86, 3-96, 4-29, 8-14, 8-28, 8-29, 8-30, 19-3 |
| 8.5 | No space before a colon. | 8-46, 8-47, 8-48 |
| 8.6 | The comma between items: dot 6 and a space, with no space before a closing sign. | 8-51, 8-52, 14-62, 14-63, 14-69 |
| 8.8 | The ellipsis: three dot 3s, with a space on each side except next to a comma, a grouping sign, or an indicator that applies to it. A numeral after the space takes the numeric indicator. | 3-21, 3-75, 3-83, 6-29, 6-45, 8-54, 8-63, 8-66, 8-67, 11-11, 14-87, 20-3, 24-12, 26-23 |
| 11.1.1 | The general omission symbol for a question mark where an operand would be, spaced as what it stands for (11.1.4), and an item of an enclosed list. | 11-1, 11-4, 11-5, 11-7, 11-8, 11-17 |
| 11.1.2, 8.7, 8.8 | The long dash for a blank, with a space on each side, except next to a comma, a grouping sign, or an indicator that applies to it. | 8-55, 8-56, 8-62, 14-89, 20-4 |
| 10.1 to 10.5 | Abbreviations as printed, with their periods and with no contractions, and the English-letter indicator on those of one letter. | 10-5 to 10-10, 10-12, 10-18, 10-21, 10-24 to 10-27, 10-29, 10-31 to 10-37 |
| 10.6, 20.1.1 | A space before and after an abbreviation, except at a slash, a fraction line, a grouping sign, or punctuation. | 4-15, 4-16, 10-39 to 10-42, 10-44, 10-45, 10-46, 10-48, 10-49, 10-50, 10-52 to 10-55, 10-57 (two parts), 13-30, 20-5, 20-6 |
| 13.2 | Simple fractions: opening indicator, horizontal line, closing indicator. | 13-1, 13-2, 13-3, 13-4 |
| 13.3.2 | The slash as a sign of operation outside fraction indicators. | 13-10, 13-11, 13-12, 13-13, 13-14, 13-15 |
| 13.4 | Mixed numbers: a whole number followed by a fraction of whole numbers. | 13-8, 13-18, 13-20, 13-22 |
| 13.6 | Complex fractions, with one dot 6 before each indicator. | 13-23, 13-24, 13-25, 13-27 |
| 13.7 | Fractions at a script level. | 13-31 |
| 14.4 | Level indicators for superscripts and subscripts, of any order. | 14-3, 14-4, 14-6 to 14-20 |
| 14.5 | Left superscripts and subscripts, with a dot 5 between a right script and a left one, or between two left ones that are not simultaneous. | 14-23 to 14-33, 14-50, 14-122, 14-126, 14-127, 15-8 |
| 14.6 | A numeric subscript on a letter or a function name, written without the subscript indicator. | 3-22, 6-8, 14-36, 14-37, 14-40, 14-41, 14-42, 14-43, 14-44, 14-46, 14-48, 14-49, 14-52, 14-53, 14-54, 14-55 |
| 14.7 | The contracted comma between items in a superscript or subscript, with no space. | 14-58, 14-59, 14-60, 14-61, 14-62 |
| 14.8 | The baseline indicator when the level returns to the baseline; not before a space (14.8.7). A comma ends the effect of a level indicator, and a contracted or numeric comma does not; so does the punctuation indicator (14.8.2). The space after a function name keeps its level, and brings it back after the name's own script (14.8.4). | 14-64, 14-65, 14-66, 14-68 (the mathematics), 14-69, 14-70, 14-78 to 14-83, 14-91, 14-92 |
| 14.8.3 | The level restated between the words of a phrase in a script. | 14-73, and 10-37 |
| 14.9.1 | The level in effect inside radicals, fractions, and grouping signs, and restating it. | 14-95, 14-96, 14-97, 14-98, 14-101, 14-102 |
| 14.10 | Numeric subscripts within grouping signs. | 14-116, 14-117 |
| 14.8.6 | The spaces before and after an ellipsis keep the level in effect; a level indicator after the first gives the ellipsis a level of its own. | 14-86, 14-114, 14-115 |
| 14.11.1 | A subscript and a superscript on the same base: the subscript first. | 14-121, 14-123 |
| 14.11.2 | Scripts that are not simultaneous, separated by the baseline indicator. | 14-124, 14-125, 14-128 |
| 15.2.1 | An expression with something directly over or under it, in five steps: the multipurpose indicator, the expression, the directly-over or directly-under indicator, what is there, and the termination indicator. | 15-1 to 15-7, 14-106, 8-3 |
| 15.2.2, 15.2.3 | The contracted form for a bar over or under one letter or digit, with scripts and primes after it, and inside a numeral. | 15-9 to 15-16, 15-18, 15-20 to 15-22, 15-24 to 15-31, 15-33, 3-99, 6-48, 8-15, 23-41 |
| 15.3, 15.4 | Modifiers of the second and the third order; what is under before what is over. | 15-34 to 15-38 |
| 15.5 | Two and three bars as one modifier. | 15-39 to 15-42 |
| 15.6 | Binomial coefficients: the directly-under indicator between the two parts, in parentheses, at the level of the parentheses. | 15-43, 15-44, 19-38 |
| 15.7 | The level of a modified expression in a script, stated again before the multipurpose indicator, and left as it was by the termination indicator. | 15-45, 15-46, 15-47 |
| 15.11 and after | Arcs, arrows, carets, dots, and a question mark as modifiers; an arrow that is itself modified, uncontracted. | 15-53 to 15-59, 15-66, 15-70, 15-72, 15-80, 15-81, 17-61, 21-10; 15-71 and 15-82 to 15-84 (signs on their own, tested separately) |
| 15.13.1 | Bars and dots over the digits of a decimal that recur. | 15-67 to 15-69, 15-75 to 15-78 |
| 16.1 | The radical sign and the termination indicator. | 16-1 to 16-7 |
| 16.2 | The index of a radical. | 16-10, 16-11, 16-12, 16-13 |
| 16.3 | Radicals inside radicals: the order-of-radical indicator. | 16-14, 16-15, 16-16, 16-17, 19-39 |
| 17, 17.10.1, 14.8.4, 6.4.3 | Shapes. What names a shape has a space before it, which keeps the level, and takes no English-letter indicator. Anything else is unspaced. | 3-23, 5-4, 6-18, 8-13, 8-17, 8-31, 10-20, 10-22, 10-43, 11-12, 11-15, 14-75 to 14-77, 14-107, 17-1 to 17-5, 17-7, 17-8, 17-36 to 17-38, 17-43 to 17-45, 17-48, 17-62, 20-14 |
| 24.1.j | A dot 5 between a shape that is a regular polygon and a numeral. | 24-23, 24-24 (tested separately) |
| 18 | Abbreviated function names, written as their letters, with a space after the name or after its script (18.4.1), and none before a comma, a comparison sign's own space, or a closing fraction indicator. No English-letter indicator after one (18.1). | 18-2, 18-8, 18-9, 18-10, 18-12, 18-14, 18-15, 18-17, 18-18, 18-19, 6-15, and 18-20 and 18-21 (see below) |
| 19 | Parentheses, brackets, braces, and angle brackets. | 19-9, 19-10, 19-11, 19-36, 19-37 |
| 19.2 | A brace or a bracket on its side, over or under an expression. | 19-18, 19-19, 19-20 |
| 19.5 | Half brackets of ordinary size, the lower ones for a floor and the upper ones for a ceiling. | None. Tested in `tests/regressions.rs` |
| 19.5.2 | Vertical bars in pairs. | 19-26 |
| 19.5, 24.1.i | Double vertical bars in pairs. | 24-20 |
| 19.5, 24.1.i | A single vertical bar with scripts ("evaluated at"), with a dot 5 between it and an absolute value before it. | 19-28, 19-29, 24-22 |
| 20 | The signs of operation `+ − ± ∓ × ⋅ ÷ / ∪ ∩ ∖`, unspaced. | 20-1, 20-8, 20-10, 20-31, 20-33, 20-39, 20-40, 20-41, 20-42 |
| 20 | `∧` and `∨`, unspaced. | 20-34, 20-35 |
| 20.3 | The ampersand as a sign of operation, unspaced. | None. Tested in `tests/regressions.rs` |
| 20.9, 24.1.k | A tilde that means "not", unspaced, with a dot 5 between two of them. | 20-50, 20-51, 20-52, 24-25 |
| 20.4, 21 | Large operators, written as the letters and signs of ordinary size that they look like, with limits. | 15-37, 21-27, 21-31, 21-32, 26-20; 20-32 (in `tests/regressions.rs`) |
| 20.6 | A dot 5 between a plus and a minus sign printed side by side. | 20-36, 20-37, 20-38 |
| 21 | The signs of comparison `= ≠ < > ≤ ≥`, with a space on each side (21.13). | 21-26, 21-29, the comparison signs in 3-14, 3-24, 14-91, 14-92, and 16-16, and 21-1 (a sign on its own, tested separately) |
| 21 | The signs of comparison `∈ ∋ ⊂ ⊃ ⊆ ⊇` and their negations, with a space on each side. | 21-3 (a sign on its own, tested separately), 21-13, 21-30, 21-33 |
| 21.7, 21.13 | A vertical bar that means "such that": a sign of comparison, with a space on each side. | 21-18 (the mathematics; tested separately), 21-19, 21-38 (the set only), 23-55 |
| 21 | Ratio and proportion, as signs of comparison. | 21-34, 21-35 |
| 21 | `≡ ≈ ≅ ≃ ∝ ∥ ⟂ ≪ ≫` and the negations of these and of `∼ < > ≤ ≥`. | 17-57, 17-58, 21-11, 21-36 |
| 21.8, 21.9 | Modified signs of comparison (`≐ ≑ ≗ ≜ ≟`) as Rule 15 has them, and signs compounded vertically (`≦ ≧ ≲ ≳ ⫅ ⫆`), from the top down and unspaced. | 21-21 (a sign on its own, tested separately) |
| 23.5, 23.14, 23.15 | Del, the partial derivative, and the percent sign, unspaced. | 8-23, 8-59, 23-6, 23-30, 23-31, 23-32 |
| 23.18 | `∴` and `∵`, with a space after them. | 23-49, 23-50 |
| 21.6 | A tilde as a sign of comparison, spaced. | 21-16 |
| 21, 22 | Arrows, as signs of comparison: `→` in its contracted form, `← ↔ ↑ ↓ ↕ ⇒ ⇐ ⇔`, and `↦`, which the book has no example of. Also `⇑ ⇓ ⇕ ↗ ↘ ↖ ↙ ⇄ ⇌`, which are tested in `tests/regressions.rs`; of these the book shows 21-22, 22-11, and 22-14 on their own. The uncontracted `→` is read too. | 21-7, 21-8, 21-9, and on their own (tested separately) 22-4, 22-6 to 22-10, 22-19, 22-20, 22-21 |
| 23.7 | The empty set. | 23-8 |
| 23.11 | Infinity, unspaced. | 8-9, 17-56, 19-12, 23-14, 23-15 |
| 23.11, 10.6 | The hollow dot that means degrees, as a superscript, and the baseline indicator before a letter after it. | 4-9, 10-58 (three of its five), 23-13 |
| 23.13 | Monetary units, unspaced, with no numeric indicator after one. The euro sign is the cells of the membership sign, which is spaced; see `docs/limitations.md`. | 23-23 to 23-29 |
| 23.12 | One, two, and three integral signs, with scripts, with limits over and under them, and with a bar. | 14-57, 19-40, 21-41, 23-15 to 23-22 |
| 23 list | The integral sign with a superposed circle, `∮`, written as the list has it. | None in the book; a test of its own |
| 17.6.1 | A circle with a letter or a numeral in it: the circle, the interior shape-modification indicator, the letter or the numeral with its numeric indicator, and the termination indicator, spaced as a shape. | 17-17 |
| 22.3, 22.7.2, 21.1, 21.9 | Arrows put together from the components of the Rule 22 list: with one barb, one over another from the top down, with a straight arrowhead at the right, and negated with `/` before them, as `∄` is. | Tested in `tests/regressions.rs` |
| 17.5, 20 list | Signs in a circle: the circle, the sign inside it, and the termination indicator, unspaced as signs of operation. The circled plus, minus, and dot are in the Rule 20 list, and the circled cross in the Rule 17 list. | 17-18, 17-59 |
| 23.17 | The quantifiers, unspaced from what they apply to, and the bar that means "exactly one" for the `!` of `∃!`. | 21-20, 23-44, 23-45, 23-46, 23-47 |
| 23.20 | A vertical bar as a sign of operation, unspaced. | 23-56 (tested separately) |
| 23.9 | The factorial sign, unspaced. | 23-11, 23-12 |
| 14.12, 23.16 | Primes: dot 3 each, unspaced, never with the superscript indicator, and before any subscript of the same base. A numeral after a primed letter is its subscript. | 14-39, 14-47, 14-129 to 14-134, 23-34 to 23-40 |
| 24.1.b | A dot 5 between a letter and a numeral on the baseline. | 24-1, 24-2, 24-3 |
| 24.1.c | A dot 5 between a numeric subscript and a numeral on the baseline. | 24-5, 24-6 |
| 24.1.i | A dot 5 between a right and a left vertical bar. | 19-27, 24-19 |
| 24.1.f | A dot 5 between two comparison signs printed side by side. | 24-11 |
| 24.1.g | A dot 5 after a decimal point that is followed by something other than a digit. | 24-15, 24-16, 24-17 |

Notes:

- The English-letter indicator. Within the subset a letter stands alone only next to punctuation, next to a word, or when it is the whole expression. The first case is tested by Examples 6-8 and 6-30. The second is implemented from the text of the rule; the book's examples of it are letters in running text, which the library does not read.
- Function names. The names are those on the book's list at the head of Rule 18 that LaTeX has a command for. The upper and the lower limit (18.3) are read and written, as `\varlimsup` and `\varliminf`; `\limsup` and `\liminf` are not supported.
- Arrows and Rule 15. Arrows with a dot for an end (Examples 15-60 to 15-65) and carets that point left or right (15-73 and 15-74) are not supported, and are reported.
- `≥`, `⊃`, `⊆`, `⊇`, the negations of the set signs, `∗`, `≈`, `≅`, `≃`, `≪`, `≫`, and the negated signs other than `≠`, `∉`, and `∦`. The cells are from the symbol list of Rule 21 and, for the negations, Rule 21.1. No example in the tests has them, so they are checked only in round trips and in `tests/regressions.rs`. So are the signs compounded vertically, `≦ ≧ ≲ ≳ ⫅ ⫆`, and the modified ones other than `≟`, put together by Rules 21.8 and 21.9.
- Rule 24.1.e was deleted by the errata, together with Examples 24-9 and 24-10. The dot 5 between plus and minus signs is Rule 20.6.

### Matrices and cases, not called supported yet

These follow the rules named, and are tested with examples of the project's own (`tests/tables.rs`) and in round trips. The book's examples were compared by hand, and are not in the tests until it is settled whether they may be quoted there. Until then, treat this as a draft.

| Rule | What the library does |
|---|---|
| 19.6, 25.8 | Each row is on a line of its own, and each line has the enlarged grouping signs, one under another. What is before and after the matrix is on the first line. |
| 25.8.1 | Columns are at the left, with one blank column between them. A numeral at the beginning of an entry has the numeric indicator. |
| 25.8.2 | The line in an augmented matrix is a vertical bar with a blank on each side. |
| 25.8.3 | An empty entry is a short dash. A row of dots across all the columns is read as an ellipsis in the first column, and reported. |
| 25.10, 19.6 | Cases and systems of equations: each line runs on with single spaces, and is read as one entry. The conditions are not lined up. A numeral straight after the brace has no numeric indicator. |
| 19.6, 26-64 | A matrix with one row takes one line, and has ordinary grouping signs, if spaces alone keep its entries apart. Otherwise it has enlarged ones. |

Left out and reported: a table with nothing around it, such as aligned equations; one in a fraction, a radical, a superscript, or another table; and one in delimiters that have no enlarged sign. `NemethOptions::tables` leaves out all of them, so that the braille is one line.

### Read and reported, on purpose

These are in the book and outside the subset. The library recognises them well enough not to misread them as something else, keeps the cells, and reports them. Each has code-book examples in `tests/nemeth_spec.rs`.

| What | Rule | Reported as | Examples tested |
|---|---|---|---|
| A diagonal fraction line inside fraction indicators | 13.2.2 | Read as a horizontal line; `unsupported`, saying that the difference is not kept. | 13-6, 13-7, 13-9, 13-19, 13-21, 13-26 |
| A script that may be a left script of what follows, or a later script of what came before | 14.5.2, 14.11.2, 24.1.d | Read as a left script; `ambiguous` | 14-34, 14-35, 14-103, 14-104, 14-105, 24-7, 24-8 |
| Arrows and lines with a dot at an end, over an expression | 15.11 | `unsupported` | 15-60, 15-61, 15-63, 15-64, 15-65 |
| A letter used as a digit, and other braille that resembles supported braille | 3.6, and others | `unsupported`, and never `malformed` | 24-4 |
| Other arrows: curved, bold, short, long, or with other heads | 22 | `unsupported` | 22-1, 22-2, 22-3, 22-17, 22-18, 22-22, 22-24 to 22-28, 22-31, 22-45, 22-50 |
| Words with nothing but their spelling, or a hyphen, to show what they are | 4.6.8, 10.6 | Read as words; `ambiguous` | 6-39, 8-21, 8-32, 8-33, 8-35, 8-36, 10-11, 10-23, 10-38, 10-56, 13-5, 19-5, 19-6, 20-15, 20-47 |
| Quotation marks around a function name or an equals sign, which have another reading there | 8.2 | Read as what the book has; `ambiguous` | 8-19, 8-22 |
| A radical sign in quotation marks | 8.2 | The quotation marks are read; the rest is reported | 8-16 |
| A shape that stands for a sign of operation, a sign of comparison, or a word that was left out | 17.10.2 | Braille shows by its spaces which it is, and is read without a report. Print does not, so writing it is `ambiguous`; it is written without spaces, as a sign of operation would be. | 17-52, 17-60, 20-13, 24-23, and 24-24, both ways; 6-19, 17-51, 17-53, and 21-25, read only |
| `.$` with nothing after it | 17, 23.5 | Read as del; `ambiguous`, since it may be an inverted triangle | 17-54 |
| Shapes with a plural ending, a changed structure, or something inside them | 17.5, 17.6, 17.9 | Kept whole; `unsupported` | 8-41, 8-42, 17-15 to 17-18, 17-40, 17-41, 17-59 |
| A general omission symbol after an operand, where it may stand for a sign or a digit | 11 | Read as a question mark; `ambiguous` | None |
| A single vertical bar that may still become one of a pair | 23.20 | Read as a single bar; `ambiguous` | 23-56 |
| A function name with no space after it, which is the same braille as its letters side by side | 18.1, 18.4.3 | Read as the function name; `ambiguous` | 18-20, 18-21 |

### Input that breaks the rules

The reader accepts braille that breaks a rule when what was meant is still clear, and reports it as `malformed`: digits with no numeric indicator, a closing indicator at the wrong level, a fraction line that does not match its opening indicator, a termination indicator with nothing open for it to end, a directly-over or directly-under indicator with no multipurpose indicator before the expression, or with the wrong number of cells for how far out it is, a numeric indicator at the start of an item of an enclosed list or a missing one where the group is not a list, the contracted comma on the baseline or a full comma in a script, a comma with no space after it, and an English-letter indicator after a function name. These behaviours are the library's own; the book describes correct braille and has nothing to say about them. They are tested in the unit tests of `nemeth/parser.rs` and in `tests/regressions.rs`.

## UEB

The authorities are these, cited by the abbreviations in front:

- GTM: *Unified English Braille Guidelines for Technical Material* (International Council on English Braille, 2014), with its revised sections 1.7 (July 2025) and 3 (October 2018), and its errata.
- RUEB: *The Rules of Unified English Braille*, third edition (ICEB, 2024). Its rules are cited, but its examples are not in the tests until ICEB says whether they may be quoted, since its licence forbids commercial use and derivative works. Where a rule had only RUEB's examples, it is tested with examples of the project's own, in `tests/regressions.rs` and `tests/ueb_spec.rs`.
- BANA: *Guidance on Transcribing Mathematics and Science in UEB* (Braille Authority of North America, May 2026), by example number.

Only the mathematics is read and written, with the same subset as Nemeth except for contracted words other than the 160 the library has a form for, and for marks that the GTM has no sign for: a hat upside down, an arc under something or curving up, and horizontal braces and brackets. Those are reported as `unsupported` and left out. The braille around it is taken to be contracted, which decides where grade 1 indicators go. An option (`UebOptions::grade1`, and `--grade1` on the command line) takes it to be in grade 1 mode throughout.

### Rules implemented, and the examples that test them

Each example is written exactly as the document has it, and read back exactly, unless the table says otherwise.

| Section | What the library does | Examples tested |
|---|---|---|
| GTM 1.7.2, 1.7.3, 1.7.9 | Chooses grade 1 symbol, word, and passage indicators by counting: one need in a sequence between spaces takes a symbol indicator, more than one a word indicator, and three sequences with a need a passage. | 34 examples, and 5 other placements that the section mentions, which are read only |
| GTM 1.7.4, 1.7.7, RUEB 5.11 | Writes no grade 1 indicators where grade 1 mode is already in effect. | 10 examples from grade 1 passages, with the option on |
| RUEB 2.6, 5.7, 10.9 | A letter standing alone (other than a, i, or o), and letters that would be read as a shortform, take a grade 1 indicator. | Through the examples of GTM 1.7 and 9 |
| RUEB 6.5.2, GTM 1.7.2 | A letter from a to j after a digit takes a grade 1 indicator. | Through the examples of GTM 1.7 and BANA 7 |
| RUEB 9.2, 9.5, GTM 1.5 | A typeform symbol indicator before each letter in a typeface, before its grade 1 and capitals indicators: bold `⠘⠆`, script `⠈⠆`, and, by the judgement below, Fraktur `⠈⠆`, double-struck `⠈⠼⠆`, and sans serif `⠘⠼⠆`. | None from the documents. Tested by the rules, in `tests/ueb_spec.rs` |
| GTM 2.7, RUEB 9.2.1, 9.3 | A numeral in a typeface: the symbol indicator before the numeric indicator for one digit, and for more the word indicator, with the terminator if something follows in the symbols-sequence. | None of its own: GTM 2.7's examples have digits in bold within a numeral. Tested by the rules, in `tests/regressions.rs` |
| GTM 2.1, 2.2, RUEB 6 | Numeric mode, with the decimal point and commas. | 5 |
| RUEB 6.5.1, 6.5.3, 6.5.4 | No contractions between a digit and the next space or hyphen, as in an ordinal, and contractions again after the hyphen. | None from the documents. Tested in `tests/regressions.rs` |
| RUEB 7.1, 7.5, 2.6.3 | `:`, `;`, `.`, and `?`, with a grade 1 indicator where one would be read as a contraction or an opening quotation mark. | 3; 1 more has a second reading (tested separately) |
| RUEB 7.6, 5.7.1, 10.9.7 | Quotation marks: double, single, and angle. The opening one goes before a grade 1 indicator (7.6.9). Where one cell would be a question mark (7.6.7) or a word (7.6.8), both of the pair have two, and a single one that would be a word takes a grade 1 indicator (7.6.10). | None from the documents. Tested in `tests/regressions.rs` |
| RUEB 7.2, 6.3.1, 7.5.4 | The dash, which ends numeric mode, and the long dash if print has both lengths. | None from the documents. Tested in `tests/regressions.rs` |
| GTM 3, 3.1.1, 3.2 | Ratio, unspaced, and proportion, spaced. | 2, and 2 with a second reading (tested separately) |
| GTM 1.7.5, 1.7.6, 1.7.9, 2.10, 7.2, RUEB 10.12.2 | Words and units, contracted where the library has a form for the word and spelled out otherwise, in grade 1 mode if they could be contracted, and spaced from what is next to them. | 12, and 1 read only |
| GTM 3.1.5 | Signs of operation after a unit, spaced. | 2 |
| GTM 3.1.1, 3.1.3 | Signs of operation unspaced, and signs of comparison spaced, except in a script or a limit. A tilde after an operand is a sign of comparison, and any other means "not", unspaced. | 22 |
| GTM 3.6, RUEB 7.2.3, 7.5.2 to 7.5.4 | Something left out: one low line for a blank of any length, and a question mark, with a grade 1 indicator where it stands alone or after a space or an opening bracket. | 2 |
| GTM 14, 3.6, RUEB 11.7 | Shapes, with a terminator if anything but a space follows, and a grade 1 indicator unless the shape is a filled one. They are written unspaced from what follows. | 3, and 1 read only |
| GTM 11, 11.5.1, RUEB 3.21 | `∂`, `∇`, `∠`, and the percent sign, unspaced. | 1, for `∂`. None for `∇`, `∠`, and the percent sign |
| GTM 3, RUEB Appendix 3 | `≅` and `≑` as signs of their own. The other compounded and modified signs of comparison, which UEB has no sign for, are written as the sign with what is under and over it (GTM 12), and read back as one sign. | Tested in `tests/regressions.rs` |
| RUEB 3.1 | The ampersand, unspaced. | None. Tested in `tests/regressions.rs` |
| RUEB 3.10, GTM 2.10 | Currency signs, before or after a numeral, as print has them. | 3 |
| RUEB 3.11, GTM 2.10, 9.3.1 | The degree sign, after what it is on and with no level indicator; on nothing, as in `°C`. | 4, and 1 in GTM 9.4 read only |
| RUEB 15.1 | Double vertical bars, each of two vertical lines. | None |
| GTM 5 | Round, square, curly, and angle brackets, and vertical bars as an absolute value. The angle brackets are the signs of less-than and greater-than: a pair encloses something with no space inside it, where the signs of comparison have spaces around them. RUEB 2.6.2 and 2.6.3 do not list them, so a letter next to one does not stand alone. | 2, and in others |
| GTM 6.1 to 6.4 | Simple numeric fractions, mixed numbers, the slash, and general fractions with their indicators. | 7, and 1 read only |
| GTM 7.1 to 7.7, RUEB 5.9.2 | Level indicators and what counts as one item, braille grouping indicators around more, scripts on scripts, a subscript before a superscript, and left scripts. | 14, and 4 read only |
| GTM 7.9 | What is directly under and over an item, each after its indicator, the lower first: limits, labels, and arrows other than `→`. A sum is written as a capital sigma. | 2 in GTM 1.7.9, 1 in 3.1.3, and 2 read only |
| GTM 8.1, 8.2 | Square roots, and roots with an index. | 5, and 3 read only |
| GTM 9.3 to 9.5 | Function names, written in full as the 2025 revision of GTM 1.7 has them ("not considered words"), and the spaces beside them. The contractions of GTM 9 (2014), such as `s9` for `sin`, are read. | 6, and 9 read only |
| GTM 10 | The signs of set notation, the empty set, and `∧ ∨ ¬`. | 5, and 1 read only |
| GTM 11.5.5 | The quantifiers. | 1 read only, since print has a space before the second one |
| GTM 13, RUEB 3.2 | Arrows, as signs of comparison. They need grade 1 mode. | 2 in GTM 1.7.9, 1 read only, and 8 on their own (tested separately) |
| GTM 11.5.6 | A vertical bar that means "such that", spaced like a sign of comparison. | 1 read only |
| GTM 12 | The negation of a sign of comparison: the line through the item before it. | None for the set signs |
| GTM 12.1, 15.6 | Bars, arrows, dots, tildes, and hats over and under the item before them, and arcs over it, with grouping indicators around more than one item and around a digit that has a numeral before it. | 10, and 2 read only |
| GTM 12.2 | Grouping indicators that show which of two indicators on one item applies first. | 2 |
| GTM 11, 11.5.2 | The integral sign, unspaced, with its limits as a subscript and a superscript, and infinity. The closed integral `∮` of the GTM 11 list, which is no contraction and takes no grade 1 indicator. | 1 in GTM 1.7.3, 1 in 1.7.9, 1 in 3.1.3, and 2 read only |
| GTM 13.3, 14.3.3, 3 | Arrows with half barbs (`⇀ ↽`), one over another with the vertical juxtaposition indicator (`⇋` is the GTM's example), with a straight tip at the tail (`↤`), and negated as the signs of GTM 3 are, as `∄` is. | Tested in `tests/regressions.rs` |
| GTM 11.5.3, 14.3, 14.3.3 | Binomial coefficients, and one thing over another with nothing around it: the vertical juxtaposition indicator, with grouping indicators around more than one item on either side. | Tested in `tests/regressions.rs` |
| GTM 14.3.1 | Signs of operation, letters, and numerals in a circle: the circle, the indicator for what it encloses, what it encloses, and the shape terminator before anything but a space. The circled plus is the GTM's; the others are put together the same way. | 1, and 1 spaced for clarity, read only |
| GTM 11.3, 11.5.1, RUEB 2.6.3, 3.15 | Primes. | 2 read only |
| RUEB 8.4, GTM 16.2 | Capitals: an indicator for one letter, and a word indicator for several side by side unless a script or a lower-case letter follows. | Through others |
| BANA | Its examples within the subset. | 12 |

### Matrices and cases, not called supported yet

These follow GTM 15, and are tested with examples of the project's own (`tests/tables.rs`) and in round trips. As for Nemeth, the document's examples were compared by hand, and this is a draft until they can be in the tests.

| Rule | What the library does |
|---|---|
| GTM 15.1 | Enlarged grouping signs on every line, one under another. A matrix with one row takes one line, and has ordinary ones, if spaces alone keep its entries apart. |
| GTM 15.2 | Columns are at the left, except that minus signs stand out, with one blank column between. What is before and after the matrix is on the first line. |
| GTM 15.3 | Closing bars of ordinary size are read too; enlarged ones are written. |
| GTM 15.3, 15.4, 15.7 | A grade 1 passage ends after the last of what is in it: on the first line if something comes after the matrix there, and otherwise on the last. |
| GTM 15.4 | An empty entry is blank cells. |
| GTM 15.7 | Cases and systems of equations: each line runs on with single spaces, and is read as one entry. Blank cells that line up the signs are read, and not written. |

Left out and reported: what is left out of Nemeth, and the line in an augmented matrix, for which the GTM has no rule; the rest of that matrix is written. `UebOptions::tables` leaves out all of them.

### Read and reported, on purpose

Fifteen examples of notation outside the subset must be kept and reported, and not taken for something else: other arrows, a radical sign on its own, shapes with something inside them or made up by the transcriber, a numeral with spaces, and a function name with a capital.

### Input that breaks the rules

Braille that lacks a grade 1 indicator it needs is read as mathematics, and reported as `malformed`, with the contraction it would be. An indicator that is not needed is correct (RUEB 5.10) and is passed over. Two indicators on one item with no grouping indicators (GTM 12.2) are read as applying in the order they come in. They are reported as `ambiguous` if the second could belong to what came after the first, as in `x9y:`, and as `malformed` if not.

## Where each kind of evidence is

| Tests | What they establish |
|---|---|
| `tests/nemeth_spec.rs` with `tests/support/code_book.rs` | Nemeth output and input agree with 547 rows from the code book, in both directions: 527 examples, some of them in parts. Eighteen more, each a sign on its own, do too, and 62 that are outside the subset or have more than one reading are reported the intended way. |
| `tests/ueb_spec.rs` with `tests/support/ueb_book.rs` | UEB output and input agree with 154 published examples in both directions. A test of its own checks the typefaces that the documents have no examples of. Three more do too, and are reported as having a second reading. Thirty-seven, whose grade 1 indicators or spaces are placed in some other way or whose function names are contracted as GTM 9 (2014) has them, are read the same. Ten in grade 1 already and nine signs with nothing after them are read as they should be, and 16 outside the subset are reported. That is 229 rows in all. |
| `tests/asciimath_spec.rs` | The tables, examples, special cases, and grammar of the AsciiMath site are read as they say, and so are the rules found by reading the reference implementation. The comparison with that program's output, described in `docs/comparisons.md`, is not among the tests. |
| `tests/omml_spec.rs` | Examples from ECMA-376, section 22.1, and its defaults, are read as they say; what is outside the subset is kept and reported; and the XML written for each structure is the intended one. |
| `tests/golden.rs` | Fifty-five expressions translate exactly in every direction between the first five notations, and through Office Math and back; sixty-three unfinished or faulty inputs give the expected output and the expected classes of diagnostic. The braille in this file was written by the library, not taken from the books. |
| `tests/mapping.rs` | Which text corresponds to which, and where a cursor goes, for chosen cases in every direction. |
| `tests/tables.rs` | Matrices, cases, and aligned equations: how each print notation reads and writes them, through each of the others, and unfinished; and how the braille codes lay them out, what they read that is laid out otherwise, and what is left out. |
| `tests/scaling.rs` | Work grows with the input and no faster: each case, timed at a size large enough to measure and at four times that, must take less than six times as long. The cases are inputs that were once quadratic (primes, runs of `$`, invisible operators, words spelled out in grade 1, runs of upright letters, of full stops, and of modifiers), ordinary input in each notation, and editing linked texts. |
| `tests/robustness.rs` | For every prefix, every suffix, every single deletion, and every single insertion of representative expressions in each notation: no panic, nothing lost, well-formed trees, valid segments and maps. Deep nesting and long input are bounded. |
| `tests/properties.rs` | The same invariants for generated text; generated expressions survive being written and read back in each notation, and through each other notation. UEB is written without ambiguity, and unfinished LaTeX, UEB, and AsciiMath stay unfinished. The checks that writers make of their own output find nothing in the generated expressions in LaTeX, AsciiMath, MathML, and Office Math. In Nemeth they find something in at most 445 of 10,000, and in UnicodeMath in at most 426 of 3,000; those numbers may only go down. What the MathML and Office Math writers make of any input, and of generated trees, is taken by a conforming XML parser (`roxmltree`). Braille and print linked as in the web page, and edited in turn anywhere, stay whole: the text that was not edited is left alone or says what the edited one does, and a cursor anywhere is carried across. |
| `fuzz/` | The same invariants, round trips, and edits to linked texts, for input that `cargo fuzz` varies by what code it reaches. It is run by hand; continuous integration checks only the inputs that it starts from. |
| `tests/homework.rs` with `tests/support/homework.rs` | 160 expressions of the kind homework has, from arithmetic to calculus, statistics, and science, typed as people type them in LaTeX, are read without a problem, written in every notation without a problem, and read back from each as the same tree. A few that do not are listed with why, and the test checks that they still do not. Edits to either side of them, linked, may write the other side anew only as often as they did when that was counted. The braille is not checked against anything. |
| `tools/openstax-check` | Every formula of an OpenStax book, which you fetch (see the tool), is read from its MathML, written in every notation, and read back, and what goes wrong is grouped. Of the 22,226 different formulas in the College Algebra, Algebra and Trigonometry, and Precalculus books, 20,376 are read without a diagnostic, and 14,710 go through every notation and back without one; of the 29,017 in the three Calculus volumes, 27,978 and 18,653. Most of the rest have aligned equations with nothing around them, which braille leaves out, words in text, and notes of ambiguity that the braille codes have. It is run by hand; the books are not in this repository. |
| `tests/regressions.rs` | Each fault those tests found, as a fixed case. |
| Unit tests in `src/` | The pieces: offsets, the tree, the source map, the XML tokenizer, and each parser and renderer. |
| `tools/omml-check` | The validator of Microsoft's Open XML SDK accepts the Office Math written for 36 sample formulas and 4,000 generated ones. It checks the structure against the schema, not what Word shows. |
| `tools/mathcat-diff` | Agreement with MathCAT; see `docs/comparisons.md`. |
| `tools/review-packet` | Not a test: it writes the braille review packet, a set of pages at [accessware.org/mathbridge/review](https://accessware.org/mathbridge/review/) that ask transcribers to check 174 expressions in Nemeth and UEB. The braille is written by the library each time the pages are published, and an item whose braille does not read back as its print, with nothing reported, is left out and listed. |
| `examples/corpus.rs` | Writes the published examples in the tables above as one JSON file (`cargo run -p mathbridge --example corpus`), with their sources, so that other translators can be tested against the same examples. The braille is the publishers'; see the file's own notes. |

Round-trip tests state which equivalence they check; the levels are defined in `docs/architecture.md`. In short: the code-book and golden tests check exact text; the property tests check that the tree is the same after writing and reading, for trees the target notation can write without any diagnostic.

## Comparisons with other programs

The comparisons with `ASCIIMathML.js` and with MathCAT, and what they show, are in `docs/comparisons.md`.
