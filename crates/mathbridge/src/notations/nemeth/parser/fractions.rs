//! Fractions (Rule 13).

use super::{Context, DiagnosticCode, Frame, FrameKind, Node, NodeKind, Parser, Part, Slot, Span, letters, nem};

impl<'a> Parser<'a> {
	pub(super) fn open_fraction(&mut self, i: usize, j: usize, order: usize, mixed: bool) -> usize {
		if !self.can_push() {
			return self.too_deep(i, j);
		}
		let span = self.span(i, j);
		if mixed {
			let after_whole_number = matches!(
				self.top().items.last(),
				Some(Node { kind: NodeKind::Number(t), .. }) if t.bytes().all(|b| b.is_ascii_digit())
			);
			if !after_whole_number {
				self.sink.diag(
					DiagnosticCode::MisplacedIndicator,
					span,
					"the mixed-number fraction indicator is used only after a whole number (Nemeth Rule 13.4)",
				);
			}
		}
		let id = self.sink.fresh();
		self.sink.seg(span, id, Part::Open, "opening fraction indicator");
		self.stack.push(Frame::new(FrameKind::Fraction { order, mixed, numerator: None }, id, span.start, span.end));
		self.context = Context::Other;
		j
	}

	pub(super) fn fraction_line(&mut self, i: usize, j: usize, order: usize) -> usize {
		let span = self.span(i, j);
		let awaiting = |f: &Frame, exact: bool| matches!(f.kind, FrameKind::Fraction { order: o, numerator: None, .. } if !exact || o == order);
		let exact = self.stack.iter().rposition(|f| awaiting(f, true));
		let Some(index) = exact.or_else(|| self.stack.iter().rposition(|f| awaiting(f, false))) else {
			let message = "a fraction line with no fraction open that still lacks one".to_string();
			return self.unknown(i, j, DiagnosticCode::UnexpectedToken, message);
		};
		self.unwind_to(index, span);
		if exact.is_none() {
			self.sink.diag(
				DiagnosticCode::MisplacedIndicator,
				span,
				"this fraction line does not match the opening fraction indicator (Nemeth Rule 13.6)",
			);
		}
		let frame = self.stack.last_mut().expect("the root frame is never popped");
		let items = std::mem::take(&mut frame.items);
		frame.markers.clear();
		let row_span = Span::new(frame.content_start, span.start.max(frame.content_start));
		let id = frame.id;
		frame.content_start = span.end;
		let row = self.sink.node(NodeKind::Row(items), row_span);
		if let FrameKind::Fraction { numerator, .. } = &mut self.top().kind {
			*numerator = Some(row);
		}
		self.sink.seg(span, id, Part::Before(Slot::Denominator), "fraction line");
		self.context = Context::Other;
		j
	}

	/// Rule 13.2.2: fraction indicators also enclose a fraction that print shows with a diagonal line when its parts are raised and lowered or set small. The line is then `_/`, with one dot 6 before it for each order of complexity (the list of fraction lines at the head of Rule 13).
	///
	/// That reading applies only directly inside fraction indicators that still lack their line. Anywhere else, `_/` is a slash between two expressions on the same level (Rule 13.3.2), as in Example 13-25, where the slashes inside a complex fraction are not its line.
	///
	/// The tree has one kind of fraction, so the line is read as a horizontal one and the loss is reported.
	pub(super) fn diagonal_fraction_line(&mut self, i: usize) -> Option<usize> {
		// Cached, since this is asked at every cell of a run of dot 6.
		let j = self.run_end(i, nem::DOT6);
		let order = j - i;
		if self.cell(j) != Some(nem::DOTS456) || self.cell(j + 1) != Some(nem::FRACTION_LINE) {
			return None;
		}
		let awaiting =
			matches!(self.stack.last()?.kind, FrameKind::Fraction { order: o, numerator: None, .. } if o == order);
		if !awaiting {
			return None;
		}
		let span = self.span(i, j + 2);
		let next = self.fraction_line(i, j + 2, order);
		self.sink.diag(
			DiagnosticCode::UnsupportedConstruct,
			span,
			"a diagonal fraction line inside fraction indicators (Nemeth Rule 13.2.2) is read as a horizontal one; the difference is not kept",
		);
		Some(next)
	}

	pub(super) fn close_fraction(&mut self, i: usize, j: usize, order: usize, mixed: bool) -> usize {
		let span = self.span(i, j);
		let exact = self.stack.iter().rposition(
			|f| matches!(f.kind, FrameKind::Fraction { order: o, mixed: m, .. } if o == order && m == mixed),
		);
		let any = || self.stack.iter().rposition(|f| matches!(f.kind, FrameKind::Fraction { .. }));
		let Some(index) = exact.or_else(any) else {
			let message = "a closing fraction indicator with no fraction open".to_string();
			return self.unknown(i, j, DiagnosticCode::UnmatchedClose, message);
		};
		self.unwind_to(index, span);
		if exact.is_none() {
			self.sink.diag(
				DiagnosticCode::MisplacedIndicator,
				span,
				"this closing fraction indicator does not match the opening one (Nemeth Rule 13)",
			);
		}
		if let Some(frame) = self.stack.pop() {
			if matches!(frame.kind, FrameKind::Fraction { numerator: None, .. }) {
				self.sink.diag(
					DiagnosticCode::UnexpectedToken,
					span,
					"the fraction is closed before its fraction line",
				);
			}
			self.sink.seg(span, frame.id, Part::Close, "closing fraction indicator");
			let node = self.build(frame, span.start, span.end, None, true);
			self.push_item(node);
		}
		self.context = Context::Other;
		j
	}

	/// Whether a numeral, perhaps with a decimal point first, begins at `i`.
	pub(super) fn numeral_at(&self, i: usize) -> bool {
		self.is_digit(i) || (self.cell(i) == Some(nem::DOTS46) && self.digits_at(i + 1))
	}

	pub(super) fn numeric_indicator_or_fraction_close(&mut self, i: usize) -> usize {
		let numeral_follows = self.numeral_at(i + 1);
		let span = self.span(i, i + 1);
		// Rule 7.2: after a numeral in a typeface, the numeric indicator begins one in regular type (Example 7-12).
		let after_typeform = self.typeform_end == Some(i) && numeral_follows;
		// Rule 3.3.9: after the hyphen of `type-2`.
		let after_hyphen = numeral_follows
			&& matches!(self.top().items.last(), Some(Node { kind: NodeKind::Text(text), .. }) if text.ends_with('-'));
		if self.context.wants_numeric_indicator()
			|| (self.context == Context::Unknown && numeral_follows)
			|| after_typeform
			|| after_hyphen
		{
			// Rule 3.3.1.
			let owner = self.top().id;
			self.sink.seg(span, owner, Part::Extra, "numeric indicator");
			if i + 1 >= self.cells.len() {
				self.sink.diag(DiagnosticCode::PartialToken, span, "a numeric indicator with no numeral after it yet");
			} else if self.cell(i + 1).and_then(letters::cell_letter).is_some() {
				self.sink.diag(
					DiagnosticCode::UnsupportedConstruct,
					span,
					"a numeric indicator before a letter begins a numeral that uses letters as digits (Nemeth Rule \
					 3.6), which is not supported; the letters are read as letters",
				);
			} else if !numeral_follows {
				self.sink.diag(
					DiagnosticCode::MisplacedIndicator,
					span,
					"a numeric indicator that is not followed by a numeral",
				);
			} else if self.begins_group_item() {
				self.top().item_numerals.push((span, true));
			}
			self.context = Context::Numeric;
			return i + 1;
		}
		let fraction_open = self.stack.iter().any(|f| matches!(f.kind, FrameKind::Fraction { .. }));
		if fraction_open && !(numeral_follows && self.context == Context::Open) {
			return self.close_fraction(i, i + 1, 0, false);
		}
		if numeral_follows {
			let owner = self.top().id;
			self.sink.seg(span, owner, Part::Extra, "numeric indicator");
			self.sink.diag(
				DiagnosticCode::MisplacedIndicator,
				span,
				"the numeric indicator is not used after a sign, a letter, or an indicator (Nemeth Rule 3.4.1)",
			);
			self.context = Context::Numeric;
			return i + 1;
		}
		let message = "a closing fraction indicator with no fraction open".to_string();
		self.unknown(i, i + 1, DiagnosticCode::UnmatchedClose, message)
	}

	// ----- radicals (Rule 16) -----
}
