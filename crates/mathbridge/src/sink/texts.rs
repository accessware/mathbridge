//! Notation inside a text: units such as `m/s`, `kg·m`, and `m²`, chemical formulas such as `H₂O`, and numerals such as the one in `for 2 days`.
//!
//! Braille writes none of these as letters. It has no slash inside a word: GTM 2.10 writes `km/h` as a unit, the slash, and a unit, and Nemeth Examples 4-15, 20-46, and 20-48 write `mi/h`, `joule/sec`, and `mi/hr` the same way. And it writes a numeral with its indicator, among words as elsewhere. So a text with one of them in it is divided, and each is what it would be outside of the text: `\text{for 2 days}` is `\text{for }2\text{ days}`, `\text{1st}` is `1\text{st}`, `\text{3-day}` is `3\text{-day}`, `\text{10-20}` is `10\text{-}20`, `\text{m²}` is `\text{m}^2`, and `\text{H₂O}` is `\mathrm{H_2O}`. That is done here, for every notation, so that the tree is the same whichever one the text came from. Print shows the two the same.
//!
//! What would not look the same in print is left as it is: letters and digits side by side, as in `x2`, two numerals side by side, and a numeral next to something outside of the text that it would run into. So is a slash in prose, as in `\text{if a/b then}`.

use std::collections::HashMap;

use super::Sink;
use crate::{
	characters::{fraction_char, script_char, script_run},
	map::Part,
	symbols::{HYPHEN, SLASH, canonical_operator, is_sign_identifier},
	text::Span,
	tree::{Node, NodeId, NodeKind},
	words::is_ordinal_ending,
};

/// What a piece of a text is.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
	/// Words, or a unit.
	Words,
	/// A letter of a formula.
	Letter,
	Numeral,
	/// A fraction that is one character.
	Fraction,
	/// A sign or a mark of punctuation.
	Sign,
	/// The hyphen between two numerals.
	Hyphen,
}

/// A piece of a text. Places are in characters, from the first up to the one after the last.
#[derive(Clone, Copy, Debug)]
struct Piece {
	kind: Kind,
	at: (usize, usize),
	/// Where the characters are that are a subscript and a superscript on it. The first is before the second or after it.
	sub: Option<(usize, usize)>,
	sup: Option<(usize, usize)>,
}

impl Piece {
	fn new(kind: Kind, from: usize, to: usize) -> Self {
		Piece { kind, at: (from, to), sub: None, sup: None }
	}

	fn is_scripted(&self) -> bool {
		self.sub.is_some() || self.sup.is_some()
	}

	/// Where it ends, with what is on it.
	fn end(&self) -> usize {
		[Some(self.at), self.sub, self.sup].into_iter().flatten().map(|(_, to)| to).max().unwrap_or(self.at.1)
	}

	/// Whether it is digits, so that it would run into a numeral beside it.
	fn is_numeric(&self) -> bool {
		matches!(self.kind, Kind::Numeral | Kind::Fraction)
	}

	/// This piece, `by` characters further on.
	fn moved(self, by: usize) -> Self {
		let on = |(from, to): (usize, usize)| (from + by, to + by);
		Piece { at: on(self.at), sub: self.sub.map(on), sup: self.sup.map(on), ..self }
	}
}

impl Sink<'_> {
	/// Divides the texts in `root` and below it that have notation in them, where each is an item of a row or the base of one.
	pub(super) fn split_texts(&mut self, root: &mut Node) {
		let mut any = false;
		root.walk(&mut |node| any |= is_divided(node));
		if any {
			// Dividing gives segments to other nodes, but moves none, so where each one is stays the same.
			let by_node = self.segments_by_node();
			self.split_texts_in(root, 1, &by_node);
		}
	}

	/// [`Sink::split_texts`] for `node`, which is the `level`th from the root down.
	fn split_texts_in(&mut self, node: &mut Node, level: usize, by_node: &HashMap<NodeId, Vec<usize>>) {
		for child in node.children_mut() {
			self.split_texts_in(child, level + 1, by_node);
		}
		let NodeKind::Row(items) = &mut node.kind else { return };
		if !items.iter().any(is_divided) {
			return;
		}
		// A unit with a script is three levels: the scripts, the row of the script, and what is in that. On the scripts of a text that has some already, it is one more.
		let fits = level + 4 <= self.max_height;
		let mut rest = std::mem::take(items).into_iter().peekable();
		while let Some(mut item) = rest.next() {
			let (text, scripted) = match &mut item.kind {
				NodeKind::Text(text) => (text, false),
				NodeKind::Scripts { base, .. } if matches!(base.kind, NodeKind::Text(_)) => match &mut base.kind {
					NodeKind::Text(text) => (text, true),
					_ => unreachable!(),
				},
				_ => {
					items.push(item);
					continue;
				}
			};
			// What is next to a script is not next to the text.
			let after = if scripted { None } else { rest.peek() };
			let pieces = pieces_in(text)
				.filter(|pieces| {
					fits || !pieces.iter().any(|piece| piece.is_scripted() || piece.kind == Kind::Fraction)
				})
				.filter(|pieces| !runs_into(pieces, items.last(), after));
			let Some(pieces) = pieces else {
				items.push(item);
				continue;
			};
			let text = std::mem::take(text);
			match &mut item.kind {
				NodeKind::Scripts { base, sub, sup, .. } => {
					let mut nodes = self.pieces(base.id, text, &pieces, by_node);
					// What a script is on is the last piece: the square in `m/s^2` is on the seconds.
					let mut last = nodes.pop().expect("there is always a piece");
					let start = self.span(last.id).start;
					// A unit with a subscript takes a superscript from outside, and the other way round.
					if let NodeKind::Scripts { base: inner, sub: own_sub, sup: own_sup, .. } = &mut last.kind
						&& (own_sub.is_none() || sub.is_none())
						&& (own_sup.is_none() || sup.is_none())
					{
						*sub = sub.take().or(own_sub.take());
						*sup = sup.take().or(own_sup.take());
						let empty = Node { id: inner.id, kind: NodeKind::Row(Vec::new()) };
						last = std::mem::replace(&mut **inner, empty);
					}
					**base = last;
					items.extend(nodes);
					// If the text could not be divided, all of it is still there.
					let id = item.id.0 as usize;
					self.spans[id].start = self.spans[id].start.max(start);
					items.push(item);
				}
				_ => items.extend(self.pieces(item.id, text, &pieces, by_node)),
			}
		}
	}

	/// The text `text` of node `id`, as the nodes of its `pieces`. The first keeps `id`, and each takes the segments of its own characters. If one of the characters that is no letter has no segment of its own, the text is kept whole.
	fn pieces(
		&mut self,
		id: NodeId,
		text: String,
		pieces: &[Piece],
		by_node: &HashMap<NodeId, Vec<usize>>,
	) -> Vec<Node> {
		let whole = self.span(id);
		let own: &[usize] = by_node.get(&id).map_or(&[], Vec::as_slice);
		// Where the segment of each character is that has one.
		let places: HashMap<usize, usize> = own
			.iter()
			.filter_map(|&at| match self.segments[at].part {
				Part::Char(k) => Some((k as usize, at)),
				_ => None,
			})
			.collect();
		let has_places = |piece: &Piece| {
			let mut needed =
				if piece.kind == Kind::Words { piece.at.1 - 1..piece.end() } else { piece.at.0..piece.end() };
			places.contains_key(&piece.at.0) && needed.all(|k| places.contains_key(&k))
		};
		if !pieces.iter().all(has_places) {
			return vec![self.node_with(id, NodeKind::Text(text), whole)];
		}
		let chars: Vec<char> = text.chars().collect();
		let ids: Vec<NodeId> = (0..pieces.len()).map(|n| if n == 0 { id } else { self.fresh() }).collect();
		let span_of = |sink: &Self, k: usize| sink.segments[places[&k]].span;
		// Where in the source each piece ends.
		let ends: Vec<usize> = pieces.iter().map(|piece| span_of(self, piece.end() - 1).end).collect();
		for &at in own {
			let segment = &mut self.segments[at];
			if let Part::Char(k) = segment.part {
				let k = k as usize;
				let n = pieces.partition_point(|piece| piece.end() <= k).min(pieces.len() - 1);
				segment.node = ids[n];
				(segment.part, segment.label) = match pieces[n].kind {
					Kind::Words => (Part::Char(char_index(k.saturating_sub(pieces[n].at.0))), segment.label),
					Kind::Numeral => (Part::Char(char_index(k.saturating_sub(pieces[n].at.0))), "digit"),
					Kind::Letter => (Part::Atom, "letter"),
					Kind::Hyphen => (Part::Atom, "hyphen"),
					Kind::Sign | Kind::Fraction => (Part::Atom, "sign"),
				};
			} else {
				segment.node = ids[ends[..ends.len() - 1].partition_point(|&end| end <= segment.span.start)];
			}
		}
		let mut nodes = Vec::with_capacity(pieces.len());
		for (n, piece) in pieces.iter().enumerate() {
			let start = if n == 0 { whole.start } else { span_of(self, piece.at.0).start };
			let end = if n + 1 == pieces.len() { whole.end } else { ends[n] };
			let written: String = chars[piece.at.0..piece.at.1].iter().collect();
			let own_end = if piece.is_scripted() { span_of(self, piece.at.1 - 1).end } else { end };
			let span = Span::new(start, own_end);
			let kind = match piece.kind {
				Kind::Words => NodeKind::Text(written),
				Kind::Letter => NodeKind::Identifier(written),
				Kind::Numeral => NodeKind::Number(written),
				Kind::Sign => {
					let sign = canonical_operator(&written).to_string();
					if is_sign_identifier(&sign) { NodeKind::Identifier(sign) } else { NodeKind::Operator(sign) }
				}
				Kind::Hyphen => NodeKind::Operator(HYPHEN.to_string()),
				Kind::Fraction => {
					let place = places[&piece.at.0];
					let at = self.segments[place].span;
					let mark = self.mark();
					let node = self.fraction_char(Some(ids[n]), chars[piece.at.0], at, 0);
					self.replace_segments(mark, [place]);
					nodes.extend(node);
					continue;
				}
			};
			let mut node = self.node_with(ids[n], kind, span);
			if piece.is_scripted() {
				let mut row = |place: Option<(usize, usize)>| {
					place.map(|(from, to)| {
						let of: Vec<(Span, char)> = (from..to).map(|k| (span_of(self, k), chars[k])).collect();
						let mark = self.mark();
						let row = self.script_row(&of, None);
						self.replace_segments(mark, (from..to).map(|k| places[&k]));
						Box::new(row)
					})
				};
				let (sub, sup) = (row(piece.sub), row(piece.sup));
				let kind = NodeKind::Scripts { base: Box::new(node), sub, sup, open: None };
				node = self.node(kind, Span::new(start, end));
			}
			nodes.push(node);
		}
		nodes
	}

	/// Puts the segments from `mark` on in place of those at `places`, which are of the same text.
	fn replace_segments(&mut self, mark: usize, places: impl IntoIterator<Item = usize>) {
		let new = self.segments.split_off(mark);
		for (place, segment) in places.into_iter().zip(new) {
			self.segments[place] = segment;
		}
	}
}

/// Whether `node` is a text that has notation in it, or has one as the base of its scripts.
fn is_divided(node: &Node) -> bool {
	match &node.kind {
		NodeKind::Text(text) => pieces_in(text).is_some(),
		NodeKind::Scripts { base, .. } => matches!(&base.kind, NodeKind::Text(text) if pieces_in(text).is_some()),
		_ => false,
	}
}

/// Whether a numeral that `pieces` begin or end with would run into what is `before` or `after` the text, which the spaces of the text keep apart from it in print: `\text{Step 1 }x` is not `1x`.
fn runs_into(pieces: &[Piece], before: Option<&Node>, after: Option<&Node>) -> bool {
	let apart =
		|node: Option<&Node>| node.is_none_or(|node| matches!(node.kind, NodeKind::Text(_) | NodeKind::Operator(_)));
	// A point before a digit is a decimal point.
	let point = matches!(before.map(|node| &node.kind), Some(NodeKind::Operator(op)) if op == ".");
	let is_words = |piece: Option<&Piece>| {
		piece.is_none_or(|piece| matches!(piece.kind, Kind::Words | Kind::Letter | Kind::Hyphen))
	};
	(!is_words(pieces.first()) && (point || !apart(before)))
		|| (pieces.last().is_some_and(Piece::is_numeric) && !apart(after))
}

/// The pieces of `text`, if there is notation in it: anything but words.
fn pieces_in(text: &str) -> Option<Vec<Piece>> {
	if text == "-" {
		return Some(vec![Piece::new(Kind::Hyphen, 0, 1)]);
	}
	let marks =
		|c: char| c.is_ascii_digit() || is_unit_sign(c) || script_char(c).is_some() || fraction_char(c).is_some();
	if !text.contains(marks) {
		return None;
	}
	let chars: Vec<char> = text.chars().collect();
	let is_one_word = !chars.iter().any(|c| c.is_whitespace());
	let mut pieces: Vec<Piece> = Vec::new();
	let mut found = false;
	let mut from = 0;
	while from < chars.len() {
		if chars[from].is_whitespace() {
			from += 1;
			continue;
		}
		let to = from + chars[from..].iter().take_while(|c| !c.is_whitespace()).count();
		let word = &chars[from..to];
		let after_numeral = pieces.last().is_some_and(Piece::is_numeric);
		// A slash in prose is only between units after a numeral, as in `at 60 km/h`.
		let slash = is_one_word || after_numeral;
		let parts = numeral_in(word).or_else(|| compound_in(word)).or_else(|| units_in(word, slash)).or_else(|| {
			// A mark of punctuation after a unit, which it is not a part of.
			let (last, unit) = word.split_last()?;
			let mut parts = units_in(unit, slash).filter(|_| is_punctuation(*last))?;
			parts.push(Piece::new(Kind::Sign, unit.len(), word.len()));
			Some(parts)
		});
		if parts.is_none() && !word.iter().any(|c| c.is_alphanumeric()) {
			// A sign among words, as in `2 - 3 days`. What it is there is not known.
			return None;
		}
		found |= parts.is_some();
		for part in parts.unwrap_or_else(|| vec![Piece::new(Kind::Words, 0, word.len())]) {
			let part = part.moved(from);
			match pieces.last_mut() {
				// Words side by side are one text.
				Some(last) if last.kind == Kind::Words && !last.is_scripted() && part.kind == Kind::Words => {
					last.at.1 = part.at.1;
					(last.sub, last.sup) = (part.sub, part.sup);
				}
				// A numeral would run into one before it, and a point would be a decimal point. `1 ½` is `1½`.
				Some(last) if part.is_numeric() && part.at.0 == from => {
					let point = last.kind == Kind::Sign && !matches!(chars[last.at.0], ',' | ';' | '?');
					let mixed = last.kind == Kind::Numeral && !last.is_scripted() && part.kind == Kind::Fraction;
					if point
						|| (last.kind != Kind::Words && last.kind != Kind::Sign && !mixed)
						|| last.kind == Kind::Words && last.is_scripted()
					{
						return None;
					}
					pieces.push(part);
				}
				_ => pieces.push(part),
			}
		}
		from = to;
	}
	found.then_some(pieces)
}

/// The signs that stand between units.
fn is_unit_sign(c: char) -> bool {
	matches!(c, '/' | '\u{B7}' | '\u{22C5}')
}

fn is_punctuation(c: char) -> bool {
	matches!(c, ',' | ';' | ':' | '.' | '?')
}

/// The pieces of `word`, if it is a numeral: `12`, `1,500.5`, `½`, `2½`, `10⁵`, `3/4`, `$5`, and `20%`, with or without a mark of punctuation after it. `x2` is not.
fn numeral_in(word: &[char]) -> Option<Vec<Piece>> {
	let mut pieces = Vec::new();
	let mut at = 0;
	if matches!(word.first(), Some('$' | '\u{20AC}' | '\u{A3}')) {
		pieces.push(Piece::new(Kind::Sign, 0, 1));
		at = 1;
	}
	let len = numeral_length(&word[at..]);
	let is_fraction = |at: usize| word.get(at).is_some_and(|&c| fraction_char(c).is_some());
	if len == 0 && !is_fraction(at) {
		return None;
	}
	if len > 0 {
		pieces.push(Piece::new(Kind::Numeral, at, at + len));
		at += len;
	}
	if is_fraction(at) {
		pieces.push(Piece::new(Kind::Fraction, at, at + 1));
		at += 1;
	} else if let Some((_, superscript)) = word.get(at).and_then(|&c| script_char(c)) {
		let to = at + script_run(word[at..].iter().copied());
		let numeral = pieces.last_mut()?;
		*(if superscript { &mut numeral.sup } else { &mut numeral.sub }) = Some((at, to));
		at = to;
	} else if word.get(at) == Some(&'/') {
		let below = numeral_length(&word[at + 1..]);
		if below == 0 {
			return None;
		}
		pieces.push(Piece::new(Kind::Sign, at, at + 1));
		pieces.push(Piece::new(Kind::Numeral, at + 1, at + 1 + below));
		at += 1 + below;
	}
	if word.get(at) == Some(&'%') {
		pieces.push(Piece::new(Kind::Sign, at, at + 1));
		at += 1;
	}
	if word.get(at).is_some_and(|&c| is_punctuation(c)) {
		pieces.push(Piece::new(Kind::Sign, at, at + 1));
		at += 1;
	}
	(at == word.len()).then_some(pieces)
}

/// The pieces of `word`, if it is a numeral and letters that are one word: `1st`, with the ending of an ordinal, or `3-day`, `type-2`, `1-to-1`, and `10-20`, with hyphens between them. A hyphen next to letters goes with them. A mark of punctuation may come after it.
fn compound_in(word: &[char]) -> Option<Vec<Piece>> {
	let body = word.len() - usize::from(word.last().is_some_and(|&c| is_punctuation(c)));
	let digits = numeral_length(&word[..body]);
	let text = |of: &[char]| of.iter().collect::<String>();
	if digits > 0 && body == digits + 2 && is_ordinal_ending(&text(&word[..digits]), &text(&word[digits..body])) {
		return Some(vec![Piece::new(Kind::Numeral, 0, digits), Piece::new(Kind::Words, digits, word.len())]);
	}
	let mut pieces: Vec<Piece> = Vec::new();
	let mut found = false;
	let mut from = 0;
	for part in word[..body].split(|&c| c == '-') {
		let to = from + part.len();
		// `80%` and `$5` are numerals here, and `80,` is not.
		let numeral = numeral_in(part).filter(|_| !part.last().is_some_and(|&c| is_punctuation(c)));
		if let Some(numeral) = numeral {
			match pieces.last_mut() {
				Some(last) if last.kind == Kind::Words => {
					// Only digits are one word with the letters before them.
					if numeral[0].kind != Kind::Numeral {
						return None;
					}
					last.at.1 = from;
				}
				Some(_) => pieces.push(Piece::new(Kind::Hyphen, from - 1, from)),
				None => {}
			}
			pieces.extend(numeral.into_iter().map(|piece| piece.moved(from)));
			found = true;
		} else if part.is_empty() || !part.iter().all(char::is_ascii_alphabetic) {
			return None;
		} else {
			match pieces.last_mut() {
				None => pieces.push(Piece::new(Kind::Words, from, to)),
				Some(last) if last.kind == Kind::Words => last.at.1 = to,
				Some(_) => pieces.push(Piece::new(Kind::Words, from - 1, to)),
			}
		}
		from = to + 1;
	}
	if !found || pieces.len() < 2 {
		return None;
	}
	if body < word.len() {
		match pieces.last_mut() {
			Some(last) if last.kind == Kind::Words => last.at.1 = word.len(),
			_ => pieces.push(Piece::new(Kind::Sign, body, word.len())),
		}
	}
	Some(pieces)
}

/// How many characters the numeral is that `word` begins with: digits, with commas before each group of three and a decimal point between digits.
fn numeral_length(word: &[char]) -> usize {
	let digits = |from: usize| word.iter().skip(from).take_while(|c| c.is_ascii_digit()).count();
	let mut len = digits(0);
	if (1..=3).contains(&len) {
		while word.get(len) == Some(&',') && digits(len + 1) == 3 {
			len += 4;
		}
	}
	if word.get(len) == Some(&'.') && digits(len + 1) > 0 {
		len += 1 + digits(len + 1);
	}
	len
}

/// The units in `chars`, which is one word, if a script is on one of them or a sign is between two: a dot, or a slash if that is one here (`slash`).
fn units_in(chars: &[char], slash: bool) -> Option<Vec<Piece>> {
	let is_sign = |c: char| is_unit_sign(c) && (slash || canonical_operator(c.encode_utf8(&mut [0; 4])) != SLASH);
	let has_script = chars.iter().any(|&c| script_char(c).is_some());
	// In `m²/s` the slash is between units wherever that is.
	let is_sign = |c: char| is_sign(c) || (has_script && is_unit_sign(c));
	if !has_script && !chars.iter().any(|&c| is_sign(c)) {
		return None;
	}
	let is_letter = |i: usize| chars.get(i).is_some_and(|&c| c.is_alphabetic() && script_char(c).is_none());
	let mut pieces = Vec::new();
	let mut from = 0;
	let mut i = 1;
	while i < chars.len() {
		let mut unit = Piece::new(Kind::Words, from, i);
		while let Some((_, superscript)) = chars.get(unit.end()).and_then(|&c| script_char(c))
			&& is_letter(i - 1)
		{
			let start = unit.end();
			let run = Some((start, start + script_run(chars[start..].iter().copied())));
			let slot = if superscript { &mut unit.sup } else { &mut unit.sub };
			if std::mem::replace(slot, run).is_some() {
				// Two of a kind are no script on a unit.
				return None;
			}
		}
		let end = unit.end();
		let is_joined = chars.get(end).is_some_and(|&c| is_sign(c))
			&& (unit.is_scripted() || is_letter(i - 1))
			&& is_letter(end + 1);
		if !is_joined && !unit.is_scripted() {
			i += 1;
			continue;
		}
		if !is_joined && end < chars.len() && !is_letter(end) {
			// Something that is not a unit, as in `m²!`.
			return None;
		}
		pieces.push(unit);
		if is_joined {
			pieces.push(Piece::new(Kind::Sign, end, end + 1));
		}
		from = end + usize::from(is_joined);
		i = from + 1;
	}
	if pieces.is_empty() {
		return None;
	}
	if from < chars.len() {
		pieces.push(Piece::new(Kind::Words, from, chars.len()));
	}
	if is_formula(chars, &pieces) {
		return Some(pieces.into_iter().flat_map(letters_of).collect());
	}
	// Two words side by side would have a space between them, as `m²` and `s` in `m²s`.
	let side_by_side = pieces.windows(2).any(|pair| pair.iter().all(|piece| piece.kind == Kind::Words));
	(!side_by_side).then_some(pieces)
}

/// Whether `pieces` are a chemical formula: symbols of elements, a capital letter perhaps with a small one after it, that have a subscript somewhere, or a charge. `Pa²` is a unit.
fn is_formula(chars: &[char], pieces: &[Piece]) -> bool {
	let is_symbols = |piece: &Piece| {
		let letters = &chars[piece.at.0..piece.at.1];
		piece.kind == Kind::Words
			&& letters.first().is_some_and(char::is_ascii_uppercase)
			&& letters.iter().all(char::is_ascii_alphabetic)
			&& !letters.windows(2).any(|pair| pair.iter().all(char::is_ascii_lowercase))
	};
	let is_charge =
		|(from, to): (usize, usize)| chars[from..to].iter().any(|&c| matches!(script_char(c), Some(('+' | '-', _))));
	pieces.iter().all(is_symbols) && pieces.iter().any(|piece| piece.sub.is_some() || piece.sup.is_some_and(is_charge))
}

/// The letters of `piece`, which is a part of a formula, each on its own. The last has the scripts.
fn letters_of(piece: Piece) -> Vec<Piece> {
	let (from, to) = piece.at;
	let mut letters: Vec<Piece> = (from..to - 1).map(|k| Piece::new(Kind::Letter, k, k + 1)).collect();
	letters.push(Piece { kind: Kind::Letter, at: (to - 1, to), ..piece });
	letters
}

#[allow(clippy::cast_possible_truncation, reason = "a text is far shorter than 4 GB")]
fn char_index(i: usize) -> u32 {
	i as u32
}
