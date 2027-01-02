//! Grouping signs and vertical bars (Rule 19).

use super::{
	Context, Diagnostic, DiagnosticCode, Frame, FrameKind, NodeKind, Parser, Part, Sign, could_pair_otherwise,
	ends_operand, nem, sym,
};

impl<'a> Parser<'a> {
	pub(super) fn open_group(&mut self, i: usize, sign: &'static Sign) -> usize {
		let j = i + sign.braille.len();
		if !self.can_push() {
			return self.too_deep(i, j);
		}
		let span = self.span(i, j);
		let id = self.sink.fresh();
		self.sink.seg(span, id, Part::Open, sign.name);
		let mut frame = Frame::new(FrameKind::Group { open: sign }, id, span.start, span.end);
		frame.reported = self.sink.reported();
		self.stack.push(frame);
		self.context = Context::Open;
		j
	}

	pub(super) fn close_group(&mut self, i: usize, sign: &'static Sign) -> usize {
		let j = i + sign.braille.len();
		let span = self.span(i, j);
		// Any right grouping sign closes the nearest open group; `[0, 1)` is legitimate notation. A vertical bar pairs only with another.
		let bar = sign.print == sym::BAR;
		let partner = |f: &Frame| matches!(f.kind, FrameKind::Group { .. }) && f.is_bar_group() == bar;
		match self.stack.iter().rposition(partner) {
			Some(index) => {
				self.unwind_to(index, span);
				if let Some(mut frame) = self.stack.pop() {
					self.sink.seg(span, frame.id, Part::Close, sign.name);
					self.check_item_numerals(&frame);
					if !frame.gaps.is_empty() {
						self.one_row(&mut frame, span.start);
					}
					let node = self.build(frame, span.start, span.end, Some(sign), true);
					self.push_item(node);
				}
			}
			None => {
				// Rule 19.1.2: unbalanced grouping signs are kept.
				let node = self.sink.node(NodeKind::Operator(sign.print.to_string()), span);
				self.sink.seg(span, node.id, Part::Atom, sign.name);
				let message = format!("this {} closes nothing", sign.name);
				self.sink.diag_full(Diagnostic::new(DiagnosticCode::UnmatchedClose, span, message).with_node(node.id));
				self.push_item(node);
			}
		}
		self.context = Context::Other;
		j
	}

	/// A vertical bar, whose one cell is both the left sign and the right one. See [`crate::bars`].
	pub(super) fn bar(&mut self, i: usize) -> usize {
		// A function name and its space, and the multipurpose indicator of Rule 24.1.i, are followed by a left bar.
		let left = matches!(self.context, Context::FunctionSpace | Context::BetweenBars);
		let after_operand = self.context != Context::FunctionSpace && ends_operand(&self.top().items);
		let frame = self.top();
		if after_operand && !left && frame.is_bar_group() {
			return self.close_group(i, &nem::BAR);
		}
		if after_operand && self.level_step(i + 1).is_some() {
			// What is between two bars does not begin with a script, so this bar carries it (Examples 19-28, 19-29, and 24-22).
			let span = self.span(i, i + 1);
			let node = self.sink.node(NodeKind::Operator(sym::BAR.to_string()), span);
			self.sink.seg(span, node.id, Part::Atom, nem::BAR.name);
			self.push_item(node);
			self.context = Context::Other;
			return i + 1;
		}
		let frame = self.top();
		if after_operand && could_pair_otherwise(&frame.items) {
			self.sink.diag_full(
				Diagnostic::new(DiagnosticCode::AmbiguousSymbol, self.span(i, i + 1), "read as a left vertical bar")
					.with_alternatives(&["a right vertical bar, with the bars before it paired differently"]),
			);
		}
		let segment = self.sink.mark();
		let height = self.stack.len();
		let j = self.open_group(i, &nem::BAR);
		if self.stack.len() > height {
			let frame = self.top();
			frame.bar_segment = segment;
			frame.after_operand = after_operand;
		}
		j
	}
}
