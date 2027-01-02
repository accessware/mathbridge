//! UnicodeMath.
//!
//! The linear format of the equation editor in Word and the other Office programs, specified by Murray Sargent in *UnicodeMath, A Nearly Plain-Text Encoding of Mathematics*, Unicode Technical Note 28, version 3.3. In it `(a+b)/2` is a fraction, `x^2` a superscript, `√(x+1)` a root, and `∑_(k=1)^n` a sum with its limits. Where the note leaves something open, this module goes by UnicodeMathML, the reference implementation that the note links to. `docs/coverage.md` lists what is supported.
//!
//! * This file: the options and the tables.
//! * `keywords`: what `\alpha` and its like stand for.
//! * `lexer`: cuts the text into letters, numerals, and other characters, with the keywords and the shorthands such as `<=` put in.
//! * `parser`: recursive descent, by the precedence the note gives.
//! * `render`: a tree walk.

mod keywords;
mod lexer;
mod parser;
mod render;

pub use super::options::UnicodeMathOptions;
use crate::{
	Options, Parsed, Rendered, symbols as sym,
	tree::{Node, NodeKind},
};

pub(crate) fn parse(input: &str, options: &Options) -> Parsed {
	parser::parse(input, options)
}

pub(crate) fn render(tree: &Node, options: &Options) -> Rendered {
	render::render(tree, options)
}

/// The character a keyword stands for, if it is one.
fn keyword(name: &str) -> Option<char> {
	keywords::KEYWORDS.binary_search_by(|(other, _)| (*other).cmp(name)).ok().map(|at| keywords::KEYWORDS[at].1)
}

/// A keyword that `name` is the beginning of, if there is one.
fn keyword_begun_by(name: &str) -> Option<&'static str> {
	let at = keywords::KEYWORDS.partition_point(|(other, _)| *other < name);
	keywords::KEYWORDS.get(at).map(|(other, _)| *other).filter(|other| other.starts_with(name))
}

/// `▒`, which puts what follows it under a sum or after a function name.
const NARYAND: char = '\u{2592}';
/// `⁡` FUNCTION APPLICATION, U+2061, which Word writes after a function name.
const FUNCTION_APPLY: char = '\u{2061}';
/// `⬚`, which Word shows for a part of a structure with nothing in it.
const PLACEHOLDER: char = '\u{2B1A}';

/// The marks that combine with the character before them and go over it, each with the sign the tree has for it. Those that go under it are [`UNDER_MARKS`].
const OVER_MARKS: &[(char, &str)] = &[
	('\u{0302}', sym::HAT),
	('\u{030C}', sym::CARON),
	('\u{0303}', sym::TILDE),
	('\u{0305}', sym::MACRON),
	('\u{0304}', sym::MACRON),
	('\u{0307}', sym::ONE_DOT),
	('\u{0308}', sym::TWO_DOTS),
	('\u{20DB}', sym::THREE_DOTS),
	('\u{030A}', sym::RING),
	('\u{20D7}', sym::RIGHT_ARROW),
	('\u{20D6}', sym::LEFT_ARROW),
	('\u{20E1}', sym::TWO_WAY_ARROW),
];

/// The combining marks that go under the character before them.
const UNDER_MARKS: &[(char, &str)] =
	&[('\u{0332}', sym::MACRON), ('\u{0331}', sym::MACRON), ('\u{0323}', sym::ONE_DOT)];

/// The sign over or under something that `c`, a combining mark, puts there, and whether it goes over.
fn combining(c: char) -> Option<(&'static str, bool)> {
	if let Some(&(_, sign)) = OVER_MARKS.iter().find(|(mark, _)| *mark == c) {
		return Some((sign, true));
	}
	if let Some(&(_, sign)) = UNDER_MARKS.iter().find(|(mark, _)| *mark == c) {
		return Some((sign, false));
	}
	None
}

/// True for a combining mark, which goes with the character before it.
fn is_combining(c: char) -> bool {
	matches!(c, '\u{0300}'..='\u{036F}' | '\u{20D0}'..='\u{20FF}')
}

/// The brackets over and under an expression, each with the sign the tree has for it and whether it goes over.
const BRACKETS_OVER_UNDER: &[(char, &str, bool)] = &[
	('\u{23DE}', sym::BRACE_OVER, true),
	('\u{23DF}', sym::BRACE_UNDER, false),
	('\u{23B4}', sym::BRACKET_OVER, true),
	('\u{23B5}', sym::BRACKET_UNDER, false),
	('\u{23DC}', sym::ARC, true),
	('\u{23DD}', sym::ARC_UP, false),
];

/// How the columns of a table are set.
#[derive(Clone, Copy, PartialEq)]
enum Columns {
	Centered,
	Left,
	/// At the right and at the left by turns, with no gap after every other one. One alone is centred.
	ByTurns,
}

/// The signs that begin a table, each with the delimiters that it prints and how it sets the columns. What is in the table follows in parentheses, with `&` between the cells and `@` between the rows.
const TABLES: &[(char, &str, &str, Columns)] = &[
	(MATRIX, "", "", Columns::Centered),
	('\u{24A8}', "(", ")", Columns::Centered),
	('\u{24E2}', "[", "]", Columns::Centered),
	('\u{24C8}', "{", "}", Columns::Centered),
	('\u{24B1}', sym::BAR, sym::BAR, Columns::Centered),
	('\u{24A9}', sym::DOUBLE_BAR, sym::DOUBLE_BAR, Columns::Centered),
	(EQUATION_ARRAY, "", "", Columns::ByTurns),
	(CASES, "{", "", Columns::Left),
];

const MATRIX: char = '\u{25A0}';
const EQUATION_ARRAY: char = '\u{2588}';
const CASES: char = '\u{24B8}';

/// What `c` prints around a table, and how it sets the columns, if it begins one.
fn table(c: char) -> Option<(&'static str, &'static str, Columns)> {
	TABLES.iter().find(|(other, ..)| *other == c).map(|&(_, open, close, columns)| (open, close, columns))
}

/// The structures that the tree has nothing for, each with what it is called in a message. Each takes what follows it in brackets.
const UNSUPPORTED: &[(char, &str)] = &[
	('\u{25AD}', "a box around an expression"),
	('\u{25A1}', "an abstract box"),
	('\u{27E1}', "a phantom"),
	('\u{2B04}', "a phantom"),
	('\u{21F3}', "a phantom"),
	('\u{2B0D}', "a phantom"),
	('\u{2B06}', "a smash"),
	('\u{2B07}', "a smash"),
	('\u{2B0C}', "a smash"),
	('\u{270E}', "a colour"),
	('\u{2601}', "a background colour"),
	('\u{2132}', "a change of size"),
	('#', "an equation number"),
];

/// True if scripts on `node` go under and over it: a sum and its like, a function name such as `lim`, and a brace over or under something, whose scripts are its labels. They are read so, and so are written `_` and `^`.
fn has_limits(node: &Node) -> bool {
	match &node.kind {
		NodeKind::Modified { under, over, open: None, .. } => over
			.as_deref()
			.or(under.as_deref())
			.and_then(crate::modified::only_sign)
			.is_some_and(|op| BRACKETS_OVER_UNDER.iter().any(|(_, sign, _)| *sign == op)),
		_ => crate::modified::has_limits(node, sym::takes_limits),
	}
}

/// What `c` begins that the tree has nothing for, if anything.
fn unsupported(c: char) -> Option<&'static str> {
	UNSUPPORTED.iter().find(|(other, _)| *other == c).map(|&(_, name)| name)
}

/// The letters that are also operands in UnicodeMath, the double-struck italic ones of differential calculus, each with the letter the tree has.
const DIFFERENTIALS: &[(char, char)] =
	&[('\u{2145}', 'D'), ('\u{2146}', 'd'), ('\u{2147}', 'e'), ('\u{2148}', 'i'), ('\u{2149}', 'j')];

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_keywords_are_sorted_for_a_binary_search() {
		assert!(keywords::KEYWORDS.windows(2).all(|pair| pair[0].0 < pair[1].0));
		assert_eq!(keyword("alpha"), Some('α'));
		assert_eq!(keyword("sum"), Some('∑'));
		assert_eq!(keyword("alph"), None);
		assert_eq!(keyword_begun_by("alph"), Some("alpha"));
	}
}
