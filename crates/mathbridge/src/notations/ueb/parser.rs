//! UEB to tree.
//!
//! UEB brackets what it encloses: a fraction has an opening and a closing indicator, and what a level indicator applies to is the next item, which is one symbol unless something encloses more. So this is a recursive-descent parser, unlike the one for Nemeth.
//!
//! # Grade 1 mode
//!
//! Most of the indicators are contractions too. The superscript indicator is the groupsign `in`, and which it is depends on whether grade 1 mode is in effect (RUEB 5.1). This crate reads mathematics only, so it always takes the mathematical reading. But it keeps track of the mode, and where the braille lacks the grade 1 indicator it should have, a diagnostic says so. GTM 1.7.8 describes just that kind of braille: "technically incorrect", but with a clear meaning. An indicator that is not needed is correct (RUEB 5.10) and passes without comment.
//!
//! Numeric mode is different: there the letters a to j are digits, and the parser has to know (RUEB 6).
//!
//! # Closing signs
//!
//! [`Parser::row`] reads items until a closing sign for something that is open, and leaves that sign for whoever opened it. If it belongs to something further out, what is inside stays unclosed in the tree. A closing sign with nothing to close is kept as a sign, or as unknown braille, and reported.

mod fractions;
mod grouping;
mod identifiers;
mod modifiers;
mod numbers;
mod scripts;
mod signs;
mod table;
mod words;

use std::collections::HashSet;

use table::Between;

use super::symbols::{
	self as ueb, BAR, BRACKETS, DASHES, EMPTY_SET, INFINITY, MARKS_OVER, MARKS_UNDER, Misreading, PUNCTUATION, QUOTES,
	SIGNS, Sign, is_prefix, misreading,
};
use crate::{
	Notation, Options, Parsed,
	bars::{could_pair_otherwise, ends_operand, is_function_base, may_open, settle, such_that_is_due},
	braille::{self, Cell},
	diag::{Diagnostic, DiagnosticCode, quote},
	double_bars::join,
	faces::{self, Face},
	letters::{self, cell_greek, cell_letter},
	map::Part,
	sink::Sink,
	spatial::{self, Area, Cells, Found, Gap, Spaces},
	symbols::{
		self as sym, FUNCTION_NAMES, OperatorClass, is_function_name, is_grouped_number, is_numeral_start, is_primes,
		leading_primes, operator_class, single_char,
	},
	text::Span,
	tree::{Node, NodeId, NodeKind, Slot},
	words::ends_in_text,
};

pub(super) fn parse(input: &str, options: &Options) -> Parsed {
	let (cells, mixed) = braille::cells(input, options.ueb.input);
	let bars = table::plain_right_bars(input, &cells);
	let found = spatial::find(input, &cells, &|i, open| {
		ueb::enlarged_at(|j| cells.get(j).and_then(|c| c.0), i, open)
			.or_else(|| table::plain_right_bar(open).filter(|_| bars.contains(&i)))
	});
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
	let sink = Sink::new(text, Notation::Ueb, &options.limits);
	let mut parser = Parser::new(text, cells, sink, options.ueb.grade1);
	parser.areas = found.map_or(&[], |found| &found.areas);
	let root = parser.sink.fresh();
	let items = parser.row(root, 0);
	debug_assert!(parser.pos >= parser.cells.len(), "only the end of the input ends the outermost row");
	if let Some(span) = parser.passage {
		let message = "the grade 1 passage begun here has not been terminated";
		parser.sink.diag(DiagnosticCode::UnclosedDelimiter, span, message);
	}
	parser.report_strays(found.map_or(&[], |found| &found.strays));
	let mut tree = parser.sink.node_with(root, NodeKind::Row(items), Span::new(0, text.len()));
	join(&mut tree, &mut parser.sink, 2);
	parser.sink.finish(tree)
}

/// Something that is open, and so can be closed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Open {
	Numerator,
	Denominator,
	Radical,
	/// The grouping indicators around a base.
	Grouping,
	/// The grouping indicators around a script.
	Script,
	Bracket,
	/// An angle bracket, whose signs are those of less-than and greater-than (GTM 5).
	Angle,
	Bar,
}

/// A closing sign, or the fraction line, which closes a numerator.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Close {
	FractionLine,
	Fraction,
	Radical,
	Grouping,
	Bracket(&'static Sign),
	Bar,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Capitals {
	Off,
	/// Until something that is not a letter (RUEB 8.4.2).
	Word,
	/// Until the capitals terminator (RUEB 8.5.3).
	Passage,
}

struct Parser<'a> {
	text: &'a str,
	cells: Cells,
	sink: Sink<'a>,
	/// The tables that have still to be read, in order.
	areas: &'a [Area],
	/// How many constructs the outermost row read here is in, which for an entry of a table are those around it.
	base: usize,
	/// What the spaces read so far are, for a row that is read to see where its columns are.
	spaces: Option<Spaces>,
	/// The row read next is in brackets with nothing around them, and could be a matrix with one row.
	collects: bool,
	/// The spaces in such a row that have no use but to keep entries apart.
	gaps: Vec<Gap>,
	pos: usize,
	/// A row of primes that the primes after a base are being added to, and how many it has: so that what is in it need not be looked at again for each, which would take time quadratic in their number. A row with that id and another length may have more than primes.
	primes: Option<(NodeId, usize)>,
	open: Vec<Open>,
	/// The whole text is in grade 1.
	always_grade1: bool,
	/// Grade 1 mode as set by a passage indicator, which was here.
	passage: Option<Span>,
	/// As set by a word indicator.
	word: bool,
	/// As set by a numeric indicator.
	numeric: bool,
	/// As set by a symbol indicator, for the symbol at `pos`.
	symbol: bool,
	capitals: Capitals,
	/// Nothing but opening brackets since the last space (RUEB 2.6.2).
	only_brackets: bool,
	/// Where the last Latin letter read ended.
	letter_end: Option<usize>,
	/// The last item read that was in grouping indicators of its own: what follows applies to all of it.
	sealed: Option<NodeId>,
	/// The last item read with something over or under it that came after an indicator, as a script does, and which of the two it was.
	placed: Option<(NodeId, Slot)>,
	/// A word has been read that could be nothing else.
	seen_word: bool,
	/// How many scripts and indexes what is being read is in. There signs of comparison have no spaces (GTM 3.1.3).
	scripts: usize,
	/// What was last found about a quotation mark that begins a word: whether it stands alone, which holds up to here.
	alone_until: Option<(usize, bool)>,
	/// What to report about the ratio signs in the rows being read, which may be colons.
	ratios: Vec<Diagnostic>,
	/// Where the signs of less-than are that open an angle bracket. See [`Parser::pair_angles`].
	angles: HashSet<usize>,
}

impl<'a> Parser<'a> {
	/// For `cells`, which are some of those of `text`. In a work that is all in grade 1, `always_grade1` is true.
	fn new(text: &'a str, cells: Cells, sink: Sink<'a>, always_grade1: bool) -> Parser<'a> {
		let mut parser = Parser {
			text,
			cells,
			sink,
			areas: &[],
			base: 0,
			spaces: None,
			collects: false,
			gaps: Vec::new(),
			pos: 0,
			primes: None,
			open: Vec::new(),
			always_grade1,
			passage: None,
			word: false,
			numeric: false,
			symbol: false,
			capitals: Capitals::Off,
			only_brackets: true,
			letter_end: None,
			sealed: None,
			placed: None,
			seen_word: false,
			scripts: 0,
			alone_until: None,
			ratios: Vec::new(),
			angles: HashSet::new(),
		};
		parser.angles = parser.pair_angles();
		parser
	}

	fn cell(&self, i: usize) -> Option<Cell> {
		self.cells.get(i).and_then(|c| c.0)
	}

	fn at(&self, i: usize, cell: Cell) -> bool {
		self.cell(i) == Some(cell)
	}

	/// The source text of the cells from `from` up to `to`.
	fn span(&self, from: usize, to: usize) -> Span {
		let end = self.cells.last().map_or(0, |c| c.1.end);
		let start = self.cells.get(from).map_or(end, |c| c.1.start);
		let end = if to > from { self.cells.get(to - 1).map_or(end, |c| c.1.end) } else { start };
		Span::new(start, end)
	}

	fn here(&self) -> usize {
		self.span(self.pos, self.pos).start
	}

	/// Claims the next `count` cells for `node`.
	fn take(&mut self, count: usize, node: NodeId, part: Part, label: &'static str) -> Span {
		let to = (self.pos + count).min(self.cells.len());
		let span = self.span(self.pos, to);
		self.sink.seg(span, node, part, label);
		self.pos = to;
		span
	}

	fn matches(&self, i: usize, braille: &str) -> bool {
		braille.chars().enumerate().all(|(k, c)| self.cell(i + k).is_some_and(|cell| Some(cell) == Cell::from_ascii(c)))
	}

	/// The longest sign of `table` spelled by the cells at `i`. The order of the table does not matter.
	fn sign_at(&self, i: usize, table: &'static [Sign]) -> Option<&'static Sign> {
		crate::braille::longest_sign_at(table, |j| self.cell(j), i)
	}

	/// The end of the run of letter cells that begins at `i`.
	fn letters_end(&self, mut i: usize) -> usize {
		while self.cell(i).and_then(cell_letter).is_some() {
			i += 1;
		}
		i
	}

	fn letters_at(&self, from: usize, to: usize) -> String {
		(from..to).filter_map(|i| self.cell(i).and_then(cell_letter)).collect()
	}

	fn in_grade1(&self) -> bool {
		self.always_grade1 || self.passage.is_some() || self.word || self.numeric || self.symbol
	}

	/// Notes that the symbol at `pos` is being read, and says whether grade 1 mode is in effect for it.
	fn begin_symbol(&mut self) -> bool {
		let grade1 = self.in_grade1();
		self.symbol = false;
		self.only_brackets = false;
		grade1
	}

	/// True if `node` is a row of primes and nothing else, as [`is_primes`] says.
	fn only_primes(&self, node: &Node) -> bool {
		match (self.primes, node.row_items()) {
			(Some((id, len)), Some(items)) if id == node.id && len == items.len() => true,
			_ => is_primes(node),
		}
	}

	/// True if the cell at `pos` has a Latin letter right before and right after it. Only there can it be one of the groupsigns `ea`, `ff`, and `gg` (RUEB 10.6.5).
	fn between_letters(&self) -> bool {
		self.letter_end == Some(self.pos) && self.cell(self.pos + 1).and_then(cell_letter).is_some()
	}

	/// Reports a symbol read outside grade 1 mode that is also a contraction.
	fn needs_grade1(&mut self, grade1: bool, span: Span, what: &str, contraction: &str) {
		if !grade1 {
			let message = format!(
				"read as {what}, but without a grade 1 indicator these cells are the contraction {contraction} (RUEB 5.1)",
				contraction = quote(contraction)
			);
			self.sink.diag(DiagnosticCode::MissingIndicator, span, message);
		}
	}

	/// RUEB 8.4.2: anything but a letter ends the effect of a capitalised word indicator.
	fn settle_capitals(&mut self) {
		let letter = self.cell(self.pos).is_some_and(|c| cell_letter(c).is_some() || c == ueb::CAPITAL)
			|| (self.at(self.pos, ueb::DOTS46) && self.cell(self.pos + 1).and_then(|c| cell_greek(c, true)).is_some());
		if self.capitals == Capitals::Word && !letter {
			self.capitals = Capitals::Off;
		}
	}

	/// Keeps the next `count` cells as a node that stands for itself only.
	fn unknown(&mut self, count: usize, code: DiagnosticCode, message: String) -> Node {
		let id = self.sink.fresh();
		let span = self.take(count, id, Part::Atom, "unknown braille");
		let text = self.text.get(span.start..span.end).unwrap_or_default().to_string();
		self.sink.diag_full(Diagnostic::new(code, span, message).with_node(id));
		self.sink.node_with(id, NodeKind::Unknown { notation: Notation::Ueb, text }, span)
	}

	fn operator(&mut self, count: usize, print: &str, label: &'static str) -> Node {
		let id = self.sink.fresh();
		let span = self.take(count, id, Part::Atom, label);
		self.sink.node_with(id, NodeKind::Operator(print.to_string()), span)
	}

	/// Reads the indicators that stand for nothing themselves: those that set or end grade 1 mode and those that end capitals mode.
	fn indicators(&mut self, owner: NodeId) {
		loop {
			if self.at(self.pos, ueb::CAPITAL) && self.at(self.pos + 1, ueb::TERMINATOR) {
				let span = self.take(2, owner, Part::Extra, "capitals terminator");
				if self.capitals == Capitals::Off {
					let message = "a capitals terminator with no capitals mode to end";
					self.sink.diag(DiagnosticCode::MisplacedIndicator, span, message);
				}
				self.capitals = Capitals::Off;
				continue;
			}
			if !self.at(self.pos, ueb::GRADE1) {
				return;
			}
			if self.at(self.pos + 1, ueb::TERMINATOR) {
				let span = self.take(2, owner, Part::Extra, "grade 1 terminator");
				if self.passage.is_none() && !self.word && !self.numeric {
					let message = "a grade 1 terminator with no grade 1 mode to end";
					self.sink.diag(DiagnosticCode::MisplacedIndicator, span, message);
				}
				(self.passage, self.word, self.numeric, self.symbol) = (None, false, false, false);
				continue;
			}
			let count = (0..3).take_while(|&k| self.at(self.pos + k, ueb::GRADE1)).count();
			let span = match count {
				3 => {
					let span = self.take(3, owner, Part::Extra, "grade 1 passage indicator");
					self.passage = Some(span);
					span
				}
				2 => {
					self.word = true;
					self.take(2, owner, Part::Extra, "grade 1 word indicator")
				}
				_ => {
					self.symbol = true;
					self.take(1, owner, Part::Extra, "grade 1 symbol indicator")
				}
			};
			if self.pos >= self.cells.len() {
				let message = "a grade 1 indicator with nothing after it yet";
				self.sink.diag(DiagnosticCode::PartialToken, span, message);
			} else if self.at(self.pos, Cell::BLANK) && count < 3 {
				self.symbol = false;
				let message = "a grade 1 indicator before a space applies to nothing";
				self.sink.diag(DiagnosticCode::MisplacedIndicator, span, message);
			}
		}
	}

	fn close_at(&self, i: usize) -> Option<(Close, usize)> {
		let cell = self.cell(i)?;
		if cell == ueb::FRACTION_CLOSE {
			Some((Close::Fraction, 1))
		} else if cell == ueb::RADICAL_CLOSE {
			Some((Close::Radical, 1))
		} else if cell == ueb::GROUPING_CLOSE {
			Some((Close::Grouping, 1))
		} else if self.matches(i, "./") {
			Some((Close::FractionLine, 2))
		} else if self.matches(i, BAR.braille) {
			Some((Close::Bar, 2))
		} else {
			let sign = self.sign_at(i, BRACKETS).filter(|s| sym::is_close_delimiter(s.print))?;
			// The closing angle bracket is the greater-than sign, which closes only an angle bracket, and only with no space before it.
			if sign.print == sym::CLOSE_ANGLE && !(self.open.contains(&Open::Angle) && self.angle_closes(i)) {
				return None;
			}
			Some((Close::Bracket(sign), 2))
		}
	}

	/// Whether `close` ends the row of `items` being read, because it closes what that row is in or something further out.
	fn ends_row(&self, close: Close, items: &[Node]) -> bool {
		let is_open = |open: Open| self.open.contains(&open);
		match close {
			Close::FractionLine => {
				// A line closes the innermost fraction's numerator, and nothing if that fraction has its line already.
				let fraction = self.open.iter().rev().find(|o| matches!(o, Open::Numerator | Open::Denominator));
				fraction == Some(&Open::Numerator)
			}
			Close::Fraction => is_open(Open::Numerator) || is_open(Open::Denominator),
			Close::Radical => is_open(Open::Radical),
			Close::Grouping => is_open(Open::Grouping) || is_open(Open::Script),
			Close::Bracket(_) => is_open(Open::Bracket) || is_open(Open::Angle),
			Close::Bar => self.open.last() == Some(&Open::Bar) && ends_operand(items),
		}
	}

	/// Reads items up to the end, or up to a closing sign for something that is open.
	fn row(&mut self, owner: NodeId, depth: usize) -> Vec<Node> {
		let mut items: Vec<Node> = Vec::new();
		// Spaces since the last item, if they may mean something.
		let mut space: Option<Span> = None;
		let mut after_space = false;
		let ratios = self.ratios.len();
		let collects = std::mem::take(&mut self.collects);
		let mut gaps = Vec::new();
		// Where the last space is, and its segment.
		let mut blank: Option<(usize, usize)> = None;
		self.sealed = None;
		loop {
			self.indicators(owner);
			if let Some(area) = self.area_here() {
				self.table(&mut items, area, depth);
				(space, blank, after_space) = (None, None, false);
				continue;
			}
			if self.pos >= self.cells.len() {
				break;
			}
			self.settle_capitals();
			if self.at(self.pos, Cell::BLANK) {
				let count = (self.pos..self.cells.len()).take_while(|&i| self.at(i, Cell::BLANK)).count();
				blank = Some((self.pos, self.sink.mark()));
				let span = self.take(count, owner, Part::Extra, "space");
				(self.word, self.numeric, self.only_brackets) = (false, false, true);
				after_space = true;
				if items.last().is_some_and(|last| !goes_with_space(last)) {
					space = Some(span);
				}
				continue;
			}
			if self.such_that(&items, after_space) {
				self.begin_symbol();
				items.push(self.operator(2, sym::SUCH_THAT, ueb::SUCH_THAT.name));
				(space, after_space) = (None, false);
				continue;
			}
			if self.contracted_name().is_none()
				&& self.contracted_word().is_none()
				&& let Some((close, count)) = self.close_at(self.pos)
			{
				if self.ends_row(close, &items) {
					break;
				}
				if close != Close::Bar {
					let stray = self.stray(close, count);
					items.push(stray);
					(space, after_space) = (None, false);
					continue;
				}
			}
			let before = items.len();
			let mut spaced_word = items.last().is_some_and(ends_in_text);
			if let Some(word) = self.word_at(&items, space.is_some()) {
				self.word(&mut items, space.is_some(), word);
				spaced_word = true;
			} else if self.full_stop_after_word(&mut items) {
				spaced_word = true;
			} else if self.at(self.pos, ueb::SUBSCRIPT) || self.at(self.pos, ueb::SUPERSCRIPT) {
				self.script(&mut items, after_space, depth);
			} else if self.at(self.pos, ueb::JUXTAPOSED) {
				self.stack(&mut items, after_space, depth);
			} else if self.at(self.pos, ueb::PRIME) {
				self.prime(&mut items, after_space, depth);
			} else if self.matches(self.pos, ueb::DEGREE.braille) {
				self.degree(&mut items, after_space, depth);
			} else if self.modifies_at(self.pos) {
				self.modifier(&mut items, after_space, depth);
			} else if self.at(self.pos, ueb::GROUPING_OPEN) {
				self.grouped_base(&mut items, owner, depth);
			} else {
				self.symbols(&mut items, owner, depth, false);
			}
			if let Some((at, segment)) = blank.take()
				&& let Some(last) = before.checked_sub(1)
			{
				match self.space_between(items.get(last), items.get(before), spaced_word) {
					Between::Nothing => {
						if let Some(spaces) = self.spaces.as_mut().filter(|_| self.open.is_empty()) {
							spaces.loose.push(at);
						}
						if collects {
							gaps.push(Gap { items: before, segment });
						}
					}
					between => {
						if let Some(spaces) = self.spaces.as_mut().filter(|_| self.open.is_empty()) {
							match between {
								Between::Word => spaces.by_word.push(at),
								Between::Either => spaces.doubtful.push(at),
								_ => {}
							}
						}
					}
				}
			}
			// A line break where no space belongs is where a long expression was run over onto the next line.
			if let Some(span) = space.take().filter(|span| !self.text[span.start..span.end].contains('\n'))
				&& !spaced_word
				&& !before.checked_sub(1).is_some_and(|last| closes_quotation(&items[last]))
				&& items.get(before).is_some_and(|item| !goes_with_space(item))
			{
				self.sink.diag(
					DiagnosticCode::SignificantSpace,
					span,
					"only the spaces around signs of operation and comparison, after commas, and beside words, function \
					 names, and ellipses are understood; this one was passed over",
				);
			}
			after_space = false;
		}
		self.sealed = None;
		if collects {
			self.gaps = gaps;
		}
		// In a proportion they can be nothing else.
		let doubtful = self.ratios.split_off(ratios);
		if !items.iter().any(|item| matches!(&item.kind, NodeKind::Operator(op) if op == sym::PROPORTION)) {
			doubtful.into_iter().for_each(|diagnostic| self.sink.diag_full(diagnostic));
		}
		items
	}

	/// True if the input, or the passage it is in, ends at `i`.
	fn ends_at(&self, i: usize) -> bool {
		i >= self.cells.len() || (self.at(i, ueb::GRADE1) && self.at(i + 1, ueb::TERMINATOR))
	}

	fn stray(&mut self, close: Close, count: usize) -> Node {
		let grade1 = self.begin_symbol();
		let (what, contraction) = match close {
			Close::Bracket(sign) => {
				let node = self.operator(count, sign.print, sign.name);
				let message = format!("{} closes nothing", quote(sign.print));
				let span = self.sink.span(node.id);
				self.sink.diag_full(Diagnostic::new(DiagnosticCode::UnmatchedClose, span, message).with_node(node.id));
				return node;
			}
			Close::FractionLine => ("fraction line", None),
			Close::Fraction => ("closing fraction indicator", Some("with")),
			Close::Radical => ("close radical", Some("ing")),
			Close::Grouping => ("closing braille grouping indicator", Some("ar")),
			Close::Bar => unreachable!("a bar that does not close opens"),
		};
		match contraction {
			Some(contraction) if !grade1 => {
				let message = format!(
					"the contraction {contraction} is not supported; only mathematics is read",
					contraction = quote(contraction)
				);
				self.unknown(count, DiagnosticCode::UnsupportedConstruct, message)
			}
			_ => {
				let message = format!("a {what} with nothing open for it to belong to");
				self.unknown(count, DiagnosticCode::UnmatchedClose, message)
			}
		}
	}

	fn too_deep(&mut self, count: usize) -> Node {
		let message = "this is nested too deeply; its opening sign was kept as unparsed braille".to_string();
		self.unknown(count, DiagnosticCode::NestingTooDeep, message)
	}

	/// Reads the symbol at `pos`, which is not a closing sign for anything open, a level indicator, or a prime. Adds one item or, for letters side by side, several. With `one`, only ever adds one.
	fn symbols(&mut self, items: &mut Vec<Node>, owner: NodeId, depth: usize, one: bool) {
		let Some(cell) = self.cell(self.pos) else {
			let count = self.cells[self.pos..].iter().take_while(|c| c.0.is_none()).count();
			self.begin_symbol();
			let message = "this is not a six-dot braille cell".to_string();
			items.push(self.unknown(count, DiagnosticCode::InvalidCharacter, message));
			return;
		};
		// A typeform word indicator is read before a numeral only.
		if let Some((face, count)) = ueb::TYPEFORMS.iter().find_map(|&(face, _, _)| {
			let prefix = ueb::typeform_prefix(face);
			let end = self.pos + prefix.len();
			let count = prefix.len() + 1;
			(self.matches(self.pos, prefix)
				&& self.matches(end, ueb::TYPEFORM_WORD)
				&& self.cell(self.pos + count) == Some(ueb::NUMERIC))
			.then_some((face, count))
		}) {
			return self.styled_numeral(items, owner, depth, face, count);
		}
		if let Some(&(face, braille, label)) =
			ueb::TYPEFORMS.iter().find(|(_, braille, _)| self.matches(self.pos, braille))
		{
			return self.styled(items, owner, depth, face, braille.len(), label);
		}
		if !one && let Some((name, count)) = self.contracted_name() {
			self.begin_symbol();
			items.push(self.function_name(name, count));
		} else if cell_letter(cell).is_some() {
			self.letters(items, one);
		} else if let Some(sign) = [&INFINITY, &EMPTY_SET, &ueb::PARTIAL, &ueb::NABLA, &ueb::ANGLE]
			.into_iter()
			.chain(&ueb::CURRENCY)
			.find(|sign| self.matches(self.pos, sign.braille))
		{
			self.begin_symbol();
			items.push(self.sign_identifier(sign, sign.braille.len()));
		} else if self.matches(self.pos, ueb::CONTOUR_INTEGRAL.braille) {
			self.begin_symbol();
			let sign = &ueb::CONTOUR_INTEGRAL;
			items.push(self.operator(sign.braille.len(), sign.print, sign.name));
		} else if let Some(sign) = self.sign_at(self.pos, ueb::CIRCLED) {
			items.push(self.shape(sign));
		} else if let Some(sign) = self.sign_at(self.pos, ueb::SHAPES).filter(|_| self.shape_ends()) {
			items.push(self.shape(sign));
		} else if self.matches(self.pos, ueb::PERCENT.braille) {
			self.begin_symbol();
			items.push(self.operator(2, sym::PERCENT, ueb::PERCENT.name));
		} else if cell == ueb::INTEGRAL {
			let most = if one { 1 } else { 3 };
			let count = (0..most).take_while(|&k| self.at(self.pos + k, ueb::INTEGRAL)).count();
			let grade1 = self.begin_symbol();
			let (print, label) = match count {
				1 => (sym::INTEGRAL, "integral sign"),
				2 => (sym::DOUBLE_INTEGRAL, "double integral sign"),
				_ => (sym::TRIPLE_INTEGRAL, "triple integral sign"),
			};
			let node = self.operator(count, print, label);
			self.needs_grade1(grade1, self.sink.span(node.id), "an integral sign", "the");
			items.push(node);
		} else if let Some(sign) = self.sign_at(self.pos, SIGNS).filter(|_| cell == ueb::NUMERIC) {
			items.push(self.sign(sign));
		} else if cell == ueb::NUMERIC {
			items.push(self.number());
		} else if cell == ueb::FRACTION_OPEN {
			items.push(self.fraction(depth));
		} else if cell == ueb::RADICAL_OPEN {
			items.push(self.radical(depth));
		} else if let Some(sign) = self
			.sign_at(self.pos, BRACKETS)
			.filter(|s| sym::is_open_delimiter(s.print) && (s.print != sym::OPEN_ANGLE || self.angle_opens(self.pos)))
		{
			items.push(self.bracket(sign, depth));
		} else if self.matches(self.pos, BAR.braille) {
			self.bar(items, depth, one);
		} else if let Some(sign) = self.sign_at(self.pos, SIGNS) {
			items.push(self.sign(sign));
		} else if self.matches(self.pos, ueb::BLANK_LINE.braille) {
			self.begin_symbol();
			items.push(self.operator(2, sym::BLANK, ueb::BLANK_LINE.name));
		} else if cell == ueb::DOTS46 {
			items.push(self.greek(1, false));
		} else if let Some(mark) = self.quotation_mark() {
			items.push(mark);
		} else if let Some(sign) = self.sign_at(self.pos, DASHES) {
			self.begin_symbol();
			items.push(self.operator(sign.braille.len(), sign.print, sign.name));
			// RUEB 2.6.1 and 6.5.1.
			(self.numeric, self.only_brackets) = (false, true);
		} else if cell == ueb::CAPITAL {
			self.capital(items, owner, one);
		} else if cell == ueb::FACTORIAL {
			let between = self.between_letters();
			let grade1 = self.begin_symbol() || !between;
			items.push(self.operator(1, sym::FACTORIAL, "factorial sign"));
			self.needs_grade1(grade1, self.span(self.pos - 1, self.pos), "a factorial sign", "ff");
		} else if cell == ueb::COMMA {
			let between = self.between_letters();
			let grade1 = self.begin_symbol() || !between;
			items.push(self.operator(1, sym::COMMA, "comma"));
			self.needs_grade1(grade1, self.span(self.pos - 1, self.pos), "a comma", "ea");
		} else if self.matches(self.pos, "444") {
			self.begin_symbol();
			items.push(self.operator(3, sym::ELLIPSIS, "ellipsis"));
		} else if let Some(sign) = self.sign_at(self.pos, PUNCTUATION)
			&& (cell != ueb::QUOTE || !self.only_brackets || self.in_grade1())
		{
			let mark = self.punctuation(sign, items);
			items.push(mark);
		} else if cell == ueb::HYPHEN {
			// GTM 3.3 lets it stand for a minus sign too, but not next to words, where print shows which is which.
			let between = items.last().is_some_and(is_quantity)
				&& (self.at(self.pos + 1, ueb::NUMERIC) || self.cell(self.pos + 1) == Some(Cell::ascii(b'@')));
			if between && (self.seen_word || self.words_follow(self.pos + 1)) {
				self.begin_symbol();
				self.numeric = false;
				items.push(self.operator(1, sym::HYPHEN, "hyphen"));
				return;
			}
			// GTM 3.2.1. A hyphen also ends the grade 1 mode that a numeral sets (RUEB 6.5.1).
			self.begin_symbol();
			self.numeric = false;
			items.push(self.operator(1, sym::MINUS, "hyphen"));
			let span = self.span(self.pos - 1, self.pos);
			let diagnostic = Diagnostic::new(DiagnosticCode::AmbiguousSymbol, span, "a hyphen, read as a minus sign")
				.with_alternatives(&["a hyphen"]);
			self.sink.diag_full(diagnostic);
		} else {
			items.push(self.unsupported());
		}
	}
}

/// True for a numeral, a fraction, or a numeral with a script or a percent sign on it.
fn is_quantity(item: &Node) -> bool {
	match &item.kind {
		NodeKind::Number(_) | NodeKind::Fraction { .. } => true,
		NodeKind::Operator(op) => op == sym::PERCENT,
		NodeKind::Scripts { base, .. } => matches!(base.kind, NodeKind::Number(_)),
		_ => false,
	}
}

fn opens_quotation(item: &Node) -> bool {
	matches!(&item.kind, NodeKind::Operator(op) if operator_class(op) == OperatorClass::OpenQuote)
}

fn closes_quotation(item: &Node) -> bool {
	matches!(&item.kind, NodeKind::Operator(op) if operator_class(op) == OperatorClass::CloseQuote)
}

/// True if a space beside `item` is one that UEB puts there: beside a sign of comparison or operation (GTM 3.1), after a comma, or beside a function name (GTM 9.3) or an ellipsis. The example in GTM 11.5.5 has one before a quantifier, as its print does.
fn goes_with_space(item: &Node) -> bool {
	match &item.kind {
		NodeKind::Operator(op) => {
			op == sym::QUESTION
				|| matches!(
					operator_class(op),
					OperatorClass::Sign
						| OperatorClass::Operation
						| OperatorClass::Comparison
						| OperatorClass::Separator
						| OperatorClass::OpenQuote
						| OperatorClass::Prefix
						| OperatorClass::Ellipsis
				)
		}
		NodeKind::Modified { base, .. } => goes_with_space(base),
		// GTM 14.1.1 has a shape with a space after it.
		NodeKind::Identifier(text) if sym::is_shape(text) => true,
		_ => is_function_base(item),
	}
}
