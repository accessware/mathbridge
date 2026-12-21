//! Units written as one text, such as `m/s`, `kg·m`, and `m²`.
//!
//! Braille writes no slash inside a word. GTM 2.10 writes `km/h` as a unit, the slash, and a unit, and Nemeth Examples 4-15, 20-46, and 20-48 write `mi/h`, `joule/sec`, and `mi/hr` the same way. So a slash in a text that is one word, with a letter on each side, splits the text, and becomes a sign of its own, as in `\mathrm{m}/\mathrm{s}`. A dot between units does the same. A character that is a script, after a letter, becomes a script on the letters before it, as in `\mathrm{m}^2`. That is done here, for every notation, so that the tree is the same whichever one the text came from. Print shows the two the same.
//!
//! A word that is a chemical formula, as `H₂O` and `SO₄²⁻` are, is letters with scripts, as in `\mathrm{H_2O}`, since its parts are not words.
//!
//! A text of several words is prose, as in `\text{if a/b then}`, and keeps its characters.

use std::collections::HashMap;

use super::Sink;
use crate::{
	characters::{script_char, script_run},
	map::Part,
	symbols::canonical_operator,
	text::Span,
	tree::{Node, NodeId, NodeKind},
};

/// A part of a text that is a unit, or a letter of a formula. Places are in characters.
struct Unit {
	/// It is a letter of a formula, and not a word.
	is_letter: bool,
	/// Where its letters are.
	letters: (usize, usize),
	/// Where the characters are that are a subscript and a superscript on it. The first is before the second or after it.
	sub: Option<(usize, usize)>,
	sup: Option<(usize, usize)>,
	/// Where the slash or the dot after it is.
	sign: Option<usize>,
	/// Where what is after it begins.
	end: usize,
}

impl Unit {
	/// The characters from `from` to `to`, with nothing on them or after them.
	fn new(from: usize, to: usize) -> Self {
		Unit { is_letter: false, letters: (from, to), sub: None, sup: None, sign: None, end: to }
	}
}

impl Sink<'_> {
	/// Splits the texts in `root` and below it that are units, where each is an item of a row or the base of one.
	pub(super) fn split_units(&mut self, root: &mut Node) {
		let mut any = false;
		root.walk(&mut |node| any |= is_split(node));
		if any {
			// Splitting gives segments to other nodes, but moves none, so where each one is stays the same.
			let by_node = self.segments_by_node();
			self.split_units_in(root, 1, &by_node);
		}
	}

	/// [`Sink::split_units`] for `node`, which is the `level`th from the root down.
	fn split_units_in(&mut self, node: &mut Node, level: usize, by_node: &HashMap<NodeId, Vec<usize>>) {
		for child in node.children_mut() {
			self.split_units_in(child, level + 1, by_node);
		}
		let NodeKind::Row(items) = &mut node.kind else { return };
		if !items.iter().any(is_split) {
			return;
		}
		// A unit with a script is three levels: the scripts, the row of the script, and what is in that. On the scripts of a text that has some already, it is one more.
		let fits = level + 4 <= self.max_height;
		for mut item in std::mem::take(items) {
			match &mut item.kind {
				NodeKind::Text(text) => {
					let text = std::mem::take(text);
					items.extend(self.units(item.id, text, fits, by_node));
				}
				NodeKind::Scripts { base, sub, sup, .. } if matches!(base.kind, NodeKind::Text(_)) => {
					let NodeKind::Text(text) = std::mem::replace(&mut base.kind, NodeKind::Row(Vec::new())) else {
						unreachable!()
					};
					let mut units = self.units(base.id, text, fits, by_node);
					// What a script is on is the last unit: the square in `m/s^2` is on the seconds.
					let mut last = units.pop().expect("there is always a unit");
					let start = self.span(last.id).start;
					// A unit with a subscript takes a superscript from outside, and the other way round.
					if let NodeKind::Scripts { base: inner, sub: own_sub, sup: own_sup, .. } = &mut last.kind
						&& (own_sub.is_none() || sub.is_none())
						&& (own_sup.is_none() || sup.is_none())
					{
						*sub = sub.take().or(own_sub.take());
						*sup = sup.take().or(own_sup.take());
						let inner = std::mem::replace(&mut inner.kind, NodeKind::Row(Vec::new()));
						last = Node { id: self.first_id(&last), kind: inner };
					}
					**base = last;
					items.extend(units);
					let id = item.id.0 as usize;
					self.spans[id].start = self.spans[id].start.max(start);
					items.push(item);
				}
				_ => items.push(item),
			}
		}
	}

	/// The id of the base of `node`, which is scripts.
	fn first_id(&self, node: &Node) -> NodeId {
		match &node.kind {
			NodeKind::Scripts { base, .. } => base.id,
			_ => node.id,
		}
	}

	/// The text `text` of node `id`, as the units in it with the signs between them. The first keeps `id`, and each takes the segments of its own characters. If one of the signs or the script characters has no segment of its own, or there are scripts where they do not fit, the text is kept whole.
	fn units(&mut self, id: NodeId, text: String, fits: bool, by_node: &HashMap<NodeId, Vec<usize>>) -> Vec<Node> {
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
		let units = units_in(&text)
			.filter(|units| fits || units.iter().all(|unit| unit.sub.is_none() && unit.sup.is_none()))
			.filter(|units| {
				units.iter().all(|unit| {
					let from = if unit.is_letter { unit.letters.0 } else { unit.letters.1 };
					(from..unit.end).all(|k| places.contains_key(&k))
				})
			});
		let Some(units) = units else {
			return vec![self.node_with(id, NodeKind::Text(text), whole)];
		};
		let chars: Vec<char> = text.chars().collect();
		let ids: Vec<NodeId> = units.iter().enumerate().map(|(n, _)| if n == 0 { id } else { self.fresh() }).collect();
		// Where in the source each unit ends, with the sign after it.
		let ends: Vec<usize> = units
			.iter()
			.map(|unit| places.get(&(unit.end - 1)).map_or(whole.end, |&at| self.segments[at].span.end))
			.collect();
		for &at in own {
			let segment = &mut self.segments[at];
			if let Part::Char(k) = segment.part {
				let k = k as usize;
				let n = units.partition_point(|unit| unit.end <= k).min(units.len() - 1);
				segment.node = ids[n];
				if units[n].is_letter {
					(segment.part, segment.label) = (Part::Atom, "letter");
				} else {
					segment.part = Part::Char(char_index(k.saturating_sub(units[n].letters.0)));
				}
			} else {
				let n = ends[..ends.len() - 1].partition_point(|&end| end <= segment.span.start);
				segment.node = ids[n];
			}
		}
		let mut nodes = Vec::with_capacity(2 * units.len());
		let mut start = whole.start;
		for (n, unit) in units.iter().enumerate() {
			let span_of = |sink: &Self, k: usize| sink.segments[places[&k]].span;
			let is_last = n + 1 == units.len();
			let words = chars[unit.letters.0..unit.letters.1].iter().collect();
			let after = unit.letters.1;
			let end = if after < unit.end { span_of(self, after).start } else { whole.end };
			let kind = if unit.is_letter { NodeKind::Identifier(words) } else { NodeKind::Text(words) };
			let mut node = self.node_with(ids[n], kind, Span::new(start, end));
			if unit.sub.is_some() || unit.sup.is_some() {
				let mut row = |place: Option<(usize, usize)>| {
					place.map(|(from, to)| {
						let of: Vec<(Span, char)> = (from..to).map(|k| (span_of(self, k), chars[k])).collect();
						// The segments there are become those of the script, one for each character.
						let mark = self.mark();
						let row = self.script_row(&of, None);
						let new = self.segments.split_off(mark);
						for (k, segment) in (from..to).zip(new) {
							self.segments[places[&k]] = segment;
						}
						Box::new(row)
					})
				};
				let (sub, sup) = (row(unit.sub), row(unit.sup));
				let end = match unit.sign {
					Some(sign) => span_of(self, sign).start,
					None if is_last => whole.end,
					None => ends[n],
				};
				let kind = NodeKind::Scripts { base: Box::new(node), sub, sup, open: None };
				node = self.node(kind, Span::new(start, end));
			}
			nodes.push(node);
			if let Some(sign) = unit.sign {
				let span = span_of(self, sign);
				let op = canonical_operator(&chars[sign].to_string()).to_string();
				let node = self.node(NodeKind::Operator(op), span);
				let segment = &mut self.segments[places[&sign]];
				(segment.node, segment.part, segment.label) = (node.id, Part::Atom, "operator");
				nodes.push(node);
			}
			start = ends[n];
		}
		nodes
	}
}

/// Whether `node` is a text that is units, or has one as the base of its scripts.
fn is_split(node: &Node) -> bool {
	match &node.kind {
		NodeKind::Text(text) => units_in(text).is_some(),
		NodeKind::Scripts { base, .. } => matches!(&base.kind, NodeKind::Text(text) if units_in(text).is_some()),
		_ => false,
	}
}

/// The units in `text`, if it is one word that has a slash or a dot between two units, or a script on one.
fn units_in(text: &str) -> Option<Vec<Unit>> {
	let is_sign = |c: char| matches!(c, '/' | '\u{B7}' | '\u{22C5}');
	if !text.contains(|c| is_sign(c) || script_char(c).is_some()) || text.contains(char::is_whitespace) {
		return None;
	}
	let chars: Vec<char> = text.chars().collect();
	let is_letter = |i: usize| chars.get(i).is_some_and(|&c| c.is_alphabetic() && script_char(c).is_none());
	let mut units = Vec::new();
	let mut from = 0;
	let mut i = 1;
	while i < chars.len() {
		let mut unit = Unit::new(from, i);
		while let Some((_, superscript)) = chars.get(unit.end).and_then(|&c| script_char(c))
			&& is_letter(i - 1)
		{
			let to = unit.end + script_run(chars[unit.end..].iter().copied());
			let slot = if superscript { &mut unit.sup } else { &mut unit.sub };
			if slot.replace((unit.end, to)).is_some() {
				// Two of a kind are no script on a unit.
				return None;
			}
			unit.end = to;
		}
		let scripted = unit.end > i;
		if chars.get(unit.end).is_some_and(|&c| is_sign(c)) && (scripted || is_letter(i - 1)) && is_letter(unit.end + 1)
		{
			unit.sign = Some(unit.end);
			unit.end += 1;
		} else if !scripted {
			i += 1;
			continue;
		} else if unit.end < chars.len() && !is_letter(unit.end) {
			// Something that is not a unit, as in `m²!`.
			return None;
		}
		from = unit.end;
		i = from + 1;
		units.push(unit);
	}
	if units.is_empty() {
		return None;
	}
	if from < chars.len() {
		units.push(Unit::new(from, chars.len()));
	}
	if is_formula(&chars, &units) {
		return Some(units.into_iter().flat_map(letters_of).collect());
	}
	// Two words side by side would have a space between them, as `m²` and `s` in `m²s`.
	let apart = units[..units.len() - 1].iter().all(|unit| unit.sign.is_some());
	apart.then_some(units)
}

/// Whether `units` are a chemical formula: symbols of elements, a capital letter perhaps with a small one after it, that have a subscript somewhere, or a charge. `Pa²` is a unit.
fn is_formula(chars: &[char], units: &[Unit]) -> bool {
	let symbols = |&(from, to): &(usize, usize)| {
		let letters = &chars[from..to];
		letters.first().is_some_and(char::is_ascii_uppercase)
			&& letters.iter().all(char::is_ascii_alphabetic)
			&& !letters.windows(2).any(|pair| pair.iter().all(char::is_ascii_lowercase))
	};
	let charged =
		|&(from, to): &(usize, usize)| chars[from..to].iter().any(|&c| matches!(script_char(c), Some(('+' | '-', _))));
	units.iter().all(|unit| unit.sign.is_none() && symbols(&unit.letters))
		&& units.iter().any(|unit| unit.sub.is_some() || unit.sup.as_ref().is_some_and(charged))
}

/// The letters of `unit`, which is a part of a formula, each on its own. The last has the scripts.
fn letters_of(unit: Unit) -> Vec<Unit> {
	let (from, to) = unit.letters;
	let mut letters: Vec<Unit> = (from..to - 1).map(|k| Unit { is_letter: true, ..Unit::new(k, k + 1) }).collect();
	letters.push(Unit { is_letter: true, letters: (to - 1, to), ..unit });
	letters
}

#[allow(clippy::cast_possible_truncation, reason = "a text is far shorter than 4 GB")]
fn char_index(i: usize) -> u32 {
	i as u32
}
