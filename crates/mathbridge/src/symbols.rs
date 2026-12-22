//! Symbols every notation shares.
//!
//! The tree stores a symbol as its Unicode character, and each notation keeps its own table from that character to its own spelling (`\times`, `⠈⠡`, `&#xD7;`). This module holds what is common to all of them: the canonical characters and what role each plays in a row.
//!
//! The roles matter in two places. Renderers need them for spacing (Nemeth puts a space on each side of a comparison sign and none around an operation sign), and the completeness check needs them to tell `1+` (the plus lacks an operand) from `-1` (a sign needs nothing before it).

/// `+`
pub const PLUS: &str = "+";
/// `−` MINUS SIGN, U+2212. ASCII hyphen-minus is normalised to this.
pub const MINUS: &str = "\u{2212}";
/// `±` PLUS-MINUS SIGN, U+00B1.
pub const PLUS_MINUS: &str = "\u{00B1}";
/// `∓` MINUS-OR-PLUS SIGN, U+2213.
pub const MINUS_PLUS: &str = "\u{2213}";
/// `×` MULTIPLICATION SIGN, U+00D7.
pub const TIMES: &str = "\u{00D7}";
/// `⋅` DOT OPERATOR, U+22C5. MIDDLE DOT U+00B7 is normalised to this.
pub const DOT: &str = "\u{22C5}";
/// `÷` DIVISION SIGN, U+00F7.
pub const DIVIDE: &str = "\u{00F7}";
/// `/` SOLIDUS, written on the line between two expressions.
pub const SLASH: &str = "/";
/// `=`
pub const EQUALS: &str = "=";
/// `<`
pub const LESS: &str = "<";
/// `>`
pub const GREATER: &str = ">";
/// `≤` LESS-THAN OR EQUAL TO, U+2264.
pub const LESS_EQUAL: &str = "\u{2264}";
/// `≥` GREATER-THAN OR EQUAL TO, U+2265.
pub const GREATER_EQUAL: &str = "\u{2265}";
/// `≠` NOT EQUAL TO, U+2260.
pub const NOT_EQUAL: &str = "\u{2260}";
/// `′` PRIME, U+2032. In the tree a prime is a superscript, as in TeX: `x′` is a [`Scripts`](crate::NodeKind::Scripts) node whose superscript begins with it, and `x′²` has the superscript `′2`.
pub const PRIME: &str = "\u{2032}";
/// `″` DOUBLE PRIME, U+2033, as MathML may give it. Parsers of other notations give two [`PRIME`]s.
pub const DOUBLE_PRIME: &str = "\u{2033}";
/// `‴` TRIPLE PRIME, U+2034.
pub const TRIPLE_PRIME: &str = "\u{2034}";
/// `!` FACTORIAL, written after what it applies to.
pub const FACTORIAL: &str = "!";
/// `…` HORIZONTAL ELLIPSIS, U+2026, which stands for terms left out.
pub const ELLIPSIS: &str = "\u{2026}";
/// `⋯` MIDLINE HORIZONTAL ELLIPSIS, U+22EF. Nemeth writes it as it writes [`ELLIPSIS`] (Rule 8.8), so it does not survive a trip through braille.
pub const MIDLINE_ELLIPSIS: &str = "\u{22EF}";
/// `|` VERTICAL LINE. A pair of them is a [`Group`](crate::NodeKind::Group) that opens and closes with it, as in an absolute value. One on its own is an operator: "divides", "given", and, with scripts, "evaluated at". No space goes around it, which is how it differs from [`SUCH_THAT`].
pub const BAR: &str = "|";
/// `∣` DIVIDES, U+2223. In the tree this is the bar that is a sign of comparison, "such that", with a space on each side in braille. (Unicode names the character after another use, but it is what `\mid` and MathML give for a bar that is spaced as a relation.) Print seldom shows which of the two a bar is, so the readers of print go by where it stands.
pub const SUCH_THAT: &str = "\u{2223}";
/// `∪` UNION, U+222A.
pub const UNION: &str = "\u{222A}";
/// `∩` INTERSECTION, U+2229.
pub const INTERSECTION: &str = "\u{2229}";
/// `∖` SET MINUS, U+2216. Both braille codes write it as a backslash.
pub const SET_MINUS: &str = "\u{2216}";
/// `∈` ELEMENT OF, U+2208.
pub const ELEMENT: &str = "\u{2208}";
/// `∉` NOT AN ELEMENT OF, U+2209.
pub const NOT_ELEMENT: &str = "\u{2209}";
/// `∋` CONTAINS AS MEMBER, U+220B.
pub const CONTAINS: &str = "\u{220B}";
/// `∌` DOES NOT CONTAIN AS MEMBER, U+220C.
pub const NOT_CONTAINS: &str = "\u{220C}";
/// `⊂` SUBSET OF, U+2282.
pub const SUBSET: &str = "\u{2282}";
/// `⊃` SUPERSET OF, U+2283.
pub const SUPERSET: &str = "\u{2283}";
/// `⊄` NOT A SUBSET OF, U+2284.
pub const NOT_SUBSET: &str = "\u{2284}";
/// `⊅` NOT A SUPERSET OF, U+2285.
pub const NOT_SUPERSET: &str = "\u{2285}";
/// `⊆` SUBSET OF OR EQUAL TO, U+2286.
pub const SUBSET_EQUAL: &str = "\u{2286}";
/// `⊇` SUPERSET OF OR EQUAL TO, U+2287.
pub const SUPERSET_EQUAL: &str = "\u{2287}";
/// `⊈` NEITHER A SUBSET OF NOR EQUAL TO, U+2288.
pub const NOT_SUBSET_EQUAL: &str = "\u{2288}";
/// `⊉` NEITHER A SUPERSET OF NOR EQUAL TO, U+2289.
pub const NOT_SUPERSET_EQUAL: &str = "\u{2289}";
/// `∅` EMPTY SET, U+2205. It stands for a thing and not for a relation or an operation, so in the tree it is an identifier.
pub const EMPTY_SET: &str = "\u{2205}";
/// `∀` FOR ALL, U+2200.
pub const FOR_ALL: &str = "\u{2200}";
/// `∃` THERE EXISTS, U+2203. Followed by `!` ([`FACTORIAL`]) it is "there exists exactly one"; the tree keeps the two signs, as print does.
pub const EXISTS: &str = "\u{2203}";
/// `∄` THERE DOES NOT EXIST, U+2204.
pub const NOT_EXISTS: &str = "\u{2204}";
/// `¬` NOT SIGN, U+00AC. The Nemeth Code has no symbol for it.
pub const NOT: &str = "\u{00AC}";
/// `∼` TILDE OPERATOR, U+223C. After an operand it is a sign of comparison, "is related to". With nothing before it to relate, it means "not" (Nemeth Rules 20.9 and 21.6).
pub const TILDE: &str = "\u{223C}";
/// `∧` LOGICAL AND, U+2227.
pub const AND: &str = "\u{2227}";
/// `∨` LOGICAL OR, U+2228.
pub const OR: &str = "\u{2228}";
/// `→` RIGHTWARDS ARROW, U+2192.
pub const RIGHT_ARROW: &str = "\u{2192}";
/// `←` LEFTWARDS ARROW, U+2190.
pub const LEFT_ARROW: &str = "\u{2190}";
/// `↔` LEFT RIGHT ARROW, U+2194.
pub const TWO_WAY_ARROW: &str = "\u{2194}";
/// `↑` UPWARDS ARROW, U+2191.
pub const UP_ARROW: &str = "\u{2191}";
/// `↓` DOWNWARDS ARROW, U+2193.
pub const DOWN_ARROW: &str = "\u{2193}";
/// `↕` UP DOWN ARROW, U+2195.
pub const VERTICAL_ARROW: &str = "\u{2195}";
/// `⇒` RIGHTWARDS DOUBLE ARROW, U+21D2.
pub const RIGHT_DOUBLE_ARROW: &str = "\u{21D2}";
/// `⇐` LEFTWARDS DOUBLE ARROW, U+21D0.
pub const LEFT_DOUBLE_ARROW: &str = "\u{21D0}";
/// `⇔` LEFT RIGHT DOUBLE ARROW, U+21D4.
pub const TWO_WAY_DOUBLE_ARROW: &str = "\u{21D4}";
/// `↦` RIGHTWARDS ARROW FROM BAR, U+21A6.
pub const MAPS_TO: &str = "\u{21A6}";
/// `≡` IDENTICAL TO, U+2261: three bars, "is identical to" or "is congruent to".
pub const IDENTICAL: &str = "\u{2261}";
/// `≢` NOT IDENTICAL TO, U+2262.
pub const NOT_IDENTICAL: &str = "\u{2262}";
/// `≈` ALMOST EQUAL TO, U+2248: a tilde over a tilde.
pub const APPROXIMATE: &str = "\u{2248}";
/// `≉` NOT ALMOST EQUAL TO, U+2249.
pub const NOT_APPROXIMATE: &str = "\u{2249}";
/// `≅` APPROXIMATELY EQUAL TO, U+2245: a tilde over an equals sign, which geometry reads as "is congruent to".
pub const CONGRUENT: &str = "\u{2245}";
/// `≇` NEITHER APPROXIMATELY NOR ACTUALLY EQUAL TO, U+2247.
pub const NOT_CONGRUENT: &str = "\u{2247}";
/// `≃` ASYMPTOTICALLY EQUAL TO, U+2243: a tilde over a bar.
pub const ASYMPTOTIC: &str = "\u{2243}";
/// `≄` NOT ASYMPTOTICALLY EQUAL TO, U+2244.
pub const NOT_ASYMPTOTIC: &str = "\u{2244}";
/// `≁` NOT TILDE, U+2241.
pub const NOT_TILDE: &str = "\u{2241}";
/// `≦` LESS-THAN OVER EQUAL TO, U+2266.
pub const LESS_OVER_EQUAL: &str = "\u{2266}";
/// `≧` GREATER-THAN OVER EQUAL TO, U+2267.
pub const GREATER_OVER_EQUAL: &str = "\u{2267}";
/// `≲` LESS-THAN OR EQUIVALENT TO, U+2272: a tilde under a less-than sign.
pub const LESS_TILDE: &str = "\u{2272}";
/// `≳` GREATER-THAN OR EQUIVALENT TO, U+2273.
pub const GREATER_TILDE: &str = "\u{2273}";
/// `⫅` SUBSET OF ABOVE EQUALS SIGN, U+2AC5.
pub const SUBSET_OVER_EQUAL: &str = "\u{2AC5}";
/// `⫆` SUPERSET OF ABOVE EQUALS SIGN, U+2AC6.
pub const SUPERSET_OVER_EQUAL: &str = "\u{2AC6}";
/// `≐` APPROACHES THE LIMIT, U+2250: a dot over an equals sign.
pub const DOT_EQUAL: &str = "\u{2250}";
/// `≑` GEOMETRICALLY EQUAL TO, U+2251: a dot over and a dot under an equals sign.
pub const DOTS_EQUAL: &str = "\u{2251}";
/// `≗` RING EQUAL TO, U+2257.
pub const RING_EQUAL: &str = "\u{2257}";
/// `≜` DELTA EQUAL TO, U+225C: a triangle over an equals sign.
pub const DELTA_EQUAL: &str = "\u{225C}";
/// `≟` QUESTIONED EQUAL TO, U+225F.
pub const QUESTIONED_EQUAL: &str = "\u{225F}";
/// `∝` PROPORTIONAL TO, U+221D: "varies as".
pub const PROPORTIONAL: &str = "\u{221D}";
/// `∥` PARALLEL TO, U+2225.
pub const PARALLEL: &str = "\u{2225}";
/// `∦` NOT PARALLEL TO, U+2226.
pub const NOT_PARALLEL: &str = "\u{2226}";
/// `⟂` PERPENDICULAR, U+27C2. U+22A5 UP TACK, which print draws alike, is normalised to this.
pub const PERPENDICULAR: &str = "\u{27C2}";
/// `≮` NOT LESS-THAN, U+226E.
pub const NOT_LESS: &str = "\u{226E}";
/// `≯` NOT GREATER-THAN, U+226F.
pub const NOT_GREATER: &str = "\u{226F}";
/// `≰` NEITHER LESS-THAN NOR EQUAL TO, U+2270.
pub const NOT_LESS_EQUAL: &str = "\u{2270}";
/// `≱` NEITHER GREATER-THAN NOR EQUAL TO, U+2271.
pub const NOT_GREATER_EQUAL: &str = "\u{2271}";
/// `≪` MUCH LESS-THAN, U+226A.
pub const MUCH_LESS: &str = "\u{226A}";
/// `≫` MUCH GREATER-THAN, U+226B.
pub const MUCH_GREATER: &str = "\u{226B}";
/// `∴` THEREFORE, U+2234. It needs nothing before it.
pub const THEREFORE: &str = "\u{2234}";
/// `∵` BECAUSE, U+2235.
pub const BECAUSE: &str = "\u{2235}";
/// `∗` ASTERISK OPERATOR, U+2217. ASCII `*` is normalised to this.
pub const ASTERISK: &str = "\u{2217}";
/// `⇑` UPWARDS DOUBLE ARROW, U+21D1.
pub const UP_DOUBLE_ARROW: &str = "\u{21D1}";
/// `⇓` DOWNWARDS DOUBLE ARROW, U+21D3.
pub const DOWN_DOUBLE_ARROW: &str = "\u{21D3}";
/// `⇕` UP DOWN DOUBLE ARROW, U+21D5.
pub const VERTICAL_DOUBLE_ARROW: &str = "\u{21D5}";
/// `↗` NORTH EAST ARROW, U+2197.
pub const NORTH_EAST_ARROW: &str = "\u{2197}";
/// `↘` SOUTH EAST ARROW, U+2198.
pub const SOUTH_EAST_ARROW: &str = "\u{2198}";
/// `↖` NORTH WEST ARROW, U+2196.
pub const NORTH_WEST_ARROW: &str = "\u{2196}";
/// `↙` SOUTH WEST ARROW, U+2199.
pub const SOUTH_WEST_ARROW: &str = "\u{2199}";
/// `⇄` RIGHTWARDS ARROW OVER LEFTWARDS ARROW, U+21C4.
pub const RIGHT_OVER_LEFT_ARROW: &str = "\u{21C4}";
/// `⇌` RIGHTWARDS HARPOON OVER LEFTWARDS HARPOON, U+21CC: a reaction that goes both ways.
pub const HARPOONS: &str = "\u{21CC}";
/// `⇋` LEFTWARDS HARPOON OVER RIGHTWARDS HARPOON, U+21CB.
pub const HARPOONS_LEFT_OVER_RIGHT: &str = "\u{21CB}";
/// `⇀` RIGHTWARDS HARPOON WITH BARB UPWARDS, U+21C0.
pub const RIGHT_HARPOON_UP: &str = "\u{21C0}";
/// `⇁` RIGHTWARDS HARPOON WITH BARB DOWNWARDS, U+21C1.
pub const RIGHT_HARPOON_DOWN: &str = "\u{21C1}";
/// `↼` LEFTWARDS HARPOON WITH BARB UPWARDS, U+21BC.
pub const LEFT_HARPOON_UP: &str = "\u{21BC}";
/// `↽` LEFTWARDS HARPOON WITH BARB DOWNWARDS, U+21BD.
pub const LEFT_HARPOON_DOWN: &str = "\u{21BD}";
/// `⇆` LEFTWARDS ARROW OVER RIGHTWARDS ARROW, U+21C6.
pub const LEFT_OVER_RIGHT_ARROW: &str = "\u{21C6}";
/// `⇉` RIGHTWARDS PAIRED ARROWS, U+21C9: one over the other.
pub const RIGHT_PAIRED_ARROWS: &str = "\u{21C9}";
/// `⇇` LEFTWARDS PAIRED ARROWS, U+21C7.
pub const LEFT_PAIRED_ARROWS: &str = "\u{21C7}";
/// `↤` LEFTWARDS ARROW FROM BAR, U+21A4.
pub const MAPS_FROM: &str = "\u{21A4}";
/// `↛` RIGHTWARDS ARROW WITH STROKE, U+219B.
pub const NOT_RIGHT_ARROW: &str = "\u{219B}";
/// `↚` LEFTWARDS ARROW WITH STROKE, U+219A.
pub const NOT_LEFT_ARROW: &str = "\u{219A}";
/// `↮` LEFT RIGHT ARROW WITH STROKE, U+21AE.
pub const NOT_TWO_WAY_ARROW: &str = "\u{21AE}";
/// `⇏` RIGHTWARDS DOUBLE ARROW WITH STROKE, U+21CF.
pub const NOT_RIGHT_DOUBLE_ARROW: &str = "\u{21CF}";
/// `⇍` LEFTWARDS DOUBLE ARROW WITH STROKE, U+21CD.
pub const NOT_LEFT_DOUBLE_ARROW: &str = "\u{21CD}";
/// `⇎` LEFT RIGHT DOUBLE ARROW WITH STROKE, U+21CE.
pub const NOT_TWO_WAY_DOUBLE_ARROW: &str = "\u{21CE}";
/// `_` LOW LINE: a blank to be filled in, however long print draws it. A run of them is normalised to one.
pub const BLANK: &str = "_";
/// `‖` DOUBLE VERTICAL LINE, U+2016: the bars of a norm, or a sign between two things. [`PARALLEL`] is another sign.
pub const DOUBLE_BAR: &str = "\u{2016}";
/// `,` used as a mark of punctuation between items. A comma inside a numeral (`1,000`) is part of the numeral, not an operator.
pub const COMMA: &str = ",";
/// `:` COLON, a mark of punctuation, as in `f: X→Y`. Print draws the ratio sign the same way; see [`RATIO`].
pub const COLON: &str = ":";
/// `∶` RATIO, U+2236: "is to", a sign of comparison.
pub const RATIO: &str = "\u{2236}";
/// `∷` PROPORTION, U+2237: "as", between two ratios.
pub const PROPORTION: &str = "\u{2237}";
/// `;` SEMICOLON.
pub const SEMICOLON: &str = ";";
/// `.` FULL STOP, where it is not a decimal point.
pub const PERIOD: &str = ".";

/// Whether a point straight after the digits of a numeral is its decimal point, given the text after the point. It is, unless nothing but spaces follows it: at the very end of an expression, as at the end of a sentence, it is a full stop, which is reported as ambiguous ([`FULL_STOP_AFTER_NUMERAL`]). Every notation reads it so; in UEB that is the rule of the code itself, since a decimal point there has a digit after it.
pub(crate) fn point_is_decimal(after: &str) -> bool {
	!after.trim().is_empty()
}

/// Whether a comma, which is `text[start..end]`, stands where a comma that groups the digits of a numeral would: one to three digits directly before it, not after a decimal point, and exactly three directly after. LaTeX and AsciiMath read it so.
pub(crate) fn comma_may_group_digits(text: &str, start: usize, end: usize) -> bool {
	let bytes = text.as_bytes();
	// Four is enough to tell three from more.
	let before = bytes[..start].iter().rev().take(4).take_while(|b| b.is_ascii_digit()).count();
	let led_by_point = start > before && bytes[start - before - 1] == b'.';
	let after = bytes[end..].iter().take(4).take_while(|b| b.is_ascii_digit()).count();
	(1..=3).contains(&before) && !led_by_point && after == 3
}

/// What is said where a point at the very end, after a numeral, is read as a full stop.
pub(crate) const FULL_STOP_AFTER_NUMERAL: &str = "read as a full stop after a numeral";
/// `?` QUESTION MARK, as a mark of punctuation.
pub const QUESTION: &str = "?";
/// `“` LEFT DOUBLE QUOTATION MARK, U+201C. Print's straight `"` is made this or [`CLOSE_QUOTE`], by where it stands.
pub const OPEN_QUOTE: &str = "\u{201C}";
/// `”` RIGHT DOUBLE QUOTATION MARK, U+201D.
pub const CLOSE_QUOTE: &str = "\u{201D}";
/// `⟨` MATHEMATICAL LEFT ANGLE BRACKET, U+27E8, as for a vector or an inner product. The angle brackets U+2329 and U+3008 are read as this.
pub const OPEN_ANGLE: &str = "\u{27E8}";
/// `⟩` MATHEMATICAL RIGHT ANGLE BRACKET, U+27E9. U+232A and U+3009 are read as this.
pub const CLOSE_ANGLE: &str = "\u{27E9}";
/// `⌊` LEFT FLOOR, U+230A, also called a lower half bracket.
pub const OPEN_FLOOR: &str = "\u{230A}";
/// `⌋` RIGHT FLOOR, U+230B.
pub const CLOSE_FLOOR: &str = "\u{230B}";
/// `⌈` LEFT CEILING, U+2308, also called an upper half bracket.
pub const OPEN_CEILING: &str = "\u{2308}";
/// `⌉` RIGHT CEILING, U+2309.
pub const CLOSE_CEILING: &str = "\u{2309}";
/// `‘` LEFT SINGLE QUOTATION MARK, U+2018.
pub const OPEN_SINGLE_QUOTE: &str = "\u{2018}";
/// `’` RIGHT SINGLE QUOTATION MARK, U+2019.
pub const CLOSE_SINGLE_QUOTE: &str = "\u{2019}";
/// `«` LEFT-POINTING DOUBLE ANGLE QUOTATION MARK, U+00AB. Nemeth writes it as it writes [`OPEN_QUOTE`] (Rule 8 list).
pub const OPEN_ANGLE_QUOTE: &str = "\u{00AB}";
/// `»` RIGHT-POINTING DOUBLE ANGLE QUOTATION MARK, U+00BB.
pub const CLOSE_ANGLE_QUOTE: &str = "\u{00BB}";
/// `‐` HYPHEN, U+2010, between two numerals, as in `pages 10-20`. A hyphen in a word is part of the text.
pub const HYPHEN: &str = "\u{2010}";
/// `–` EN DASH, U+2013, as in `6.5–7.5`.
pub const DASH: &str = "\u{2013}";
/// `—` EM DASH, U+2014. Nemeth has one sign for it and for [`DASH`], and so has UEB unless print uses both (RUEB 7.2.4). The long dash of Nemeth, which stands for something left out, is another sign and not this one.
pub const EM_DASH: &str = "\u{2014}";

/// `¯` MACRON, U+00AF: in the tree, a bar directly over or under something, of whatever length. Two in a row are a double bar.
pub const MACRON: &str = "\u{00AF}";
/// `^` CIRCUMFLEX ACCENT: a hat over something.
pub const HAT: &str = "^";
/// `ˇ` CARON, U+02C7: a hat upside down.
pub const CARON: &str = "\u{02C7}";
/// `˙` DOT ABOVE, U+02D9: one dot over something, or under it.
pub const ONE_DOT: &str = "\u{02D9}";
/// `¨` DIAERESIS, U+00A8: two dots.
pub const TWO_DOTS: &str = "\u{00A8}";
/// `⃛` COMBINING THREE DOTS ABOVE, U+20DB: three dots.
pub const THREE_DOTS: &str = "\u{20DB}";
/// `∘` RING OPERATOR, U+2218: a hollow dot.
pub const RING: &str = "\u{2218}";
/// `⌒` FROWN, U+2312: an arc, high in the middle.
pub const ARC: &str = "\u{2312}";
/// `⌣` SMILE, U+2323: an arc, low in the middle.
pub const ARC_UP: &str = "\u{2323}";
/// `⏞` TOP CURLY BRACKET, U+23DE: a brace lying over something.
pub const BRACE_OVER: &str = "\u{23DE}";
/// `⏟` BOTTOM CURLY BRACKET, U+23DF.
pub const BRACE_UNDER: &str = "\u{23DF}";
/// `⎴` TOP SQUARE BRACKET, U+23B4.
pub const BRACKET_OVER: &str = "\u{23B4}";
/// `⎵` BOTTOM SQUARE BRACKET, U+23B5.
pub const BRACKET_UNDER: &str = "\u{23B5}";
/// `∞` INFINITY, U+221E. Like [`EMPTY_SET`], it is an identifier in the tree.
pub const INFINITY: &str = "\u{221E}";
/// `∂` PARTIAL DIFFERENTIAL, U+2202. An identifier, like [`INFINITY`].
pub const PARTIAL: &str = "\u{2202}";
/// `∇` NABLA, U+2207, also called del. An identifier, like [`INFINITY`].
pub const NABLA: &str = "\u{2207}";
/// `&` AMPERSAND, for a logical "and".
pub const AMPERSAND: &str = "&";
/// `%` PERCENT SIGN, written after what it applies to.
pub const PERCENT: &str = "%";
/// `°` DEGREE SIGN, U+00B0. It is not in the tree: as in TeX, a degree is a superscript [`RING`], which every reader gives for this sign.
pub const DEGREE: &str = "\u{B0}";
/// `$` DOLLAR SIGN. This and the other currency signs are identifiers in the tree, like [`INFINITY`]: they stand for something, before or after a numeral, as print has it (RUEB 3.10.1).
pub const DOLLAR: &str = "$";
/// `¢` CENT SIGN, U+00A2.
pub const CENT: &str = "\u{A2}";
/// `£` POUND SIGN, U+00A3.
pub const POUND: &str = "\u{A3}";
/// `¥` YEN SIGN, U+00A5, also for the yuan.
pub const YEN: &str = "\u{A5}";
/// `€` EURO SIGN, U+20AC.
pub const EURO: &str = "\u{20AC}";
/// `₣` FRENCH FRANC SIGN, U+20A3.
pub const FRANC: &str = "\u{20A3}";
/// `₦` NAIRA SIGN, U+20A6.
pub const NAIRA: &str = "\u{20A6}";

/// True for the currency signs that both braille codes have.
pub(crate) fn is_currency(text: &str) -> bool {
	matches!(text, DOLLAR | CENT | POUND | YEN | EURO | FRANC | NAIRA)
}
/// `∠` ANGLE, U+2220. This and the shapes after it are identifiers in the tree: each names something (`△ABC`), or stands for something left out (`2+□=5`).
pub const ANGLE: &str = "\u{2220}";
/// `△` WHITE UP-POINTING TRIANGLE, U+25B3.
pub const TRIANGLE: &str = "\u{25B3}";
/// `□` WHITE SQUARE, U+25A1. MathJax writes U+25FB.
pub const SQUARE: &str = "\u{25A1}";
/// `○` WHITE CIRCLE, U+25CB. MathJax writes U+25EF.
pub const CIRCLE: &str = "\u{25CB}";
/// `⬠` WHITE PENTAGON, U+2B20.
pub const PENTAGON: &str = "\u{2B20}";
/// `⬡` WHITE HEXAGON, U+2B21.
pub const HEXAGON: &str = "\u{2B21}";
/// `▭` WHITE RECTANGLE, U+25AD.
pub const RECTANGLE: &str = "\u{25AD}";
/// `▱` WHITE PARALLELOGRAM, U+25B1.
pub const PARALLELOGRAM: &str = "\u{25B1}";
/// `◊` LOZENGE, U+25CA, for a diamond.
pub const DIAMOND: &str = "\u{25CA}";
/// `☆` WHITE STAR, U+2606.
pub const STAR: &str = "\u{2606}";
/// `▲` BLACK UP-POINTING TRIANGLE, U+25B2.
pub const SOLID_TRIANGLE: &str = "\u{25B2}";
/// `■` BLACK SQUARE, U+25A0.
pub const SOLID_SQUARE: &str = "\u{25A0}";
/// `●` BLACK CIRCLE, U+25CF.
pub const SOLID_CIRCLE: &str = "\u{25CF}";
/// `∑` N-ARY SUMMATION, U+2211.
pub const SUM: &str = "\u{2211}";
/// `∏` N-ARY PRODUCT, U+220F.
pub const PRODUCT: &str = "\u{220F}";
/// `⋂` N-ARY INTERSECTION, U+22C2.
pub const BIG_INTERSECTION: &str = "\u{22C2}";
/// `⋃` N-ARY UNION, U+22C3.
pub const BIG_UNION: &str = "\u{22C3}";
/// `⋀` N-ARY LOGICAL AND, U+22C0.
pub const BIG_AND: &str = "\u{22C0}";
/// `⋁` N-ARY LOGICAL OR, U+22C1.
pub const BIG_OR: &str = "\u{22C1}";
/// `∫` INTEGRAL, U+222B.
pub const INTEGRAL: &str = "\u{222B}";
/// `∬` DOUBLE INTEGRAL, U+222C.
pub const DOUBLE_INTEGRAL: &str = "\u{222C}";
/// `∭` TRIPLE INTEGRAL, U+222D.
pub const TRIPLE_INTEGRAL: &str = "\u{222D}";
/// `∮` CONTOUR INTEGRAL, U+222E: an integral sign with a circle over it.
pub const CONTOUR_INTEGRAL: &str = "\u{222E}";
/// `⊕` CIRCLED PLUS, U+2295, a sign of operation.
pub const CIRCLED_PLUS: &str = "\u{2295}";
/// `⊖` CIRCLED MINUS, U+2296. The Nemeth Code prints U+229D.
pub const CIRCLED_MINUS: &str = "\u{2296}";
/// `⊗` CIRCLED TIMES, U+2297.
pub const CIRCLED_TIMES: &str = "\u{2297}";
/// `⊙` CIRCLED DOT OPERATOR, U+2299.
pub const CIRCLED_DOT: &str = "\u{2299}";

/// The large operators whose limits are printed under and over them in a displayed formula, each with the letter or sign of ordinary size that has the same shape. The Nemeth Code ignores the size (Rule 20.4).
pub(crate) const LARGE: &[(&str, &str)] = &[
	(SUM, "\u{03A3}"),
	(PRODUCT, "\u{03A0}"),
	(BIG_INTERSECTION, INTERSECTION),
	(BIG_UNION, UNION),
	(BIG_AND, AND),
	(BIG_OR, OR),
];

/// True for `∫`, `∬`, `∭`, and `∮`.
pub(crate) fn is_integral(op: &str) -> bool {
	matches!(op, INTEGRAL | DOUBLE_INTEGRAL | TRIPLE_INTEGRAL | CONTOUR_INTEGRAL)
}

/// True for an integral sign, or for a sum, a product, or another large operator that applies to everything after it.
pub(crate) fn is_large_operator(op: &str) -> bool {
	is_integral(op) || LARGE.iter().any(|(large, _)| *large == op)
}

/// The function names the tree knows: an [`Identifier`] whose text is one of these is a function name, written upright in print, and not a letter.
///
/// They are the abbreviated function names in the list at the head of Rule 18 of the Nemeth Code that LaTeX has a command for (`mod` has `\bmod` and `\pmod`), together with `arcsin`, `arccos`, and `arctan`, which the code writes as `arc` joined to the name that follows (Rule 18.4.2).
///
/// [`Identifier`]: crate::NodeKind::Identifier
pub const FUNCTION_NAMES: &[&str] = &[
	"arccos", "arcsin", "arctan", "arg", "cos", "cosh", "cot", "coth", "csc", "det", "exp", "inf", "lim", "ln", "log",
	"max", "min", "mod", "sec", "sin", "sinh", "sup", "tan", "tanh",
];

/// The name in [`FUNCTION_NAMES`] that stands between two numbers, as in `17 mod 5`, or before one, as in `(mod 5)`. Print always has spaces around it. Text that is only this word is read as the name, since it is never anything else.
pub(crate) const MODULO: &str = "mod";

/// The function name that has a bar over or under it for an upper or a lower limit (Nemeth Rule 18.3).
pub(crate) const LIMIT: &str = "lim";

/// The names in [`FUNCTION_NAMES`] whose limits are printed under them in a displayed formula.
pub(crate) fn takes_limits(name: &str) -> bool {
	matches!(name, "det" | "inf" | LIMIT | "max" | "min" | "sup")
}

/// True if `text` is one of [`FUNCTION_NAMES`].
pub(crate) fn is_function_name(text: &str) -> bool {
	FUNCTION_NAMES.contains(&text)
}

/// The role an operator character plays in a row.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[non_exhaustive]
pub enum OperatorClass {
	/// `+ − ± ∓`: stands between two operands, or before one as a sign.
	Sign,
	/// `× ⋅ ÷ / ∪ ∩ ∖ ∧ ∨` and the single bar `|`: stands between two operands.
	Operation,
	/// `= < > ≤ ≥ ≠ ∼`, the signs of membership and inclusion, arrows, and the bar that means "such that": stands between two expressions. So do `∴` and `∵`, which may also come first.
	Comparison,
	/// `∀ ∃ ¬ ∑ ∏ ∫ ⋂ ⋃`: stands before what it applies to. So does `∼` where it means "not", which its class does not show.
	Prefix,
	/// An opening delimiter that is not paired into a group.
	Open,
	/// A closing delimiter that is not paired into a group.
	Close,
	/// An invisible operator (U+2061 to U+2064). It has no printed form.
	Invisible,
	/// `,`, `:`, `;`, `.`, `–`, and `—`: marks of punctuation. They need nothing on either side, and are not operands.
	Separator,
	/// `“`, `‘`, and `«`: stand before what they enclose.
	OpenQuote,
	/// `”`, `’`, and `»`: stand after it.
	CloseQuote,
	/// `!` and `%`: written after an operand, and ending one.
	Postfix,
	/// `…` and `⋯`, terms left out, and `_`, a blank. It takes the place of an operand.
	Ellipsis,
	/// `′`, `″`, and `‴`: primes, which mark what they follow.
	Prime,
	/// Anything else.
	Other,
}

/// The role of `op`. Characters this crate does not know are [`OperatorClass::Other`].
pub fn operator_class(op: &str) -> OperatorClass {
	match op {
		PLUS | MINUS | PLUS_MINUS | MINUS_PLUS => OperatorClass::Sign,
		TIMES | DOT | DIVIDE | SLASH | UNION | INTERSECTION | SET_MINUS | BAR | DOUBLE_BAR => OperatorClass::Operation,
		AND | OR | ASTERISK | AMPERSAND => OperatorClass::Operation,
		CIRCLED_PLUS | CIRCLED_MINUS | CIRCLED_TIMES | CIRCLED_DOT => OperatorClass::Operation,
		FOR_ALL | EXISTS | NOT_EXISTS | NOT => OperatorClass::Prefix,
		_ if is_large_operator(op) => OperatorClass::Prefix,
		TILDE => OperatorClass::Comparison,
		EQUALS | LESS | GREATER | LESS_EQUAL | GREATER_EQUAL | NOT_EQUAL | SUCH_THAT => OperatorClass::Comparison,
		ELEMENT | NOT_ELEMENT | CONTAINS | NOT_CONTAINS => OperatorClass::Comparison,
		SUBSET | SUPERSET | SUBSET_EQUAL | SUPERSET_EQUAL => OperatorClass::Comparison,
		NOT_SUBSET | NOT_SUPERSET | NOT_SUBSET_EQUAL | NOT_SUPERSET_EQUAL => OperatorClass::Comparison,
		IDENTICAL | NOT_IDENTICAL | APPROXIMATE | NOT_APPROXIMATE | CONGRUENT | NOT_CONGRUENT | ASYMPTOTIC
		| NOT_ASYMPTOTIC | NOT_TILDE | PROPORTIONAL | PARALLEL | NOT_PARALLEL | PERPENDICULAR | NOT_LESS
		| NOT_GREATER | NOT_LESS_EQUAL | NOT_GREATER_EQUAL | MUCH_LESS | MUCH_GREATER | THEREFORE | BECAUSE => {
			OperatorClass::Comparison
		}
		LESS_OVER_EQUAL | GREATER_OVER_EQUAL | LESS_TILDE | GREATER_TILDE | SUBSET_OVER_EQUAL | SUPERSET_OVER_EQUAL
		| DOT_EQUAL | DOTS_EQUAL | RING_EQUAL | DELTA_EQUAL | QUESTIONED_EQUAL => OperatorClass::Comparison,
		_ if is_arrow(op) => OperatorClass::Comparison,
		"(" | "[" | "{" | OPEN_ANGLE | OPEN_FLOOR | OPEN_CEILING => OperatorClass::Open,
		")" | "]" | "}" | CLOSE_ANGLE | CLOSE_FLOOR | CLOSE_CEILING => OperatorClass::Close,
		"\u{2061}" | "\u{2062}" | "\u{2063}" | "\u{2064}" => OperatorClass::Invisible,
		COMMA | COLON | SEMICOLON | PERIOD | HYPHEN | DASH | EM_DASH => OperatorClass::Separator,
		OPEN_QUOTE | OPEN_SINGLE_QUOTE | OPEN_ANGLE_QUOTE => OperatorClass::OpenQuote,
		CLOSE_QUOTE | CLOSE_SINGLE_QUOTE | CLOSE_ANGLE_QUOTE => OperatorClass::CloseQuote,
		RATIO | PROPORTION => OperatorClass::Comparison,
		FACTORIAL | PERCENT => OperatorClass::Postfix,
		ELLIPSIS | MIDLINE_ELLIPSIS | BLANK => OperatorClass::Ellipsis,
		PRIME | DOUBLE_PRIME | TRIPLE_PRIME => OperatorClass::Prime,
		_ => OperatorClass::Other,
	}
}

/// True for the marks of punctuation other than the comma, which has rules of its own.
pub(crate) fn is_punctuation(op: &str) -> bool {
	matches!(op, COLON | SEMICOLON | PERIOD | QUESTION | HYPHEN) || is_dash(op) || is_quote(op)
}

/// True for a letter, or a numeral up to twenty, in a circle: `Ⓐ`, `ⓐ`, `①`.
pub(crate) fn is_circled(text: &str) -> bool {
	single_char(text).is_some_and(|c| matches!(c, '\u{24B6}'..='\u{24E9}' | '\u{2460}'..='\u{2473}' | '\u{24EA}'))
}

/// True for `∠`, the shapes, and what is in a circle.
pub(crate) fn is_shape(text: &str) -> bool {
	is_circled(text)
		|| matches!(
			text,
			ANGLE
				| TRIANGLE
				| SQUARE
				| CIRCLE
				| PENTAGON
				| HEXAGON
				| RECTANGLE
				| PARALLELOGRAM
				| DIAMOND
				| STAR
				| SOLID_TRIANGLE
				| SOLID_SQUARE
				| SOLID_CIRCLE
		)
}

/// True if `node` is a shape other than an angle sign, or one with scripts: something that may stand for a number that was left out, and have a unit after it.
pub(crate) fn may_be_omission(node: &crate::Node) -> bool {
	match &node.kind {
		crate::NodeKind::Identifier(text) => is_shape(text) && text != ANGLE && !is_circled(text),
		crate::NodeKind::Scripts { base, .. } => may_be_omission(base),
		_ => false,
	}
}

/// True for the signs that are identifiers in the tree though they are not letters: `∅ ∞ ∂ ∇`, the shapes, and the currency signs.
pub(crate) fn is_sign_identifier(text: &str) -> bool {
	matches!(text, EMPTY_SET | INFINITY | PARTIAL | NABLA) || is_shape(text) || is_currency(text)
}

/// True for `–` and `—`.
pub(crate) fn is_dash(op: &str) -> bool {
	matches!(op, DASH | EM_DASH)
}

/// True for a quotation mark that faces one way or the other.
pub(crate) fn is_quote(op: &str) -> bool {
	matches!(operator_class(op), OperatorClass::OpenQuote | OperatorClass::CloseQuote)
}

/// The closing quotation mark that goes with an opening one.
pub(crate) fn closing_quote(open: &str) -> Option<&'static str> {
	match open {
		OPEN_QUOTE => Some(CLOSE_QUOTE),
		OPEN_SINGLE_QUOTE => Some(CLOSE_SINGLE_QUOTE),
		OPEN_ANGLE_QUOTE => Some(CLOSE_ANGLE_QUOTE),
		_ => None,
	}
}

/// Long arrows, each with the arrow of ordinary length it is a longer form of.
const LONG_ARROWS: &[(&str, &str)] = &[
	("\u{27F6}", RIGHT_ARROW),
	("\u{27F5}", LEFT_ARROW),
	("\u{27F7}", TWO_WAY_ARROW),
	("\u{27F9}", RIGHT_DOUBLE_ARROW),
	("\u{27F8}", LEFT_DOUBLE_ARROW),
	("\u{27FA}", TWO_WAY_DOUBLE_ARROW),
	("\u{27FC}", MAPS_TO),
	("\u{27FB}", MAPS_FROM),
];

/// True if `op` is an arrow this crate knows.
pub(crate) fn is_arrow(op: &str) -> bool {
	let ordinary = [
		RIGHT_ARROW,
		LEFT_ARROW,
		TWO_WAY_ARROW,
		UP_ARROW,
		DOWN_ARROW,
		VERTICAL_ARROW,
		RIGHT_DOUBLE_ARROW,
		LEFT_DOUBLE_ARROW,
		TWO_WAY_DOUBLE_ARROW,
		MAPS_TO,
		UP_DOUBLE_ARROW,
		DOWN_DOUBLE_ARROW,
		VERTICAL_DOUBLE_ARROW,
		NORTH_EAST_ARROW,
		SOUTH_EAST_ARROW,
		NORTH_WEST_ARROW,
		SOUTH_WEST_ARROW,
		RIGHT_OVER_LEFT_ARROW,
		HARPOONS,
		HARPOONS_LEFT_OVER_RIGHT,
		RIGHT_HARPOON_UP,
		RIGHT_HARPOON_DOWN,
		LEFT_HARPOON_UP,
		LEFT_HARPOON_DOWN,
		LEFT_OVER_RIGHT_ARROW,
		RIGHT_PAIRED_ARROWS,
		LEFT_PAIRED_ARROWS,
		MAPS_FROM,
		NOT_RIGHT_ARROW,
		NOT_LEFT_ARROW,
		NOT_TWO_WAY_ARROW,
		NOT_RIGHT_DOUBLE_ARROW,
		NOT_LEFT_DOUBLE_ARROW,
		NOT_TWO_WAY_DOUBLE_ARROW,
	];
	ordinary.contains(&ordinary_length(op))
}

/// The arrow of ordinary length that a long arrow is a form of, and anything else unchanged. Braille shows the length of an arrow only where it means something (Nemeth Rule 22.5.3; *Guidelines for Technical Material* 13.2 for UEB), which print alone does not say, so `⟹` and `⇒` are written the same.
pub(crate) fn ordinary_length(op: &str) -> &str {
	LONG_ARROWS.iter().find(|(long, _)| *long == op).map_or(op, |&(_, ordinary)| ordinary)
}

/// True if a tilde that comes after `before` in a row means "not": there is nothing there for it to relate to what follows (Nemeth Rules 20.9 and 21.6).
pub(crate) fn tilde_means_not(before: &[crate::Node]) -> bool {
	!crate::bars::ends_operand(before)
}

/// Maps the alternative spellings of an operator to the canonical character the tree uses, and returns anything else unchanged.
pub(crate) fn canonical_operator(op: &str) -> &str {
	match op {
		"-" => MINUS,
		"\u{00B7}" => DOT,
		"\u{2215}" => SLASH,
		"\u{2A7D}" => LESS_EQUAL,
		"\u{2A7E}" => GREATER_EQUAL,
		"'" => PRIME,
		"\\" | "\u{29F5}" => SET_MINUS,
		"\u{220A}" => ELEMENT,
		"\u{220D}" => CONTAINS,
		"~" => TILDE,
		"*" => ASTERISK,
		"\u{22A5}" => PERPENDICULAR,
		"\u{25FB}" => SQUARE,
		"\u{25EF}" => CIRCLE,
		"\u{229D}" => CIRCLED_MINUS,
		"\u{25B5}" => TRIANGLE,
		"\u{25C7}" => DIAMOND,
		"\u{25B4}" => SOLID_TRIANGLE,
		"\u{25FC}" => SOLID_SQUARE,
		// The angle brackets of Miscellaneous Technical and of CJK, which converters use for those of mathematics.
		"\u{2329}" | "\u{3008}" => OPEN_ANGLE,
		"\u{232A}" | "\u{3009}" => CLOSE_ANGLE,
		// The masculine ordinal indicator, which converters use for a degree sign.
		"\u{00BA}" => DEGREE,
		_ if is_blank_line(op) => BLANK,
		// A sign and U+0338, the long solidus over it.
		other => other.strip_suffix('\u{338}').and_then(negated).unwrap_or(other),
	}
}

/// True for a run of low lines.
pub(crate) fn is_blank_line(text: &str) -> bool {
	!text.is_empty() && text.bytes().all(|b| b == b'_')
}

/// Signs, and the same signs with a stroke through them.
const NEGATIONS: &[(&str, &str)] = &[
	(EQUALS, NOT_EQUAL),
	(EXISTS, NOT_EXISTS),
	(RIGHT_ARROW, NOT_RIGHT_ARROW),
	(LEFT_ARROW, NOT_LEFT_ARROW),
	(TWO_WAY_ARROW, NOT_TWO_WAY_ARROW),
	(RIGHT_DOUBLE_ARROW, NOT_RIGHT_DOUBLE_ARROW),
	(LEFT_DOUBLE_ARROW, NOT_LEFT_DOUBLE_ARROW),
	(TWO_WAY_DOUBLE_ARROW, NOT_TWO_WAY_DOUBLE_ARROW),
	(ELEMENT, NOT_ELEMENT),
	(CONTAINS, NOT_CONTAINS),
	(SUBSET, NOT_SUBSET),
	(SUPERSET, NOT_SUPERSET),
	(SUBSET_EQUAL, NOT_SUBSET_EQUAL),
	(SUPERSET_EQUAL, NOT_SUPERSET_EQUAL),
	(IDENTICAL, NOT_IDENTICAL),
	(APPROXIMATE, NOT_APPROXIMATE),
	(CONGRUENT, NOT_CONGRUENT),
	(ASYMPTOTIC, NOT_ASYMPTOTIC),
	(TILDE, NOT_TILDE),
	(PARALLEL, NOT_PARALLEL),
	(LESS, NOT_LESS),
	(GREATER, NOT_GREATER),
	(LESS_EQUAL, NOT_LESS_EQUAL),
	(GREATER_EQUAL, NOT_GREATER_EQUAL),
];

/// The sign that is `op` with a stroke through it.
pub(crate) fn negated(op: &str) -> Option<&'static str> {
	NEGATIONS.iter().find(|(plain, _)| *plain == op).map(|&(_, negated)| negated)
}

/// The sign that has a stroke through it in `op`.
pub(crate) fn without_negation(op: &str) -> Option<&'static str> {
	NEGATIONS.iter().find(|(_, negated)| *negated == op).map(|&(plain, _)| plain)
}

/// How many primes `op` is: 1 for `′`, 2 for `″`, 3 for `‴`, and 0 for anything else.
pub(crate) fn prime_count(op: &str) -> usize {
	match op {
		PRIME => 1,
		DOUBLE_PRIME => 2,
		TRIPLE_PRIME => 3,
		_ => 0,
	}
}

/// The primes a superscript begins with: how many items they take up.
pub(crate) fn leading_primes(script: &[crate::Node]) -> usize {
	script.iter().take_while(|n| matches!(&n.kind, crate::NodeKind::Operator(op) if prime_count(op) > 0)).count()
}

/// True if `script` is a ring and nothing else. As a superscript, that is a degree sign.
pub(crate) fn is_degree(script: &crate::Node) -> bool {
	let ring = |node: &crate::Node| matches!(&node.kind, crate::NodeKind::Operator(op) if op == RING);
	match script.row_items() {
		Some([only]) => ring(only),
		Some(_) => false,
		None => ring(script),
	}
}

/// True if a degree sign straight after `node` is on it. After a sign of operation or comparison, or an opening bracket, it is on nothing: `1+°C`.
pub(crate) fn bears_degree(node: &crate::Node) -> bool {
	let crate::NodeKind::Operator(op) = &node.kind else { return true };
	!matches!(
		operator_class(op),
		OperatorClass::Sign
			| OperatorClass::Operation
			| OperatorClass::Comparison
			| OperatorClass::Separator
			| OperatorClass::Prefix
			| OperatorClass::Open
			| OperatorClass::OpenQuote
	)
}

/// True if primes straight after `node` are a superscript on it: anything but a sign of operation or comparison, a mark of punctuation, or what opens something. A closing bracket takes them, as in `(x)′` where the brackets are not paired yet, and so does an ellipsis, a prefix such as `∂`, and a sign this crate has no class for.
pub(crate) fn bears_prime(node: &crate::Node) -> bool {
	let crate::NodeKind::Operator(op) = &node.kind else { return true };
	matches!(
		operator_class(op),
		OperatorClass::Close | OperatorClass::Ellipsis | OperatorClass::Other | OperatorClass::Prefix
	)
}

/// True if `node` is a row of primes and nothing else.
pub(crate) fn is_primes(node: &crate::Node) -> bool {
	node.row_items().is_some_and(|items| !items.is_empty() && leading_primes(items) == items.len())
}

/// True for a large operator that has its scripts over and under it in a displayed formula: all but the integrals, which have them at the side.
pub(crate) fn has_limits(op: &str) -> bool {
	is_large_operator(op) && !is_integral(op)
}

/// True for `(`, `[`, `{`, `⟨`, `⌊`, and `⌈`.
pub(crate) fn is_open_delimiter(s: &str) -> bool {
	operator_class(s) == OperatorClass::Open
}

/// True for `)`, `]`, `}`, `⟩`, `⌋`, and `⌉`.
pub(crate) fn is_close_delimiter(s: &str) -> bool {
	operator_class(s) == OperatorClass::Close
}

/// The right delimiter that goes with a left one. A vertical bar is its own.
pub(crate) fn closing_delimiter(open: &str) -> &str {
	match open {
		"(" => ")",
		"[" => "]",
		"{" => "}",
		OPEN_ANGLE => CLOSE_ANGLE,
		OPEN_FLOOR => CLOSE_FLOOR,
		OPEN_CEILING => CLOSE_CEILING,
		other => other,
	}
}

/// True if `text` is a numeral this crate can translate: ASCII digits with at most one decimal point, and at least one digit.
pub(crate) fn is_plain_number(text: &str) -> bool {
	let mut digits = 0;
	let mut points = 0;
	for b in text.bytes() {
		match b {
			b'0'..=b'9' => digits += 1,
			b'.' => points += 1,
			_ => return false,
		}
	}
	digits > 0 && points <= 1
}

/// True if `text` is a numeral as [`is_plain_number`] has it, or one whose whole part is also grouped by commas: every comma stands between two digits and before the decimal point, as in `1,000,000` and `12,345.5`.
pub(crate) fn is_grouped_number(text: &str) -> bool {
	let bytes = text.as_bytes();
	let digit_at = |i: usize| bytes.get(i).is_some_and(u8::is_ascii_digit);
	let whole_part = text.find('.').unwrap_or(text.len());
	let commas_group_the_whole_part = bytes
		.iter()
		.enumerate()
		.all(|(i, &b)| b != b',' || (i > 0 && i < whole_part && digit_at(i - 1) && digit_at(i + 1)));
	commas_group_the_whole_part && is_plain_number(&text.replace(',', ""))
}

/// True if `text` is what is left of the beginning of a numeral when the digits after it have a bar or a dot over or under them: a numeral, a decimal point alone, or digits that end in a comma that groups them.
pub(crate) fn is_numeral_start(text: &str) -> bool {
	is_grouped_number(&format!("{text}0")) && !text.is_empty()
}

/// The one character of `text`, if it is exactly one character long.
pub(crate) fn single_char(text: &str) -> Option<char> {
	let mut chars = text.chars();
	let c = chars.next()?;
	chars.next().is_none().then_some(c)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_comma_groups_digits_between_one_to_three_and_three() {
		let at = |text: &str| {
			let i = text.find(',').unwrap_or_default();
			comma_may_group_digits(text, i, i + 1)
		};
		for text in ["1,000", "12,345", "x+999,000", "7,250,000"] {
			assert!(at(text), "{text}");
		}
		for text in ["1000,000", "1,00", "1,0000", ",000", "0.5,000", "a,000", "1,"] {
			assert!(!at(text), "{text}");
		}
	}

	#[test]
	fn classes() {
		assert_eq!(operator_class("+"), OperatorClass::Sign);
		assert_eq!(operator_class(MINUS), OperatorClass::Sign);
		assert_eq!(operator_class("-"), OperatorClass::Other, "hyphen-minus must be canonicalised first");
		assert_eq!(operator_class(canonical_operator("-")), OperatorClass::Sign);
		assert_eq!(operator_class(TIMES), OperatorClass::Operation);
		assert_eq!(operator_class(NOT_EQUAL), OperatorClass::Comparison);
		assert_eq!(operator_class("("), OperatorClass::Open);
		assert_eq!(operator_class("}"), OperatorClass::Close);
		assert_eq!(operator_class("\u{2062}"), OperatorClass::Invisible);
		assert_eq!(operator_class("!"), OperatorClass::Postfix);
		assert_eq!(operator_class("…"), OperatorClass::Ellipsis);
		assert_eq!(operator_class(";"), OperatorClass::Separator);
		assert_eq!(operator_class("∶"), OperatorClass::Comparison);
		assert_eq!(operator_class("?"), OperatorClass::Other);
		assert_eq!(operator_class(","), OperatorClass::Separator);
		assert_eq!(operator_class("∪"), OperatorClass::Operation);
		assert_eq!(operator_class("∈"), OperatorClass::Comparison);
		assert_eq!(operator_class(BAR), OperatorClass::Operation);
		assert_eq!(operator_class(SUCH_THAT), OperatorClass::Comparison);
		assert_eq!(operator_class("∧"), OperatorClass::Operation);
		assert_eq!(operator_class("∀"), OperatorClass::Prefix);
		assert_eq!(operator_class("¬"), OperatorClass::Prefix);
		assert_eq!(operator_class("→"), OperatorClass::Comparison);
		assert_eq!(operator_class("⟺"), OperatorClass::Comparison);
		assert_eq!(operator_class("⇝"), OperatorClass::Other);
	}

	#[test]
	fn arrows() {
		for (long, ordinary) in LONG_ARROWS {
			assert!(is_arrow(long) && is_arrow(ordinary));
			assert_eq!(ordinary_length(long), *ordinary);
			assert_eq!(ordinary_length(ordinary), *ordinary);
		}
		assert!(!is_arrow("="));
		assert_eq!(ordinary_length("="), "=");
	}

	#[test]
	fn negations() {
		assert_eq!(canonical_operator("=\u{338}"), NOT_EQUAL);
		assert_eq!(canonical_operator("∈\u{338}"), "∉");
		assert_eq!(canonical_operator("+\u{338}"), "+\u{338}");
		for (plain, negated) in NEGATIONS {
			// All are signs of comparison but `∃` and `∄`.
			let class = if *plain == EXISTS { OperatorClass::Prefix } else { OperatorClass::Comparison };
			assert_eq!(operator_class(plain), class);
			assert_eq!(operator_class(negated), class);
		}
	}

	#[test]
	fn function_names() {
		assert!(is_function_name("sin"));
		assert!(is_function_name("arctan"));
		assert!(!is_function_name("Sin"));
		assert!(is_function_name("lim"));
		assert!(!is_function_name("s"));
		assert!(!is_function_name(""));
		for (i, a) in FUNCTION_NAMES.iter().enumerate() {
			assert!(a.bytes().all(|b| b.is_ascii_lowercase()), "{a}");
			assert!(!FUNCTION_NAMES[i + 1..].contains(a), "{a} is listed twice");
		}
	}

	#[test]
	fn grouped_numbers() {
		for ok in ["0", "3.14", ".5", "1,000", "1,000,000", "12,345.5", "1,2"] {
			assert!(is_grouped_number(ok), "{ok}");
		}
		for bad in ["", ",", "1,", ",1", "1,,2", "1.,2", "1,.2", "1.5,000", "1.2.3", "1 000", "-1,000"] {
			assert!(!is_grouped_number(bad), "{bad}");
		}
	}

	#[test]
	fn plain_numbers() {
		for ok in ["0", "12", "3.14", ".5", "3."] {
			assert!(is_plain_number(ok), "{ok}");
		}
		for bad in ["", ".", "1.2.3", "1,000", "-1", "１", "1e5"] {
			assert!(!is_plain_number(bad), "{bad}");
		}
	}

	#[test]
	fn single() {
		assert_eq!(single_char("x"), Some('x'));
		assert_eq!(single_char("α"), Some('α'));
		assert_eq!(single_char(""), None);
		assert_eq!(single_char("xy"), None);
	}
}
