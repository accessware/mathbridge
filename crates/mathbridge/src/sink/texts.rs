//! Notation inside a text: units such as `m/s`, `kg·m`, and `m²`, chemical formulas such as `H₂O`, and numerals such as the one in `for 2 days`.
//!
//! Braille writes none of these as letters. It has no slash inside a word: GTM 2.10 writes `km/h` as a unit, the slash, and a unit, and Nemeth Examples 4-15, 20-46, and 20-48 write `mi/h`, `joule/sec`, and `mi/hr` the same way. And it writes a numeral with its indicator, among words as elsewhere. So a text with one of them in it is divided, and each is what it would be outside of the text: `\text{for 2 days}` is `\text{for }2\text{ days}`, `\text{1st}` is `1\text{st}`, `\text{3-day}` is `3\text{-day}`, `\text{10-20}` is `10\text{-}20`, `\text{x2}` is `\mathrm{x2}`, `\text{20yr}` is `20\text{ yr}`, `\text{m²}` is `\text{m}^2`, `\text{H₂O}` is `\mathrm{H_2O}`, `\text{20°}` is `20^\circ`, and `\text{(so)}` is `(\text{so})`. That is done here, for every notation, so that the tree is the same whichever one the text came from. Print shows the two the same, and the writers of print put units with a slash between them, such as `km/h`, in one text again: see [`words::in_one_text`].
//!
//! What would not look the same in print is left as it is: longer words with a digit in them, such as `version2`, two numerals side by side, a numeral next to something outside of the text that it would run into, and brackets after an operand, as in `x\text{ (if so)}`, which would be what is multiplied or what a function applies to. So is a slash in prose, as in `\text{if a/b then}`.

use std::collections::HashMap;

use super::Sink;
use crate::{
	characters::{fraction_char, script_char, script_run},
	map::Part,
	symbols::{HYPHEN, MODULO, SLASH, canonical_operator, is_function_name, is_sign_identifier},
	text::Span,
	tree::{Node, NodeId, NodeKind},
	words::{self, is_ordinal_ending, is_text_sign, is_unit_of_numeral},
};

/// `°` DEGREE SIGN.
const DEGREE_SIGN: char = '\u{B0}';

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
	/// A sign of operation or comparison.
	Operation,
	/// The hyphen between two numerals.
	Hyphen,
	/// The `mod` of `(mod 7)`.
	Mod,
	/// A bracket at the beginning of a word.
	Open,
	/// A bracket at the end of a word.
	Close,
}

/// A piece of a text. Places are in characters, from the first up to the one after the last.
#[derive(Clone, Copy, Debug)]
struct Piece {
	kind: Kind,
	at: (usize, usize),
	/// Where the characters are that are a subscript and a superscript on it. The first is before the second or after it.
	sub: Option<(usize, usize)>,
	sup: Option<(usize, usize)>,
	/// Whether it is a square bracket.
	square: bool,
	/// Whether it is a sign that can be before a single thing, such as a minus sign.
	unary: bool,
}

impl Piece {
	fn new(kind: Kind, from: usize, to: usize) -> Self {
		Piece { kind, at: (from, to), sub: None, sup: None, square: false, unary: false }
	}

	fn bracket(kind: Kind, at: usize, c: char) -> Self {
		Piece { square: matches!(c, '[' | ']'), ..Self::new(kind, at, at + 1) }
	}

	fn is_scripted(&self) -> bool {
		self.sub.is_some() || self.sup.is_some()
	}

	/// Where it ends, with what is on it.
	fn end(&self) -> usize {
		[Some(self.at), self.sub, self.sup].into_iter().flatten().map(|(_, to)| to).max().unwrap_or(self.at.1)
	}

	/// Whether it is digits, so that it would run into a numeral beside it.
	fn is_bracket(&self) -> bool {
		matches!(self.kind, Kind::Open | Kind::Close)
	}

	/// What it is to a text after it.
	fn side(&self) -> Side {
		match self.kind {
			Kind::Words | Kind::Sign | Kind::Operation | Kind::Hyphen | Kind::Mod => Side::Apart,
			Kind::Open => Side::Opening,
			_ => Side::Operand,
		}
	}

	fn is_numeric(&self) -> bool {
		matches!(self.kind, Kind::Numeral | Kind::Fraction)
	}

	/// This piece, `by` characters further on.
	fn moved(self, by: usize) -> Self {
		let on = |(from, to): (usize, usize)| (from + by, to + by);
		Piece { at: on(self.at), sub: self.sub.map(on), sup: self.sup.map(on), ..self }
	}
}

/// What a text is divided into, and where the segment of each of its characters is that has one.
struct Division {
	pieces: Vec<Piece>,
	places: HashMap<usize, usize>,
}

/// The items of a row that is being divided, inside the brackets that are open.
struct Items {
	items: Vec<Node>,
	open: Vec<Group>,
}

/// A bracket of a text whose other one is still to come.
struct Group {
	id: NodeId,
	open: String,
	span: Span,
	/// The items before it.
	before: Vec<Node>,
}

/// What is next to a text.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
	/// Something that a numeral or a bracket does not run into.
	Apart,
	/// A point, which before a digit is a decimal point.
	Point,
	/// A bracket that opens.
	Opening,
	Operand,
}

fn side(node: &Node) -> Side {
	match &node.kind {
		NodeKind::Operator(op) if op == "." => Side::Point,
		NodeKind::Text(_) | NodeKind::Operator(_) => Side::Apart,
		_ => Side::Operand,
	}
}

/// How many brackets are open at once in `pieces`, or `None` if they are not in pairs.
fn deepest_bracket<'a>(pieces: impl IntoIterator<Item = &'a Piece>) -> Option<usize> {
	let mut open = Vec::new();
	let mut deepest = 0;
	for piece in pieces {
		match (piece.kind, piece.square) {
			(Kind::Open, square) => open.push(square),
			(Kind::Close, square) if open.pop() != Some(square) => return None,
			_ => {}
		}
		deepest = deepest.max(open.len());
	}
	open.is_empty().then_some(deepest)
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
		// A text with something over or under it is divided as one in a row would be, so that `\overline{\text{km/h}}` is over all three. The row goes again if it has one item.
		if let NodeKind::Modified { base, .. } = &mut node.kind
			&& is_divided(base)
		{
			let span = self.span(base.id);
			let text = std::mem::replace(&mut **base, Node { id: NodeId(0), kind: NodeKind::Row(Vec::new()) });
			**base = self.node(NodeKind::Row(vec![text]), span);
		}
		for child in node.children_mut() {
			self.split_texts_in(child, level + 1, by_node);
		}
		if let NodeKind::Row(items) = &mut node.kind
			&& items.iter().any(is_divided)
		{
			let divisions = self.divisions(items, level, by_node);
			let mut row = Items { items: Vec::with_capacity(items.len()), open: Vec::new() };
			for (item, division) in std::mem::take(items).into_iter().zip(divisions) {
				match division {
					Some(division) => self.divide(item, division, &mut row, by_node),
					None => row.items.push(item),
				}
			}
			debug_assert!(row.open.is_empty(), "a bracket in a text has no other");
			*items = row.items;
		}
		if let NodeKind::Scripts { base, .. } | NodeKind::Modified { base, .. } = &mut node.kind {
			self.unwrap_base(base, by_node);
		}
		self.measure(node);
	}

	/// Puts the one item of `base` in its place, if it is a row with one: brackets in two texts are one group with what is between them. A base is never such a row.
	fn unwrap_base(&mut self, base: &mut Node, by_node: &HashMap<NodeId, Vec<usize>>) {
		if let NodeKind::Row(items) = &mut base.kind
			&& items.len() == 1
		{
			let item = items.pop().expect("one item");
			for &at in by_node.get(&base.id).into_iter().flatten() {
				self.segments[at].node = item.id;
			}
			*base = item;
		}
	}

	/// How each of `items`, a row that is the `level`th node from the root down, is divided, if it is.
	fn divisions(&self, items: &[Node], level: usize, by_node: &HashMap<NodeId, Vec<usize>>) -> Vec<Option<Division>> {
		// A unit with a script is three levels: the scripts, the row of the script, and what is in that. On the scripts of a text that has some already, it is one more.
		let fits = level + 4 <= self.max_height;
		let mut divisions: Vec<Option<Division>> = Vec::with_capacity(items.len());
		for (i, item) in items.iter().enumerate() {
			let (base, scripted) = match &item.kind {
				NodeKind::Scripts { base, .. } => (&**base, true),
				_ => (item, false),
			};
			let NodeKind::Text(text) = &base.kind else {
				divisions.push(None);
				continue;
			};
			let before = i.checked_sub(1).map(|j| match &divisions[j] {
				Some(Division { pieces, .. }) => pieces.last().map_or(Side::Operand, Piece::side),
				None => side(&items[j]),
			});
			// What is next to a script is not next to the text.
			let after = if scripted { None } else { items.get(i + 1).map(side) };
			let division = pieces_in(text)
				.filter(|pieces| {
					fits || !pieces.iter().any(|piece| piece.is_scripted() || piece.kind == Kind::Fraction)
				})
				// The script is on the bracket, and would be on the whole group, or on nothing.
				.filter(|pieces| !scripted || !pieces.last().is_some_and(Piece::is_bracket))
				.filter(|pieces| !runs_into(pieces, before, after))
				.and_then(|pieces| self.division(base.id, pieces, by_node));
			divisions.push(division);
		}
		self.pair_brackets(items, &mut divisions, level);
		divisions
	}

	/// Keeps whole the texts in `divisions` with a bracket that has no other. The two can be in different texts, as in `\text{(if }x\text{)}`, but where one in the row has no other, only those in the same text are a pair.
	fn pair_brackets(&self, items: &[Node], divisions: &mut [Option<Division>], level: usize) {
		let brackets = |division: &Division| division.pieces.iter().any(Piece::is_bracket);
		if !divisions.iter().flatten().any(brackets) {
			return;
		}
		// A group is two levels: itself, and the row in it. The scripts of a unit are three, and one more on those of a text.
		let tallest = items.iter().map(|item| self.height(item)).fold(4, usize::max);
		let fits = |deepest: usize| level + 2 * deepest + tallest <= self.max_height;
		let all = divisions.iter().flatten().flat_map(|division| &division.pieces);
		if deepest_bracket(all).is_some_and(fits) {
			return;
		}
		for division in divisions {
			let whole = |division: &mut Division| !deepest_bracket(&division.pieces).is_some_and(fits);
			division.take_if(|division| brackets(division) && whole(division));
		}
	}

	/// Puts `item`, which is a text or has one as the base of its scripts, into `row` as the pieces it is divided into.
	fn divide(&mut self, mut item: Node, division: Division, row: &mut Items, by_node: &HashMap<NodeId, Vec<usize>>) {
		match &mut item.kind {
			NodeKind::Text(text) => {
				let text = std::mem::take(text);
				self.pieces(item.id, &text, &division, row, by_node);
			}
			NodeKind::Scripts { base, sub, sup, .. } => {
				let NodeKind::Text(text) = &mut base.kind else { unreachable!("only a text is divided") };
				let text = std::mem::take(text);
				self.pieces(base.id, &text, &division, row, by_node);
				// What a script is on is the last piece: the square in `m/s^2` is on the seconds.
				let mut last = row.items.pop().expect("there is always a piece");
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
				let id = item.id.0 as usize;
				self.spans[id].start = self.spans[id].start.max(start);
				self.measure(&item);
				row.items.push(item);
			}
			_ => unreachable!("only a text is divided"),
		}
	}

	/// The division of the text of node `id` into `pieces`, or `None` if one of the characters that is no letter has no segment of its own.
	fn division(&self, id: NodeId, pieces: Vec<Piece>, by_node: &HashMap<NodeId, Vec<usize>>) -> Option<Division> {
		// Where the segment of each character is that has one.
		let places: HashMap<usize, usize> = by_node
			.get(&id)?
			.iter()
			.filter_map(|&at| match self.segments[at].part {
				Part::Char(k) => Some((k as usize, at)),
				_ => None,
			})
			.collect();
		// The space of `20 °C`, which is between the numeral and what is on it, needs none.
		let has_places = |piece: &Piece| {
			let start = if piece.kind == Kind::Words { piece.at.1 - 1 } else { piece.at.0 };
			let needed = [Some((piece.at.0, piece.at.0 + 1)), Some((start, piece.at.1)), piece.sub, piece.sup];
			needed.into_iter().flatten().all(|(from, to)| (from..to).all(|k| places.contains_key(&k)))
		};
		pieces.iter().all(has_places).then_some(Division { pieces, places })
	}

	/// Puts the text `text` of node `id` into `row` as the nodes of its pieces. The first keeps `id`, and each takes the segments of its own characters. What is between two brackets is in a group.
	fn pieces(
		&mut self,
		id: NodeId,
		text: &str,
		Division { pieces, places }: &Division,
		row: &mut Items,
		by_node: &HashMap<NodeId, Vec<usize>>,
	) {
		let whole = self.span(id);
		let own: &[usize] = by_node.get(&id).map_or(&[], Vec::as_slice);
		let chars: Vec<char> = text.chars().collect();
		// Both brackets are the group.
		let mut open: Vec<NodeId> = row.open.iter().map(|group| group.id).collect();
		let mut first = Some(id);
		let mut ids = Vec::with_capacity(pieces.len());
		for piece in pieces {
			ids.push(match piece.kind {
				Kind::Close => open.pop().expect("brackets are in pairs"),
				_ => first.take().unwrap_or_else(|| self.fresh()),
			});
			if piece.kind == Kind::Open {
				open.push(ids[ids.len() - 1]);
			}
		}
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
					// The space of `20 °C` is in the numeral with the degree sign on it.
					Kind::Numeral => {
						(Part::Char(char_index(k.min(pieces[n].at.1 - 1).saturating_sub(pieces[n].at.0))), "digit")
					}
					Kind::Open => (Part::Open, "left delimiter"),
					Kind::Close => (Part::Close, "right delimiter"),
					Kind::Letter => (Part::Atom, "letter"),
					Kind::Mod => (Part::Atom, "function name"),
					Kind::Hyphen => (Part::Atom, "hyphen"),
					Kind::Sign | Kind::Operation | Kind::Fraction => (Part::Atom, "sign"),
				};
			} else {
				segment.node = ids[ends[..ends.len() - 1].partition_point(|&end| end <= segment.span.start)];
			}
		}
		for (n, piece) in pieces.iter().enumerate() {
			let start = if n == 0 { whole.start } else { span_of(self, piece.at.0).start };
			let end = if n + 1 == pieces.len() { whole.end } else { ends[n] };
			let written: String = chars[piece.at.0..piece.at.1].iter().collect();
			let own_end = if piece.is_scripted() { span_of(self, piece.at.1 - 1).end } else { end };
			let span = Span::new(start, own_end);
			let kind = match piece.kind {
				Kind::Open => {
					let items = std::mem::take(&mut row.items);
					row.open.push(Group { id: ids[n], open: written, span, before: items });
					continue;
				}
				Kind::Close => {
					let group = row.open.pop().expect("brackets are in pairs");
					let items = std::mem::replace(&mut row.items, group.before);
					let body = self.node(NodeKind::Row(items), Span::new(group.span.end, span.start));
					let kind = NodeKind::Group { open: group.open, body: Box::new(body), close: Some(written) };
					row.items.push(self.node_with(group.id, kind, Span::new(group.span.start, span.end)));
					continue;
				}
				Kind::Words => NodeKind::Text(written),
				Kind::Letter | Kind::Mod => NodeKind::Identifier(written),
				Kind::Numeral => NodeKind::Number(written),
				Kind::Sign | Kind::Operation => {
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
					row.items.extend(node);
					continue;
				}
			};
			let mut node = self.node_with(ids[n], kind, span);
			if piece.is_scripted() {
				let mut script = |place: Option<(usize, usize)>| {
					place.map(|(from, to)| {
						let of: Vec<(Span, char)> = (from..to).map(|k| (span_of(self, k), chars[k])).collect();
						let mark = self.mark();
						let script = self.script_row(&of, None);
						self.replace_segments(mark, (from..to).map(|k| places[&k]));
						Box::new(script)
					})
				};
				let (sub, sup) = (script(piece.sub), script(piece.sup));
				let kind = NodeKind::Scripts { base: Box::new(node), sub, sup, open: None };
				node = self.node(kind, Span::new(start, end));
			}
			row.items.push(node);
		}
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
fn runs_into(pieces: &[Piece], before: Option<Side>, after: Option<Side>) -> bool {
	let runs = pieces.first().is_some_and(|first| match first.kind {
		Kind::Words | Kind::Hyphen | Kind::Mod | Kind::Close => false,
		// `2\text{H₂O}` is two of them.
		// `x\text{ = 2}` is `x = 2`, but `x\text{ -2 of them}` is not a difference.
		Kind::Operation => {
			before == Some(Side::Operand) && first.unary && pieces.get(1).is_some_and(|next| next.at.0 == first.at.1)
		}
		Kind::Letter => before == Some(Side::Operand) && !pieces.iter().any(Piece::is_scripted),
		// `x\text{ (if positive)}` is not `x(\text{if positive})`, which is a product or what a function applies to.
		Kind::Open => before == Some(Side::Operand) && pieces.get(1).is_none_or(|next| next.kind != Kind::Mod),
		_ => matches!(before, Some(Side::Operand | Side::Point)),
	});
	let last = pieces.last().is_some_and(|last| last.is_numeric() || last.kind == Kind::Close);
	runs || (last && !matches!(after, None | Some(Side::Apart | Side::Point)))
}

/// Whether a text of `words` with a slash between each two is read as just those words and slashes, as `km/h` is and `W/in`, where `in` can be a word, is not.
pub(crate) fn reads_apart(words: &[&str]) -> bool {
	let text = words.join("/");
	let Some(pieces) = pieces_in(&text) else { return false };
	let mut at = 0;
	pieces.len() == 2 * words.len() - 1
		&& pieces.iter().enumerate().all(|(i, piece)| {
			let length = if i % 2 == 0 { words[i / 2].chars().count() } else { 1 };
			let kind =
				if i % 2 == 0 { matches!(piece.kind, Kind::Words | Kind::Letter) } else { piece.kind == Kind::Sign };
			let fits = kind && piece.at == (at, at + length) && !piece.is_scripted();
			at += length;
			fits
		})
}

/// The pieces of `text`, if there is notation in it: anything but words.
fn pieces_in(text: &str) -> Option<Vec<Piece>> {
	if text == "-" {
		return Some(vec![Piece::new(Kind::Hyphen, 0, 1)]);
	}
	let marks = |c: char| {
		c.is_ascii_digit()
			|| is_text_sign(c)
			|| is_unit_sign(c)
			|| script_char(c).is_some()
			|| fraction_char(c).is_some()
			|| is_bracket(c)
	};
	if !text.contains(marks) {
		return None;
	}
	let chars: Vec<char> = text.chars().collect();
	// Where there is a sign that can be nothing else, `-` and `/` are signs as well: `Profit = Revenue - Costs`.
	let is_formula = chars.iter().any(|&c| is_text_sign(c));
	let is_one_word = !chars.iter().any(|c| c.is_whitespace());
	let mut pieces: Vec<Piece> = Vec::new();
	let mut found = false;
	let mut from = 0;
	while from < chars.len() {
		if chars[from].is_whitespace() {
			from += 1;
			continue;
		}
		if matches!(chars[from], '(' | '[') {
			// `2 (3)` is not `2(3)`.
			if pieces.last().is_some_and(|last| last.side() == Side::Operand) {
				return None;
			}
			pieces.push(Piece::bracket(Kind::Open, from, chars[from]));
			found = true;
			from += 1;
			continue;
		}
		let to = from + chars[from..].iter().take_while(|c| !c.is_whitespace()).count();
		let (word, closing) = closing_brackets(&chars[from..to]);
		// `word(s)` and `f(x)` stay as they are.
		if word.iter().any(|&c| is_bracket(c)) {
			return None;
		}
		// `(mod 7)` and `(mod n)` are what `\pmod` writes.
		let mod_part = match pieces.last().map(|last| last.kind) {
			Some(Kind::Open) if word.iter().copied().eq(MODULO.chars()) => Some(Kind::Mod),
			Some(Kind::Mod) if matches!(word, [c] if c.is_ascii_alphabetic()) => Some(Kind::Letter),
			_ => None,
		};
		if let Some(kind) = mod_part {
			pieces.push(Piece::new(kind, from, from + word.len()));
			pieces.extend(closing.iter().map(|piece| piece.moved(from)));
			from = to;
			continue;
		}
		// The degree sign of `20 °C` is on the numeral.
		if let Some(degree) = degree_in(word)
			&& let Some(numeral) = pieces.last_mut().filter(|last| last.kind == Kind::Numeral && !last.is_scripted())
		{
			numeral.sup = Some((from, from + 1));
			pieces.extend(degree.into_iter().map(|piece| piece.moved(from)));
			pieces.extend(closing.iter().map(|piece| piece.moved(from)));
			from = to;
			continue;
		}
		let after_sign = pieces.last().is_some_and(|last| last.kind == Kind::Operation);
		if let Some(signs) = signs_in(word, is_formula) {
			let unary = signs.len() > 1 && signs[0].kind == Kind::Operation && is_unary(word[0]);
			let numeric = signs[0].is_numeric();
			let fits = match pieces.last() {
				None => true,
				Some(last) if signs[0].kind != Kind::Operation => match last.kind {
					Kind::Words => !last.is_scripted(),
					Kind::Sign => !numeric || matches!(chars[last.at.0], ',' | ';' | '?'),
					kind => matches!(kind, Kind::Open | Kind::Operation),
				},
				// Braille has no space before a sign of operation, and `at -5` has one.
				Some(last) if unary => match last.kind {
					Kind::Sign => matches!(chars[last.at.0], ',' | ';'),
					kind => matches!(kind, Kind::Open | Kind::Operation),
				},
				Some(last) => last.kind != Kind::Operation,
			};
			if !fits {
				return None;
			}
			if signs[0].kind == Kind::Operation && !letter_before_sign(&mut pieces, &chars) {
				return None;
			}
			pieces.extend(signs.into_iter().map(|piece| piece.moved(from)));
			pieces.extend(closing.iter().map(|piece| piece.moved(from)));
			found = true;
			from = to;
			continue;
		}
		// The `x` of `2 = x` is a letter, but the `a` of `+ a tip` is a word.
		if after_sign
			&& let [c, mark @ ..] = word
			&& c.is_ascii_alphabetic()
			&& (mark.is_empty() || matches!(mark, [mark] if is_punctuation(*mark)))
		{
			let next = chars[to..].iter().find(|c| !c.is_whitespace());
			let alone = !mark.is_empty() || !closing.is_empty() || next.is_none_or(|&c| c == '-' || is_text_sign(c));
			if alone || !matches!(c, 'a' | 'A' | 'I') {
				pieces.push(Piece::new(Kind::Letter, from, from + 1));
				if !mark.is_empty() {
					pieces.push(Piece::new(Kind::Sign, from + 1, from + 2));
				}
				pieces.extend(closing.iter().map(|piece| piece.moved(from)));
				from = to;
				continue;
			}
		}
		let after_numeral = pieces.last().is_some_and(Piece::is_numeric);
		// A slash in prose is only between units after a numeral, as in `at 60 km/h`.
		let slash = is_one_word || after_numeral || is_formula;
		let parts = numeral_in(word)
			.or_else(|| compound_in(word))
			.or_else(|| mixed_in(word))
			.or_else(|| units_in(word, slash))
			.or_else(|| {
				// A mark of punctuation after a unit, which it is not a part of.
				let (last, unit) = word.split_last()?;
				let mut parts = units_in(unit, slash).filter(|_| is_punctuation(*last))?;
				parts.push(Piece::new(Kind::Sign, unit.len(), word.len()));
				Some(parts)
			});
		if parts.is_none() && !word.is_empty() && !word.iter().any(|c| c.is_alphanumeric()) {
			// A sign among words, as in `2 - 3 days`. What it is there is not known.
			return None;
		}
		// `A4 B5` is not `A4B5`.
		let runs_on = |parts: &[Piece]| parts[0].kind == Kind::Letter && !parts.iter().any(Piece::is_scripted);
		if parts.as_deref().is_some_and(runs_on) && pieces.last().is_some_and(|last| last.side() == Side::Operand) {
			return None;
		}
		found |= parts.is_some();
		let whole = || if word.is_empty() { Vec::new() } else { vec![Piece::new(Kind::Words, 0, word.len())] };
		for part in parts.unwrap_or_else(whole) {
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
						|| (!matches!(last.kind, Kind::Words | Kind::Sign | Kind::Operation | Kind::Open | Kind::Mod)
							&& !mixed)
						|| last.kind == Kind::Words && last.is_scripted()
					{
						return None;
					}
					pieces.push(part);
				}
				_ => pieces.push(part),
			}
		}
		found |= !closing.is_empty();
		pieces.extend(closing.iter().map(|piece| piece.moved(from)));
		from = to;
	}
	found.then_some(pieces)
}

fn is_bracket(c: char) -> bool {
	matches!(c, '(' | ')' | '[' | ']')
}

/// `word` without the brackets at the end of it, and those, with the mark of punctuation after them if there is one.
fn closing_brackets(word: &[char]) -> (&[char], Vec<Piece>) {
	let end = word.len() - usize::from(word.last().is_some_and(|&c| is_punctuation(c)));
	let closing = word[..end].iter().rev().take_while(|c| matches!(c, ')' | ']')).count();
	if closing == 0 {
		return (word, Vec::new());
	}
	let mut pieces: Vec<Piece> = (end - closing..end).map(|k| Piece::bracket(Kind::Close, k, word[k])).collect();
	if end < word.len() {
		pieces.push(Piece::new(Kind::Sign, end, word.len()));
	}
	(&word[..end - closing], pieces)
}

/// True for a sign that a numeral can have.
fn is_unary(c: char) -> bool {
	matches!(c, '-' | '\u{2212}' | '+' | '\u{B1}' | '\u{2213}')
}

/// Makes the word at the end of `pieces` a letter if it is one letter, since a sign comes after it: the `x` of `if x = 2`. False if that letter would run into what is before it.
fn letter_before_sign(pieces: &mut Vec<Piece>, chars: &[char]) -> bool {
	let Some(&last) = pieces.last().filter(|last| last.kind == Kind::Words) else { return true };
	let (start, end) = last.at;
	let before = &chars[start..end - 1];
	if !chars[end - 1].is_ascii_alphabetic() || before.last().is_some_and(|c| !c.is_whitespace()) {
		return true;
	}
	let letter = Piece { kind: Kind::Letter, at: (end - 1, end), ..last };
	pieces.pop();
	if let Some(k) = before.iter().rposition(|c| !c.is_whitespace()) {
		pieces.push(Piece::new(Kind::Words, start, start + k + 1));
	}
	let apart = pieces.last().is_none_or(|last| last.side() != Side::Operand);
	pieces.push(letter);
	apart
}

/// The pieces of `word`, if it is a sign, or things with signs between them or before them: `=`, `x=2`, `p<0.05`, `-5`, and `>10`. In a formula (`is_formula`), a hyphen and a slash on their own are signs.
fn signs_in(word: &[char], is_formula: bool) -> Option<Vec<Piece>> {
	let sign = |at: usize| Piece { unary: is_unary(word[at]), ..Piece::new(Kind::Operation, at, at + 1) };
	match word {
		[c] if is_text_sign(*c) || (is_formula && matches!(c, '-' | '/')) => return Some(vec![sign(0)]),
		[c, _, ..] if is_text_sign(*c) || *c == '-' => {}
		[_, rest @ ..] if rest.iter().any(|&c| is_text_sign(c)) => {}
		_ => return None,
	}
	let body = word.len() - usize::from(word.last().is_some_and(|&c| is_punctuation(c)));
	let mut pieces = Vec::new();
	let mut at = 0;
	loop {
		// A sign between two things, or before the first.
		if at > 0 || is_text_sign(word[at]) && !is_unary(word[at]) {
			pieces.push(sign(at));
			at += 1;
		}
		// A minus sign, or one like it, on what comes next.
		if at < body && is_unary(word[at]) {
			let next = word.get(at + 1);
			if !next.is_some_and(|&c| c.is_ascii_digit() || matches!(c, '.' | '$')) {
				return None;
			}
			pieces.push(sign(at));
			at += 1;
		}
		let end = (at..body).find(|&k| is_text_sign(word[k])).unwrap_or(body);
		pieces.extend(operand_in(&word[at..end])?.into_iter().map(|piece| piece.moved(at)));
		at = end;
		if at == body {
			break;
		}
	}
	if body < word.len() {
		pieces.push(Piece::new(Kind::Sign, body, word.len()));
	}
	Some(pieces)
}

/// The pieces of `word`, which is next to a sign: a numeral, a letter, a word, a unit, or a name such as `x2`.
fn operand_in(word: &[char]) -> Option<Vec<Piece>> {
	if word.last().is_none_or(|&c| is_punctuation(c)) {
		return None;
	}
	let letters = word.iter().all(char::is_ascii_alphabetic);
	let whole = |kind| Some(vec![Piece::new(kind, 0, word.len())]);
	if letters {
		return whole(if word.len() == 1 { Kind::Letter } else { Kind::Words });
	}
	let mut pieces = numeral_in(word).or_else(|| mixed_in(word)).or_else(|| units_in(word, true))?;
	if let [only] = pieces.as_mut_slice()
		&& only.kind == Kind::Words
		&& only.at.1 - only.at.0 == 1
	{
		// `x²=4`
		only.kind = Kind::Letter;
	}
	Some(pieces)
}

/// What comes after the degree sign that `word` begins with, if that is one: the letter of a scale, as in `°C`, and a mark of punctuation.
fn degree_in(word: &[char]) -> Option<Vec<Piece>> {
	let mut pieces = Vec::new();
	let mut at = usize::from(word.first() == Some(&DEGREE_SIGN));
	if at == 0 {
		return None;
	}
	if matches!(word.get(at), Some('C' | 'F')) {
		pieces.push(Piece::new(Kind::Letter, at, at + 1));
		at += 1;
	}
	if word.get(at).is_some_and(|&c| is_punctuation(c)) {
		pieces.push(Piece::new(Kind::Sign, at, at + 1));
		at += 1;
	}
	(at == word.len()).then_some(pieces)
}

/// The signs that stand between units.
fn is_unit_sign(c: char) -> bool {
	matches!(c, '/' | '\u{B7}' | '\u{22C5}')
}

fn is_punctuation(c: char) -> bool {
	matches!(c, ',' | ';' | ':' | '.' | '?')
}

/// The pieces of `word`, if it is a numeral: `12`, `1,500.5`, `½`, `2½`, `10⁵`, `3/4`, `$5`, `20°`, `20°C`, and `20%`, with or without a mark of punctuation after it.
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
	} else if word.get(at) == Some(&DEGREE_SIGN) {
		pieces.last_mut()?.sup = Some((at, at + 1));
		pieces.extend(degree_in(&word[at..])?.into_iter().map(|piece| piece.moved(at)));
		return Some(pieces);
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

/// How many characters the numeral is that `word` begins with.
fn numeral_length(word: &[char]) -> usize {
	words::numeral_length(|i| word.get(i).copied())
}

/// The pieces of `word`, if it is letters and digits side by side. Letters after a numeral are its unit, as in `20yr`, `60km/h`, and `5m²`. A name such as `x2`, `B12`, `4B`, and `H2O` is letters and numerals, as `\mathrm{H2O}` is. A longer one, such as `version2`, would not look like itself, and is left as it is.
fn mixed_in(word: &[char]) -> Option<Vec<Piece>> {
	let digits = numeral_length(word);
	let body = word.len() - usize::from(word.last().is_some_and(|&c| is_punctuation(c)));
	let text = |of: &[char]| of.iter().collect::<String>();
	if digits > 0 && digits < body {
		let numeral = Piece::new(Kind::Numeral, 0, digits);
		let is_letter = word[digits].is_alphabetic() && script_char(word[digits]).is_none();
		if is_letter && let Some(units) = units_in(&word[digits..body], true) {
			let units = units.into_iter().map(|piece| piece.moved(digits));
			let mark = (body < word.len()).then(|| Piece::new(Kind::Sign, body, word.len()));
			return Some([numeral].into_iter().chain(units).chain(mark).collect());
		}
		if is_unit_of_numeral(&text(&word[digits..body])) {
			return Some(vec![numeral, Piece::new(Kind::Words, digits, word.len())]);
		}
	}
	let mut pieces = Vec::new();
	let (mut letters, mut numerals) = (false, false);
	let mut at = 0;
	while at < body {
		let digits = numeral_length(&word[at..body]);
		if digits > 0 {
			numerals = true;
			pieces.push(Piece::new(Kind::Numeral, at, at + digits));
			at += digits;
			continue;
		}
		let len = word[at..body].iter().take_while(|c| c.is_ascii_alphabetic()).count();
		let name = text(&word[at..at + len.min(4)]);
		if !(1..=3).contains(&len) || is_function_name(&name) || name == MODULO {
			return None;
		}
		letters = true;
		pieces.extend((at..at + len).map(|k| Piece::new(Kind::Letter, k, k + 1)));
		at += len;
	}
	// `4rd` is an ordinal with a mistake in it.
	let ordinal = matches!(pieces[..], [Piece { kind: Kind::Numeral, .. }, a, b] if a.kind == b.kind);
	if !letters || !numerals || ordinal {
		return None;
	}
	if body < word.len() {
		pieces.push(Piece::new(Kind::Sign, body, word.len()));
	}
	Some(pieces)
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
