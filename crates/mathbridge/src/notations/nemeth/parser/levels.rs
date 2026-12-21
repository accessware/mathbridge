//! Superscripts and subscripts, primes, and the level indicators that move between levels (Rule 14).

use super::{
	COMPARISON_SIGNS, Context, Diagnostic, DiagnosticCode, Frame, FrameKind, Node, NodeKind, OPERATION_SIGNS,
	OperatorClass, Parser, Part, Slot, Span, Step, Why, is_bar_group, is_left_script, is_primes, letters, nem,
	operator_class, sym,
};

impl<'a> Parser<'a> {
	/// Primes on the item before them (Rule 23.16). In the tree they begin its superscript, which a superscript indicator may then continue (Rule 14.12.2).
	pub(super) fn primes(&mut self, i: usize, j: usize) -> usize {
		let depth = self.stack.len() - 1;
		let fits =
			self.stack.last().and_then(|frame| frame.items.last()).is_some_and(|base| self.sink.can_wrap(base, depth));
		let base = if fits { self.top().items.pop() } else { None };
		let mut primes = Vec::new();
		for k in i..j {
			let span = self.span(k, k + 1);
			let node = self.sink.node(NodeKind::Operator(sym::PRIME.to_string()), span);
			self.sink.seg(span, node.id, Part::Atom, "prime");
			primes.push(node);
		}
		let Some(base) = base else {
			self.sink.diag(DiagnosticCode::NestingTooDeep, self.span(i, j), "these primes are nested too deeply");
			self.top().items.extend(primes);
			self.context = Context::Other;
			return j;
		};
		let row = self.sink.node(NodeKind::Row(primes), self.span(i, j));
		let whole = Span::new(self.sink.span(base.id).start, self.span(i, j).end);
		let letter = matches!(&base.kind, NodeKind::Identifier(_));
		// Primes after a script, back on the baseline, mark the whole scripted expression: primes on its base come before its scripts (Rule 14.12.2, Example 14-129).
		let kind = NodeKind::Scripts { base: Box::new(base), sub: None, sup: Some(Box::new(row)), open: None };
		let scripts = self.sink.node(kind, whole);
		self.push_item(scripts);
		let frame = self.top();
		// Rule 14.6: a letter modified by primes still takes a numeric subscript without an indicator (Example 14-39).
		frame.after_letter = letter;
		frame.after_numeric_subscript = true;
		self.context = Context::Other;
		j
	}

	pub(super) fn level_or_letter_indicator(&mut self, i: usize, after_numeric_subscript: bool) -> usize {
		// Rule 6.3: the English-letter indicator. It comes before the capitalization indicator.
		let letter_position = matches!(
			self.context,
			Context::Start
				| Context::Space
				| Context::ComparisonSpace
				| Context::Open
				| Context::CommaSpace
				| Context::PunctuationSpace
				| Context::FunctionSpace
				| Context::OpenQuote
				| Context::Dash
		);
		if self.cell(i) == Some(nem::SUBSCRIPT) && letter_position {
			let letter = if self.cell(i + 1) == Some(nem::DOT6) { i + 2 } else { i + 1 };
			// A single letter is followed by a space or by punctuation, or has scripts of its own, as a unit does (`;m^2`) or a chemical element (`;,h;2`). This cell is a subscript indicator with nothing before it, a left subscript (Rule 14.5), only if the level comes back to the baseline for a base after it: a subscript straight after the letter never does.
			let single = match self.cell(letter + 1) {
				Some(nem::DOT5) => false,
				Some(nem::SUPERSCRIPT | nem::SUBSCRIPT) => !self.base_follows(letter + 1),
				_ => true,
			};
			if single && self.cell(letter).and_then(letters::cell_letter).is_some() {
				let owner = self.top().id;
				self.sink.seg(self.span(i, i + 1), owner, Part::Extra, "English-letter indicator");
				if self.context == Context::FunctionSpace {
					self.sink.diag(
						DiagnosticCode::MisplacedIndicator,
						self.span(i, i + 1),
						"the English-letter indicator is not used with a letter that follows a function name \
						 or a shape (Nemeth Rules 6.4.2 and 6.4.3)",
					);
				}
				self.letters_until = self.letters_end(i + 1);
				return i + 1;
			}
		}

		let mut j = i;
		let mut target = Vec::new();
		while let Some(step) = self.level_step(j) {
			target.push(step);
			j += 1;
		}
		let punctuation = self.punctuation_at(j).is_some();
		// Rule 15.7: so it is before the multipurpose indicator.
		let modifies = self.cell(j) == Some(nem::DOT5) && self.announces(j);
		let why = if (punctuation || modifies) && self.level().eq(target.iter().copied()) {
			Why::Space
		} else {
			Why::Indicator { operand_follows: self.operand_follows(j) }
		};
		self.set_level(&target, self.span(i, j), why, after_numeric_subscript);
		self.context = Context::Other;
		self.stated = Some(j);
		j
	}

	/// True if the baseline indicator, followed by an operand, comes before the scripts that begin at `i` end at a space, as it does after left scripts, before their base. Only so far is looked, so that each such cell costs at most that.
	fn base_follows(&self, i: usize) -> bool {
		const FAR: usize = 64;
		let end = self.cells.len().min(i + FAR);
		let mut j = i;
		// After a space that restates a level, before a comparison in the scripts, the space after the comparison leaves the level as it is (Rule 14.8.7).
		let mut restated = false;
		while j < end {
			if self.is_blank(j) {
				let mut k = j + 1;
				while self.level_step(k).is_some() {
					k += 1;
				}
				if k > j + 1 {
					restated = true;
					j = k;
				} else if restated || self.ellipsis_at(j + 1) {
					// Rule 14.8.6: the spaces around an ellipsis keep the level too.
					restated = false;
					j += 1;
				} else {
					return false;
				}
				continue;
			}
			// A comparison may hold dot 5, as `⠌⠐⠅` does.
			if let Some(sign) = self.comparison_sign(j) {
				j += sign.braille.len();
				continue;
			}
			if self.cell(j) == Some(nem::DOT5) && self.operand_follows(j + 1) {
				return true;
			}
			j += 1;
		}
		false
	}

	/// True if the cell at `i` can begin an operand: it is not the end, a space, a sign of operation or comparison, or something that closes or divides a construct.
	fn operand_follows(&self, i: usize) -> bool {
		let Some(c) = self.ascii(i) else { return false };
		if self.is_blank(i)
			|| self.punctuation_at(i).is_some()
			|| self.sign_at(i, OPERATION_SIGNS).is_some()
			|| self.sign_at(i, COMPARISON_SIGNS).is_some()
			|| self.close_sign_at(i)
		{
			return false;
		}
		match c {
			'/' | '#' | ']' | '"' | '^' | ';' | '[' => false,
			// Complex fraction lines and closing indicators, the terminator of a nested radical, and a comma before its space.
			',' | '.' | '_' => {
				let mut j = i;
				while matches!(self.ascii(j), Some(',' | '.' | '_')) {
					j += 1;
				}
				let comma = c == ',' && j == i + 1 && self.is_blank(j);
				!comma && !matches!(self.ascii(j), Some('/' | '#' | ']') | None)
			}
			_ => true,
		}
	}

	pub(super) fn dot_5(&mut self, i: usize) -> usize {
		let span = self.span(i, i + 1);
		let from = self.sink.mark();
		if self.stated == Some(i) && !self.at_baseline() && self.announces(i) {
			// Rule 15.7: straight after a level indicator it does not return to the baseline.
			let owner = self.top().id;
			self.sink.seg(span, owner, Part::Extra, "multipurpose indicator");
			self.mark(i, from, false);
			return i + 1;
		}
		// Rule 24.1.f: two comparison signs printed side by side are joined by the multipurpose indicator.
		if self.context == Context::Comparison && self.comparison_at(i + 1, Context::Joined).is_some() {
			let owner = self.top().id;
			self.sink.seg(span, owner, Part::Extra, "multipurpose indicator");
			self.context = Context::Joined;
			return i + 1;
		}
		// Rule 24.1.i: a right and a left vertical bar are kept apart by the multipurpose indicator. In a script dot 5 is the baseline indicator.
		let between_bars = i > 0 && self.at(i - 1, nem::BAR.braille) && self.at(i + 1, nem::BAR.braille);
		if between_bars && self.at_baseline() {
			let frame = self.top();
			let owner = frame.id;
			let after_pair = frame.items.last().is_some_and(is_bar_group);
			self.sink.seg(span, owner, Part::Extra, "multipurpose indicator");
			if !after_pair {
				self.sink.diag(
					DiagnosticCode::UnsupportedConstruct,
					span,
					"vertical bars of different lengths or weights side by side (Nemeth Rule 24.1.i) are not supported",
				);
			}
			self.context = Context::BetweenBars;
			return i + 1;
		}
		// Otherwise it is the baseline indicator (Rule 14), or, when the baseline is already in effect, the multipurpose indicator (Rule 24), which only keeps its neighbours apart or comes before an expression with something over or under it.
		let baseline = !self.at_baseline();
		let why = Why::Indicator { operand_follows: self.operand_follows(i + 1) };
		self.set_level(&[], span, why, false);
		self.mark(i, from, baseline);
		i + 1
	}

	/// Makes `target` the level in effect. `span` is the indicator that says so, if there is one. `continues_scripts` is true if the item just read can still take a simultaneous script.
	pub(super) fn set_level(&mut self, target: &[Step], span: Span, why: Why, continues_scripts: bool) {
		// Leave everything that is not at, or on the way to, the new level.
		let mut left_script = false;
		let mut left_any = false;
		let leads_to_target = |parser: &Self| {
			let mut steps = target.iter();
			parser.level().all(|step| steps.next() == Some(&step))
		};
		while !leads_to_target(self) {
			let is_script = self.top().is_script();
			if !is_script && !self.top().may_be_single_bar() {
				// The level of a construct is the level of its opening indicator. Leaving that level leaves the construct.
				self.sink.diag(
					DiagnosticCode::MisplacedIndicator,
					span,
					"the level changes to one outside a construct that is still open; the construct was ended here",
				);
			}
			// Rule 14.11.2 writes a script that is displaced to the right of the scripts before it as `a^n";m`. Rule 14.5 writes a left script of what comes next the same way, `p^b";c"x`. Only the print can say which one this is.
			let displaced = matches!(&self.top().kind, FrameKind::Script { base: base @ Node { kind: NodeKind::Scripts { .. }, .. }, .. }
				if !is_left_script(base));
			let left_of_next = displaced && why == (Why::Indicator { operand_follows: true });
			if left_of_next {
				let frame = self.top();
				let (id, start) = (frame.id, frame.content_start);
				self.sink.diag_full(
					Diagnostic::new(
						DiagnosticCode::AmbiguousSymbol,
						Span::new(start.min(span.start), span.start),
						"read as a left superscript or subscript of what follows (Nemeth Rule 14.5.2)",
					)
					.with_node(id)
					.with_alternatives(&[
						"a superscript or subscript placed after the scripts before it (Nemeth Rule 14.11.2)",
					]),
				);
			}
			self.pop_open(span.start);
			if left_of_next {
				self.detach_script(span.start);
			}
			left_script = is_script;
			left_any = true;
		}

		let reached = self.level().count();
		if reached == target.len() {
			let label = match (target.is_empty(), left_any) {
				(true, true) => "baseline indicator",
				(true, false) => "multipurpose indicator",
				(false, _) => "level indicator",
			};
			let owner = self.top().id;
			self.sink.seg(span, owner, Part::Extra, label);
			if !left_any && !target.is_empty() && matches!(why, Why::Indicator { .. }) {
				self.sink.diag(DiagnosticCode::MisplacedIndicator, span, "this level is already in effect");
			}
			return;
		}

		let spans = self.step_spans(span, target.len(), reached);
		for (k, &step) in target[reached..].iter().enumerate() {
			let simultaneous = k == 0 && (left_script || continues_scripts);
			if !self.push_script(step, simultaneous, span) {
				let owner = self.top().id;
				self.sink.seg(Span::new(spans[k].start, span.end), owner, Part::Extra, "level indicator");
				self.sink.diag(
					DiagnosticCode::NestingTooDeep,
					span,
					"scripts are nested too deeply; this indicator was passed over",
				);
				return;
			}
			let (slot, label) = match step {
				Step::Sub => (Slot::Subscript, "subscript indicator"),
				Step::Sup => (Slot::Superscript, "superscript indicator"),
			};
			let owner = self.top().id;
			if !spans[k].is_empty() {
				self.sink.seg(spans[k], owner, Part::Before(slot), label);
			}
		}
	}

	/// The part of the level indicator at `span` that each new level is begun by: for `levels` levels, the first `reached` of which were in effect, a cell each, and those that state what was in effect with the first.
	fn step_spans(&self, span: Span, levels: usize, reached: usize) -> Vec<Span> {
		let begins = self.cells.partition_point(|(_, cell)| cell.start < span.start);
		let ends = self.cells.partition_point(|(_, cell)| cell.end <= span.end);
		let new = levels - reached;
		if ends < begins + levels {
			// It is not a level indicator that spells all of them.
			return (0..new).map(|k| if k + 1 == new { span } else { Span::empty(span.start) }).collect();
		}
		let last = ends - new;
		(0..new)
			.map(|k| {
				let start = if k == 0 { span.start } else { self.cells[last + k].1.start };
				Span::new(start, if k + 1 == new { span.end } else { self.cells[last + k].1.end })
			})
			.collect()
	}

	/// Takes the script that was just finished off the scripts it was put on. It is then a left script of what comes next.
	fn detach_script(&mut self, end: usize) {
		let Some(Node { id, kind: NodeKind::Scripts { base, sub, sup, open } }) = self.top().items.pop() else {
			return;
		};
		let start = self.sink.span(base.id).end;
		self.push_item(*base);
		let base = Box::new(self.sink.empty_row(start));
		let node =
			self.sink.node_with(id, NodeKind::Scripts { base, sub, sup, open }, Span::new(start, end.max(start)));
		self.push_item(node);
	}

	/// Begins a script on the last item of the innermost frame. Returns false, having done nothing, if that would nest too deeply.
	fn push_script(&mut self, step: Step, simultaneous: bool, span: Span) -> bool {
		if !self.can_push() {
			return false;
		}
		let depth = self.stack.len() - 1;
		let last_is_scripts = matches!(self.top().items.last(), Some(Node { kind: NodeKind::Scripts { .. }, .. }));

		// Rule 14.11.1: a subscript and a superscript written one straight after the other belong to the same base.
		if simultaneous && last_is_scripts {
			let free = match self.top().items.last() {
				Some(Node { kind: NodeKind::Scripts { sub, sup, .. }, .. }) => match step {
					Step::Sub => sub.is_none(),
					// A superscript goes on after the primes that begin it.
					Step::Sup => sup.as_deref().is_none_or(is_primes),
				},
				_ => false,
			};
			if free {
				if let Some(Node { id, kind: NodeKind::Scripts { base, sub, sup, .. } }) = self.top().items.pop() {
					// Rule 14.12.2: primes come before the subscript, so a superscript of primes alone may come first.
					if step == Step::Sub && !sup.as_deref().is_some_and(is_primes) {
						self.sink.diag(
							DiagnosticCode::MisplacedIndicator,
							span,
							"when a subscript and a superscript belong to the same base, the subscript is written first \
							 (Nemeth Rule 14.11.1)",
						);
					}
					let start = self.sink.span(id).start;
					let kind = FrameKind::Script { step, base: *base, sub: sub.map(|n| *n), sup: sup.map(|n| *n) };
					self.stack.push(Frame::new(kind, id, start, span.end));
					return true;
				}
			} else {
				let which = if step == Step::Sub { "subscript" } else { "superscript" };
				self.sink.diag(DiagnosticCode::DoubleScript, span, format!("the base already has a {which}"));
			}
		}

		// Rule 14.5: a script keeps its place beside the sign it belongs to. With nothing before it, or only a sign of operation or comparison, it belongs to what follows: it is a left superscript or subscript.
		let after_sign = matches!(
			self.top().items.last(),
			Some(Node { kind: NodeKind::Operator(op), .. })
				// A bar with scripts is "evaluated at".
				if op != sym::BAR
					&& matches!(
						operator_class(op),
						OperatorClass::Sign
							| OperatorClass::Operation
							| OperatorClass::Comparison
							| OperatorClass::Separator
							| OperatorClass::OpenQuote
					)
		);
		let after_left = self.top().items.last().is_some_and(is_left_script);
		let begins = matches!(self.context, Context::Modifies | Context::FunctionSpace) && !simultaneous;
		if after_sign || after_left || begins || self.top().items.is_empty() {
			let base = self.sink.empty_row(span.start);
			let id = self.sink.fresh();
			let kind = FrameKind::Script { step, base, sub: None, sup: None };
			self.stack.push(Frame::new(kind, id, span.start, span.end));
			return true;
		}
		let base = match self.top().items.pop() {
			Some(item) if self.sink.can_wrap(&item, depth) => item,
			Some(item) => {
				self.push_item(item);
				self.sink.diag(
					DiagnosticCode::NestingTooDeep,
					span,
					"scripts are stacked too deeply; this one was read as having no base",
				);
				self.sink.empty_row(span.start)
			}
			None => self.sink.empty_row(span.start),
		};
		let start = self.sink.span(base.id).start;
		let id = self.sink.fresh();
		self.stack.push(Frame::new(FrameKind::Script { step, base, sub: None, sup: None }, id, start, span.end));
		true
	}
}
