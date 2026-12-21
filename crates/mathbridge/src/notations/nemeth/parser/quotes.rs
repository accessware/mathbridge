//! Quotation marks and the short dash in Nemeth (Rule 8).
//!
//! The marks share their cells with other signs. An opening double quotation mark is the question mark and the digit 8, and a closing one is the digit 0 and, after the punctuation indicator, the empty set. Three things tell them apart:
//!
//! * Where a numeral has the numeric indicator (Rules 3.3.1 and 3.3.2), a bare `8` is not one, so it is a mark of punctuation, and a question mark has something before it.
//! * The punctuation indicator is not used after a space (Rule 8.3.1), so `_0` there is the empty set.
//! * A closing quotation mark has an opening one before it.

use super::{Context, Frame, FrameKind, Parser};
use crate::{
	bars::ends_operand,
	diag::{Diagnostic, DiagnosticCode},
	map::Part,
	nemeth::symbols::{self as nem, CLOSE_QUOTES, OPEN_QUOTES, Sign},
	symbols::{self as sym, OperatorClass, closing_quote, operator_class},
	text::Span,
	tree::{Node, NodeId, NodeKind},
};

/// An opening quotation mark that has not been closed.
struct OpenQuote {
	sign: &'static Sign,
	node: NodeId,
	span: Span,
	/// Where it ends.
	end: usize,
	/// What else its cells could be.
	other: &'static str,
}

/// The quotation marks that are open, in order.
#[derive(Default)]
pub(super) struct Quotes {
	open: Vec<OpenQuote>,
	/// How many of them are single.
	single: usize,
}

impl Quotes {
	/// True if there is one that `close` could close.
	fn holds(&self, close: &Sign) -> bool {
		if close.print == sym::CLOSE_SINGLE_QUOTE { self.single > 0 } else { self.open.len() > self.single }
	}

	fn push(&mut self, quote: OpenQuote) {
		self.single += usize::from(quote.sign.print == sym::OPEN_SINGLE_QUOTE);
		self.open.push(quote);
	}

	/// Takes off the last one that `close` goes with, and returns those that were opened after it.
	fn close(&mut self, close: &Sign) -> Vec<OpenQuote> {
		let found = self.open.iter().rposition(|quote| closing_quote(quote.sign.print) == Some(close.print));
		let Some(at) = found else { return Vec::new() };
		let closed = self.open.split_off(at);
		self.single -= closed.iter().filter(|quote| quote.sign.print == sym::OPEN_SINGLE_QUOTE).count();
		closed.into_iter().skip(1).collect()
	}
}

pub(super) fn closes_quotation(node: &Node) -> bool {
	matches!(&node.kind, NodeKind::Operator(op) if operator_class(op) == OperatorClass::CloseQuote)
}

impl Parser<'_> {
	/// The closing quotation mark at `i`, without any indicator, if there is an opening one for it.
	pub(super) fn closes_quotation_at(&self, i: usize) -> Option<&'static Sign> {
		let sign = self.sign_at(i, CLOSE_QUOTES)?;
		self.quotes.holds(sign).then_some(sign)
	}

	/// The closing quotation mark whose punctuation indicator is at `i`.
	pub(super) fn closing_quote_at(&self, i: usize) -> Option<&'static Sign> {
		let sign = self.sign_at(i + 1, CLOSE_QUOTES)?;
		// Nothing else is written so. And the empty set would have a space after the comma (Rule 8.6.2).
		if sign.print != sym::CLOSE_QUOTE || (i > 0 && self.cell(i - 1) == Some(nem::DOT6)) {
			return Some(sign);
		}
		self.closes_quotation_at(i + 1)?;
		// The empty set has something before it that it could not be the end of, or the closing mark still to come.
		let begins = i == 0
			|| self.is_blank(i - 1)
			|| self.ascii(i - 1) == Some('(')
			// After dots 4-6 this is the end of a theta.
			|| (self.ascii(i - 1) == Some('?') && !(i > 1 && self.ascii(i - 2) == Some('.')))
			|| (self.ascii(i - 1) == Some('/') && !(i > 1 && self.ascii(i - 2) == Some('_')))
			|| self.quotes.open.last().is_some_and(|quote| quote.end == i);
		(!begins && !self.at(i + 2, nem::EMPTY_SET.braille)).then_some(sign)
	}

	/// The opening quotation mark at `i`, and the cell it begins at after any punctuation indicator.
	fn opening_quote_at(&self, i: usize) -> Option<(usize, &'static Sign)> {
		let at = i + usize::from(self.cell(i) == Some(nem::DOTS456));
		let sign = self.sign_at(at, OPEN_QUOTES)?;
		if sign.print == sym::OPEN_SINGLE_QUOTE {
			// Dot 6 before a digit is also a comma that has no space after it, or that groups the digits of a numeral.
			let comma = at == i && !(self.context.wants_numeric_indicator() && self.begins_quotation(i + 2));
			return (!comma && !self.begins_group_item()).then_some((at, sign));
		}
		if at > i {
			let after_operand = self.stack.last().is_some_and(|top| ends_operand(&top.items));
			return (!after_operand || self.context == Context::Dash).then_some((at, sign));
		}
		// Rule 8.3.4: after another mark there is no indicator.
		let after_mark =
			self.context == Context::Punctuation && self.stack.last().is_some_and(|top| ends_operand(&top.items));
		let possible = self.context.wants_numeric_indicator() && !self.begins_group_item() && !after_mark;
		(possible && self.begins_quotation(i + 1)).then_some((at, sign))
	}

	/// True if what is at `i` could be the first thing in quotation marks, after cells that would otherwise be the digit 8.
	fn begins_quotation(&self, i: usize) -> bool {
		// An ellipsis applies to the mark before it (Rule 8.8.2).
		if self.ellipsis_at(i) || self.sign_at(i, OPEN_QUOTES).is_some() || self.comparison_sign(i).is_some() {
			return true;
		}
		let Some(cell) = self.ascii(i) else { return false };
		match cell {
			' ' | '/' | ')' | ']' | '[' | '&' | '\'' | '^' | '%' | '<' => false,
			'0'..='9' => self.closes_quotation_at(i).is_some(),
			// A numeral in quotation marks has the numeric indicator.
			'.' | ',' => !self.is_digit(i + 1) && self.ascii(i + 1).is_some_and(|c| c != ' ' && c != ')'),
			'"' => self.announces(i),
			'_' => {
				let braille = nem::EMPTY_SET.braille;
				let empty_set = self.at(i, braille) && self.at(i + braille.len(), braille);
				let sign = matches!(self.ascii(i + 1), Some('*'));
				empty_set || sign
			}
			'@' => !self.close_sign_at(i),
			_ => true,
		}
	}

	/// True if a quotation mark or a dash that print has a space before is at `i`, which comes after a space.
	pub(super) fn quotation_or_dash_at(&self, i: usize) -> bool {
		self.dash_at(i)
			|| (self.sign_at(i, OPEN_QUOTES).is_some_and(|sign| self.begins_quotation(i + sign.braille.len())))
	}

	/// Reads the quotation mark at `i`, if there is one.
	pub(super) fn quotation_mark(&mut self, i: usize) -> Option<usize> {
		if let Some((at, sign)) = self.opening_quote_at(i) {
			let end = self.punctuation(i, at, sign);
			self.context = Context::OpenQuote;
			let other = match sign.print {
				sym::OPEN_SINGLE_QUOTE => "a comma and a numeral with no numeric indicator",
				_ if at > i => "a question mark",
				_ => "the numeral 8 with no numeric indicator",
			};
			if let Some(node) = self.top().items.last().map(|node| node.id) {
				self.quotes.push(OpenQuote { sign, node, span: self.span(i, end), end, other });
			}
			return Some(end);
		}
		// Rules 8.3.2 and 8.3.4: with no indicator after a word, or after another mark.
		let bare = self.mark_after_word == Some(i) || self.context.after_mark();
		let (at, sign) = match self.closing_quote_at(i).filter(|_| self.cell(i) == Some(nem::DOTS456)) {
			Some(sign) => (i + 1, sign),
			None if bare => (i, self.closes_quotation_at(i)?),
			None => return None,
		};
		// The radical sign may be what is quoted (Example 8-16).
		let start = self.offset(i);
		while matches!(self.top(), Frame { kind: FrameKind::Radical { .. }, items, .. } if items.is_empty()) {
			self.pop_open(start);
		}
		let end = self.punctuation(i, at, sign);
		if self.mark_after_word == Some(i) && self.cell(end) == Some(nem::LITERARY_COMMA) {
			// It is still the comma of a word.
			self.mark_after_word = Some(end);
		}
		for left in self.quotes.close(sign) {
			self.unclosed_quote(&left);
		}
		Some(end)
	}

	/// True if two hyphens and no more, or three, begin at `i`. Two minus signs in a row have a dot 5 between them (Rule 20.6), so hyphens that touch are a dash.
	pub(super) fn dash_at(&self, i: usize) -> bool {
		matches!(self.hyphens_at(i, 4), 2 | 3)
	}

	/// How many hyphens there are at `i`, up to `most`.
	pub(super) fn hyphens_at(&self, i: usize, most: usize) -> usize {
		(i..self.cells.len()).take(most).take_while(|&j| self.ascii(j) == Some('-')).count()
	}

	/// Reads the dash at `i`, if there is one (Rule 8.7).
	pub(super) fn dash(&mut self, i: usize) -> Option<usize> {
		let hyphens = self.hyphens_at(i, usize::MAX);
		if hyphens < 2 {
			return None;
		}
		if hyphens == 4 {
			return Some(self.left_out(i, i + hyphens, sym::BLANK, nem::LONG_DASH.name));
		}
		if hyphens > 4 {
			let message = "more than four hyphens side by side are not a sign of the code".to_string();
			return Some(self.unknown(i, i + hyphens, DiagnosticCode::UnsupportedConstruct, message));
		}
		let j = i + nem::DASH.braille.len();
		let span = self.span(i, j);
		let node = self.sink.node(NodeKind::Operator(nem::DASH.print.to_string()), span);
		self.sink.seg(span, node.id, Part::Atom, nem::DASH.name);
		if hyphens == 3 {
			self.sink.diag_full(
				Diagnostic::new(
					DiagnosticCode::AmbiguousSymbol,
					self.span(i, i + 3),
					"read as a dash and a minus sign",
				)
				.with_node(node.id)
				.with_alternatives(&["a minus sign and a dash"]),
			);
		}
		self.push_item(node);
		for frame in &mut self.stack {
			frame.rules_out_list = true;
		}
		self.context = Context::Dash;
		Some(j)
	}

	/// Reports the opening quotation marks that nothing closed, whose cells may have been something else.
	pub(super) fn settle_quotes(&mut self) {
		for quote in std::mem::take(&mut self.quotes.open) {
			self.unclosed_quote(&quote);
		}
	}

	fn unclosed_quote(&mut self, quote: &OpenQuote) {
		let message = "read as an opening quotation mark, though no closing one comes after it";
		self.sink.diag_full(
			Diagnostic::new(DiagnosticCode::AmbiguousSymbol, quote.span, message)
				.with_node(quote.node)
				.with_alternatives(&[quote.other]),
		);
	}
}
