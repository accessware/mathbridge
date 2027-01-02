//! Nemeth symbol tables.
//!
//! Everything here is data: which cells stand for which printed character. The parser reads the tables in one direction and the renderer in the other. Rules that depend on context (when an indicator is needed, where a space goes) are code, in `parser.rs` and `render.rs`.
//!
//! Braille is written in ASCII braille, the form the code book itself is typeset in, so that an entry can be compared with its source by eye. Each entry names the rule of *The Nemeth Braille Code for Mathematics and Science Notation 2022* (BANA) it was taken from. Nothing was entered from memory.

use crate::{
	braille::Cell,
	spatial::{Enlarged, Side},
	symbols::{self as sym, OperatorClass, operator_class},
};

/// Numeric indicator (Rule 2, Rule 3). Also the closing indicator of a simple fraction (Rule 13).
pub(crate) const NUMERIC: Cell = Cell::ascii(b'#');
/// Baseline indicator (Rule 14) and multipurpose indicator (Rule 24).
pub(crate) const DOT5: Cell = Cell::ascii(b'"');
/// Superscript level indicator (Rule 14).
pub(crate) const SUPERSCRIPT: Cell = Cell::ascii(b'^');
/// Subscript level indicator (Rule 14). Also the English-letter indicator (Rule 6.3).
pub(crate) const SUBSCRIPT: Cell = Cell::ascii(b';');
/// Capitalization indicator (Rule 5). Also the prefix that turns a fraction indicator into a complex-fraction indicator (Rule 13.6), the mathematical comma (Rule 8.6), and the comma inside a numeral (Rule 8.6.2, Example 8-50).
pub(crate) const DOT6: Cell = Cell::ascii(b',');
/// The factorial sign (Rule 23.9), unspaced from what it applies to.
pub(crate) const FACTORIAL: Cell = Cell::ascii(b'&');
/// Dot 3: the prime (Rule 23.16). Three of them are also the ellipsis (Rule 8.8), which is spaced where primes are not.
pub(crate) const DOT3: Cell = Cell::ascii(b'\'');
/// The period and the comma after a word or an abbreviation, where punctuation is literary (Rules 8.3.2 and 10.4).
pub(crate) const LITERARY_PERIOD: Cell = Cell::ascii(b'4');
pub(crate) const LITERARY_COMMA: Cell = Cell::ascii(b'1');
/// The contracted comma: a comma, and the space after it if there is one, between items in a superscript or subscript (Rule 14.7).
pub(crate) const CONTRACTED_COMMA: Cell = Cell::ascii(b'[');
/// Decimal point (Rule 3.2), Greek-letter indicator (Rule 6.2), and order-of-radical indicator (Rule 16.3).
pub(crate) const DOTS46: Cell = Cell::ascii(b'.');
/// Opening simple-fraction indicator (Rule 13).
pub(crate) const FRACTION_OPEN: Cell = Cell::ascii(b'?');
/// Horizontal fraction line (Rule 13).
pub(crate) const FRACTION_LINE: Cell = Cell::ascii(b'/');
/// Prefix of the mixed-number fraction indicators and of the slash (Rule 13).
pub(crate) const DOTS456: Cell = Cell::ascii(b'_');
/// Radical sign (Rule 16.1).
pub(crate) const RADICAL: Cell = Cell::ascii(b'>');
/// Index-of-radical indicator (Rule 16.2).
pub(crate) const RADICAL_INDEX: Cell = Cell::ascii(b'<');
/// The proportion sign (Rule 21), which is also the subscript indicator and a 2.
pub(crate) const PROPORTION: &str = Cell::checked(";2");
/// Directly-over indicator (Rule 15). Two of them are of the second order, and so on (15.3).
pub(crate) const OVER: Cell = RADICAL_INDEX;
/// Directly-under indicator (Rule 15).
pub(crate) const UNDER: Cell = Cell::ascii(b'%');
/// The horizontal bar as a modifier (Rule 15 list).
pub(crate) const HORIZONTAL_BAR: Cell = Cell::ascii(b':');
/// Termination indicator (Rules 15.2.1 and 16.1).
pub(crate) const TERMINATION: Cell = Cell::ascii(b']');

/// The typeform indicators for letters (Rule 7), and the German-letter indicator (Rule 6.2), which is the same cell as the boldface one and is itself the alphabetic indicator. After any of the others comes the English-letter or the Greek-letter indicator.
const _: () = Cell::check_pairs(&TYPEFORMS);

pub(crate) const TYPEFORMS: [(crate::faces::Face, &str); 5] = [
	(crate::faces::Face::DoubleStruck, ",_"),
	(crate::faces::Face::SansSerif, ",."),
	(crate::faces::Face::Script, "@"),
	(crate::faces::Face::Bold, "_"),
	(crate::faces::Face::Fraktur, "_"),
];

/// What the typeform indicator for `face` is called.
pub(crate) fn typeform_label(face: crate::faces::Face) -> &'static str {
	use crate::faces::Face;
	match face {
		Face::Bold => "boldface indicator",
		Face::DoubleStruck => "barred indicator",
		Face::Script => "script indicator",
		Face::SansSerif => "sans-serif indicator",
		Face::Fraktur => "German indicator",
	}
}

use crate::braille::sign;
pub(crate) use crate::braille::{Sign, sign_for};

/// Signs of operation: Rule 20, symbol list. They are unspaced (20.1.2).
pub(crate) static OPERATION_SIGNS: &[Sign] = &[
	sign(sym::PLUS, "+", "plus sign"),
	sign(sym::MINUS, "-", "minus sign"),
	// "Plus or Minus" and "Minus or Plus" (Rule 20 list; Examples 20-39, 20-40).
	sign(sym::PLUS_MINUS, "+-", "plus-or-minus sign"),
	sign(sym::MINUS_PLUS, "-+", "minus-or-plus sign"),
	// "Multiplication (times): Cross" and "Dot" (Rule 20 list; Examples 20-41, 20-42).
	sign(sym::TIMES, "@*", "multiplication cross"),
	sign(sym::DOT, "*", "multiplication dot"),
	// "Division: Divided By" (Rule 20 list; Example 20-10).
	sign(sym::DIVIDE, "./", "division sign"),
	// "Slash (per, over, divided by)" (Rule 20 list; Rule 13.3.2, Example 13-10).
	sign(sym::SLASH, "_/", "slash"),
	// "Union (cup)" and "Intersection (cap)" (Rule 20 list; Examples 20-31, 20-33).
	sign(sym::UNION, ".+", "union sign"),
	sign(sym::INTERSECTION, ".%", "intersection sign"),
	// "Backslash" (Rule 20 list; Example 20-8).
	sign(sym::SET_MINUS, "_*", "backslash"),
	// "Circle with Interior Dot", "Plus", and "Minus" (Rule 20 list; Examples 17-18 and 17-59), and "Circle with interior cross" (Rule 17 list): the circle, the sign inside it, and the termination indicator (Rule 17.5).
	sign(sym::CIRCLED_PLUS, "$c_$+]", "circle with interior plus sign"),
	sign(sym::CIRCLED_MINUS, "$c_$-]", "circle with interior minus sign"),
	sign(sym::CIRCLED_TIMES, "$c_$@*]", "circle with interior cross"),
	sign(sym::CIRCLED_DOT, "$c_$*]", "circle with interior dot"),
	// "Hollow Dot" (Rule 23 list, 23.10; Examples 23-13 and 15-66).
	sign(sym::RING, ".*", "hollow dot"),
	// "Logical Product (and, meet)" and "Logical Sum (join, or)" (Rule 20 list; Examples 20-34, 20-35).
	sign(sym::AND, "@%", "logical product sign"),
	sign(sym::OR, "@+", "logical sum sign"),
	// "Multiplication (times): Asterisk" (Rule 20 list).
	sign(sym::ASTERISK, "@#", "asterisk"),
	// "Ampersand (and, logical product)" (Rule 20 list, 20.3).
	sign(sym::AMPERSAND, "_&", "ampersand"),
];

/// Signs that come before what they apply to, with no space between.
pub(crate) static PREFIX_SIGNS: &[Sign] = &[
	// "Quantifiers" (Rule 23 list, 23.17; Examples 23-44, 23-46).
	sign(sym::FOR_ALL, "@&", "universal quantifier"),
	sign(sym::EXISTS, "@=", "existential quantifier"),
	sign(sym::NOT_EXISTS, "/@=", "negated existential quantifier"),
	// "Tilde: Simple" (Rule 20 list), which means "not" (20.9; Example 20-50). The same cells, spaced, are a sign of comparison.
	sign(sym::TILDE, "@:", "tilde meaning \"not\""),
];

/// Signs of comparison: Rule 21, symbol list. A space goes on each side (21.13).
pub(crate) static COMPARISON_SIGNS: &[Sign] = &[
	sign(sym::EQUALS, ".k", "equals sign"),
	// Negation: the cell `/` unspaced before the sign (21.1, Example 21-1).
	sign(sym::NOT_EQUAL, "/.k", "not-equal sign"),
	sign(sym::LESS, "\"k", "less-than sign"),
	sign(sym::GREATER, ".1", "greater-than sign"),
	// "Bar under less than (is less than or equal to)" and the same for greater than (Rule 21 list; Example 21-38).
	sign(sym::LESS_EQUAL, "\"k:", "less-than-or-equal sign"),
	sign(sym::GREATER_EQUAL, ".1:", "greater-than-or-equal sign"),
	// "Membership" and "Reverse Membership" (Rule 21 list; Examples 21-13, 21-33), and their negations (21.1, Example 21-3).
	sign(sym::ELEMENT, "@e", "membership sign"),
	sign(sym::NOT_ELEMENT, "/@e", "negated membership sign"),
	sign(sym::CONTAINS, "@5", "reverse membership sign"),
	sign(sym::NOT_CONTAINS, "/@5", "negated reverse membership sign"),
	// "Inclusion" and "Reverse Inclusion" (Rule 21 list; Example 21-30), with a bar under them (Rule 21 list), and negated (21.1).
	sign(sym::SUBSET, "_\"k", "inclusion sign"),
	sign(sym::NOT_SUBSET, "/_\"k", "negated inclusion sign"),
	sign(sym::SUPERSET, "_.1", "reverse inclusion sign"),
	sign(sym::NOT_SUPERSET, "/_.1", "negated reverse inclusion sign"),
	sign(sym::SUBSET_EQUAL, "_\"k:", "inclusion sign with a bar under it"),
	sign(sym::NOT_SUBSET_EQUAL, "/_\"k:", "negated inclusion sign with a bar under it"),
	sign(sym::SUPERSET_EQUAL, "_.1:", "reverse inclusion sign with a bar under it"),
	sign(sym::NOT_SUPERSET_EQUAL, "/_.1:", "negated reverse inclusion sign with a bar under it"),
	// "Ratio (is to)" and "Proportion (as)" (Rule 21 list; Examples 21-34, 21-35).
	sign(sym::RATIO, "\"1", "ratio sign"),
	sign(sym::PROPORTION, PROPORTION, "proportion sign"),
	// "Tilde: Simple" (Rule 21 list, 21.6; Example 21-16).
	sign(sym::TILDE, "@:", "tilde"),
	// Arrows (Rule 21 list, Rule 22). Right-pointing, contracted (22.1; Examples 21-8, 22-4), left-pointing (21-7, 22-6), and two-way (21-9, 22-7).
	sign(sym::RIGHT_ARROW, "$o", "right-pointing arrow"),
	sign(sym::LEFT_ARROW, "$[33", "left-pointing arrow"),
	sign(sym::TWO_WAY_ARROW, "$[33o", "two-way arrow"),
	// Examples 22-8, 22-9, 22-10.
	sign(sym::UP_ARROW, "$<33o", "up-pointing arrow"),
	sign(sym::DOWN_ARROW, "$%33o", "down-pointing arrow"),
	sign(sym::VERTICAL_ARROW, "$<[33o", "two-way vertical arrow"),
	// "An arrow with a double arrow shaft is sometimes called a spear" (22.5.2; Examples 22-19, 22-20, 22-21).
	sign(sym::RIGHT_DOUBLE_ARROW, "$77o", "right-pointing double arrow"),
	sign(sym::LEFT_DOUBLE_ARROW, "$[77", "left-pointing double arrow"),
	sign(sym::TWO_WAY_DOUBLE_ARROW, "$[77o", "two-way double arrow"),
	// "Straight left full" arrowhead (Rule 22 list), an ordinary single shaft, and a barbed right one, put together in the order of 22.3. The book has no example of this arrow.
	sign(sym::MAPS_TO, "$\\33o", "right-pointing arrow with a bar at its left end"),
	// "Identity" (Rule 21 list, 21.3; Examples 21-11, 21-12), and tildes over each other, over a bar, and over an equals sign (Rule 21 list, 21.9).
	sign(sym::IDENTICAL, "_l", "identity sign"),
	sign(sym::NOT_IDENTICAL, "/_l", "negated identity sign"),
	sign(sym::APPROXIMATE, "@:@:", "double tilde"),
	sign(sym::NOT_APPROXIMATE, "/@:@:", "negated double tilde"),
	sign(sym::CONGRUENT, "@:.k", "tilde over an equals sign"),
	sign(sym::NOT_CONGRUENT, "/@:.k", "negated tilde over an equals sign"),
	sign(sym::ASYMPTOTIC, "@::", "tilde over a bar"),
	sign(sym::NOT_ASYMPTOTIC, "/@::", "negated tilde over a bar"),
	sign(sym::NOT_TILDE, "/@:", "negated tilde"),
	// Signs compounded vertically, from top to bottom (Rule 21 list, 21.9).
	sign(sym::LESS_OVER_EQUAL, "\"k.k", "less-than sign over an equals sign"),
	sign(sym::GREATER_OVER_EQUAL, ".1.k", "greater-than sign over an equals sign"),
	sign(sym::LESS_TILDE, "\"k@:", "less-than sign over a tilde"),
	sign(sym::GREATER_TILDE, ".1@:", "greater-than sign over a tilde"),
	sign(sym::SUBSET_OVER_EQUAL, "_\"k.k", "inclusion sign over an equals sign"),
	sign(sym::SUPERSET_OVER_EQUAL, "_.1.k", "reverse inclusion sign over an equals sign"),
	// Modified signs of comparison (Rule 21 list, 21.8; Example 21-21).
	sign(sym::DOT_EQUAL, "\".k<*]", "equals sign with a dot over it"),
	sign(sym::DOTS_EQUAL, "\".k%*<*]", "equals sign with a dot over and under it"),
	sign(sym::RING_EQUAL, "\".k<.*]", "equals sign with a degree sign over it"),
	sign(sym::DELTA_EQUAL, "\".k<$t]", "equals sign with a triangle over it"),
	sign(sym::QUESTIONED_EQUAL, "\".k<_8]", "equals sign with a question mark over it"),
	// "Variation (varies as)" (Rule 21 list; Example 21-36).
	sign(sym::PROPORTIONAL, "_=", "variation sign"),
	// "Parallel To" and "Perpendicular To" (Rule 21 list; Examples 17-57, 17-58, and 21-4).
	sign(sym::PARALLEL, "$l", "parallel sign"),
	sign(sym::NOT_PARALLEL, "/$l", "negated parallel sign"),
	sign(sym::PERPENDICULAR, "$p", "perpendicular sign"),
	// Negations (21.1; Example 21-5).
	sign(sym::NOT_LESS, "/\"k", "negated less-than sign"),
	sign(sym::NOT_GREATER, "/.1", "negated greater-than sign"),
	sign(sym::NOT_LESS_EQUAL, "/\"k:", "negated less-than-or-equal sign"),
	sign(sym::NOT_GREATER_EQUAL, "/.1:", "negated greater-than-or-equal sign"),
	// "Nest of two with straight sides" (Rule 21 list, 21.12).
	sign(sym::MUCH_LESS, "\"k@\"k]", "nest of two less-than signs"),
	sign(sym::MUCH_GREATER, ".1@.1]", "nest of two greater-than signs"),
	// "Therefore" and "Since" are spaced as these signs are (Rule 23 list, 23.18; Examples 23-49, 23-50).
	sign(sym::THEREFORE, ",*", "therefore sign"),
	sign(sym::BECAUSE, "@/", "since sign"),
	// Vertical arrows with a double shaft, put together in the order of 22.3.
	sign(sym::UP_DOUBLE_ARROW, "$<77o", "up-pointing double arrow"),
	sign(sym::DOWN_DOUBLE_ARROW, "$%77o", "down-pointing double arrow"),
	sign(sym::VERTICAL_DOUBLE_ARROW, "$<[77o", "two-way vertical double arrow"),
	// Examples 22-11 to 22-14.
	sign(sym::NORTH_EAST_ARROW, "$^33o", "arrow pointing up and to the right"),
	sign(sym::NORTH_WEST_ARROW, "$^[33", "arrow pointing up and to the left"),
	sign(sym::SOUTH_EAST_ARROW, "$;33o", "arrow pointing down and to the right"),
	sign(sym::SOUTH_WEST_ARROW, "$;[33", "arrow pointing down and to the left"),
	// "Arrow Combinations" (Rule 21 list, 21.9; Example 21-22).
	sign(sym::RIGHT_OVER_LEFT_ARROW, "$33o$[33", "right-pointing arrow over a left-pointing one"),
	sign(
		sym::HARPOONS,
		"$33@o$,[33",
		"right-pointing arrow with an upper barb over a left-pointing one with a lower barb",
	),
	// Put together from the components of the Rule 22 list in the order of 22.3: arrowheads with one barb (22.7.2; Examples 22-40 to 22-43), and one arrow over another, from the top down (21.9).
	sign(sym::RIGHT_HARPOON_UP, "$33@o", "right-pointing arrow with an upper barb"),
	sign(sym::RIGHT_HARPOON_DOWN, "$33,o", "right-pointing arrow with a lower barb"),
	sign(sym::LEFT_HARPOON_UP, "$@[33", "left-pointing arrow with an upper barb"),
	sign(sym::LEFT_HARPOON_DOWN, "$,[33", "left-pointing arrow with a lower barb"),
	sign(
		sym::HARPOONS_LEFT_OVER_RIGHT,
		"$@[33$33,o",
		"left-pointing arrow with an upper barb over a right-pointing one with a lower barb",
	),
	sign(sym::LEFT_OVER_RIGHT_ARROW, "$[33$33o", "left-pointing arrow over a right-pointing one"),
	sign(sym::RIGHT_PAIRED_ARROWS, "$33o$33o", "right-pointing arrow over another"),
	sign(sym::LEFT_PAIRED_ARROWS, "$[33$[33", "left-pointing arrow over another"),
	// A barbed left arrowhead and a "straight right full" one.
	sign(sym::MAPS_FROM, "$[33\\", "left-pointing arrow with a bar at its right end"),
	// Negated arrows and quantifier (21.1).
	sign(sym::NOT_RIGHT_ARROW, "/$o", "negated right-pointing arrow"),
	sign(sym::NOT_LEFT_ARROW, "/$[33", "negated left-pointing arrow"),
	sign(sym::NOT_TWO_WAY_ARROW, "/$[33o", "negated two-way arrow"),
	sign(sym::NOT_RIGHT_DOUBLE_ARROW, "/$77o", "negated right-pointing double arrow"),
	sign(sym::NOT_LEFT_DOUBLE_ARROW, "/$[77", "negated left-pointing double arrow"),
	sign(sym::NOT_TWO_WAY_DOUBLE_ARROW, "/$[77o", "negated two-way double arrow"),
];

/// Marks of punctuation (Rule 8 list). Each is also a digit, which is why the punctuation indicator comes before one (8.1, 8.2).
pub(crate) static PUNCTUATION: &[Sign] = &[
	sign(sym::COLON, "3", "colon"),
	sign(sym::SEMICOLON, "2", "semicolon"),
	sign(sym::PERIOD, "4", "period"),
	sign(sym::QUESTION, "8", "question mark"),
];

/// Opening quotation marks (Rule 8 list; Examples 3-28, 8-20, and 8-27). The first has the cells of a question mark and of the digit 8.
pub(crate) static OPEN_QUOTES: &[Sign] = &[
	sign(sym::OPEN_QUOTE, "8", "opening quotation mark"),
	sign(sym::OPEN_SINGLE_QUOTE, ",8", "opening single quotation mark"),
];

/// Closing quotation marks (Rule 8 list; Examples 8-5 and 8-38). With the punctuation indicator the first has the cells of the empty set.
pub(crate) static CLOSE_QUOTES: &[Sign] = &[
	sign(sym::CLOSE_QUOTE, "0", "closing quotation mark"),
	sign(sym::CLOSE_SINGLE_QUOTE, ",0", "closing single quotation mark"),
];

/// The short dash (Rule 8 list, 8.7; Examples 8-26 and 8-37).
pub(crate) static DASH: Sign = sign(sym::DASH, "--", "dash");

/// The long dash (Rule 11.1.2), for a dash or an underscore where something is left out.
pub(crate) static LONG_DASH: Sign = sign(sym::BLANK, "----", "long dash");

/// The general omission symbol (Rule 11.1.1), for a question mark where something is left out.
pub(crate) static OMISSION: Sign = sign(sym::QUESTION, "=", "general omission symbol");

/// The right-pointing arrow in its uncontracted form, which is used where the arrow is modified or part of something larger (Rule 22.1; Example 22-5).
pub(crate) static UNCONTRACTED_RIGHT_ARROW: Sign = sign(sym::RIGHT_ARROW, "$33o", "right-pointing arrow");
/// The same, negated. Written with the contracted arrow, and read either way.
pub(crate) static UNCONTRACTED_NOT_RIGHT_ARROW: Sign =
	sign(sym::NOT_RIGHT_ARROW, "/$33o", "negated right-pointing arrow");

/// The bar in the symbol for "there exists uniquely", whether print has a bar there or an exclamation point (Rule 23.17, Examples 23-45 and 23-48). The tree has the exclamation point.
pub(crate) static EXACTLY_ONE: Sign = sign(sym::FACTORIAL, "\\", "vertical bar meaning \"exactly one\"");

/// Signs of grouping: Rule 19, symbol list (normal size).
pub(crate) static GROUPING_SIGNS: &[Sign] = &[
	sign("(", "(", "left parenthesis"),
	sign(")", ")", "right parenthesis"),
	sign("[", "@(", "left bracket"),
	sign("]", "@)", "right bracket"),
	sign("{", ".(", "left brace"),
	sign("}", ".)", "right brace"),
	// Rule 19 list and Example 19-11.
	sign(sym::OPEN_ANGLE, "..(", "left angle bracket"),
	sign(sym::CLOSE_ANGLE, "..)", "right angle bracket"),
	// "Half Brackets" (Rule 19 list and 19.5): the lower ones are the floor and the upper ones the ceiling.
	sign(sym::OPEN_FLOOR, "@;(", "lower left half bracket"),
	sign(sym::CLOSE_FLOOR, "@;)", "lower right half bracket"),
	sign(sym::OPEN_CEILING, "@^(", "upper left half bracket"),
	sign(sym::CLOSE_CEILING, "@^)", "upper right half bracket"),
];

/// The vertical bar (Rule 19 symbol list, Examples 19-26 and 24-19). It is kept out of [`GROUPING_SIGNS`] because the same cell is the left sign and the right one.
pub(crate) static BAR: Sign = sign(sym::BAR, "\\", "vertical bar");

/// The vertical bar as a sign of comparison (Rule 21 list, 21.7; Example 21-19). It is kept out of [`COMPARISON_SIGNS`] because only the spaces around it tell it from [`BAR`].
pub(crate) static SUCH_THAT: Sign = sign(sym::SUCH_THAT, "\\", "vertical bar meaning \"such that\"");

/// The empty set, as a zero with a stroke through it (Rule 23.7, Example 23-8).
pub(crate) static EMPTY_SET: Sign = sign(sym::EMPTY_SET, "_0", "empty set");

/// Infinity (Rule 23 list, 23.11; Examples 23-14 and 23-15).
pub(crate) static INFINITY: Sign = sign(sym::INFINITY, ",=", "infinity");

/// The round d of a partial derivative (Rule 23 list, 23.14; Example 23-30).
pub(crate) static PARTIAL: Sign = sign(sym::PARTIAL, "@d", "partial derivative sign");

/// Del (Rule 23 list, 23.5; Example 23-6). Example 17-54 has the same cells for an inverted triangle that stands for something omitted.
pub(crate) static NABLA: Sign = sign(sym::NABLA, ".$", "del");

/// The percent sign (Rule 23.15; Examples 23-31 and 23-32).
pub(crate) static PERCENT: Sign = sign(sym::PERCENT, "@0", "percent sign");

/// Monetary units (Rule 23 list, 23.13; Examples 23-23 to 23-29), which are UEB's signs. The euro sign is the same cells as the membership sign, which is spaced (Rule 21.13).
pub(crate) static CURRENCY: [Sign; 7] = [
	sign(sym::CENT, "@c", "cent sign"),
	sign(sym::EURO, "@e", "euro sign"),
	sign(sym::FRANC, "@f", "franc sign"),
	sign(sym::POUND, "@l", "pound sign"),
	sign(sym::NAIRA, "@n", "naira sign"),
	sign(sym::DOLLAR, "@s", "dollar sign"),
	sign(sym::YEN, "@y", "yen sign"),
];

/// Shapes (Rule 17 lists; Examples 17-1 to 17-5). Filled ones have the indicator of Rule 17.3 after the shape indicator. A circle with a letter or a numeral inside it (Rule 17.6.1; Example 17-17): the circle, the interior shape-modification indicator, the letter or the numeral with its numeric indicator, and the termination indicator.
macro_rules! circled {
	($print:literal, $inside:literal) => {
		sign($print, concat!("$c_$", $inside, "]"), "circle with a letter or a numeral inside it")
	};
}

pub(crate) static SHAPES: &[Sign] = &[
	sign(sym::ANGLE, "$[", "angle"),
	sign(sym::TRIANGLE, "$t", "triangle"),
	sign(sym::SQUARE, "$4", "square"),
	sign(sym::CIRCLE, "$c", "circle"),
	sign(sym::PENTAGON, "$5", "pentagon"),
	sign(sym::HEXAGON, "$6", "hexagon"),
	sign(sym::RECTANGLE, "$r", "rectangle"),
	sign(sym::PARALLELOGRAM, "$g", "parallelogram"),
	sign(sym::DIAMOND, "$d", "diamond"),
	sign(sym::STAR, "$s", "star"),
	sign(sym::SOLID_TRIANGLE, "$_t", "filled triangle"),
	sign(sym::SOLID_SQUARE, "$_4", "filled square"),
	sign(sym::SOLID_CIRCLE, "$_c", "filled circle"),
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
	circled!("\u{2473}", "#20"),
	circled!("\u{2472}", "#19"),
	circled!("\u{2471}", "#18"),
	circled!("\u{2470}", "#17"),
	circled!("\u{246F}", "#16"),
	circled!("\u{246E}", "#15"),
	circled!("\u{246D}", "#14"),
	circled!("\u{246C}", "#13"),
	circled!("\u{246B}", "#12"),
	circled!("\u{246A}", "#11"),
	circled!("\u{2469}", "#10"),
	circled!("\u{2468}", "#9"),
	circled!("\u{2467}", "#8"),
	circled!("\u{2466}", "#7"),
	circled!("\u{2465}", "#6"),
	circled!("\u{2464}", "#5"),
	circled!("\u{2463}", "#4"),
	circled!("\u{2462}", "#3"),
	circled!("\u{2461}", "#2"),
	circled!("\u{2460}", "#1"),
	circled!("\u{24EA}", "#0"),
];

/// The integral signs (Rule 23 list, 23.12; Examples 23-16, 23-21, and 23-22).
pub(crate) static INTEGRALS: &[Sign] = &[
	sign(sym::INTEGRAL, "!", "integral sign"),
	sign(sym::DOUBLE_INTEGRAL, "!!", "double integral sign"),
	sign(sym::TRIPLE_INTEGRAL, "!!!", "triple integral sign"),
	// "Integral with Superposed Circle" (Rule 23 list).
	sign(sym::CONTOUR_INTEGRAL, "!@$c]", "integral sign with superposed circle"),
];

/// The signs that stand alone directly over or under something: the list at the head of Rule 15, and the left and right grouping signs that 19.2 has for a brace or a bracket lying on its side. The horizontal bar is [`HORIZONTAL_BAR`], since it may be repeated (15.5).
pub(crate) static MODIFIERS: &[Sign] = &[
	// Examples 15-70 and 15-72.
	sign(sym::HAT, "_<", "caret"),
	sign(sym::CARON, "_%", "inverted caret"),
	// Examples 15-45, 15-75, 15-79, 15-80, 15-81, and 15-82.
	sign(sym::TILDE, "@:", "tilde"),
	sign(sym::ONE_DOT, "*", "dot"),
	sign(sym::TWO_DOTS, "**", "two dots"),
	sign(sym::THREE_DOTS, "***", "three dots"),
	sign(sym::RING, ".*", "hollow dot"),
	// Examples 15-53 to 15-56.
	sign(sym::ARC, "$a", "arc, concave downward"),
	sign(sym::ARC_UP, "$'", "arc, concave upward"),
	// Examples 15-57, 15-58, and 15-59.
	sign(sym::RIGHT_ARROW, "$o", "right-pointing arrow"),
	sign(sym::LEFT_ARROW, "$[33", "left-pointing arrow"),
	sign(sym::TWO_WAY_ARROW, "$[33o", "two-way arrow"),
	// Examples 15-83 and 15-84.
	sign(sym::QUESTION, "_8", "question mark"),
	// Examples 19-17 to 19-20.
	sign(sym::BRACE_OVER, ".(", "horizontal brace"),
	sign(sym::BRACE_UNDER, ".)", "horizontal brace"),
	sign(sym::BRACKET_OVER, "@(", "horizontal bracket"),
	sign(sym::BRACKET_UNDER, "@)", "horizontal bracket"),
];

/// The grouping sign, or vertical bar, for a printed delimiter.
pub(crate) fn delimiter_for(print: &str) -> Option<&'static Sign> {
	if print == sym::BAR { Some(&BAR) } else { sign_for(GROUPING_SIGNS, print) }
}

/// The enlarged grouping sign that begins at `i`, if one does (Rule 19.6): a grouping sign with dot 6 before its last cell. `open` is the one that is open there. The sign for two bars is twice that for one, and what follows a determinant straight away may be another.
pub(crate) fn enlarged_at(cell: impl Fn(usize) -> Option<Cell>, i: usize, open: Option<&Enlarged>) -> Option<Enlarged> {
	let first = cell(i)?;
	if first != DOT6 && first != DOTS46 && first != Cell::ascii(b'@') {
		return None;
	}
	let bar = Cell::ascii(b'\\');
	let bar_at = |i: usize| cell(i) == Some(DOT6) && cell(i + 1) == Some(bar);
	if bar_at(i) {
		let two = bar_at(i + 2) && open.is_none_or(|open| open.print != sym::BAR);
		let (print, name) = if two { (sym::DOUBLE_BAR, "double vertical bar") } else { (sym::BAR, BAR.name) };
		return Some(Enlarged { cells: if two { 4 } else { 2 }, print, name, side: Side::Either, like_comma: true });
	}
	// The longest of them begins with the same cells as no other.
	GROUPING_SIGNS.iter().find_map(|sign| {
		let cells = sign.braille.len();
		let (before, last) = sign.braille.split_at(cells - 1);
		let spelled = before.bytes().chain(*b",").chain(last.bytes()).enumerate();
		let fits = spelled.into_iter().all(|(k, c)| cell(i + k) == Cell::from_ascii(char::from(c)));
		let side = if operator_class(sign.print) == OperatorClass::Open { Side::Left } else { Side::Right };
		fits.then_some(Enlarged { cells: cells + 1, print: sign.print, name: sign.name, side, like_comma: cells == 1 })
	})
}

/// The cells of the enlarged sign for a printed delimiter.
pub(crate) fn enlarged(print: &str) -> Option<(Vec<Cell>, &'static str)> {
	if print == sym::DOUBLE_BAR {
		return Some((Cell::of_table(",\\,\\"), "double vertical bar"));
	}
	let sign = delimiter_for(print)?;
	let mut cells = Cell::of_table(sign.braille);
	cells.insert(cells.len() - 1, DOT6);
	Some((cells, sign.name))
}

/// The delimiter that is the other one of a pair with `print`, which opens one.
pub(crate) fn partner(print: &str) -> &str {
	GROUPING_SIGNS.iter().position(|sign| sign.print == print).map_or(print, |at| GROUPING_SIGNS[at + 1].print)
}

/// The cell for an ASCII digit.
pub(crate) fn digit_cell(digit: u8) -> Cell {
	debug_assert!(digit.is_ascii_digit());
	Cell::ascii(digit)
}

/// The ASCII digit a cell stands for, if it is a digit cell. Rule 3: the digits use the lower part of the cell.
pub(crate) fn cell_digit(cell: Cell) -> Option<char> {
	let c = cell.to_ascii();
	c.is_ascii_digit().then_some(c)
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::braille::ascii_to_unicode;

	#[test]
	fn tables_have_no_duplicates() {
		for table in [OPERATION_SIGNS, PREFIX_SIGNS, COMPARISON_SIGNS, GROUPING_SIGNS, INTEGRALS, MODIFIERS] {
			for (i, a) in table.iter().enumerate() {
				for b in &table[i + 1..] {
					assert_ne!(a.print, b.print);
					assert_ne!(a.braille, b.braille);
				}
			}
		}
	}

	/// The same signs as MathCAT's Nemeth tests write them (an independent transcription of the 1972 code book), as a check on the ASCII braille entered above.
	#[test]
	fn signs_agree_with_mathcat_transcriptions() {
		let unicode = |table: &'static [Sign], print: &str| ascii_to_unicode(sign_for(table, print).unwrap().braille);
		// tests/braille/Nemeth/rules.rs: `num_indicator_9_a_4` (y = 2 sin x).
		assert_eq!(unicode(COMPARISON_SIGNS, "="), "⠨⠅");
		// `num_indicator_9_a_14` (-1) and `non_list_10_4` (parentheses).
		assert_eq!(unicode(OPERATION_SIGNS, sym::MINUS), "⠤");
		assert_eq!(unicode(GROUPING_SIGNS, "("), "⠷");
		assert_eq!(unicode(GROUPING_SIGNS, ")"), "⠾");
	}

	#[test]
	fn digits() {
		assert_eq!(cell_digit(Cell::ascii(b'7')), Some('7'));
		assert_eq!(cell_digit(Cell::ascii(b'g')), None);
	}
}
