//! Things printed directly over and under an expression (Rule 15).
//!
//! The multipurpose indicator comes before the expression, and shows that something will be over or under it. What that is comes after it. The same cell also keeps a numeral from being read as a subscript, and returns to the baseline, so a dot 5 that could be any of these is noted as a [`Marker`], and nothing more. When the directly-over or directly-under indicator comes, the marker shows where the expression it belongs to began, and a [`FrameKind::Modifier`] is opened.

use super::{
	Context, DiagnosticCode, Frame, FrameKind, Node, NodeId, NodeKind, Parser, Part, Slot, Span, letters, nem,
	operator_class, sym,
};
use crate::{
	modified::{Modifiers, core_sign, enlarged, modify},
	symbols::{OperatorClass, single_char},
};

/// How far ahead to look for what a dot 5 or a directly-over indicator belongs to.
const FAR: usize = 1024;

/// A dot 5 that an expression with something over or under it may begin after.
pub(super) struct Marker {
	/// How many items the frame held.
	at: usize,
	/// The indicator.
	span: Span,
	/// How many segments there were before it.
	from: usize,
	/// What comes after it shows that it begins such an expression.
	announces: bool,
	/// It returned to the baseline.
	baseline: bool,
}

impl Marker {
	/// The same, in a row where `before` more items come first.
	pub(super) fn moved(self, before: usize) -> Marker {
		Marker { at: self.at + before, ..self }
	}

	/// The indicator.
	pub(super) fn span(&self) -> Span {
		self.span
	}
}

/// What is known of the modifiers while they are being read.
pub(super) struct Reading {
	/// What they are over and under.
	base: Node,
	unders: Vec<Node>,
	overs: Vec<Node>,
	/// The part being read is over the base, and not under it.
	over: bool,
	/// How many segments there were before all of this.
	from: usize,
	/// The ids of the nodes to be built, the innermost first.
	ids: Vec<NodeId>,
}

impl Parser<'_> {
	/// Notes a dot 5, which has been read. `i` is its cell.
	pub(super) fn mark(&mut self, i: usize, from: usize, baseline: bool) {
		let span = self.span(i, i + 1);
		let announces = !baseline && self.announces(i);
		// Nowhere here is one needed for anything else.
		let no_other_use = matches!(
			self.context,
			Context::Start
				| Context::Space
				| Context::ComparisonSpace
				| Context::CommaSpace
				| Context::PunctuationSpace
				| Context::FunctionSpace
				| Context::Open
				| Context::OpenQuote
				| Context::Modifies
		);
		if no_other_use && !baseline {
			self.announced.push(span);
		}
		self.before_marker = self.context;
		self.context = if announces { Context::Modifies } else { Context::Other };
		let frame = self.top();
		frame.markers.push(Marker { at: frame.items.len(), span, from, announces, baseline });
	}

	/// True if what follows the dot 5 at `i` is an expression that something turns out to be over or under.
	pub(super) fn announces(&self, i: usize) -> bool {
		let Some(known) = self.announcing.get(i) else { return self.looks_announcing(i) };
		if let Some(answer) = known.get() {
			return answer;
		}
		let answer = self.looks_announcing(i);
		known.set(Some(answer));
		answer
	}

	/// [`Parser::announces`], worked out.
	fn looks_announcing(&self, i: usize) -> bool {
		// Some signs of comparison have a dot 5 in them, which is not waiting for anything: `""k<a]`.
		if (i == 0 || self.is_blank(i - 1)) && self.modified_comparison_at(i) {
			return true;
		}
		// What has to end before the expression does: radicals, and modifiers of other expressions.
		let mut inside = 0usize;
		// The dots 5 that have not found their modifiers.
		let mut waiting = 0usize;
		let mut in_script = false;
		for j in i + 1..self.cells.len().min(i + FAR) {
			match self.ascii(j) {
				Some('^' | ';') => in_script = true,
				Some(' ') => in_script = false,
				Some('"') if in_script && !matches!(self.ascii(j - 1), Some('^' | ';')) => in_script = false,
				Some('"') => {
					in_script = false;
					waiting += 1;
				}
				Some('>') => inside += 1,
				Some(']') => match inside.checked_sub(1) {
					Some(left) => inside = left,
					None => return false,
				},
				Some('<' | '%') if inside == 0 && self.begins_modifier(j) => {
					if waiting == 0 {
						return true;
					}
					waiting -= 1;
					inside += 1;
				}
				_ => {}
			}
		}
		false
	}

	/// True if the `<` or `%` at `i` is an indicator of its own, and not part of another sign or the beginning of the index of a radical.
	fn begins_modifier(&self, i: usize) -> bool {
		let before = i.checked_sub(1).and_then(|before| self.ascii(before));
		if self.cell(i) == Some(nem::UNDER) {
			return !matches!(before, Some('_' | '.' | '@' | '$' | ';'));
		}
		!matches!(before, Some('_' | '$' | '.')) && !self.radical_first(i + 1)
	}

	/// True if a radical sign comes at or after `i` before any termination indicator.
	fn radical_first(&self, i: usize) -> bool {
		self.ends.get(i).is_some_and(|end| *end == Some(nem::RADICAL))
	}

	/// True if what begins at `i` comes to a termination indicator of its own before any radical sign, so that it is not the index of a radical.
	pub(super) fn termination_first(&self, i: usize) -> bool {
		let mut inside = 0usize;
		for j in i..self.cells.len().min(i + FAR) {
			match self.cell(j) {
				Some(nem::DOT5) if self.announces(j) => inside += 1,
				Some(nem::TERMINATION) if inside == 0 => return true,
				Some(nem::TERMINATION) => inside -= 1,
				Some(nem::RADICAL) if inside == 0 => return false,
				_ => {}
			}
		}
		false
	}

	/// The frame that a directly-over or directly-under indicator here belongs to: one that is reading modifiers, or that has a dot 5 in it.
	fn modifying_frame(&self) -> Option<usize> {
		for (index, frame) in self.stack.iter().enumerate().rev() {
			if matches!(frame.kind, FrameKind::Modifier(_)) || !frame.markers.is_empty() {
				return Some(index);
			}
			if !frame.is_script() && !frame.may_be_single_bar() {
				return None;
			}
		}
		None
	}

	/// True if there is something here that a directly-over indicator could belong to.
	pub(super) fn waits_for_modifier(&self) -> bool {
		self.modifying_frame().is_some()
	}

	/// True if a directly-over or directly-under indicator is at `i`.
	pub(super) fn modifier_indicator_at(&self, i: usize) -> bool {
		match self.cell(i) {
			Some(nem::UNDER) => self.modifying_frame().is_some(),
			Some(nem::OVER) => self.modifying_frame().is_some_and(|frame| !self.begins_index(i, frame)),
			_ => false,
		}
	}

	/// Whether the `<` at `i` is an index-of-radical indicator, where there is something in the frame at `index` that it could as well put a modifier over.
	fn begins_index(&self, i: usize, index: usize) -> bool {
		let frame = &self.stack[index];
		let mut run = 1;
		while self.cell(i + run) == Some(nem::OVER) {
			run += 1;
		}
		if run > 1 || self.cell(i + 1) == Some(nem::RADICAL) {
			return false;
		}
		let nested = frame.markers.iter().any(|marker| marker.announces);
		if let (FrameKind::Modifier(reading), false) = (&frame.kind, nested)
			&& reading.over
			&& self.radical_first(i + 1)
		{
			// Another over the same would be of the second order.
			return true;
		}
		let radical_first = self.radical_first(i + 1);
		let from = frame.markers.iter().rfind(|marker| marker.announces).or(frame.markers.last()).map_or(0, |m| m.at);
		if frame.items.len() <= from && index + 1 == self.stack.len() {
			// There is nothing yet for it to be over.
			return radical_first;
		}
		// `"x<a>2]]` is a radical over x, and `"a<3>x]<:]` is a bar over a cube root: what comes after the radical tells. What is open here needs termination indicators of its own.
		let mut needed = self
			.stack
			.iter()
			.filter(|frame| matches!(frame.kind, FrameKind::Radical { .. } | FrameKind::Modifier(_)))
			.count();
		let mut inside = 0usize;
		let mut passed = false;
		for j in i + 1..self.cells.len().min(i + FAR) {
			match self.cell(j) {
				Some(nem::RADICAL) => {
					inside += 1;
					passed = true;
				}
				Some(nem::TERMINATION) if inside > 0 => inside -= 1,
				Some(nem::TERMINATION) if needed == 0 => return false,
				Some(nem::TERMINATION) => needed -= 1,
				Some(nem::UNDER) if inside == 0 && passed && self.begins_modifier(j) => return true,
				Some(nem::OVER) if inside == 0 && self.begins_modifier(j) => {
					return passed && self.cell(j + 1) != Some(nem::OVER);
				}
				_ => {}
			}
		}
		passed && inside == 0
	}

	/// Reads the directly-over or directly-under indicator at `i`.
	pub(super) fn modifier(&mut self, i: usize) -> usize {
		let cell = self.cell(i);
		let over = cell == Some(nem::OVER);
		let j = cell.map_or(i + 1, |cell| self.run_end(i, cell));
		let Some(index) = self.modifying_frame() else {
			return self.modifier_of_nothing(i);
		};
		let span = self.span(i, j);
		self.unwind_to(index, span);
		let (slot, label) =
			if over { (Slot::Over, "directly-over indicator") } else { (Slot::Under, "directly-under indicator") };
		let nested = self.top().markers.iter().any(|marker| marker.announces);
		if matches!(self.top().kind, FrameKind::Modifier(_)) && !nested {
			self.end_modifier(span);
			let (expected, below) = match &self.top().kind {
				FrameKind::Modifier(reading) => {
					let same = if over { &reading.overs } else { &reading.unders };
					(same.len() + 1, over || reading.overs.is_empty())
				}
				_ => (1, true),
			};
			let message = if !below {
				Some("what is under an expression is indicated before what is over it (Nemeth Rule 15.4)")
			} else if expected != j - i {
				Some(
					"the number of directly-over or directly-under indicators says how many modifiers from the \
					 expression this is (Nemeth Rule 15.3)",
				)
			} else {
				None
			};
			if let Some(message) = message {
				self.sink.diag(DiagnosticCode::MisplacedIndicator, span, message);
			}
			let fresh = self.sink.fresh();
			let frame = self.top();
			frame.content_start = span.end;
			if let FrameKind::Modifier(reading) = &mut frame.kind {
				reading.over = over;
				if reading.ids.len() < expected {
					reading.ids.push(fresh);
				}
				let id = reading.ids[expected - 1];
				self.sink.seg(span, id, Part::Before(slot), label);
			}
			self.context = Context::Open;
			return j;
		}

		let depth = self.stack.len() - 1;
		// `(g;j"%a;j")` (Example 15-44): nothing but a return to the baseline, and nothing after that for anything to be under.
		let ended = self.termination_first(i + 1);
		let frame = self.top();
		// `(x;j"+1%k)`: with no termination indicator to come, what comes is the lower part of a binomial coefficient.
		let binomial = cell == Some(nem::UNDER)
			&& matches!(frame.kind, FrameKind::Group { open } if open.print == "(")
			&& frame.markers.iter().all(|marker| marker.baseline)
			&& !ended;
		if binomial || frame.markers.iter().all(|marker| marker.baseline && marker.at >= frame.items.len()) {
			return self.modifier_of_nothing(i);
		}
		let markers = &mut self.top().markers;
		let chosen = markers
			.iter()
			.rposition(|marker| marker.announces)
			.or_else(|| markers.iter().rposition(|marker| !marker.baseline))
			.unwrap_or(markers.len().saturating_sub(1));
		let marker = markers.drain(chosen..).next();
		let Some(marker) = marker else { return self.modifier_of_nothing(i) };
		let at = marker.at.min(self.top().items.len());
		let fits = self.can_push()
			&& self.stack[index].items[at..].iter().all(|item| self.sink.can_enclose(item, depth, true));
		if !fits {
			return self.too_deep(i, j);
		}
		if marker.baseline {
			let message = "the baseline indicator only ends the superscript or subscript; an expression with something \
			               over or under it has a multipurpose indicator of its own before it (Nemeth Rule 15.2.1)";
			self.sink.diag(DiagnosticCode::MissingIndicator, Span::empty(marker.span.end), message);
		} else if j - i > 1 {
			let message = "the first thing over or under an expression has one indicator (Nemeth Rule 15.3)";
			self.sink.diag(DiagnosticCode::MisplacedIndicator, span, message);
		}
		self.announced.retain(|span| *span != marker.span);
		let mut items = self.top().items.split_off(at);
		let base = match items.len() {
			1 => items.remove(0),
			_ => self.sink.node(NodeKind::Row(items), Span::new(marker.span.end, span.start.max(marker.span.end))),
		};
		let id = self.sink.fresh();
		if !marker.baseline {
			self.sink.claim(marker.from, marker.span, id, Part::Open, "multipurpose indicator");
		}
		self.sink.seg(span, id, Part::Before(slot), label);
		let reading = Reading { base, unders: Vec::new(), overs: Vec::new(), over, from: marker.from, ids: vec![id] };
		let start = if marker.baseline { marker.span.end } else { marker.span.start };
		self.stack.push(Frame::new(FrameKind::Modifier(Box::new(reading)), id, start, span.end));
		self.context = Context::Open;
		j
	}

	/// The row of the modifier being read is complete.
	fn end_modifier(&mut self, at: Span) {
		let frame = self.top();
		let items = std::mem::take(&mut frame.items);
		frame.markers.clear();
		let span = Span::new(frame.content_start, at.start.max(frame.content_start));
		let row = self.sink.node(NodeKind::Row(items), span);
		if let FrameKind::Modifier(reading) = &mut self.top().kind {
			(if reading.over { &mut reading.overs } else { &mut reading.unders }).push(row);
		}
	}

	/// A directly-over or directly-under indicator that no expression was announced for.
	fn modifier_of_nothing(&mut self, i: usize) -> usize {
		if self.cell(i) == Some(nem::UNDER)
			&& let Some(index) = self.stack.iter().rposition(|frame| !frame.is_script() && !frame.may_be_single_bar())
			&& matches!(self.stack[index].kind, FrameKind::Group { open } if open.print == "(")
		{
			return self.binomial(i, index);
		}
		let end = (i + 1..self.cells.len().min(i + FAR)).find(|&j| self.cell(j) == Some(nem::TERMINATION));
		let message = "an expression with something over or under it has the multipurpose indicator before it (Nemeth \
		               Rule 15.2.1), and there is none here";
		self.unknown(i, end.map_or(i + 1, |end| end + 1), DiagnosticCode::MissingIndicator, message.to_string())
	}

	/// The directly-under indicator at `i`, in the parentheses of the frame at `index` (Rule 15.6): what is in them so far is the upper part of a binomial coefficient, and what comes next the lower part.
	fn binomial(&mut self, i: usize, index: usize) -> usize {
		let span = self.span(i, i + 1);
		self.unwind_to(index, span);
		let depth = self.stack.len() - 1;
		if !self.can_push() || !self.stack[index].items.iter().all(|item| self.sink.can_enclose(item, depth, false)) {
			return self.too_deep(i, i + 1);
		}
		let frame = self.top();
		frame.markers.clear();
		// Its parts are not the items of a list (Rule 3.5.1).
		frame.rules_out_list = true;
		let items = std::mem::take(&mut frame.items);
		let start = frame.content_start;
		let upper = self.sink.node(NodeKind::Row(items), Span::new(start, span.start.max(start)));
		let id = self.sink.fresh();
		self.sink.seg(span, id, Part::Before(Slot::Lower), "directly-under indicator");
		self.stack.push(Frame::new(FrameKind::Stack { upper }, id, start, span.end));
		self.context = Context::Open;
		i + 1
	}

	/// The termination indicator at `i`, for the frame at `index`.
	pub(super) fn end_modified(&mut self, i: usize, index: usize) -> usize {
		let span = self.span(i, i + 1);
		self.unwind_to(index, span);
		if let Some(frame) = self.stack.pop() {
			self.sink.seg(span, frame.id, Part::Close, "termination indicator");
			let node = self.build(frame, span.start, span.end, None, true);
			let comparison = core_sign(&node).is_some_and(|op| operator_class(op) == OperatorClass::Comparison);
			if comparison {
				self.stack.iter_mut().for_each(|frame| frame.rules_out_list = true);
			}
			self.push_item(node);
			self.context = if comparison { Context::Comparison } else { Context::Other };
		}
		i + 1
	}

	/// Builds the nodes of a [`FrameKind::Modifier`] whose last row is `row`.
	pub(super) fn build_modified(&mut self, reading: Reading, row: Node, closed: bool, span: Span) -> Node {
		let Reading { mut base, mut unders, mut overs, over, from, ids } = reading;
		// One that is not closed is the last thing written, so it goes in the outermost node, whatever its place.
		let (last, slot) = if over { (&mut overs, Slot::Over) } else { (&mut unders, Slot::Under) };
		let mut unfinished = None;
		if closed {
			last.push(row);
		} else {
			unfinished = Some(row);
		}
		// Rule 20.4: a large sign is written as one of ordinary size.
		if let Some(large) = enlarged(&base, unders.iter().chain(&overs).chain(&unfinished)) {
			base.kind = NodeKind::Operator(large.to_string());
		}
		let mut layers = unders.len().max(overs.len());
		if unfinished.is_some() {
			// It needs a node whose place on its side is free.
			let taken = if over { overs.len() } else { unders.len() };
			layers = layers.max(taken + 1);
		}
		let mut unders = unders.into_iter();
		let mut overs = overs.into_iter();
		for layer in 0..layers {
			let (mut under, mut over_row, mut open) = (unders.next(), overs.next(), None);
			if layer + 1 == layers
				&& let Some(row) = unfinished.take()
			{
				*(if slot == Slot::Over { &mut over_row } else { &mut under }) = Some(row);
				open = Some(slot);
			}
			let id = ids.get(layer).copied().unwrap_or_else(|| self.sink.fresh());
			base = modify(&mut self.sink, from, id, base, Modifiers { under, over: over_row, open }, span);
		}
		// Each order of modifier is one more level of the tree.
		self.sink.item(base, self.stack.len().saturating_sub(1))
	}

	// ----- signs that stand alone over or under something -----

	/// Reads a sign that is all there is to a modifier, or one bar of several.
	pub(super) fn modifier_sign(&mut self, i: usize) -> Option<usize> {
		let top = self.stack.last()?;
		if !matches!(top.kind, FrameKind::Modifier(_)) {
			return None;
		}
		let caret = self.cell(i) == Some(nem::SUBSCRIPT) && matches!(self.cell(i + 1), Some(nem::OVER | nem::UNDER));
		if caret && top.items.is_empty() && self.cell(i + 2) == Some(nem::TERMINATION) {
			// Examples 15-73 and 15-74.
			let message = "a caret that points left or right is not supported".to_string();
			return Some(self.unknown(i, i + 2, DiagnosticCode::UnsupportedConstruct, message));
		}
		let only_bars = top.items.iter().all(|n| matches!(&n.kind, NodeKind::Operator(op) if op == sym::MACRON));
		let (j, print, name) = if only_bars && self.cell(i) == Some(nem::HORIZONTAL_BAR) {
			(i + 1, sym::MACRON, "horizontal bar")
		} else if top.items.is_empty() {
			let sign = self.sign_at(i, nem::MODIFIERS)?;
			let end = i + sign.braille.len();
			let ends = matches!(self.cell(end), Some(nem::TERMINATION | nem::OVER | nem::UNDER));
			if !ends && end < self.cells.len() {
				return None;
			}
			(end, sign.print, sign.name)
		} else {
			return None;
		};
		let span = self.span(i, j);
		let node = self.sink.node(NodeKind::Operator(print.to_string()), span);
		self.sink.seg(span, node.id, Part::Atom, name);
		self.push_item(node);
		self.context = Context::Other;
		Some(j)
	}

	// ----- the contracted form (Rules 15.2.2 and 15.2.3) -----

	/// Reads a bar over or under the one letter or digit before `i`.
	pub(super) fn contracted_bar(&mut self, i: usize, after_letter: bool) -> Option<usize> {
		let under = self.cell(i) == Some(nem::UNDER);
		let bar = if under { i + 1 } else { i };
		if self.cell(bar) != Some(nem::HORIZONTAL_BAR) {
			return None;
		}
		// `"x+y%:<:]` has both bars over and under all of it (Example 15-36).
		let goes_on =
			matches!(self.cell(bar + 1), Some(nem::OVER | nem::UNDER | nem::TERMINATION | nem::HORIZONTAL_BAR));
		if goes_on && under && self.modifying_frame().is_some() {
			return None;
		}
		let depth = self.stack.len() - 1;
		let last = self.stack.last()?.items.last()?;
		let fits = match &last.kind {
			NodeKind::Identifier(text) => {
				after_letter && single_char(text).and_then(letters::letter_spelling).is_some()
			}
			NodeKind::Number(_) => i > 0 && self.is_digit(i - 1),
			_ => false,
		};
		if !fits || !self.sink.can_wrap(last, depth) {
			return None;
		}
		let mut base = self.top().items.pop()?;
		let mut from = self.sink.mark().saturating_sub(1);
		if let Node { id, kind: NodeKind::Number(text) } = &base
			&& text.chars().count() > 1
		{
			// The bar is over the last digit only (Example 15-18). A digit in a typeface is more than one byte.
			let at = text.char_indices().last().map_or(0, |(at, _)| at);
			let (rest, digit) = text.split_at(at);
			let (rest, digit) = (NodeKind::Number(rest.to_string()), NodeKind::Number(digit.to_string()));
			let span = self.sink.span(*id);
			let last = self.span(i - 1, i);
			let rest = self.sink.node_with(*id, rest, Span::new(span.start, last.start));
			self.push_item(rest);
			base = self.sink.node(digit, last);
			self.sink.give(from..from + 1, base.id, false);
			self.sink.set_part(from, Part::Char(0), "digit");
		} else {
			from = 0;
		}
		let id = self.sink.fresh();
		let span = self.span(bar, bar + 1);
		let mark = self.sink.node(NodeKind::Operator(sym::MACRON.to_string()), span);
		if under {
			self.sink.seg(self.span(i, bar), id, Part::Before(Slot::Under), "directly-under indicator");
		}
		self.sink.seg(span, mark.id, Part::Atom, "horizontal bar");
		let row = self.sink.node(NodeKind::Row(vec![mark]), span);
		let (under, over) = if under { (Some(row), None) } else { (None, Some(row)) };
		let whole = Span::new(self.sink.span(base.id).start, span.end);
		let node = modify(&mut self.sink, from, id, base, Modifiers { under, over, open: None }, whole);
		self.push_item(node);
		self.context = Context::Other;
		Some(bar + 1)
	}

	/// Rules 18.3 and 23.12: a bar over or under `lim` or an integral sign, which is part of the sign. `i` is where the `<` or `%` is.
	pub(super) fn sign_with_bar(&mut self, i: usize) -> Option<usize> {
		let under = self.cell(i) == Some(nem::UNDER);
		let integral = self.sign_at(i + 1, nem::INTEGRALS);
		let limit = self.function_name_at(i + 1) == Some(sym::LIMIT);
		if integral.is_none() && !limit {
			return None;
		}
		let waits = self.modifying_frame().is_some_and(|index| {
			let frame = &self.stack[index];
			let at = frame.markers.iter().rfind(|marker| marker.announces).map(|marker| marker.at);
			index + 1 < self.stack.len() || at.is_some_and(|at| at < frame.items.len())
		});
		if waits || !self.sink.can_wrap_leaf(self.stack.len() - 1) {
			return None;
		}
		let span = self.span(i, i + 1);
		let from = self.sink.mark();
		let bar = self.sink.node(NodeKind::Operator(sym::MACRON.to_string()), span);
		self.sink.seg(span, bar.id, Part::Atom, if under { "bar under the sign" } else { "bar over the sign" });
		let j = match integral {
			Some(sign) => self.integral(i + 1, sign),
			None => self.function_name(i + 1, sym::LIMIT),
		};
		let base = self.top().items.pop()?;
		let row = self.sink.node(NodeKind::Row(vec![bar]), span);
		let (under, over) = if under { (Some(row), None) } else { (None, Some(row)) };
		let id = self.sink.fresh();
		let whole = Span::new(span.start, self.sink.span(base.id).end);
		let node = modify(&mut self.sink, from, id, base, Modifiers { under, over, open: None }, whole);
		self.push_item(node);
		self.top().after_letter = false;
		Some(j)
	}

	pub(super) fn integral(&mut self, i: usize, sign: &'static nem::Sign) -> usize {
		let j = i + sign.braille.len();
		let span = self.span(i, j);
		let node = self.sink.node(NodeKind::Operator(sign.print.to_string()), span);
		self.sink.seg(span, node.id, Part::Atom, sign.name);
		self.push_item(node);
		self.context = Context::Other;
		j
	}

	// ----- modified signs of comparison (Rule 21.8) -----

	/// True if `i` is the multipurpose indicator of a modified sign of comparison that has a space, or an end, on its other side too.
	pub(super) fn modified_comparison_at(&self, i: usize) -> bool {
		self.cell(i) == Some(nem::DOT5)
			&& self
				.comparison_cells(i + 1)
				.is_some_and(|end| matches!(self.cell(end), Some(nem::OVER | nem::UNDER)) && self.stands_alone(end))
	}

	/// Where the sign of comparison that begins at `i` ends.
	fn comparison_cells(&self, i: usize) -> Option<usize> {
		let arrow = &nem::UNCONTRACTED_RIGHT_ARROW;
		let sign = self.sign_at(i, nem::COMPARISON_SIGNS).or(self.at(i, arrow.braille).then_some(arrow))?;
		Some(i + sign.braille.len())
	}

	/// True if the modifiers that begin at `i` end before a space, or before something that closes or follows with no space.
	pub(super) fn stands_alone(&self, i: usize) -> bool {
		let mut inside = 0usize;
		let mut waiting = 0usize;
		for j in i..self.cells.len().min(i + FAR) {
			match self.cell(j) {
				Some(nem::RADICAL) => inside += 1,
				Some(nem::DOT5) => waiting += 1,
				Some(nem::OVER | nem::UNDER) if waiting > 0 && self.begins_modifier(j) => {
					waiting -= 1;
					inside += 1;
				}
				Some(nem::TERMINATION) => match inside.checked_sub(1) {
					Some(left) => inside = left,
					None => return self.ends_after_comparison(j + 1),
				},
				_ => {}
			}
		}
		true
	}

	fn ends_after_comparison(&self, i: usize) -> bool {
		i >= self.cells.len() || self.is_blank(i) || self.closes_at(i) || self.cell(i) == Some(nem::DOT5)
	}

	/// True if a sign that ends at `i`, after the multipurpose indicator and before something over or under it, is a sign of comparison by the spaces around all of it.
	pub(super) fn sign_is_modified(&self, i: usize) -> bool {
		self.comparison_could_begin() && self.stands_alone(i)
	}

	/// True if a sign here, straight after the multipurpose indicator, could be a sign of comparison by what comes before that: a space, or nothing.
	fn comparison_could_begin(&self) -> bool {
		self.before_marker != Context::ComparisonSpace && self.before_marker.admits_comparison()
	}
}
