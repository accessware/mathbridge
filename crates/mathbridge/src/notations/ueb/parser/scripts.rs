//! Superscripts and subscripts, primes, and the degree sign, which go on the item before them (GTM 6).

use super::{
	Capitals, Cell, Close, Diagnostic, DiagnosticCode, Node, NodeId, NodeKind, Open, OperatorClass, Parser, Part, Slot,
	Span, leading_primes, operator_class, settle, sym, ueb,
};

impl Parser<'_> {
	/// Reads a level indicator and the item it applies to (GTM 7.1), and gives the item as a row. If the item is in grouping indicators that are not closed, also gives where they open.
	pub(super) fn level_and_item(&mut self, owner: NodeId, slot: Slot, depth: usize) -> (Node, Option<Span>) {
		let grade1 = self.begin_symbol();
		if self.capitals == Capitals::Word {
			self.capitals = Capitals::Off;
		}
		let (what, contraction, label) = match slot {
			Slot::Subscript => ("a subscript indicator", "en", "subscript indicator"),
			Slot::Lower => ("a vertical juxtaposition indicator", "er", "vertical juxtaposition indicator"),
			Slot::Under => ("", "", "directly below indicator"),
			Slot::Over => ("", "", "directly above indicator"),
			_ => ("a superscript indicator", "in", "superscript indicator"),
		};
		let places = matches!(slot, Slot::Under | Slot::Over);
		let span = self.take(1 + usize::from(places), owner, Part::Before(slot), label);
		if !places {
			self.needs_grade1(grade1, span, what, contraction);
		}
		self.letter_end = None;
		self.indicators(owner);
		let (row, start) = (self.sink.fresh(), self.here());
		let mut items = Vec::new();
		let mut unclosed = None;
		self.scripts += 1;
		let dots = if places { self.dots(owner, slot) } else { None };
		if let Some(dots) = dots {
			items.push(dots);
		} else if self.at(self.pos, ueb::GROUPING_OPEN) {
			let grade1 = self.begin_symbol();
			let opening = self.take(1, owner, Part::Extra, "opening braille grouping indicator");
			self.needs_grade1(grade1, opening, "an opening braille grouping indicator", "gh");
			self.open.push(Open::Script);
			items = self.row(row, depth + 1);
			self.open.pop();
			unclosed = (!self.close_grouping(owner, Part::After(slot))).then_some(opening);
		} else if self.pos < self.cells.len()
			&& !self.at(self.pos, Cell::BLANK)
			&& !self.at(self.pos, ueb::SUBSCRIPT)
			&& !self.at(self.pos, ueb::SUPERSCRIPT)
			&& self.close_at(self.pos).is_none_or(|(close, _)| close == Close::Bar && !self.ends_row(close, &[]))
		{
			if self.at(self.pos, ueb::PRIME) {
				self.begin_symbol();
				items.push(self.operator(1, sym::PRIME, "prime"));
			} else {
				self.symbols(&mut items, owner, depth + 1, true);
			}
		}
		self.scripts -= 1;
		let mut read = self.sink.node_with(row, NodeKind::Row(items), Span::new(start, self.here()));
		if self.scripts == 0 {
			// Here the two kinds of single bar look the same, as in print.
			let mut doubtful = Vec::new();
			settle(&mut read, false, &mut doubtful, &|id| self.sink.span(id));
			doubtful.into_iter().for_each(|diagnostic| self.sink.diag_full(diagnostic));
		}
		(read, unclosed)
	}

	/// Takes what a script or a prime applies to off the end of `items`: the last item, if it is something that can carry one.
	pub(super) fn base(&mut self, items: &mut Vec<Node>, after_space: bool) -> Option<Node> {
		let carries = match &items.last()?.kind {
			NodeKind::Operator(op) => {
				// A bar with scripts is "evaluated at".
				self.sealed == items.last().map(|n| n.id)
					|| op == sym::BAR
					|| !matches!(
						operator_class(op),
						OperatorClass::Sign
							| OperatorClass::Operation
							| OperatorClass::Comparison
							| OperatorClass::Separator
							| OperatorClass::Open
							| OperatorClass::OpenQuote
					)
			}
			_ => true,
		};
		if carries && !after_space { items.pop() } else { None }
	}

	/// Reads the vertical juxtaposition indicator and what comes after it, which is below the last of `items` (GTM 14.3.3).
	pub(super) fn stack(&mut self, items: &mut Vec<Node>, after_space: bool, depth: usize) {
		let start = self.here();
		let upper = if after_space { None } else { items.pop() };
		let fits = upper.as_ref().is_none_or(|item| self.sink.can_enclose(item, depth, false));
		if depth >= self.sink.max_depth() || !fits {
			items.extend(upper);
			self.begin_symbol();
			let node = self.too_deep(1);
			self.put_back(items, node);
			return;
		}
		if let Some(upper) = &upper {
			let several = matches!(upper.kind, NodeKind::Scripts { .. } | NodeKind::Modified { .. });
			if several && self.sealed != Some(upper.id) {
				let message = "read as below all of the expression, which should then have braille grouping indicators \
				               around it (GTM 14.3)";
				let span = self.span(self.pos, self.pos + 1);
				self.sink.diag(DiagnosticCode::MissingIndicator, span, message);
			}
		}
		let span = upper.as_ref().map_or(Span::empty(start), |upper| self.sink.span(upper.id));
		let upper = match upper {
			Some(row @ Node { kind: NodeKind::Row(_), .. }) => row,
			upper => self.sink.node(NodeKind::Row(upper.into_iter().collect()), span),
		};
		let id = self.sink.fresh();
		let (lower, unclosed) = self.level_and_item(id, Slot::Lower, depth);
		if let Some(opening) = unclosed {
			self.unclosed_grouping(opening);
		}
		let closed = unclosed.is_none() && !lower.is_empty_row();
		let kind = NodeKind::Stack { upper: Box::new(upper), lower: Some(Box::new(lower)), closed };
		let node = self.sink.node_with(id, kind, Span::new(span.start, self.here()));
		let node = self.sink.item(node, depth);
		self.sealed = None;
		items.push(node);
	}

	pub(super) fn script(&mut self, items: &mut Vec<Node>, after_space: bool, depth: usize) {
		let slot = if self.at(self.pos, ueb::SUBSCRIPT) { Slot::Subscript } else { Slot::Superscript };
		if depth >= self.sink.max_depth() {
			self.begin_symbol();
			let node = self.too_deep(1);
			self.put_back(items, node);
			return;
		}
		let start = self.here();
		let base = self.base(items, after_space);
		let sealed = base.as_ref().is_some_and(|b| self.sealed == Some(b.id));
		if let Some(base @ Node { kind: NodeKind::Modified { .. }, .. }) = &base {
			self.check_grouped(base, None, self.span(self.pos, self.pos + 1));
		}
		// A script joins the one its base already has if the two are written as GTM 7.7 writes a subscript and a superscript together, from bottom to top, or if what is there is only primes.
		if let Some(Node { id, kind: NodeKind::Scripts { base: inner, sub, sup, open } }) = base {
			let only_primes = |sup: &Option<Box<Node>>| sup.as_deref().is_some_and(|sup| self.only_primes(sup));
			let joins = !sealed
				&& match slot {
					Slot::Subscript => sub.is_none() && only_primes(&sup),
					_ => sup.is_none() || only_primes(&sup),
				};
			let whole = self.sink.span(id);
			if joins {
				let mark = self.sink.mark();
				let (mut row, unclosed) = self.level_and_item(id, slot, depth);
				let open = unclosed.map(|_| slot);
				let (sub, sup) = match (slot, sup) {
					(Slot::Subscript, sup) => (Some(Box::new(row)), sup),
					(_, None) => (sub, Some(Box::new(row))),
					(_, Some(mut primes)) => {
						// The primes and the rest are one superscript.
						if let (NodeKind::Row(first), NodeKind::Row(rest)) = (&mut primes.kind, &mut row.kind) {
							let (kept, dropped) = (primes.id, row.id);
							first.append(rest);
							self.sink.reassign(mark, dropped, kept);
							let span = self.sink.span(kept).cover(self.sink.span(dropped));
							let kind = std::mem::replace(&mut primes.kind, NodeKind::Row(Vec::new()));
							*primes = self.sink.node_with(kept, kind, span);
						}
						(sub, Some(primes))
					}
				};
				let kind = NodeKind::Scripts { base: inner, sub, sup, open };
				let node = self.sink.node_with(id, kind, Span::new(whole.start, self.here()));
				items.push(node);
				self.sealed = None;
				return;
			}
			let left = inner.is_empty_row();
			let base = Node { id, kind: NodeKind::Scripts { base: inner, sub, sup, open } };
			// After a left script comes another one.
			let base = if left {
				items.push(base);
				None
			} else {
				Some(base)
			};
			self.wrap(items, base, slot, start, depth);
			return;
		}
		self.wrap(items, base, slot, start, depth);
	}

	/// Puts `node` at the end of `items`, after a row left there to be a base has been taken apart: a row must not hold another.
	pub(super) fn put_back(&mut self, items: &mut Vec<Node>, node: Node) {
		if items.last().is_some_and(|last| last.row_items().is_some())
			&& let Some(Node { id, kind: NodeKind::Row(inner) }) = items.pop()
		{
			// Nothing belongs to the row itself: see `grouped_base`.
			let _ = id;
			items.extend(inner);
		}
		items.push(node);
	}

	/// Makes a new `Scripts` node around `base`.
	pub(super) fn wrap(&mut self, items: &mut Vec<Node>, base: Option<Node>, slot: Slot, start: usize, depth: usize) {
		let base = self.checked_base(items, base, start, depth);
		let id = self.sink.fresh();
		let start = self.sink.span(base.id).start;
		let (row, unclosed) = self.level_and_item(id, slot, depth);
		let (row, open) = (Some(Box::new(row)), unclosed.map(|_| slot));
		let (sub, sup) = if slot == Slot::Subscript { (row, None) } else { (None, row) };
		let kind = NodeKind::Scripts { base: Box::new(base), sub, sup, open };
		items.push(self.sink.node_with(id, kind, Span::new(start, self.here())));
		self.sealed = None;
	}

	/// `base`, or an empty row if there is none or it is too tall to carry scripts here, in which case it goes back where it was.
	pub(super) fn checked_base(&mut self, items: &mut Vec<Node>, base: Option<Node>, at: usize, depth: usize) -> Node {
		match base {
			Some(base) if self.sink.can_wrap(&base, depth) => base,
			Some(base) => {
				let span = self.sink.span(base.id);
				let message = "this is nested too deeply to carry another script; what follows was given no base";
				self.sink.diag(DiagnosticCode::NestingTooDeep, span, message);
				match base.kind {
					NodeKind::Row(inner) => items.extend(inner),
					_ => items.push(base),
				}
				self.sink.empty_row(at)
			}
			None => self.sink.empty_row(at),
		}
	}

	/// Reads a prime (GTM 11), which is the beginning of a superscript in the tree.
	pub(super) fn prime(&mut self, items: &mut Vec<Node>, after_space: bool, depth: usize) {
		if !after_space && self.open.last() == Some(&Open::Script) && leading_primes(items) == items.len() {
			// The primes that begin a superscript, inside its grouping indicators. They mark what the superscript is on.
			self.begin_symbol();
			items.push(self.operator(1, sym::PRIME, "prime"));
			return;
		}
		let start = self.here();
		let base = self.base(items, after_space);
		let sealed = base.as_ref().is_some_and(|b| self.sealed == Some(b.id));
		if let Some(base) = base.as_ref().filter(|base| self.placed.is_some_and(|(id, _)| id == base.id)) {
			self.check_grouped(base, None, self.span(self.pos, self.pos + 1));
		}
		let between = self.between_letters();
		let grade1 = self.begin_symbol() || !between;
		let prime = self.operator(1, sym::PRIME, "prime");
		let span = self.sink.span(prime.id);
		self.needs_grade1(grade1, span, "a prime", "gg");
		self.letter_end = None;
		let Some(base) = base else {
			let message = "a prime with nothing before it to mark";
			self.sink.diag_full(Diagnostic::new(DiagnosticCode::UnexpectedToken, span, message).with_node(prime.id));
			items.push(prime);
			return;
		};
		let joins = !sealed
			&& match &base.kind {
				NodeKind::Scripts { sup: None, .. } => true,
				NodeKind::Scripts { sup: Some(sup), .. } => self.only_primes(sup),
				_ => false,
			};
		if joins && let Node { id, kind: NodeKind::Scripts { base, sub, sup, open } } = base {
			let whole = self.sink.span(id);
			let row = match sup {
				Some(sup) => match *sup {
					row @ Node { kind: NodeKind::Row(_), .. } => self.sink.extend_row(row, vec![prime], span.end),
					other => {
						let at = self.sink.span(other.id).cover(span);
						let id = self.sink.fresh();
						self.sink.node_with(id, NodeKind::Row(vec![other, prime]), at)
					}
				},
				None => self.sink.node(NodeKind::Row(vec![prime]), span),
			};
			if let Some(items) = row.row_items() {
				self.primes = Some((row.id, items.len()));
			}
			let kind = NodeKind::Scripts { base, sub, sup: Some(Box::new(row)), open };
			items.push(self.sink.node_with(id, kind, Span::new(whole.start, self.here())));
		} else {
			// The superscript the prime makes is one more level, as any is.
			if depth >= self.sink.max_depth() || !self.sink.can_wrap(&base, depth) {
				let message = "this is nested too deeply for the prime to be attached to it";
				self.sink.diag(DiagnosticCode::NestingTooDeep, span, message);
				match base.kind {
					NodeKind::Row(inner) => items.extend(inner),
					_ => items.push(base),
				}
				items.push(prime);
			} else {
				let begin = self.sink.span(base.id).start.min(start);
				let row = self.sink.node(NodeKind::Row(vec![prime]), span);
				let kind = NodeKind::Scripts { base: Box::new(base), sub: None, sup: Some(Box::new(row)), open: None };
				items.push(self.sink.node(kind, Span::new(begin, self.here())));
			}
		}
		self.sealed = None;
	}

	/// Reads a degree sign (RUEB 3.11). In the tree it is a ring in a superscript on what comes before it, or on nothing, as in `°C`.
	pub(super) fn degree(&mut self, items: &mut Vec<Node>, after_space: bool, depth: usize) {
		let start = self.here();
		let base = self.base(items, after_space);
		let sealed = base.as_ref().is_some_and(|b| self.sealed == Some(b.id));
		self.sealed = None;
		self.begin_symbol();
		self.letter_end = None;
		let sign = &ueb::DEGREE;
		let ring = self.operator(sign.braille.len(), sign.print, sign.name);
		let span = self.sink.span(ring.id);
		let row = self.sink.node(NodeKind::Row(vec![ring]), span);
		let base = match base {
			Some(Node { id, kind: NodeKind::Scripts { base, sub, sup: None, open: None } }) if !sealed => {
				let whole = self.sink.span(id);
				let kind = NodeKind::Scripts { base, sub, sup: Some(Box::new(row)), open: None };
				items.push(self.sink.node_with(id, kind, Span::new(whole.start, self.here())));
				return;
			}
			Some(base) if depth >= self.sink.max_depth() || !self.sink.can_wrap(&base, depth) => {
				let message = "this is nested too deeply for the degree sign to be attached to it";
				self.sink.diag(DiagnosticCode::NestingTooDeep, span, message);
				match base.kind {
					NodeKind::Row(inner) => items.extend(inner),
					_ => items.push(base),
				}
				self.sink.empty_row(start)
			}
			Some(base) => base,
			None => self.sink.empty_row(start),
		};
		let begin = self.sink.span(base.id).start.min(start);
		let kind = NodeKind::Scripts { base: Box::new(base), sub: None, sup: Some(Box::new(row)), open: None };
		items.push(self.sink.node(kind, Span::new(begin, self.here())));
	}
}
