//! Nemeth to tree.
//!
//! Nemeth is read from left to right, with an explicit stack of the constructs that are open. Where what a cell means depends on what follows, the parser looks ahead, and how far is limited, so that the time taken stays in proportion to the length. A recursive-descent parser does not fit well: a level indicator does not open a bracketed region, it says which level is in effect from here on, and one indicator can end several scripts at once and begin others.
//!
//! # The stack
//!
//! Each [`Frame`] collects the items of one row: the whole expression, the body of a group, a numerator or denominator, an index or radicand, or a subscript or superscript. The level in effect is not stored; it is the sequence of script frames on the stack. A level indicator names a level outright (Rule 14.4), and [`Parser::set_level`] pops and pushes script frames until the stack agrees with it.
//!
//! # Reading the same cells differently
//!
//! Several cells mean different things in different places. The parser decides by what came before, tracked in [`Context`]:
//!
//! * Dots 3-4-5-6 is the numeric indicator at the start, after a space, and after a minus sign in either of those places (Rule 3.3.1). Elsewhere it closes a fraction (Rule 13).
//! * Comparison signs are spaced (Rule 21.13), so their cells are a comparison sign only at the start, after a space, or after a left grouping sign. Elsewhere dots 4-6, 1-3 is the Greek letter kappa and dots 4-6, 2 begins the numeral `.1`.
//! * Digits directly after a letter on the baseline are its subscript (Rule 14.6).
//! * Dots 5-6 before a letter at the start or after a space is the English-letter indicator (Rule 6.3); elsewhere it is the subscript indicator.
//! * Dot 6 is the capitalization indicator before a letter (Rule 5), part of a complex-fraction indicator before one (Rule 13.6), a comma inside a numeral between two digits, and otherwise the comma between items (Rule 8.6).
//! * Letters that spell a function name are that name if what comes next could follow one: a space, a script, a comma, a closing sign, or the end (Rule 18). Before anything else they are letters. The reading is certain only once the space after the name has been seen.
//!
//! * Letters are also how words and abbreviations are written, which `words` deals with.
//!
//! # Spaces
//!
//! Four kinds of space are understood: those around a comparison sign (Rule 21.13), the one after a comma (Rule 8.6.2), the one after a function name (Rule 18.4.1), and those around words (Rule 10.6). Each does something different to the level in effect (Rules 14.8.7, 14.8.2, 14.8.4, and 14.8.3).
//!
//! Where a choice between readings is a guess, a diagnostic of class `Ambiguous` says so.
//!
//! # Tolerance
//!
//! The parser accepts braille that breaks the rules whenever it can still tell what was meant, and reports it as `Malformed`: digits without a numeric indicator, a closing indicator at the wrong level, a fraction line that does not match its opening indicator. Anything still open when the input ends stays open in the tree. Cells it cannot place are kept as unknown nodes.

mod comparison;
mod fractions;
mod functions;
mod groups;
mod levels;
mod modifiers;
mod numbers;
mod quotes;
mod radicals;
mod shapes;
mod spaces;
mod table;
mod words;

use quotes::{Quotes, closes_quotation};

use super::{
	Step,
	symbols::{
		self as nem, COMPARISON_SIGNS, GROUPING_SIGNS, OPERATION_SIGNS, PREFIX_SIGNS, PUNCTUATION, Sign, sign_for,
	},
};
use crate::{
	Notation, Options, Parsed,
	bars::{could_pair_otherwise, ends_operand, is_bar_group, may_open, such_that_is_due},
	braille::{self, Cell},
	diag::{Diagnostic, DiagnosticCode, quote},
	double_bars::join,
	faces::{self, Face},
	left::is_left_script,
	letters,
	map::Part,
	sink::Sink,
	spatial::{self, Area, Cells, Found, Spaces},
	symbols::{self as sym, FUNCTION_NAMES, OperatorClass, is_primes, operator_class},
	text::Span,
	tree::{Node, NodeId, NodeKind, Slot},
	words::ends_in_text,
};

pub(super) fn parse(input: &str, options: &Options) -> Parsed {
	let (cells, mixed) = braille::cells(input, options.nemeth.input);
	let found = spatial::find(input, &cells, &|i, open| nem::enlarged_at(|j| cells.get(j).and_then(|c| c.0), i, open));
	let mut parsed = match found {
		Some(found) => found.restore(parse_line(&found.text, found.cells.clone(), Some(&found), options), input),
		None => parse_line(input, cells, None, options),
	};
	if let Some(span) = mixed {
		braille::report_mixed(&mut parsed, span);
	}
	parsed
}

/// Reads `text`, whose cells are `cells`, and in which the tables of `found` are each in one piece.
fn parse_line(text: &str, cells: Cells, found: Option<&Found>, options: &Options) -> Parsed {
	let mut sink = Sink::new(text, Notation::Nemeth, &options.limits);
	let id = sink.fresh();
	let mut parser = Parser::new(text, cells, sink, id, Span::new(0, text.len()), 0);
	parser.run(found.map_or(&[], |found| &found.areas));
	for stray in found.into_iter().flat_map(|found| &found.strays) {
		let message = "what stands beside a table goes on the first of its lines (Nemeth Rule 19.6)";
		parser.sink.diag(DiagnosticCode::UnexpectedToken, parser.span(stray.start, stray.end), message);
	}
	let (mut root, mut sink) = parser.finish();
	join(&mut root, &mut sink, 1);
	sink.finish(root)
}

/// What came just before the cell being read.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
/// Where the parser is, as far as what a cell can mean there depends on it.
///
/// The methods that say where something may be name every variant, and not `_`, so that a new one does not compile until each has been decided for it.
enum Context {
	/// Nothing yet, apart from spaces.
	Start,
	/// A space that does not follow a comparison sign.
	Space,
	/// A comparison sign.
	Comparison,
	/// The space after a comparison sign.
	ComparisonSpace,
	/// The multipurpose indicator that joins two comparison signs.
	Joined,
	/// A left grouping sign, or a directly-over or directly-under indicator.
	Open,
	/// The multipurpose indicator of an expression that something is over or under (Rule 15.2.1).
	Modifies,
	/// The multipurpose indicator between a right vertical bar and a left one (Rule 24.1.i).
	BetweenBars,
	/// A minus sign at the start or after a space.
	LeadingMinus,
	/// A comma between items.
	Comma,
	/// The space after a comma.
	CommaSpace,
	/// A minus sign after the space after a comma.
	CommaMinus,
	/// The space after a function name.
	FunctionSpace,
	/// The space after an ellipsis, where what follows was found to be kappa and not an equals sign.
	KappaSpace,
	/// An ellipsis.
	Ellipsis,
	/// A mark of punctuation other than a comma.
	Punctuation,
	/// The space after one.
	PunctuationSpace,
	/// An opening quotation mark.
	OpenQuote,
	/// A short dash.
	Dash,
	/// The numeric indicator.
	Numeric,
	/// Something that was not understood. Whether a numeral after it takes the numeric indicator cannot be known, so either way is accepted.
	Unknown,
	/// Anything else.
	Other,
}

impl Context {
	/// Rule 3.3.1: where a numeral takes the numeric indicator. After a comma and its space that is so unless the numeral begins an item of an enclosed list (Rule 3.5.2), which only the closing grouping sign can settle; see [`Parser::begins_group_item`].
	fn wants_numeric_indicator(self) -> bool {
		match self {
			Context::Start
			| Context::Space
			| Context::ComparisonSpace
			| Context::LeadingMinus
			| Context::CommaSpace
			| Context::CommaMinus
			| Context::FunctionSpace
			| Context::Punctuation
			| Context::PunctuationSpace
			| Context::OpenQuote
			| Context::Dash => true,
			Context::Comparison
			| Context::Joined
			| Context::Open
			| Context::Modifies
			| Context::BetweenBars
			| Context::Comma
			| Context::KappaSpace
			| Context::Ellipsis
			| Context::Numeric
			| Context::Unknown
			| Context::Other => false,
		}
	}

	/// Where the cells of a comparison sign are read as one.
	fn admits_comparison(self) -> bool {
		match self {
			Context::Start
			| Context::Space
			| Context::ComparisonSpace
			| Context::Joined
			| Context::Open
			| Context::Modifies
			| Context::CommaSpace
			| Context::PunctuationSpace
			| Context::OpenQuote
			| Context::Dash => true,
			Context::Comparison
			| Context::BetweenBars
			| Context::LeadingMinus
			| Context::Comma
			| Context::CommaMinus
			| Context::FunctionSpace
			| Context::KappaSpace
			| Context::Ellipsis
			| Context::Punctuation
			| Context::Numeric
			| Context::Unknown
			| Context::Other => false,
		}
	}

	/// True after the space that follows a comma, or a minus sign after it: where an item begins.
	fn begins_item(self) -> bool {
		matches!(self, Context::CommaSpace | Context::CommaMinus)
	}

	/// Just after a mark of punctuation, an opening quotation mark, or a dash: a mark that a quotation mark or a space may follow with no indicator (Rules 8.3 and 8.5).
	fn after_mark(self) -> bool {
		match self {
			Context::Punctuation | Context::OpenQuote | Context::Dash => true,
			Context::Start
			| Context::Space
			| Context::Comparison
			| Context::ComparisonSpace
			| Context::Joined
			| Context::Open
			| Context::Modifies
			| Context::BetweenBars
			| Context::LeadingMinus
			| Context::Comma
			| Context::CommaSpace
			| Context::CommaMinus
			| Context::FunctionSpace
			| Context::KappaSpace
			| Context::Ellipsis
			| Context::PunctuationSpace
			| Context::Numeric
			| Context::Unknown
			| Context::Other => false,
		}
	}

	/// Where a minus sign is a leading one: at the start, or after a space or a mark of punctuation, but not after a comma (see `CommaMinus`).
	fn leads_with_minus(self) -> bool {
		match self {
			Context::Start
			| Context::Space
			| Context::ComparisonSpace
			| Context::FunctionSpace
			| Context::Punctuation
			| Context::PunctuationSpace
			| Context::OpenQuote
			| Context::Dash => true,
			Context::Comparison
			| Context::Joined
			| Context::Open
			| Context::Modifies
			| Context::BetweenBars
			| Context::LeadingMinus
			| Context::Comma
			| Context::CommaSpace
			| Context::CommaMinus
			| Context::KappaSpace
			| Context::Ellipsis
			| Context::Numeric
			| Context::Unknown
			| Context::Other => false,
		}
	}

	/// Rule 8.8.2: where an ellipsis needs no space before it, as at the start, after a space, or after a sign that applies to it.
	fn lets_ellipsis_touch(self) -> bool {
		match self {
			Context::Start
			| Context::Space
			| Context::ComparisonSpace
			| Context::CommaSpace
			| Context::PunctuationSpace
			| Context::OpenQuote
			| Context::Dash
			| Context::Open => true,
			Context::Comparison
			| Context::Joined
			| Context::Modifies
			| Context::BetweenBars
			| Context::LeadingMinus
			| Context::Comma
			| Context::CommaMinus
			| Context::FunctionSpace
			| Context::KappaSpace
			| Context::Ellipsis
			| Context::Punctuation
			| Context::Numeric
			| Context::Unknown
			| Context::Other => false,
		}
	}

	/// Rule 6.3: where a letter, and so the English-letter indicator, may begin: at the start, or after a space, an opening sign, or a mark of punctuation.
	fn may_begin_letter(self) -> bool {
		match self {
			Context::Start
			| Context::Space
			| Context::ComparisonSpace
			| Context::Open
			| Context::CommaSpace
			| Context::PunctuationSpace
			| Context::FunctionSpace
			| Context::OpenQuote
			| Context::Dash => true,
			Context::Comparison
			| Context::Joined
			| Context::Modifies
			| Context::BetweenBars
			| Context::LeadingMinus
			| Context::Comma
			| Context::CommaMinus
			| Context::KappaSpace
			| Context::Ellipsis
			| Context::Punctuation
			| Context::Numeric
			| Context::Unknown
			| Context::Other => false,
		}
	}

	/// Where a dot 5 can have no use but to announce what follows.
	fn dot5_announces_only(self) -> bool {
		match self {
			Context::Start
			| Context::Space
			| Context::ComparisonSpace
			| Context::CommaSpace
			| Context::PunctuationSpace
			| Context::FunctionSpace
			| Context::Open
			| Context::OpenQuote
			| Context::Modifies => true,
			Context::Comparison
			| Context::Joined
			| Context::BetweenBars
			| Context::LeadingMinus
			| Context::Comma
			| Context::CommaMinus
			| Context::KappaSpace
			| Context::Ellipsis
			| Context::Punctuation
			| Context::Dash
			| Context::Numeric
			| Context::Unknown
			| Context::Other => false,
		}
	}

	/// Where a sentence of words may begin: at the start, or after a mark of punctuation and its space, an opening quotation mark, or a dash.
	fn begins_sentence(self) -> bool {
		match self {
			Context::Start | Context::PunctuationSpace | Context::OpenQuote | Context::Dash => true,
			Context::Space
			| Context::Comparison
			| Context::ComparisonSpace
			| Context::Joined
			| Context::Open
			| Context::Modifies
			| Context::BetweenBars
			| Context::LeadingMinus
			| Context::Comma
			| Context::CommaSpace
			| Context::CommaMinus
			| Context::FunctionSpace
			| Context::KappaSpace
			| Context::Ellipsis
			| Context::Punctuation
			| Context::Numeric
			| Context::Unknown
			| Context::Other => false,
		}
	}

	/// Where an operand begins: at the start, after an opening sign, after a comparison or a comma and its space, or where a sentence may begin.
	fn begins_operand(self) -> bool {
		match self {
			Context::Start
			| Context::Open
			| Context::ComparisonSpace
			| Context::CommaSpace
			| Context::PunctuationSpace
			| Context::OpenQuote
			| Context::Dash => true,
			Context::Space
			| Context::Comparison
			| Context::Joined
			| Context::Modifies
			| Context::BetweenBars
			| Context::LeadingMinus
			| Context::Comma
			| Context::CommaMinus
			| Context::FunctionSpace
			| Context::KappaSpace
			| Context::Ellipsis
			| Context::Punctuation
			| Context::Numeric
			| Context::Unknown
			| Context::Other => false,
		}
	}

	/// Rule 6.4.7: where what may be compared begins: where a sentence may begin, or after a comma and its space.
	fn begins_statement(self) -> bool {
		match self {
			Context::Start | Context::CommaSpace | Context::PunctuationSpace | Context::OpenQuote | Context::Dash => {
				true
			}
			Context::Space
			| Context::Comparison
			| Context::ComparisonSpace
			| Context::Joined
			| Context::Open
			| Context::Modifies
			| Context::BetweenBars
			| Context::LeadingMinus
			| Context::Comma
			| Context::CommaMinus
			| Context::FunctionSpace
			| Context::KappaSpace
			| Context::Ellipsis
			| Context::Punctuation
			| Context::Numeric
			| Context::Unknown
			| Context::Other => false,
		}
	}

	/// Where an item begins with nothing before it to compare: at the start, after an opening sign, or after a comma or a mark of punctuation and its space.
	fn begins_item_alone(self) -> bool {
		match self {
			Context::Start | Context::Open | Context::CommaSpace | Context::PunctuationSpace => true,
			Context::Space
			| Context::Comparison
			| Context::ComparisonSpace
			| Context::Joined
			| Context::Modifies
			| Context::BetweenBars
			| Context::LeadingMinus
			| Context::Comma
			| Context::CommaMinus
			| Context::FunctionSpace
			| Context::KappaSpace
			| Context::Ellipsis
			| Context::Punctuation
			| Context::OpenQuote
			| Context::Dash
			| Context::Numeric
			| Context::Unknown
			| Context::Other => false,
		}
	}
}

enum FrameKind {
	Root,
	Group {
		open: &'static Sign,
	},
	/// Collecting the numerator until the fraction line, then the denominator.
	Fraction {
		order: usize,
		mixed: bool,
		numerator: Option<Node>,
	},
	/// Collecting the lower part of a binomial coefficient, up to the parenthesis that closes the group it is in (Rule 15.6).
	Stack {
		upper: Node,
	},
	/// Collecting the index, after the index-of-radical indicator.
	RadicalIndex {
		order: usize,
	},
	/// Collecting the radicand.
	Radical {
		order: usize,
		index: Option<Node>,
		/// Where the radical sign is.
		sign: Span,
	},
	/// Collecting a subscript or superscript of `base`. `sub` and `sup` hold a script the same base already has.
	Script {
		step: Step,
		base: Node,
		sub: Option<Node>,
		sup: Option<Node>,
	},
	/// Collecting what is over or under an expression.
	Modifier(Box<modifiers::Reading>),
}

struct Frame {
	kind: FrameKind,
	/// The id of the node this frame will become.
	id: NodeId,
	/// Where that node begins.
	start: usize,
	/// Where the row being collected begins.
	content_start: usize,
	items: Vec<Node>,
	/// The last cells read added a letter to `items`.
	after_letter: bool,
	/// The last cells read gave a letter a numeric subscript without an indicator. A superscript that follows at once is simultaneous with it (Rule 14.11.1).
	after_numeric_subscript: bool,
	/// How many commas are among `items`.
	commas: usize,
	/// A sign of comparison, or a mark of punctuation other than a comma, has been read somewhere inside this frame, so it is not a list.
	rules_out_list: bool,
	/// For a group: the numerals that begin an item after a comma, each with whether it has a numeric indicator. For the numeral itself the span is the numeral's, otherwise the indicator's. Whether the indicator belongs there depends on whether the group turns out to be an enclosed list (Rule 3.5).
	item_numerals: Vec<(Span, bool)>,
	/// For a group opened by a vertical bar: the segment of the bar.
	bar_segment: usize,
	/// For such a group: the bar came after an operand, so it may not have been a left bar at all.
	after_operand: bool,
	/// The dots 5 among `items`.
	markers: Vec<modifiers::Marker>,
	/// For a group with nothing around it: the spaces in it that have no use but to keep the entries of a matrix apart, as a table's entries are.
	gaps: Vec<spatial::Gap>,
	/// How many diagnostics there were when it was opened.
	reported: usize,
}

impl Frame {
	fn new(kind: FrameKind, id: NodeId, start: usize, content_start: usize) -> Frame {
		Frame {
			kind,
			id,
			start,
			content_start,
			items: Vec::new(),
			after_letter: false,
			after_numeric_subscript: false,
			commas: 0,
			rules_out_list: false,
			item_numerals: Vec::new(),
			bar_segment: 0,
			after_operand: false,
			markers: Vec::new(),
			gaps: Vec::new(),
			reported: 0,
		}
	}

	fn is_bar_group(&self) -> bool {
		matches!(self.kind, FrameKind::Group { open } if open.print == sym::BAR)
	}

	/// True for a bar that will turn out to be a single one if what it is in ends before a partner comes. Until then it holds what follows it, but it does not keep anything around it from ending.
	fn may_be_single_bar(&self) -> bool {
		self.is_bar_group() && self.after_operand
	}

	fn is_script(&self) -> bool {
		matches!(self.kind, FrameKind::Script { .. })
	}
}

/// Why the level is being set.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Why {
	/// A level indicator in the braille. `operand_follows` is true if what comes straight after it can begin an operand.
	Indicator { operand_follows: bool },
	/// The space before a comparison sign (Rule 14.8.7), with any indicator that restates the sign's level.
	BeforeComparison,
	/// Some other space (Rule 14.8.3).
	Space,
}

/// A function name that has been read, while the space that belongs after it and after anything it carries (Rule 18.4.1) has not come yet. Or a shape, which has one if what follows identifies it (Rule 17.10.1).
#[derive(Clone, Copy)]
struct Owed {
	name: &'static str,
	node: NodeId,
	span: Span,
	/// The frame the name is in: how many frames the stack held when the name was read, and the id of the innermost.
	depth: usize,
	frame: NodeId,
	/// How many items that frame held, the name included.
	items: usize,
}

struct Parser<'a> {
	text: &'a str,
	/// The cells being read, which for an entry of a table are those of the entry.
	cells: Cells,
	/// Where in `text` they are.
	all: Span,
	/// How many constructs what is being read is in, besides those on the stack.
	outer: usize,
	/// What the spaces read so far are, for a row that is read to see where its columns are.
	spaces: Option<Spaces>,
	/// What is being read is a line of a definition by cases, or an equation of a system (Rule 25.10).
	statement: bool,
	sink: Sink<'a>,
	/// The last run of one cell that [`Parser::run_end`] found: the cell, and where the run begins and ends.
	run: std::cell::Cell<Option<(Cell, usize, usize)>>,
	/// What [`Parser::announces`] said of each cell, once it has been asked: it looks far ahead, and is asked again of the same cells.
	announcing: Vec<std::cell::Cell<Option<bool>>>,
	/// Never empty: the first frame is the root.
	stack: Vec<Frame>,
	context: Context,
	/// The function names still waiting for their space, outermost first. There is more than one when a name is in a script of another.
	owed: Vec<Owed>,
	/// The input has ended, and what is still open stays open.
	finishing: bool,
	/// Where the last level indicator read ended.
	stated: Option<usize>,
	/// Where the last space that has a word beside it ended, and whether the word is the one before it.
	gap: Option<(usize, bool)>,
	/// The letters before this cell were found not to be a word.
	letters_until: usize,
	/// Where the last word ended, if a literary mark of punctuation follows.
	mark_after_word: Option<usize>,
	/// The opening quotation marks that have not been closed.
	quotes: Quotes,
	/// An abbreviation has been read.
	seen_abbreviation: bool,
	/// A ratio sign has been read, so that a proportion sign can come.
	seen_ratio: bool,
	/// For each cell, which of a radical sign and a termination indicator is the first there or after it.
	ends: Vec<Option<Cell>>,
	/// The dots 5 that can only be multipurpose indicators of expressions with something over or under them, while that has not come.
	announced: Vec<Span>,
	/// What came before the last dot 5.
	before_marker: Context,
	/// Where the last numeral in a typeface ended. A numeric indicator there begins a numeral in regular type (Rule 7.2).
	typeform_end: Option<usize>,
}

impl<'a> Parser<'a> {
	/// For `cells`, which are at `all` in `text`, and which become the row `id`. They are `outer` constructs deep.
	fn new(text: &'a str, cells: Cells, sink: Sink<'a>, id: NodeId, all: Span, outer: usize) -> Parser<'a> {
		let mut ends = vec![None; cells.len() + 1];
		for (i, (cell, _)) in cells.iter().enumerate().rev() {
			ends[i] = cell.filter(|&cell| cell == nem::RADICAL || cell == nem::TERMINATION).or(ends[i + 1]);
		}
		Parser {
			text,
			announcing: cells.iter().map(|_| std::cell::Cell::new(None)).collect(),
			cells,
			all,
			outer,
			spaces: None,
			statement: false,
			sink,
			run: std::cell::Cell::new(None),
			stack: vec![Frame::new(FrameKind::Root, id, all.start, all.start)],
			context: Context::Start,
			owed: Vec::new(),
			finishing: false,
			stated: None,
			gap: None,
			letters_until: 0,
			mark_after_word: None,
			quotes: Quotes::default(),
			seen_abbreviation: false,
			seen_ratio: false,
			ends,
			announced: Vec::new(),
			before_marker: Context::Start,
			typeform_end: None,
		}
	}

	/// Reads all the cells. `areas` are the tables in them.
	fn run(&mut self, areas: &[Area]) {
		let mut areas = areas.iter().peekable();
		let mut i = 0;
		while i < self.cells.len() {
			self.settle_function_name();
			let frame = self.top();
			let after_letter = std::mem::take(&mut frame.after_letter);
			let after_numeric_subscript = std::mem::take(&mut frame.after_numeric_subscript);
			while areas.next_if(|area| area.start < i).is_some() {}
			let next = match areas.next_if(|area| area.start == i) {
				Some(area) => self.table(area),
				None => self.step(i, after_letter, after_numeric_subscript),
			};
			debug_assert!(next > i, "the parser must always move forward");
			i = next.max(i + 1);
		}
	}

	fn cell(&self, i: usize) -> Option<Cell> {
		self.cells.get(i).and_then(|c| c.0)
	}

	fn ascii(&self, i: usize) -> Option<char> {
		self.cell(i).map(Cell::to_ascii)
	}

	/// True if the cells from `i` on spell `braille` (ASCII braille).
	fn at(&self, i: usize, braille: &str) -> bool {
		braille.chars().enumerate().all(|(k, c)| self.cell(i + k).is_some() && self.cell(i + k) == Cell::from_ascii(c))
	}

	fn is_digit(&self, i: usize) -> bool {
		self.cell(i).and_then(nem::cell_digit).is_some()
	}

	/// True if digits begin at `i`, or a multipurpose indicator and digits that something is over or under (Rule 15.13.1).
	fn digits_at(&self, i: usize) -> bool {
		self.is_digit(i) || (self.cell(i) == Some(nem::DOT5) && self.is_digit(i + 1) && self.announces(i))
	}

	fn is_blank(&self, i: usize) -> bool {
		self.cell(i) == Some(Cell::BLANK)
	}

	fn offset(&self, i: usize) -> usize {
		self.cells.get(i).map_or(self.all.end, |c| c.1.start)
	}

	/// The bytes of cells `i..j`.
	fn span(&self, i: usize, j: usize) -> Span {
		let start = self.offset(i);
		let end = if j > i { self.offset(j) } else { start };
		Span::new(start, end.max(start))
	}

	fn top(&mut self) -> &mut Frame {
		self.stack.last_mut().expect("the root frame is never popped")
	}

	fn push_item(&mut self, node: Node) {
		self.top().items.push(node);
	}

	/// The level in effect: the script frames on the stack, outermost first.
	fn level(&self) -> impl Iterator<Item = Step> {
		self.stack.iter().filter_map(|f| match f.kind {
			FrameKind::Script { step, .. } => Some(step),
			_ => None,
		})
	}

	/// True if no level but the baseline is in effect.
	fn at_baseline(&self) -> bool {
		!self.stack.iter().any(Frame::is_script)
	}

	fn can_push(&self) -> bool {
		self.depth() < self.sink.max_depth()
	}

	/// How many constructs the row being collected is in.
	fn depth(&self) -> usize {
		self.outer + self.stack.len() - 1
	}

	/// The longest sign of `table` spelled by the cells at `i`.
	fn sign_at(&self, i: usize, table: &'static [Sign]) -> Option<&'static Sign> {
		crate::braille::longest_sign_at(table, |j| self.cell(j), i)
	}

	fn close_sign_at(&self, i: usize) -> bool {
		self.sign_at(i, GROUPING_SIGNS).is_some_and(|s| operator_class(s.print) == OperatorClass::Close)
			|| (self.at(i, nem::BAR.braille) && self.stack.last().is_some_and(Frame::is_bar_group))
	}

	/// The mark of punctuation whose indicator is at `i` (Rule 8.2). An opening quotation mark is not among them, since nothing ends with one.
	fn punctuation_at(&self, i: usize) -> Option<&'static Sign> {
		if self.cell(i) != Some(nem::DOTS456) {
			return None;
		}
		self.sign_at(i + 1, PUNCTUATION).or_else(|| self.closing_quote_at(i))
	}

	/// True if nothing that could belong to the sign ending before `i` follows it: the input ends, or a space, a multipurpose indicator, or a right grouping sign comes next.
	fn sign_ends_at(&self, i: usize) -> bool {
		i >= self.cells.len()
			|| self.is_blank(i)
			|| self.cell(i) == Some(nem::DOT5)
			|| self.close_sign_at(i)
			|| self.punctuation_at(i).is_some()
			|| self.modifier_indicator_at(i)
	}

	/// Reads whatever begins at cell `i` and returns the index after it.
	fn step(&mut self, i: usize, after_letter: bool, after_numeric_subscript: bool) -> usize {
		let Some(cell) = self.cell(i) else { return self.invalid(i) };
		if cell == Cell::BLANK {
			return self.space(i);
		}
		if self.outer > 0
			&& let Some(next) = self.table_in_table(i)
		{
			return next;
		}
		if let Some(next) = self.modifier_sign(i) {
			return next;
		}
		if let Some(next) = self.contracted_bar(i, after_letter) {
			return next;
		}
		if let Some(sign) = self.comparison_at(i, self.context) {
			return self.comparison(i, sign);
		}
		if let Some(next) = self.quotation_mark(i) {
			return next;
		}
		if let Some(sign) = self.punctuation_at(i) {
			return self.punctuation(i, i + 1, sign);
		}
		// Rule 8.3.4: only the first mark of several has the indicator. A numeral after one has the numeric indicator (Rule 3.3.2).
		if self.context == Context::Punctuation
			&& let Some(sign) = self.sign_at(i, PUNCTUATION)
		{
			return self.punctuation(i, i, sign);
		}
		if self.mark_after_word == Some(i) {
			// Rule 8.3.2.
			if cell == nem::LITERARY_COMMA {
				return self.literary_comma(i);
			}
			if let Some(sign) = self.sign_at(i, PUNCTUATION) {
				return self.punctuation(i, i, sign);
			}
		}
		if let Some(next) = self.dash(i) {
			return next;
		}
		if let Some(next) = self.diagonal_fraction_line(i) {
			return next;
		}
		if i >= self.letters_until && self.context != Context::Numeric {
			if let Some(word) = self.word_at(i) {
				return self.word(i, word);
			}
			self.letters_until = self.letters_end(i);
		}
		if let Some(next) = self.styled_letter(i) {
			return next;
		}
		// `+----` is a plus sign and a long dash that lacks its space.
		let long_dash = cell == Cell::ascii(b'+') && self.ellipsis_at(i + 1);
		if let Some(sign) = self.sign_at(i, OPERATION_SIGNS) {
			let plus = sign_for(OPERATION_SIGNS, sym::PLUS).filter(|_| long_dash);
			return self.operation(i, plus.unwrap_or(sign));
		}
		if let Some(sign) = self.sign_at(i, PREFIX_SIGNS) {
			return self.prefix_sign(i, sign);
		}
		if let Some(sign) = self.sign_at(i, GROUPING_SIGNS) {
			return if operator_class(sign.print) == OperatorClass::Open {
				self.open_group(i, sign)
			} else {
				self.close_group(i, sign)
			};
		}
		if self.at(i, nem::BAR.braille) {
			return self.bar(i);
		}
		match cell.to_ascii() {
			'#' => self.numeric_indicator_or_fraction_close(i),
			'0'..='9' => self.number(i, after_letter),
			'.' => self.dots_46(i, after_letter),
			',' => self.dot_6(i),
			'"' => self.dot_5(i),
			'[' => self.contracted_comma(i),
			'&' => self.factorial(i),
			'\'' => self.dots_3(i),
			'^' | ';' => self.level_or_letter_indicator(i, after_numeric_subscript),
			'?' => self.open_fraction(i, i + 1, 0, false),
			'/' => self.fraction_line(i, i + 1, 0),
			'>' => self.radical_sign(i, i + 1, 0),
			'<' | '%' => {
				if let Some(next) = self.sign_with_bar(i) {
					next
				} else if cell == nem::UNDER
					|| self.modifier_indicator_at(i)
					|| (!self.waits_for_modifier() && self.termination_first(i + 1))
				{
					self.modifier(i)
				} else {
					self.open_index(i, i + 1, 0)
				}
			}
			'!' => match self.sign_at(i, nem::INTEGRALS) {
				Some(sign) => self.integral(i, sign),
				None => self.prefix_cell(i, "dots 2-3-4-6"),
			},
			']' => self.terminate_radical(i, i + 1, 0),
			'=' => self.omission(i),
			'_' => match self.ascii(i + 1) {
				// Rule 13.4: the mixed-number fraction indicators.
				Some('?') => self.open_fraction(i, i + 2, 0, true),
				Some('#') => self.close_fraction(i, i + 2, 0, true),
				Some('0') => self.empty_set(i),
				_ => self.prefix_cell(i, "dots 4-5-6"),
			},
			'@' if self.at(i, nem::PARTIAL.braille) => self.sign_identifier(i, &nem::PARTIAL),
			'@' if let Some(sign) = self.sign_at(i, &nem::CURRENCY) => self.sign_identifier(i, sign),
			'@' if self.at(i, nem::PERCENT.braille) => self.operation(i, &nem::PERCENT),
			'@' => self.prefix_cell(i, "dot 4"),
			'$' => match self.shape_at(i) {
				Some(sign) => self.shape(i, sign),
				None => self.other_shape(i),
			},
			c @ 'A'..='Z' => match self.function_name_at(i) {
				Some(name) => self.function_name(i, name),
				None => self.letter(i, i + 1, c.to_ascii_lowercase(), "letter"),
			},
			_ => self.unknown(
				i,
				i + 1,
				DiagnosticCode::UnsupportedConstruct,
				format!("the cell {} is not supported here", describe(cell)),
			),
		}
	}

	// ----- leaves -----

	fn letter(&mut self, i: usize, j: usize, letter: char, label: &'static str) -> usize {
		let span = self.span(i, j);
		let node = self.sink.node(NodeKind::Identifier(letter.to_string()), span);
		self.sink.seg(span, node.id, Part::Atom, label);
		self.push_item(node);
		self.top().after_letter = true;
		self.context = Context::Other;
		j
	}

	/// Rule 7.2.1: a letter in a typeface is its typeform indicator, its alphabetic indicator, and the letter. Rule 6.2: a German letter is the German-letter indicator and the letter. Reads one at `i`, if there is one, or what has been typed of one at the end of the input.
	fn styled_letter(&mut self, i: usize) -> Option<usize> {
		for &(face, typeform) in &nem::TYPEFORMS {
			if !self.at(i, typeform) {
				continue;
			}
			let mut j = i + typeform.len();
			let numeral_follows =
				self.is_digit(j + 1) || (self.cell(j + 1) == Some(nem::DOTS46) && self.digits_at(j + 2));
			if self.cell(j) == Some(nem::NUMERIC) && numeral_follows && faces::styled_digit(face, '0').is_some() {
				return Some(self.styled_numeral(i, j, face));
			}
			let greek = match face {
				Face::Fraktur => false,
				_ if self.cell(j) == Some(nem::SUBSCRIPT) => false,
				Face::Bold if self.cell(j) == Some(nem::DOTS46) => true,
				// The same cells begin other signs.
				_ => continue,
			};
			j += usize::from(face != Face::Fraktur);
			let capital = self.cell(j) == Some(nem::DOT6);
			j += usize::from(capital);
			let letter = self.cell(j).and_then(|cell| match greek {
				true => letters::cell_greek(cell, capital),
				false => letters::cell_letter(cell).map(|c| if capital { c.to_ascii_uppercase() } else { c }),
			});
			let Some(styled) = letter.and_then(|letter| faces::styled(face, letter)) else {
				if face == Face::Fraktur {
					// Dots 4-5-6 begins much else.
					continue;
				}
				if j >= self.cells.len() {
					let message = format!("a {} letter, with the letter not typed yet", face.name());
					return Some(self.unknown(i, j, DiagnosticCode::PartialToken, message));
				}
				return None;
			};
			let label = match face {
				Face::Bold => "boldface letter",
				Face::DoubleStruck => "barred letter",
				Face::Script => "script letter",
				Face::SansSerif => "sans-serif letter",
				Face::Fraktur => "German letter",
			};
			return Some(self.letter(i, j + 1, styled, label));
		}
		None
	}

	/// Rule 7.2: a numeral in a typeface is its typeform indicator, which begins at `i`, the numeric indicator at `j`, and the numeral.
	fn styled_numeral(&mut self, i: usize, j: usize, face: Face) -> usize {
		// Rule 3.5.3: in an enclosed list it needs the numeric indicator, which another numeral there would not have.
		self.context = Context::Numeric;
		// The indicators are recorded first, so that the last digit is still the last segment, as a bar over it expects.
		let owner = self.top().id;
		let from = self.sink.mark();
		self.sink.seg(self.span(i, j), owner, Part::Extra, nem::typeform_label(face));
		self.sink.seg(self.span(j, j + 1), owner, Part::Extra, "numeric indicator");
		let end = self.number(j + 1, false);
		if let Some(number) = self.top().items.last_mut()
			&& let NodeKind::Number(text) = &mut number.kind
			&& let Some(styled) = faces::styled_number(face, text)
		{
			*text = styled;
			let id = number.id;
			self.sink.give(from..from + 2, id, false);
			self.typeform_end = Some(end);
		}
		end
	}

	/// Rule 23.7. The same cells are the punctuation indicator and a closing quotation mark (Rule 8 list), which comes after something. They are read as that if an opening one came before: see [`Parser::closing_quote_at`].
	fn empty_set(&mut self, i: usize) -> usize {
		let j = i + nem::EMPTY_SET.braille.len();
		let span = self.span(i, j);
		let node = self.sink.node(NodeKind::Identifier(sym::EMPTY_SET.to_string()), span);
		self.sink.seg(span, node.id, Part::Atom, nem::EMPTY_SET.name);
		let spaced = i > 0 && self.is_blank(i - 1);
		if !spaced && ends_operand(&self.top().items) {
			self.sink.diag_full(
				Diagnostic::new(DiagnosticCode::AmbiguousSymbol, span, "read as the empty set")
					.with_node(node.id)
					.with_alternatives(&["a closing quotation mark whose opening one is not here"]),
			);
		}
		self.push_item(node);
		self.context = Context::Other;
		j
	}

	/// A sign that stands for a thing, as `∞` does.
	fn sign_identifier(&mut self, i: usize, sign: &'static Sign) -> usize {
		let j = i + sign.braille.len();
		let span = self.span(i, j);
		let node = self.sink.node(NodeKind::Identifier(sign.print.to_string()), span);
		self.sink.seg(span, node.id, Part::Atom, sign.name);
		self.push_item(node);
		self.context = Context::Other;
		j
	}

	/// True if a capital letter begins at `i`.
	fn capital_at(&self, i: usize) -> bool {
		self.cell(i) == Some(nem::DOT6) && self.cell(i + 1).and_then(letters::cell_letter).is_some()
	}

	// ----- punctuation and signs -----

	/// True if a numeral read now begins an item directly inside grouping signs. Whether it takes the numeric indicator is decided when the group closes.
	fn begins_group_item(&self) -> bool {
		self.context.begins_item() && self.stack.last().is_some_and(|f| matches!(f.kind, FrameKind::Group { .. }))
	}

	/// Reads a mark of punctuation at `at`, after its indicator if that is at `i`.
	fn punctuation(&mut self, i: usize, at: usize, sign: &'static Sign) -> usize {
		let j = at + sign.braille.len();
		// Rule 14.8.2: the punctuation indicator ends the effect of any level indicator, except one straight before it (Example 14-67).
		if self.stated != Some(i) && at > i {
			let start = self.offset(i);
			let ended = self.stack.iter().rposition(|f| !f.is_script() && !f.may_be_single_bar()).map_or(0, |i| i + 1);
			if let Some(script) = self.stack[ended..].iter().position(Frame::is_script) {
				while self.stack.len() > ended + script {
					self.pop_open(start);
				}
			}
			if !self.at_baseline() {
				let message = "in something that is itself in a superscript or subscript, the level is stated again before \
				               the punctuation indicator, which would otherwise return to the baseline (Nemeth Rule \
				               14.8.2)";
				self.sink.diag(DiagnosticCode::MissingIndicator, self.span(i, at), message);
			}
		}
		let node = self.sink.node(NodeKind::Operator(sign.print.to_string()), self.span(i, j));
		if at > i {
			self.sink.seg(self.span(i, at), node.id, Part::Extra, "punctuation indicator");
		}
		self.sink.seg(self.span(at, j), node.id, Part::Atom, sign.name);
		self.push_item(node);
		for frame in &mut self.stack {
			frame.rules_out_list = true;
		}
		self.context = Context::Punctuation;
		j
	}

	/// True if a closing grouping sign or a termination indicator is at `i`: something that ends what a comma is in, so that no space is due between them.
	fn closes_at(&self, i: usize) -> bool {
		let j = self.run_end(i, nem::DOTS46);
		(j == i && self.close_sign_at(i)) || self.cell(j) == Some(nem::TERMINATION) || self.punctuation_at(i).is_some()
	}

	fn operation(&mut self, i: usize, sign: &'static Sign) -> usize {
		let j = i + sign.braille.len();
		let span = self.span(i, j);
		let node = self.sink.node(NodeKind::Operator(sign.print.to_string()), span);
		self.sink.seg(span, node.id, Part::Atom, sign.name);
		self.push_item(node);
		let minus = sign.print == sym::MINUS;
		self.context = match self.context {
			Context::CommaSpace if minus => Context::CommaMinus,
			context if minus && context.leads_with_minus() => Context::LeadingMinus,
			_ => Context::Other,
		};
		j
	}

	/// A quantifier (Rule 23.17), or a tilde that means "not" (Rule 20.9).
	fn prefix_sign(&mut self, i: usize, sign: &'static Sign) -> usize {
		let j = i + sign.braille.len();
		if sign.print == sym::TILDE
			&& let Some(end) = self.compound_tilde_end(j)
		{
			let message = "signs of comparison made of a tilde and another sign are not supported".to_string();
			return self.unknown(i, end, DiagnosticCode::UnsupportedConstruct, message);
		}
		let span = self.span(i, j);
		let node = self.sink.node(NodeKind::Operator(sign.print.to_string()), span);
		let id = node.id;
		// The spaces are what tell a tilde that relates two things.
		let relates = sign.print == sym::TILDE && self.context == Context::Other && ends_operand(&self.top().items);
		self.sink.seg(span, id, Part::Atom, if relates { "tilde" } else { sign.name });
		if relates {
			let message = "a space is left on each side of a tilde that relates two things (Nemeth Rule 21.13)";
			let diagnostic = Diagnostic::new(DiagnosticCode::MissingSpace, span, message);
			self.sink.diag_full(diagnostic.with_node(id));
		}
		self.push_item(node);
		self.context = Context::Other;
		// Rule 23.17: straight after the existential quantifier, a vertical bar means "exactly one".
		let one = &nem::EXACTLY_ONE;
		if sign.print == sym::EXISTS && self.at(j, one.braille) {
			let span = self.span(j, j + 1);
			let node = self.sink.node(NodeKind::Operator(one.print.to_string()), span);
			self.sink.seg(span, node.id, Part::Atom, one.name);
			self.push_item(node);
			return j + 1;
		}
		j
	}

	/// Where a sign of comparison made of a tilde and what is printed above or below it ends (Rule 21.9), if the tilde that ends before `i` is the beginning of one.
	fn compound_tilde_end(&self, i: usize) -> Option<usize> {
		let tilde = sign_braille(sym::TILDE);
		let mut end = i;
		loop {
			if self.ascii(end) == Some(':') {
				end += 1;
			} else if self.at(end, tilde) {
				end += tilde.len();
			} else {
				break;
			}
		}
		// Dots 4-6, 1-3 may also be kappa, with "not" before it.
		let equals = sign_braille(sym::EQUALS);
		if self.at(end, equals) && self.context.admits_comparison() {
			let after = end + equals.len();
			let joined = self.cell(after) == Some(nem::DOT5) && self.comparison_sign(after + 1).is_some();
			if after >= self.cells.len() || self.is_blank(after) || self.close_sign_at(after) || joined {
				end = after;
			}
		}
		(end > i).then_some(end)
	}

	/// Cells that are not braille cells at all, taken together.
	fn invalid(&mut self, i: usize) -> usize {
		let mut j = i;
		while j < self.cells.len() && self.cells[j].0.is_none() {
			j += 1;
		}
		let span = self.span(i, j);
		let message = format!("{} is not six-dot braille", quote(&self.text[span.start..span.end]));
		self.unknown(i, j, DiagnosticCode::InvalidCharacter, message)
	}

	fn unknown(&mut self, i: usize, j: usize, code: DiagnosticCode, message: String) -> usize {
		let span = self.span(i, j);
		let text = self.text[span.start..span.end].to_string();
		let node = self.sink.node(NodeKind::Unknown { notation: Notation::Nemeth, text }, span);
		self.sink.seg(span, node.id, Part::Atom, "unrecognized");
		self.sink.diag_full(Diagnostic::new(code, span, message).with_node(node.id));
		self.push_item(node);
		self.context = Context::Unknown;
		j
	}

	/// A cell that only ever begins a longer sign, where none of the signs this crate knows follows.
	fn prefix_cell(&mut self, i: usize, name: &str) -> usize {
		if i + 1 >= self.cells.len() {
			let message = format!("{name} begins a sign that is not finished yet");
			self.unknown(i, i + 1, DiagnosticCode::PartialToken, message)
		} else {
			let message = format!("{name} begins a sign here that is not supported");
			self.unknown(i, i + 1, DiagnosticCode::UnsupportedConstruct, message)
		}
	}

	fn too_deep(&mut self, i: usize, j: usize) -> usize {
		self.unknown(i, j, DiagnosticCode::NestingTooDeep, "this is nested too deeply to be read".to_string())
	}

	// ----- looking ahead -----

	/// Where the letters that begin at `i`, with their capitalization indicators, end.
	fn letters_end(&self, mut i: usize) -> usize {
		loop {
			let at = i + usize::from(self.cell(i) == Some(nem::DOT6));
			if self.cell(at).and_then(letters::cell_letter).is_none() {
				return i;
			}
			i = at + 1;
		}
	}

	/// The first cell at or after `i` that is not a level indicator.
	fn after_level_indicators(&self, mut i: usize) -> usize {
		while self.level_step(i).is_some() || self.cell(i) == Some(nem::DOT5) {
			i += 1;
		}
		i
	}

	/// True if exactly three dot 3s begin at `i`, or a long dash, which is spaced alike.
	fn ellipsis_at(&self, i: usize) -> bool {
		let long_dash = nem::LONG_DASH.braille.len();
		self.hyphens_at(i, long_dash + 1) == long_dash
			|| (i..i + 3).all(|k| self.cell(k) == Some(nem::DOT3)) && self.cell(i + 3) != Some(nem::DOT3)
	}

	// ----- dot 3, and what was left out -----

	fn factorial(&mut self, i: usize) -> usize {
		let span = self.span(i, i + 1);
		let node = self.sink.node(NodeKind::Operator(sym::FACTORIAL.to_string()), span);
		self.sink.seg(span, node.id, Part::Atom, "factorial sign");
		self.push_item(node);
		self.context = Context::Other;
		i + 1
	}

	/// Dot 3: primes straight after what they mark (Rule 23.16), and otherwise, three of them, an ellipsis (Rule 8.8).
	fn dots_3(&mut self, i: usize) -> usize {
		let mut j = i;
		while self.cell(j) == Some(nem::DOT3) {
			j += 1;
		}
		// After the operand with no space between: a level indicator may come between, as in `x;a"'` (Example 14-129).
		let mut k = i;
		while k > 0 && matches!(self.ascii(k - 1), Some('"' | '^' | ';')) {
			k -= 1;
		}
		let follows_operand = k > 0
			&& !self.is_blank(k - 1)
			&& self.context == Context::Other
			&& self.top().items.last().is_some_and(|last| !matches!(last.kind, NodeKind::Operator(_)));
		// A blank may have primes too, with no space (Example 8-62).
		let follows_blank = self.context == Context::Ellipsis
			&& matches!(self.top().items.last(), Some(Node { kind: NodeKind::Operator(op), .. }) if op == sym::BLANK);
		let follows_operand = follows_operand || follows_blank;
		if follows_operand {
			return self.primes(i, j);
		}
		if j - i != 3 {
			// Primes with nothing before them to mark: kept as signs.
			for k in i..j {
				let span = self.span(k, k + 1);
				let node = self.sink.node(NodeKind::Operator(sym::PRIME.to_string()), span);
				self.sink.seg(span, node.id, Part::Atom, "prime");
				self.push_item(node);
			}
			self.context = Context::Other;
			return j;
		}
		self.left_out(i, j, sym::ELLIPSIS, "ellipsis")
	}

	/// The general omission symbol. It is spaced as what it replaces is, so after an operand it would be a sign of operation or comparison.
	fn omission(&mut self, i: usize) -> usize {
		let j = i + nem::OMISSION.braille.len();
		let span = self.span(i, j);
		let node = self.sink.node(NodeKind::Operator(nem::OMISSION.print.to_string()), span);
		self.sink.seg(span, node.id, Part::Atom, nem::OMISSION.name);
		if ends_operand(&self.top().items) {
			let message = "read as a question mark after an operand, where it looks like punctuation";
			self.sink.diag_full(
				Diagnostic::new(DiagnosticCode::AmbiguousSymbol, span, message)
					.with_node(node.id)
					.with_alternatives(&["a sign, or part of a numeral, that was left out (Nemeth Rule 11.1)"]),
			);
			self.stack.iter_mut().for_each(|frame| frame.rules_out_list = true);
		}
		self.push_item(node);
		self.context = Context::Other;
		j
	}

	/// An ellipsis or a long dash.
	fn left_out(&mut self, i: usize, j: usize, sign: &str, label: &'static str) -> usize {
		let span = self.span(i, j);
		let node = self.sink.node(NodeKind::Operator(sign.to_string()), span);
		let id = node.id;
		self.sink.seg(span, id, Part::Atom, label);
		// Rule 8.8.1: an ellipsis is spaced, except from a sign that applies to it, which here is an opening grouping sign or indicator, a comma, or a level indicator (Rule 8.8.2).
		let applies = self.context.lets_ellipsis_touch()
			|| matches!(self.cell(i.wrapping_sub(1)), Some(c) if c == nem::CONTRACTED_COMMA || c == nem::DOT5 || self.level_step(i - 1).is_some())
			|| self.top().items.is_empty();
		if !applies {
			self.sink.diag_full(
				Diagnostic::new(
					DiagnosticCode::MissingSpace,
					Span::empty(span.start),
					format!("a space is left before this {label} (Nemeth Rules 8.8.1 and 11.1.4)"),
				)
				.with_node(id),
			);
		}
		self.push_item(node);
		self.context = Context::Ellipsis;
		j
	}

	// ----- levels, and building nodes from frames -----

	fn level_step(&self, i: usize) -> Option<Step> {
		match self.cell(i) {
			Some(c) if c == nem::SUPERSCRIPT => Some(Step::Sup),
			Some(c) if c == nem::SUBSCRIPT => Some(Step::Sub),
			_ => None,
		}
	}

	/// Turns a finished frame into its node. The row being collected ends at `content_end`, and the node at `end`.
	fn build(
		&mut self,
		frame: Frame,
		content_end: usize,
		end: usize,
		close: Option<&'static Sign>,
		closed: bool,
	) -> Node {
		let content_end = content_end.max(frame.content_start);
		let mut row = self.sink.node(NodeKind::Row(frame.items), Span::new(frame.content_start, content_end));
		if matches!(frame.kind, FrameKind::Group { .. }) {
			row.close_only_stack(closed);
		}
		let kind = match frame.kind {
			FrameKind::Root => return row,
			FrameKind::Modifier(reading) => {
				return self.build_modified(*reading, row, closed, Span::new(frame.start, end.max(frame.start)));
			}
			FrameKind::Group { open } => NodeKind::Group {
				open: open.print.to_string(),
				body: Box::new(row),
				close: close.map(|c| c.print.to_string()),
			},
			FrameKind::Fraction { numerator: None, .. } if closed => {
				// Closed with no fraction line: an empty denominator.
				let denominator = self.sink.empty_row(content_end);
				NodeKind::Fraction { numerator: Box::new(row), denominator: Some(Box::new(denominator)), closed: true }
			}
			FrameKind::Fraction { numerator: None, .. } => {
				NodeKind::Fraction { numerator: Box::new(row), denominator: None, closed: false }
			}
			FrameKind::Fraction { numerator: Some(numerator), .. } => {
				NodeKind::Fraction { numerator: Box::new(numerator), denominator: Some(Box::new(row)), closed }
			}
			FrameKind::Stack { upper } => {
				NodeKind::Stack { upper: Box::new(upper), lower: Some(Box::new(row)), closed }
			}
			FrameKind::RadicalIndex { .. } => {
				let radicand = self.sink.empty_row(content_end);
				NodeKind::Radical { index: Some(Box::new(row)), radicand: Box::new(radicand), closed }
			}
			FrameKind::Radical { index, .. } => {
				NodeKind::Radical { index: index.map(Box::new), radicand: Box::new(row), closed }
			}
			FrameKind::Script { step, base, sub, sup } => {
				let (sub, sup) = match step {
					Step::Sub => (Some(row), sup),
					Step::Sup => match sup {
						Some(Node { id, kind: NodeKind::Row(mut primes) }) => {
							let start = self.sink.span(id).start;
							if let NodeKind::Row(rest) = row.kind {
								primes.extend(rest);
							}
							(sub, Some(self.sink.node_with(id, NodeKind::Row(primes), Span::new(start, content_end))))
						}
						_ => (sub, Some(row)),
					},
				};
				NodeKind::Scripts { base: Box::new(base), sub: sub.map(Box::new), sup: sup.map(Box::new), open: None }
			}
		};
		self.sink.node_with(frame.id, kind, Span::new(frame.start, end.max(frame.start)))
	}

	/// Ends the innermost frame at `end` without a closing sign: a script ending in the ordinary way, or a construct left open.
	fn pop_open(&mut self, end: usize) {
		if self.stack.len() <= 1 {
			return;
		}
		let Some(mut frame) = self.stack.pop() else { return };
		if frame.is_bar_group() {
			let sign = Span::new(frame.start, frame.content_start);
			if !self.finishing || frame.after_operand {
				// Something around the bar ends first, or the input does and the bar comes after an operand, so it was not one of a pair: it and what follows it are items of the row it is in.
				self.sink.set_part(frame.bar_segment, Part::Atom, nem::BAR.name);
				let bar = self.sink.node_with(frame.id, NodeKind::Operator(sym::BAR.to_string()), sign);
				if self.finishing {
					self.sink.diag_full(may_open(bar.id, sign));
				}
				if !matches!(self.top().kind, FrameKind::Group { .. }) {
					// Its commas are not in grouping signs after all.
					for &(span, _) in frame.item_numerals.iter().filter(|(_, indicator)| !indicator) {
						self.sink.diag(
							DiagnosticCode::MissingIndicator,
							span,
							"a numeral at the start or after a space takes the numeric indicator (Nemeth Rule 3.3.1)",
						);
					}
				}
				let outer = self.top();
				let before = outer.items.len() + 1;
				outer.markers.extend(frame.markers.drain(..).map(|marker| marker.moved(before)));
				outer.items.push(bar);
				outer.items.append(&mut frame.items);
				outer.item_numerals.append(&mut frame.item_numerals);
				outer.commas += frame.commas;
				return;
			}
		}
		if let FrameKind::Radical { sign, .. } = frame.kind {
			// Rule 16.1.2: a radical sign without a vinculum takes no termination indicator, so this braille has a second reading.
			self.sink.diag_full(
				Diagnostic::new(
					DiagnosticCode::AmbiguousSymbol,
					sign,
					"read as a radical whose termination indicator is still to come",
				)
				.with_node(frame.id)
				.with_alternatives(&[
					"a radical sign with no vinculum, which takes no termination indicator (Nemeth Rule 16.1.2)",
				]),
			);
		}
		let node = self.build(frame, end, end, None, false);
		self.push_item(node);
	}

	/// Ends every frame above `index`, for a closing sign at `closer` that belongs to the frame at `index`.
	fn unwind_to(&mut self, index: usize, closer: Span) {
		let mut left_script = false;
		while self.stack.len() > index + 1 {
			left_script |= self.top().is_script();
			self.pop_open(closer.start);
		}
		if left_script {
			self.sink.diag(
				DiagnosticCode::MissingIndicator,
				closer,
				"a closing sign is written at the level of its opening sign, so a level indicator is needed before \
				 this one (Nemeth Rule 14.9.1)",
			);
		}
	}

	/// The row that the cells are.
	fn finish(mut self) -> (Node, Sink<'a>) {
		self.settle_quotes();
		for owed in std::mem::take(&mut self.owed).into_iter().rev() {
			self.function_name_without_space(owed);
		}
		for span in std::mem::take(&mut self.announced) {
			// A frame that has closed, or a row that has ended, takes its markers with it: what follows them can no longer have anything put over or under it.
			let waiting = self.stack.iter().any(|frame| frame.markers.iter().any(|marker| marker.span() == span));
			if waiting {
				let message = "this multipurpose indicator comes before an expression with something over or under it \
				               (Nemeth Rule 15.2.1), and that has not come yet";
				self.sink.diag(DiagnosticCode::PartialToken, span, message);
			} else {
				let message = "this multipurpose indicator comes before an expression with something over or under it \
				               (Nemeth Rule 15.2.1), and nothing is over or under what follows it";
				self.sink.diag(DiagnosticCode::MisplacedIndicator, span, message);
			}
		}
		let end = self.all.end;
		self.finishing = true;
		while self.stack.len() > 1 {
			self.pop_open(end);
		}
		let row = match self.stack.pop() {
			Some(frame) => self.sink.node_with(frame.id, NodeKind::Row(frame.items), self.all),
			None => self.sink.node(NodeKind::Row(Vec::new()), self.all),
		};
		(row, self.sink)
	}

	// ----- cells with several uses -----

	/// Dots 4-6: decimal point, Greek-letter indicator, or order-of-radical indicator. (Its uses in `÷`, the braces, and the comparison signs were tried before this is called.)
	fn dots_46(&mut self, i: usize, after_letter: bool) -> usize {
		if self.digits_at(i + 1) {
			return self.number(i, after_letter);
		}
		if self.at(i, nem::NABLA.braille) {
			let j = self.sign_identifier(i, &nem::NABLA);
			if self.sign_ends_at(j)
				&& let Some(node) = self.top().items.last().map(|del| del.id)
			{
				self.sink.diag_full(
					Diagnostic::new(DiagnosticCode::AmbiguousSymbol, self.span(i, j), "read as del")
						.with_node(node)
						.with_alternatives(&["an inverted triangle that stands for something omitted"]),
				);
			}
			return j;
		}
		// Rule 16.3.
		let j = self.run_end(i, nem::DOTS46);
		match self.ascii(j) {
			Some('>') => return self.radical_sign(i, j + 1, j - i),
			Some('<') => return self.open_index(i, j + 1, j - i),
			Some(']') => return self.terminate_radical(i, j + 1, j - i),
			_ => {}
		}
		// Rule 6.2: the Greek-letter indicator, then the capitalization indicator if the letter is a capital.
		let capital = self.cell(i + 1) == Some(nem::DOT6);
		let at = if capital { i + 2 } else { i + 1 };
		if let Some(letter) = self.cell(at).and_then(|c| letters::cell_greek(c, capital)) {
			let lone_kappa = letter == 'κ'
				&& matches!(self.context, Context::Start | Context::Open)
				&& self.sign_ends_at(at + 1)
				&& !self.is_blank(at + 1);
			let next = self.letter(i, at + 1, letter, "Greek letter");
			if lone_kappa {
				self.sink.diag_full(
					Diagnostic::new(
						DiagnosticCode::AmbiguousSymbol,
						self.span(i, at + 1),
						"read as the Greek letter kappa",
					)
					.with_alternatives(&["an equals sign with nothing before it"]),
				);
			}
			return next;
		}
		if at >= self.cells.len() {
			let message = "dots 4-6 begins a sign that is not finished yet".to_string();
			return self.unknown(i, self.cells.len(), DiagnosticCode::PartialToken, message);
		}
		let message = "dots 4-6 is not followed here by anything it can introduce".to_string();
		self.unknown(i, i + 1, DiagnosticCode::UnexpectedToken, message)
	}

	/// Where the run of `cell` that begins at `i` ends. The end of the last run found is kept, so that a run read one cell at a time is not gone through again for each.
	pub(super) fn run_end(&self, i: usize, cell: Cell) -> usize {
		// No run begins here: that is no reason to forget the one that is kept.
		if self.cell(i) != Some(cell) {
			return i;
		}
		if let Some((c, start, end)) = self.run.get()
			&& c == cell
			&& (start..=end).contains(&i)
		{
			return end;
		}
		let mut j = i;
		while self.cell(j) == Some(cell) {
			j += 1;
		}
		self.run.set(Some((cell, i, j)));
		j
	}

	/// Dot 6: capitalization indicator, part of a complex-fraction indicator, or a comma. (A comma between the digits of a numeral was read with the numeral.)
	fn dot_6(&mut self, i: usize) -> usize {
		if self.at(i, nem::INFINITY.braille) {
			return self.sign_identifier(i, &nem::INFINITY);
		}
		let j = self.run_end(i, nem::DOT6);
		// Rule 13.6, 13.8: one dot 6 per order of complexity.
		match self.ascii(j) {
			Some('?') => return self.open_fraction(i, j + 1, j - i, false),
			Some('/') => return self.fraction_line(i, j + 1, j - i),
			Some('#') => return self.close_fraction(i, j + 1, j - i, false),
			_ => {}
		}
		// Rule 5.
		if j == i + 1
			&& let Some(letter) = self.cell(j).and_then(letters::cell_letter)
		{
			return self.letter(i, j + 1, letter.to_ascii_uppercase(), "capital letter");
		}
		// At the end of the input, dot 6 may be any of these with the rest still to come. It is taken for a comma only where a comma could stand: alone, and after something that can end an item.
		let after_item = self.top().items.last().is_some_and(|last| match &last.kind {
			NodeKind::Operator(op) => matches!(
				operator_class(op),
				OperatorClass::Close | OperatorClass::Other | OperatorClass::Postfix | OperatorClass::Ellipsis
			),
			_ => true,
		});
		if j >= self.cells.len() && (j > i + 1 || !after_item) {
			let message = "dot 6 begins a sign that is not finished yet".to_string();
			return self.unknown(i, j, DiagnosticCode::PartialToken, message);
		}
		// Rule 8.6.
		self.comma(i)
	}
}

fn describe(cell: Cell) -> String {
	format!("{} (dots {})", cell.to_unicode(), cell.dots())
}

/// The cells of a sign of comparison.
fn sign_braille(print: &str) -> &'static str {
	COMPARISON_SIGNS.iter().find(|sign| sign.print == print).map_or("", |sign| sign.braille)
}

/// True if `node` is a function name or a shape, or one with scripts or limits: something with a space after it that keeps the level (Rule 14.8.4).
fn takes_space(node: &Node) -> bool {
	match &node.kind {
		NodeKind::Identifier(name) => sym::is_function_name(name) || sym::is_shape(name),
		NodeKind::Scripts { base, .. } | NodeKind::Modified { base, .. } => takes_space(base),
		_ => false,
	}
}
