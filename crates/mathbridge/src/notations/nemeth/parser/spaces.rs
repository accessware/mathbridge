//! Spaces, and what each kind does to the level in effect.

use super::{
	Context, Diagnostic, DiagnosticCode, FrameKind, Node, NodeKind, OPERATION_SIGNS, Parser, Part, Span, Step, Why,
	closes_quotation, ends_in_text, nem, spatial, sym, takes_space,
};
use crate::diag::quote;

impl<'a> Parser<'a> {
	/// True after a word and a mark of punctuation.
	fn after_marked_word(&self) -> bool {
		let items = self.stack.last().map_or(&[][..], |top| &top.items);
		matches!(items, [.., word, _] if ends_in_text(word))
	}

	pub(super) fn space(&mut self, i: usize) -> usize {
		let mut j = i;
		while self.is_blank(j) {
			j += 1;
		}
		let span = self.span(i, j);
		let owner = self.top().id;

		if j >= self.cells.len() || self.context == Context::Start {
			// Spaces around the whole expression mean nothing.
			self.sink.seg(span, owner, Part::Extra, "space");
			if self.context == Context::Comparison {
				self.context = Context::ComparisonSpace;
			}
			return j;
		}
		if matches!(self.context, Context::Comparison | Context::Joined) {
			// Rule 14.8.7: the space after a comparison sign leaves the level as it is.
			self.sink.seg(span, owner, Part::Extra, "space");
			self.context = Context::ComparisonSpace;
			return j;
		}
		if self.context == Context::Comma {
			// Rule 8.6.2: the space after a comma. The comma has already ended the effect of any level indicator (Rule 14.8.2).
			let comma = self.top().items.last().map_or(owner, |comma| comma.id);
			self.sink.seg(span, comma, Part::Extra, "space");
			let after_word = self.after_marked_word();
			if let Some(spaces) = self.spaces.as_mut().filter(|_| after_word) {
				spaces.by_word.push(i);
			}
			self.context = Context::CommaSpace;
			return j;
		}
		// Rule 14.8.7: a space followed by a comparison sign returns to the baseline. A sign that is itself in a script has its level restated between the space and the sign.
		let mut k = j;
		let mut target = Vec::new();
		while self.comparison_sign(k).is_none()
			&& let Some(step) = self.level_step(k)
		{
			target.push(step);
			k += 1;
		}
		let modified = self.modified_comparison_at(k);
		let restated = k > j && (modified || self.comparison_at(k, Context::PunctuationSpace).is_some());
		if self.context.after_mark() && !restated {
			// Rule 8.5 has it as in print. Rule 14.8.3: it returns to the baseline, if the mark was not there already, but not if it is the space before an ellipsis (Rule 14.8.6).
			let mark = self.top().items.last().map_or(owner, |mark| mark.id);
			self.sink.seg(span, mark, Part::Extra, "space");
			// In a matrix a dash is an entry, and what looks like a word with a comma is a letter with a subscript.
			let after_word = self.after_marked_word();
			let dash = self.context == Context::Dash;
			if let Some(spaces) = self.spaces.as_mut().filter(|_| dash || after_word) {
				if dash { &mut spaces.loose } else { &mut spaces.by_word }.push(i);
			}
			if !self.at_baseline() && !self.ellipsis_at(self.after_level_indicators(j)) {
				self.set_level(&[], Span::empty(span.end), Why::Space, false);
			}
			// What comes after the space after a quotation is not joined to it, as a word would not be.
			if self.top().items.last().is_some_and(closes_quotation) {
				self.gap = Some((j, true));
			}
			self.context = Context::PunctuationSpace;
			return j;
		}
		self.sink.seg(span, owner, Part::Extra, "space");

		// After a function name its argument is due, and after an ellipsis an operand may come, so dots 4-6, 1-3 there may be kappa.
		let owed_fits = self.owed.last().is_some_and(|owed| self.function_space_fits(owed));
		let sign = self.comparison_at(k, Context::Space);
		let mut kappa = false;
		if let Some(sign) = sign
			&& sign.print == sym::EQUALS
			&& (owed_fits || self.context == Context::Ellipsis)
		{
			let end = k + sign.braille.len();
			let (mut equals, certain) = self.equals_or_kappa(end);
			// Nothing has to follow a shape but an angle sign, and something has to be on the left of an equals sign.
			let shape = owed_fits && self.owed.last().is_some_and(|o| sym::is_shape(o.name) && o.name != sym::ANGLE);
			equals |= shape && !certain;
			kappa = !equals;
			if !certain {
				let (read, other) = ("the Greek letter kappa", "an equals sign");
				let (read, other) = if equals { (other, read) } else { (read, other) };
				self.sink.diag_full(
					Diagnostic::new(DiagnosticCode::AmbiguousSymbol, self.span(k, end), format!("read as {read}"))
						.with_alternatives(&[other]),
				);
			}
		}
		if modified || (sign.is_some() && !kappa) {
			if k > j {
				self.stated = Some(k);
			}
			// "Such that" shows that the bars still open were single ones.
			let such_that = sign.is_some_and(|s| s.print == sym::SUCH_THAT);
			while such_that && self.top().may_be_single_bar() {
				self.pop_open(span.start);
			}
			self.set_level(&target, self.span(j, k), Why::BeforeComparison, false);
			while such_that && self.top().may_be_single_bar() {
				self.pop_open(span.start);
			}
			self.context = Context::Space;
			return k;
		}

		// Rule 14.8.6: the spaces before and after an ellipsis preserve the level in effect. A level indicator may follow the first to give the ellipsis a level of its own. Next to an ellipsis in the scripts of a function name, the space may be the ellipsis's, which keeps the level, or the function name's (Rule 18.4.1), which ends the scripts. The name needs its space, so it is read that way, and reported.
		let by_ellipsis = self.context == Context::Ellipsis || self.ellipsis_at(self.after_level_indicators(j));
		// A shape with none has no space of its own before one.
		let bare_shape = self.owed.last().is_some_and(|o| sym::is_shape(o.name) && o.depth == self.stack.len());
		let in_scripts = owed_fits && !bare_shape && !self.top().is_bar_group();
		if by_ellipsis && in_scripts {
			self.sink.diag_full(
				Diagnostic::new(
					DiagnosticCode::AmbiguousSymbol,
					span,
					"read as the space after a function name and its superscript or subscript",
				)
				.with_alternatives(&[
					"a space next to the ellipsis, inside the superscript or subscript (Nemeth Rule 14.8.6)",
				]),
			);
		} else if by_ellipsis {
			// A sign that the ellipsis is between has the space in any case. Two entries of a matrix may be one on each side of it too.
			let sign = |cell: usize| self.sign_at(cell, OPERATION_SIGNS).is_some() || self.at(cell, ",");
			let signed = match self.context {
				Context::Ellipsis => sign(j),
				_ => matches!(self.top().items.last(), Some(Node { kind: NodeKind::Operator(_), .. })),
			};
			if let Some(spaces) = &mut self.spaces {
				if signed { &mut spaces.doubtful } else { &mut spaces.loose }.push(i);
			}
			// A unit may come after a blank, as it may after a numeral.
			if matches!(self.top().items.last(), Some(Node { kind: NodeKind::Operator(op), .. }) if op == sym::BLANK) {
				self.gap = Some((j, false));
			}
			self.context = if kappa { Context::KappaSpace } else { Context::Space };
			return j;
		}

		// Rule 18.4.1: the space after a function name, or after what the name carries. Rule 14.8.4: it leaves the level of the name in effect, and brings that level back after a superscript or subscript of the name.
		if let Some(&owed) = self.owed.last()
			&& self.function_space_fits(&owed)
			&& !self.phrase_goes_on(&owed, &target, k)
		{
			while self.stack.len() > owed.depth {
				self.pop_open(span.start);
			}
			self.owed.pop();
			// If the name is in a script of another function name, the space may as well be the one after that script (Rule 14.8.4), back at the other name's level.
			let in_script_of_function = matches!(
				&self.stack[owed.depth - 1].kind,
				FrameKind::Script { base, .. } if takes_space(base)
			);
			if in_script_of_function {
				self.sink.diag_full(
					Diagnostic::new(
						DiagnosticCode::AmbiguousSymbol,
						span,
						format!("read as the space after {}, inside the superscript or subscript", quote(owed.name)),
					)
					.with_alternatives(&[
						"the space after the superscript or subscript, back at the level of the function name it belongs to",
					]),
				);
			}
			if sym::is_shape(owed.name) && owed.name != sym::ANGLE && !sym::is_circled(owed.name) && self.unit_at(j) {
				self.gap = Some((j, false));
			}
			self.context = Context::FunctionSpace;
			return j;
		}

		// Rule 25.9: a space that lines up the signs of a system of equations.
		let after_sign = i.checked_sub(1).is_some_and(|i| ["+", "-", "*"].iter().any(|sign| self.at(i, sign)));
		if self.statement && after_sign && self.at_baseline() && self.cell(j) != Some(nem::NUMERIC) {
			self.context = Context::Other;
			return j;
		}

		// Rule 14.8.3: any other space also returns to the baseline, and there is a word on one side of it. In a superscript or subscript the level is stated again before each part of a phrase (Example 14-107).
		let after_word = self.after_word();
		let by_word = after_word || self.word_at(k).is_some() || self.quotation_or_dash_at(j);
		let enclosed = self.is_enclosed();
		if let Some(spaces) = self.spaces.as_mut().filter(|_| !enclosed) {
			if by_word { &mut spaces.by_word } else { &mut spaces.loose }.push(i);
		}
		let level: Vec<Step> = self.level().collect();
		let same_level = !level.is_empty() && target == level;
		if same_level {
			let in_script = self.top().items.last().is_some_and(ends_in_text);
			self.gap = Some((k, in_script));
			if in_script || self.word_at(k).is_some() {
				self.sink.seg(self.span(j, k), owner, Part::Extra, "level indicator");
				if target == [Step::Sub] && self.could_begin_letter(k) {
					self.sink.diag_full(
						Diagnostic::new(
							DiagnosticCode::AmbiguousSymbol,
							self.span(j, k),
							"read as the subscript indicator",
						)
						.with_alternatives(&["the English-letter indicator of a letter on the baseline"]),
					);
				}
				if self.at(k - 1, nem::PROPORTION) && self.is_blank(k + 1) {
					self.sink.diag_full(
						Diagnostic::new(
							DiagnosticCode::AmbiguousSymbol,
							self.span(k - 1, k + 1),
							"read as the subscript indicator and a numeral",
						)
						.with_alternatives(&["a proportion sign"]),
					);
				}
				self.context = Context::Space;
				return k;
			}
		}
		// The space ends the scripts of what is before it too, as in `x;y;^2 ;day`.
		if !target.is_empty() && level.len() > target.len() && level.starts_with(&target) && self.word_at(k).is_some() {
			self.sink.seg(self.span(j, k), owner, Part::Extra, "level indicator");
			self.set_level(&target, Span::empty(span.start), Why::Space, false);
			self.context = Context::Space;
			self.gap = Some((k, after_word));
			return k;
		}
		self.set_level(&[], Span::empty(span.end), Why::Space, false);
		self.context = Context::Space;
		self.gap = Some((j, after_word));
		// Rule 17.10.2: a shape that stands for a sign of comparison or a word is spaced as that would be.
		let omission = self.shape_at(j).is_some_and(|sign| sign.print != sym::ANGLE && !sym::is_circled(sign.print));
		// A line break where no space belongs is where a long expression was run over onto the next line.
		let run_over = self.text[span.start..span.end].contains('\n');
		if self.outer == 0 && self.stack.len() == 2 && !self.top().is_bar_group() {
			// The last segment is that of the space.
			let (items, segment) = (self.top().items.len(), self.sink.mark() - 1);
			self.top().gaps.push(spatial::Gap { items, segment });
		}
		if !after_word && !omission && !run_over && !self.quotation_or_dash_at(j) && self.word_at(j).is_none() {
			self.sink.diag(
				DiagnosticCode::SignificantSpace,
				span,
				"only the spaces around comparison signs and words, after punctuation, and after function names are \
				 understood; this one was passed over",
			);
		}
		j
	}
}
