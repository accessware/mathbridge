//! Reading a table that [`find`](super::find) has put in one piece.

use std::ops::Range;

use super::{Area, Line, Side, Spaces, divide, stand_apart};
use crate::{
	diag::{Diagnostic, DiagnosticCode},
	map::Part,
	sink::Sink,
	symbols as sym,
	text::Span,
	tree::{Align, Column, Node, NodeId, NodeKind, fit_columns},
};

/// A parser of braille, as far as a table needs one. The places are those of the cells it is reading.
pub(crate) trait TableReader<'a> {
	/// What to say of rows whose signs are not under each other.
	const ASKEW: &'static str;
	/// What to say of blank cells in place of an entry, if that is not how the code writes an empty one.
	const BLANK_ENTRY: Option<&'static str>;

	fn sink(&mut self) -> &mut Sink<'a>;
	fn span(&self, from: usize, to: usize) -> Span;
	fn is_blank(&self, i: usize) -> bool;
	/// True of a cell that is the vertical line in an augmented matrix.
	fn is_rule(&self, i: usize) -> bool;
	/// True of a cell of a row of dots across all the columns.
	fn is_dot(&self, i: usize) -> bool;
	/// What the spaces in the row at `cells` are, by the cells they begin at.
	fn spaces_in(&self, cells: &Range<usize>) -> Spaces;
	/// True if there is a sign of comparison in `cells`, with a space before it.
	fn says_something(&self, cells: &Range<usize>) -> bool;
	/// The entry at `cells`, which are in one column of one row, as the row `id`. With `statement`, it is a line of a definition by cases, or an equation of a system.
	fn entry(&mut self, cells: Range<usize>, id: NodeId, statement: bool) -> Node;

	fn seg(&mut self, span: Span, node: NodeId, part: Part, label: &'static str) {
		self.sink().seg(span, node, part, label);
	}

	fn node_with(&mut self, id: NodeId, kind: NodeKind, span: Span) -> Node {
		self.sink().node_with(id, kind, span)
	}

	fn node(&mut self, kind: NodeKind, span: Span) -> Node {
		self.sink().node(kind, span)
	}

	/// The table in `area`, in its grouping signs, and the full stop after it, if that is in the table's first row.
	fn read_table(&mut self, area: &Area) -> (Node, Option<Node>) {
		let first = &area.lines[0];
		let (group, table) = (self.sink().fresh(), self.sink().fresh());
		self.seg(self.span(first.open.start, first.open.end), group, Part::Open, area.open.name);

		// A definition by cases, mostly in a brace (but see Nemeth Example 19-33). The first row of a matrix is closed by the time the second is typed.
		let open_ended = area.lines.iter().all(|line| line.close.is_none())
			&& area.open.side == Side::Left
			&& (area.open.print == "{" || area.lines.len() > 1);
		let closed = open_ended || area.lines.last().is_some_and(|line| line.close.is_some());
		// Nemeth Rule 25.8.3.c: such a row shows nothing of the columns.
		let dots: Vec<bool> = area.lines.iter().map(|line| area.lines.len() > 1 && self.is_row_of_dots(line)).collect();
		let contents = area.lines.iter().zip(&dots).filter(|(_, dots)| !**dots);
		let contents: Vec<Range<usize>> = contents.map(|(line, _)| line.content.clone()).collect();
		let divided = divide(
			&contents,
			|i| self.is_blank(i),
			|i| self.is_rule(i),
			open_ended,
			|row| self.spaces_in(&contents[row]),
		);
		if divided.iter().any(|column| column.unsure) {
			let message = "a blank column here is a space that belongs to an entry in one row, and is between two entries \
			               in another; it was read as being between two columns";
			let diagnostic = Diagnostic::new(DiagnosticCode::AmbiguousSymbol, self.span(area.start, area.end), message);
			self.sink().diag_full(diagnostic.with_alternatives(&["one column"]).with_node(table));
		}
		let statements =
			open_ended || (divided.len() == 1 && area.lines.iter().all(|line| self.says_something(&line.content)));

		let mut rows = Vec::with_capacity(area.lines.len());
		for (nth, line) in area.lines.iter().enumerate() {
			let mut cells = Vec::new();
			let first_cell = self.sink().fresh();
			if nth > 0 {
				self.seg(self.span(line.lead.start, line.lead.end), table, Part::Extra, "space before a row");
				self.seg(self.span(line.open.start, line.open.end), first_cell, Part::Open, area.open.name);
			}
			// Where what has been read of the line ends.
			let mut at = line.content.start;
			let mut waiting = Vec::new();
			if dots[nth] {
				cells.push(self.row_of_dots(line, first_cell));
				at = line.content.end;
			}
			for (k, column) in divided.iter().enumerate() {
				if dots[nth] || (k > 0 && column.cells.start >= line.content.len()) {
					break;
				}
				let end = (line.content.start + column.cells.end).min(line.content.end);
				let mut entry = (line.content.start + column.cells.start).min(end)..end;
				if k > 0 && divided[k - 1].rule && !entry.is_empty() {
					// The line is in the cells before these.
					let rule = (at..entry.start).rev().find(|&i| !self.is_blank(i));
					if let Some(rule) = rule {
						self.seg(self.span(at, rule), table, Part::Extra, "space");
						self.seg(self.span(rule, rule + 1), table, Part::Extra, "vertical line");
						at = rule + 1;
					}
				}
				while !entry.is_empty() && self.is_blank(entry.start) {
					entry.start += 1;
				}
				while !entry.is_empty() && self.is_blank(entry.end - 1) {
					entry.end -= 1;
				}
				let id = if k == 0 { first_cell } else { self.sink().fresh() };
				if entry.is_empty() {
					waiting.push(id);
					continue;
				}
				for id in waiting.drain(..) {
					cells.push(self.node_with(id, NodeKind::Row(Vec::new()), self.span(at, at)));
				}
				let (part, label) = if k == 0 { (Part::Extra, "space") } else { (Part::Open, "column separator") };
				self.seg(self.span(at, entry.start), id, part, label);
				at = entry.end;
				cells.push(self.entry(entry, id, statements && k == 0));
			}
			let entries = divided.len() > 1 && !statements && line.close.is_some();
			if let Some(message) = Self::BLANK_ENTRY.filter(|_| entries)
				&& !dots[nth]
				&& (!waiting.is_empty() || cells.iter().any(|cell| self.sink().span(cell.id).is_empty()))
			{
				let span = self.span(line.content.start, line.content.end);
				self.sink().diag(DiagnosticCode::UnsupportedConstruct, span, message);
			}
			if cells.is_empty() {
				let span = self.span(line.content.start, line.content.start);
				cells.push(self.node_with(first_cell, NodeKind::Row(Vec::new()), span));
			}
			self.seg(self.span(at, line.content.end), table, Part::Extra, "space");
			if nth > 0 {
				if let Some((close, sign)) = &line.close {
					self.seg(self.span(close.start, close.end), group, Part::Extra, sign.name);
				}
				self.seg(self.span(line.tail.start, line.tail.end), table, Part::Extra, "space");
			}
			rows.push(cells);
		}

		let stop = if open_ended { stop_after(&mut rows) } else { None };
		let whole = self.span(area.start, area.end);
		let close_sign = first.close.as_ref().or(area.lines.iter().find_map(|line| line.close.as_ref()));
		if let Some((close, sign)) = &first.close {
			let part = if closed { Part::Close } else { Part::Extra };
			self.seg(self.span(close.start, close.end), group, part, sign.name);
		}
		let align = if open_ended { Align::Left } else { Align::Center };
		let set = divided.iter().map(|column| {
			let set = Column::new(align);
			if column.rule { set.with_rule() } else { set }
		});
		let columns = fit_columns(&rows, set.collect());
		let inner = Span::new(
			self.span(first.content.start, first.content.start).start,
			first.close.as_ref().map_or(whole.end, |(close, _)| self.span(close.start, close.start).start),
		);
		let table = self.node_with(table, NodeKind::Table { rows, columns, closed }, inner);
		let body = self.node(NodeKind::Row(vec![table]), inner);
		let close = match close_sign {
			_ if open_ended => Some(String::new()),
			Some((_, sign)) if closed => Some(sign.print.to_string()),
			_ => None,
		};
		let kind = NodeKind::Group { open: area.open.print.to_string(), body: Box::new(body), close };
		let node = self.node_with(group, kind, whole);
		if area.askew {
			let message = Self::ASKEW;
			self.sink().diag_full(Diagnostic::new(DiagnosticCode::UnexpectedToken, whole, message).with_node(group));
		}
		(node, stop)
	}

	/// True if a row is nothing but dots from one side to the other.
	fn is_row_of_dots(&self, line: &Line) -> bool {
		line.content.len() > 3 && line.content.clone().all(|i| self.is_dot(i))
	}

	/// A row of dots in place of one or more rows, as the cell `id`.
	fn row_of_dots(&mut self, line: &Line, id: NodeId) -> Node {
		let span = self.span(line.content.start, line.content.end);
		let dots = self.node(NodeKind::Operator(sym::ELLIPSIS.to_string()), span);
		self.seg(span, dots.id, Part::Atom, "row of dots");
		let message = "a row of dots across all the columns of a table is not supported; it was read as an ellipsis in \
		               the first column";
		self.sink().diag(DiagnosticCode::UnsupportedConstruct, span, message);
		self.node_with(id, NodeKind::Row(vec![dots]), span)
	}
}

/// Takes out of `rows`, which no sign closes, the full stop that ends what the table is in. What comes after a table is on its first line (Nemeth Rule 19.6 and Example 26-62; GTM 15.2), and there it stands at the end of the first row. A full stop that ends only that row, and not the last, is such a one.
fn stop_after(rows: &mut [Vec<Node>]) -> Option<Node> {
	let ends = |cells: &[Node]| {
		let last = cells.iter().rev().find_map(|cell| cell.row_items()?.last());
		matches!(last, Some(Node { kind: NodeKind::Operator(op), .. }) if op == sym::PERIOD)
	};
	let (first, others) = rows.split_first_mut()?;
	if others.is_empty() || !ends(first) || others.iter().any(|cells| ends(cells)) {
		return None;
	}
	let cell = first.iter_mut().rev().find(|cell| !cell.is_empty_row())?;
	match &mut cell.kind {
		NodeKind::Row(items) if items.len() > 1 => items.pop(),
		_ => None,
	}
}

/// A space in a group that has no use but to keep two entries of a matrix apart.
#[derive(Clone, Copy)]
pub(crate) struct Gap {
	/// How many items of the group come before it.
	pub items: usize,
	/// Where its segment is, among those of the [`Sink`].
	pub segment: usize,
}

/// Makes `items`, which are what is in a group at `inner`, a matrix with one row, if the `gaps` between them keep its entries apart. Such a matrix takes one line, and so has grouping signs of ordinary size (Nemeth Rule 19.6 and Example 26-64; GTM 15.1). `reported` is how many diagnostics there were when the group was opened.
pub(crate) fn one_row(sink: &mut Sink, items: &mut Vec<Node>, gaps: &[Gap], inner: Span, reported: usize) {
	let ends = gaps.iter().map(|gap| gap.items).chain([items.len()]);
	let starts = [0].into_iter().chain(gaps.iter().map(|gap| gap.items));
	let entries: Vec<&[Node]> = starts.zip(ends).map(|(a, b)| items.get(a..b).unwrap_or_default()).collect();
	// A table, and the row that an entry is, go between the group and what is in it.
	if !stand_apart(&entries) || !items.iter().all(|item| sink.can_enclose(item, 1, true)) {
		return;
	}
	let table = sink.fresh();
	let mut cells = Vec::with_capacity(gaps.len() + 1);
	let mut before = std::mem::take(items);
	for gap in gaps.iter().rev() {
		let entry = before.split_off(gap.items);
		let id = sink.fresh();
		sink.give(gap.segment..gap.segment + 1, id, false);
		sink.set_part(gap.segment, Part::Open, "column separator");
		cells.push((id, entry));
	}
	cells.push((sink.fresh(), before));
	let cells: Vec<Node> = cells
		.into_iter()
		.rev()
		.map(|(id, entry)| {
			let span = match (entry.first(), entry.last()) {
				(Some(first), Some(last)) => Span::new(sink.span(first.id).start, sink.span(last.id).end),
				_ => Span::empty(inner.end),
			};
			sink.node_with(id, NodeKind::Row(entry), span)
		})
		.collect();
	// Nemeth requires the numeric indicator on numbers in a matrix (Rule 25.8.1), and does without it in other groups.
	let first = sink.span(cells[0].id).start;
	sink.withdraw(reported, |diagnostic| {
		diagnostic.span.is_some_and(|span| match diagnostic.code {
			DiagnosticCode::SignificantSpace => true,
			// At the beginning, or after a minus sign there.
			DiagnosticCode::MisplacedIndicator => span.start >= inner.start && span.start <= first + 3,
			_ => false,
		})
	});
	let columns = vec![Column::default(); cells.len()];
	let kind = NodeKind::Table { rows: vec![cells], columns, closed: true };
	items.push(sink.node_with(table, kind, inner));
}
