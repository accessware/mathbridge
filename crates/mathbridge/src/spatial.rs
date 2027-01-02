//! Tables in braille, which takes up several lines for one.
//!
//! Both codes lay a table out alike (Nemeth Rules 19.6 and 25.8, GTM 15.1 to 15.3). Each row is on a line of its own, between enlarged grouping signs that are repeated on every line and stand exactly under each other. The cells of a column begin under each other, with a column of blank cells between two columns. Whatever else is in the expression goes on the first of the lines.
//!
//! The text of a table is therefore not in one piece: the second row of one matrix comes after the first row of the matrix to the right of it. Everything else in a parser or a renderer goes from left to right, and can go on doing so, because this module comes before the one and after the other.
//!
//! * [`find`] puts the cells of an input in an order in which each table is in one piece, row after row, and the rest of its line comes after it. The parser reads that text. [`Found::restore`] then puts what it says about places in the text back to where they are in the input. Every cell of the input is in the new text once, so none is lost.
//! * [`lay_out`] takes what a renderer wrote for the line and for each cell, and puts it on lines.
//!
//! What is an enlarged sign, and which spaces belong to an entry and do not divide two columns, only the codes know: see [`divide`].

mod read;

use std::{borrow::Cow, collections::HashMap, ops::Range};

pub(crate) use read::{Gap, TableReader, one_row};

use crate::{
	Parsed, Rendered, Tables,
	braille::Cell,
	diag::{Diagnostic, DiagnosticCode},
	map::{Part, Segment},
	sink::Writer,
	symbols::{self as sym, OperatorClass, operator_class},
	text::Span,
	tree::{Align, Column, Node, NodeId, NodeKind, are_aligned_equations},
};

/// The cells of an input, each with its place.
pub(crate) type Cells = Vec<(Option<Cell>, Span)>;

/// An enlarged grouping sign.
#[derive(Clone, Copy)]
pub(crate) struct Enlarged {
	/// How many cells it is.
	pub cells: usize,
	pub print: &'static str,
	pub name: &'static str,
	pub side: Side,
	/// It begins with the cell of a comma, and could be one before a sign of ordinary size.
	pub like_comma: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Side {
	Left,
	Right,
	/// A bar, which is the same on both sides.
	Either,
}

/// One row of a table, in cells of [`Found::cells`].
pub(crate) struct Line {
	/// The line break and the blank cells before it. Empty for the first row.
	pub lead: Range<usize>,
	pub open: Range<usize>,
	pub content: Range<usize>,
	pub close: Option<(Range<usize>, Enlarged)>,
	/// Blank cells at the end of the line.
	pub tail: Range<usize>,
}

/// A table, in cells of [`Found::cells`].
pub(crate) struct Area {
	pub open: Enlarged,
	pub lines: Vec<Line>,
	pub start: usize,
	pub end: usize,
	/// The signs of its rows are not under each other.
	pub askew: bool,
}

/// An input with tables in it, put in order.
pub(crate) struct Found {
	pub text: String,
	pub cells: Cells,
	/// In the order of the text.
	pub areas: Vec<Area>,
	/// What stands beside a table and not on its first line.
	pub strays: Vec<Range<usize>>,
	pieces: Vec<Piece>,
}

/// A stretch of the input that is in one piece in the text that is read.
struct Piece {
	/// Where it begins there.
	at: usize,
	/// Where it is in the input.
	span: Span,
}

/// A table on the line being looked at, in cells of the input.
struct Draft {
	open: Enlarged,
	/// Where the sign that opens each row is.
	rows: Vec<usize>,
	askew: bool,
}

/// An enlarged sign that can open a row, and the one that closes it.
struct Opening {
	sign: Enlarged,
	close: Option<(usize, Enlarged)>,
}

/// Every enlarged sign on the lines that can open a row. `sign_at` gives the sign that begins at a cell, if one does; what it gives can depend on the sign that is open.
fn openings(
	lines: &[Range<usize>],
	sign_at: &dyn Fn(usize, Option<&Enlarged>) -> Option<Enlarged>,
) -> HashMap<usize, Opening> {
	let mut found: HashMap<usize, Opening> = HashMap::new();
	for line in lines {
		let mut open: Vec<(usize, Enlarged)> = Vec::new();
		let mut i = line.start;
		while i < line.end {
			let Some(sign) = sign_at(i, open.last().map(|(_, sign)| sign)).filter(|sign| i + sign.cells <= line.end)
			else {
				i += 1;
				continue;
			};
			let closes = match sign.side {
				Side::Left => false,
				Side::Right => open.iter().any(|(_, open)| open.side == Side::Left),
				Side::Either => open.last().is_some_and(|(_, open)| open.print == sign.print),
			};
			if closes {
				while let Some((at, opened)) = open.pop() {
					if sign.side == Side::Either || opened.side == Side::Left {
						if let Some(opening) = found.get_mut(&at) {
							opening.close = Some((i, sign));
						}
						break;
					}
				}
			} else if sign.side != Side::Right {
				found.insert(i, Opening { sign, close: None });
				open.push((i, sign));
			}
			i += sign.cells;
		}
	}
	found
}

/// Finds the tables in `cells`, which are those of `input`, and puts the cells in order. `None` if there are none.
pub(crate) fn find(
	input: &str,
	cells: &Cells,
	sign_at: &dyn Fn(usize, Option<&Enlarged>) -> Option<Enlarged>,
) -> Option<Found> {
	let blank = |i: usize| cells[i].0 == Some(Cell::BLANK);
	let mut lines: Vec<Range<usize>> = Vec::new();
	let mut start = 0;
	for (i, (_, span)) in cells.iter().enumerate() {
		if input[span.start..span.end].ends_with('\n') {
			lines.push(start..i);
			start = i + 1;
		}
	}
	lines.push(start..cells.len());
	let openings = openings(&lines, sign_at);
	if openings.is_empty() {
		return None;
	}
	let end_of = |at: usize, line: &Range<usize>| {
		openings[&at].close.as_ref().map_or(line.end, |(close, sign)| close + sign.cells)
	};
	let opens = |at: usize, sign: &Enlarged| openings.get(&at).is_some_and(|other| other.sign.print == sign.print);

	let mut order: Vec<usize> = Vec::with_capacity(cells.len());
	let (mut areas, mut strays) = (Vec::new(), Vec::new());
	let mut put = |range: Range<usize>| {
		let from = order.len();
		order.extend(range);
		from..order.len()
	};
	// How much of each line has been put in order.
	let mut used: Vec<usize> = lines.iter().map(|line| line.start).collect();
	let mut first = 0;
	while first < lines.len() {
		let line = lines[first].clone();
		let mut drafts: Vec<Draft> = Vec::new();
		let mut i = line.start;
		let mut after_table = false;
		while i < line.end {
			let Some(opening) = openings.get(&i) else {
				(i, after_table) = (i + 1, false);
				continue;
			};
			let column = i - line.start;
			let under = lines[first + 1..]
				.iter()
				.map_while(|line| {
					let at = line.start + column;
					(at < line.end && opens(at, &opening.sign)).then_some(at)
				})
				.collect::<Vec<_>>();
			// A comma may come straight before a bracket of ordinary size. What an enlarged one stands after shows which it is, if it is not closed and has nothing under it.
			let free = !opening.sign.like_comma || i == line.start || blank(i - 1) || after_table;
			if under.is_empty() && opening.close.is_none() && !free {
				(i, after_table) = (i + 1, false);
				continue;
			}
			drafts.push(Draft { open: opening.sign, rows: [i].into_iter().chain(under).collect(), askew: false });
			(i, after_table) = (end_of(i, &line), true);
		}
		if let [Draft { open, rows, askew }] = drafts.as_mut_slice()
			&& rows.len() == 1
		{
			// Typed without regard to what is above, as is easily done where the lines cannot be felt together.
			for line in &lines[first + 1..] {
				let Some(at) = line.clone().find(|&at| !blank(at)).filter(|at| opens(*at, open)) else { break };
				rows.push(at);
				*askew = true;
			}
		}
		let height = drafts.iter().map(|draft| draft.rows.len()).max().unwrap_or(1);
		// The last table that has a row on each of the lines.
		let mut last = vec![0; height];
		for (k, draft) in drafts.iter().enumerate() {
			last[..draft.rows.len()].fill(k);
		}
		let mut beside: Vec<Vec<Range<usize>>> = vec![Vec::new(); height];
		for (k, draft) in drafts.iter().enumerate() {
			put(used[first]..draft.rows[0]);
			let start = put(0..0).start;
			let mut parts = Vec::with_capacity(draft.rows.len());
			for (row, &at) in draft.rows.iter().enumerate() {
				let index = first + row;
				let line = &lines[index];
				let mut lead = put(0..0);
				if row > 0 {
					if used[index] == line.start {
						lead.end = put(line.start - 1..line.start).end;
					}
					let before = used[index]..at;
					if before.clone().all(blank) {
						lead.end = put(before).end;
					} else {
						beside[row].push(before);
					}
				}
				let open = put(at..at + draft.open.cells);
				let close = openings[&at].close;
				let content = put(at + draft.open.cells..close.map_or(line.end, |(close, _)| close));
				used[index] = end_of(at, line);
				let mut part = Line { lead, open, content, close: None, tail: put(0..0) };
				if row > 0 {
					part.close = close.map(|(at, sign)| (put(at..at + sign.cells), sign));
					part.tail = put(0..0);
					if last[row] == k && (used[index]..line.end).all(blank) {
						part.tail = put(used[index]..line.end);
						used[index] = line.end;
					}
				}
				parts.push(part);
			}
			parts[0].close = openings[&draft.rows[0]].close.map(|(at, sign)| (put(at..at + sign.cells), sign));
			let end = put(0..0).end;
			areas.push(Area { open: draft.open, lines: parts, start, end, askew: draft.askew });
		}
		put(used[first]..line.end);
		for (row, beside) in beside.iter_mut().enumerate().skip(1) {
			let index = first + row;
			if used[index] < lines[index].end {
				beside.push(used[index]..lines[index].end);
			}
			strays.extend(beside.drain(..).map(&mut put));
		}
		first += height;
		if first < lines.len() {
			put(lines[first].start - 1..lines[first].start);
		}
	}
	if areas.is_empty() {
		return None;
	}

	let mut text = String::with_capacity(input.len());
	let mut moved = Vec::with_capacity(cells.len());
	let mut pieces: Vec<Piece> = Vec::new();
	for i in order {
		let (cell, span) = cells[i];
		let at = text.len();
		text.push_str(&input[span.start..span.end]);
		moved.push((cell, Span::new(at, text.len())));
		match pieces.last_mut() {
			Some(piece) if piece.span.end == span.start => piece.span.end = span.end,
			_ => pieces.push(Piece { at, span }),
		}
	}
	Some(Found { text, cells: moved, areas, strays, pieces })
}

impl Found {
	/// The positions of the pieces that `span` has something of.
	fn pieces_of(&self, span: Span) -> Range<usize> {
		let first = self.pieces.partition_point(|piece| piece.at <= span.start).saturating_sub(1);
		let end = self.pieces.partition_point(|piece| piece.at < span.end).max(first + 1);
		first..end.min(self.pieces.len())
	}

	/// What `span` has of the piece at `index`, in the input.
	fn within(&self, index: usize, span: Span) -> Span {
		let piece = &self.pieces[index];
		let length = piece.span.end - piece.span.start;
		let start = span.start.max(piece.at) - piece.at;
		let end = span.end.min(piece.at + length).max(piece.at) - piece.at;
		Span::new(piece.span.start + start.min(length), piece.span.start + end.max(start).min(length))
	}

	/// Where `span` is in the input. What is between its pieces there is counted in.
	fn place(&self, span: Span) -> Span {
		let found = self.pieces_of(span).map(|index| self.within(index, span));
		found.reduce(|all, next| Span::new(all.start.min(next.start), all.end.max(next.end))).unwrap_or(span)
	}

	/// `parsed`, which was read from [`Found::text`], as a parse of `input`.
	pub(crate) fn restore(&self, mut parsed: Parsed, input: &str) -> Parsed {
		let mut segments = Vec::with_capacity(parsed.segments.len() + self.pieces.len());
		for segment in &parsed.segments {
			for (nth, index) in self.pieces_of(segment.span).enumerate() {
				let part = if nth == 0 { segment.part } else { Part::Extra };
				segments.push(Segment { span: self.within(index, segment.span), part, ..*segment });
			}
		}
		segments.sort_by_key(|segment| segment.span.start);
		parsed.segments = segments;
		parsed.spans.iter_mut().for_each(|span| *span = self.place(*span));
		for span in parsed.diagnostics.iter_mut().filter_map(|diagnostic| diagnostic.span.as_mut()) {
			*span = self.place(*span);
		}
		parsed.diagnostics.sort_by_key(|d| d.span.map_or((usize::MAX, usize::MAX), |s| (s.start, s.end)));
		parsed.source = input.to_string();
		parsed
	}
}

/// What the spaces in a row are, as its code has it.
#[derive(Default)]
pub(crate) struct Spaces {
	/// The cells where a space begins that the code has no use for there, in order.
	pub loose: Vec<usize>,
	/// And those where one begins that is beside a word.
	pub by_word: Vec<usize>,
	/// And those where one begins that the code has a use for, but that could as well be between two entries.
	pub doubtful: Vec<usize>,
}

/// A column of a table as it was read: the cells of a line, from the first after the opening sign, that are in it.
pub(crate) struct Divided {
	pub cells: Range<usize>,
	/// A vertical line comes after it.
	pub rule: bool,
	/// In some rows the space before it belongs to an entry, and in others it does not.
	pub unsure: bool,
}

/// Divides `lines`, the contents of the rows of a table, into columns. There is a column of blank cells between two, but not every one is between two: the spaces around a sign of comparison can come under each other too. `spaces` says what those of a row are for. If `by_word` is true, words belong to what is beside them, as in a definition by cases. `is_rule` is true of a cell that a vertical line is written as.
pub(crate) fn divide(
	lines: &[Range<usize>],
	is_blank: impl Fn(usize) -> bool,
	is_rule: impl Fn(usize) -> bool,
	by_word: bool,
	spaces: impl Fn(usize) -> Spaces,
) -> Vec<Divided> {
	let width = lines.iter().map(Range::len).max().unwrap_or(0);
	let (mut written, mut rules) = (vec![0usize; width], vec![0usize; width]);
	for line in lines {
		for (column, i) in line.clone().enumerate() {
			written[column] += usize::from(!is_blank(i));
			rules[column] += usize::from(is_rule(i));
		}
	}
	// The stretches with no blank column in them, and which of them each column is in.
	let mut stretches: Vec<Range<usize>> = Vec::new();
	let mut stretch_of = vec![0; width];
	for column in (0..width).filter(|&column| written[column] > 0) {
		match stretches.last_mut() {
			Some(stretch) if stretch.end == column => stretch.end += 1,
			_ => stretches.push(column..column + 1),
		}
		stretch_of[column] = stretches.len() - 1;
	}
	if stretches.len() < 2 {
		return vec![Divided { cells: 0..width, rule: false, unsure: false }];
	}
	let is_rule = |k: usize| stretches[k].len() == 1 && rules[stretches[k].start] == lines.len() && !by_word;
	#[derive(Clone, Copy, Default)]
	struct Gap {
		divides: bool,
		joins: bool,
		/// It joins without a doubt in some row.
		certain: bool,
	}
	let mut gaps = vec![Gap::default(); stretches.len() - 1];
	for (row, line) in lines.iter().enumerate() {
		let spaces = spaces(row);
		// The last written cell of the line so far.
		let mut before: Option<usize> = None;
		for (column, _) in line.clone().enumerate().filter(|&(_, i)| !is_blank(i)) {
			if let Some(before) = before.filter(|before| before + 1 < column)
				&& stretch_of[column] == stretch_of[before] + 1
			{
				let at = line.start + before + 1;
				let within = |found: &[usize]| found.binary_search(&at).is_ok();
				// Several blank cells can line up what comes after a sign, as in a system of equations.
				let wide = column - before > 2 && within(&spaces.doubtful);
				let divides = within(&spaces.loose) || (!by_word && (wide || within(&spaces.by_word)));
				let gap = &mut gaps[stretch_of[before]];
				gap.divides |= divides;
				gap.joins |= !divides;
				gap.certain |= !divides && !within(&spaces.doubtful);
			}
			before = Some(column);
		}
	}
	let mut columns: Vec<Divided> = Vec::new();
	let mut from = 0;
	for k in 0..stretches.len() {
		let last = k + 1 == stretches.len();
		let inner = !last && !is_rule(k) && !is_rule(k + 1) && !gaps[k].divides && gaps[k].joins;
		if inner {
			continue;
		}
		let end = if last { width } else { stretches[k + 1].start };
		match columns.last_mut() {
			Some(before) if is_rule(k) && !before.rule && !last => before.rule = true,
			_ => {
				let unsure = k.checked_sub(1).is_some_and(|gap| gaps[gap].divides && gaps[gap].certain);
				columns.push(Divided { cells: from..end, rule: false, unsure });
			}
		}
		from = end;
	}
	columns
}

/// True if each row of `table` says something of its own, as the lines of a definition by cases and the equations of a system do. What the codes say of the entries of a matrix does not hold for them (Nemeth Rule 25.10).
pub(crate) fn are_statements(table: &Node) -> bool {
	let NodeKind::Table { rows, .. } = &table.kind else { return false };
	let compares = |cell: &Node| {
		cell.row_items()
			.into_iter()
			.flatten()
			.any(|item| matches!(&item.kind, NodeKind::Operator(op) if operator_class(op) == OperatorClass::Comparison))
	};
	rows.iter().all(|cells| matches!(cells.as_slice(), [only] if compares(only)))
}

/// True if `node` is a sign that has spaces of its own beside it, whatever is on it.
fn is_spaced(node: &Node) -> bool {
	match &node.kind {
		NodeKind::Operator(op) => {
			matches!(operator_class(op), OperatorClass::Comparison | OperatorClass::Ellipsis | OperatorClass::Separator)
		}
		NodeKind::Scripts { base, .. } | NodeKind::Modified { base, .. } => is_spaced(base),
		_ => false,
	}
}

/// True if `cells` are the entries of a matrix with one row that can be told from each other by the spaces between them alone, with grouping signs of ordinary size around them. A sign that stands at the end of one, or a word, would be taken together with what comes next.
pub(crate) fn stand_apart(cells: &[&[Node]]) -> bool {
	let apart = |items: &[Node]| {
		let (Some(first), Some(last)) = (items.first(), items.last()) else { return false };
		let begins = match &first.kind {
			NodeKind::Operator(op) => op == sym::MINUS && items.len() > 1,
			_ => true,
		};
		let ends = match &last.kind {
			NodeKind::Operator(_) => false,
			NodeKind::Identifier(name) => name.chars().count() == 1,
			_ => true,
		};
		let plain = |item: &Node| match &item.kind {
			NodeKind::Operator(op) => matches!(operator_class(op), OperatorClass::Sign | OperatorClass::Operation),
			// With something on it a sign still has the spaces that it has without.
			NodeKind::Scripts { .. } | NodeKind::Modified { .. } => !is_spaced(item),
			NodeKind::Text(_) | NodeKind::Unknown { .. } | NodeKind::Table { .. } => false,
			_ => true,
		};
		begins && ends && items.iter().all(plain)
	};
	cells.len() > 1 && cells.iter().all(|items| apart(items))
}

/// `table` with those columns put together that braille does not keep apart. In a definition by cases each line is written as it is read, with a comma or a word and a space before the condition (Nemeth Example 26-62, GTM 15.7), and in equations with their signs lined up nothing is between the two sides but the sign. With `cases`, the table is in a brace, or another sign, that is not closed.
pub(crate) fn run_together(table: &Node, cases: bool) -> Cow<'_, Node> {
	let NodeKind::Table { rows, columns, closed } = &table.kind else { return Cow::Borrowed(table) };
	let aligned = are_aligned_equations(columns);
	if columns.len() < 2 || columns.iter().any(|column| column.rule) || !(cases || aligned) {
		return Cow::Borrowed(table);
	}
	let together = if aligned { 2 } else { columns.len() };
	let class = |node: &Node| match &node.kind {
		NodeKind::Operator(op) => Some(operator_class(op)),
		_ => None,
	};
	let text = |node: &Node| matches!(node.kind, NodeKind::Text(_));
	// True if `right` can come straight after `left`, and is not taken for a part of it.
	let follows = |left: &Node, right: &Node| {
		let (Some(left), Some(right)) = (left.row_items(), right.row_items()) else { return false };
		let (Some(left), Some(right)) = (left.last(), right.first()) else { return true };
		let separated = matches!(&left.kind, NodeKind::Operator(op) if op == sym::COMMA || sym::is_punctuation(op));
		if aligned {
			class(right).is_some_and(|class| {
				matches!(class, OperatorClass::Comparison | OperatorClass::Sign | OperatorClass::Operation)
			}) || class(left) == Some(OperatorClass::Comparison)
		} else {
			separated || text(left) || text(right)
		}
	};
	let fits = |cells: &[Node]| {
		cells.chunks(together).all(|group| {
			let written: Vec<&Node> = group.iter().filter(|cell| !cell.is_empty_row()).collect();
			written.windows(2).all(|pair| follows(pair[0], pair[1]))
		})
	};
	if !rows.iter().all(|cells| fits(cells)) {
		return Cow::Borrowed(table);
	}
	let join = |group: &[Node]| {
		let items = group.iter().filter_map(Node::row_items).flatten().cloned().collect();
		Node { id: group[0].id, kind: NodeKind::Row(items) }
	};
	let rows: Vec<Vec<Node>> = rows.iter().map(|cells| cells.chunks(together).map(join).collect()).collect();
	let columns = vec![Column::new(Align::Left); columns.len().div_ceil(together)];
	Cow::Owned(Node { id: table.id, kind: NodeKind::Table { rows, columns, closed: *closed } })
}

/// The tables in `tree` that can be laid out: those that are all there is in a pair of delimiters, and stand on the line itself. In a fraction, in a superscript, or in another table, there is no line for the signs beside them to be on. Each comes with whether no grouping signs are around it but its own.
pub(crate) fn on_the_line(tree: &Node) -> HashMap<NodeId, bool> {
	fn visit(node: &Node, outermost: bool, found: &mut HashMap<NodeId, bool>) {
		match &node.kind {
			NodeKind::Row(items) => items.iter().for_each(|item| visit(item, outermost, found)),
			NodeKind::Group { body, .. } => match body.only_table() {
				Some(table) => {
					found.insert(table.id, outermost);
				}
				None => visit(body, false, found),
			},
			NodeKind::Scripts { base, .. } => visit(base, outermost, found),
			_ => {}
		}
	}
	let mut found = HashMap::new();
	visit(tree, true, &mut found);
	found
}

/// A cell as it was written.
pub(crate) struct Entry {
	pub cell: NodeId,
	pub written: Writer,
	/// How many of its braille cells stand out to the left of the column.
	pub hangs: usize,
	/// The indicator that has to come between it and a sign straight after it, if any does.
	pub returns: Option<String>,
}

/// A table as it was written, to go on the lines.
pub(crate) struct Table {
	pub group: NodeId,
	pub table: NodeId,
	/// Where in the text of the line its first row goes, which is straight after its opening sign.
	pub at: usize,
	/// The signs for the rows after the first, and for the first too if its group is not closed.
	pub open: (String, &'static str),
	pub close: Option<(String, &'static str)>,
	/// The closing sign of the group is in the text of the line.
	pub closed: bool,
	pub rows: Vec<Vec<Entry>>,
	/// Whether a vertical line comes after each column, and how it is written.
	pub rules: Vec<bool>,
	pub rule: String,
	/// What stands for an empty cell, if anything does.
	pub empty: Option<String>,
}

struct Lines {
	lines: Vec<(Writer, usize)>,
	blank: char,
	/// How many blank cells can still be written.
	left: usize,
}

impl Lines {
	/// Fills the line at `index` with blank cells until it is `width` long.
	fn pad(&mut self, index: usize, width: usize, node: NodeId, part: Part, label: &'static str) -> Option<()> {
		let (line, at) = &mut self.lines[index];
		let more = width.saturating_sub(*at);
		self.left = self.left.checked_sub(more)?;
		line.push(&self.blank.to_string().repeat(more), node, part, label);
		*at += more;
		Some(())
	}

	fn put(&mut self, index: usize, text: &str, node: NodeId, part: Part, label: &'static str) {
		let (line, at) = &mut self.lines[index];
		line.push(text, node, part, label);
		*at += text.chars().count();
	}
}

/// How tables are to be written.
pub(crate) enum Plan {
	/// A matrix with one row has grouping signs of ordinary size, and others have enlarged ones.
	Lines,
	/// All have enlarged signs.
	Enlarged,
	LeaveOut(LeftOut),
}

/// Writes with `write`, which says whether any matrix with one row has signs of ordinary size, and gives `None` if the tables take too many lines. `read_back` compares what was written with what was meant. Where the spaces in such a matrix would be read as something else, as in `(5 m)`, it is written once more with enlarged signs, which leave no doubt.
pub(crate) fn write_tables<T>(
	tables: Tables,
	write: impl Fn(Plan) -> Option<(Rendered, T, bool)>,
	read_back: impl Fn(&mut Rendered, T),
) -> Rendered {
	let attempt = |plan| {
		let (rendered, more, ordinary) =
			write(plan).or_else(|| write(Plan::LeaveOut(LeftOut::TooWide))).expect("there is no table in it then");
		let mut rendered = rendered;
		read_back(&mut rendered, more);
		(rendered, ordinary)
	};
	if tables == Tables::LeaveOut {
		return attempt(Plan::LeaveOut(LeftOut::Asked)).0;
	}
	let (rendered, ordinary) = attempt(Plan::Lines);
	let otherwise = |rendered: &Rendered| rendered.diagnostics.iter().any(|d| d.code == DiagnosticCode::ReadOtherwise);
	if ordinary && otherwise(&rendered) { attempt(Plan::Enlarged).0 } else { rendered }
}

/// What a writer says of a table that it leaves out.
pub(crate) enum LeftOut {
	/// The options say so.
	Asked,
	TooWide,
	/// It is inside something that stands on one line.
	NoLines,
	Delimiters,
	Bare,
}

impl LeftOut {
	pub(crate) fn message(&self) -> String {
		let why = match self {
			LeftOut::Asked => "it was left out, as the options say",
			LeftOut::TooWide => "these would be out of all proportion to what is in them; it was left out",
			LeftOut::NoLines => {
				"inside a fraction, a radical, a superscript, or another table there are none to put it on; it was left \
				 out"
			}
			LeftOut::Delimiters => "these delimiters around it are not supported; it was left out",
			LeftOut::Bare => "one with no grouping signs around it is not supported yet; it was left out",
		};
		format!("a table of rows and columns takes several lines of braille, and {why}")
	}
}

/// Puts `tables` into `line`, which is what was written for everything around them. They are in the order in which they come. `last` goes at the end of the last line. `None` if that would take blank cells out of all proportion to what is written, as it can with a table of very many rows at the end of a very long line.
pub(crate) fn lay_out(
	line: Writer,
	tables: Vec<Table>,
	last: Option<(String, &'static str)>,
	blank: char,
	root: NodeId,
) -> Option<Writer> {
	let (text, segments, mut diagnostics) = line.into_parts();
	let written = text.chars().count()
		+ tables.iter().flat_map(|t| t.rows.iter().flatten()).map(|e| e.written.width() + 4).sum::<usize>();
	let mut out = Lines { lines: vec![(Writer::new(), 0)], blank, left: 4096 + 8 * written };
	let mut tables = tables.into_iter().peekable();
	let mut segments = segments.into_iter().peekable();
	loop {
		let at = segments.peek().map_or(text.len(), |segment| segment.span.start);
		if let Some(table) = tables.next_if(|table| table.at <= at) {
			put_table(&mut out, table, &mut diagnostics)?;
			continue;
		}
		let Some(segment) = segments.next() else { break };
		out.put(0, &text[segment.span.start..segment.span.end], segment.node, segment.part, segment.label);
	}
	if let Some((text, label)) = last {
		out.put(out.lines.len() - 1, &text, root, Part::Extra, label);
	}
	let mut whole = Writer::new();
	for (i, (line, _)) in out.lines.into_iter().enumerate() {
		if i > 0 {
			whole.push("\n", root, Part::Extra, "line break");
		}
		diagnostics.extend(whole.append(line));
	}
	diagnostics.into_iter().for_each(|diagnostic| whole.diag_full(diagnostic));
	Some(whole)
}

fn put_table(out: &mut Lines, mut table: Table, diagnostics: &mut Vec<Diagnostic>) -> Option<()> {
	let columns = table.rules.len();
	let sign = table.open.0.chars().count();
	let left = out.lines[0].1 - sign;
	let empty = table.empty.as_deref().map_or(0, |empty| empty.chars().count());
	let count = table.rows.len();
	// In a table that is not finished, the last row stops where it does.
	let stops = |row: usize| !table.closed && table.close.is_some() && row + 1 == count;
	// How far the cells of each column stand out to the left, and how long they are from there.
	let (mut hangs, mut lengths) = (vec![0; columns], vec![0; columns]);
	for (row, cells) in table.rows.iter().enumerate() {
		for column in 0..columns {
			let (hang, length) = match cells.get(column) {
				Some(entry) if entry.written.width() > 0 => (entry.hangs, entry.written.width() - entry.hangs),
				_ if stops(row) => (0, 0),
				_ => (0, empty),
			};
			hangs[column] = hangs[column].max(hang);
			lengths[column] = lengths[column].max(length);
		}
	}
	let mut starts = Vec::with_capacity(columns);
	let mut at = left + sign;
	// An entry that reaches the closing sign may need an indicator before it, and the signs are then one cell further off.
	let widest = lengths.last().copied().unwrap_or(0);
	let reaches = |column: usize, entry: &Entry| {
		column + 1 == columns && entry.written.width() == widest + entry.hangs && table.close.is_some()
	};
	let returning = table.rows.iter().filter_map(|cells| cells.get(columns.checked_sub(1)?));
	let returning = returning.filter(|entry| reaches(columns - 1, entry)).filter_map(|entry| entry.returns.as_ref());
	let more = returning.map(|indicator| indicator.chars().count()).max().unwrap_or(0);
	for column in 0..columns {
		starts.push(at);
		at += hangs[column] + lengths[column] + if table.rules[column] { 3 } else { 1 };
	}
	let end = at - 1 + more;
	let rows = std::mem::take(&mut table.rows);
	for (row, cells) in rows.into_iter().enumerate() {
		let first = cells.first().map_or(table.table, |entry| entry.cell);
		if row > 0 {
			if out.lines.len() == row {
				out.lines.push((Writer::new(), 0));
			}
			out.pad(row, left, table.table, Part::Extra, "space before a row")?;
			out.put(row, &table.open.0, first, Part::Open, table.open.1);
		}
		let stops = !table.closed && table.close.is_some() && row + 1 == count;
		let mut cells = cells.into_iter();
		for column in 0..columns {
			let entry = cells.next();
			if entry.is_none() && (stops || table.empty.is_none()) {
				break;
			}
			let cell = entry.as_ref().map_or(table.table, |entry| entry.cell);
			if column > 0 && table.rules[column - 1] {
				let bar = starts[column] - 2;
				out.pad(row, bar, table.table, Part::Extra, "space")?;
				out.put(row, &table.rule, table.table, Part::Extra, "vertical line");
			}
			let (separates, label) =
				if column > 0 && entry.is_some() { (Part::Open, "column separator") } else { (Part::Extra, "space") };
			match entry {
				Some(entry) if entry.written.width() > 0 => {
					let start = starts[column] + hangs[column] - entry.hangs;
					out.pad(row, start, cell, separates, label)?;
					let returns = entry.returns.clone().filter(|_| !stops && reaches(column, &entry));
					out.lines[row].1 += entry.written.width();
					diagnostics.extend(out.lines[row].0.append(entry.written));
					if let Some(indicator) = returns {
						out.put(row, &indicator, cell, Part::Extra, "baseline indicator");
					}
				}
				entry => {
					diagnostics.extend(entry.map(|entry| entry.written.into_parts().2).into_iter().flatten());
					let more = cells.len() > 0;
					if let Some(empty) = table.empty.as_ref().filter(|_| !stops || more) {
						out.pad(row, starts[column] + hangs[column], cell, separates, label)?;
						out.put(row, empty, cell, Part::Extra, "sign for an empty cell");
					} else if column > 0 && more {
						out.pad(row, starts[column], cell, separates, label)?;
					}
				}
			}
		}
		// The sign that closes the group comes next on the first line.
		if let Some((close, name)) = table.close.as_ref().filter(|_| !stops) {
			out.pad(row, end, table.table, Part::Extra, "space")?;
			if row > 0 || !table.closed {
				out.put(row, close, table.group, Part::Extra, name);
			}
		}
	}
	Some(())
}
