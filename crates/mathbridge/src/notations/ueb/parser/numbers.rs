//! Numerals, which numeric mode reads (RUEB 6).

use super::{
	Diagnostic, DiagnosticCode, Node, NodeKind, Parser, Part, Slot, Span, is_grouped_number, is_numeral_start, ueb,
};
use crate::diag::quote;

impl Parser<'_> {
	/// Reads a numeral, or a simple numeric fraction (GTM 6.1).
	pub(super) fn number(&mut self) -> Node {
		let digit_at = |p: &Self, i: usize| p.cell(i).and_then(ueb::cell_digit).is_some();
		let first = self.pos + 1;
		let begins = digit_at(self, first)
			|| ((self.at(first, ueb::POINT) || self.at(first, ueb::COMMA))
				&& (digit_at(self, first + 1) || first + 1 >= self.cells.len()))
			|| (self.at(first, ueb::POINT) && self.modified_digits_at(first + 1));
		if !begins && first >= self.cells.len() {
			self.begin_symbol();
			let message = "a numeric indicator with no digits yet".to_string();
			return self.unknown(1, DiagnosticCode::PartialToken, message);
		}
		if !begins {
			return self.unsupported();
		}
		self.begin_symbol();
		self.numeric = true;
		let start = self.here();
		let mark = self.sink.mark();
		let numerator = self.numeral(true);
		let starts_numeral = |p: &Self, i: usize| digit_at(p, i) || (p.at(i, ueb::POINT) && digit_at(p, i + 1));
		if !self.at(self.pos, ueb::NUMERIC_LINE)
			|| !(starts_numeral(self, self.pos + 1) || self.pos + 1 >= self.cells.len())
		{
			return numerator;
		}
		let id = self.sink.fresh();
		self.take(1, id, Part::Before(Slot::Denominator), "numeric fraction line");
		// The numeric indicator is all the opening the fraction has.
		self.sink.give(mark..mark + 1, id, false);
		self.sink.set_part(mark, Part::Open, "numeric indicator");
		let at = self.sink.span(numerator.id);
		let above = self.sink.node(NodeKind::Row(vec![numerator]), at);
		let closed = self.pos < self.cells.len();
		let below = if closed {
			let numeral = self.numeral(false);
			let at = self.sink.span(numeral.id);
			self.sink.node(NodeKind::Row(vec![numeral]), at)
		} else {
			self.sink.empty_row(self.here())
		};
		let kind = NodeKind::Fraction { numerator: Box::new(above), denominator: Some(Box::new(below)), closed };
		self.sink.node_with(id, kind, Span::new(start, self.here()))
	}

	pub(super) fn numeral(&mut self, indicator: bool) -> Node {
		let id = self.sink.fresh();
		let start = self.here();
		if indicator {
			self.take(1, id, Part::Extra, "numeric indicator");
		}
		let mut text = String::new();
		loop {
			let digit = |i: usize| self.cell(i).and_then(ueb::cell_digit);
			let (c, count, label) = if let Some(c) = digit(self.pos) {
				(c, 1, "digit")
			} else if self.at(self.pos, ueb::DOT5)
				&& let Some(c) = digit(self.pos + 1)
			{
				// RUEB 6.6.
				text.push(' ');
				let part = Part::Char(text.len() as u32 - 1);
				self.take(1, id, part, "numeric space");
				(c, 1, "digit")
			} else if self.at(self.pos, ueb::COMMA)
				&& (digit(self.pos + 1).is_some()
					|| (text.ends_with(|c: char| c.is_ascii_digit()) && self.modified_digits_at(self.pos + 1)))
			{
				(',', 1, "comma in a numeral")
			} else if self.at(self.pos, ueb::POINT)
				&& (digit(self.pos + 1).is_some()
					|| (!text.contains('.')
						&& (text.is_empty()
							|| !(self.alone_after(self.pos + 1) || self.close_at(self.pos + 1).is_some()))
						&& !self.at(self.pos + 1, ueb::POINT)))
			{
				('.', 1, "decimal point")
			} else {
				break;
			};
			let part = Part::Char(text.len() as u32);
			self.take(count, id, part, label);
			text.push(c);
		}
		if text.is_empty() {
			// Only the numeric indicator and a comma, at the very end.
			let count = self.cells.len() - self.pos;
			let at = self.pos;
			self.take(count, id, Part::Char(0), "comma in a numeral");
			text.push(',');
			let message = "the input ends in the middle of a numeral";
			self.sink.diag(DiagnosticCode::PartialToken, self.span(at, self.pos), message);
		} else if is_numeral_start(&text) && self.modified_digits_at(self.pos) {
			// The rest of the numeral has something over or under it.
		} else if text == "." {
			let message = "the input ends in the middle of a numeral";
			self.sink.diag(DiagnosticCode::PartialToken, self.span(self.pos - 1, self.pos), message);
		} else if !is_grouped_number(&text) {
			let span = Span::new(start, self.here());
			let message =
				format!("the numeral {text} is written in a way this crate cannot translate", text = quote(&text));
			self.sink.diag_full(Diagnostic::new(DiagnosticCode::UnsupportedConstruct, span, message).with_node(id));
		} else if text.ends_with('.') {
			let diagnostic = Diagnostic::new(
				DiagnosticCode::AmbiguousSymbol,
				self.span(self.pos - 1, self.pos),
				"read as a decimal point at the end of a numeral",
			)
			.with_alternatives(&["a full stop"])
			.with_node(id);
			self.sink.diag_full(diagnostic);
		}
		self.sink.node_with(id, NodeKind::Number(text), Span::new(start, self.here()))
	}
}
