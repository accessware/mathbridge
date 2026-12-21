//! Signs of comparison (Rule 21), and the cells they share with other things.
//!
//! A sign of comparison is spaced (Rule 21.13), so its cells are one only where the spaces show it; elsewhere the same cells may be a letter or the start of a numeral.

use super::{
	COMPARISON_SIGNS, Context, Diagnostic, DiagnosticCode, GROUPING_SIGNS, NodeKind, OperatorClass, Parser, Part, Sign,
	closes_quotation, ends_operand, nem, operator_class, such_that_is_due, sym,
};
use crate::letters;

impl<'a> Parser<'a> {
	/// The comparison sign spelled by the cells at `i`, if nothing but where it stands could make them something else.
	pub(super) fn comparison_sign(&self, i: usize) -> Option<&'static Sign> {
		let uncontracted = &nem::UNCONTRACTED_RIGHT_ARROW;
		let negated = &nem::UNCONTRACTED_NOT_RIGHT_ARROW;
		let sign = match self.sign_at(i, COMPARISON_SIGNS) {
			None if self.at(i, uncontracted.braille) => uncontracted,
			None if self.at(i, negated.braille) => negated,
			sign => sign?,
		};
		let end = i + sign.braille.len();
		let is_one = match sign.print {
			// A tilde that means "not" has no space after it.
			sym::TILDE => {
				self.is_blank(end)
					|| (self.cell(end) == Some(nem::DOT5) && self.comparison_sign(end + 1).is_some())
					|| (self.context == Context::Modifies && self.modifier_indicator_at(end))
			}
			print if sym::is_arrow(print) => self.arrow_ends_at(end),
			// This is also "not" and the Greek letter kappa.
			sym::CONGRUENT => self.sign_ends_at(end),
			// These are also an indicator and a digit.
			sym::RATIO => self.sign_ends_at(end),
			sym::PROPORTION => self.sign_ends_at(end) && !self.restates_subscript(i, end),
			// This is also the euro sign (Rule 23.13), which is unspaced from what it applies to. The membership sign relates something to what comes after a space.
			sym::ELEMENT => {
				(end >= self.cells.len() || self.is_blank(end))
					&& self.stack.last().is_some_and(|top| ends_operand(&top.items))
			}
			_ => true,
		};
		is_one.then_some(sign)
	}

	/// True if the proportion sign from `i` to `end` is the subscript indicator and a 2, as in `x;day ;2`. Rule 14.8.3: the level is stated again after a space between the parts of a phrase.
	fn restates_subscript(&self, i: usize, end: usize) -> bool {
		let is_letter = |k: usize| self.cell(k).and_then(letters::cell_letter).is_some();
		let before = |k: usize, holds: &dyn Fn(usize) -> bool| (0..k).rev().take_while(|&k| holds(k)).count();
		let indicator = |k: usize| self.level_step(k).is_some();
		// The other indicators of a deeper level come first, as in `;;2`.
		let first = i - before(i, &indicator);
		let level: Vec<_> = (first..=i).filter_map(|k| self.level_step(k)).collect();
		let Some(space) = first.checked_sub(1).filter(|&k| self.is_blank(k)) else { return false };
		// The word before it can end in a period.
		let period = space > 0 && self.cell(space - 1) == Some(nem::LITERARY_PERIOD);
		let word_end = space - usize::from(period);
		let letters = before(word_end, &is_letter);
		let word = word_end - letters;
		let stated =
			|| (word - before(word, &indicator)..word).filter_map(|k| self.level_step(k)).eq(level.iter().copied());
		if letters < 2 || !(self.level().eq(level.iter().copied()) || stated()) {
			return false;
		}
		// A proportion sign has a space after it (Rule 21.13), then what it relates, and is between two ratios.
		if end >= self.cells.len() || !self.is_blank(end) {
			return true;
		}
		let next = end + 1;
		if self.comparison_sign(next).is_some() {
			return true;
		}
		let capitals = (next..self.cells.len()).take(2).take_while(|&k| self.ascii(k) == Some(',')).count();
		let next_word = next + capitals;
		!self.seen_ratio && (indicator(next) || (is_letter(next_word) && is_letter(next_word + 1)))
	}

	/// True if the arrow that this crate knows and that ends before `i` is all of what is there. A longer shaft, another arrowhead, or another arrow printed above or below it would follow directly.
	fn arrow_ends_at(&self, i: usize) -> bool {
		let has_head = self.ascii(i.wrapping_sub(1)) == Some('O');
		if has_head {
			return self.ascii(i) != Some('$');
		}
		self.sign_ends_at(i)
			|| self.level_step(i).is_some()
			|| matches!(self.ascii(i), Some('/' | '#' | ']'))
			|| (self.cell(i) == Some(nem::DOT6) && (i + 1 >= self.cells.len() || self.is_blank(i + 1)))
	}

	/// The comparison sign at `i`, if the cells there are one in `context`.
	pub(super) fn comparison_at(&self, i: usize, context: Context) -> Option<&'static Sign> {
		if !context.admits_comparison() {
			return None;
		}
		// With nothing after it yet, a tilde after a space is a sign of comparison if there is something for it to relate.
		let tilde = || {
			let sign = self.sign_at(i, COMPARISON_SIGNS).filter(|sign| sign.print == sym::TILDE)?;
			let end = i + sign.braille.len();
			let ends = end >= self.cells.len() || self.close_sign_at(end);
			let relates = self.stack.last().is_some_and(|top| ends_operand(&top.items));
			(context == Context::Space && ends && relates).then_some(sign)
		};
		let Some(sign) = self.comparison_sign(i).or_else(tilde) else { return self.such_that_at(i, context) };
		let end = i + sign.braille.len();
		let modified = matches!(self.cell(end), Some(nem::OVER | nem::UNDER));
		if self.cell(i) == Some(nem::DOT5) && (modified || !self.sign_ends_at(end)) && self.announces(i) {
			// This dot 5 is the multipurpose indicator, unless the one before it is, and this is the sign that is modified.
			let sign_modified = context == Context::Modifies && modified && self.sign_is_modified(end);
			if !sign_modified {
				return None;
			}
		}
		if context == Context::Modifies && modified && matches!(sign.print, sym::EQUALS | sym::GREATER) {
			return self.sign_is_modified(end).then_some(sign);
		}
		if matches!(sign.print, sym::RATIO | sym::PROPORTION) && context.begins_item_alone() {
			return None;
		}
		if sign.print == sym::EQUALS {
			// Dots 4-6, 1-3 is also the Greek letter kappa.
			let quoted = || self.stack.last().and_then(|top| top.items.last()).is_some_and(closes_quotation);
			let kappa = match context {
				// A quotation that has closed is an operand, and the sign is an equals sign before anything is typed after it.
				Context::PunctuationSpace if quoted() => false,
				// An operand is due after a comparison sign and its space; two comparison signs in a row are joined by a dot 5 instead (Rule 24.1.f).
				Context::ComparisonSpace => true,
				// With nothing before it, it is an equals sign only if it is spaced like one and an operand follows. An item after a comma is in the same position.
				Context::Start
				| Context::Open
				| Context::Modifies
				| Context::CommaSpace
				| Context::Dash
				| Context::PunctuationSpace => !self.stands_as_comparison(end),
				// `"="` (Example 8-19).
				Context::OpenQuote => !self.stands_as_comparison(end) && self.punctuation_at(end).is_none(),
				// Elsewhere it is read as an equals sign.
				Context::Space
				| Context::Comparison
				| Context::Joined
				| Context::BetweenBars
				| Context::LeadingMinus
				| Context::Comma
				| Context::CommaMinus
				| Context::FunctionSpace
				| Context::KappaSpace
				| Context::Ellipsis
				| Context::Punctuation
				| Context::Numeric
				| Context::Unknown
				| Context::Other => false,
			};
			if kappa {
				return None;
			}
		}
		if sign.print == sym::GREATER || sign.print == sym::GREATER_EQUAL {
			// Dots 4-6, 2 also begins a numeral such as `.15`.
			if !self.sign_ends_at(end) {
				return None;
			}
			// A numeral after a left grouping sign has no numeric indicator (Rule 3.3), nor does one that begins an item of an enclosed list (Rule 3.5.2), so there the same cells are also the numeral `.1`. As with kappa, they are a comparison sign only if they are spaced like one and an operand follows.
			let bare_numeral = matches!(context, Context::Open | Context::Modifies)
				|| (context.begins_item() && self.begins_group_item());
			if sign.print == sym::GREATER && bare_numeral && !self.stands_as_comparison(end) {
				return None;
			}
		}
		Some(sign)
	}

	/// The vertical bar at `i`, if it is the one that means "such that" (Rule 21.7). Only the spaces show that (Rule 21.13): the other bars have no space after them if they are left ones, and none before them if they are right ones or stand for an operation.
	fn such_that_at(&self, i: usize, context: Context) -> Option<&'static Sign> {
		let top = self.stack.last()?;
		if !self.at(i, nem::BAR.braille) {
			return None;
		}
		if top.is_bar_group() {
			// A right bar has no space before it, unless a function name or an ellipsis needs one there. With a space on each side this is "such that", and the bar before it was a single one.
			let spaced = context == Context::Space && (self.is_blank(i + 1) || i + 1 >= self.cells.len());
			return (spaced && top.may_be_single_bar() && such_that_is_due(&top.items)).then_some(&nem::SUCH_THAT);
		}
		let begins = matches!(context, Context::Start | Context::Open);
		if self.is_blank(i + 1) || (!begins && self.spaced_after_bar(i)) {
			return Some(&nem::SUCH_THAT);
		}
		let function = self.owed.last().is_some_and(|owed| self.function_space_fits(owed));
		(i + 1 >= self.cells.len() && context == Context::Space && !function && such_that_is_due(&top.items))
			.then_some(&nem::SUCH_THAT)
	}

	/// True if what comes after the bar at `i` is what comes after a sign of comparison: a space, or something that takes none before it.
	fn spaced_after_bar(&self, i: usize) -> bool {
		self.is_blank(i + 1)
			|| self.sign_at(i + 1, GROUPING_SIGNS).is_some_and(|s| operator_class(s.print) == OperatorClass::Close)
			|| (self.cell(i + 1) == Some(nem::DOT6) && (i + 2 >= self.cells.len() || self.is_blank(i + 2)))
			|| (self.cell(i + 1) == Some(nem::DOT5) && self.comparison_sign(i + 2).is_some())
	}

	/// True if a comparison sign that ends before `end` and has nothing before it is nevertheless written like one: a space and then an operand follow it, or a dot 5 joins it to another comparison sign.
	fn stands_as_comparison(&self, end: usize) -> bool {
		let mut after = end;
		while self.is_blank(after) {
			after += 1;
		}
		// An ellipsis has a space before it whatever comes before that (Rule 8.8.1), so it shows nothing.
		let operand_follows = after > end
			&& after < self.cells.len()
			&& self.restated_comparison(after).is_none()
			&& !self.ellipsis_at(self.after_level_indicators(after));
		operand_follows || self.joins_comparison(end)
	}

	/// True if a dot 5 at `i` joins the comparison sign before it to another (Rule 24.1.f). The last sign so joined has its space and an operand after it, or it would be a letter or a numeral on the baseline, and the dot 5 the baseline indicator.
	fn joins_comparison(&self, mut i: usize) -> bool {
		let mut joined = false;
		while self.cell(i) == Some(nem::DOT5)
			&& let Some(sign) = self.comparison_sign(i + 1)
		{
			joined = true;
			i += 1 + sign.braille.len();
		}
		let mut after = i;
		while self.is_blank(after) {
			after += 1;
		}
		joined && after > i && after < self.cells.len() && !self.ellipsis_at(self.after_level_indicators(after))
	}

	/// The comparison sign at `i`, or after the level indicators there: the level of a comparison sign in a script is restated between the space and the sign (Rule 14.8.7). Some of the signs begin with dot 5 themselves.
	pub(super) fn restated_comparison(&self, mut i: usize) -> Option<(usize, &'static Sign)> {
		loop {
			if let Some(sign) = self.comparison_sign(i) {
				return Some((i, sign));
			}
			if self.at(i, nem::BAR.braille) && self.spaced_after_bar(i) {
				return Some((i, &nem::SUCH_THAT));
			}
			if self.level_step(i).is_none() && self.cell(i) != Some(nem::DOT5) {
				return None;
			}
			i += 1;
		}
	}

	/// Whether dots 4-6, 1-3 ending before `end`, where either could come, is an equals sign rather than kappa, and whether that is certain. An equals sign has a space and an operand after it. If the same cells come after the space, one of the two is the sign, and what comes after them decides.
	pub(super) fn equals_or_kappa(&self, mut end: usize) -> (bool, bool) {
		let mut equals = true;
		loop {
			if self.joins_comparison(end) {
				return (equals, true);
			}
			let mut after = end;
			while self.is_blank(after) {
				after += 1;
			}
			if after == end || after >= self.cells.len() {
				// With something joined to it, it is a letter.
				return (!equals, !self.sign_ends_at(end));
			}
			match self.restated_comparison(after) {
				// The space before an ellipsis is its own: see `stands_as_comparison`.
				None => return (equals, !self.ellipsis_at(self.after_level_indicators(after))),
				Some((at, next)) if next.print == sym::EQUALS => {
					equals = !equals;
					end = at + next.braille.len();
				}
				Some(_) => return (!equals, true),
			}
		}
	}

	pub(super) fn comparison(&mut self, i: usize, sign: &'static Sign) -> usize {
		let j = i + sign.braille.len();
		let span = self.span(i, j);
		let node = self.sink.node(NodeKind::Operator(sign.print.to_string()), span);
		self.sink.seg(span, node.id, Part::Atom, sign.name);
		if sign.print == sym::EQUALS && self.context == Context::OpenQuote && self.punctuation_at(j).is_some() {
			// Example 8-19 has the equals sign so, with nothing to show it.
			self.sink.diag_full(
				Diagnostic::new(DiagnosticCode::AmbiguousSymbol, span, "read as an equals sign")
					.with_node(node.id)
					.with_alternatives(&["the Greek letter kappa"]),
			);
		}
		if sign.print == sym::EQUALS && !self.sign_ends_at(j) {
			self.sink.diag_full(
				Diagnostic::new(
					DiagnosticCode::AmbiguousSymbol,
					span,
					"read as an equals sign, although no space follows it (Nemeth Rule 21.13)",
				)
				.with_node(node.id)
				.with_alternatives(&["the Greek letter kappa"]),
			);
		}
		self.push_item(node);
		self.seen_ratio |= sign.print == sym::RATIO;
		// Rule 3.5.1.f: a sign of comparison anywhere inside grouping signs means they do not enclose a list.
		for frame in &mut self.stack {
			frame.rules_out_list = true;
		}
		self.context = Context::Comparison;
		j
	}
}
