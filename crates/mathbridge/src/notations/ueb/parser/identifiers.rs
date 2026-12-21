//! Letters, capitals, Greek letters, typeforms, and function names, and the letters that would be read as a word.

use super::{
	Capitals, Cell, Close, DASHES, Diagnostic, DiagnosticCode, FUNCTION_NAMES, Face, Misreading, Node, NodeId,
	NodeKind, PUNCTUATION, Parser, Part, cell_greek, cell_letter, faces, is_function_name, letters, misreading,
	single_char, sym, ueb,
};
use crate::diag::quote;

impl Parser<'_> {
	/// A typeform symbol indicator in `count` cells, and the letter it sets in `face` (RUEB 9.2). The indicator is the letter's. Before anything but a letter it is passed over, and reported.
	pub(super) fn styled(
		&mut self,
		items: &mut Vec<Node>,
		owner: NodeId,
		depth: usize,
		face: Face,
		count: usize,
		label: &'static str,
	) {
		if depth >= self.sink.max_depth() {
			items.push(self.too_deep(count));
			return;
		}
		let from = self.sink.mark();
		let span = self.take(count, owner, Part::Extra, label);
		self.indicators(owner);
		if self.pos >= self.cells.len() {
			let message = format!("a {label} with nothing after it yet");
			self.sink.diag(DiagnosticCode::PartialToken, span, message);
			return;
		}
		let before = items.len();
		self.symbols(items, owner, depth + 1, true);
		let letter = match items.get_mut(before..) {
			Some([letter]) => Some(letter),
			_ => None,
		};
		let styled = letter.and_then(|letter| {
			let kind = match &letter.kind {
				// A digit: the indicator comes before the numeric indicator (GTM 2.7).
				NodeKind::Number(text) if text.chars().count() == 1 => {
					NodeKind::Number(faces::styled_number(face, text)?)
				}
				NodeKind::Identifier(text) => {
					let c = single_char(text)?;
					letters::letter_spelling(c)?;
					NodeKind::Identifier(faces::styled(face, c)?.to_string())
				}
				_ => return None,
			};
			letter.kind = kind;
			Some(letter.id)
		});
		// What was not read has been reported already.
		let unread = items[before..].iter().all(|item| matches!(item.kind, NodeKind::Unknown { .. }));
		match styled {
			Some(id) => self.sink.give(from..from + 1, id, false),
			None if unread => {}
			None => {
				let message =
					format!("a {label} is read only before a letter or a single digit; here it was passed over");
				self.sink.diag(DiagnosticCode::UnsupportedConstruct, span, message);
			}
		}
	}

	/// A typeform word indicator in `count` cells before a numeral, which it sets in `face`, and the terminator after it if there is one (GTM 2.7, RUEB 9.3).
	pub(super) fn styled_numeral(
		&mut self,
		items: &mut Vec<Node>,
		owner: NodeId,
		depth: usize,
		face: Face,
		count: usize,
	) {
		if depth >= self.sink.max_depth() {
			items.push(self.too_deep(count));
			return;
		}
		let from = self.sink.mark();
		let span = self.take(count, owner, Part::Extra, "typeform word indicator");
		let before = items.len();
		self.symbols(items, owner, depth + 1, true);
		let styled = match items.get_mut(before..) {
			Some([number @ Node { kind: NodeKind::Number(_), .. }]) => {
				let NodeKind::Number(text) = &number.kind else { unreachable!() };
				faces::styled_number(face, text).map(|styled| {
					number.kind = NodeKind::Number(styled);
					number.id
				})
			}
			_ => None,
		};
		let Some(id) = styled else {
			let message = format!("Unicode has no {} digits; the numeral was read as plain", face.name());
			self.sink.diag(DiagnosticCode::UnsupportedConstruct, span, message);
			return;
		};
		self.sink.give(from..from + 1, id, false);
		let prefix = ueb::typeform_prefix(face);
		if self.matches(self.pos, prefix) && self.matches(self.pos + prefix.len(), ueb::TYPEFORM_END) {
			self.take(prefix.len() + 1, id, Part::Extra, "typeform terminator");
		}
	}

	pub(super) fn letter(&mut self, count: usize, letter: char, label: &'static str) -> Node {
		let id = self.sink.fresh();
		let span = self.take(count, id, Part::Atom, label);
		self.sink.node_with(id, NodeKind::Identifier(letter.to_string()), span)
	}

	pub(super) fn function_name(&mut self, name: &str, count: usize) -> Node {
		let id = self.sink.fresh();
		let span = self.take(count, id, Part::Atom, "function name");
		self.letter_end = Some(self.pos);
		self.sink.node_with(id, NodeKind::Identifier(name.to_string()), span)
	}

	/// The function name in its contracted spelling at `pos`, with the number of cells.
	pub(super) fn contracted_name(&self) -> Option<(&'static str, usize)> {
		if self.in_grade1() || self.letter_end == Some(self.pos) {
			return None;
		}
		// `>g` might be a closing grouping indicator and the letter g.
		if self.at(self.pos, ueb::GROUPING_CLOSE) && self.ends_row(Close::Grouping, &[]) {
			return None;
		}
		ueb::CONTRACTED_NAMES.iter().find_map(|&(name, braille)| {
			let end = self.pos + braille.len();
			(self.matches(self.pos, braille) && self.cell(end).and_then(cell_letter).is_none())
				.then_some((name, braille.len()))
		})
	}

	/// RUEB 2.6.3: whether only closing punctuation comes between `i` and the next space or the end. An angle bracket is not in its list.
	pub(super) fn alone_after(&self, mut i: usize) -> bool {
		loop {
			let Some(cell) = self.cell(i) else { return i >= self.cells.len() };
			i += if cell == Cell::BLANK || self.sign_at(i, DASHES).is_some() {
				return true;
			} else if let Some(quote) = self.closing_quote_at(i) {
				quote.braille.len()
			} else if cell == ueb::COMMA || cell == ueb::FACTORIAL || self.sign_at(i, PUNCTUATION).is_some() {
				1
			} else if matches!(self.close_at(i), Some((Close::Bracket(sign), _)) if sign.print != sym::CLOSE_ANGLE)
				|| ((cell == ueb::CAPITAL || cell == ueb::GRADE1) && self.at(i + 1, ueb::TERMINATOR))
			{
				2
			} else {
				return false;
			};
		}
	}

	/// Reports the letters from `start` to `end` if they stand alone and are a word in contracted braille.
	pub(super) fn check_alone(&mut self, start: usize, end: usize, only_brackets: bool, grade1: bool) {
		if grade1 || !only_brackets || !self.alone_after(end) {
			return;
		}
		let letters = self.letters_at(start, end);
		if misreading(&letters) != Misreading::None {
			let message = format!(
				"read as {}, but standing alone without a grade 1 indicator {letters} is a word (RUEB 5.7)",
				if letters.len() == 1 { "a letter" } else { "letters" },
				letters = quote(letters)
			);
			self.sink.diag(DiagnosticCode::MissingIndicator, self.span(start, end), message);
		}
	}

	/// Reads the letters at `pos`.
	pub(super) fn letters(&mut self, items: &mut Vec<Node>, one: bool) {
		let start = self.pos;
		let end = if one { start + 1 } else { self.letters_end(start) };
		let after_letter = self.letter_end == Some(start);
		let only_brackets = self.only_brackets;
		let grade1 = self.begin_symbol();
		let text = self.letters_at(start, end);
		let name = FUNCTION_NAMES.iter().find(|name| **name == text);
		if let (Some(name), Capitals::Off) = (name, self.capitals) {
			let node = self.function_name(name, end - start);
			if after_letter {
				let diagnostic = Diagnostic::new(
					DiagnosticCode::AmbiguousSymbol,
					self.sink.span(node.id),
					format!(
						"read as the function name {name}, though there is no space before it (GTM 9.3.3)",
						name = quote(name)
					),
				)
				.with_alternatives(&["letters side by side"])
				.with_node(node.id);
				self.sink.diag_full(diagnostic);
			}
			items.push(node);
			return;
		}
		self.check_alone(start, end, only_brackets, grade1);
		for i in start..end {
			let Some(letter) = self.cell(i).and_then(cell_letter) else { break };
			let letter = if self.capitals == Capitals::Off { letter } else { letter.to_ascii_uppercase() };
			items.push(self.letter(1, letter, "letter"));
		}
		self.letter_end = Some(end);
		// GTM 9.3 puts a space between a function name and a letter. Without one, it cannot be told that a name was meant.
		let partly = FUNCTION_NAMES.iter().any(|name| text.starts_with(name) || text.ends_with(name));
		if partly && self.capitals == Capitals::Off {
			let message = format!("{text} is read as letters side by side", text = quote(text));
			let diagnostic = Diagnostic::new(DiagnosticCode::AmbiguousSymbol, self.span(start, end), message)
				.with_alternatives(&["a function name and letters, with the space between them left out"]);
			self.sink.diag_full(diagnostic);
		}
	}

	/// Reads a Greek letter whose dots 4-6 are `prefix - 1` cells from `pos`.
	pub(super) fn greek(&mut self, prefix: usize, capital: bool) -> Node {
		let cell = self.cell(self.pos + prefix);
		let capital = capital || self.capitals != Capitals::Off;
		let Some(letter) = cell.and_then(|c| cell_greek(c, capital)) else { return self.unsupported() };
		let after_letter = self.letter_end == Some(self.pos);
		let grade1 = self.begin_symbol();
		let node = self.letter(prefix + 1, letter, "Greek letter");
		if after_letter && !capital && cell.is_some_and(ueb::is_final_groupsign) {
			let contraction = match cell.map(Cell::to_ascii) {
				Some('D') => "ound",
				Some('E') => "ance",
				Some('N') => "sion",
				Some('S') => "less",
				_ => "ount",
			};
			self.needs_grade1(grade1, self.sink.span(node.id), "a Greek letter", contraction);
		}
		node
	}

	/// Reads what begins with dot 6.
	pub(super) fn capital(&mut self, items: &mut Vec<Node>, owner: NodeId, one: bool) {
		let letter_at = |parser: &Self, i: usize| {
			parser.cell(i).and_then(cell_letter).is_some()
				|| (parser.at(i, ueb::DOTS46) && parser.cell(i + 1).and_then(|c| cell_greek(c, true)).is_some())
		};
		let count = (0..3).take_while(|&k| self.at(self.pos + k, ueb::CAPITAL)).count();
		if count > 1 && letter_at(self, self.pos + count) {
			let (mode, label) = if count == 2 {
				(Capitals::Word, "capitalised word indicator")
			} else {
				(Capitals::Passage, "capitalised passage indicator")
			};
			// The grade 1 indicator before it is for the letters.
			self.take(count, owner, Part::Extra, label);
			self.capitals = mode;
			if self.at(self.pos, ueb::DOTS46) {
				items.push(self.greek(1, true));
			} else {
				self.letters(items, one);
			}
			return;
		}
		// A single capital letter ends capitals mode (RUEB 8.4.2).
		if self.capitals == Capitals::Word {
			self.capitals = Capitals::Off;
		}
		if self.at(self.pos + 1, ueb::DOTS46) && letter_at(self, self.pos + 1) {
			items.push(self.greek(2, true));
			return;
		}
		let Some(letter) = self.cell(self.pos + 1).and_then(cell_letter) else {
			items.push(self.unsupported());
			return;
		};
		let start = self.pos + 1;
		let end = self.letters_end(start);
		let only_brackets = self.only_brackets;
		// `Sin` and the like, which the tree has no place for.
		let spelled = self.letters_at(start, end);
		let name = (is_function_name(&spelled).then_some((spelled.as_str(), end - start))).or_else(|| {
			let contracted = ueb::CONTRACTED_NAMES.iter().find(|(_, braille)| {
				!self.in_grade1()
					&& self.matches(start, braille)
					&& self.cell(start + braille.len()).and_then(cell_letter).is_none()
			});
			contracted.map(|&(name, braille)| (name, braille.len()))
		});
		if let Some((name, count)) = name.filter(|_| !one) {
			let mut name = name.to_string();
			name[..1].make_ascii_uppercase();
			self.begin_symbol();
			let node = self.function_name(&name, count + 1);
			let message = format!("a function name with a capital, {name}, is not supported", name = quote(name));
			let span = self.sink.span(node.id);
			let diagnostic = Diagnostic::new(DiagnosticCode::UnsupportedConstruct, span, message).with_node(node.id);
			self.sink.diag_full(diagnostic);
			items.push(node);
			return;
		}
		// Capitals one by one are a run of letters too.
		let mut run_end = end;
		while only_brackets && self.at(run_end, ueb::CAPITAL) && self.cell(run_end + 1).and_then(cell_letter).is_some()
		{
			run_end = self.letters_end(run_end + 1);
		}
		let grade1 = self.begin_symbol();
		if only_brackets {
			self.check_alone(start, run_end, true, grade1);
		}
		items.push(self.letter(2, letter.to_ascii_uppercase(), "letter"));
		self.letter_end = Some(self.pos);
	}
}
