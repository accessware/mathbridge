//! Pairing the delimiters of a row into groups.
//!
//! MathML has no element for a parenthesised group: its delimiters are plain operators. Office Math has one, but a delimiter can also be typed into the text of a formula. Both parsers pair such delimiters here, so that the tree is the same as the one the other notations produce.

use std::{collections::HashMap, ops::Range};

use crate::{
	bars::{bar_sign, could_pair_otherwise, ends_operand, may_open},
	diag::{Diagnostic, DiagnosticCode},
	map::Part,
	sink::Sink,
	symbols::{OperatorClass, is_close_delimiter, is_open_delimiter, operator_class},
	text::Span,
	tree::{Node, NodeId, NodeKind},
};

/// Where the sink keeps the segments of one operator, so that they can be revised if it turns out to be a delimiter of a group.
struct TokenSegments {
	/// All of the operator's segments, as positions in the sink.
	all: Range<usize>,
	/// The segment holding its text.
	text: usize,
}

/// The operators of a parse that may be delimiters.
#[derive(Default)]
pub(crate) struct Delimiters {
	segments: HashMap<NodeId, TokenSegments>,
	/// The bars written `|` that found no partner in their own row.
	single_bars: Vec<NodeId>,
}

impl Delimiters {
	/// Notes that the operator `id` has the segments `all`, of which `text` is its own character.
	pub(crate) fn add(&mut self, id: NodeId, all: Range<usize>, text: usize) {
		self.segments.insert(id, TokenSegments { all, text });
	}

	/// Pairs the delimiters among `items` into groups. A right delimiter closes the nearest left delimiter before it, whatever their shapes (`[0, 1)` is legitimate). A left delimiter with no partner becomes a group that is not closed; a right delimiter with none stays an operator, and so does a single vertical bar.
	///
	/// Converters from TeX often attach a script to the closing delimiter alone, as in `<msup><mo>)</mo><mn>2</mn></msup>`. That closes the group too, and the script moves to the group, which is what it is printed against.
	///
	/// Vertical bars are paired as `bars` describes, except that a bar at the end of a row closes whatever it can. One that is left over in an `<mrow>` (`in_mrow`) may belong with one in the row around it, so it stays an operator unless it begins the `<mrow>`.
	pub(crate) fn pair(&mut self, sink: &mut Sink, items: Vec<Node>, depth: usize, in_mrow: bool) -> Vec<Node> {
		let is_open = |n: &Node| matches!(&n.kind, NodeKind::Operator(op) if is_open_delimiter(op));
		let is_close = |n: &Node| matches!(&n.kind, NodeKind::Operator(op) if is_close_delimiter(op));
		if !items.iter().any(|n| is_open(n) || bar_sign(n).is_some()) {
			return items;
		}

		let count = items.len();
		let mut out: Vec<Node> = Vec::with_capacity(count);
		// Positions in `out` of left delimiters not yet closed.
		let mut opens: Vec<usize> = Vec::new();
		for (i, item) in items.into_iter().enumerate() {
			let sign = match &item.kind {
				NodeKind::Scripts { base, .. } => base.as_ref(),
				_ => &item,
			};
			let after_operand = |from: usize| {
				let invisible = matches!(out[from..].last(), Some(Node { kind: NodeKind::Operator(op), .. })
					if operator_class(op) == OperatorClass::Invisible);
				!invisible && ends_operand(&out[from..])
			};
			let bar = bar_sign(sign);
			let closes = if bar.is_some() {
				// Only a bar opened directly around this one can be its partner.
				opens.last().is_some_and(|&at| bar_sign(&out[at]) == bar && (i + 1 == count || after_operand(at + 1)))
			} else {
				is_close(sign)
			};
			if closes {
				if bar.is_none() {
					// Bars that were opened inside and not closed are not pairs. They are already items of this row.
					while opens.last().is_some_and(|&at| bar_sign(&out[at]).is_some()) {
						opens.pop();
					}
				}
				let scripted = matches!(item.kind, NodeKind::Scripts { .. });
				let Some(open_at) = opens.pop() else {
					out.push(item);
					continue;
				};
				if !group_fits(sink, &out[open_at + 1..], depth + opens.len(), scripted) {
					out.push(item);
					continue;
				}
				let body: Vec<Node> = out.drain(open_at + 1..).collect();
				// It is the last thing left in the row, now that what is in it was taken out.
				let open = out.remove(open_at);
				match item {
					Node { id, kind: NodeKind::Scripts { base, sub, sup, open: open_script } } => {
						let end = sink.span(id).end;
						let group = self.group(sink, open, body, Some(*base));
						let start = sink.span(group.id).start;
						let kind = NodeKind::Scripts { base: Box::new(group), sub, sup, open: open_script };
						out.push(sink.node_with(id, kind, Span::new(start, end)));
					}
					close => {
						let group = self.group(sink, open, body, Some(close));
						out.push(group);
					}
				}
			} else if is_open(&item) || bar_sign(&item).is_some() {
				if bar_sign(&item).is_some() && could_pair_otherwise(&out[opens.last().map_or(0, |at| at + 1)..]) {
					sink.diag_full(
						Diagnostic::new(
							DiagnosticCode::AmbiguousSymbol,
							sink.span(item.id),
							"read as a left vertical bar",
						)
						.with_alternatives(&["a right vertical bar, with the bars before it paired differently"]),
					);
				}
				if depth + opens.len() < sink.max_depth() {
					opens.push(out.len());
				}
				out.push(item);
			} else {
				out.push(item);
			}
		}
		while let Some(open_at) = opens.pop() {
			let bar = bar_sign(&out[open_at]).is_some();
			// A brace straight before a table and with no partner is that of several cases, or of a system of equations, and nothing prints to close it.
			let cases = matches!(&out[open_at].kind, NodeKind::Operator(op) if op == "{")
				&& matches!(out.get(open_at + 1), Some(Node { kind: NodeKind::Table { closed: true, .. }, .. }));
			if cases && group_fits(sink, &out[open_at + 1..open_at + 2], depth + opens.len(), false) {
				let after = out.split_off(open_at + 2);
				let body = out.split_off(open_at + 1);
				let open = out.remove(open_at);
				let mut group = self.group(sink, open, body, None);
				if let NodeKind::Group { close, .. } = &mut group.kind {
					*close = Some(String::new());
				}
				out.push(group);
				out.extend(after);
				continue;
			}
			if bar && in_mrow && (open_at > 0 || out.len() == 1) {
				self.single_bars.push(out[open_at].id);
				continue;
			}
			if !group_fits(sink, &out[open_at + 1..], depth + opens.len(), false) {
				continue;
			}
			if bar && ends_operand(&out[opens.last().map_or(0, |at| at + 1)..open_at]) {
				// A single bar, as far as this row shows.
				self.single_bars.push(out[open_at].id);
				continue;
			}
			let body: Vec<Node> = out.drain(open_at + 1..).collect();
			let open = out.remove(open_at);
			let group = self.group(sink, open, body, None);
			out.push(group);
		}
		out
	}

	/// Reports the delimiters that are still on their own once the whole tree is built. A delimiter left over in an `<mrow>` may yet find its partner in the row around it, so this cannot be said any earlier.
	pub(crate) fn report_unpaired(&self, sink: &mut Sink, root: &Node) {
		// Nothing has closed around the bars in the outermost row, so their partners could still come.
		for item in root.row_items().unwrap_or_default().iter().filter(|item| bar_sign(item).is_some()) {
			if self.single_bars.contains(&item.id) {
				sink.diag_full(may_open(item.id, sink.span(item.id)));
			}
		}
		let mut unpaired: Vec<(NodeId, bool)> = Vec::new();
		root.walk(&mut |node| {
			let NodeKind::Row(items) = &node.kind else { return };
			for item in items {
				if let NodeKind::Operator(op) = &item.kind {
					if is_close_delimiter(op) {
						unpaired.push((item.id, false));
					} else if is_open_delimiter(op) {
						unpaired.push((item.id, true));
					}
				}
			}
		});
		for (id, open) in unpaired {
			let span = sink.span(id);
			let diagnostic = if open {
				// Every left delimiter is paired or begins an unclosed group, unless that would nest too deeply.
				Diagnostic::new(
					DiagnosticCode::NestingTooDeep,
					span,
					"groups are nested too deeply; this delimiter was left unpaired".to_string(),
				)
			} else {
				Diagnostic::new(DiagnosticCode::UnmatchedClose, span, "this right delimiter closes nothing".to_string())
			};
			sink.diag_full(diagnostic.with_node(id));
		}
	}

	/// Builds a group from its left delimiter, body, and right delimiter. The group takes over the left delimiter's id.
	fn group(&mut self, sink: &mut Sink, open: Node, body: Vec<Node>, close: Option<Node>) -> Node {
		let open_span = sink.span(open.id);
		let NodeKind::Operator(open_text) = open.kind else { return open };
		if let Some(segments) = self.segments.get(&open.id) {
			sink.set_part(segments.text, Part::Open, "left delimiter");
		}
		let body_end = content_end(sink, &body, open_span.end);
		let mut end = body_end;
		let mut close_text = None;
		if let Some(Node { id, kind: NodeKind::Operator(text) }) = close {
			// The right delimiter's node is gone; its text closes the group.
			if let Some(segments) = self.segments.remove(&id) {
				sink.set_part(segments.text, Part::Close, "right delimiter");
				sink.give(segments.all, open.id, false);
			}
			end = sink.span(id).end;
			close_text = Some(text);
		}
		let body = sink.node(NodeKind::Row(body), Span::new(open_span.end, body_end.max(open_span.end)));
		let kind = NodeKind::Group { open: open_text, body: Box::new(body), close: close_text };
		sink.node_with(open.id, kind, Span::new(open_span.start, end.max(open_span.start)))
	}
}

/// Whether `body` can go into a group `depth` constructs deep without the tree growing too tall. The items are already built, so this makes an existing subtree deeper. If not, the delimiters stay in the row, and [`Delimiters::report_unpaired`] says so.
fn group_fits(sink: &Sink, body: &[Node], depth: usize, scripted: bool) -> bool {
	body.iter().all(|item| sink.can_enclose(item, depth, scripted))
}

/// Where the last of `items` ends, or `otherwise` if there are none.
pub(crate) fn content_end(sink: &Sink, items: &[Node], otherwise: usize) -> usize {
	items.last().map_or(otherwise, |n| sink.span(n.id).end)
}
