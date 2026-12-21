//! Numerals (Rule 3), and commas in and between them (Rule 8.6).

use super::{
	COMPARISON_SIGNS, Context, Diagnostic, DiagnosticCode, Frame, Node, NodeKind, Parser, Part, Span, is_primes, nem,
	sym,
};

impl<'a> Parser<'a> {
	pub(super) fn comma(&mut self, i: usize) -> usize {
		let span = self.span(i, i + 1);
		// Rule 14.8.2: a comma ends the effect of any level indicator.
		let ended = self.stack.iter().rposition(|f| !f.is_script() && !f.may_be_single_bar()).map_or(0, |i| i + 1);
		if let Some(script) = self.stack[ended..].iter().position(Frame::is_script) {
			while self.stack.len() > ended + script {
				self.pop_open(span.start);
			}
		}
		if !self.level().is_empty() {
			self.sink.diag(
				DiagnosticCode::UnexpectedToken,
				span,
				"a comma between items in a superscript or subscript is written as the contracted comma, with no \
				 space after it (Nemeth Rule 14.7)",
			);
		}
		let node = self.sink.node(NodeKind::Operator(sym::COMMA.to_string()), span);
		let id = node.id;
		self.sink.seg(span, id, Part::Atom, "comma");
		self.push_item(node);
		self.top().commas += 1;
		if i + 1 >= self.cells.len() {
			// The other uses of dot 6 all have something after it.
			self.sink.diag_full(
				Diagnostic::new(DiagnosticCode::AmbiguousSymbol, span, "read as a comma")
					.with_node(id)
					.with_alternatives(&[
						"the capitalization indicator of a letter still to come",
						"the beginning of a complex-fraction indicator",
					]),
			);
		} else if !self.is_blank(i + 1) && !self.closes_at(i + 1) {
			self.sink.diag_full(
				Diagnostic::new(
					DiagnosticCode::MissingSpace,
					Span::empty(span.end),
					"a space is left after a comma between items (Nemeth Rule 8.6.2)",
				)
				.with_node(id),
			);
		}
		self.context = Context::Comma;
		i + 1
	}

	/// Rule 14.7: in a superscript or subscript, one cell stands for the comma between two items and for the space after it. It leaves the level as it is (Rule 14.8.2).
	pub(super) fn contracted_comma(&mut self, i: usize) -> usize {
		let span = self.span(i, i + 1);
		let node = self.sink.node(NodeKind::Operator(sym::COMMA.to_string()), span);
		self.sink.seg(span, node.id, Part::Atom, "contracted comma");
		if self.level().is_empty() {
			self.sink.diag_full(
				Diagnostic::new(
					DiagnosticCode::UnexpectedToken,
					span,
					"the contracted comma is used only in a superscript or subscript (Nemeth Rule 14.7); on the \
					 baseline a comma is dot 6 and a space",
				)
				.with_node(node.id),
			);
		}
		self.push_item(node);
		self.top().commas += 1;
		self.context = Context::Other;
		i + 1
	}

	/// Rule 3.5: when grouping signs close, it is known whether they enclose a list, and so whether the numerals that begin its items were right to have, or not to have, a numeric indicator.
	pub(super) fn check_item_numerals(&mut self, frame: &Frame) {
		// Rule 3.5.1: items separated by commas, with no sign of comparison anywhere among them.
		let list = frame.commas > 0 && !frame.rules_out_list;
		for &(span, indicator) in &frame.item_numerals {
			if list && indicator {
				self.sink.diag(
					DiagnosticCode::MisplacedIndicator,
					span,
					"a numeral that begins an item of an enclosed list takes no numeric indicator (Nemeth Rule 3.5.2)",
				);
			} else if !list && !indicator {
				self.sink.diag(
					DiagnosticCode::MissingIndicator,
					span,
					"a numeral after a space takes the numeric indicator (Nemeth Rule 3.3.1); these grouping signs \
					 do not enclose a list, because a sign of comparison or other punctuation is inside them (Nemeth \
					 Rule 3.5.1)",
				);
			}
		}
	}

	pub(super) fn number(&mut self, i: usize, after_letter: bool) -> usize {
		let mut text = String::new();
		// The numeral has a decimal point: looking for one in it each time would take time quadratic in its length.
		let mut point = false;
		let mut j = i;
		loop {
			if let Some(digit) = self.cell(j).and_then(nem::cell_digit) {
				text.push(digit);
				j += 1;
			} else if self.cell(j) == Some(nem::DOT6)
				&& text.ends_with(|c: char| c.is_ascii_digit())
				&& !point
				&& self.digits_at(j + 1)
			{
				// Rule 8.6.2: a comma inside a numeral has no space after it, which is what tells it from a comma between items.
				text.push(',');
				j += 1;
			} else if self.cell(j) == Some(nem::DOTS46) && !point {
				// A decimal point belongs to the numeral if a digit follows (Rule 3.2). At the end of a numeral it is followed by a space, by nothing, by the multipurpose indicator, or by a comma, which needs no indicator before it (Rule 24.1.g); before any other cell, dots 4-6 begins the next sign.
				let comma = self.cell(j + 1) == Some(nem::CONTRACTED_COMMA)
					|| (self.cell(j + 1) == Some(nem::DOT6) && (j + 2 >= self.cells.len() || self.is_blank(j + 2)));
				let trailing = !text.is_empty()
					&& (j + 1 >= self.cells.len()
						|| self.is_blank(j + 1)
						|| self.cell(j + 1) == Some(nem::DOT5)
						|| self.punctuation_at(j + 1).is_some()
						|| comma);
				if !self.digits_at(j + 1) && !trailing {
					break;
				}
				text.push('.');
				point = true;
				j += 1;
			} else {
				break;
			}
		}
		if j == i {
			// Not reachable from `step`, which only calls this at a digit or at a decimal point before a digit.
			return self.unknown(
				i,
				i + 1,
				DiagnosticCode::UnexpectedToken,
				"this cell does not begin a numeral".to_string(),
			);
		}
		let span = self.span(i, j);
		let number = self.sink.node(NodeKind::Number(text), span);
		for k in i..j {
			let label = match self.cell(k) {
				Some(nem::DOTS46) => "decimal point",
				Some(nem::DOT6) => "comma",
				_ => "digit",
			};
			self.sink.seg(self.span(k, k + 1), number.id, Part::Char((k - i) as u32), label);
		}

		// Rule 14.6: a numeral directly after a letter on the baseline is that letter's subscript, written without the subscript indicator.
		let depth = self.stack.len() - 1;
		let base_fits =
			self.stack.last().and_then(|frame| frame.items.last()).is_some_and(|base| self.sink.can_wrap(base, depth));
		if after_letter
			&& self.level().is_empty()
			&& base_fits
			&& let Some(base) = self.top().items.pop()
		{
			let whole = Span::new(self.sink.span(base.id).start, span.end);
			let sub = Some(Box::new(self.sink.node(NodeKind::Row(vec![number]), span)));
			// After primes the subscript joins them on the same base (Rule 14.12.2, Example 14-39).
			let scripts = match base {
				Node { id, kind: NodeKind::Scripts { base, sub: None, sup: Some(sup), open } } if is_primes(&sup) => {
					self.sink.node_with(id, NodeKind::Scripts { base, sub, sup: Some(sup), open }, whole)
				}
				base => self.sink.node(NodeKind::Scripts { base: Box::new(base), sub, sup: None, open: None }, whole),
			};
			self.push_item(scripts);
			self.top().after_numeric_subscript = true;
			self.context = Context::Other;
			return j;
		}

		if self.begins_group_item() {
			self.top().item_numerals.push((span, false));
		} else if self.context.wants_numeric_indicator() && j == self.cells.len() && self.at(i, "8") && j == i + 1 {
			// Nothing is wrong yet: with more to come it could be a quotation.
			self.sink.diag_full(
				Diagnostic::new(
					DiagnosticCode::AmbiguousSymbol,
					span,
					"read as a numeral, though it has no numeric indicator (Nemeth Rule 3.3.1)",
				)
				.with_alternatives(&["an opening quotation mark"]),
			);
		} else if self.context.wants_numeric_indicator() && !(i > 0 && self.level_step(i - 1).is_some()) {
			// Rule 3.4.1: a numeral straight after a level indicator has none.
			self.sink.diag(
				DiagnosticCode::MissingIndicator,
				span,
				"a numeral at the start or after a space takes the numeric indicator (Nemeth Rule 3.3.1)",
			);
		}
		// Dots 4-6, 2 right after a left grouping sign, with nothing joined to it, is the numeral `.1` and also the sign "greater than".
		let lone_point_one = (self.context == Context::Open || self.begins_group_item())
			&& j == i + 2
			&& self.cell(i) == Some(nem::DOTS46)
			&& self.sign_at(i, COMPARISON_SIGNS).is_some_and(|sign| sign.print == sym::GREATER)
			&& (j >= self.cells.len() || self.close_sign_at(j));
		if lone_point_one {
			self.sink.diag_full(
				Diagnostic::new(DiagnosticCode::AmbiguousSymbol, span, "read as the numeral .1")
					.with_node(number.id)
					.with_alternatives(&["a greater-than sign with nothing before it"]),
			);
		}
		self.push_item(number);
		self.context = Context::Other;
		j
	}
}
