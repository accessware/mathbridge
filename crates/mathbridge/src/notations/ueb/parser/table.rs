//! Matrices, definitions by cases, and other tables (GTM 15). `spatial` has put each in one piece.

use std::ops::Range;

use super::{
	Area, BAR, Cell, Cells, DiagnosticCode, HashSet, Node, NodeId, NodeKind, OperatorClass, Parser, Sink, Spaces, Span,
	closes_quotation, goes_with_space, is_function_base, operator_class, sym, ueb,
};
use crate::spatial::{Enlarged, Side, TableReader};

/// What a space between two items of a row is there for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Between {
	/// UEB has no use for one there.
	Nothing,
	/// One of them is a word, or a function name after a letter.
	Word,
	/// UEB has one there, and two entries could as well meet there.
	Either,
	/// UEB has one there.
	Sign,
}

/// A bar of ordinary size that closes a row, if the enlarged sign `open` is a bar.
pub(super) fn plain_right_bar(open: Option<&Enlarged>) -> Option<Enlarged> {
	let cells = BAR.braille.len();
	let bar = Enlarged { cells, print: sym::BAR, name: BAR.name, side: Side::Either, like_comma: false };
	open.is_some_and(|open| open.print == sym::BAR).then_some(bar)
}

/// Where the bars of ordinary size are that close a row which an enlarged bar opens. GTM 15.3 has its determinant so. There is one on a line if no enlarged bar closes the row, and only one bar comes after it.
pub(super) fn plain_right_bars(input: &str, cells: &Cells) -> HashSet<usize> {
	let cell = |i: usize| cells.get(i).and_then(|c| c.0);
	let bar = |i: usize| {
		BAR.braille.bytes().enumerate().all(|(k, c)| cell(i + k).is_some() && cell(i + k) == Cell::from_ascii(c.into()))
	};
	let mut found = HashSet::new();
	// Whether an enlarged bar is open, and the bars after it.
	let (mut open, mut after, mut only) = (false, 0, 0);
	let mut i = 0;
	while i <= cells.len() {
		if i == cells.len() || input[cells[i].1.start..cells[i].1.end].ends_with('\n') {
			if open && after == 1 {
				found.insert(only);
			}
			(open, after) = (false, 0);
			i += 1;
		} else if cell(i) == Some(ueb::CAPITAL) && bar(i + 1) {
			(open, after) = (!open, 0);
			i += 1 + BAR.braille.len();
		} else if bar(i) {
			(after, only) = (after + 1, i);
			i += BAR.braille.len();
		} else {
			i += 1;
		}
	}
	found
}

impl<'a> TableReader<'a> for Parser<'a> {
	const ASKEW: &'static str =
		"the enlarged grouping signs of the rows of a table are directly under each other (GTM 15.1)";
	/// GTM 15.4 leaves the cells blank.
	const BLANK_ENTRY: Option<&'static str> = None;

	fn sink(&mut self) -> &mut Sink<'a> {
		&mut self.sink
	}

	fn span(&self, from: usize, to: usize) -> Span {
		Parser::span(self, from, to)
	}

	fn is_blank(&self, i: usize) -> bool {
		self.at(i, Cell::BLANK)
	}

	/// The rules do not say how the line of an augmented matrix is written.
	fn is_rule(&self, _: usize) -> bool {
		false
	}

	/// In GTM 15.4 the dots are in the columns.
	fn is_dot(&self, _: usize) -> bool {
		false
	}

	fn spaces_in(&self, cells: &Range<usize>) -> Spaces {
		let mut reader = self.within(cells, self.sink.blank());
		reader.spaces = Some(Spaces::default());
		let id = reader.sink.fresh();
		reader.row(id, reader.base);
		let mut spaces = reader.spaces.take().unwrap_or_default();
		let Spaces { loose, by_word, doubtful } = &mut spaces;
		loose.iter_mut().chain(by_word).chain(doubtful).for_each(|at| *at += cells.start);
		spaces
	}

	/// Nothing depends on that in UEB.
	fn says_something(&self, _: &Range<usize>) -> bool {
		false
	}

	fn entry(&mut self, cells: Range<usize>, id: NodeId, _: bool) -> Node {
		let span = Parser::span(self, cells.start, cells.end);
		let blank = self.sink.blank();
		let sink = std::mem::replace(&mut self.sink, blank);
		let mut inner = self.within(&cells, sink);
		let items = inner.row(id, inner.base);
		let node = inner.sink.node_with(id, NodeKind::Row(items), span);
		// A passage can end in an entry.
		self.passage = inner.passage;
		self.seen_word = inner.seen_word;
		self.sink = inner.sink;
		node
	}
}

impl<'a> Parser<'a> {
	/// A parser for the cells at `cells`, which are an entry of a table in the row being read.
	fn within(&self, cells: &Range<usize>, sink: Sink<'a>) -> Parser<'a> {
		let mut inner = Parser::new(self.text, self.cells[cells.clone()].to_vec(), sink, self.always_grade1);
		inner.passage = self.passage;
		inner.seen_word = self.seen_word;
		inner.base = self.base;
		inner
	}

	/// The table that begins at `pos`, if one does.
	pub(super) fn area_here(&mut self) -> Option<&'a Area> {
		while let Some((area, later)) = self.areas.split_first() {
			if area.start > self.pos {
				return None;
			}
			self.areas = later;
			if area.start == self.pos {
				return Some(area);
			}
		}
		None
	}

	/// Reads a table, and the full stop after it, into `items`, a row that is `depth` constructs deep.
	pub(super) fn table(&mut self, items: &mut Vec<Node>, area: &Area, depth: usize) {
		self.begin_symbol();
		// A group and the table in it.
		if depth + 2 > self.sink.max_depth() {
			let left_out = self.too_deep(area.end - area.start);
			return items.push(left_out);
		}
		let base = std::mem::replace(&mut self.base, depth + 2);
		let (table, stop) = self.read_table(area);
		self.base = base;
		self.pos = area.end;
		(self.word, self.numeric, self.symbol) = (false, false, false);
		(self.sealed, self.letter_end) = (None, None);
		items.push(table);
		items.extend(stop);
	}

	/// What stands beside a table and not on its first line is out of place, unless it only ends the passage that the table is in, which GTM 15.4 and 15.7 have at the end of the last line.
	pub(super) fn report_strays(&mut self, strays: &[Range<usize>]) {
		for stray in strays {
			let mut cells = stray.clone().filter_map(|i| self.cell(i)).filter(|&cell| cell != Cell::BLANK);
			let ends = [cells.next(), cells.next(), cells.next()] == [Some(ueb::GRADE1), Some(ueb::TERMINATOR), None];
			if !ends {
				let message = "what stands beside a table goes on the first of its lines (GTM 15.2)";
				let span = Parser::span(self, stray.start, stray.end);
				self.sink.diag(DiagnosticCode::UnexpectedToken, span, message);
			}
		}
	}

	/// What the space between `left` and `right` is there for. `right` has just been read.
	pub(super) fn space_between(&self, left: Option<&Node>, right: Option<&Node>, by_word: bool) -> Between {
		let (Some(left), Some(right)) = (left, right) else { return Between::Word };
		if by_word || closes_quotation(left) {
			return Between::Word;
		}
		let class = |node: &Node| match &node.kind {
			NodeKind::Operator(op) => Some(operator_class(op)),
			_ => None,
		};
		let is_ellipsis = |node: &Node| class(node) == Some(OperatorClass::Ellipsis);
		let (before, after) = (goes_with_space(left), goes_with_space(right));
		if is_ellipsis(left) || is_ellipsis(right) {
			let other = if is_ellipsis(left) { after } else { before };
			return if other { Between::Either } else { Between::Nothing };
		}
		if before {
			return if matches!(&left.kind, NodeKind::Identifier(name) if sym::is_shape(name)) {
				Between::Either
			} else {
				Between::Sign
			};
		}
		if !after {
			return Between::Nothing;
		}
		if is_function_base(right) {
			let modulo = matches!(&right.kind, NodeKind::Identifier(name) if name == sym::MODULO);
			return if modulo { Between::Sign } else { Between::Word };
		}
		// A sign of operation has a space on both sides or on neither (GTM 3.1.1). With one before it alone, it begins an entry.
		let sign = matches!(class(right), Some(OperatorClass::Sign | OperatorClass::Operation));
		if sign && !self.at(self.pos, Cell::BLANK) && self.pos < self.cells.len() {
			return Between::Nothing;
		}
		Between::Sign
	}
}
