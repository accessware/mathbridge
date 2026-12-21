//! Words and abbreviations in Nemeth.
//!
//! A word is written as its letters with no contractions (Rules 4.6.8.b and 10.5), which are the same cells as those letters multiplied together. No indicator tells the two apart. What does is mostly space: Rule 10.6 puts one around an abbreviation, words are spaced as in print, and between the parts of a product there is none. So a space that no sign of comparison, comma, mark of punctuation, function name, or ellipsis accounts for has a word on one side of it.
//!
//! Where nothing around letters shows what they are, as in `(five+seven)` (Example 8-21), they are taken for a word if they spell one (see [`crate::words`]), and the other reading is reported.

use super::{Context, FrameKind, Parser};
use crate::{
	bars::is_function_base,
	braille::Cell,
	diag::{Diagnostic, DiagnosticCode},
	letters,
	map::Part,
	nemeth::symbols::{self as nem, OPERATION_SIGNS, PUNCTUATION},
	symbols::{self as sym, FUNCTION_NAMES},
	text::Span,
	tree::{Node, NodeKind},
	words::{
		Spells, ends_in_text, is_abbreviation, is_name_beside_letters, is_ordinal_ending, is_plainly_a_word, is_text,
		reads_as_word, spells,
	},
};

/// Letters side by side, each with the capitalization indicators it has.
struct Run {
	letters: String,
	/// The cells of each letter.
	cells: Vec<(usize, usize)>,
	end: usize,
	/// Two capitalization indicators apply to all of it (Rule 5.3.2).
	all_capital: bool,
}

/// The longest word that is looked for, in characters. It keeps the work for each letter of `a4b4c4...` from growing with the input.
const LONGEST: usize = 64;

/// Cells that have been found to be a word or an abbreviation.
pub(super) struct Word {
	text: String,
	/// The cells of each character.
	cells: Vec<(usize, usize)>,
	/// Where the word begins, past any English-letter indicator.
	start: usize,
	end: usize,
	/// A literary mark of punctuation comes straight after it.
	marked: bool,
	/// Nothing but what the letters spell shows that it is a word.
	doubt: Option<&'static str>,
}

const LETTERS: &str = "letters written side by side, which are the same braille";
const HYPHEN: &str = "a minus sign, which is the same braille as a hyphen";
const VARIABLE: &str = "a letter that stands for a quantity";

impl Parser<'_> {
	fn run_at(&self, i: usize) -> Option<Run> {
		let letter = |j: usize| self.cell(j).and_then(letters::cell_letter);
		let mut run = Run { letters: String::new(), cells: Vec::new(), end: i, all_capital: false };
		if self.cell(i) == Some(nem::DOT6) && self.cell(i + 1) == Some(nem::DOT6) {
			run.all_capital = true;
			let mut j = i + 2;
			while let Some(c) = letter(j) {
				run.cells.push((if run.cells.is_empty() { i } else { j }, j + 1));
				run.letters.push(c.to_ascii_uppercase());
				j += 1;
			}
			run.end = j;
			return (run.letters.len() >= 2).then_some(run);
		}
		loop {
			let j = run.end;
			let capital = self.cell(j) == Some(nem::DOT6);
			let at = j + usize::from(capital);
			let Some(c) = letter(at) else { break };
			run.letters.push(if capital { c.to_ascii_uppercase() } else { c });
			run.cells.push((j, at + 1));
			run.end = at + 1;
		}
		(!run.letters.is_empty()).then_some(run)
	}

	/// How many literary marks of punctuation are at `i`, if what follows them shows that they are not digits.
	fn literary_marks(&self, i: usize) -> usize {
		let mut j = i;
		// The last of them closes a quotation.
		let mut quoted = false;
		loop {
			let quote = self.closes_quotation_at(j);
			quoted = quote.is_some() || (quoted && self.cell(j) != Some(nem::LITERARY_COMMA));
			j += if let Some(quote) = quote {
				quote.braille.len()
			} else if self.cell(j) == Some(nem::LITERARY_COMMA)
				|| (j < self.cells.len() && self.sign_at(j, PUNCTUATION).is_some())
			{
				1
			} else {
				break;
			};
		}
		let ends = j >= self.cells.len()
			|| self.is_blank(j)
			|| self.closes_at(j)
			|| self.dash_at(j)
			|| matches!(self.ascii(j), Some('/' | '#'))
			|| (quoted
				&& (self.level_step(j).is_some()
					|| self.at(j, "_/")
					|| self.at(j, "&")
					|| self.sign_at(j, OPERATION_SIGNS).is_some()));
		if ends { j - i } else { 0 }
	}

	/// Where the next thing is after a space at `i`, if it is not something that has a space before it whatever comes before that.
	fn after_plain_space(&self, i: usize) -> Option<usize> {
		let mut j = i;
		while self.is_blank(j) {
			j += 1;
		}
		let plain = j > i
			&& j < self.cells.len()
			&& self.restated_comparison(j).is_none()
			&& !self.ellipsis_at(self.after_level_indicators(j));
		plain.then_some(j)
	}

	/// The cell after a superscript or subscript that begins at `i`, if it is a numeral or a letter.
	fn after_simple_script(&self, i: usize) -> usize {
		let mut j = i;
		while self.level_step(j).is_some() {
			j += 1;
		}
		let start = j;
		while j > i && self.is_digit(j) {
			j += 1;
		}
		if j == start && j > i && self.cell(j).and_then(letters::cell_letter).is_some() {
			j += 1;
		}
		if j == start { i } else { j }
	}

	/// The word or abbreviation that begins at `i`, if there is one.
	pub(super) fn word_at(&self, i: usize) -> Option<Word> {
		if self.cell(i) == Some(Cell::ascii(b'-')) {
			return self.after_hyphen(i);
		}
		let indicator = self.cell(i) == Some(nem::SUBSCRIPT);
		let start = i + usize::from(indicator);
		let run = self.run_at(start)?;
		let count = run.letters.len();
		if indicator && count != 1 {
			return None;
		}
		if !indicator && let Some(word) = self.ordinal_ending(&run) {
			return Some(word);
		}
		let gap = self.gap.filter(|gap| gap.0 == i).map(|gap| gap.1);
		let after_word_in_list = self.follows_literary_comma(i);

		// The rest of it: periods, hyphens, and apostrophes inside it.
		let mut word =
			Word { text: run.letters.clone(), cells: run.cells, start, end: run.end, marked: false, doubt: None };
		let mut periods = false;
		while let Some((mark, next)) = self.joined_to_word(&word, count) {
			periods |= mark == '.';
			if mark == '-' && next.is_some() {
				word.doubt = Some(HYPHEN);
			}
			word.text.push(mark);
			word.cells.push((word.end, word.end + 1));
			word.end += 1;
			if let Some(next) = next {
				word.text.push_str(&next.letters);
				word.cells.extend(next.cells);
				word.end = next.end;
			}
		}
		let marks = self.literary_marks(word.end);
		word.marked = marks > 0;
		if marks == 0 && self.is_digit(word.end) {
			return None;
		}

		// What comes after it.
		let after = if marks > 0 { word.end + marks } else { self.after_simple_script(word.end) };
		let next = self.after_plain_space(after);
		let next_run = next.and_then(|j| self.run_at(self.after_level_indicators(j)));
		let next_is_word =
			next_run.as_ref().is_some_and(|run| run.all_capital || spells(&run.letters) > Spells::Nothing);
		let next_is_letters = next_run.is_some_and(|run| run.letters.len() > 1);

		if count == 1 && !periods {
			return self.letter_word(i, indicator, gap, next.is_some(), next_is_word, word);
		}
		if indicator {
			// Rule 10.3. A letter with a subscript has no indicator.
			return Some(word);
		}
		if run.all_capital {
			return Some(word);
		}
		let spelled = spells(&run.letters);
		let after_unit = self.after_unit();
		if let Some(name) = FUNCTION_NAMES.iter().find(|name| run.letters.ends_with(*name)) {
			// `sec` is also an abbreviation. A numeral and a space come before one, or a unit and a slash.
			let is_name = run.letters == *name;
			let unit = spelled == Spells::Known && (after_unit || (gap.is_some() && self.after_number()));
			let shown = gap == Some(true) || after_word_in_list;
			// `cousin`: the name would need something after it.
			let alone = || {
				reads_as_word(&run.letters)
					&& !is_name_beside_letters(&run.letters)
					&& !self.argument_follows(word.end, after, next, next_is_word && next_is_letters)
			};
			let word = if is_name {
				unit
			} else {
				spelled == Spells::Known || (shown && spelled > Spells::Nothing) || alone()
			};
			if !word {
				return None;
			}
		}
		if word.text.ends_with('-') && spelled > Spells::Nothing {
			return Some(word);
		}
		// Without the punctuation indicator, a closing quotation mark shows that a word is what it closes (Rule 8.3.2).
		let quoted = marks > 0
			&& spelled > Spells::Nothing
			&& (word.end..word.end + marks).any(|j| self.closes_quotation_at(j).is_some());
		if quoted && count > 1 {
			return Some(word);
		}
		// Letters that each have their own indicator are each their own.
		let capitals = count > 1 && run.letters.bytes().all(|b| b.is_ascii_uppercase());
		let explained_after = next.is_none() || next_is_word;
		if gap == Some(false) || !explained_after {
			if capitals && !periods {
				return None;
			}
			if count == 1 && gap != Some(false) {
				// `x4 y`: more likely a subscript.
				return None;
			}
			let odd = spelled == Spells::Nothing && !periods && !(gap.is_some() && self.after_number());
			if odd && gap.is_none() && self.in_function_script() {
				// The space is the one after a function name (Rule 18.2).
				return None;
			}
			if odd || (gap != Some(false) && next_is_letters) {
				word.doubt = word.doubt.or(Some(LETTERS));
			}
			return Some(word);
		}
		if capitals || count == 1 {
			return None;
		}
		let sure = spelled == Spells::Known || (spelled == Spells::Perhaps && count >= 5);
		if after_unit && sure {
			return Some(word);
		}
		if after_word_in_list || (marks > 0 && next.is_some()) {
			// The literary comma, where a comma between quantities would be the other one.
			if spelled == Spells::Nothing && !periods {
				word.doubt = word.doubt.or(Some(LETTERS));
			}
			return Some(word);
		}
		if self.before_unit(word.end) && spelled == Spells::Known {
			return Some(word);
		}
		if gap.is_some() || next.is_some() {
			// The space has a word on its other side already.
			if spelled == Spells::Nothing && !periods {
				return None;
			}
			if !sure {
				word.doubt = word.doubt.or(Some(LETTERS));
			}
			return Some(word);
		}
		// `max` as the whole of a subscript.
		let labels = spelled == Spells::Known
			&& count >= 3
			&& self.stack.last().is_some_and(|top| {
				(top.is_script() || matches!(top.kind, FrameKind::Modifier(_))) && top.items.is_empty()
			})
			&& (word.end >= self.cells.len()
				|| matches!(self.ascii(word.end), Some(']' | '<' | '%'))
				|| self.is_blank(word.end)
				|| self.cell(word.end) == Some(nem::DOT5)
				|| self.level_step(word.end).is_some());
		// `cm/mm`, where other units have been seen (Example 10-23).
		let unit = spelled == Spells::Known
			&& self.seen_abbreviation
			&& self.begins_fraction_part(i)
			&& matches!(self.ascii(word.end), Some('/' | '#'));
		if !reads_as_word(&run.letters) && !labels && !unit {
			return None;
		}
		if !is_plainly_a_word(&run.letters) {
			word.doubt = word.doubt.or(Some(LETTERS));
		}
		Some(word)
	}

	/// True if what is after the letters that end at `end` could be what a function name there applies to. `next` is where the next thing is after a space at `after`, if there is one.
	fn argument_follows(&self, end: usize, after: usize, next: Option<usize>, next_is_word: bool) -> bool {
		if after != end && self.level_step(end).is_some() {
			// The names have scripts of their own.
			return true;
		}
		let Some(next) = next else {
			let mut j = after;
			while self.is_blank(j) {
				j += 1;
			}
			return j > after && self.ellipsis_at(self.after_level_indicators(j));
		};
		// Rule 6.4.2: a letter that a function name applies to has no indicator.
		let indicated = self.cell(next) == Some(nem::SUBSCRIPT)
			&& self.level().is_empty()
			&& self.run_at(next + 1).is_some_and(|run| run.letters.len() == 1);
		!indicated && !next_is_word
	}

	/// `run` as the ending of an ordinal, if there is a numeral that it ends straight before it, and nothing after it but what comes after a word.
	fn ordinal_ending(&self, run: &Run) -> Option<Word> {
		let [before @ .., Node { kind: NodeKind::Number(numeral), .. }] = self.stack.last()?.items.as_slice() else {
			return None;
		};
		let start = run.cells.first()?.0;
		let after_letter = matches!(before.last(), Some(Node { kind: NodeKind::Identifier(_), .. }));
		if after_letter || start == 0 || !self.is_digit(start - 1) || !is_ordinal_ending(numeral, &run.letters) {
			return None;
		}
		let marked = self.literary_marks(run.end) > 0;
		let ends = marked || run.end >= self.cells.len() || self.is_blank(run.end) || self.closes_at(run.end);
		ends.then(|| Word {
			text: run.letters.clone(),
			cells: run.cells.clone(),
			start,
			end: run.end,
			marked,
			doubt: Some(LETTERS),
		})
	}

	/// True after a comma that a word came before, and its space.
	fn follows_literary_comma(&self, i: usize) -> bool {
		let mut at = i;
		while at > 0 && self.is_blank(at - 1) {
			at -= 1;
		}
		at < i && at > 0 && self.mark_after_word == Some(at - 1) && self.cell(at - 1) == Some(nem::LITERARY_COMMA)
	}

	/// True if a slash or a multiplication dot at `i` has an abbreviation of one letter after it. The indicator of one shows what it is, since a sign of operation has no subscript.
	fn before_unit(&self, i: usize) -> bool {
		self.sign_at(i, OPERATION_SIGNS).is_some_and(|sign| {
			let at = i + sign.braille.len();
			let letter = at + 1 + usize::from(self.cell(at + 1) == Some(nem::DOT6));
			matches!(sign.print, sym::SLASH | sym::DOT)
				&& self.cell(at) == Some(nem::SUBSCRIPT)
				&& self.cell(letter).and_then(letters::cell_letter).is_some()
				&& self.cell(letter + 1) != Some(nem::DOT5)
		})
	}

	/// What continues a word: a mark, and the letters after it if there are any.
	fn joined_to_word(&self, word: &Word, count: usize) -> Option<(char, Option<Run>)> {
		let at = word.end;
		if word.text.ends_with(['-', '\'']) || word.text.len() >= LONGEST {
			return None;
		}
		match self.ascii(at)? {
			'4' if !word.text.ends_with('.') => {
				let next = self.run_at(at + 1);
				let ends = !self.is_digit(at + 1) || self.literary_marks(at + 1) > 0;
				(next.is_some() || ends).then_some(('.', next))
			}
			// `type-2`. After a minus sign there would be no indicator (Rule 3.3.9).
			'-' if count > 1 && self.cell(at + 1) == Some(nem::NUMERIC) && self.numeral_at(at + 2) => Some(('-', None)),
			'-' => {
				let next = self.run_at(at + 1)?;
				let is_word = spells(&next.letters) == Spells::Known || reads_as_word(&next.letters);
				(count > 1 && is_word).then_some(('-', Some(next)))
			}
			'\'' if count > 1 => {
				let next = self.run_at(at + 1)?;
				matches!(next.letters.as_str(), "s" | "t" | "re" | "ll" | "ve").then_some(('\'', Some(next)))
			}
			_ => None,
		}
	}

	/// A word of one letter, with the English-letter indicator (Rule 10.3) or without.
	fn letter_word(
		&self,
		i: usize,
		indicator: bool,
		gap: Option<bool>,
		spaced: bool,
		next_is_word: bool,
		mut word: Word,
	) -> Option<Word> {
		let scripted = matches!(self.cell(word.end), Some(nem::SUPERSCRIPT | nem::SUBSCRIPT));
		if self.cell(word.end) == Some(nem::DOT5) {
			return None;
		}
		if !indicator {
			// A variable between two spaces, or at the beginning, would have the indicator (Rule 6.3.1).
			let place = gap == Some(true)
				|| matches!(
					self.context,
					Context::Start | Context::PunctuationSpace | Context::OpenQuote | Context::Dash
				);
			let article = word.text == "a" || word.text == "A" || (word.text == "I" && gap == Some(true));
			return (article && place && spaced && !scripted && self.level().is_empty()).then_some(word);
		}
		let after_sign =
			self.context == Context::Other
				&& self.stack.last().and_then(|top| top.items.last()).is_some_and(
					|last| matches!(&last.kind, NodeKind::Operator(op) if op == sym::SLASH || op == sym::DOT),
				);
		let before_sign =
			self.sign_at(word.end, OPERATION_SIGNS).is_some() && !self.dash_at(word.end) && self.level().is_empty();
		let at_start = matches!(
			self.context,
			Context::Start
				| Context::Open
				| Context::ComparisonSpace
				| Context::CommaSpace
				| Context::PunctuationSpace
				| Context::OpenQuote
				| Context::Dash
		);
		// Rule 6.4.3: a letter that identifies a shape has no indicator.
		let after_shape = self.context == Context::FunctionSpace
			&& self.stack.last().and_then(|top| top.items.last()).is_some_and(sym::may_be_omission);
		if after_shape || after_sign || self.after_unit() || self.begins_fraction_part(i) || (at_start && before_sign) {
			// Nothing here could have a subscript, and a letter that stands for a quantity takes no indicator here.
			return Some(word);
		}
		if gap == Some(false) {
			return Some(word);
		}
		if gap == Some(true) && !scripted && self.after_abbreviation() {
			// `kg ;m`, where Rule 10.3 gives the abbreviation the indicator.
			word.doubt = Some(VARIABLE);
			return Some(word);
		}
		if scripted || gap == Some(true) || !self.level().is_empty() {
			return None;
		}
		// Rule 6.4.7: a letter that stands for a quantity has no indicator next to a sign of comparison.
		let place = matches!(
			self.context,
			Context::Start | Context::CommaSpace | Context::PunctuationSpace | Context::OpenQuote | Context::Dash
		);
		let mut j = word.end;
		while self.is_blank(j) {
			j += 1;
		}
		let compared = j > word.end && j < self.cells.len() && self.restated_comparison(j).is_some();
		let before_value = place && spaced && !next_is_word && !self.quotation_or_dash_at(j);
		if self.context == Context::ComparisonSpace || (place && compared) || before_value {
			word.doubt = Some(VARIABLE);
			return Some(word);
		}
		None
	}

	/// A hyphen and the word after it, joined to what comes before them, as in `xy-plane` (Example 8-36).
	fn after_hyphen(&self, i: usize) -> Option<Word> {
		let top = self.stack.last()?;
		let joined = self.context == Context::Other
			&& i > 0
			&& !self.is_blank(i - 1)
			&& top.items.last().is_some_and(|last| !matches!(last.kind, NodeKind::Operator(_)));
		if !joined {
			return None;
		}
		let run = self.run_at(i + 1)?;
		let mut word = Word {
			text: format!("-{}", run.letters),
			cells: std::iter::once((i, i + 1)).chain(run.cells).collect(),
			start: i,
			end: run.end,
			marked: false,
			doubt: Some(HYPHEN),
		};
		let mut period = false;
		while let Some((mark, next)) = self.joined_to_word(&word, run.letters.len()) {
			period |= mark == '.';
			word.text.push(mark);
			word.cells.push((word.end, word.end + 1));
			word.end += 1;
			if let Some(next) = next {
				word.text.push_str(&next.letters);
				word.cells.extend(next.cells);
				word.end = next.end;
			}
		}
		word.marked = self.literary_marks(word.end) > 0;
		if !word.marked && self.is_digit(word.end) {
			return None;
		}
		let abbreviation = period && spells(&run.letters) == Spells::Known;
		let names_function = FUNCTION_NAMES.iter().any(|name| run.letters.ends_with(name));
		// `3-day` and `1-to-1`.
		let after_numeral = matches!(top.items.last(), Some(Node { kind: NodeKind::Number(_), .. }))
			&& spells(&run.letters) == Spells::Known
			&& (run.letters.len() > 2 || word.text.ends_with('-'));
		(((reads_as_word(&run.letters) || after_numeral) && !names_function) || abbreviation).then_some(word)
	}

	/// True straight after a slash or a multiplication dot that follows a word, or at the beginning of a denominator under one.
	fn after_unit(&self) -> bool {
		let Some(top) = self.stack.last() else { return false };
		match top.items.as_slice() {
			[] => match &top.kind {
				FrameKind::Fraction { numerator: Some(above), .. } => {
					above.row_items().and_then(<[Node]>::last).is_some_and(ends_in_text)
				}
				_ => false,
			},
			[.., before, sign] if self.context == Context::Other => {
				let joins = matches!(&sign.kind, NodeKind::Operator(op) if op == sym::SLASH || op == sym::DOT);
				let unit = match &before.kind {
					// `(kg*;m_/;s~2")*;m` (Example 10-57).
					NodeKind::Group { body, .. } => {
						body.row_items().is_some_and(|items| items.iter().any(ends_in_text))
					}
					_ => ends_in_text(before),
				};
				joins && unit
			}
			_ => false,
		}
	}

	fn begins_fraction_part(&self, i: usize) -> bool {
		self.stack.last().is_some_and(|top| {
			matches!(top.kind, FrameKind::Fraction { .. })
				&& top.items.is_empty()
				&& top.content_start == self.offset(i)
		})
	}

	/// True if the last word before here is an abbreviation.
	fn after_abbreviation(&self) -> bool {
		let last = self.stack.last().and_then(|top| top.items.last());
		last.is_some_and(
			|last| matches!(&last.kind, NodeKind::Text(text) if text.rsplit(' ').next().is_some_and(is_abbreviation)),
		)
	}

	fn in_function_script(&self) -> bool {
		self.stack.iter().any(|frame| matches!(&frame.kind, FrameKind::Script { base, .. } if is_function_base(base)))
	}

	fn after_number(&self) -> bool {
		self.stack.last().and_then(|top| top.items.last()).is_some_and(|last| match &last.kind {
			NodeKind::Number(_) => true,
			// One that was left out.
			NodeKind::Operator(op) => op == sym::BLANK || op == sym::QUESTION,
			_ => sym::may_be_omission(last),
		})
	}

	/// True if an abbreviation of more than one letter that this crate knows begins at `i`.
	pub(super) fn unit_at(&self, i: usize) -> bool {
		self.run_at(i)
			.is_some_and(|run| run.letters.len() > 1 && !run.all_capital && spells(&run.letters) == Spells::Known)
	}

	/// True if dots 5-6 before `k` could be the English-letter indicator of a letter on the baseline, and not a subscript indicator.
	pub(super) fn could_begin_letter(&self, k: usize) -> bool {
		self.run_at(k).is_some_and(|run| run.letters.len() == 1 && self.cell(run.end) != Some(nem::DOT5))
	}

	/// True if a word, or the scripts of one, comes before the space that is being read.
	pub(super) fn after_word(&self) -> bool {
		let Some(top) = self.stack.last() else { return false };
		top.items.last().is_some_and(ends_in_text)
			|| matches!(&top.kind, FrameKind::Script { base, .. } if !top.items.is_empty() && is_text(base))
	}

	/// Adds `word`, which was found at `i`, to the tree.
	pub(super) fn word(&mut self, i: usize, word: Word) -> usize {
		let span = self.span(word.start, word.end);
		let abbreviation = is_abbreviation(&word.text);
		// The words of a phrase are one text.
		let continues = self.gap == Some((i, true)) && self.top().items.last().is_some_and(is_text);
		let before = if continues { self.top().items.pop() } else { None };
		let (id, text, at, whole) = match before {
			Some(Node { id, kind: NodeKind::Text(mut text) }) => {
				let whole = Span::new(self.sink.span(id).start, span.end);
				let at = text.len() + 1;
				text.push(' ');
				text.push_str(&word.text);
				(id, text, at, whole)
			}
			_ => (self.sink.fresh(), word.text, 0, span),
		};
		self.sink.seg(self.span(i, word.start), id, Part::Extra, "English-letter indicator");
		for (k, &(from, to)) in word.cells.iter().enumerate() {
			self.sink.seg(self.span(from, to), id, Part::Char((at + k) as u32), "text");
		}
		let node = self.sink.node_with(id, NodeKind::Text(text), whole);
		self.push_item(node);
		if let Some(other) = word.doubt {
			self.sink.diag_full(
				Diagnostic::new(DiagnosticCode::AmbiguousSymbol, span, "read as a word or an abbreviation")
					.with_node(id)
					.with_alternatives(&[other]),
			);
		}
		// Rule 3.5.1.c: a list with a word in it is not an enclosed list, except in set notation (Rule 3.5.4).
		for frame in &mut self.stack {
			if !matches!(frame.kind, FrameKind::Group { open } if open.print == "{") {
				frame.rules_out_list = true;
			}
		}
		self.seen_abbreviation |= abbreviation;
		self.mark_after_word = word.marked.then_some(word.end);
		self.context = Context::Other;
		word.end
	}

	/// The comma after a word (Rule 8.3.2, Example 8-35).
	pub(super) fn literary_comma(&mut self, i: usize) -> usize {
		let span = self.span(i, i + 1);
		let node = self.sink.node(NodeKind::Operator(sym::COMMA.to_string()), span);
		self.sink.seg(span, node.id, Part::Atom, "comma");
		self.push_item(node);
		self.top().commas += 1;
		// Rule 8.2.16: a mark after it is as it would be without it.
		if self.closes_quotation_at(i + 1).is_some() {
			self.mark_after_word = Some(i + 1);
		}
		self.context = Context::Comma;
		i + 1
	}
}
