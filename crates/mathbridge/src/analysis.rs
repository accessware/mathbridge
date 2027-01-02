//! Completeness checks that are the same for every notation.
//!
//! Parsers record gaps in the tree itself: an empty row where a numerator should be, no denominator, no closing delimiter. This pass walks the finished tree and turns each gap into an [`Incomplete`](crate::DiagnosticClass::Incomplete) diagnostic, so that `1+`, `⠼⠂⠬`, and `<mn>1</mn><mo>+</mo>` are reported the same way.
//!
//! It deliberately does not interpret the mathematics. "Operand" here means only "something that is not an operator".

use std::collections::HashSet;

use crate::{
	diag::{self, Diagnostic, DiagnosticCode, quote},
	left::{carriers, is_left_script},
	modified::{bars, core_sign, large_operator, only_sign},
	symbols::{
		BECAUSE, COLON, EQUALS, EXISTS, OperatorClass, QUESTION, THEREFORE, TILDE, operator_class, tilde_means_not,
	},
	text::Span,
	tree::{Node, NodeKind, Slot},
};

pub(crate) fn check(root: &Node, spans: &[Span], out: &mut Vec<Diagnostic>) {
	let span_of = |n: &Node| spans.get(n.id.0 as usize).copied().unwrap_or_default();
	// A sign that stands alone over or under something needs no operand.
	let mut marks = HashSet::new();
	// The left scripts that have something to belong to.
	let mut carried = HashSet::new();
	// What a sign at either end of a cell needs may be in the cell beside it, or in the next row.
	let mut cells = HashSet::new();
	root.walk(&mut |node| match &node.kind {
		NodeKind::Row(_) if marks.remove(&node.id) => {}
		NodeKind::Row(items) => {
			let found = carriers(items);
			carried.extend(items.iter().zip(found).filter(|(_, at)| at.is_some()).map(|(item, _)| item.id));
			check_row(items, cells.remove(&node.id), &span_of, out);
		}
		// A matrix that has not ended is one thing that is not closed, and not two.
		NodeKind::Group { body, close: None, .. }
			if matches!(body.only_table(), Some(Node { kind: NodeKind::Table { closed: false, .. }, .. })) => {}
		NodeKind::Group { open, close: None, .. } => {
			let msg = format!("the group opened by {open} is not closed", open = quote(open));
			push(out, DiagnosticCode::UnclosedGroup, span_of(node), node, msg);
		}
		NodeKind::Fraction { numerator, denominator, closed } => {
			if numerator.is_empty_row() {
				let msg = "the fraction has no numerator";
				push(out, DiagnosticCode::MissingNumerator, span_of(numerator), node, msg.into());
			}
			match denominator {
				None => {
					let at = Span::empty(span_of(node).end);
					let msg = "the fraction has no denominator yet";
					push(out, DiagnosticCode::MissingDenominator, at, node, msg.into());
				}
				Some(d) => {
					if d.is_empty_row() {
						let msg = "the fraction has an empty denominator";
						push(out, DiagnosticCode::MissingDenominator, span_of(d), node, msg.into());
					}
					if !closed {
						let msg = "the fraction is not closed";
						push(out, DiagnosticCode::UnclosedFraction, span_of(node), node, msg.into());
					}
				}
			}
		}
		NodeKind::Stack { upper, lower, closed } => {
			if upper.is_empty_row() {
				let msg = "there is nothing in the upper part";
				push(out, DiagnosticCode::MissingNumerator, span_of(upper), node, msg.into());
			}
			if lower.as_deref().is_none_or(Node::is_empty_row) {
				let at = lower.as_deref().map_or(Span::empty(span_of(node).end), span_of);
				push(out, DiagnosticCode::MissingDenominator, at, node, "there is nothing in the lower part".into());
			} else if !closed {
				push(out, DiagnosticCode::UnclosedFraction, span_of(node), node, "the lower part is not closed".into());
			}
		}
		NodeKind::Table { rows, closed, .. } => {
			cells.extend(rows.iter().flatten().map(|cell| cell.id));
			if !closed {
				push(out, DiagnosticCode::UnclosedDelimiter, span_of(node), node, "the table is not closed".into());
			}
		}
		NodeKind::Radical { index, radicand, closed } => {
			if let Some(i) = index
				&& i.is_empty_row()
			{
				let msg = "the radical has an empty index";
				push(out, DiagnosticCode::MissingIndex, span_of(i), node, msg.into());
			}
			if radicand.is_empty_row() {
				let msg = "the radical has nothing under it";
				push(out, DiagnosticCode::MissingRadicand, span_of(radicand), node, msg.into());
			}
			if !closed {
				let msg = "the radical is not closed";
				push(out, DiagnosticCode::UnclosedRadical, span_of(node), node, msg.into());
			}
		}
		NodeKind::Scripts { base, sub, sup, open } => {
			let carried = carried.remove(&node.id);
			if base.is_empty_row() && !carried {
				let msg = "the script has nothing to attach to";
				push(out, DiagnosticCode::MissingBase, span_of(base), node, msg.into());
			}
			for (script, slot) in [(sub, Slot::Subscript), (sup, Slot::Superscript)] {
				let Some(s) = script else { continue };
				if *open != Some(slot) && only_sign(s).is_some() {
					// A sign on its own in a finished script stands for itself: the minus sign of Example 14-24 of the Nemeth Code, and the `+` of a limit from the right, `0^+`.
					marks.insert(s.id);
				}
				if s.is_empty_row() {
					push(out, DiagnosticCode::MissingScript, span_of(s), node, format!("the {} is empty", slot.name()));
				}
				if *open == Some(slot) {
					push(
						out,
						DiagnosticCode::UnclosedScript,
						span_of(node),
						node,
						format!("the {} is not closed", slot.name()),
					);
				}
			}
		}
		NodeKind::Modified { base, under, over, open } => {
			if base.is_empty_row() {
				let msg = "there is nothing here for this to be over or under";
				push(out, DiagnosticCode::MissingBase, span_of(base), node, msg.into());
			}
			if *open == Some(Slot::Base) {
				let msg = "the expression that has something over or under it is not closed";
				push(out, DiagnosticCode::UnclosedModified, span_of(node), node, msg.into());
			}
			for (modifier, slot) in [(under, Slot::Under), (over, Slot::Over)] {
				let Some(row) = modifier else { continue };
				if only_sign(row).is_some() || bars(row).is_some() {
					marks.insert(row.id);
				}
				let what = slot.name();
				if row.is_empty_row() {
					let msg = format!("there is nothing {what} the expression yet");
					push(out, DiagnosticCode::MissingModifier, span_of(row), node, msg);
				}
				if *open == Some(slot) {
					let msg = format!("what is {what} the expression is not closed");
					push(out, DiagnosticCode::UnclosedModified, span_of(node), node, msg);
				}
			}
		}
		_ => {}
	});
}

fn push(out: &mut Vec<Diagnostic>, code: DiagnosticCode, span: Span, node: &Node, message: String) {
	diag::push_capped(out, Diagnostic::new(code, span, message).with_node(node.id));
}

/// What an item of a row is, as far as operand checking cares.
#[derive(Clone, Copy, PartialEq)]
enum Role {
	Operand,
	Operator(OperatorClass),
}

fn role(node: &Node) -> Role {
	if is_left_script(node) {
		return Role::Operator(OperatorClass::Prefix);
	}
	match core_sign(node).or_else(|| large_operator(node)).map(operator_class) {
		// An ellipsis stands where terms were left out.
		None | Some(OperatorClass::Ellipsis) => Role::Operand,
		Some(class) => Role::Operator(class),
	}
}

/// `in_cell` is true for a cell of a table, whose first sign and last one may be given what they need by what is beside it.
fn check_row(items: &[Node], in_cell: bool, span_of: &dyn Fn(&Node) -> Span, out: &mut Vec<Diagnostic>) {
	// Invisible operators are not on the page, so they neither need operands nor count as one.
	let visible: Vec<&Node> = items.iter().filter(|n| role(n) != Role::Operator(OperatorClass::Invisible)).collect();
	let is = |node: Option<&&Node>, op: &str| matches!(node, Some(Node { kind: NodeKind::Operator(o), .. }) if o == op);
	let mut row_roles: Vec<Role> = visible.iter().map(|node| role(node)).collect();
	let placed = items.iter().enumerate().filter(|(_, n)| role(n) != Role::Operator(OperatorClass::Invisible));
	for (at, (i, node)) in placed.enumerate() {
		// A tilde may mean "not", and the `!` of `∃!` is not a factorial.
		let means_not = is(Some(&node), TILDE) && tilde_means_not(&items[..i]);
		let one = row_roles[at] == Role::Operator(OperatorClass::Postfix)
			&& at.checked_sub(1).is_some_and(|before| is(visible.get(before), EXISTS));
		if means_not || one {
			row_roles[at] = Role::Operator(OperatorClass::Prefix);
		}
	}
	for (i, node) in visible.iter().enumerate() {
		let Role::Operator(class) = row_roles[i] else { continue };
		let Some(op) = core_sign(node).or_else(|| large_operator(node)) else { continue };
		// In `the sign “+”` it is the sign itself that is meant.
		let role_at = |at: Option<usize>| at.and_then(|at| row_roles.get(at));
		if role_at(i.checked_sub(1)) == Some(&Role::Operator(OperatorClass::OpenQuote))
			&& role_at(Some(i + 1)) == Some(&Role::Operator(OperatorClass::CloseQuote))
		{
			continue;
		}
		let ends = |role: &Role| {
			matches!(
				role,
				Role::Operand | Role::Operator(OperatorClass::Close | OperatorClass::Postfix | OperatorClass::Prime)
			)
		};
		// `7×2 ? 14` may lack a sign, and `3 ft. ? in.` a quantity.
		if op == QUESTION
			&& role_at(i.checked_sub(1)).is_some_and(ends)
			&& role_at(Some(i + 1)) == Some(&Role::Operand)
			&& out.iter().all(|found| found.node != Some(node.id))
		{
			let message = "a question mark between two things, read as punctuation";
			diag::push_capped(
				out,
				Diagnostic::new(DiagnosticCode::AmbiguousSymbol, span_of(node), message)
					.with_node(node.id)
					.with_alternatives(&["something that was left out"]),
			);
		}
		let (needs_left, needs_right) = match class {
			OperatorClass::Sign | OperatorClass::Prefix => (false, true),
			OperatorClass::Operation | OperatorClass::Comparison => (true, true),
			OperatorClass::Postfix => (true, false),
			_ => continue,
		};
		let prev = i.checked_sub(1).map(|j| row_roles[j]);
		let next = row_roles.get(i + 1).copied();
		// On the left: anything but another operator will do. A stray closing delimiter, a factorial sign, a prime, or an unclassified symbol ends an operand, so those are accepted too.
		let has_left = matches!(
			prev,
			Some(
				Role::Operand
					| Role::Operator(
						OperatorClass::Close
							| OperatorClass::CloseQuote
							| OperatorClass::Other
							| OperatorClass::Postfix
							| OperatorClass::Prime
					)
			)
		);
		// On the right: an operand, or something that can begin one.
		let has_right = matches!(
			next,
			Some(
				Role::Operand
					| Role::Operator(
						OperatorClass::Sign
							| OperatorClass::Prefix
							| OperatorClass::Open
							| OperatorClass::OpenQuote
							| OperatorClass::Other
					)
			)
		);
		// Comparison signs written side by side, as in `<=`, read as one sign (Nemeth Rule 24.1.f has such a pair), so one of them is not missing an operand where it meets the other.
		let comparison = Some(Role::Operator(OperatorClass::Comparison));
		// `:=` is one sign too.
		let defines = op == EQUALS && i.checked_sub(1).is_some_and(|before| is(visible.get(before), COLON));
		let has_left =
			has_left || (in_cell && i == 0) || defines || (class == OperatorClass::Comparison && prev == comparison);
		let has_right = has_right
			|| (in_cell && i + 1 == visible.len())
			|| (class == OperatorClass::Comparison && next == comparison);
		let span = span_of(node);
		// `∴` and `∵` may begin a statement.
		let begins = matches!(op, THEREFORE | BECAUSE);
		if needs_left && !has_left && !begins {
			let msg = format!("{op} has nothing before it", op = quote(op));
			push(out, DiagnosticCode::MissingOperand, Span::empty(span.start), node, msg);
		}
		if needs_right && !has_right {
			let msg = format!("{op} has nothing after it", op = quote(op));
			push(out, DiagnosticCode::MissingOperand, Span::empty(span.end), node, msg);
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::tree::TreeBuilder;

	fn codes(root: &Node) -> Vec<DiagnosticCode> {
		let spans = vec![Span::empty(0); root.node_count() + 8];
		let mut out = Vec::new();
		check(root, &spans, &mut out);
		out.into_iter().map(|d| d.code).collect()
	}

	#[test]
	fn operands() {
		let mut b = TreeBuilder::new();
		let items = vec![b.number("1"), b.operator("+")];
		assert_eq!(codes(&b.row(items)), [DiagnosticCode::MissingOperand]);

		let items = vec![b.operator("\u{2212}"), b.number("1")];
		assert_eq!(codes(&b.row(items)), [], "a leading sign is fine");

		let items = vec![b.operator("\u{00D7}"), b.number("1")];
		assert_eq!(codes(&b.row(items)), [DiagnosticCode::MissingOperand]);

		let items = vec![b.operator("=")];
		assert_eq!(codes(&b.row(items)), [DiagnosticCode::MissingOperand, DiagnosticCode::MissingOperand]);

		let items = vec![b.number("2"), b.operator("\u{00D7}"), b.operator("\u{2212}"), b.number("3")];
		assert_eq!(codes(&b.row(items)), [], "a sign may follow an operation");

		let items = vec![b.number("2"), b.operator("<"), b.operator("="), b.number("3")];
		assert_eq!(codes(&b.row(items)), [], "comparison signs side by side read as one sign");

		let items = vec![b.number("2"), b.operator("<"), b.operator("=")];
		assert_eq!(codes(&b.row(items)), [DiagnosticCode::MissingOperand]);

		let items = vec![b.number("2"), b.operator("="), b.operator("+")];
		assert_eq!(codes(&b.row(items)), [DiagnosticCode::MissingOperand], "only the plus sign lacks an operand");

		let items = vec![b.number("2"), b.operator("+"), b.operator("="), b.number("3")];
		assert_eq!(codes(&b.row(items)), [DiagnosticCode::MissingOperand, DiagnosticCode::MissingOperand]);

		let items = vec![b.number("2"), b.operator("\u{2062}"), b.identifier("x")];
		assert_eq!(codes(&b.row(items)), [], "invisible times needs nothing");
	}

	#[test]
	fn quoted_signs() {
		let mut b = TreeBuilder::new();
		let items = vec![b.operator("“"), b.operator("+"), b.operator("”")];
		assert_eq!(codes(&b.row(items)), [], "the sign itself is meant");
		let items = vec![b.operator("“"), b.identifier("x"), b.operator("+"), b.operator("”")];
		assert_eq!(codes(&b.row(items)), [DiagnosticCode::MissingOperand]);
		let items = vec![b.number("1"), b.operator("+"), b.operator("“"), b.identifier("x"), b.operator("”")];
		assert_eq!(codes(&b.row(items)), []);
		let items = vec![b.number("1"), b.operator("–"), b.number("2")];
		assert_eq!(codes(&b.row(items)), []);
	}

	#[test]
	fn prefix_signs() {
		let mut b = TreeBuilder::new();
		let items = vec![b.operator("∀"), b.identifier("x")];
		assert_eq!(codes(&b.row(items)), []);
		let items = vec![b.identifier("p"), b.operator("∧"), b.operator("¬"), b.identifier("q")];
		assert_eq!(codes(&b.row(items)), []);
		let items = vec![b.operator("∃"), b.operator("!"), b.identifier("x")];
		assert_eq!(codes(&b.row(items)), [], "the ! of ∃! needs nothing before it");
		let items = vec![b.operator("∃"), b.operator("!")];
		assert_eq!(codes(&b.row(items)), [DiagnosticCode::MissingOperand]);
		let items = vec![b.identifier("x"), b.operator("="), b.operator("∀")];
		assert_eq!(codes(&b.row(items)), [DiagnosticCode::MissingOperand]);
		let items = vec![b.operator("∼"), b.identifier("p")];
		assert_eq!(codes(&b.row(items)), [], "nothing before it, so it means \"not\"");
		let items = vec![b.identifier("x"), b.operator("∼")];
		assert_eq!(codes(&b.row(items)), [DiagnosticCode::MissingOperand]);
		let items = vec![b.operator("→"), b.identifier("x")];
		assert_eq!(codes(&b.row(items)), [DiagnosticCode::MissingOperand]);
	}

	#[test]
	fn structures() {
		let mut b = TreeBuilder::new();
		let one = b.number("1");
		let f = b.fraction(vec![], vec![one]);
		assert_eq!(codes(&b.row(vec![f])), [DiagnosticCode::MissingNumerator]);

		let r = b.sqrt(vec![]);
		assert_eq!(codes(&b.row(vec![r])), [DiagnosticCode::MissingRadicand]);

		let x = b.identifier("x");
		let s = b.scripts(x, crate::tree::SubSup::Sup(vec![]));
		assert_eq!(codes(&b.row(vec![s])), [DiagnosticCode::MissingScript]);

		let empty = b.row(vec![]);
		let two = b.number("2");
		let s = b.scripts(empty, crate::tree::SubSup::Sup(vec![two]));
		assert_eq!(codes(&b.row(vec![s])), [DiagnosticCode::MissingBase]);
	}
}
