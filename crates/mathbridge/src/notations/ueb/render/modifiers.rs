//! What is printed directly over and under an item: GTM 7.9 and 12.

use super::{Kind, Linearizer, linearize::level};
use crate::{
	Unclosed,
	diag::quote,
	map::Part,
	modified::{bars, core_sign, is_mark, only_sign},
	symbols::{self as sym, OperatorClass, is_function_name, operator_class},
	tree::{Node, NodeId, NodeKind, Slot},
	ueb::symbols::{self as ueb, DOTS, MARKS_OVER, MARKS_UNDER, SIGNS, Sign, sign_for},
};

/// One thing over or under an item.
enum Modifier<'a> {
	/// A sign of its own, written after the item.
	Mark(&'static Sign, NodeId),
	/// Dots, after an indicator.
	Dots(&'static Sign, NodeId),
	/// Anything else, after an indicator. The flag says whether it is finished.
	Row(&'a Node, bool),
}

impl Linearizer {
	/// Writes a [`NodeKind::Modified`]. With `after_number`, it comes after digits, which what is over it is not over.
	pub(super) fn modified(&mut self, node: &Node, after_number: bool, height: usize) {
		let NodeKind::Modified { base, under, over, open } = &node.kind else { return };
		self.incomplete |= open.is_some();
		let open = open.filter(|_| self.unclosed == Unclosed::AsTyped);
		let mut modifiers = Vec::new();
		for (slot, row) in [(Slot::Under, under), (Slot::Over, over)] {
			if let Some(row) = row {
				self.find_modifiers(node, slot, row, open != Some(slot), &mut modifiers);
			}
		}
		// A bar or the like belongs to the item, and a limit to the item with its bar.
		modifiers.sort_by_key(|(_, modifier)| !matches!(modifier, Modifier::Mark(..)));
		// What is under and what is over a sum follow each other (GTM 7.9). Any other two on the same item need grouping indicators (GTM 12.2). There is at most one on each side that is not a mark.
		let pair = match modifiers.as_slice() {
			[.., (_, a), _] => !matches!(a, Modifier::Mark(..)),
			_ => false,
		};
		let wraps = modifiers.len().saturating_sub(1 + usize::from(pair));
		let marked = matches!(modifiers.first(), Some((_, Modifier::Mark(..))));
		let grouped = !modifiers.is_empty()
			&& match &base.kind {
				NodeKind::Row(items) => !items.is_empty(),
				NodeKind::Stack { .. } | NodeKind::Scripts { .. } | NodeKind::Modified { .. } => true,
				// A mark is over one symbol, and a name is several.
				NodeKind::Identifier(text) => marked && is_function_name(text),
				NodeKind::Text(_) => super::words::is_long_text(base),
				// Nor are two integral signs one.
				NodeKind::Operator(op) => marked && matches!(op.as_str(), sym::DOUBLE_INTEGRAL | sym::TRIPLE_INTEGRAL),
				// GTM 12.1: "otherwise the dot would refer to the entire number".
				NodeKind::Number(_) => after_number,
				_ => false,
			};
		// The spaces around a sign go around the whole.
		let class = core_sign(base)
			.filter(|&op| op != sym::RATIO && (op != sym::TILDE || self.after_operand))
			.map(operator_class)
			.filter(|_| self.baseline);
		let baseline = self.baseline;
		if class.is_some() {
			self.baseline = false;
		}
		if class == Some(OperatorClass::Comparison) {
			self.space(node.id);
		}
		for _ in 0..wraps {
			let label = "opening braille grouping indicator";
			self.push(Kind::Open, vec![ueb::GROUPING_OPEN], node.id, Part::Extra, label);
		}
		self.after_number = after_number;
		if grouped {
			self.grouped(base, node.id, Slot::Base, height);
		} else {
			self.followed(!modifiers.is_empty(), |lin| lin.node(base, height + 1));
		}
		let count = modifiers.len();
		for (i, (slot, modifier)) in modifiers.into_iter().enumerate() {
			let more = i + 1 < count;
			match modifier {
				Modifier::Mark(sign, id) => self.sign(Kind::Mark, sign, id, Part::Atom),
				Modifier::Dots(sign, id) => self.dots(node, slot, sign, id),
				Modifier::Row(row, closed) => {
					// Only the last can be left open.
					self.followed(more, |lin| lin.script(node.id, row, slot, closed || more, height));
				}
			}
			if more && !(i + 2 == count && pair) {
				let label = "closing braille grouping indicator";
				self.push(Kind::Close, vec![ueb::GROUPING_CLOSE], node.id, Part::Extra, label);
			}
		}
		self.baseline = baseline;
		if matches!(class, Some(OperatorClass::Comparison | OperatorClass::Separator)) {
			self.space(node.id);
		}
	}

	/// Adds what `row` is to `found`.
	fn find_modifiers<'a>(
		&mut self,
		node: &Node,
		slot: Slot,
		row: &'a Node,
		closed: bool,
		found: &mut Vec<(Slot, Modifier<'a>)>,
	) {
		let marks = if slot == Slot::Under { MARKS_UNDER } else { MARKS_OVER };
		if closed
			&& bars(row).is_some()
			&& let Some(bar) = sign_for(marks, sym::MACRON)
		{
			found.extend(row.row_items().into_iter().flatten().map(|item| (slot, Modifier::Mark(bar, item.id))));
			return;
		}
		let only = only_sign(row).filter(|_| closed).zip(row.row_items().and_then(<[Node]>::first));
		let modifier = match only {
			None => Modifier::Row(row, closed),
			Some((op, &Node { id, .. })) => {
				if let Some(sign) = sign_for(marks, op) {
					Modifier::Mark(sign, id)
				} else if let Some(sign) = sign_for(DOTS, op) {
					Modifier::Dots(sign, id)
				} else if is_mark(op) && sign_for(SIGNS, op).is_none() {
					let message = format!(
						"UEB has no sign for {op} {} an expression; it was left out",
						slot.name(),
						op = quote(op)
					);
					self.unsupported(node, message);
					return;
				} else {
					Modifier::Row(row, closed)
				}
			}
		};
		found.push((slot, modifier));
	}

	/// GTM 12.1: two dots are in grouping indicators, after the indicator.
	fn dots(&mut self, node: &Node, slot: Slot, sign: &'static Sign, dots: NodeId) {
		let (indicator, label) = level(slot);
		self.push(Kind::Place, indicator, node.id, Part::Before(slot), label);
		let label = "opening braille grouping indicator";
		self.push(Kind::Open, vec![ueb::GROUPING_OPEN], node.id, Part::Extra, label);
		self.sign(Kind::Symbol, sign, dots, Part::Atom);
		let label = "closing braille grouping indicator";
		self.push(Kind::Close, vec![ueb::GROUPING_CLOSE], node.id, Part::After(slot), label);
		self.push(Kind::ItemEnd, Vec::new(), node.id, Part::After(slot), "");
	}
}

/// True if `row` is written as marks, and not after an indicator.
pub(super) fn is_marks(row: &Node) -> bool {
	bars(row).is_some() || only_sign(row).is_some_and(|op| sign_for(MARKS_OVER, op).is_some())
}
