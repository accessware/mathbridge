//! Double vertical bars, the ones of a norm, in braille.
//!
//! Braille writes `‖` as two single bars (Nemeth Example 24-20, and the double vertical line of section 15.1 of the UEB rules), so `‖x‖` is the same cells as `||x||`. The braille readers pair single bars, as [`crate::bars`] describes, and [`join`] then makes one pair of two that stand directly against each other on both sides. `||x|-|y||` does not become a norm that way, because its bars are apart inside.
//!
//! The braille writers do the reverse: [`split`] takes every double bar apart first, so that what they know about single bars holds for it too.

use std::{borrow::Cow, collections::HashMap};

use crate::{
	diag::{Diagnostic, DiagnosticCode},
	sink::Sink,
	symbols::{BAR, DOUBLE_BAR},
	text::Span,
	tree::{Node, NodeId, NodeKind},
};

/// Puts double bars in a tree that was read from braille, where one single bar is `width` cells.
pub(crate) fn join(root: &mut Node, sink: &mut Sink, width: usize) {
	let mut joiner = Joiner { sink, width, dropped: HashMap::new() };
	joiner.visit(root);
	let Joiner { dropped, .. } = joiner;
	sink.absorb(&dropped);
}

struct Joiner<'s, 'a> {
	sink: &'s mut Sink<'a>,
	width: usize,
	/// The nodes that are no longer in the tree, and those that took their place.
	dropped: HashMap<NodeId, NodeId>,
}

impl Joiner<'_, '_> {
	fn visit(&mut self, node: &mut Node) {
		self.join_group(node);
		if let NodeKind::Row(items) = &mut node.kind {
			self.join_single(items);
		}
		for child in node.children_mut() {
			self.visit(child);
		}
		// A base that was two bars is one sign now, and needs no row.
		if let NodeKind::Scripts { base, .. } | NodeKind::Modified { base, .. } = &mut node.kind
			&& let NodeKind::Row(items) = &mut base.kind
			&& let [only] = items.as_mut_slice()
			&& is_double(only)
		{
			self.dropped.insert(base.id, only.id);
			**base = Node { id: only.id, kind: NodeKind::Operator(DOUBLE_BAR.to_string()) };
		}
	}

	/// True if there is nothing but one bar between two offsets.
	fn one_bar(&self, from: usize, to: usize) -> bool {
		from < to && self.sink.text(Span::new(from, to)).chars().count() == self.width
	}

	/// Two pairs of bars, one directly inside the other.
	fn join_group(&mut self, node: &mut Node) {
		let outer = self.sink.span(node.id);
		let NodeKind::Group { open, body, close } = &mut node.kind else { return };
		let NodeKind::Row(items) = &mut body.kind else { return };
		let [Node { id, kind: NodeKind::Group { open: inner_open, body: inner_body, close: inner_close } }] =
			items.as_mut_slice()
		else {
			return;
		};
		let inner = self.sink.span(*id);
		// Enlarged bars are read with what is in them.
		let bars = inner_body.only_table().is_none()
			&& open == BAR
			&& inner_open == BAR
			&& close == inner_close
			&& close.as_ref().is_none_or(|c| c == BAR);
		if !bars || !self.one_bar(outer.start, inner.start) || (close.is_some() && !self.one_bar(inner.end, outer.end))
		{
			return;
		}
		self.dropped.insert(*id, node.id);
		self.dropped.insert(body.id, node.id);
		if close.is_none() {
			let span = Span::new(outer.start, self.sink.span(inner_body.id).start.max(inner.start));
			self.sink.diag_full(
				Diagnostic::new(DiagnosticCode::AmbiguousSymbol, span, "read as a left double vertical bar")
					.with_node(node.id)
					.with_alternatives(&["two left vertical bars, one pair inside the other"]),
			);
		}
		let taken = std::mem::replace(&mut inner_body.kind, NodeKind::Row(Vec::new()));
		**body = Node { id: inner_body.id, kind: taken };
		let more = matches!(&body.kind, NodeKind::Row(items)
			if matches!(items.as_slice(), [Node { kind: NodeKind::Group { open, .. }, .. }] if open == BAR));
		if more {
			let message = "read as a double vertical bar with another vertical bar inside it";
			self.sink.diag_full(
				Diagnostic::new(DiagnosticCode::AmbiguousSymbol, outer, message)
					.with_node(node.id)
					.with_alternatives(&["these bars with the double ones further in"]),
			);
		}
		*open = DOUBLE_BAR.to_string();
		*close = close.take().map(|_| DOUBLE_BAR.to_string());
	}

	/// Two bars side by side that are not one of a pair.
	fn join_single(&mut self, items: &mut Vec<Node>) {
		let is_bar = |node: &Node| matches!(&node.kind, NodeKind::Operator(op) if op == BAR);
		if !items.iter().any(is_bar) {
			return;
		}
		let mut out: Vec<Node> = Vec::with_capacity(items.len());
		for item in items.drain(..) {
			let span = self.sink.span(item.id);
			let joins = out.last().is_some_and(|last| {
				let before = self.sink.span(last.id);
				is_bar(last) && before.end == span.start && self.one_bar(before.start, before.end)
			});
			match (item, out.last_mut()) {
				(Node { id, kind: NodeKind::Operator(op) }, Some(last)) if joins && op == BAR => {
					self.dropped.insert(id, last.id);
					last.kind = NodeKind::Operator(DOUBLE_BAR.to_string());
				}
				// The second seems to be a left one because nothing has come after what it holds.
				(Node { id, kind: NodeKind::Group { open, body, close: None } }, Some(last))
					if joins && open == BAR =>
				{
					self.dropped.insert(id, last.id);
					self.dropped.insert(body.id, last.id);
					last.kind = NodeKind::Operator(DOUBLE_BAR.to_string());
					match body.kind {
						NodeKind::Row(inside) => out.extend(inside),
						kind => out.push(Node { id: body.id, kind }),
					}
				}
				(item, _) => out.push(item),
			}
		}
		*items = out;
	}
}

/// `tree` with two single bars for every double one. The parts of a pair have the same id.
pub(crate) fn split(tree: &Node) -> Cow<'_, Node> {
	if !has_double(tree) {
		return Cow::Borrowed(tree);
	}
	let mut tree = tree.clone();
	split_in(&mut tree);
	Cow::Owned(tree)
}

/// True if the bars in `tree` need [`read_back`](crate::notations) to show that they will be read as they are meant: double ones, and single pairs directly inside others.
pub(crate) fn doubtful(tree: &Node) -> bool {
	let mut found = has_double(tree);
	tree.walk(&mut |node| {
		if let NodeKind::Group { open, body, .. } = &node.kind
			&& open == BAR
			&& let Some([Node { kind: NodeKind::Group { open, .. }, .. }]) = body.row_items()
		{
			found |= open == BAR;
		}
	});
	found
}

fn has_double(tree: &Node) -> bool {
	let mut found = false;
	tree.walk(&mut |node| {
		found |=
			matches!(&node.kind, NodeKind::Operator(sign) | NodeKind::Group { open: sign, .. } if sign == DOUBLE_BAR);
	});
	found
}

fn split_in(node: &mut Node) {
	let id = node.id;
	let bar = || Node { id, kind: NodeKind::Operator(BAR.to_string()) };
	match &mut node.kind {
		NodeKind::Row(items) if items.iter().any(is_double) => {
			let mut out = Vec::with_capacity(items.len() + 1);
			for item in items.drain(..) {
				if is_double(&item) {
					let single = || Node { id: item.id, kind: NodeKind::Operator(BAR.to_string()) };
					out.extend([single(), single()]);
				} else {
					out.push(item);
				}
			}
			*items = out;
		}
		NodeKind::Operator(op) if op == DOUBLE_BAR => node.kind = NodeKind::Row(vec![bar(), bar()]),
		NodeKind::Group { open, body, close }
			if open == DOUBLE_BAR
				&& close.as_ref().is_none_or(|close| close == DOUBLE_BAR)
				&& body.only_table().is_none() =>
		{
			let close = close.as_ref().map(|_| BAR.to_string());
			let body = std::mem::replace(body, Box::new(Node { id, kind: NodeKind::Row(Vec::new()) }));
			let inner = Node { id, kind: NodeKind::Group { open: BAR.to_string(), body, close: close.clone() } };
			let row = Node { id, kind: NodeKind::Row(vec![inner]) };
			node.kind = NodeKind::Group { open: BAR.to_string(), body: Box::new(row), close };
		}
		_ => {}
	}
	node.children_mut().into_iter().for_each(split_in);
}

fn is_double(node: &Node) -> bool {
	matches!(&node.kind, NodeKind::Operator(op) if op == DOUBLE_BAR)
}
