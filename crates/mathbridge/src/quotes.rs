//! Quotation marks and dashes in print.
//!
//! In the tree each is a sign of its own, as it is in braille. Print often has them inside text, as in `\text{the “rate” is}`, so once a notation that is printed has been read, its text is taken apart at them. Which way a straight quotation mark faces, and whether a right single one is an apostrophe, is settled at the same time, by what came before it.
//!
//! The braille codes do this for themselves: their marks show which way they face.

use std::collections::HashMap;

use crate::{
	diag::{Diagnostic, DiagnosticCode},
	map::Part,
	sink::Sink,
	symbols::{self as sym, closing_quote, is_dash, is_grouped_number, single_char},
	text::Span,
	tree::{Node, NodeId, NodeKind},
};

/// The straight double quotation mark, which faces neither way.
const STRAIGHT: &str = "\"";

/// Settles the quotation marks and dashes in a tree that was read from print.
pub(crate) fn settle_quotes(root: &mut Node, sink: &mut Sink) {
	let mut found = false;
	root.walk(&mut |node| {
		found |= match &node.kind {
			NodeKind::Text(text) => text.contains(is_mark),
			NodeKind::Operator(op) => op == STRAIGHT || sym::is_quote(op) || is_dash(op),
			_ => false,
		};
	});
	if found {
		let segments = sink.segments_by_node();
		Quotes { sink, segments, open: Vec::new() }.visit(root);
	}
}

/// True for a character in text that is, or could be, one of these marks.
fn is_mark(c: char) -> bool {
	matches!(c, '"' | '\'' | '“' | '”' | '‘' | '’' | '«' | '»' | '–' | '—' | '_')
}

/// Part of a text: a run of words or a numeral, or one mark.
struct Piece {
	/// Which characters of the text it is.
	from: usize,
	to: usize,
	kind: NodeKind,
}

struct Quotes<'a, 'b> {
	sink: &'a mut Sink<'b>,
	/// The segments of each node, by position.
	segments: HashMap<NodeId, Vec<usize>>,
	/// The opening quotation marks that have not been closed.
	open: Vec<&'static str>,
}

impl Quotes<'_, '_> {
	fn visit(&mut self, node: &mut Node) {
		if matches!(&node.kind, NodeKind::Text(text) if sym::is_blank_line(text)) {
			// One that is not in a row, as a base is not.
			for segment in self.segments.remove(&node.id).unwrap_or_default() {
				if matches!(self.sink.segment(segment).1, Part::Char(_)) {
					self.sink.set_part(segment, Part::Atom, "blank");
				}
			}
			node.kind = NodeKind::Operator(sym::BLANK.to_string());
		} else if let NodeKind::Text(text) = &node.kind
			&& single_char(text).is_some_and(is_mark)
		{
			// The same goes for a quotation mark or a dash on its own.
			let (id, pieces) = (node.id, self.pieces(text));
			let mut alone = Vec::new();
			self.take_apart(id, pieces, &mut alone);
			if let Some(mark) = alone.pop() {
				*node = mark;
			}
			return;
		}
		match &mut node.kind {
			NodeKind::Row(items) => {
				for item in std::mem::take(items) {
					self.item(item, items);
				}
			}
			NodeKind::Operator(op) => {
				let settled = self.sign(op, node.id);
				*op = settled;
			}
			NodeKind::Group { body, .. } => self.visit(body),
			NodeKind::Fraction { numerator, denominator, .. }
			| NodeKind::Stack { upper: numerator, lower: denominator, .. } => {
				self.visit(numerator);
				denominator.iter_mut().for_each(|part| self.visit(part));
			}
			NodeKind::Table { rows, .. } => rows.iter_mut().flatten().for_each(|cell| self.visit(cell)),
			NodeKind::Radical { index, radicand, .. } => {
				index.iter_mut().for_each(|part| self.visit(part));
				self.visit(radicand);
			}
			NodeKind::Scripts { base, sub, sup, .. } => {
				self.visit(base);
				sub.iter_mut().chain(sup).for_each(|part| self.visit(part));
			}
			NodeKind::Modified { base, under, over, .. } => {
				self.visit(base);
				under.iter_mut().chain(over).for_each(|part| self.visit(part));
			}
			_ => {}
		}
	}

	fn item(&mut self, mut item: Node, out: &mut Vec<Node>) {
		if let NodeKind::Text(text) = &item.kind
			&& text.contains(is_mark)
		{
			if matches!(text.as_str(), "'" | "’") {
				self.doubt_apostrophe(item.id);
			}
			let pieces = self.pieces(text);
			return self.take_apart(item.id, pieces, out);
		}
		self.visit(&mut item);
		out.push(item);
	}

	/// Notes the quotation mark `op`, and which way it faces if it is a straight one.
	fn face(&mut self, op: &str) -> Option<&'static str> {
		let open = match op {
			STRAIGHT if self.open.contains(&sym::OPEN_QUOTE) => sym::OPEN_QUOTE,
			STRAIGHT => {
				self.open.push(sym::OPEN_QUOTE);
				return Some(sym::OPEN_QUOTE);
			}
			_ => {
				let pairs = [sym::OPEN_QUOTE, sym::OPEN_SINGLE_QUOTE, sym::OPEN_ANGLE_QUOTE];
				if let Some(open) = pairs.into_iter().find(|&open| open == op) {
					self.open.push(open);
					return Some(open);
				}
				pairs.into_iter().find(|&open| closing_quote(open) == Some(op))?
			}
		};
		if let Some(at) = self.open.iter().rposition(|&o| o == open) {
			self.open.truncate(at);
		}
		closing_quote(open)
	}

	/// A sign that print has outside text.
	fn sign(&mut self, op: &str, id: NodeId) -> String {
		if op == sym::DASH {
			let message = "an en dash, read as a dash";
			self.report(id, message, "a minus sign, which print often writes with an en dash");
		}
		if op == sym::CLOSE_SINGLE_QUOTE {
			self.doubt_apostrophe(id);
		}
		if op != STRAIGHT && !sym::is_quote(op) {
			return op.to_string();
		}
		self.face(op).unwrap_or(op).to_string()
	}

	/// Reports a closing single quotation mark that closes nothing.
	fn doubt_apostrophe(&mut self, id: NodeId) {
		if !self.open.contains(&sym::OPEN_SINGLE_QUOTE) {
			self.report(id, "read as a closing single quotation mark", "a prime or an apostrophe");
		}
	}

	fn report(&mut self, id: NodeId, message: &str, other: &'static str) {
		let diagnostic = Diagnostic::new(DiagnosticCode::AmbiguousSymbol, self.sink.span(id), message);
		self.sink.diag_full(diagnostic.with_node(id).with_alternatives(&[other]));
	}

	/// What `text` has in it, in order.
	fn pieces(&mut self, text: &str) -> Vec<Piece> {
		let chars: Vec<char> = text.chars().collect();
		// Where the last quotation mark that could close a single one is.
		let letter = |i: Option<usize>| i.and_then(|i| chars.get(i)).is_some_and(|c| c.is_alphanumeric());
		let last_end = (0..chars.len()).rev().find(|&i| matches!(chars[i], '\'' | '’') && !letter(Some(i + 1)));
		let mut pieces: Vec<Piece> = Vec::new();
		let mut words = String::new();
		let mut from = 0;
		for (i, &c) in chars.iter().enumerate() {
			let (before, after) = (letter(i.checked_sub(1)), letter(Some(i + 1)));
			let low_line = |i: Option<usize>| i.and_then(|i| chars.get(i)) == Some(&'_');
			let sign = match c {
				// One in a name is not a blank.
				'_' if before && after => None,
				'_' if low_line(i.checked_sub(1)) && words.is_empty() => {
					if let Some(blank) = pieces.last_mut() {
						blank.to = i + 1;
						from = i + 1;
						continue;
					}
					Some(sym::BLANK)
				}
				'_' => Some(sym::BLANK),
				'\'' | '’' if before && after => None,
				'\'' | '’' if chars.len() == 1 => self.face(sym::CLOSE_SINGLE_QUOTE),
				'\'' | '’' if self.open.contains(&sym::OPEN_SINGLE_QUOTE) => self.face(sym::CLOSE_SINGLE_QUOTE),
				'\'' if !before && after && last_end > Some(i) => self.face(sym::OPEN_SINGLE_QUOTE),
				'\'' | '’' => None,
				'–' => Some(sym::DASH),
				'—' => Some(sym::EM_DASH),
				_ if is_mark(c) => self.face(c.encode_utf8(&mut [0; 4])),
				_ => None,
			};
			let Some(sign) = sign else {
				words.push(if c == '’' { '\'' } else { c });
				continue;
			};
			push_words(&mut pieces, &std::mem::take(&mut words), from);
			pieces.push(Piece { from: i, to: i + 1, kind: NodeKind::Operator(sign.to_string()) });
			from = i + 1;
		}
		push_words(&mut pieces, &words, from);
		pieces
	}

	/// Puts the pieces of the text `id` in its place. The first of them keeps its id.
	fn take_apart(&mut self, id: NodeId, pieces: Vec<Piece>, out: &mut Vec<Node>) {
		let whole = self.sink.span(id);
		let segments = self.segments.remove(&id).unwrap_or_default();
		let at: HashMap<usize, Span> = segments
			.iter()
			.filter_map(|&segment| match self.sink.segment(segment) {
				(span, Part::Char(k)) => Some((k as usize, span)),
				_ => None,
			})
			.collect();
		// Each goes up to where the next begins.
		let count = pieces.len();
		let mut starts = vec![whole.end; count + 1];
		for (i, piece) in pieces.iter().enumerate().rev() {
			starts[i] = at.get(&piece.from).map_or(starts[i + 1], |span| span.start);
		}
		if count > 0 {
			starts[0] = whole.start;
		}
		let mut remaining = segments.into_iter().peekable();
		for (i, Piece { from, to, kind }) in pieces.into_iter().enumerate() {
			let id = if i == 0 { id } else { self.sink.fresh() };
			let sign = matches!(kind, NodeKind::Operator(_));
			while let Some(&segment) = remaining.peek() {
				let (span, part) = self.sink.segment(segment);
				if i + 1 < count && span.start >= starts[i + 1] {
					break;
				}
				remaining.next();
				let (part, label) = match (part, &kind) {
					(Part::Char(k), _) if !(from..to).contains(&(k as usize)) => (Part::Extra, "text"),
					(Part::Char(_), NodeKind::Operator(op)) => {
						let label = if op == sym::BLANK {
							"blank"
						} else if is_dash(op) {
							"dash"
						} else {
							"quotation mark"
						};
						(Part::Atom, label)
					}
					(Part::Char(k), _) => (Part::Char(k - from as u32), "text"),
					(part, _) => {
						self.sink.hand_over(segment, id);
						debug_assert_eq!(part, Part::Extra);
						continue;
					}
				};
				self.sink.hand_over(segment, id);
				self.sink.set_part(segment, part, label);
			}
			debug_assert!(!sign || to > from);
			out.push(self.sink.node_with(id, kind, Span::new(starts[i], starts[i + 1])));
		}
	}
}

/// Adds the words between two marks, which begin at `from` in the text. Marks of punctuation that a mark comes before belong to no word of theirs.
fn push_words(pieces: &mut Vec<Piece>, words: &str, from: usize) {
	let mut from = from;
	let mut rest = words;
	while let Some(c) = rest.chars().next() {
		let mark = !pieces.is_empty() && matches!(c, ',' | ';' | ':' | '?' | '.');
		if mark && !(c == '.' && rest[1..].starts_with(|c: char| c.is_ascii_digit())) {
			pieces.push(Piece { from, to: from + 1, kind: NodeKind::Operator(c.to_string()) });
		} else if !c.is_whitespace() {
			break;
		}
		from += 1;
		rest = &rest[c.len_utf8()..];
	}
	let rest = rest.trim_end();
	if !rest.is_empty() {
		let kind = if is_grouped_number(rest) { NodeKind::Number } else { NodeKind::Text };
		pieces.push(Piece { from, to: from + rest.chars().count(), kind: kind(rest.to_string()) });
	}
}
