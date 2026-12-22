//! Things printed directly over and under an expression.
//!
//! The same print can be spelled in several ways: a bar over a letter that also has a bar under it is `\overline{\underline{x}}` or `\underline{\overline{x}}`, and a dot over something may be given as any of half a dozen characters. The parsers build every [`NodeKind::Modified`] here, so that the same print gives the same tree.

use crate::{
	sink::Sink,
	symbols::{self as sym, OperatorClass, operator_class, ordinary_length},
	text::Span,
	tree::{Node, NodeId, NodeKind, Slot},
};

/// True if scripts on `node` go under and over it in a notation whose function names that take them `names` tells: a sum and its like, but not an integral, or such a name. The notations differ in the names alone: TeX and UnicodeMath have `det`, `inf`, `lim`, `max`, `min`, and `sup`, and AsciiMath `lim`, `min`, and `max`.
pub(crate) fn has_limits(node: &Node, names: fn(&str) -> bool) -> bool {
	match &node.kind {
		NodeKind::Operator(op) => sym::has_limits(op),
		NodeKind::Identifier(name) => names(name),
		_ => false,
	}
}

/// Other characters for what may stand alone over or under something, each with the one the tree has there.
const SPELLINGS: &[(&str, &str)] = &[
	("\u{203E}", sym::MACRON),
	("\u{0304}", sym::MACRON),
	("\u{0305}", sym::MACRON),
	("\u{0331}", sym::MACRON),
	("\u{0332}", sym::MACRON),
	("\u{02C9}", sym::MACRON),
	("\u{2015}", sym::MACRON),
	("\u{02C6}", sym::HAT),
	("\u{0302}", sym::HAT),
	("\u{030C}", sym::CARON),
	("\u{02DC}", sym::TILDE),
	("\u{0303}", sym::TILDE),
	(sym::DOT, sym::ONE_DOT),
	(sym::PERIOD, sym::ONE_DOT),
	("\u{0307}", sym::ONE_DOT),
	("\u{0308}", sym::TWO_DOTS),
	("\u{00B0}", sym::RING),
	("\u{02DA}", sym::RING),
	("\u{030A}", sym::RING),
	("\u{20D7}", sym::RIGHT_ARROW),
	("\u{20D6}", sym::LEFT_ARROW),
	("\u{20E1}", sym::TWO_WAY_ARROW),
	("\u{23DC}", sym::ARC),
	("\u{23DD}", sym::ARC_UP),
	("\u{FE37}", sym::BRACE_OVER),
	("\u{FE38}", sym::BRACE_UNDER),
];

/// Signs of comparison that are another with something directly under it, over it, or both: the sign, then the other, what is under it, and what is over it. Print gives either the one character or the other with its marks, and the tree has the character. Braille that has no sign for one writes it as what it is made of.
const COMPOUNDS: &[(&str, &str, Option<&str>, Option<&str>)] = &[
	(sym::LESS_EQUAL, sym::LESS, Some(sym::MACRON), None),
	(sym::GREATER_EQUAL, sym::GREATER, Some(sym::MACRON), None),
	(sym::SUBSET_EQUAL, sym::SUBSET, Some(sym::MACRON), None),
	(sym::SUPERSET_EQUAL, sym::SUPERSET, Some(sym::MACRON), None),
	(sym::CONGRUENT, sym::EQUALS, None, Some(sym::TILDE)),
	(sym::LESS_OVER_EQUAL, sym::LESS, Some(sym::EQUALS), None),
	(sym::GREATER_OVER_EQUAL, sym::GREATER, Some(sym::EQUALS), None),
	(sym::LESS_TILDE, sym::LESS, Some(sym::TILDE), None),
	(sym::GREATER_TILDE, sym::GREATER, Some(sym::TILDE), None),
	(sym::SUBSET_OVER_EQUAL, sym::SUBSET, Some(sym::EQUALS), None),
	(sym::SUPERSET_OVER_EQUAL, sym::SUPERSET, Some(sym::EQUALS), None),
	(sym::DOT_EQUAL, sym::EQUALS, None, Some(sym::ONE_DOT)),
	(sym::DOTS_EQUAL, sym::EQUALS, Some(sym::ONE_DOT), Some(sym::ONE_DOT)),
	(sym::RING_EQUAL, sym::EQUALS, None, Some(sym::RING)),
	(sym::DELTA_EQUAL, sym::EQUALS, None, Some(sym::TRIANGLE)),
	(sym::QUESTIONED_EQUAL, sym::EQUALS, None, Some(sym::QUESTION)),
];

/// What the sign `op` is made of, if it is one of [`COMPOUNDS`]: the sign under the others, and what is under and over it.
pub(crate) fn decompose(op: &str) -> Option<(&'static str, Option<&'static str>, Option<&'static str>)> {
	COMPOUNDS.iter().find(|&&(sign, ..)| sign == op).map(|&(_, base, under, over)| (base, under, over))
}

/// The sign that `base` with `under` and `over` is, if it is one of [`COMPOUNDS`].
fn compose(base: &Node, under: Option<&Node>, over: Option<&Node>) -> Option<&'static str> {
	let NodeKind::Operator(base) = &base.kind else { return None };
	let (under, over) = (only(under).ok()?, only(over).ok()?);
	// A base that is itself one of them, as in `\underset{.}{\dot{=}}`.
	let (base, inner_under, inner_over) = decompose(base).unwrap_or((base, None, None));
	let under = match (inner_under, under) {
		(Some(_), Some(_)) => return None,
		(inner, under) => inner.or(under),
	};
	let over = match (inner_over, over) {
		(Some(_), Some(_)) => return None,
		(inner, over) => inner.or(over),
	};
	COMPOUNDS.iter().find(|&&(_, b, u, o)| b == base && u == under && o == over).map(|&(sign, ..)| sign)
}

/// The one sign or shape in `row`: `Ok(None)` if there is no row, and `Err` if it is anything else.
fn only(row: Option<&Node>) -> Result<Option<&str>, ()> {
	let Some(row) = row else { return Ok(None) };
	match row.row_items() {
		Some([Node { kind: NodeKind::Operator(text) | NodeKind::Identifier(text), .. }]) => Ok(Some(text)),
		_ => Err(()),
	}
}

/// The sign that stands over or under something for `op`.
pub(crate) fn mark(op: &str) -> &str {
	SPELLINGS.iter().find(|(other, _)| *other == op).map_or(ordinary_length(op), |&(_, mark)| mark)
}

/// The one sign that `row` is, if it is only that.
pub(crate) fn only_sign(row: &Node) -> Option<&str> {
	match row.row_items() {
		Some([Node { kind: NodeKind::Operator(op), .. }]) => Some(op),
		_ => None,
	}
}

/// How many bars `row` is, if it is nothing but bars.
pub(crate) fn bars(row: &Node) -> Option<usize> {
	let items = row.row_items().filter(|items| !items.is_empty())?;
	items.iter().all(|n| matches!(&n.kind, NodeKind::Operator(op) if op == sym::MACRON)).then_some(items.len())
}

/// True if `row` is a mark that changes what it is over or under, such as a bar or a hat, and not a limit or a label.
pub(crate) fn is_accent(row: &Node) -> bool {
	bars(row).is_some() || only_sign(row).is_some_and(|op| is_mark(op) || sym::is_arrow(op))
}

/// True for a sign, not an arrow or a bar, that print puts over or under an expression to change it.
pub(crate) fn is_mark(op: &str) -> bool {
	matches!(
		op,
		sym::HAT
			| sym::CARON
			| sym::TILDE
			| sym::ONE_DOT
			| sym::TWO_DOTS
			| sym::THREE_DOTS
			| sym::RING
			| sym::ARC
			| sym::ARC_UP
			| sym::BRACE_OVER
			| sym::BRACE_UNDER
			| sym::BRACKET_OVER
			| sym::BRACKET_UNDER
	)
}

/// True for digits with something over or under them, so that a numeral may have begun before them.
pub(crate) fn is_modified_numeral(node: &Node) -> bool {
	match &node.kind {
		// One that is itself modified, but not one with scripts, which are not part of a numeral.
		NodeKind::Modified { base, .. } => {
			matches!(base.kind, NodeKind::Number(_))
				|| (matches!(base.kind, NodeKind::Modified { .. }) && is_modified_numeral(base))
		}
		NodeKind::Scripts { base, .. } => is_modified_numeral(base),
		_ => false,
	}
}

/// The sign that decides how an expression behaves in a row: itself, or what the modifiers it has are over or under.
pub(crate) fn core_sign(node: &Node) -> Option<&str> {
	match &node.kind {
		NodeKind::Operator(op) => Some(op),
		NodeKind::Modified { base, .. } => core_sign(base),
		_ => None,
	}
}

/// The large operator `node` is, if it is one, whatever it carries.
pub(crate) fn large_operator(node: &Node) -> Option<&str> {
	match &node.kind {
		NodeKind::Operator(op) => Some(op.as_str()).filter(|op| sym::is_large_operator(op)),
		NodeKind::Modified { base, .. } | NodeKind::Scripts { base, .. } => large_operator(base),
		_ => None,
	}
}

/// The modifiers of a [`NodeKind::Modified`], and of those that are its base: what they are all over or under, what is under it from the nearest out, and what is over it.
pub(crate) fn layers(node: &Node) -> (&Node, Vec<&Node>, Vec<&Node>) {
	let (mut unders, mut overs) = (Vec::new(), Vec::new());
	let mut at = node;
	while let NodeKind::Modified { base, under, over, open } = &at.kind {
		if at.id != node.id && open.is_some() {
			break;
		}
		unders.extend(under.as_deref());
		overs.extend(over.as_deref());
		at = base;
	}
	unders.reverse();
	overs.reverse();
	(at, unders, overs)
}

/// What is under and over something, as a parser found it.
#[derive(Default)]
pub(crate) struct Modifiers {
	pub(crate) under: Option<Node>,
	pub(crate) over: Option<Node>,
	/// See [`NodeKind::Modified`].
	pub(crate) open: Option<Slot>,
}

impl Modifiers {
	/// `row` alone, under or over as `place` says.
	pub(crate) fn one(place: Slot, row: Node, open: Option<Slot>) -> Self {
		if place == Slot::Under {
			Modifiers { under: Some(row), over: None, open }
		} else {
			Modifiers { under: None, over: Some(row), open }
		}
	}
}

/// Builds the node for `base` with `modifiers`, at least one of which there must be. Its id is `id`, unless they join modifiers that `base` has. The segments from `from` on are those of what is being built.
pub(crate) fn modify(sink: &mut Sink, from: usize, id: NodeId, base: Node, modifiers: Modifiers, span: Span) -> Node {
	let Modifiers { under, over, open } = modifiers;
	let under = under.map(|row| tidy(sink, from, row));
	let over = over.map(|row| tidy(sink, from, row));
	let (base, under, over) = if open.is_none() { join(sink, base, under, over, span) } else { (base, under, over) };
	if open.is_none() {
		// What is over and under may all have gone into a base that has them.
		let (main, inner, rows) = match (&base.kind, &under, &over) {
			(NodeKind::Modified { base: inner, under: u, over: o, open: None }, None, None) => {
				(base.id, inner.as_ref(), [u.as_deref(), o.as_deref()])
			}
			_ => (id, &base, [under.as_ref(), over.as_ref()]),
		};
		if let Some(sign) = compose(inner, rows[0], rows[1]) {
			// One sign, which keeps the node of what was its base: what was written for the rest is written for it too.
			let mut parts = vec![id, main];
			for row in rows.into_iter().flatten() {
				parts.push(row.id);
				parts.extend(row.row_items().unwrap_or_default().iter().map(|item| item.id));
			}
			let core = inner.id;
			// A mark that the base had already can have been read before `from`.
			let from = from.min(sink.mark_at(sink.span(base.id).start));
			sink.fold(from, &parts, core);
			return sink.node_with(core, NodeKind::Operator(sign.to_string()), span);
		}
	}
	if under.is_none() && over.is_none() {
		// All of it went into `base`.
		sink.reassign(from, id, base.id);
		return base;
	}
	let kind = NodeKind::Modified { base: Box::new(base), under: under.map(Box::new), over: over.map(Box::new), open };
	sink.node_with(id, kind, span)
}

/// Gives a modifier that is one sign the character the tree has for it.
fn tidy(sink: &mut Sink, from: usize, mut row: Node) -> Node {
	let NodeKind::Row(items) = &mut row.kind else { return row };
	let dots = items.iter().all(|n| matches!(&n.kind, NodeKind::Operator(op) if mark(op) == sym::ONE_DOT));
	if let (true, count @ 2..=3) = (dots, items.len()) {
		let sign = if count == 2 { sym::TWO_DOTS } else { sym::THREE_DOTS };
		let first = items[0].id;
		for other in items.drain(1..) {
			sink.reassign(from, other.id, first);
		}
		items[0].kind = NodeKind::Operator(sign.to_string());
	} else if let [Node { kind: NodeKind::Operator(op), .. }] = items.as_mut_slice()
		&& mark(op) != op
	{
		*op = mark(op).to_string();
	}
	row
}

/// Puts what it can of `under` and `over` into `base`: a side that is still free at some remove, or a bar next to a bar, which makes a double one. Returns the rest.
fn join(
	sink: &mut Sink,
	base: Node,
	mut under: Option<Node>,
	mut over: Option<Node>,
	span: Span,
) -> (Node, Option<Node>, Option<Node>) {
	let Node { id, kind: NodeKind::Modified { base: inner, under: mut u, over: mut o, open: None } } = base else {
		return (base, under, over);
	};
	// The nearest free place comes first.
	let (inner, rest_under, rest_over) = {
		let wants = |node: &Node, over: bool| match &node.kind {
			NodeKind::Modified { under, over: o, open: None, .. } => {
				if over {
					o.is_none()
				} else {
					under.is_none()
				}
			}
			_ => false,
		};
		let down_under = if wants(&inner, false) { under.take() } else { None };
		let down_over = if wants(&inner, true) { over.take() } else { None };
		if down_under.is_some() || down_over.is_some() {
			join(sink, *inner, down_under, down_over, span)
		} else {
			(*inner, None, None)
		}
	};
	let mut under = under.or(rest_under);
	let mut over = over.or(rest_over);
	for (place, more) in [(&mut u, &mut under), (&mut o, &mut over)] {
		match (place.as_deref_mut(), more.take()) {
			(None, Some(row)) => *place = Some(Box::new(row)),
			(Some(here), Some(row)) if bars(here).is_some() && bars(&row).is_some() => {
				let spans = sink.span(here.id).cover(sink.span(row.id));
				if let (NodeKind::Row(items), NodeKind::Row(more)) = (&mut here.kind, row.kind) {
					items.extend(more);
				}
				let kind = std::mem::replace(&mut here.kind, NodeKind::Row(Vec::new()));
				*here = sink.node_with(here.id, kind, spans);
			}
			(_, row) => *more = row,
		}
	}
	let kind = NodeKind::Modified { base: Box::new(inner), under: u, over: o, open: None };
	(sink.node_with(id, kind, span), under, over)
}

/// The large operator that a letter or a sign of ordinary size is when it has `modifiers` that are limits: braille has the same cells for `Σ` and `∑`.
pub(crate) fn enlarged<'a>(base: &Node, mut modifiers: impl Iterator<Item = &'a Node>) -> Option<&'static str> {
	if modifiers.all(is_accent) {
		return None;
	}
	let (NodeKind::Identifier(text) | NodeKind::Operator(text)) = &base.kind else { return None };
	sym::LARGE.iter().find(|(_, small)| small == text).map(|&(large, _)| large)
}

/// True for a bar, an arrow, or a tilde directly over or under a sign of comparison, which makes one sign with it, "compounded vertically" (Nemeth Rules 15.12, 15.13.2, and 15.19), or over or under a cup, a cap, or the like (20.4 and 20.5).
pub(crate) fn compounds(base: &Node, modifier: &Node) -> bool {
	let NodeKind::Operator(op) = &base.kind else { return false };
	let comparison = operator_class(op) == OperatorClass::Comparison;
	let bar = bars(modifier).is_some();
	let relates = |op: &str| op == sym::TILDE || sym::is_arrow(op);
	(comparison && (bar || only_sign(modifier).is_some_and(relates)))
		|| (bar
			&& sym::LARGE.iter().any(|(large, small)| op == large || op == small)
			&& op != sym::SUM
			&& op != sym::PRODUCT)
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::{Limits, Notation};

	fn bar(sink: &mut Sink) -> Node {
		let mark = sink.node(NodeKind::Operator(sym::MACRON.to_string()), Span::new(0, 1));
		sink.node(NodeKind::Row(vec![mark]), Span::new(0, 1))
	}

	fn put(sink: &mut Sink, base: Node, over: bool) -> Node {
		let row = bar(sink);
		let modifiers = if over {
			Modifiers { over: Some(row), ..Modifiers::default() }
		} else {
			Modifiers { under: Some(row), ..Modifiers::default() }
		};
		let id = sink.fresh();
		modify(sink, 0, id, base, modifiers, Span::new(0, 1))
	}

	#[test]
	fn the_order_of_building_does_not_matter() {
		let mut trees = Vec::new();
		for sides in [[true, false, true], [false, true, true], [true, true, false]] {
			let mut sink = Sink::new("x", Notation::Latex, &Limits::default());
			let mut node = sink.node(NodeKind::Identifier("x".into()), Span::new(0, 1));
			for over in sides {
				node = put(&mut sink, node, over);
			}
			let row = sink.node(NodeKind::Row(vec![node]), Span::new(0, 1));
			row.check_invariants().unwrap();
			trees.push(row.to_string());
		}
		let expected = r#"(row (modified (id "x") (under (row (op "¯"))) (over (row (op "¯") (op "¯")))))"#;
		assert_eq!(trees, [expected; 3]);
	}

	#[test]
	fn places_farther_out() {
		let mut sink = Sink::new("x", Notation::Latex, &Limits::default());
		let mut node = sink.node(NodeKind::Identifier("x".into()), Span::new(0, 1));
		for over in [true, true, false, false] {
			let n = sink.node(NodeKind::Identifier("n".into()), Span::new(0, 1));
			let row = sink.node(NodeKind::Row(vec![n]), Span::new(0, 1));
			let id = sink.fresh();
			let (under, over) = if over { (None, Some(row)) } else { (Some(row), None) };
			node = modify(&mut sink, 0, id, node, Modifiers { under, over, open: None }, Span::new(0, 1));
		}
		let (base, unders, overs) = layers(&node);
		assert_eq!((base.to_string().as_str(), unders.len(), overs.len()), (r#"(id "x")"#, 2, 2));
		let row = sink.node(NodeKind::Row(vec![node]), Span::new(0, 1));
		row.check_invariants().unwrap();
		assert_eq!(row.depth(), 5);
	}
}
