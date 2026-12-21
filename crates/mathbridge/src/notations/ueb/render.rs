//! Tree to UEB.
//!
//! Rendering happens in two steps.
//!
//! 1. [`Linearizer`] flattens the tree into [`Token`]s, one per sign, and decides everything that depends on structure: which fractions are simple numeric ones, where braille grouping indicators go, and where there are spaces.
//! 2. [`emit()`] writes the tokens out and adds the capitals indicators and the grade 1 indicators. GTM 1.7.3 chooses the latter by counting: how many symbols need one in each symbols-sequence (what stands between two spaces), and in how many symbols-sequences any does.
//!
//! What was written is then read back. If it would be read as something else, or the reader would have to guess, the output says so. Foreseeing such cases one by one would miss some. This finds what this library's own reader would stumble on, except where something was left out, which is reported by itself, or where the braille nests too deeply to be read.

use emit::emit;
use linearize::Linearizer;
mod emit;
mod linearize;
mod modifiers;
mod words;

use super::{
	contractions::{self, Place},
	symbols::{self as ueb, BRACKETS, Misreading, PUNCTUATION, SIGNS, Sign, cells, misreading, sign_for},
};
use crate::{
	Notation, Options, Rendered, Unclosed,
	bars::{ends_operand, such_that_is_due},
	braille::{BrailleEncoding, Cell},
	diag::DiagnosticCode,
	double_bars,
	faces::{self, Face},
	left::is_left_script,
	letters,
	map::Part,
	modified::{self, is_modified_numeral},
	notations::read_back::{Notices, read_back},
	sink::Writer,
	symbols::{
		self as sym, OperatorClass, is_degree, is_function_name, is_grouped_number, is_numeral_start, is_primes,
		leading_primes, operator_class, prime_count, single_char,
	},
	tree::{Node, NodeId, NodeIds, NodeKind, Slot},
	words::{ends_in_text, is_joined},
};

pub(super) fn render(tree: &Node, options: &Options) -> Rendered {
	let split = double_bars::split(tree);
	let mut lin = Linearizer {
		input: options.ueb.input,
		tokens: Vec::new(),
		problems: Vec::new(),
		incomplete: false,
		baseline: true,
		tail: options.ueb.unclosed == Unclosed::AsTyped,
		after_operand: false,
		after_number: false,
		digits_follow: false,
		joined: false,
		after_word: None,
		after_unit: false,
		// Splitting double bars makes the tree taller.
		max_height: options.limits.max_tree_height() + (split.depth() - tree.depth()),
		unclosed: options.ueb.unclosed,
		two_dashes: has(tree, sym::DASH) && has(tree, sym::EM_DASH),
	};
	lin.node(&split, 1);
	let Linearizer { tokens, problems, incomplete, .. } = lin;
	let mut writer = Writer::new();
	emit(tokens, tree.id, options, &mut writer);
	// What was closed for the sake of the display is not the tree that was given, so there is nothing to compare. What could not be written is reported, and is left out of the comparison.
	let comparable = !incomplete || options.ueb.unclosed == Unclosed::AsTyped;
	for (code, node, message) in problems {
		writer.diag(code, node, message);
	}
	let mut rendered = writer.finish(Notation::Ueb);
	if comparable {
		read_back(tree, &mut rendered, options, Notices::Report, super::parser::parse);
	}
	rendered
}

fn has(tree: &Node, sign: &str) -> bool {
	let mut found = false;
	tree.walk(&mut |node| found |= matches!(&node.kind, NodeKind::Operator(op) if op == sign));
	found
}

/// What a token is, as far as its neighbours care.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
	/// A letter: its cell, and which alphabet and case it is in.
	Letter {
		greek: bool,
		capital: bool,
	},
	Function(&'static str),
	/// A piece of a contracted word: its letters. Where grade 1 mode is in effect it is written as those letters.
	Contracted(&'static str),
	/// A sign that stands for a thing, as the empty set does, or one that comes before what it applies to, as a quantifier does.
	Symbol,
	NumericIndicator,
	/// The typeform word indicator before a numeral of more than one symbol in a typeface (GTM 2.7).
	TypeformWord,
	/// The typeform terminator after such a numeral, which is written only if something follows it in its symbols-sequence.
	TypeformEnd,
	/// A digit, or a point, comma, or fraction line in a numeral.
	Digit,
	/// A sign of operation.
	Operation,
	Comparison,
	Comma,
	/// Another mark of punctuation, or a ratio sign.
	Punctuation,
	OpenQuote,
	CloseQuote,
	Dash,
	/// A shape, which has a terminator if something follows it.
	Shape,
	Factorial,
	Percent,
	/// The degree sign, written after what it is on.
	Degree,
	Ellipsis,
	/// A hyphen in a word.
	Hyphen,
	Prime,
	/// A round, square, or curly bracket.
	OpenBracket,
	CloseBracket,
	/// An angle bracket, which is not in the lists of RUEB 2.6.2 and 2.6.3: a letter next to one does not stand alone.
	OpenAngle,
	CloseAngle,
	OpenBar,
	CloseBar,
	/// A fraction, radical, or grouping indicator. Each is also a contraction.
	Open,
	Close,
	FractionLine,
	/// A level indicator, also a contraction.
	Level,
	/// The indicator for what is directly over or under an item.
	Place,
	/// A bar, a dot, or the like, over or under the item before it.
	Mark,
	/// One, two, or three integral signs.
	Integral,
	Space,
	/// Nothing: the end of a script that is one item, so that the letter after it is not taken to be next to the letter in it.
	ItemEnd,
	/// Nothing, or a pair of grouping indicators if something follows: a script with nothing in it.
	EmptyItem,
	/// Cells kept from braille that was not understood.
	Unknown,
}

impl Kind {
	/// True if a space just after this token would serve no purpose.
	fn opens(self) -> bool {
		matches!(
			self,
			Kind::OpenBracket
				| Kind::OpenAngle
				| Kind::OpenQuote
				| Kind::OpenBar
				| Kind::Open
				| Kind::FractionLine
				| Kind::Level
				| Kind::Place
		)
	}

	/// True if a space just before this token would serve no purpose.
	fn closes(self) -> bool {
		matches!(
			self,
			Kind::CloseBracket
				| Kind::CloseAngle
				| Kind::CloseQuote
				| Kind::CloseBar
				| Kind::Close
				| Kind::FractionLine
		)
	}

	/// True if a word after this token has a space before it.
	fn is_operand(self) -> bool {
		!(self.opens()
			|| matches!(
				self,
				Kind::Operation
					| Kind::Comparison
					| Kind::Comma
					| Kind::Punctuation
					| Kind::Dash
					| Kind::Hyphen
					| Kind::Space
			))
	}

	fn is_latin_letter(self) -> bool {
		matches!(self, Kind::Letter { greek: false, .. })
	}
}

struct Token {
	kind: Kind,
	cells: Vec<Cell>,
	node: NodeId,
	part: Part,
	label: &'static str,
	/// The typeface of a letter, whose indicator goes before everything else that is written for it.
	face: Option<Face>,
}
