//! Brackets, vertical bars, and angle brackets, and grouping indicators around a base.

use super::{
	BAR, Cell, Close, Diagnostic, DiagnosticCode, HashSet, MARKS_OVER, MARKS_UNDER, Node, NodeId, NodeKind, Open,
	Parser, Part, SIGNS, Sign, Span, could_pair_otherwise, ends_operand, may_open, spatial, such_that_is_due, sym, ueb,
};

impl Parser<'_> {
	/// True if the sign at `i` is that of a closing angle bracket, and not the start of a longer sign such as `≯` or `≧`, and has no space before it, as a bracket does and the greater-than sign, outside scripts, does not.
	pub(super) fn angle_closes(&self, i: usize) -> bool {
		self.sign_at(i, SIGNS).is_some_and(|sign| sign.print == sym::GREATER)
			&& !self.marked(i + 2)
			&& i > 0
			&& !self.at(i - 1, Cell::BLANK)
	}

	/// True if what is under or over the sign before it begins at `i`: a mark, as in `≲`, which is less-than with a tilde under it, or the indicator for something directly under or over it, as in `≦`.
	pub(super) fn marked(&self, i: usize) -> bool {
		MARKS_OVER.iter().chain(MARKS_UNDER).any(|mark| self.matches(i, mark.braille))
			|| self.matches(i, ueb::DIRECTLY_BELOW)
			|| self.matches(i, ueb::DIRECTLY_ABOVE)
	}

	/// True if the sign at `i`, which is that of the opening angle bracket and of less-than, opens an angle bracket.
	pub(super) fn angle_opens(&self, i: usize) -> bool {
		self.angles.contains(&i)
	}

	/// Finds the signs of less-than that open an angle bracket: something follows each with no space between, and a closing one, which has no space before it, pairs with it later as brackets pair. The others are less-than. GTM 5 has the signs; GTM 3.1 spaces signs of comparison, as brackets are not. This is one pass over the input, so that each sign does not look to the end of it.
	pub(super) fn pair_angles(&self) -> HashSet<usize> {
		let (mut open, mut paired) = (Vec::new(), HashSet::new());
		let mut k = 0;
		while k < self.cells.len() {
			// Whole signs, so that the start of `≮` or `≯` is not taken for a bracket.
			let Some(sign) = self.sign_at(k, SIGNS) else {
				k += 1;
				continue;
			};
			if sign.print == sym::LESS && !(self.at(k + 2, Cell::BLANK) || self.ends_at(k + 2) || self.marked(k + 2)) {
				open.push(k);
			} else if sign.print == sym::GREATER
				&& self.angle_closes(k)
				&& let Some(at) = open.pop()
			{
				paired.insert(at);
			}
			k += sign.braille.len();
		}
		paired
	}

	/// True if a vertical bar is at `pos` that means "such that". Only the spaces show that: the other bars have no space after them if they are left ones, and none before them if they are right ones or stand for an operation.
	pub(super) fn such_that(&self, items: &[Node], after_space: bool) -> bool {
		let after_space = after_space || self.spaced_bar();
		if !self.matches(self.pos, BAR.braille) || self.open.last() == Some(&Open::Bar) {
			return false;
		}
		let end = self.pos + 2;
		let spaced_after = self.at(end, Cell::BLANK)
			|| self.close_at(end).is_some_and(|(close, _)| close != Close::Bar && self.ends_row(close, items));
		let ends = self.ends_at(end);
		(after_space && (spaced_after || (ends && such_that_is_due(items))))
			|| (items.is_empty() && self.at(end, Cell::BLANK))
	}

	/// True if a vertical bar with a space on each side is at `pos`, or one with a space before it and nothing after it yet.
	pub(super) fn spaced_bar(&self) -> bool {
		self.matches(self.pos, BAR.braille)
			&& self.pos > 0
			&& self.at(self.pos - 1, Cell::BLANK)
			&& (self.at(self.pos + 2, Cell::BLANK) || self.ends_at(self.pos + 2))
	}

	pub(super) fn bracket(&mut self, sign: &'static Sign, depth: usize) -> Node {
		let only_brackets = self.only_brackets;
		self.begin_symbol();
		if depth >= self.sink.max_depth() {
			return self.too_deep(2);
		}
		// RUEB 2.6.2 names round, square, and curly brackets, and not angle brackets.
		self.only_brackets = only_brackets && sign.print != sym::OPEN_ANGLE;
		let (id, row, start) = (self.sink.fresh(), self.sink.fresh(), self.here());
		self.take(2, id, Part::Open, sign.name);
		let content = self.here();
		let reported = self.sink.reported();
		self.collects = self.open.is_empty() && depth == 0 && sign.print != sym::OPEN_ANGLE;
		let collects = self.collects;
		self.open.push(if sign.print == sym::OPEN_ANGLE { Open::Angle } else { Open::Bracket });
		let mut items = self.row(row, depth + 1);
		if collects && !self.gaps.is_empty() && matches!(self.close_at(self.pos), Some((Close::Bracket(_), _))) {
			let inner = Span::new(content, self.here());
			spatial::one_row(&mut self.sink, &mut items, &std::mem::take(&mut self.gaps), inner, reported);
		}
		let mut body = Box::new(self.sink.node_with(row, NodeKind::Row(items), Span::new(content, self.here())));
		// What is open is still open here, for the closing angle bracket, which closes only one.
		let found = self.close_at(self.pos);
		self.open.pop();
		let close = match found {
			Some((Close::Bracket(sign), count)) => {
				self.begin_symbol();
				self.take(count, id, Part::Close, sign.name);
				Some(sign.print.to_string())
			}
			_ => None,
		};
		body.close_only_stack(close.is_some());
		let kind = NodeKind::Group { open: sign.print.to_string(), body, close };
		self.sink.node_with(id, kind, Span::new(start, self.here()))
	}

	/// Reads a vertical bar that does not close anything. See [`crate::bars`].
	pub(super) fn bar(&mut self, items: &mut Vec<Node>, depth: usize, one: bool) {
		self.begin_symbol();
		let after_operand = ends_operand(items);
		// "Evaluated at": what is between two bars does not begin with a script, so this bar carries it.
		let mut next = self.pos + 2;
		while self.at(next, ueb::GRADE1) {
			next += 1;
		}
		let scripted = self.at(next, ueb::SUBSCRIPT) || self.at(next, ueb::SUPERSCRIPT);
		if one || (after_operand && scripted) {
			items.push(self.operator(2, sym::BAR, BAR.name));
			return;
		}
		if depth >= self.sink.max_depth() {
			items.push(self.too_deep(2));
			return;
		}
		if after_operand && could_pair_otherwise(items) {
			let diagnostic = Diagnostic::new(
				DiagnosticCode::AmbiguousSymbol,
				self.span(self.pos, self.pos + 2),
				"read as a left vertical bar",
			)
			.with_alternatives(&["a right vertical bar"]);
			self.sink.diag_full(diagnostic);
		}
		let (id, row, start, mark) = (self.sink.fresh(), self.sink.fresh(), self.here(), self.sink.mark());
		let bar_span = self.take(2, id, Part::Open, BAR.name);
		let content = self.here();
		self.open.push(Open::Bar);
		let inside = self.row(row, depth + 1);
		self.open.pop();
		// A right bar has no space before it, unless a function name or an ellipsis has one there. With a space on each side the next bar is "such that", and this one was a single one.
		let such_that = after_operand && self.spaced_bar() && such_that_is_due(&inside);
		let closed = !such_that && self.matches(self.pos, BAR.braille);
		if closed {
			self.begin_symbol();
			self.take(2, id, Part::Close, BAR.name);
		} else if self.pos < self.cells.len() || after_operand {
			// Something around the bar has closed, or the input ends and the bar comes after an operand, so it was not one of a pair. What `row` claimed for itself (spaces and indicators) goes to the bar.
			self.sink.set_part(mark, Part::Atom, BAR.name);
			self.sink.reassign(mark, row, id);
			let bar = self.sink.node_with(id, NodeKind::Operator(sym::BAR.to_string()), bar_span);
			if self.pos >= self.cells.len() {
				self.sink.diag_full(may_open(bar.id, bar_span));
			}
			items.push(bar);
			items.extend(inside);
			return;
		}
		let body = Box::new(self.sink.node_with(row, NodeKind::Row(inside), Span::new(content, self.here())));
		let close = closed.then(|| sym::BAR.to_string());
		let kind = NodeKind::Group { open: sym::BAR.to_string(), body, close };
		items.push(self.sink.node_with(id, kind, Span::new(start, self.here())));
	}

	/// Reads a row in grouping indicators that no level indicator comes before. They make several items the base of what follows.
	pub(super) fn grouped_base(&mut self, items: &mut Vec<Node>, owner: NodeId, depth: usize) {
		let grade1 = self.begin_symbol();
		if depth >= self.sink.max_depth() {
			items.push(self.too_deep(1));
			return;
		}
		let start = self.here();
		let opening = self.take(1, owner, Part::Extra, "opening braille grouping indicator");
		self.needs_grade1(grade1, opening, "an opening braille grouping indicator", "gh");
		self.open.push(Open::Grouping);
		let mut inside = self.row(owner, depth + 1);
		self.open.pop();
		if !self.close_grouping(owner, Part::Extra) {
			self.unclosed_grouping(opening);
		}
		let span = Span::new(start, self.here());
		self.indicators(owner);
		let modifies = self.modifies_at(self.pos);
		let degree = self.matches(self.pos, ueb::DEGREE.braille);
		let applies = modifies
			|| degree
			|| [ueb::SUBSCRIPT, ueb::SUPERSCRIPT, ueb::JUXTAPOSED, ueb::PRIME].iter().any(|&c| self.at(self.pos, c));
		if applies && inside.len() != 1 {
			let row = self.sink.node(NodeKind::Row(inside), span);
			self.sealed = Some(row.id);
			items.push(row);
			// Whatever comes next takes the row for its base, so that no row is left directly inside another.
			if modifies {
				self.modifier(items, false, depth);
			} else if self.at(self.pos, ueb::PRIME) {
				self.prime(items, false, depth);
			} else if self.at(self.pos, ueb::JUXTAPOSED) {
				self.stack(items, false, depth);
			} else if degree {
				self.degree(items, false, depth);
			} else {
				self.script(items, false, depth);
			}
		} else {
			self.sealed = match inside.as_slice() {
				[only] => Some(only.id),
				_ => None,
			};
			items.append(&mut inside);
		}
	}

	/// Reads the closing grouping indicator, if it is there.
	pub(super) fn close_grouping(&mut self, owner: NodeId, part: Part) -> bool {
		let closed = self.at(self.pos, ueb::GROUPING_CLOSE);
		if closed {
			let grade1 = self.begin_symbol();
			let span = self.take(1, owner, part, "closing braille grouping indicator");
			self.needs_grade1(grade1, span, "a closing braille grouping indicator", "ar");
		}
		closed
	}

	/// Reports a grouping that the tree has no place to record as open.
	pub(super) fn unclosed_grouping(&mut self, opening: Span) {
		let message = "this opening braille grouping indicator has not been closed";
		self.sink.diag(DiagnosticCode::UnclosedDelimiter, opening, message);
	}
}
