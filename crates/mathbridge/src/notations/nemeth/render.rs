//! Tree to Nemeth.
//!
//! Rendering happens in two steps.
//!
//! 1. [`Linearizer`] flattens the tree into [`Token`]s: one per sign, each tagged with the level (baseline, superscript, subscript of a superscript, ...) at which it is written. This step decides everything that depends on structure: which fraction indicators a fraction takes, how many order-of-radical indicators a radical needs, whether a subscript may be written without its indicator, which groups are enclosed lists, and where the space after a function name belongs.
//! 2. [`emit()`] writes the tokens out and adds what depends on neighbours: level indicators where the level changes, the numeric indicator, the multipurpose indicator, the English-letter indicator, and the spaces around comparison signs, after commas, and after function names.
//!
//! Rule numbers refer to the Nemeth Code 2022; see `docs/coverage.md`.

use std::collections::HashMap;

use emit::{Emitted, emit};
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
	spatial::{self, Plan},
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
	/// Not a sign: where the rows of the table with this number go, between its enlarged grouping signs (Rule 19.6).
	Table(usize),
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

/// A table whose entries have been flattened, each on its own.
struct Laid {
	group: NodeId,
	table: NodeId,
	open: (Vec<Cell>, &'static str),
	/// The sign that closes each row, unless the table is a brace with nothing to close it.
	close: Option<(Vec<Cell>, &'static str)>,
	closed: bool,
	rows: Vec<Vec<(NodeId, Vec<Token>)>>,
	rules: Vec<bool>,
	/// Each row says something of its own, and is not one of entries (Rule 25.10).
	statements: bool,
}

pub(super) fn render(tree: &Node, options: &Options) -> Rendered {
	spatial::write_tables(
		options.nemeth.tables,
		|plan| write(tree, options, plan),
		|rendered, notices| read_back(tree, rendered, options, notices, super::parser::parse),
	)
}

/// What is read from `tokens` is not all that was meant, which is found by what is around it.
fn check_line(w: &mut Writer, tokens: &[Token]) {
	for node in numerals_like_greater(tokens) {
		let message = "the numeral .1 between a vertical bar and a space is the same braille as a greater-than sign, which \
		               is how it will be read";
		let diagnostic = Diagnostic::for_node(DiagnosticCode::AmbiguousSymbol, node, message);
		w.diag_full(diagnostic.with_alternatives(&["the numeral .1"]));
	}
	for node in tildes_like_compounds(tokens) {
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
	for (node, name) in function_lookalikes(tokens) {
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
}

/// Writes `tree`, and says whether what a reader notices in it is to be reported. And whether any matrix with one row has grouping signs of ordinary size. `None` if they would take too many lines for what is in them.
fn write(tree: &Node, options: &Options, plan: Plan) -> Option<(Rendered, Notices, bool)> {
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
		on_the_line: spatial::on_the_line(tree),
		plan,
		ordinary: false,
		tables: Vec::new(),
	};
	let tokens = lin.line(|lin| match split.row_items() {
		Some(items) => lin.row(items, BASELINE, 0, 1),
		None => {
			lin.node(&split, None, BASELINE, 0, 1);
			lin.settle_function_space();
		}
	});
	let whole = lin.problems.is_empty();
	let encoding = options.nemeth.output;
	let Emitted { writer: mut w, places, .. } = emit(&tokens, &lin.levels, encoding, whole, false);
	for (code, node, message) in std::mem::take(&mut lin.problems) {
		w.diag(code, node, message);
	}
	for diagnostic in std::mem::take(&mut lin.ambiguities) {
		w.diag_full(diagnostic);
	}
	check_line(&mut w, &tokens);
	// Words are read as words by what is around them, so whether these will be is found by reading them. Enough letters side by side may be taken for one. Anything else is reported only if it is read as something different.
	let may_be_words =
		|tokens: &[Token]| tokens.iter().any(|t| matches!(t.kind, Kind::Word { .. })) || letters_like_word(tokens);
	let mut words = may_be_words(&tokens);
	if !lin.tables.is_empty() {
		let text = |cells: &[Cell]| cells.iter().map(|&cell| encoding.encode(cell)).collect::<String>();
		let mut laid: Vec<Option<Laid>> = std::mem::take(&mut lin.tables).into_iter().map(Some).collect();
		let mut written = Vec::with_capacity(places.len());
		for (index, at) in places {
			let Some(table) = laid[index].take() else { continue };
			let rows = table.rows.into_iter().map(|cells| {
				let entry = |(column, (cell, tokens)): (usize, (NodeId, Vec<Token>))| {
					words |= may_be_words(&tokens);
					let enclosed = table.statements && column == 0;
					let Emitted { writer: mut written, raised, .. } =
						emit(&tokens, &lin.levels, encoding, false, enclosed);
					check_line(&mut written, &tokens);
					let returns = raised.then(|| text(&[nem::DOT5]));
					spatial::Entry { cell, written, hangs: 0, returns }
				};
				cells.into_iter().enumerate().map(entry).collect()
			});
			written.push(spatial::Table {
				group: table.group,
				table: table.table,
				at,
				rows: rows.collect(),
				open: (text(&table.open.0), table.open.1),
				close: table.close.map(|(cells, name)| (text(&cells), name)),
				closed: table.closed,
				rules: table.rules,
				rule: text(&linearize::cells(nem::BAR.braille)),
				// Rule 25.8.3.d.
				empty: Some(text(&linearize::cells(nem::DASH.braille))),
			});
		}
		w = spatial::lay_out(w, written, None, encoding.encode(Cell::BLANK), tree.id)?;
	}
	let notices = if words || lin.doubtful { Notices::Report } else { Notices::Ignore };
	// What could not be written was left out, and has no braille of its own; what it was between can run together, two numerals into one, and that is reported too, since the braille then says something that was not meant.
	Some((w.finish(Notation::Nemeth), notices, lin.ordinary))
}
