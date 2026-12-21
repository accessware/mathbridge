//! Radicals (Rule 16).

use super::{Context, DiagnosticCode, Frame, FrameKind, NodeKind, Parser, Part, Slot, Span};

impl<'a> Parser<'a> {
	/// Rule 16.3: a radical inside `n` others takes `n` order-of-radical indicators.
	fn check_radical_order(&mut self, order: usize, span: Span) {
		let expected = self
			.stack
			.iter()
			.filter(|f| matches!(f.kind, FrameKind::Radical { .. } | FrameKind::RadicalIndex { .. }))
			.count();
		if order != expected {
			self.sink.diag(
				DiagnosticCode::MisplacedIndicator,
				span,
				format!(
					"a radical nested this deeply takes {expected} order-of-radical indicator(s), not {order} \
					 (Nemeth Rule 16.3)"
				),
			);
		}
	}

	pub(super) fn radical_sign(&mut self, i: usize, j: usize, order: usize) -> usize {
		let span = self.span(i, j);
		// Rule 16.2, 16.3: the radical sign that follows an index carries no order-of-radical indicators of its own.
		let index = self.stack.iter().rposition(|f| matches!(f.kind, FrameKind::RadicalIndex { .. }));
		if let (0, Some(index)) = (order, index) {
			self.unwind_to(index, span);
			let frame = self.stack.last_mut().expect("the root frame is never popped");
			let items = std::mem::take(&mut frame.items);
			frame.markers.clear();
			let row_span = Span::new(frame.content_start, span.start.max(frame.content_start));
			let id = frame.id;
			frame.content_start = span.end;
			let row = self.sink.node(NodeKind::Row(items), row_span);
			let frame = self.top();
			if let FrameKind::RadicalIndex { order } = frame.kind {
				frame.kind = FrameKind::Radical { order, index: Some(row), sign: span };
			}
			self.sink.seg(span, id, Part::Before(Slot::Radicand), "radical sign");
			self.context = Context::Other;
			return j;
		}
		if !self.can_push() {
			return self.too_deep(i, j);
		}
		self.check_radical_order(order, span);
		let id = self.sink.fresh();
		self.sink.seg(span, id, Part::Open, "radical sign");
		self.stack.push(Frame::new(FrameKind::Radical { order, index: None, sign: span }, id, span.start, span.end));
		self.context = Context::Other;
		j
	}

	pub(super) fn open_index(&mut self, i: usize, j: usize, order: usize) -> usize {
		if !self.can_push() {
			return self.too_deep(i, j);
		}
		let span = self.span(i, j);
		self.check_radical_order(order, span);
		let id = self.sink.fresh();
		self.sink.seg(span, id, Part::Open, "index-of-radical indicator");
		self.stack.push(Frame::new(FrameKind::RadicalIndex { order }, id, span.start, span.end));
		self.context = Context::Other;
		j
	}

	pub(super) fn terminate_radical(&mut self, i: usize, j: usize, order: usize) -> usize {
		let innermost = self.stack.iter().rposition(|f| {
			matches!(
				f.kind,
				FrameKind::Modifier(_) | FrameKind::Radical { order: 0, .. } | FrameKind::RadicalIndex { order: 0 }
			)
		});
		if order == 0
			&& let Some(index) = innermost
			&& matches!(self.stack[index].kind, FrameKind::Modifier(_))
		{
			return self.end_modified(i, index);
		}
		let span = self.span(i, j);
		let is_radical = |f: &Frame, exact: bool| match f.kind {
			FrameKind::Radical { order: o, .. } | FrameKind::RadicalIndex { order: o } => !exact || o == order,
			_ => false,
		};
		let exact = self.stack.iter().rposition(|f| is_radical(f, true));
		let Some(index) = exact.or_else(|| self.stack.iter().rposition(|f| is_radical(f, false))) else {
			let message = "a termination indicator with nothing open for it to end".to_string();
			return self.unknown(i, j, DiagnosticCode::UnmatchedClose, message);
		};
		self.unwind_to(index, span);
		if exact.is_none() {
			self.sink.diag(
				DiagnosticCode::MisplacedIndicator,
				span,
				"this termination indicator does not carry the same order-of-radical indicators as its radical \
				 (Nemeth Rule 16.3)",
			);
		}
		if let Some(frame) = self.stack.pop() {
			if matches!(frame.kind, FrameKind::RadicalIndex { .. }) {
				self.sink.diag(
					DiagnosticCode::UnexpectedToken,
					span,
					"the radical is terminated before its radical sign",
				);
			}
			self.sink.seg(span, frame.id, Part::Close, "termination indicator");
			let node = self.build(frame, span.start, span.end, None, true);
			self.push_item(node);
		}
		self.context = Context::Other;
		j
	}
}
