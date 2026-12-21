//! Tree to Nemeth.
//!
//! Rendering happens in two steps.
//!
//! 1. [`Linearizer`] flattens the tree into [`Token`]s: one per sign, each tagged with the level (baseline, superscript, subscript of a superscript, ...) at which it is written. This step decides everything that depends on structure: which fraction indicators a fraction takes, how many order-of-radical indicators a radical needs, whether a subscript may be written without its indicator, which groups are enclosed lists, and where the space after a function name belongs.
//! 2. [`emit()`] writes the tokens out and adds what depends on neighbours: level indicators where the level changes, the numeric indicator, the multipurpose indicator, the English-letter indicator, and the spaces around comparison signs, after commas, and after function names.
//!
//! Rule numbers refer to the Nemeth Code 2022; see `docs/coverage.md`.

use std::collections::HashMap;

use emit::emit;
use linearize::Linearizer;
use spacing::{function_lookalikes, letters_like_word, numerals_like_greater, tildes_like_compounds};

use super::{
	Step,
	symbols::{
		self as nem, COMPARISON_SIGNS, GROUPING_SIGNS, OPERATION_SIGNS, PREFIX_SIGNS, PUNCTUATION, Sign, delimiter_for,
		sign_for,
	},
};
use crate::{
	Notation, Options, Rendered, Unclosed,
	bars::{Place, ends_operand, is_bar_group},
	braille::{BrailleEncoding, Cell},
	diag::{Diagnostic, DiagnosticCode, quote},
	double_bars,
	faces::{self, Face},
	letters,
	map::Part,
	modified::{bars, compounds, core_sign, is_accent, is_modified_numeral, layers, only_sign},
	notations::read_back::{Notices, read_back},
	sink::Writer,
	symbols::{
		self as sym, OperatorClass, is_function_name, is_grouped_number, is_primes, leading_primes, operator_class,
		prime_count, single_char,
	},
	tree::{Node, NodeId, NodeKind, Slot},
	words::{
		is_abbreviation, is_function_word, is_joined, is_text, is_text_sign, is_unit_of_numeral, not_written,
		numeral_length,
	},
};
mod emit;
mod linearize;
mod spacing;

/// A level, as an index into [`Levels`]. Equal levels have equal ids.
type LevelId = usize;

const BASELINE: LevelId = 0;

/// Every level the expression uses. Entry 0 is the baseline; every other entry records its parent level and the last step taken to reach it.
struct Levels {
	nodes: Vec<(LevelId, Step)>,
	children: HashMap<(LevelId, Step), LevelId>,
}

impl Levels {
	fn new() -> Self {
		// The baseline's own entry is never read.
		Levels { nodes: vec![(BASELINE, Step::Sup)], children: HashMap::new() }
	}

	fn child(&mut self, parent: LevelId, step: Step) -> LevelId {
		if let Some(&id) = self.children.get(&(parent, step)) {
			return id;
		}
		let id = self.nodes.len();
		self.nodes.push((parent, step));
		self.children.insert((parent, step), id);
		id
	}

	fn parent(&self, level: LevelId) -> LevelId {
		self.nodes[level].0
	}

	/// The indicator that states `level`. Indicators are absolute: each one spells out the whole path from the baseline (Rule 14.4).
	fn indicator(&self, level: LevelId) -> Vec<Cell> {
		if level == BASELINE {
			return vec![nem::DOT5];
		}
		let mut cells = Vec::new();
		let mut at = level;
		while at != BASELINE {
			let (parent, step) = self.nodes[at];
			cells.push(match step {
				Step::Sup => nem::SUPERSCRIPT,
				Step::Sub => nem::SUBSCRIPT,
			});
			at = parent;
		}
		cells.reverse();
		cells
	}
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
	Number,
	/// The typeform indicator and the numeric indicator before a numeral in a typeface (Rule 7.2). The numeral is the next token.
	Typeform,
	/// A numeric subscript written without the subscript indicator (Rule 14.6). It does not change the level in effect.
	NumericSubscript,
	Letter {
		english: bool,
		/// The letter is an item of an enclosed list, or part of one.
		list_item: bool,
	},
	/// A function name such as `sin` (Rule 18).
	Function,
	/// A sign that stands for a thing, as the empty set does (Rule 23.7).
	Symbol,
	/// An angle sign or a shape (Rule 17). `after_operand` is true if something that ends an operand comes straight before it.
	Shape {
		after_operand: bool,
	},
	/// One word or abbreviation (Rules 4.6.8 and 10). `letter` is true for an abbreviation of one letter, which takes the English-letter indicator (Rule 10.3).
	Word {
		letter: bool,
	},
	/// Not a sign: the place before a word, where its space goes if what comes before it calls for one (Rules 10.6 and 20.1).
	BeforeWord {
		abbreviation: bool,
	},
	/// Not a sign: the place after a word and its scripts, likewise. The token's level is the level of the word.
	AfterWord {
		abbreviation: bool,
		/// The word is a function name that is not abbreviated, such as `sine`, and what comes next is its argument.
		function: bool,
	},
	/// Not a sign: the place after a function name or a shape and its scripts, where its space goes if anything follows that calls for one (Rules 17.10.1 and 18.4.1). The token's level is the level of the function name.
	FunctionSpace,
	/// A comma between items. On the baseline it is dot 6 and a space; in a superscript or subscript it is the contracted comma (Rule 14.7). `list` is true for a comma that separates the items of an enclosed list (Rule 3.5).
	Comma {
		list: bool,
	},
	/// `:`, `;`, `.`, or `?` (Rule 8).
	Punctuation,
	/// An opening quotation mark.
	OpenQuote,
	/// A closing one.
	CloseQuote,
	/// The short dash (Rule 8.7).
	Dash,
	/// An indicator that ends a part of a fraction or of a radical: the fraction line, the closing fraction indicator, the radical sign after an index, and the termination indicator.
	CloseIndicator,
	/// The factorial sign (Rule 23.9), or the percent sign (Rule 23.15).
	Factorial,
	/// Primes (Rule 23.16), unspaced from what they mark.
	Prime,
	/// The ellipsis (Rule 8.8). Spaces around it are added when it is written. `in_function_script` is true if it is in the scripts of a function name, where a space after it reads as the name's own.
	Ellipsis {
		in_function_script: bool,
	},
	/// `+ − ± ∓`
	Sign,
	/// `× ⋅ ÷ / ∪ ∩ ∖ ∧ ∨ |`
	Operation,
	/// `∀ ∃`, and the `!` of `∃!` (Rule 23.17).
	Quantifier,
	/// A tilde that means "not" (Rule 20.9).
	Not,
	Comparison,
	OpenGroup,
	CloseGroup,
	/// A fraction or radical indicator.
	Indicator,
	/// The multipurpose indicator that begins an expression with something over or under it (Rule 15.2.1). `comparison` is true if the whole is a sign of comparison (Rule 21.8).
	Modifies {
		comparison: bool,
	},
	/// The termination indicator of a modified sign of comparison.
	EndComparison,
	/// The bar over or under a single digit or letter (Rules 15.2.2 and 15.2.3).
	Bar,
	/// Braille the parser did not understand, written back as it was.
	Raw,
	/// Not a sign: a script begins here, at this token's level.
	Enter(Slot),
	/// Not a sign: the level must be stated here even if it is already in effect (Rule 14.11.2).
	Restate,
}

impl Kind {
	/// True for a token that is not a sign, but a place where something may have to be written.
	fn is_place(self) -> bool {
		matches!(
			self,
			Kind::Enter(_) | Kind::Restate | Kind::FunctionSpace | Kind::BeforeWord { .. } | Kind::AfterWord { .. }
		)
	}

	/// True for what begins a sign of comparison.
	fn compares(self) -> bool {
		matches!(self, Kind::Comparison | Kind::Modifies { comparison: true })
	}
}

struct Token {
	kind: Kind,
	cells: Vec<Cell>,
	level: LevelId,
	node: NodeId,
	part: Part,
	label: &'static str,
}

pub(super) fn render(tree: &Node, options: &Options) -> Rendered {
	let split = double_bars::split(tree);
	let mut lin = Linearizer {
		binomial: false,
		input: options.nemeth.input,
		tokens: Vec::new(),
		levels: Levels::new(),
		problems: Vec::new(),
		ambiguities: Vec::new(),
		unclosed_bars: Vec::new(),
		late_bars: Vec::new(),
		inner_bars: Vec::new(),
		spaced_bars: Vec::new(),
		close_unclosed: options.nemeth.unclosed == Unclosed::Close,
		// Splitting double bars makes the tree taller.
		max_height: options.limits.max_tree_height() + (split.depth() - tree.depth()),
		list_row: false,
		in_list: false,
		owed_space: None,
		owed_word: None,
		in_function_script: false,
		place: Place::default(),
		digits_follow: false,
		joined: false,
		after_scripts: false,
		limited: false,
		doubtful: double_bars::doubtful(tree),
	};
	match split.row_items() {
		Some(items) => lin.row(items, BASELINE, 0, 1),
		None => {
			lin.node(&split, None, BASELINE, 0, 1);
			lin.settle_function_space();
		}
	}
	// A bar with no partner is read as still open only if nothing but the end comes after what it holds.
	for (node, end) in std::mem::take(&mut lin.unclosed_bars) {
		if lin.tokens[end..].iter().any(|t| !t.cells.is_empty()) {
			lin.bars_misread(node);
		}
	}
	for (node, end) in std::mem::take(&mut lin.late_bars) {
		if lin.tokens[end..].iter().all(|t| t.cells.is_empty()) {
			lin.bar_misread(node);
		}
	}
	for (node, end) in std::mem::take(&mut lin.inner_bars) {
		let next = lin.tokens[end..].iter().find(|t| !t.cells.is_empty());
		if next.is_some_and(|t| {
			t.kind.compares()
				|| matches!(t.kind, Kind::Comma { .. } | Kind::CloseGroup | Kind::CloseIndicator | Kind::EndComparison)
		}) {
			lin.bar_misread(node);
		}
	}
	for (node, end) in std::mem::take(&mut lin.spaced_bars) {
		let next = lin.tokens[end..].iter().find(|t| !t.cells.is_empty());
		if next.is_some_and(|t| {
			t.kind.compares() || matches!(t.kind, Kind::Ellipsis { .. } | Kind::Comma { .. } | Kind::CloseGroup)
		}) {
			lin.ambiguities.push(
				Diagnostic::for_node(
					DiagnosticCode::AmbiguousSymbol,
					node,
					"with a space before it and one due after it, this vertical bar will be read as \"such that\"",
				)
				.with_alternatives(&["the single bar that was meant"]),
			);
		}
	}
	let whole = lin.problems.is_empty();
	let mut w = emit(&lin.tokens, &lin.levels, options.nemeth.output, whole);
	for (code, node, message) in lin.problems {
		w.diag(code, node, message);
	}
	for diagnostic in lin.ambiguities {
		w.diag_full(diagnostic);
	}
	for node in numerals_like_greater(&lin.tokens) {
		let message = "the numeral .1 between a vertical bar and a space is the same braille as a greater-than sign, which \
		               is how it will be read";
		let diagnostic = Diagnostic::for_node(DiagnosticCode::AmbiguousSymbol, node, message);
		w.diag_full(diagnostic.with_alternatives(&["the numeral .1"]));
	}
	for node in tildes_like_compounds(&lin.tokens) {
		w.diag_full(
			Diagnostic::for_node(
				DiagnosticCode::AmbiguousSymbol,
				node,
				"a tilde and kappa here are the same braille as a tilde with an equals sign under it, which is how they \
				 will be read",
			)
			.with_alternatives(&["a tilde that means \"not\", and the Greek letter kappa"]),
		);
	}
	for (node, name) in function_lookalikes(&lin.tokens) {
		w.diag_full(
			Diagnostic::for_node(
				DiagnosticCode::AmbiguousSymbol,
				node,
				format!(
					"letters written side by side here are the same braille as the function name {name}, which is \
					 how they will be read",
					name = quote(name)
				),
			)
			.with_alternatives(&["the letters, each on its own"]),
		);
	}
	let mut rendered = w.finish(Notation::Nemeth);
	// Words are read as words by what is around them, so whether these will be is found by reading them. Enough letters side by side may be taken for one. Anything else is reported only if it is read as something different.
	let words = lin.tokens.iter().any(|t| matches!(t.kind, Kind::Word { .. })) || letters_like_word(&lin.tokens);
	let notices = if words || lin.doubtful { Notices::Report } else { Notices::Ignore };
	// What could not be written was left out, and has no braille of its own; what it was between can run together, two numerals into one, and that is reported too, since the braille then says something that was not meant.
	read_back(tree, &mut rendered, options, notices, super::parser::parse);
	rendered
}
