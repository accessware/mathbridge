//! Words and abbreviations in UEB.
//!
//! The letters of a word are the same cells as those letters multiplied together, as in Nemeth. But UEB puts spaces in mathematics in few places (GTM 3.1 and 9.3), so one that nothing else accounts for has a word on one side of it. Where there is none, as in `(distance./time)`, letters are taken for a word if they spell one (see [`crate::words`]), and the other reading is reported unless nobody would take it for that.
//!
//! Contracted words are read where they are written as this crate writes them (see [`crate::ueb::contractions`]), outside grade 1 mode. Any other word with a contraction in it is not taken for one, and its cells are reported where they are not letters.

use super::{Capitals, Open, Parser, is_quantity};
use crate::{
	braille::Cell,
	diag::{Diagnostic, DiagnosticCode},
	letters::cell_letter,
	map::Part,
	notations::ueb::contractions::{self, Place},
	symbols::{self as sym, FUNCTION_NAMES},
	text::Span,
	tree::{Node, NodeKind},
	ueb::symbols::{self as ueb, PUNCTUATION, SIGNS},
	words::{
		Spells, ends_in_text, is_abbreviation, is_name_beside_letters, is_ordinal_ending, is_plainly_a_word,
		reads_as_word, spells,
	},
};

/// Letters side by side, with their capitals indicators.
struct Run {
	letters: String,
	/// The cells of each letter.
	cells: Vec<(usize, usize)>,
	end: usize,
}

/// Cells that have been found to be a word or an abbreviation.
pub(super) struct Word {
	text: String,
	/// The cells of each character.
	cells: Vec<(usize, usize)>,
	end: usize,
	/// The other reading, where nothing but the spelling decides.
	doubt: Option<&'static str>,
	/// It was written contracted.
	contracted: bool,
}

/// The longest word that marks are added to, which bounds the work for each letter of `a4b4c4...`.
const LONGEST: usize = 64;

const LETTERS: &str = "letters written side by side, which are the same braille";
const VARIABLE: &str = "a letter that stands for a quantity";

impl Parser<'_> {
	fn run_at(&self, i: usize) -> Option<Run> {
		let letter = |j: usize| self.cell(j).and_then(cell_letter);
		let mut run = Run { letters: String::new(), cells: Vec::new(), end: i };
		let all_capital = self.at(i, ueb::CAPITAL) && self.at(i + 1, ueb::CAPITAL);
		if all_capital {
			run.end = i + 2;
		}
		loop {
			let capital = !all_capital && self.at(run.end, ueb::CAPITAL);
			let at = run.end + usize::from(capital);
			let Some(c) = letter(at) else { break };
			let from = if run.cells.is_empty() { i } else { run.end };
			run.letters.push(if capital || all_capital { c.to_ascii_uppercase() } else { c });
			run.cells.push((from, at + 1));
			run.end = at + 1;
		}
		(!run.letters.is_empty()).then_some(run)
	}

	fn is_mark(&self, i: usize) -> bool {
		self.at(i, ueb::COMMA) || self.sign_at(i, PUNCTUATION).is_some()
	}

	/// True if nothing that could be part of a word begins at `i`.
	fn word_ends(&self, i: usize) -> bool {
		self.cell(i).is_none_or(|cell| {
			!matches!(
				cell.to_ascii(),
				'$' | ']' | '*' | '[' | '?' | '=' | '&' | '!' | '(' | '%' | '<' | '\\' | '/' | '#'
			)
		}) || self.cells.get(i).is_none()
	}

	/// What continues a word at its end: a mark, and any letters after it.
	fn joined(&self, word: &Word, count: usize) -> Option<(char, Option<Run>)> {
		let at = word.end;
		if word.text.len() >= LONGEST || word.text.ends_with(['.', '-', '\'']) {
			return None;
		}
		match self.cell(at)?.to_ascii() {
			'4' if !self.matches(at, "444") => {
				let next = self.run_at(at + 1);
				let ends = next.is_none();
				// `m4p4h4`.
				let initials = count == 1 && next.as_ref().is_some_and(|run| run.letters.len() == 1);
				(initials || ends).then_some(('.', next.filter(|_| initials)))
			}
			// `type-2`. A minus sign has another cell (GTM 3.2).
			'-' if count > 1 && self.at(at + 1, ueb::NUMERIC) => Some(('-', None)),
			'-' if count > 1 => {
				let next = self.run_at(at + 1)?;
				let is_word = spells(&next.letters) == Spells::Known || reads_as_word(&next.letters);
				is_word.then_some(('-', Some(next)))
			}
			'\'' if count > 1 => {
				let next = self.run_at(at + 1)?;
				matches!(next.letters.as_str(), "s" | "t" | "re" | "ll" | "ve").then_some(('\'', Some(next)))
			}
			_ => None,
		}
	}

	/// Where the next thing is after a space at `i`, if it is not something that UEB puts a space before in any case.
	fn after_plain_space(&self, i: usize) -> Option<usize> {
		let mut j = i;
		while self.at(j, Cell::BLANK) {
			j += 1;
		}
		if j == i || j >= self.cells.len() {
			return None;
		}
		// Grouping indicators with nothing in them yet are nothing.
		while self.at(j, ueb::GRADE1) || self.at(j, ueb::GROUPING_OPEN) || self.at(j, Cell::BLANK) {
			j += 1;
		}
		if j >= self.cells.len() {
			return None;
		}
		let name = |run: Run| FUNCTION_NAMES.contains(&run.letters.as_str());
		let expected = self.ends_at(j)
			|| self.at(j, ueb::TERMINATOR)
			|| self.sign_at(j, SIGNS).is_some()
			|| (self.is_mark(j) && !self.at(j, ueb::QUOTE))
			|| self.close_at(j).is_some()
			|| self.run_at(j).is_some_and(name);
		(!expected).then_some(j)
	}

	/// Whether a word comes after what is at `i` and a space, as in `#e-#i "ds`.
	pub(super) fn words_follow(&self, i: usize) -> bool {
		(i..i + LONGEST).find(|&j| self.at(j, Cell::BLANK)).is_some_and(|end| self.after_plain_space(end).is_some())
	}

	/// The contracted word at `pos`, if there is one.
	pub(super) fn contracted_word(&self) -> Option<Word> {
		if self.capitals != Capitals::Off || self.in_grade1() || self.letter_end == Some(self.pos) {
			return None;
		}
		self.contracted_at(self.pos, self.only_brackets)
	}

	/// The contracted word at `pos`, where contractions are used. It stands alone if `alone` and nothing after it keeps it from that.
	fn contracted_at(&self, pos: usize, alone: bool) -> Option<Word> {
		let at = |i: usize, cells: &[Cell]| cells.iter().enumerate().all(|(k, &cell)| self.at(i + k, cell));
		let reading = contractions::readings().iter().find(|reading| {
			let end = pos + reading.cells.len();
			at(pos, &reading.cells)
				&& self.cell(end).and_then(cell_letter).is_none()
				&& self.word_ends(end)
				&& match reading.place {
					Place::Anywhere => true,
					Place::Alone => alone && self.alone_after(end),
					Place::BeforeSpace => self.alone_after(end),
				}
		})?;
		let mut word = Word {
			text: reading.word.to_string(),
			cells: Vec::with_capacity(reading.word.len()),
			end: pos + reading.cells.len(),
			doubt: None,
			contracted: true,
		};
		let mut from = pos;
		for &(letters, cells) in &reading.pieces {
			word.cells.push((from, from + cells));
			from += cells;
			// The letters after the first have no cells of their own.
			word.cells.extend(std::iter::repeat_n((from, from), letters - 1));
		}
		self.join_marks(&mut word, reading.word.len());
		Some(word)
	}

	/// The word or abbreviation at `pos`, if there is one. With `gap`, there is a space before it that nothing accounts for yet.
	pub(super) fn word_at(&self, items: &[Node], gap: bool) -> Option<Word> {
		if self.capitals != Capitals::Off {
			return None;
		}
		if self.at(self.pos, ueb::HYPHEN) {
			return self.after_hyphen(items, gap);
		}
		if let Some(word) = self.contracted_word() {
			return Some(word);
		}
		if self.letter_end == Some(self.pos) {
			return None;
		}
		let run = self.run_at(self.pos)?;
		if !gap
			&& ends_in_ordinal(items, &run.letters)
			&& (self.alone_after(run.end) || self.at(run.end, ueb::GROUPING_CLOSE))
		{
			let doubt = Some(LETTERS);
			let mut word = Word { text: run.letters, cells: run.cells, end: run.end, doubt, contracted: false };
			self.join_marks(&mut word, 2);
			return Some(word);
		}
		let count = run.letters.len();
		let mut word =
			Word { text: run.letters.clone(), cells: run.cells, end: run.end, doubt: None, contracted: false };
		self.join_marks(&mut word, count);
		let before_numeral = word.text.ends_with('-');
		if !before_numeral && !self.word_ends(word.end) {
			return None;
		}
		if before_numeral && spells(&run.letters) > Spells::Nothing {
			return Some(word);
		}
		let initials = word.text.matches('.').count() > 1;

		let last = items.last();
		let after_text = last.is_some_and(|last| ends_in_text(last) || super::closes_quotation(last));
		let after_quantity = gap
			&& last.is_some_and(|last| match &last.kind {
				NodeKind::Number(_) | NodeKind::Fraction { .. } => true,
				// One that was left out.
				NodeKind::Operator(op) => op == sym::BLANK,
				_ => false,
			});
		let after_unit = !gap && after_unit(items);
		// A shape that stands for a number. What identifies one is capitals.
		let known = || spells(&run.letters) == Spells::Known && run.letters.bytes().any(|b| b.is_ascii_lowercase());
		if count > 1
			&& self.pos > 0
			&& self.at(self.pos - 1, Cell::BLANK)
			&& last.is_some_and(sym::may_be_omission)
			&& known()
		{
			return Some(word);
		}
		let next = self.after_plain_space(word.end);
		let next_run = next.and_then(|j| self.run_at(j));
		let next_is_word = next_run.as_ref().is_some_and(|run| spells(&run.letters) > Spells::Nothing);

		if after_quantity || after_unit || initials {
			// `5 m`, `km/h`, and `p.e.`. Nothing else has a space after a numeral, but a function name does not have to be a unit.
			let known = spells(&run.letters) == Spells::Known;
			let name = FUNCTION_NAMES.contains(&run.letters.as_str());
			let unit = if after_quantity { !name || known } else { known || count == 1 || initials };
			return unit.then_some(word);
		}
		if count == 1 {
			let before = last.and_then(|last| match &last.kind {
				NodeKind::Text(text) if gap => text.rsplit(' ').next(),
				_ => None,
			})?;
			if is_abbreviation(before) && before != "a" {
				// `3 N m`.
				return Some(word);
			}
			let joins = next_run.is_some_and(|run| {
				matches!(
					run.letters.as_str(),
					"and" | "or" | "is" | "are" | "to" | "in" | "if" | "has" | "does" | "when"
				)
			});
			word.doubt = Some(VARIABLE);
			return (matches!(word.text.as_str(), "a" | "A") && next_is_word && !joins).then_some(word);
		}
		let spelled = spells(&run.letters);
		if run.letters.bytes().all(|b| b.is_ascii_uppercase()) {
			// `AB` is two points more often than a word.
			return None;
		}
		if FUNCTION_NAMES.contains(&run.letters.as_str()) {
			return None;
		}
		if spelled != Spells::Known && !gap && next.is_none() && is_name_beside_letters(&run.letters) {
			return None;
		}
		let sure = spelled == Spells::Known || (spelled == Spells::Perhaps && count >= 5);
		// After a comma that a word came before.
		let in_list = matches!(items, [.., before, Node { kind: NodeKind::Operator(op), .. }]
			if op == sym::COMMA && ends_in_text(before));
		if gap || next.is_some() || in_list {
			if spelled == Spells::Nothing {
				return None;
			}
			let shown = (gap && !after_text) || (next.is_some() && !next_is_word);
			if !sure && !shown {
				word.doubt = Some(LETTERS);
			}
			return Some(word);
		}
		// `cone` as the whole of a subscript.
		let ends = |i: usize| {
			let after = (i..self.cells.len()).find(|&j| !self.at(j, Cell::BLANK)).unwrap_or(self.cells.len());
			self.ends_at(after) || self.at(after, ueb::GROUPING_CLOSE)
		};
		let label = spelled == Spells::Known
			&& count >= 3
			&& items.is_empty()
			&& self.open.iter().rev().find(|&&open| open != Open::Grouping) == Some(&Open::Script)
			&& ends(word.end);
		// `or` as the whole of a quotation.
		let quoted = spelled == Spells::Known
			&& last.is_some_and(super::opens_quotation)
			&& self.closing_quote_at(word.end).is_some();
		if !label && !quoted && !reads_as_word(&run.letters) {
			return None;
		}
		let plain =
			is_plainly_a_word(&run.letters) || ((label || self.seen_word) && count >= 4 && spelled == Spells::Known);
		if !plain {
			word.doubt = Some(LETTERS);
		}
		Some(word)
	}

	/// A full stop that only a space or an indicator keeps from the word before it. It means the same as one straight after the word, and is read the same.
	pub(super) fn full_stop_after_word(&mut self, items: &mut Vec<Node>) -> bool {
		let stop = self.at(self.pos, ueb::POINT) && !self.matches(self.pos, "444");
		let word = items.last().is_some_and(|last| matches!(&last.kind, NodeKind::Text(text) if !text.ends_with('.')));
		if !stop || !word || self.run_at(self.pos + 1).is_some() {
			return false;
		}
		let Some(Node { id, kind: NodeKind::Text(mut text) }) = items.pop() else { return false };
		self.begin_symbol();
		let end = self.take(1, id, Part::Char(text.len() as u32), "text").end;
		text.push('.');
		let span = Span::new(self.sink.span(id).start, end);
		items.push(self.sink.node_with(id, NodeKind::Text(text), span));
		true
	}

	fn join_marks(&self, word: &mut Word, count: usize) {
		while let Some((mark, next)) = self.joined(word, count) {
			word.text.push(mark);
			word.cells.push((word.end, word.end + 1));
			word.end += 1;
			if let Some(next) = next {
				word.text.push_str(&next.letters);
				word.cells.extend(next.cells);
				word.end = next.end;
			}
		}
	}

	/// A hyphen and the word after it, joined to what comes before them, as in `xy-plane`. A minus sign has another cell (GTM 3.2).
	fn after_hyphen(&self, items: &[Node], gap: bool) -> Option<Word> {
		let last = items.last()?;
		if gap || matches!(last.kind, NodeKind::Operator(_)) || self.at(self.pos - 1, Cell::BLANK) {
			return None;
		}
		let after_numeral = is_quantity(last);
		if after_numeral
			&& !(self.always_grade1 || self.passage.is_some() || self.word)
			&& let Some(mut word) = self.contracted_at(self.pos + 1, false)
		{
			// `3-day`: the hyphen has ended the grade 1 mode of the numeral (RUEB 6.5.4).
			word.text.insert(0, '-');
			word.cells.insert(0, (self.pos, self.pos + 1));
			return Some(word);
		}
		let run = self.run_at(self.pos + 1)?;
		let mut word = Word {
			text: format!("-{}", run.letters),
			cells: std::iter::once((self.pos, self.pos + 1)).chain(run.cells).collect(),
			end: run.end,
			doubt: None,
			contracted: false,
		};
		self.join_marks(&mut word, run.letters.len());
		let name = FUNCTION_NAMES.contains(&run.letters.as_str());
		let spelled = reads_as_word(&run.letters)
			|| (after_numeral
				&& (spells(&run.letters) == Spells::Known && run.letters.len() > 1
					|| spells(&run.letters) == Spells::Perhaps && run.letters.len() > 2));
		(spelled && !name && (word.text.ends_with('-') || self.word_ends(word.end))).then_some(word)
	}

	/// Adds `word`, which is at `pos`, to `items`.
	pub(super) fn word(&mut self, items: &mut Vec<Node>, gap: bool, word: Word) {
		let start = self.pos;
		let span = self.span(start, word.end);
		let only_brackets = self.only_brackets;
		let grade1 = self.begin_symbol();
		let letters_end = word.text.find(|c: char| !c.is_ascii_alphabetic()).map_or(word.end, |i| word.cells[i].0);
		if !word.contracted {
			self.check_alone(start, letters_end, only_brackets, grade1);
		}
		if word.text.contains('-') {
			// RUEB 5.6.2.
			self.numeric = false;
		}
		// The words of a phrase are one text.
		let continues = gap && matches!(items.last(), Some(Node { kind: NodeKind::Text(_), .. }));
		let (id, text, at, whole) = match if continues { items.pop() } else { None } {
			Some(Node { id, kind: NodeKind::Text(mut text) }) => {
				let whole = Span::new(self.sink.span(id).start, span.end);
				let at = text.len() + 1;
				text.push(' ');
				text.push_str(&word.text);
				(id, text, at, whole)
			}
			_ => (self.sink.fresh(), word.text, 0, span),
		};
		for (k, &(from, to)) in word.cells.iter().enumerate().filter(|(_, (from, to))| from < to) {
			self.sink.seg(self.span(from, to), id, Part::Char((at + k) as u32), "text");
		}
		self.pos = word.end;
		self.letter_end = Some(word.end);
		items.push(self.sink.node_with(id, NodeKind::Text(text), whole));
		self.seen_word |= word.doubt.is_none();
		if let Some(other) = word.doubt {
			self.sink.diag_full(
				Diagnostic::new(DiagnosticCode::AmbiguousSymbol, span, "read as a word or an abbreviation")
					.with_node(id)
					.with_alternatives(&[other]),
			);
		}
	}
}

/// True if `letters`, straight after `items`, are the ending of an ordinal. A numeral after a letter is not the beginning of one.
fn ends_in_ordinal(items: &[Node], letters: &str) -> bool {
	let [before @ .., Node { kind: NodeKind::Number(numeral), .. }] = items else { return false };
	is_ordinal_ending(numeral, letters) && !matches!(before.last(), Some(Node { kind: NodeKind::Identifier(_), .. }))
}

/// True straight after a slash or a multiplication dot that follows a word.
fn after_unit(items: &[Node]) -> bool {
	matches!(items, [.., before, Node { kind: NodeKind::Operator(op), .. }]
		if (op == sym::SLASH || op == sym::DOT) && ends_in_text(before))
}
