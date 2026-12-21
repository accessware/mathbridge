//! Words and abbreviations in UEB.
//!
//! GTM 1.7.6 prefers words "in their usual contracted form". Which contractions a word takes depends on how it is divided and pronounced (RUEB 10.7.3, 10.11), which its letters do not say, so this crate contracts only the words it has a form for (see [`crate::ueb::contractions`]). Every other word is spelled out, which is correct braille in grade 1 mode, as in the passages of GTM 1.7.5 (c), and wherever no contraction could be used, as in most units.

use super::{Kind, Linearizer, Token};
use crate::{
	braille::Cell,
	diag::quote,
	letters,
	map::Part,
	notations::ueb::contractions,
	symbols::{self as sym, OperatorClass, operator_class},
	tree::{Node, NodeKind},
	ueb::symbols::{self as ueb, BRACKETS, PUNCTUATION, sign_for},
	words::{ends_in_text, is_abbreviation, is_text, is_text_sign, not_written, numeral_length},
};

impl Linearizer {
	pub(super) fn text(&mut self, node: &Node, text: &str) {
		let other = not_written(text, true);
		if other.is_some() || !text.contains(|c: char| c.is_ascii_alphanumeric() || is_text_sign(c)) {
			let what = other.map_or_else(|| "no letters".to_string(), quote);
			self.unsupported(node, format!("the text {text} has {what} in it, and was left out", text = quote(text)));
			return;
		}
		let joined = std::mem::take(&mut self.joined);
		if !joined
			&& (text.starts_with(|c: char| c.is_ascii_alphanumeric() || matches!(c, '(' | '['))
				|| text.strip_prefix('-').is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit())))
			&& self.last().is_some_and(Kind::is_operand)
		{
			// `Δspeed` has no space in GTM 1.7.9.
			let delta = self.tokens.last().is_some_and(|t| {
				matches!(t.kind, Kind::Letter { greek: true, capital: true }) && t.cells == ueb::cells("d")
			});
			if !delta {
				self.space(node.id);
			}
		}
		let chars: Vec<char> = text.chars().collect();
		let mut i = 0;
		while i < chars.len() {
			let c = chars[i];
			let part = Part::Char(i as u32);
			if let Some(end) = self.contracted(node, &chars, i) {
				i = end;
				continue;
			}
			if c.is_ascii_digit() {
				let end = i + numeral_length(|k| chars.get(i + k).copied());
				let numeral: String = chars[i..end].iter().collect();
				self.digits(node, &numeral, i, true);
				i = end;
				continue;
			}
			i += 1;
			if sym::DEGREE.starts_with(c) {
				self.sign(Kind::Degree, &ueb::DEGREE, node.id, part);
				continue;
			}
			// The hyphen of `-5` is a minus sign.
			let before = i.checked_sub(2).map(|j| chars[j]);
			let minus = c == '-'
				&& chars.get(i).is_some_and(char::is_ascii_digit)
				&& !before.is_some_and(|c| c.is_ascii_alphanumeric());
			if minus || is_text_sign(c) {
				let from = self.tokens.len();
				self.operator(node, sym::canonical_operator(c.encode_utf8(&mut [0; 4])));
				for token in self.tokens[from..].iter_mut().filter(|token| token.part == Part::Atom) {
					token.part = part;
				}
				continue;
			}
			if let Some(letter) = letters::letter_spelling(c) {
				let kind = Kind::Letter { greek: false, capital: letter.capital };
				self.push(kind, vec![letter.cell], node.id, part, "text");
			} else if c == ' ' {
				let kind = Kind::Space;
				self.tokens.push(Token {
					kind,
					cells: vec![Cell::BLANK],
					node: node.id,
					part,
					label: "space",
					face: None,
				});
			} else if c == ',' {
				self.push(Kind::Comma, vec![ueb::COMMA], node.id, part, "comma");
			} else if let Some(sign) = sign_for(PUNCTUATION, c.encode_utf8(&mut [0; 4])) {
				self.sign(Kind::Punctuation, sign, node.id, part);
			} else if let Some(sign) = sign_for(BRACKETS, c.encode_utf8(&mut [0; 4])) {
				let kind = if matches!(c, '(' | '[') { Kind::OpenBracket } else { Kind::CloseBracket };
				self.sign(kind, sign, node.id, part);
			} else if c == '-' {
				self.push(Kind::Hyphen, vec![ueb::HYPHEN], node.id, part, "hyphen");
			} else {
				self.push(Kind::Symbol, vec![ueb::TERMINATOR], node.id, part, "apostrophe");
			}
		}
	}

	/// Writes the word that begins at `chars[i]` contracted, if it has a contracted form and may have it here, and says where it ends.
	fn contracted(&mut self, node: &Node, chars: &[char], i: usize) -> Option<usize> {
		let letter = |j: usize| chars.get(j).is_some_and(char::is_ascii_alphabetic);
		if !self.baseline || !letter(i) || (i > 0 && letter(i - 1)) {
			return None;
		}
		let end = (i..chars.len()).find(|&j| !letter(j)).unwrap_or(chars.len());
		let word: String = chars[i..end].iter().collect();
		// `it's` and `don't` are contracted otherwise (RUEB 10.2.3), and the reader joins the words of `one-to-one` only where they are letters. The hyphen of `3-day` ends the grade 1 mode of the numeral (RUEB 6.5.4).
		let joined = |c: Option<&char>| matches!(c, Some('\'' | '-'));
		let before = i.checked_sub(1).and_then(|j| chars.get(j));
		let after_numeral = i == 1
			&& before == Some(&'-')
			&& matches!(
				self.tokens.as_slice(),
				[.., Token { kind: Kind::Digit, .. }, Token { kind: Kind::Hyphen, .. }]
			);
		// RUEB 6.5.3: no contraction comes after a digit in its word. One before a digit would not be read back.
		let digit = |c: Option<&char>| c.is_some_and(char::is_ascii_digit);
		if digit(before)
			|| digit(chars.get(end))
			|| (joined(before) && !after_numeral)
			|| joined(chars.get(end))
			|| !word.bytes().all(|b| b.is_ascii_lowercase())
		{
			return None;
		}
		let begins = match before {
			None => self.last().is_none_or(|k| matches!(k, Kind::Space | Kind::OpenBracket | Kind::OpenQuote)),
			Some(&c) => matches!(c, ' ' | '(' | '['),
		};
		let form = contractions::form(&word, begins)?;
		let mut at = i;
		for piece in contractions::pieces(form) {
			let kind = Kind::Contracted(piece.letters);
			self.push(kind, ueb::cells(piece.braille), node.id, Part::Char(at as u32), "text");
			at += piece.letters.len();
		}
		Some(end)
	}
}

/// True if `unit` is the unit of `quantity`. GTM 3.1.5 (2018): signs of operation may be spaced in "an expression which includes spaces between quantities and their units". In its examples those straight after a unit are, so they are here.
pub(super) fn is_unit(quantity: &Node, unit: &Node) -> bool {
	let text = match &unit.kind {
		NodeKind::Scripts { base, .. } => &base.kind,
		kind => kind,
	};
	let NodeKind::Text(text) = text else { return false };
	match &quantity.kind {
		NodeKind::Number(_) | NodeKind::Fraction { .. } => true,
		NodeKind::Operator(op) if op != sym::BLANK && op != sym::QUESTION => false,
		_ => !ends_in_text(quantity) && is_abbreviation(text.trim_end_matches([',', ';', ':', '?'])),
	}
}

/// True if `op` is spaced by GTM 3.1.5. Its examples do not have the slash of `km/h`, which GTM 2.10 leaves unspaced, or a dot between two units.
pub(super) fn may_be_spaced(op: &str) -> bool {
	matches!(operator_class(op), OperatorClass::Operation | OperatorClass::Sign)
		&& !matches!(op, sym::SLASH | sym::DOT | sym::BAR)
}

/// True if `node` is text of more than one character, which is more than one item.
pub(super) fn is_long_text(node: &Node) -> bool {
	is_text(node) && !matches!(&node.kind, NodeKind::Text(text) if is_one_letter(text))
}

pub(super) fn is_one_letter(text: &str) -> bool {
	text.len() == 1 && text.bytes().all(|b| b.is_ascii_alphabetic())
}

/// True if the letters of a word, in lower case, could be contracted, so that spelling them out calls for grade 1 mode. It says so too often and not too seldom: an indicator that is not needed is correct (RUEB 5.10).
pub(super) fn could_be_contracted(word: &str, before_mark: bool) -> bool {
	let inside = |part: &str, from: usize, to_end: bool| {
		word.match_indices(part).any(|(i, _)| i >= from && (to_end || i + part.len() < word.len()))
	};
	if before_mark && ueb::LOWER_WORDSIGNS.contains(&word) {
		// RUEB 10.12.2 prints `1 in.` so.
		return false;
	}
	ueb::WORDSIGNS.contains(&word)
		|| ueb::LOWER_WORDSIGNS.contains(&word)
		|| ueb::GROUPSIGNS.iter().any(|part| word.contains(part))
		|| ueb::MIDDLE_GROUPSIGNS.iter().any(|part| inside(part, 1, false))
		|| ueb::FIRST_GROUPSIGNS.iter().any(|part| word.len() > part.len() && word.starts_with(part))
		|| ueb::FINAL_GROUPSIGNS.iter().any(|part| inside(part, 1, true))
}
