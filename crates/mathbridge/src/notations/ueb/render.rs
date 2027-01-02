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
	spatial::{self, Plan},
	symbols::{
		self as sym, OperatorClass, is_degree, is_function_name, is_grouped_number, is_numeral_start, is_primes,
		leading_primes, operator_class, prime_count, single_char,
	},
	tree::{Node, NodeId, NodeIds, NodeKind, Slot},
	words::{ends_in_text, is_joined},
};

/// An entry of a table, with the cells at its beginning that stand out to the left, and what is known of its tokens.
type Counted = (NodeId, usize, emit::Counted);

/// A table whose entries have been flattened, each on its own.
struct Laid {
	group: NodeId,
	table: NodeId,
	open: (Vec<Cell>, &'static str),
	/// The sign that closes each row, unless the table is a definition by cases, with nothing to close it.
	close: Option<(Vec<Cell>, &'static str)>,
	closed: bool,
	rows: Vec<Vec<(NodeId, Vec<Token>)>>,
	columns: usize,
	/// Each row says something of its own, and is not one of entries.
	statements: bool,
}

pub(super) fn render(tree: &Node, options: &Options) -> Rendered {
	spatial::write_tables(
		options.ueb.tables,
		|plan| write(tree, options, plan),
		|rendered, comparable| {
			if comparable {
				read_back(tree, rendered, options, Notices::Report, super::parser::parse);
			}
		},
	)
}

/// Writes `tree`, and says whether what is read from that can be compared with it. And whether any matrix with one row has grouping signs of ordinary size. `None` if they would take too many lines for what is in them.
fn write(tree: &Node, options: &Options, plan: Plan) -> Option<(Rendered, bool, bool)> {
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
		on_the_line: spatial::on_the_line(tree),
		plan,
		ordinary: false,
		tables: Vec::new(),
	};
	lin.node(&split, 1);
	let Linearizer { tokens, problems, incomplete, tables, ordinary, .. } = lin;
	// A passage ends after the last of what is in it. That is on the first line if anything comes there after the last table with more rows than one (GTM 15.3), and otherwise on the last line (GTM 15.4). With no sign to close it, a table has what comes after it in its first row, and the rows below come last.
	let below = |token: &Token| match token.kind {
		Kind::Table(index) => tables.get(index).filter(|table| table.rows.len() > 1),
		_ => None,
	};
	let last_below = tokens.iter().enumerate().rev().find_map(|(at, token)| Some((at, below(token)?)));
	let ends_below = last_below.is_some_and(|(at, table)| {
		let rest = tokens[at..].iter().filter(|token| !token.cells.is_empty() && token.kind != Kind::Space);
		table.close.is_none() || rest.count() <= usize::from(table.closed)
	});
	let line = emit::count(tokens, options);
	let minus = sign_for(SIGNS, sym::MINUS).map_or_else(Vec::new, |sign| cells(sign.braille));
	let tables: Vec<(Laid, Vec<Vec<Counted>>)> = tables
		.into_iter()
		.map(|mut table| {
			let hanging = !table.statements;
			// GTM 15.2: "minus signs which should be brailled to stand out".
			let hangs = |tokens: &[Token]| {
				let stands_out = hanging && tokens.len() > 1 && tokens[0].cells == minus;
				if stands_out { minus.len() } else { 0 }
			};
			let entry = |(cell, tokens): (NodeId, Vec<Token>)| (cell, hangs(&tokens), emit::count(tokens, options));
			let rows = std::mem::take(&mut table.rows);
			let rows = rows.into_iter().map(|cells| cells.into_iter().map(entry).collect()).collect();
			(table, rows)
		})
		.collect();
	let entries = tables.iter().flat_map(|(_, rows)| rows.iter().flatten()).map(|(_, _, entry)| entry);
	let passage = emit::takes_passage([&line].into_iter().chain(entries), options);
	let mut writer = Writer::new();
	let places = emit(&line, passage, [true, !ends_below], tree.id, options, &mut writer);
	// What was closed for the sake of the display is not the tree that was given, so there is nothing to compare. What could not be written is reported, and is left out of the comparison.
	let comparable = !incomplete || options.ueb.unclosed == Unclosed::AsTyped;
	for (code, node, message) in problems {
		writer.diag(code, node, message);
	}
	if !places.is_empty() {
		let encoding = options.ueb.output;
		let text = |cells: &[Cell]| cells.iter().map(|&cell| encoding.encode(cell)).collect::<String>();
		let written = tables.into_iter().zip(places).map(|((table, rows), (_, at))| {
			let entry = |(cell, hangs, entry): Counted| {
				let mut written = Writer::new();
				emit(&entry, passage, [false, false], cell, options, &mut written);
				spatial::Entry { cell, written, hangs, returns: None }
			};
			spatial::Table {
				group: table.group,
				table: table.table,
				at,
				rows: rows.into_iter().map(|cells| cells.into_iter().map(entry).collect()).collect(),
				open: (text(&table.open.0), table.open.1),
				close: table.close.map(|(cells, name): (Vec<Cell>, _)| (text(&cells), name)),
				closed: table.closed,
				rules: vec![false; table.columns],
				rule: String::new(),
				// GTM 15.4 leaves the cells blank.
				empty: None,
			}
		});
		let (end, label) = emit::PASSAGE_END;
		let last = (passage && ends_below).then(|| (text(&end), label));
		writer = spatial::lay_out(writer, written.collect(), last, encoding.encode(Cell::BLANK), tree.id)?;
	}
	Some((writer.finish(Notation::Ueb), comparable, ordinary))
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
	/// Not a sign: where the rows of the table with this number go, between its enlarged grouping signs.
	Table(usize),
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
