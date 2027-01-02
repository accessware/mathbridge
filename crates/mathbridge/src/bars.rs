//! What a vertical bar is, and which way it faces.
//!
//! The bars of an absolute value look the same on both sides, in print, in LaTeX's `|`, and in braille, so a reader has to work out which are left bars and which are right ones. Every reader here does it the same way, from left to right: a bar closes if the nearest thing open is a pair of bars and something stands between them that can end there, and otherwise it opens. That reads `|x|+|y|`, `||x|-|y||`, and `|x||y|` as people do.
//!
//! A bar that comes after an operand and finds no partner is a single one. There are two kinds of those. "Such that" is a sign of comparison, and braille puts a space on each side of it; "divides" and "given" are written without spaces (Nemeth Rules 21.7 and 23.20, and *Guidelines for Technical Material* 11.5.6 for UEB). So braille shows which is which. Print does not, and its readers go by where the bar stands: see [`settle`].
//!
//! The writers use the same functions to foresee how what they write will be read, so that they can write something else, or say so, where it would not be read as it is in the tree.

use std::collections::HashSet;

use crate::{
	diag::{Diagnostic, DiagnosticCode},
	left::is_left_script,
	modified::large_operator,
	symbols::{
		BAR, BLANK, COLON, DOUBLE_BAR, ELEMENT, EQUALS, EXISTS, FACTORIAL, OperatorClass, PROPORTION, QUESTION, RATIO,
		SUCH_THAT, is_arrow, is_function_name, is_primes, operator_class,
	},
	text::Span,
	tree::{Node, NodeId, NodeKind},
	words::ends_in_text,
};

/// Says that the bar at `span`, read as a single one because the input ends before any partner, may be the first of a pair.
pub(crate) fn may_open(bar: NodeId, span: Span) -> Diagnostic {
	Diagnostic::new(DiagnosticCode::BarMayOpen, span, "read as a single vertical bar")
		.with_node(bar)
		.with_alternatives(&["a left vertical bar whose partner is still to come"])
}

pub(crate) fn is_bar(node: &Node) -> bool {
	matches!(&node.kind, NodeKind::Operator(op) if op == BAR)
}

/// The sign that `node` is, if it is a single or a double vertical bar.
pub(crate) fn bar_sign(node: &Node) -> Option<&'static str> {
	match &node.kind {
		NodeKind::Operator(op) => [BAR, DOUBLE_BAR].into_iter().find(|bar| op == bar),
		_ => None,
	}
}

fn is_operator(node: &Node, meant: &str) -> bool {
	matches!(&node.kind, NodeKind::Operator(op) if op == meant)
}

pub(crate) fn is_exists(node: &Node) -> bool {
	is_operator(node, EXISTS)
}

/// True for a bar of either kind that is not one of a pair.
fn is_single_bar(node: &Node) -> bool {
	matches!(&node.kind, NodeKind::Operator(op) if op == BAR || op == SUCH_THAT)
}

/// True for a closed pair of bars.
pub(crate) fn is_bar_group(node: &Node) -> bool {
	matches!(&node.kind, NodeKind::Group { open, close: Some(close), .. } if open == BAR && close == BAR)
}

/// True for a closed pair of single or double bars.
pub(crate) fn is_any_bar_group(node: &Node) -> bool {
	matches!(&node.kind, NodeKind::Group { open, close: Some(close), .. }
		if open == close && (open == BAR || open == DOUBLE_BAR))
}

/// True if `items` end in something a right bar could follow: an operand, or a sign that ends one.
pub(crate) fn ends_operand(items: &[Node]) -> bool {
	if let [.., before, last] = items
		&& is_exists(before)
		&& is_operator(last, FACTORIAL)
	{
		return false;
	}
	let mut budget = MARKLESS;
	items.iter().rev().find_map(|item| ending(item, &mut budget)).unwrap_or(false)
}

/// How many nodes [`ends_operand`] looks at, going back past those that leave no mark, before it takes it that nothing is there: so that a row of many invisible operators is not gone through again for each item after them. Nothing that people write has this many in a row.
const MARKLESS: usize = 64;

/// True if a bar after `items` and a space, with nothing after it yet, is taken to mean "such that". A left bar with the rest still to come looks the same, and one could come after a function name or an ellipsis and its space.
pub(crate) fn such_that_is_due(items: &[Node]) -> bool {
	let ellipsis = matches!(items.last(), Some(Node { kind: NodeKind::Operator(op), .. })
		if operator_class(op) == OperatorClass::Ellipsis);
	ends_operand(items) && !ellipsis && !items.last().is_some_and(is_function_base)
}

/// Whether `node` ends an operand, or nothing if it leaves no mark. Each node looked at takes one from `budget`, and when it is spent the answer is no.
fn ending(node: &Node, budget: &mut usize) -> Option<bool> {
	let Some(left) = budget.checked_sub(1) else { return Some(false) };
	*budget = left;
	match &node.kind {
		NodeKind::Row(items) => items.iter().rev().find_map(|item| ending(item, budget)),
		NodeKind::Scripts { .. } if is_left_script(node) => Some(false),
		// The limits of a sum end nothing.
		NodeKind::Scripts { .. } | NodeKind::Modified { .. } if large_operator(node).is_some() => Some(false),
		NodeKind::Modified { base, .. } => ending(base, budget).or(Some(true)),
		NodeKind::Operator(op) if op == BAR => Some(false),
		NodeKind::Operator(op) => match operator_class(op) {
			OperatorClass::Invisible => None,
			OperatorClass::Sign
			| OperatorClass::Operation
			| OperatorClass::Comparison
			| OperatorClass::Separator
			| OperatorClass::Prefix
			| OperatorClass::OpenQuote
			| OperatorClass::Open => Some(false),
			_ => Some(true),
		},
		// Print has quotation marks and dashes in text, which is taken apart at them after the bars have been paired.
		NodeKind::Text(text) => Some(!text.trim_end().ends_with(['“', '‘', '«', '–', '—'])),
		_ => Some(true),
	}
}

/// For a left bar that comes after `before`: true if the bars so far could as well be paired differently. `|a|b|c|` is the product of `|a|`, `b`, and `|c|`, or the absolute value of `a|b|c`. That needs an operand standing directly against the bars on both of its sides.
///
/// Only the last [`LOOK_BACK`] items are looked at, so that a row of many bars and no pairs is not gone through again for each of them.
pub(crate) fn could_pair_otherwise(before: &[Node]) -> bool {
	let near = &before[before.len().saturating_sub(LOOK_BACK)..];
	let Some(last) = near.iter().rposition(is_any_bar_group) else { return false };
	let mut place = Place::default();
	near[last..].iter().for_each(|item| place.pass(item));
	place.doubtful()
}

/// How far back [`could_pair_otherwise`] looks for a pair of bars. Nothing that people write has this many items between two bars.
const LOOK_BACK: usize = 256;

/// Which sign each single bar among `items` is by where it stands, and whether that is certain. `in_braces` is true for what curly brackets enclose.
///
/// Rule 21.7 of the Nemeth Code says that a bar that means "such that" "is usually part of an expression within braces used for set notation". So the first one there is read as that, and every other as the unspaced bar. A condition follows "such that", and nearly every condition has a sign of comparison, a bar that means "divides", or words. If there is none in braces, or if there is one elsewhere, the bar may be of the other kind.
///
/// The same rule adds "or in association with one of the quantifiers", so a bar straight after what `∃` introduces is read as "such that" too.
fn single_bars(items: &[Node], in_braces: bool) -> Vec<(usize, &'static str, bool)> {
	let mut found = Vec::new();
	let last = |test: fn(&Node) -> bool| items.iter().rposition(test);
	let comparison = last(|item| {
		!is_single_bar(item)
			&& matches!(&item.kind, NodeKind::Operator(op) if operator_class(op) == OperatorClass::Comparison)
	});
	let other = last(|item| matches!(item.kind, NodeKind::Unknown { .. }) || ends_in_text(item));
	let condition = comparison.max(last(is_single_bar)).max(other);
	let mut due = in_braces;
	for (i, _) in items.iter().enumerate().filter(|(_, item)| is_single_bar(item)) {
		if due && ends_operand(&items[..i]) {
			due = false;
			found.push((i, SUCH_THAT, condition > Some(i)));
		} else if follows_exists(&items[..i]) {
			found.push((i, SUCH_THAT, condition > Some(i)));
		} else {
			found.push((i, BAR, (in_braces && !due) || comparison < Some(i)));
		}
	}
	found
}

/// True for an operator that stands for an operand that was left out. A question mark does where an operand is looked for.
fn is_left_out(node: &Node) -> bool {
	is_operator(node, BLANK) || is_operator(node, QUESTION)
}

/// True if `before` ends in `∃` and what it introduces, and nothing more: `∃x`, `∃!x`, `∃x∈A`, or a quantifier that carries its variable as a subscript.
fn follows_exists(before: &[Node]) -> bool {
	let scripted = |node: &Node| matches!(&node.kind, NodeKind::Scripts { base, .. } if is_exists(base));
	let operand = |node: &Node| !matches!(node.kind, NodeKind::Operator(_)) || is_left_out(node);
	// What can come between is short, so there is no need to look far.
	for (i, node) in before.iter().enumerate().rev().take(5) {
		if scripted(node) && i + 1 == before.len() {
			return true;
		}
		if is_exists(node) || scripted(node) {
			let rest = &before[i + 1..];
			let rest = if rest.first().is_some_and(|first| is_operator(first, FACTORIAL)) { &rest[1..] } else { rest };
			return match rest {
				[one] => operand(one),
				[one, sign, set] => operand(one) && is_operator(sign, ELEMENT) && operand(set),
				_ => false,
			};
		}
	}
	false
}

/// Which sign each colon among `items` is by where it stands, and whether that is certain. Print draws the ratio sign as a colon. Between two numerals, or in a proportion, it is read as a ratio, and anywhere else as punctuation. It is certainly punctuation only directly in braces, where it means "such that", in a row with an arrow, as in `f: X→Y`, or with an operand missing.
fn colons(items: &[Node], in_braces: bool) -> Vec<(usize, &'static str, bool)> {
	let has = |test: &dyn Fn(&str) -> bool| items.iter().any(|n| matches!(&n.kind, NodeKind::Operator(op) if test(op)));
	if !has(&|op| op == COLON || op == RATIO) {
		return Vec::new();
	}
	let proportion = has(&|op| op == PROPORTION);
	let explained = in_braces || has(&is_arrow);
	let number = |i: Option<usize>| i.and_then(|i| items.get(i)).is_some_and(|n| matches!(n.kind, NodeKind::Number(_)));
	let mut found = Vec::new();
	for (i, item) in items.iter().enumerate() {
		if !(is_operator(item, COLON) || is_operator(item, RATIO)) {
			continue;
		}
		let numbers = number(i.checked_sub(1)) && number(Some(i + 1));
		let sign = if proportion || numbers { RATIO } else { COLON };
		// `3:15` may be a time of day, and `a:b` a ratio or not.
		let between = ends_operand(&items[..i]) && items.get(i + 1).is_some_and(|next| !is_operator(next, EQUALS));
		found.push((i, sign, proportion || !(numbers || (between && !explained))));
	}
	found
}

/// Makes every single bar in a tree that was read from print the sign that [`single_bars`] says it is. `doubtful` gets what is to be reported.
pub(crate) fn settle(node: &mut Node, in_braces: bool, doubtful: &mut Vec<Diagnostic>, span: &dyn Fn(NodeId) -> Span) {
	match &mut node.kind {
		NodeKind::Row(items) => {
			for (i, sign, certain) in single_bars(items, in_braces) {
				let id = items[i].id;
				items[i].kind = NodeKind::Operator(sign.to_string());
				if !certain {
					let such_that = "\"such that\", which has a space on each side in braille";
					let other = "\"divides\" or \"given\", which has no spaces around it in braille";
					let (read, other) = if sign == SUCH_THAT { (such_that, other) } else { (other, such_that) };
					doubtful.push(
						Diagnostic::new(
							DiagnosticCode::AmbiguousSymbol,
							span(id),
							format!("a vertical bar, read as {read}"),
						)
						.with_node(id)
						.with_alternatives(&[other]),
					);
				}
			}
			// In print `{2|x|y}` may be a set too.
			if in_braces && !items.iter().any(is_single_bar) {
				for i in 1..items.len().saturating_sub(1) {
					let operand = |item: &Node| !matches!(item.kind, NodeKind::Operator(_)) || is_left_out(item);
					if is_bar_group(&items[i]) && operand(&items[i - 1]) && operand(&items[i + 1]) {
						let id = items[i].id;
						doubtful.push(
							Diagnostic::new(
								DiagnosticCode::AmbiguousSymbol,
								span(id),
								"read as a pair of vertical bars",
							)
							.with_node(id)
							.with_alternatives(&["two single bars, the first of them \"such that\""]),
						);
					}
				}
			}
			items.iter_mut().for_each(|item| settle(item, false, doubtful, span));
		}
		NodeKind::Group { open, body, .. } => settle(body, open == "{", doubtful, span),
		NodeKind::Fraction { numerator, denominator, .. }
		| NodeKind::Stack { upper: numerator, lower: denominator, .. } => {
			settle(numerator, false, doubtful, span);
			denominator.iter_mut().for_each(|part| settle(part, false, doubtful, span));
		}
		NodeKind::Radical { index, radicand, .. } => {
			index.iter_mut().for_each(|part| settle(part, false, doubtful, span));
			settle(radicand, false, doubtful, span);
		}
		NodeKind::Table { rows, .. } => {
			rows.iter_mut().flatten().for_each(|cell| settle(cell, false, doubtful, span));
		}
		NodeKind::Scripts { base, sub, sup, .. } => {
			if is_single_bar(base) {
				base.kind = NodeKind::Operator(BAR.to_string());
			}
			settle(base, false, doubtful, span);
			sub.iter_mut().chain(sup).for_each(|part| settle(part, false, doubtful, span));
		}
		NodeKind::Modified { base, under, over, .. } => {
			settle(base, false, doubtful, span);
			under.iter_mut().chain(over).for_each(|part| settle(part, false, doubtful, span));
		}
		_ => {}
	}
}

/// Makes every colon in a tree that was read from print the sign that [`colons`] says it is, except those in `known`. `doubtful` gets what is to be reported.
pub(crate) fn settle_colons(
	node: &mut Node,
	in_braces: bool,
	known: &HashSet<NodeId>,
	doubtful: &mut Vec<Diagnostic>,
	span: &dyn Fn(NodeId) -> Span,
) {
	let mut visit = |node: &mut Node, in_braces| settle_colons(node, in_braces, known, doubtful, span);
	match &mut node.kind {
		NodeKind::Row(items) => {
			items.iter_mut().for_each(|item| visit(item, false));
			for (i, sign, certain) in colons(items, in_braces) {
				let id = items[i].id;
				if !is_operator(&items[i], COLON) || known.contains(&id) {
					continue;
				}
				items[i].kind = NodeKind::Operator(sign.to_string());
				if !certain {
					let (read, other) = if sign == RATIO {
						("a colon, read as a ratio sign", "a colon that is punctuation, as in a time of day")
					} else {
						("read as a colon that is punctuation", "a ratio sign")
					};
					doubtful.push(
						Diagnostic::new(DiagnosticCode::AmbiguousSymbol, span(id), read)
							.with_node(id)
							.with_alternatives(&[other]),
					);
				}
			}
		}
		NodeKind::Group { open, body, .. } => visit(body, open == "{"),
		NodeKind::Fraction { numerator, denominator, .. }
		| NodeKind::Stack { upper: numerator, lower: denominator, .. } => {
			visit(numerator, false);
			denominator.iter_mut().for_each(|part| visit(part, false));
		}
		NodeKind::Radical { index, radicand, .. } => {
			index.iter_mut().for_each(|part| visit(part, false));
			visit(radicand, false);
		}
		NodeKind::Table { rows, .. } => rows.iter_mut().flatten().for_each(|cell| visit(cell, false)),
		NodeKind::Scripts { base, sub, sup, .. } => {
			visit(base, false);
			sub.iter_mut().chain(sup).for_each(|part| visit(part, false));
		}
		NodeKind::Modified { base, under, over, .. } => {
			visit(base, false);
			under.iter_mut().chain(over).for_each(|part| visit(part, false));
		}
		_ => {}
	}
}

/// The colons among `items` that LaTeX has to write as `\colon`, which is always punctuation, since `:` would be read as a ratio sign or reported.
pub(crate) fn colons_to_spell_out(items: &[Node], in_braces: bool) -> HashSet<NodeId> {
	let doubtful =
		|&(i, sign, certain): &(usize, &str, bool)| is_operator(&items[i], COLON) && !(certain && sign == COLON);
	colons(items, in_braces).iter().filter(|c| doubtful(c)).map(|&(i, ..)| items[i].id).collect()
}

/// The colons in `tree` that print cannot keep apart from ratio signs, or the other way round. `has` is the one of the two that the notation has a way of its own to write.
pub(crate) fn colons_lost_in_print(tree: &Node, has: &str) -> Vec<Diagnostic> {
	fn visit(node: &Node, in_braces: bool, has: &str, lost: &mut Vec<Diagnostic>) {
		for (i, sign, _) in colons(node.row_items().unwrap_or_default(), in_braces) {
			let item = &node.row_items().unwrap_or_default()[i];
			if !is_operator(item, sign) && !is_operator(item, has) {
				let message = "print does not show whether this is a colon or a ratio sign, and by where it stands it \
				               will be read as the other";
				lost.push(
					Diagnostic::for_node(DiagnosticCode::AmbiguousSymbol, item.id, message)
						.with_alternatives(&["the sign that was meant"]),
				);
			}
		}
		let braces = matches!(&node.kind, NodeKind::Group { open, .. } if open == "{");
		for (_, child) in node.children() {
			visit(child, braces, has, lost);
		}
	}
	let mut lost = Vec::new();
	visit(tree, false, has, &mut lost);
	lost
}

/// The single bars in `tree` that print cannot keep apart from the other kind: the ones that [`settle`] would change.
pub(crate) fn lost_in_print(tree: &Node) -> Vec<Diagnostic> {
	let mut lost = Vec::new();
	let mut check = |node: &Node, meant: &str| {
		if !matches!(&node.kind, NodeKind::Operator(op) if op == meant) {
			lost.push(
				Diagnostic::for_node(
					DiagnosticCode::AmbiguousSymbol,
					node.id,
					"print does not show which kind of vertical bar this is, and by where it stands it will be read as the \
					 other",
				)
				.with_alternatives(&["the kind of bar that was meant"]),
			);
		}
	};
	tree.walk(&mut |node| {
		let (row, in_braces) = match &node.kind {
			NodeKind::Group { open, body, .. } => (body.as_ref(), open == "{"),
			NodeKind::Scripts { base, sub, sup, .. } => {
				if is_single_bar(base) {
					check(base, BAR);
				}
				for row in [sub, sup].into_iter().flatten() {
					let items = row.row_items().unwrap_or_default();
					single_bars(items, false).iter().for_each(|&(i, meant, _)| check(&items[i], meant));
				}
				(base.as_ref(), false)
			}
			NodeKind::Modified { base, under, over, .. } => {
				for row in [under, over].into_iter().flatten() {
					let items = row.row_items().unwrap_or_default();
					single_bars(items, false).iter().for_each(|&(i, meant, _)| check(&items[i], meant));
				}
				(base.as_ref(), false)
			}
			NodeKind::Fraction { numerator, denominator, .. }
			| NodeKind::Stack { upper: numerator, lower: denominator, .. } => {
				let items = denominator.as_deref().and_then(Node::row_items).unwrap_or_default();
				single_bars(items, false).iter().for_each(|&(i, meant, _)| check(&items[i], meant));
				(numerator.as_ref(), false)
			}
			NodeKind::Radical { index, radicand, .. } => {
				let items = index.as_deref().and_then(Node::row_items).unwrap_or_default();
				single_bars(items, false).iter().for_each(|&(i, meant, _)| check(&items[i], meant));
				(radicand.as_ref(), false)
			}
			NodeKind::Table { rows, .. } => {
				for cell in rows.iter().flatten() {
					let items = cell.row_items().unwrap_or_default();
					single_bars(items, false).iter().for_each(|&(i, meant, _)| check(&items[i], meant));
				}
				return;
			}
			NodeKind::Row(_) if node.id == tree.id => (node, false),
			_ => return,
		};
		let items = row.row_items().unwrap_or_default();
		single_bars(items, in_braces).iter().for_each(|&(i, meant, _)| check(&items[i], meant));
	});
	lost
}

/// The double bars in `tree` that are not one of a pair and that print may seem to pair.
pub(crate) fn double_bars_lost_in_print(tree: &Node) -> Vec<Diagnostic> {
	let mut signs = 0usize;
	let mut single = Vec::new();
	tree.walk(&mut |node| {
		signs += usize::from(matches!(&node.kind, NodeKind::Group { open, .. } if open == DOUBLE_BAR));
		if is_operator(node, DOUBLE_BAR) {
			single.push(node.id);
		}
	});
	if single.is_empty() {
		return Vec::new();
	}
	let mut certain = None;
	let mut in_bars = None;
	if signs + single.len() == 1 {
		tree.walk(&mut |node| {
			// The right one of two single bars around it would not be seen.
			if let NodeKind::Group { open, body, .. } = &node.kind
				&& open == BAR
			{
				in_bars = Some(body.id);
			}
			let items = node.row_items().unwrap_or_default();
			if let Some(at) = items.iter().position(|item| is_operator(item, DOUBLE_BAR))
				&& in_bars != Some(node.id)
				&& ends_operand(&items[..at])
			{
				certain = Some(items[at].id);
			}
		});
	}
	let lost = single.into_iter().filter(|&id| certain != Some(id));
	let message = "print does not show that this double vertical bar is not one of a pair";
	lost.map(|id| {
		Diagnostic::for_node(DiagnosticCode::AmbiguousSymbol, id, message)
			.with_alternatives(&["the single sign that was meant"])
	})
	.collect()
}

/// True if `node` is a function name, or one with scripts or limits.
pub(crate) fn is_function_base(node: &Node) -> bool {
	match &node.kind {
		NodeKind::Identifier(name) => is_function_name(name),
		NodeKind::Scripts { base, .. } | NodeKind::Modified { base, .. } => is_function_base(base),
		_ => false,
	}
}

/// What has come since the last closed pair of bars in a row.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum SinceBars {
	/// There has been no such pair, or what came next was a sign.
	#[default]
	Apart,
	/// Nothing.
	Nothing,
	/// An operand, directly after the bars.
	Operand,
}

/// What is known about a place in a row from what comes before it. Kept up item by item, so that a long row is gone through once.
#[derive(Clone, Copy, Default)]
pub(crate) struct Place {
	/// Directly between two bars, with no other construct around it.
	pub(crate) in_bars: bool,
	/// After something a right bar could follow.
	pub(crate) after_operand: bool,
	/// After a function name, or one with scripts.
	pub(crate) after_function: bool,
	/// After an ellipsis.
	pub(crate) after_ellipsis: bool,
	/// Directly after `∃`.
	pub(crate) after_exists: bool,
	/// A single double bar has come before in this row. Print writes it as it writes either one of a pair, so a pair of double bars after it could be read as its partner and something else.
	pub(crate) after_lone_double_bar: bool,
	/// The bar that opened what this is in is a single one, which braille shows only once something other than a right bar ends it.
	single_bar: bool,
	/// The item before this one ends in a script that has such a bar in it. True if a bar after a space would not be taken for its partner.
	open_script: Option<bool>,
	since_bars: SinceBars,
}

impl Place {
	/// The beginning of what a group opened by `open` holds.
	pub(crate) fn inside(open: &str) -> Place {
		Place { in_bars: open == BAR || open == DOUBLE_BAR, ..Place::default() }
	}

	/// Moves on past `item`.
	pub(crate) fn pass(&mut self, item: &Node) {
		// The `!` of `∃!` ends nothing.
		let one = self.after_exists && is_operator(item, FACTORIAL);
		let mut budget = MARKLESS;
		self.after_operand = !one && ending(item, &mut budget).unwrap_or(self.after_operand);
		self.after_function = is_function_base(item);
		self.after_ellipsis =
			matches!(&item.kind, NodeKind::Operator(op) if operator_class(op) == OperatorClass::Ellipsis);
		self.after_exists = is_exists(item);
		self.after_lone_double_bar |= is_operator(item, DOUBLE_BAR);
		let sign = matches!(&item.kind, NodeKind::Operator(op) if operator_class(op) != OperatorClass::Ellipsis);
		self.since_bars = match self.since_bars {
			_ if is_any_bar_group(item) => SinceBars::Nothing,
			SinceBars::Nothing if !sign => SinceBars::Operand,
			SinceBars::Nothing => SinceBars::Apart,
			other => other,
		};
	}

	/// Moves on past `item` as [`Place::pass`] does, for braille, where a single bar with no spaces is read as a left one until what it is in ends without a partner for it.
	pub(crate) fn pass_in_braille(&mut self, item: &Node) {
		self.step_in_braille(item);
		self.open_script = open_script(item);
	}

	fn step_in_braille(&mut self, item: &Node) {
		if is_bar(item) {
			*self = Place { single_bar: self.fits_single_bar(), ..Place::inside(BAR) };
		} else if self.single_bar && is_single_bar(item) {
			*self = Place::default();
		} else {
			self.pass(item);
		}
	}

	/// What a "such that" here, with a space on each side of it, is in braille: `None` if no bar is open that it could be the partner of, and otherwise whether it will nevertheless be read as what it is. After a function name or an ellipsis it will not, since a right bar has a space before it there too.
	pub(crate) fn such_that_in_open_bar(&self) -> Option<bool> {
		let here = self.in_bars.then(|| self.single_bar && self.such_that_is_due());
		both(here, self.open_script)
	}

	fn such_that_is_due(&self) -> bool {
		self.after_operand && !self.after_function && !self.after_ellipsis
	}

	/// A single bar here will be read as one.
	pub(crate) fn fits_single_bar(&self) -> bool {
		self.after_operand && !self.in_bars
	}

	/// Directly after a closed pair of bars.
	pub(crate) fn after_bars(&self) -> bool {
		self.since_bars == SinceBars::Nothing
	}

	/// A left bar here could be paired in another way: see [`could_pair_otherwise`].
	pub(crate) fn doubtful(&self) -> bool {
		self.since_bars == SinceBars::Operand && self.after_operand
	}
}

/// For [`Place::open_script`]. Goes down through the last script of the last item for as long as there is one.
fn open_script(mut node: &Node) -> Option<bool> {
	let mut found = None;
	while let NodeKind::Scripts { sub, sup, .. } = &node.kind {
		// Primes come before a subscript (Nemeth Rule 14.12.2).
		let sup = sup.as_deref().filter(|sup| sub.is_none() || !is_primes(sup));
		let Some(items) = sup.or(sub.as_deref()).and_then(Node::row_items) else { break };
		let mut place = Place::default();
		items.iter().for_each(|item| place.step_in_braille(item));
		found = both(found, place.such_that_in_open_bar());
		let Some(last) = items.last() else { break };
		node = last;
	}
	found
}

/// What two answers about open bars, where `None` is that there is no such bar, come to together.
fn both(a: Option<bool>, b: Option<bool>) -> Option<bool> {
	match (a, b) {
		(Some(a), Some(b)) => Some(a && b),
		_ => a.or(b),
	}
}
