//! UEB symbol tables.
//!
//! Everything here is data. Braille is written in ASCII braille, the form the *Guidelines for Technical Material* (GTM) themselves print, so that an entry can be compared with its source by eye. Each entry names the section it was taken from. Nothing was entered from memory.

use crate::{
	braille::Cell,
	faces::Face,
	spatial::{Enlarged, Side},
	symbols as sym,
};

/// Numeric indicator (RUEB 6.1). In numeric mode the digits are the letters a to j.
pub(crate) const NUMERIC: Cell = Cell::ascii(b'#');
/// Simple numeric fraction line, in numeric mode only (GTM 6.1).
pub(crate) const NUMERIC_LINE: Cell = Cell::ascii(b'/');
/// Decimal point (RUEB 6.2.1). Three of them are the ellipsis (RUEB 7.3).
pub(crate) const POINT: Cell = Cell::ascii(b'4');
/// Comma, inside a numeral (RUEB 6.2.1) and between items.
pub(crate) const COMMA: Cell = Cell::ascii(b'1');
/// Marks of punctuation (RUEB 7). Print and UEB both write the ratio sign as a colon (GTM 3, symbol list).
pub(crate) static PUNCTUATION: &[Sign] = &[
	sign(sym::SEMICOLON, "2", "semicolon"),
	sign(sym::COLON, "3", "colon"),
	sign(sym::PERIOD, "4", "full stop"),
	sign(sym::QUESTION, "8", "question mark"),
];
/// Quotation marks (RUEB 7.6). Those of two cells that stand for `“` and `”` are for where the others would be read as something else (7.6.7 and 7.6.8), and are last here so that the others are found first.
pub(crate) static QUOTES: &[Sign] = &[
	sign(sym::OPEN_QUOTE, "8", "opening quotation mark"),
	sign(sym::CLOSE_QUOTE, "0", "closing quotation mark"),
	sign(sym::OPEN_SINGLE_QUOTE, ",8", "opening single quotation mark"),
	sign(sym::CLOSE_SINGLE_QUOTE, ",0", "closing single quotation mark"),
	sign(sym::OPEN_ANGLE_QUOTE, "_8", "opening angle quotation mark"),
	sign(sym::CLOSE_ANGLE_QUOTE, "_0", "closing angle quotation mark"),
	sign(sym::OPEN_QUOTE, "^8", "two-cell opening quotation mark"),
	sign(sym::CLOSE_QUOTE, "^0", "two-cell closing quotation mark"),
];
/// A low line, "regardless of its length" in print (RUEB 7.2.3), for a blank (GTM 3.6).
pub(crate) static BLANK_LINE: Sign = sign(sym::BLANK, ".-", "low line");

/// The dash, and the long dash, which is used only where print has both (RUEB 7.2).
pub(crate) static DASHES: &[Sign] = &[sign(sym::DASH, ",-", "dash"), sign(sym::EM_DASH, "\",-", "long dash")];
/// The cell of the question mark and the opening quotation mark.
pub(crate) const QUOTE: Cell = Cell::ascii(b'8');
/// What begins the quotation marks of two cells.
pub(crate) const TWO_CELL: Cell = Cell::ascii(b'^');
/// The cell of the ratio sign and the colon.
pub(crate) const COLON: Cell = Cell::ascii(b'3');
/// General fraction indicators (GTM 6.4).
pub(crate) const FRACTION_OPEN: Cell = Cell::ascii(b'(');
pub(crate) const FRACTION_CLOSE: Cell = Cell::ascii(b')');
/// Radical signs (GTM 8).
pub(crate) const RADICAL_OPEN: Cell = Cell::ascii(b'%');
pub(crate) const RADICAL_CLOSE: Cell = Cell::ascii(b'+');
/// Level change indicators and braille grouping indicators (GTM 7).
pub(crate) const SUBSCRIPT: Cell = Cell::ascii(b'5');
pub(crate) const SUPERSCRIPT: Cell = Cell::ascii(b'9');
pub(crate) const GROUPING_OPEN: Cell = Cell::ascii(b'<');
pub(crate) const GROUPING_CLOSE: Cell = Cell::ascii(b'>');
/// The vertical juxtaposition indicator, between one thing and what is printed below it (GTM 14.3.3).
pub(crate) const JUXTAPOSED: Cell = Cell::ascii(b']');
/// Prime (GTM 11).
pub(crate) const PRIME: Cell = Cell::ascii(b'7');
/// Factorial sign (GTM 11).
pub(crate) const FACTORIAL: Cell = Cell::ascii(b'6');
/// Hyphen, which GTM 3.2.1 permits for a minus sign.
pub(crate) const HYPHEN: Cell = Cell::ascii(b'-');
/// Grade 1 indicator (RUEB 5.2 to 5.4): one for a symbol, two for a symbols-sequence, three for a passage.
pub(crate) const GRADE1: Cell = Cell::ascii(b';');
/// Capitals indicator (RUEB 8.3 to 8.5), counted the same way.
pub(crate) const CAPITAL: Cell = Cell::ascii(b',');
/// After a grade 1 or capitals indicator, ends the mode (RUEB 5.5, 8.6).
pub(crate) const TERMINATOR: Cell = Cell::ascii(b'\'');
/// Before a letter, the Greek letter (RUEB 4.5); before a general fraction line (GTM 6), part of it.
pub(crate) const DOTS46: Cell = Cell::ascii(b'.');
/// Dot 5: in numeric mode before a digit, a space in a numeral (RUEB 6.6).
pub(crate) const DOT5: Cell = Cell::ascii(b'"');

/// Indicators for what is printed directly below and directly above the item before them (GTM 7.9).
pub(crate) const DIRECTLY_BELOW: &str = Cell::checked(".5");
pub(crate) const DIRECTLY_ABOVE: &str = Cell::checked(".9");
/// Integral sign (GTM 11, symbol list). A double and a triple one are written with as many: see `docs/limitations.md`.
pub(crate) const INTEGRAL: Cell = Cell::ascii(b'!');

/// The therefore sign (GTM 11). In grade 2 it is a capital and `ch`, which alone is `child` (GTM 11.3).
pub(crate) const THEREFORE: &str = Cell::checked(",*");

/// Arrow indicator (GTM 13.1). It needs grade 1 mode, and what follows it up to the sign for the arrow's direction belongs to the arrow.
pub(crate) const ARROW: Cell = Cell::ascii(b'\\');

/// The cells that begin a symbol of more than one cell (RUEB 2.1): a symbol is any number of these and then one other cell.
pub(crate) fn is_prefix(cell: Cell) -> bool {
	matches!(cell.to_ascii(), '"' | '.' | '_' | '@' | '^' | ',' | '#')
}

use crate::braille::sign;
pub(crate) use crate::braille::{Sign, sign_for};

/// Signs of operation and comparison, and signs that come before what they apply to: GTM 3 (2018), symbol lists, where no other section is named. The slash is GTM 6.3. Where one sign begins another, the longer comes first.
pub(crate) static SIGNS: &[Sign] = &[
	sign(sym::PLUS, "\"6", "plus sign"),
	sign(sym::MINUS, "\"-", "minus sign"),
	sign(sym::PLUS_MINUS, "_6", "plus-or-minus sign"),
	sign(sym::MINUS_PLUS, "_-", "minus-or-plus sign"),
	sign(sym::TIMES, "\"8", "multiplication cross"),
	sign(sym::DOT, "\"4", "multiplication dot"),
	sign(sym::DIVIDE, "\"/", "division sign"),
	sign(sym::SLASH, "_/", "slash"),
	sign(sym::NOT_EQUAL, "\"7@:", "not-equal sign"),
	sign(sym::EQUALS, "\"7", "equals sign"),
	sign(sym::PROPORTION, "33", "proportion sign"),
	sign(sym::NOT_LESS, "@<@:", "negated less-than sign"),
	sign(sym::LESS, "@<", "less-than sign"),
	sign(sym::NOT_GREATER, "@>@:", "negated greater-than sign"),
	sign(sym::GREATER, "@>", "greater-than sign"),
	sign(sym::NOT_LESS_EQUAL, "_@<@:", "negated less-than-or-equal sign"),
	sign(sym::LESS_EQUAL, "_@<", "less-than-or-equal sign"),
	sign(sym::NOT_GREATER_EQUAL, "_@>@:", "negated greater-than-or-equal sign"),
	sign(sym::GREATER_EQUAL, "_@>", "greater-than-or-equal sign"),
	// GTM 10, symbol list. The negated signs have the "line through previous item" after them (GTM 12), as the not-equal sign does.
	sign(sym::UNION, ".6", "union sign"),
	sign(sym::INTERSECTION, ".8", "intersection sign"),
	sign(sym::NOT_ELEMENT, "^e@:", "negated membership sign"),
	sign(sym::ELEMENT, "^e", "membership sign"),
	sign(sym::NOT_CONTAINS, "@^e@:", "negated reverse membership sign"),
	sign(sym::CONTAINS, "@^e", "reverse membership sign"),
	sign(sym::NOT_SUBSET, "^<@:", "negated subset sign"),
	sign(sym::SUBSET, "^<", "subset sign"),
	sign(sym::NOT_SUPERSET, "^>@:", "negated superset sign"),
	sign(sym::SUPERSET, "^>", "superset sign"),
	sign(sym::NOT_SUBSET_EQUAL, "_^<@:", "negated subset-or-equal sign"),
	sign(sym::SUBSET_EQUAL, "_^<", "subset-or-equal sign"),
	sign(sym::NOT_SUPERSET_EQUAL, "_^>@:", "negated superset-or-equal sign"),
	sign(sym::SUPERSET_EQUAL, "_^>", "superset-or-equal sign"),
	// GTM 11, symbol list.
	sign(sym::SET_MINUS, "_*", "backslash"),
	sign(sym::FOR_ALL, "^a", "universal quantifier"),
	sign(sym::NOT_EXISTS, "^5@:", "negated existential quantifier"),
	sign(sym::EXISTS, "^5", "existential quantifier"),
	// GTM 10, symbol list.
	sign(sym::OR, "@6", "logical or sign"),
	sign(sym::AND, "@8", "logical and sign"),
	sign(sym::NOT, "@?", "logical not sign"),
	// Rules of Unified English Braille 3.1.
	sign(sym::AMPERSAND, "@&", "ampersand"),
	// GTM 3 (2018), symbol list.
	sign(sym::NOT_TILDE, "@9@:", "negated tilde"),
	sign(sym::TILDE, "@9", "tilde"),
	// GTM 11, symbol list.
	sign(sym::RING, "\"0", "hollow dot"),
	// GTM 13.1, symbol list. GTM 13.3, example: one arrow over another.
	sign(sym::RIGHT_OVER_LEFT_ARROW, "\\o]\\[", "right-pointing arrow over a left-pointing one"),
	sign(
		sym::HARPOONS_LEFT_OVER_RIGHT,
		"\\@r[]\\,ro",
		"left-pointing arrow with an upper barb over a right-pointing one with a lower barb",
	),
	// Put together in the same way.
	sign(sym::LEFT_OVER_RIGHT_ARROW, "\\[]\\o", "left-pointing arrow over a right-pointing one"),
	sign(sym::RIGHT_PAIRED_ARROWS, "\\o]\\o", "right-pointing arrow over another"),
	sign(sym::LEFT_PAIRED_ARROWS, "\\[]\\[", "left-pointing arrow over another"),
	// GTM 13.3: half barbs, at the head.
	sign(sym::RIGHT_HARPOON_UP, "\\@ro", "right-pointing arrow with an upper barb"),
	sign(sym::RIGHT_HARPOON_DOWN, "\\,ro", "right-pointing arrow with a lower barb"),
	sign(sym::LEFT_HARPOON_UP, "\\@r[", "left-pointing arrow with an upper barb"),
	sign(sym::LEFT_HARPOON_DOWN, "\\,r[", "left-pointing arrow with a lower barb"),
	// Negated as the signs of GTM 3 are.
	sign(sym::NOT_RIGHT_ARROW, "\\o@:", "negated right-pointing arrow"),
	sign(sym::NOT_LEFT_ARROW, "\\[@:", "negated left-pointing arrow"),
	sign(sym::NOT_TWO_WAY_ARROW, "\\wro@:", "negated two-way arrow"),
	sign(sym::NOT_RIGHT_DOUBLE_ARROW, "\\77o@:", "negated right-pointing double arrow"),
	sign(sym::NOT_LEFT_DOUBLE_ARROW, "\\77[@:", "negated left-pointing double arrow"),
	sign(sym::NOT_TWO_WAY_DOUBLE_ARROW, "\\w77ro@:", "negated two-way double arrow"),
	sign(sym::RIGHT_ARROW, "\\o", "right-pointing arrow"),
	sign(sym::LEFT_ARROW, "\\[", "left-pointing arrow"),
	sign(sym::UP_ARROW, "\\+", "up-pointing arrow"),
	sign(sym::DOWN_ARROW, "\\%", "down-pointing arrow"),
	// GTM 13.3, examples: a barb at the tail, a barb at the head, and the direction. The vertical one is put together in the same way.
	sign(sym::TWO_WAY_ARROW, "\\wro", "two-way arrow"),
	sign(sym::VERTICAL_ARROW, "\\wr+", "two-way vertical arrow"),
	sign(sym::MAPS_TO, "\\\\ro", "right-pointing arrow with a bar at its left end"),
	// The straight tip at the tail, at the right.
	sign(sym::MAPS_FROM, "\\\\r[", "left-pointing arrow with a bar at its right end"),
	// GTM 13.2, example: a double shaft of medium length. The other two are put together by the rules of 13.3, from the tail to the head.
	sign(sym::RIGHT_DOUBLE_ARROW, "\\77o", "right-pointing double arrow"),
	sign(sym::LEFT_DOUBLE_ARROW, "\\77[", "left-pointing double arrow"),
	sign(sym::TWO_WAY_DOUBLE_ARROW, "\\w77ro", "two-way double arrow"),
	// GTM 3 (2018), symbol list; the negated ones as above.
	sign(sym::NOT_IDENTICAL, "_=@:", "negated identity sign"),
	sign(sym::IDENTICAL, "_=", "identity sign"),
	sign(sym::NOT_APPROXIMATE, "^9@:", "negated double tilde"),
	sign(sym::APPROXIMATE, "^9", "double tilde"),
	sign(sym::NOT_CONGRUENT, "\"_9@:", "negated tilde over an equals sign"),
	sign(sym::CONGRUENT, "\"_9", "tilde over an equals sign"),
	sign(sym::NOT_ASYMPTOTIC, "_9@:", "negated tilde over a bar"),
	sign(sym::ASYMPTOTIC, "_9", "tilde over a bar"),
	sign(sym::PROPORTIONAL, "_\"7", "proportionality sign"),
	// RUEB Appendix 3.
	sign(sym::DOTS_EQUAL, ".\"7", "equals sign with a dot over and under it"),
	sign(sym::NOT_PARALLEL, "#l@:", "negated parallel sign"),
	sign(sym::PARALLEL, "#l", "parallel sign"),
	sign(sym::PERPENDICULAR, "#-", "perpendicular sign"),
	sign(sym::MUCH_LESS, ".@<", "much-less-than sign"),
	sign(sym::MUCH_GREATER, ".@>", "much-greater-than sign"),
	sign(sym::ASTERISK, "\"9", "asterisk"),
	// GTM 11, symbol list.
	sign(sym::THEREFORE, THEREFORE, "therefore sign"),
	sign(sym::BECAUSE, "@/", "since sign"),
	// GTM 13.1, symbol list.
	sign(sym::NORTH_EAST_ARROW, "\\s", "arrow pointing up and to the right"),
	sign(sym::SOUTH_EAST_ARROW, "\\<", "arrow pointing down and to the right"),
	sign(sym::NORTH_WEST_ARROW, "\\:", "arrow pointing up and to the left"),
	sign(sym::SOUTH_WEST_ARROW, "\\>", "arrow pointing down and to the left"),
	// Put together as the double arrows above are.
	sign(sym::UP_DOUBLE_ARROW, "\\77+", "up-pointing double arrow"),
	sign(sym::DOWN_DOUBLE_ARROW, "\\77%", "down-pointing double arrow"),
	sign(sym::VERTICAL_DOUBLE_ARROW, "\\w77r+", "two-way vertical double arrow"),
	// GTM 16, symbol list.
	sign(sym::HARPOONS, "^_7", "equilibrium arrow"),
];

/// Grouping devices: GTM 5.
pub(crate) static BRACKETS: &[Sign] = &[
	sign("(", "\"<", "opening parenthesis"),
	sign(")", "\">", "closing parenthesis"),
	sign("[", ".<", "opening bracket"),
	sign("]", ".>", "closing bracket"),
	sign("{", "_<", "opening brace"),
	sign("}", "_>", "closing brace"),
	sign(sym::OPEN_ANGLE, "@<", "opening angle bracket"),
	sign(sym::CLOSE_ANGLE, "@>", "closing angle bracket"),
];

/// The vertical bar, the same on both sides: GTM 5. GTM 11.4 has the same sign for every use of it.
pub(crate) static BAR: Sign = sign(sym::BAR, "_\\", "vertical bar");

/// The enlarged grouping sign that begins at `i`, if one does: a grouping sign with dot 6 before it (GTM 15.1). `open` is the one that is open there. The sign for two bars is twice that for one, and what follows a determinant straight away may be another.
pub(crate) fn enlarged_at(cell: impl Fn(usize) -> Option<Cell>, i: usize, open: Option<&Enlarged>) -> Option<Enlarged> {
	if cell(i) != Some(CAPITAL) {
		return None;
	}
	let at = |i: usize, sign: &Sign| {
		sign.braille
			.bytes()
			.enumerate()
			.all(|(k, c)| cell(i + k).is_some() && cell(i + k) == Cell::from_ascii(c.into()))
	};
	let sign = |cells, print, name, side| Some(Enlarged { cells, print, name, side, like_comma: false });
	if at(i + 1, &BAR) {
		let two = cell(i + 3) == Some(CAPITAL) && at(i + 4, &BAR) && open.is_none_or(|open| open.print != sym::BAR);
		return if two {
			sign(6, sym::DOUBLE_BAR, "double vertical bar", Side::Either)
		} else {
			sign(3, sym::BAR, BAR.name, Side::Either)
		};
	}
	let found = ENLARGED.iter().find(|sign| at(i + 1, sign))?;
	let side = if sym::is_open_delimiter(found.print) { Side::Left } else { Side::Right };
	sign(1 + found.braille.len(), found.print, found.name, side)
}

/// Those of [`BRACKETS`] that GTM 5 has enlarged signs for.
static ENLARGED: &[Sign] = BRACKETS.split_at(6).0;

/// The cells of the enlarged sign for a printed delimiter.
pub(crate) fn enlarged(print: &str) -> Option<(Vec<Cell>, &'static str)> {
	let bar = || cells(",_\\");
	match print {
		sym::BAR => Some((bar(), BAR.name)),
		sym::DOUBLE_BAR => Some(([bar(), bar()].concat(), "double vertical bar")),
		_ => sign_for(ENLARGED, print).map(|sign| ([vec![CAPITAL], cells(sign.braille)].concat(), sign.name)),
	}
}

/// The delimiter that is the other one of a pair with `print`, which opens one.
pub(crate) fn partner(print: &str) -> &str {
	ENLARGED.iter().position(|sign| sign.print == print).map_or(print, |at| ENLARGED[at + 1].print)
}

/// The vertical bar as a sign of comparison, which the spaces around it show: GTM 11.1 and 11.5.6.
pub(crate) static SUCH_THAT: Sign = sign(sym::SUCH_THAT, "_\\", "vertical bar meaning \"such that\"");

/// The null set: GTM 10, symbol list.
pub(crate) static EMPTY_SET: Sign = sign(sym::EMPTY_SET, "@j", "empty set");

/// Infinity: GTM 11, symbol list.
pub(crate) static INFINITY: Sign = sign(sym::INFINITY, "#=", "infinity");

/// The partial derivative sign: GTM 11, symbol list.
pub(crate) static PARTIAL: Sign = sign(sym::PARTIAL, "@d", "partial derivative sign");

/// Del: GTM 11, symbol list.
pub(crate) static NABLA: Sign = sign(sym::NABLA, "^d", "del");

/// The percent sign: GTM 2, symbol list.
pub(crate) static PERCENT: Sign = sign(sym::PERCENT, ".0", "percent sign");

/// The degree sign (RUEB 3.11; GTM 2, symbol list). In the tree it is a ring in a superscript, as TeX writes it.
pub(crate) static DEGREE: Sign = sign(sym::RING, "^j", "degree sign");

/// The currency signs (RUEB 3.10; GTM 2, symbol list).
pub(crate) static CURRENCY: [Sign; 7] = [
	sign(sym::CENT, "@c", "cent sign"),
	sign(sym::EURO, "@e", "euro sign"),
	sign(sym::FRANC, "@f", "franc sign"),
	sign(sym::POUND, "@l", "pound sign"),
	sign(sym::NAIRA, "@n", "naira sign"),
	sign(sym::DOLLAR, "@s", "dollar sign"),
	sign(sym::YEN, "@y", "yen sign"),
];

/// The angle sign: GTM 11, symbol list.
pub(crate) static ANGLE: Sign = sign(sym::ANGLE, "_[", "angle sign");

/// Shapes: GTM 14, the list at its head. What fills a shape changes the shape indicator and nothing else. A circle enclosing a letter or a numeral, put together as GTM 14.3.1 puts together `⊕`. Each comes before the circle alone, and the numerals of two digits before those of one, since the first that matches is read.
macro_rules! circled {
	($print:literal, $inside:literal) => {
		sign($print, concat!("$=[", $inside), "circle with a letter or a numeral in it")
	};
}

pub(crate) static SHAPES: &[Sign] = &[
	circled!("\u{24B6}", ",a"),
	circled!("\u{24B7}", ",b"),
	circled!("\u{24B8}", ",c"),
	circled!("\u{24B9}", ",d"),
	circled!("\u{24BA}", ",e"),
	circled!("\u{24BB}", ",f"),
	circled!("\u{24BC}", ",g"),
	circled!("\u{24BD}", ",h"),
	circled!("\u{24BE}", ",i"),
	circled!("\u{24BF}", ",j"),
	circled!("\u{24C0}", ",k"),
	circled!("\u{24C1}", ",l"),
	circled!("\u{24C2}", ",m"),
	circled!("\u{24C3}", ",n"),
	circled!("\u{24C4}", ",o"),
	circled!("\u{24C5}", ",p"),
	circled!("\u{24C6}", ",q"),
	circled!("\u{24C7}", ",r"),
	circled!("\u{24C8}", ",s"),
	circled!("\u{24C9}", ",t"),
	circled!("\u{24CA}", ",u"),
	circled!("\u{24CB}", ",v"),
	circled!("\u{24CC}", ",w"),
	circled!("\u{24CD}", ",x"),
	circled!("\u{24CE}", ",y"),
	circled!("\u{24CF}", ",z"),
	circled!("\u{24D0}", "a"),
	circled!("\u{24D1}", "b"),
	circled!("\u{24D2}", "c"),
	circled!("\u{24D3}", "d"),
	circled!("\u{24D4}", "e"),
	circled!("\u{24D5}", "f"),
	circled!("\u{24D6}", "g"),
	circled!("\u{24D7}", "h"),
	circled!("\u{24D8}", "i"),
	circled!("\u{24D9}", "j"),
	circled!("\u{24DA}", "k"),
	circled!("\u{24DB}", "l"),
	circled!("\u{24DC}", "m"),
	circled!("\u{24DD}", "n"),
	circled!("\u{24DE}", "o"),
	circled!("\u{24DF}", "p"),
	circled!("\u{24E0}", "q"),
	circled!("\u{24E1}", "r"),
	circled!("\u{24E2}", "s"),
	circled!("\u{24E3}", "t"),
	circled!("\u{24E4}", "u"),
	circled!("\u{24E5}", "v"),
	circled!("\u{24E6}", "w"),
	circled!("\u{24E7}", "x"),
	circled!("\u{24E8}", "y"),
	circled!("\u{24E9}", "z"),
	circled!("\u{2473}", "#bj"),
	circled!("\u{2472}", "#ai"),
	circled!("\u{2471}", "#ah"),
	circled!("\u{2470}", "#ag"),
	circled!("\u{246F}", "#af"),
	circled!("\u{246E}", "#ae"),
	circled!("\u{246D}", "#ad"),
	circled!("\u{246C}", "#ac"),
	circled!("\u{246B}", "#ab"),
	circled!("\u{246A}", "#aa"),
	circled!("\u{2469}", "#aj"),
	circled!("\u{2468}", "#i"),
	circled!("\u{2467}", "#h"),
	circled!("\u{2466}", "#g"),
	circled!("\u{2465}", "#f"),
	circled!("\u{2464}", "#e"),
	circled!("\u{2463}", "#d"),
	circled!("\u{2462}", "#c"),
	circled!("\u{2461}", "#b"),
	circled!("\u{2460}", "#a"),
	circled!("\u{24EA}", "#j"),
	sign(sym::TRIANGLE, "$#c", "triangle"),
	sign(sym::SQUARE, "$#d", "square"),
	sign(sym::PENTAGON, "$#e", "pentagon"),
	sign(sym::HEXAGON, "$#f", "hexagon"),
	sign(sym::CIRCLE, "$=", "circle"),
	sign(sym::PARALLELOGRAM, "$@#d", "parallelogram"),
	sign(sym::SOLID_TRIANGLE, "_$#c", "filled triangle"),
	sign(sym::SOLID_SQUARE, "_$#d", "filled square"),
	sign(sym::SOLID_CIRCLE, "_$=", "filled circle"),
];
/// Signs of operation in a circle. GTM 14.3.1 writes `⊕` as the circle, the indicator for what it encloses, and the plus sign; the others are put together in the same way, from the signs of GTM 3. Each takes the shape terminator as a shape does.
pub(crate) static CIRCLED: &[Sign] = &[
	sign(sym::CIRCLED_PLUS, "$=[\"6", "circle with a plus sign in it"),
	sign(sym::CIRCLED_MINUS, "$=[\"-", "circle with a minus sign in it"),
	sign(sym::CIRCLED_TIMES, "$=[\"8", "circle with a multiplication cross in it"),
	sign(sym::CIRCLED_DOT, "$=[\"4", "circle with a multiplication dot in it"),
];

/// The closed integral sign: GTM 11.1, symbol list, and 14.3.2.
pub(crate) static CONTOUR_INTEGRAL: Sign = sign(sym::CONTOUR_INTEGRAL, "@!", "closed integral sign");

/// The shape indicator, which is the contraction for "ed" too (GTM 14.1).
pub(crate) const SHAPE: Cell = Cell::ascii(b'$');
/// The shape terminator, written if anything but a space comes after a shape (GTM 14.1.2).
pub(crate) const SHAPE_TERMINATOR: Cell = Cell::ascii(b':');

/// What goes over the item before it: GTM 12, symbol list.
pub(crate) static MARKS_OVER: &[Sign] = &[
	sign(sym::MACRON, ":", "bar over the item before it"),
	sign(sym::RIGHT_ARROW, "^:", "arrow over the item before it"),
	sign(sym::ONE_DOT, "^4", "dot over the item before it"),
	sign(sym::TILDE, "_:", "tilde over the item before it"),
	sign(sym::HAT, "\":", "hat over the item before it"),
	sign(sym::ARC, "._:", "arc over the item before it"),
];
/// What goes under it: the same list, which has no arc there.
pub(crate) static MARKS_UNDER: &[Sign] = &[
	sign(sym::MACRON, ",:", "bar under the item before it"),
	sign(sym::RIGHT_ARROW, ",^:", "arrow under the item before it"),
	sign(sym::ONE_DOT, ",^4", "dot under the item before it"),
	sign(sym::TILDE, ",_:", "tilde under the item before it"),
	sign(sym::HAT, ",\":", "hat under the item before it"),
];
/// Dots that GTM 12.1 writes after the indicators of 7.9, in grouping indicators. It shows two, and three follow from that.
pub(crate) static DOTS: &[Sign] = &[sign(sym::TWO_DOTS, "44", "two dots"), sign(sym::THREE_DOTS, "444", "three dots")];

/// The contraction that the cells of a mark over an item are too: a strong groupsign (RUEB 10.4.1) or an initial-letter contraction (10.7). The marks under an item begin with dot 6 and have none (GTM 15.6, `p,:`).
pub(crate) fn mark_contraction(mark: &Sign) -> Option<&'static str> {
	match mark.braille {
		":" => Some("wh"),
		"^:" => Some("whose"),
		"\":" => Some("where"),
		_ => None,
	}
}

/// True if `braille`, the cells of a mark, is also a contraction.
pub(crate) fn is_contraction(braille: &[Cell]) -> bool {
	let marks = MARKS_OVER.iter().chain(MARKS_UNDER);
	marks.filter(|mark| mark_contraction(mark).is_some()).any(|mark| cells(mark.braille) == braille)
}

/// Function names as contracted braille spells them, for those it spells differently. GTM 9.3 (2014) writes `s9` for `sin`; the rest follow from the same rules, which use these groupsigns wherever their letters come (RUEB 10.4.1 for `ar`, `sh`, and `th`, 10.6.8 for `in`). They are only read: the 2025 revision of GTM 1.7 says that function names are not words, and they are written in full.
const _: () = Cell::check_pairs(CONTRACTED_NAMES);

// The names of functions are written as they are spelled, so they have to be ASCII braille too.
const _: () = {
	let mut i = 0;
	while i < sym::FUNCTION_NAMES.len() {
		Cell::checked(sym::FUNCTION_NAMES[i]);
		i += 1;
	}
};

pub(crate) static CONTRACTED_NAMES: &[(&str, &str)] = &[
	("arccos", ">ccos"),
	("arcsin", ">cs9"),
	("arctan", ">ctan"),
	("arg", ">g"),
	("cosh", "co%"),
	("coth", "co?"),
	("sinh", "s9h"),
	("sin", "s9"),
];

/// The shortforms (RUEB 10.9) that are written with letters alone, and so look like letters side by side.
const SHORTFORMS: &[&str] = &[
	"ab", "abv", "ac", "acr", "af", "afn", "afw", "ag", "al", "alm", "alr", "alt", "alw", "bl", "brl", "cd", "dcl",
	"dclg", "dcv", "dcvg", "ei", "fr", "gd", "grt", "hm", "hmf", "imm", "ll", "lr", "myf", "nec", "nei", "pd", "qk",
	"rcv", "rcvg", "rjc", "rjcg", "sd", "td", "tgr", "tm", "tn", "wd", "xf", "xs", "yr", "yrf", "yrvs",
];

/// Words that are one wordsign (RUEB 10.1 and 10.2) or a shortform (10.9), but for those with a groupsign below in them.
pub(crate) const WORDSIGNS: &[&str] = &[
	"but",
	"can",
	"do",
	"go",
	"have",
	"just",
	"like",
	"more",
	"not",
	"people",
	"quite",
	"so",
	"that",
	"us",
	"will",
	"it",
	"you",
	"as",
	"from",
	"about",
	"above",
	"again",
	"also",
	"almost",
	"always",
	"could",
	"deceive",
	"declare",
	"him",
	"immediate",
	"its",
	"itself",
	"paid",
	"receive",
	"rejoice",
	"said",
	"today",
	"tonight",
	"would",
	"very",
	"your",
	"yourself",
	"yourselves",
	"myself",
];
/// Lower wordsigns, which are not used next to other lower signs (RUEB 10.5).
pub(crate) const LOWER_WORDSIGNS: &[&str] = &["be", "were", "his", "in", "was"];
/// Letters that are contracted wherever they come, if the word's parts and its pronunciation allow it: RUEB 10.3, 10.4, 10.6.8, and 10.7, and the shortforms of 10.9.3.
pub(crate) const GROUPSIGNS: &[&str] = &[
	"and", "for", "of", "the", "with", "ch", "gh", "sh", "th", "wh", "ed", "er", "ou", "ow", "st", "ing", "ar", "en",
	"in", "upon", "word", "cannot", "had", "many", "spirit", "world", "day", "ever", "know", "lord", "name", "one",
	"question", "right", "some", "time", "work", "blind", "braille", "friend", "good", "great", "little", "quick",
];
/// Only between letters (RUEB 10.6.5).
pub(crate) const MIDDLE_GROUPSIGNS: &[&str] = &["ea", "bb", "cc", "ff", "gg"];
/// Only as the first syllable (RUEB 10.6.1).
pub(crate) const FIRST_GROUPSIGNS: &[&str] = &["be", "con", "dis"];
/// Only after a letter (RUEB 10.8).
pub(crate) const FINAL_GROUPSIGNS: &[&str] =
	&["ound", "ance", "sion", "less", "ount", "ence", "ong", "ful", "tion", "ness", "ment", "ity"];

/// How a run of letters standing alone would be misread without a grade 1 indicator.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Misreading {
	None,
	/// As a word, or a word that begins with a shortform: a grade 1 symbol indicator before it prevents that (RUEB 5.7.1, 10.9.7, 10.9.8).
	AtStart,
	/// As a word with a shortform further on: that takes a grade 1 word indicator (RUEB 10.9.9).
	Inside,
}

/// What `letters`, in lower case and standing alone, would be misread as. The longer words of RUEB's Appendix 1 are not looked for.
pub(crate) fn misreading(letters: &str) -> Misreading {
	if letters.len() == 1 {
		// Every letter but these is also a wordsign (RUEB 5.2.1, note).
		return if matches!(letters, "a" | "i" | "o") { Misreading::None } else { Misreading::AtStart };
	}
	// RUEB 10.9.5: a shortform with `s` added, but for three of them.
	let is_shortform = SHORTFORMS.contains(&letters)
		|| letters
			.strip_suffix('s')
			.is_some_and(|word| SHORTFORMS.contains(&word) && !matches!(word, "ab" | "alm" | "hm"));
	// RUEB 10.9.3 (c): these begin longer words unless a vowel or y follows.
	let begins = ["bl", "fr", "gd", "lr", "ll", "qk"]
		.iter()
		.any(|start| letters.strip_prefix(start).is_some_and(|rest| !rest.starts_with(['a', 'e', 'i', 'o', 'u', 'y'])));
	// RUEB 10.9.3 (a): and these two are used wherever they come.
	let anywhere = ["brl", "grt"].iter().filter_map(|word| letters.find(word)).min();
	match anywhere {
		_ if is_shortform || begins => Misreading::AtStart,
		Some(0) => Misreading::AtStart,
		Some(_) => Misreading::Inside,
		None => Misreading::None,
	}
}

/// The Greek letters whose cells are also a final groupsign after a letter (RUEB 10.8): `ound`, `ance`, `sion`, `less`, and `ount`.
pub(crate) fn is_final_groupsign(letter: Cell) -> bool {
	matches!(letter.to_ascii(), 'D' | 'E' | 'N' | 'S' | 'T')
}

/// The typeform symbol indicators (RUEB 9.2), in ASCII braille, with their names. UEB has its own for bold and script. RUEB 9.2.1 writes a Fraktur `ℜ` with the script one. Sans serif and double-struck type have none, and RUEB 9.5.1 calls for a transcriber-defined typeform: here the first is double-struck and the second sans serif.
const _: () = {
	let mut i = 0;
	while i < TYPEFORMS.len() {
		Cell::checked(TYPEFORMS[i].1);
		i += 1;
	}
};

pub(crate) const TYPEFORMS: [(Face, &str, &str); 5] = [
	(Face::Bold, "^2", "bold symbol indicator"),
	(Face::Script, "@2", "script symbol indicator"),
	(Face::Fraktur, "@2", "script symbol indicator"),
	(Face::DoubleStruck, "@#2", "first transcriber-defined typeform symbol indicator"),
	(Face::SansSerif, "^#2", "second transcriber-defined typeform symbol indicator"),
];

/// The typeform symbol indicator for `face`, and its name.
pub(crate) fn typeform(face: Face) -> (&'static str, &'static str) {
	TYPEFORMS.iter().find(|(f, _, _)| *f == face).map_or(("", ""), |&(_, braille, label)| (braille, label))
}

/// The typeform word indicator for `face` and its terminator (RUEB 9.3 and 9.4): the symbol indicator with its last cell dots 2 and dots 3.
pub(crate) fn typeform_word(face: Face) -> (Vec<Cell>, Vec<Cell>) {
	let prefix = typeform_prefix(face);
	(cells(&format!("{prefix}{TYPEFORM_WORD}")), cells(&format!("{prefix}{TYPEFORM_END}")))
}

/// What the typeform indicators for `face` begin with, in ASCII braille.
pub(crate) fn typeform_prefix(face: Face) -> &'static str {
	let (braille, _) = typeform(face);
	braille.strip_suffix('2').unwrap_or(braille)
}

/// The cell that ends a typeform word indicator, in ASCII braille.
pub(crate) const TYPEFORM_WORD: &str = Cell::checked("1");
/// The cell that ends a typeform terminator, in ASCII braille.
pub(crate) const TYPEFORM_END: &str = Cell::checked("'");

/// The cells of a string of ASCII braille from the tables above.
pub(crate) fn cells(braille: &str) -> Vec<Cell> {
	Cell::of_table(braille)
}

/// The cell for an ASCII digit, in numeric mode.
pub(crate) fn digit_cell(digit: u8) -> Cell {
	debug_assert!(digit.is_ascii_digit());
	Cell::ascii(if digit == b'0' { b'j' } else { digit - b'1' + b'a' })
}

/// The ASCII digit a cell stands for in numeric mode.
pub(crate) fn cell_digit(cell: Cell) -> Option<char> {
	match cell.to_ascii() {
		'J' => Some('0'),
		c @ 'A'..='I' => Some((c as u8 - b'A' + b'1') as char),
		_ => None,
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::{braille::ascii_to_unicode, symbols::is_function_name};

	#[test]
	fn tables_are_consistent() {
		let all: Vec<&Sign> = SIGNS.iter().chain(BRACKETS).chain([&BAR, &EMPTY_SET]).collect();
		for (i, a) in all.iter().enumerate() {
			assert_eq!(cells(a.braille).len(), a.braille.len(), "{}", a.name);
			// The negated signs are two symbols.
			let (root, prefixes) = cells(a.braille.strip_suffix("@:").unwrap_or(a.braille))
				.split_last()
				.map(|(root, prefixes)| (*root, prefixes.to_vec()))
				.unwrap();
			// The proportion sign is two colons.
			let symbol = a.print == sym::PROPORTION || (!is_prefix(root) && prefixes.iter().all(|&p| is_prefix(p)));
			assert!(symbol || cells(a.braille).first() == Some(&ARROW), "{}", a.name);
			for b in &all[i + 1..] {
				assert_ne!(a.print, b.print);
				// The angle brackets are the signs of less-than and greater-than, which the reader tells apart by the spaces.
				let angle = |s: &Sign| s.print == sym::OPEN_ANGLE || s.print == sym::CLOSE_ANGLE;
				if angle(b) && a.braille == b.braille {
					continue;
				}
				assert!(!b.braille.starts_with(a.braille), "{} hides {}", a.name, b.name);
			}
		}
		for mark in MARKS_OVER.iter().chain(MARKS_UNDER) {
			assert!(all.iter().all(|sign| !sign.braille.starts_with(mark.braille)), "{}", mark.name);
		}
		for (name, _) in CONTRACTED_NAMES {
			assert!(is_function_name(name), "{name}");
		}
	}

	#[test]
	fn digits() {
		for digit in b'0'..=b'9' {
			assert_eq!(cell_digit(digit_cell(digit)), Some(digit as char));
		}
		assert_eq!(digit_cell(b'0'), Cell::ascii(b'j'));
		assert_eq!(digit_cell(b'1'), Cell::ascii(b'a'));
		assert_eq!(cell_digit(Cell::ascii(b'k')), None);
	}

	/// The same signs in the Unicode braille of GTM 1.7 (2025).
	#[test]
	fn signs_agree_with_the_revised_section() {
		let unicode = |table: &'static [Sign], print: &str| ascii_to_unicode(sign_for(table, print).unwrap().braille);
		assert_eq!(unicode(SIGNS, "="), "⠐⠶");
		assert_eq!(unicode(SIGNS, "+"), "⠐⠖");
		assert_eq!(unicode(SIGNS, sym::MINUS), "⠐⠤");
		assert_eq!(unicode(SIGNS, sym::PLUS_MINUS), "⠸⠖");
		assert_eq!(unicode(SIGNS, "/"), "⠸⠌");
		assert_eq!(unicode(BRACKETS, "("), "⠐⠣");
		assert_eq!(unicode(BRACKETS, "}"), "⠸⠜");
	}

	#[test]
	fn letters_that_could_be_words() {
		for fine in ["a", "i", "o", "xy", "mx", "bh", "abc", "abs", "lla", "frey"] {
			assert_eq!(misreading(fine), Misreading::None, "{fine}");
		}
		for word in ["x", "e", "ab", "ac", "cd", "als", "brl", "blvd", "llc", "grtx"] {
			assert_eq!(misreading(word), Misreading::AtStart, "{word}");
		}
		assert_eq!(misreading("xbrl"), Misreading::Inside);
	}
}
