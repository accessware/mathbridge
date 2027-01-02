//! Matrices, definitions by cases, and other tables (Rules 19.6, 25.8, and 25.10). `spatial` has put each in one piece.

use std::ops::Range;

use super::{
	Area, Context, Diagnostic, DiagnosticCode, Frame, FrameKind, Node, NodeId, NodeKind, Parser, Part, Sink, Spaces,
	Span, nem, spatial, sym,
};
use crate::spatial::TableReader;

impl<'a> TableReader<'a> for Parser<'a> {
	const ASKEW: &'static str =
		"the grouping signs at the beginning of each row of a table are exactly under each other (Nemeth Rule 19.6)";
	const BLANK_ENTRY: Option<&'static str> = Some(
		"an entry with nothing in it is written as a short dash (Nemeth Rule 25.8.3); if this line carries on entries \
		 of the one above, that is not supported, and it was read as a row",
	);

	fn sink(&mut self) -> &mut Sink<'a> {
		&mut self.sink
	}

	fn span(&self, from: usize, to: usize) -> Span {
		Parser::span(self, from, to)
	}

	fn is_blank(&self, i: usize) -> bool {
		Parser::is_blank(self, i)
	}

	/// Rule 25.8.4.
	fn is_rule(&self, i: usize) -> bool {
		self.at(i, nem::BAR.braille)
	}

	/// Rule 25.8.3.c.
	fn is_dot(&self, i: usize) -> bool {
		self.cell(i) == Some(nem::DOT3)
	}

	fn entry(&mut self, cells: Range<usize>, id: NodeId, statement: bool) -> Node {
		let span = self.span(cells.start, cells.end);
		if cells.len() == nem::DASH.braille.len() && self.at(cells.start, nem::DASH.braille) {
			// Rule 25.8.3.d.
			self.sink.seg(span, id, Part::Extra, "sign for an empty cell");
			return self.sink.node_with(id, NodeKind::Row(Vec::new()), span);
		}
		let blank = self.sink.blank();
		let sink = std::mem::replace(&mut self.sink, blank);
		let outer = self.depth() + 2;
		let mut inner = Parser::new(self.text, self.cells[cells].to_vec(), sink, id, span, outer);
		let reported = inner.sink.reported();
		if statement {
			inner.statement = true;
			inner.context = Context::Open;
		}
		inner.run(&[]);
		if statement {
			inner.allow_alignment(reported);
		}
		let (row, sink) = inner.finish();
		self.sink = sink;
		row
	}
	fn spaces_in(&self, cells: &Range<usize>) -> Spaces {
		let mut sink = self.sink.blank();
		let id = sink.fresh();
		let span = self.span(cells.start, cells.end);
		let mut reader = Parser::new(self.text, self.cells[cells.clone()].to_vec(), sink, id, span, self.depth() + 2);
		reader.spaces = Some(Spaces::default());
		reader.run(&[]);
		let mut spaces = reader.spaces.take().unwrap_or_default();
		let Spaces { loose, by_word, doubtful } = &mut spaces;
		loose.iter_mut().chain(by_word).chain(doubtful).for_each(|at| *at += cells.start);
		spaces
	}
	fn says_something(&self, cells: &Range<usize>) -> bool {
		cells.clone().skip(1).any(|i| self.is_blank(i - 1) && self.comparison_sign(i).is_some())
	}
}

impl Parser<'_> {
	pub(super) fn table(&mut self, area: &Area) -> usize {
		// A group and the table in it.
		if self.depth() + 2 > self.sink.max_depth() {
			return self.too_deep(area.start, area.end);
		}
		let (table, stop) = self.read_table(area);
		self.push_item(table);
		if let Some(stop) = stop {
			self.push_item(stop);
		}
		self.context = Context::Other;
		area.end
	}

	/// True if what is being read stands in something that ends with a sign of its own, where no space is between two entries.
	pub(super) fn is_enclosed(&self) -> bool {
		self.stack.iter().any(|frame| match frame.kind {
			FrameKind::Group { .. } => !frame.is_bar_group(),
			FrameKind::Fraction { .. } | FrameKind::Radical { .. } | FrameKind::RadicalIndex { .. } => true,
			_ => false,
		})
	}

	/// Makes what is in `frame`, a group that ends at `end`, a matrix with one row, if the spaces in it keep its entries apart.
	pub(super) fn one_row(&mut self, frame: &mut Frame, end: usize) {
		if frame.markers.is_empty() {
			let inner = Span::new(frame.content_start, end);
			spatial::one_row(&mut self.sink, &mut frame.items, &frame.gaps, inner, frame.reported);
		}
	}

	/// Takes back what was reported, from `from` on, of the spaces that line up the signs of a system of equations. Nor does it matter whether the first numeral has the numeric indicator, which is not required there (Rule 25.10).
	fn allow_alignment(&mut self, from: usize) {
		// The cells are looked at while the diagnostics change.
		let blank = self.sink.blank();
		let mut sink = std::mem::replace(&mut self.sink, blank);
		let (sign, minus) = (["+", "-", "*"], "-");
		let cells = &self.cells;
		let at = |offset: usize| cells.partition_point(|(_, span)| span.start < offset);
		let is_sign = |i: Option<usize>| i.is_some_and(|i| sign.iter().any(|sign| self.at(i, sign)));
		let wrong = |diagnostic: &Diagnostic| {
			let Some(span) = diagnostic.span else { return false };
			let (start, end) = (at(span.start), at(span.end));
			let before = (0..start).rev().find(|&i| !self.is_blank(i));
			match diagnostic.code {
				DiagnosticCode::SignificantSpace => is_sign(before) || is_sign(Some(end)),
				DiagnosticCode::MisplacedIndicator => before.is_none_or(|i| i == 0 && self.at(i, minus)),
				_ => false,
			}
		};
		sink.withdraw(from, wrong);
		self.sink = sink;
	}
	/// An enlarged sign in an entry of a table: there is no line for the rest of it to be on.
	pub(super) fn table_in_table(&mut self, i: usize) -> Option<usize> {
		let before = i.checked_sub(1).and_then(|i| self.cell(i));
		let sign = nem::enlarged_at(|j| self.cell(j), i, None)?;
		if sign.like_comma && before.is_some_and(|before| before != crate::braille::Cell::BLANK) {
			return None;
		}
		debug_assert!(sign.print != sym::COMMA);
		let message = "an enlarged grouping sign inside a table is not supported".to_string();
		Some(self.unknown(i, i + sign.cells, DiagnosticCode::UnsupportedConstruct, message))
	}
}
