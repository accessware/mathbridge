//! Characters that are a whole piece of notation: `²` and `₁`, which are scripts, and `½`, which is a fraction.
//!
//! They are what one gets by typing or pasting, whatever the notation around them is, so every parser of a print notation reads them, and as the tree that the thing itself gives: `x²` is `x^2`, and `½` is `1` over `2`. Inside a text they are characters like others, except in a unit, a formula, or a numeral: see `sink/texts.rs`.

use crate::{
	map::Part,
	sink::Sink,
	symbols::{DEGREE, OperatorClass, RING, canonical_operator, is_primes, operator_class},
	text::Span,
	tree::{Node, NodeId, NodeKind, Slot},
};

/// The superscript characters, each with what it is in a script.
const SUPERSCRIPTS: &[(char, char)] = &[
	('\u{2070}', '0'),
	('\u{00B9}', '1'),
	('\u{00B2}', '2'),
	('\u{00B3}', '3'),
	('\u{2074}', '4'),
	('\u{2075}', '5'),
	('\u{2076}', '6'),
	('\u{2077}', '7'),
	('\u{2078}', '8'),
	('\u{2079}', '9'),
	('\u{207A}', '+'),
	('\u{207B}', '-'),
	('\u{207C}', '='),
	('\u{207D}', '('),
	('\u{207E}', ')'),
	('\u{207F}', 'n'),
	('\u{2071}', 'i'),
	('\u{1D43}', 'a'),
	('\u{1D47}', 'b'),
	('\u{1D9C}', 'c'),
	('\u{1D48}', 'd'),
	('\u{1D49}', 'e'),
	('\u{1DA0}', 'f'),
	('\u{1D4D}', 'g'),
	('\u{02B0}', 'h'),
	('\u{02B2}', 'j'),
	('\u{1D4F}', 'k'),
	('\u{02E1}', 'l'),
	('\u{1D50}', 'm'),
	('\u{1D52}', 'o'),
	('\u{1D56}', 'p'),
	('\u{02B3}', 'r'),
	('\u{02E2}', 's'),
	('\u{1D57}', 't'),
	('\u{1D58}', 'u'),
	('\u{1D5B}', 'v'),
	('\u{02B7}', 'w'),
	('\u{02E3}', 'x'),
	('\u{02B8}', 'y'),
	('\u{1DBB}', 'z'),
	('\u{1D40}', 'T'),
];

/// The subscript characters, each with what it is in a script.
const SUBSCRIPTS: &[(char, char)] = &[
	('\u{2080}', '0'),
	('\u{2081}', '1'),
	('\u{2082}', '2'),
	('\u{2083}', '3'),
	('\u{2084}', '4'),
	('\u{2085}', '5'),
	('\u{2086}', '6'),
	('\u{2087}', '7'),
	('\u{2088}', '8'),
	('\u{2089}', '9'),
	('\u{208A}', '+'),
	('\u{208B}', '-'),
	('\u{208C}', '='),
	('\u{208D}', '('),
	('\u{208E}', ')'),
	('\u{2090}', 'a'),
	('\u{2091}', 'e'),
	('\u{2092}', 'o'),
	('\u{2093}', 'x'),
	('\u{2095}', 'h'),
	('\u{2096}', 'k'),
	('\u{2097}', 'l'),
	('\u{2098}', 'm'),
	('\u{2099}', 'n'),
	('\u{209A}', 'p'),
	('\u{209B}', 's'),
	('\u{209C}', 't'),
	('\u{1D62}', 'i'),
	('\u{2C7C}', 'j'),
	('\u{1D63}', 'r'),
	('\u{1D64}', 'u'),
	('\u{1D65}', 'v'),
];

/// What `c` is in a script, and whether it is a superscript, if it is a superscript or a subscript character.
pub(crate) fn script_char(c: char) -> Option<(char, bool)> {
	if let Some(&(_, plain)) = SUPERSCRIPTS.iter().find(|(other, _)| *other == c) {
		return Some((plain, true));
	}
	SUBSCRIPTS.iter().find(|(other, _)| *other == c).map(|&(_, plain)| (plain, false))
}

/// The fractions that are one character, each with its numerator and its denominator.
const FRACTIONS: &[(char, &str, &str)] = &[
	('\u{00BD}', "1", "2"),
	('\u{2153}', "1", "3"),
	('\u{2154}', "2", "3"),
	('\u{00BC}', "1", "4"),
	('\u{00BE}', "3", "4"),
	('\u{2155}', "1", "5"),
	('\u{2156}', "2", "5"),
	('\u{2157}', "3", "5"),
	('\u{2158}', "4", "5"),
	('\u{2159}', "1", "6"),
	('\u{215A}', "5", "6"),
	('\u{2150}', "1", "7"),
	('\u{215B}', "1", "8"),
	('\u{215C}', "3", "8"),
	('\u{215D}', "5", "8"),
	('\u{215E}', "7", "8"),
	('\u{2151}', "1", "9"),
	('\u{2152}', "1", "10"),
	('\u{2189}', "0", "3"),
];

/// The numerator and the denominator of `c`, if it is a fraction.
pub(crate) fn fraction_char(c: char) -> Option<(&'static str, &'static str)> {
	FRACTIONS.iter().find(|(other, ..)| *other == c).map(|&(_, numerator, denominator)| (numerator, denominator))
}

/// True for a character that is a script or a fraction.
pub(crate) fn is_notation(c: char) -> bool {
	!c.is_ascii() && (script_char(c).is_some() || fraction_char(c).is_some())
}

/// How many of `chars` from the first on are scripts on the same side as it: a superscript and a subscript are two scripts.
pub(crate) fn script_run(chars: impl IntoIterator<Item = char>) -> usize {
	let mut sides = chars.into_iter().map(|c| script_char(c).map(|(_, superscript)| superscript)).peekable();
	let Some(&first @ Some(_)) = sides.peek() else { return 0 };
	sides.take_while(|side| *side == first).count()
}

/// True if a script character straight after `node` is on it: not after what opens something, or separates it from what is before.
pub(crate) fn bears_script(node: &Node) -> bool {
	let NodeKind::Operator(op) = &node.kind else { return true };
	!matches!(
		operator_class(op),
		OperatorClass::Open | OperatorClass::OpenQuote | OperatorClass::Separator | OperatorClass::Invisible
	)
}

impl Sink<'_> {
	/// The row of a script that `chars`, which are script characters, are, with where each of them is. The first thing in it has the id `first`, if there is one.
	pub(crate) fn script_row(&mut self, chars: &[(Span, char)], mut first: Option<NodeId>) -> Node {
		let plain = |c: char| script_char(c).map_or(c, |(plain, _)| plain);
		let mut items = Vec::new();
		let mut rest = chars;
		while let [(span, c), ..] = rest {
			let id = first.take().unwrap_or_else(|| self.fresh());
			let c = plain(*c);
			let digits = rest.iter().take_while(|(_, c)| plain(*c).is_ascii_digit()).count();
			if digits == 0 {
				let (kind, label) = if c.is_ascii_alphabetic() {
					(NodeKind::Identifier(c.to_string()), "letter")
				} else if DEGREE.starts_with(c) {
					(NodeKind::Operator(RING.to_string()), "degree sign")
				} else {
					(NodeKind::Operator(canonical_operator(&c.to_string()).to_string()), "operator")
				};
				self.seg(*span, id, Part::Atom, label);
				items.push(self.node_with(id, kind, *span));
				rest = &rest[1..];
				continue;
			}
			for ((span, _), k) in rest[..digits].iter().zip(0..) {
				self.seg(*span, id, Part::Char(k), "digit");
			}
			let number = NodeKind::Number(rest[..digits].iter().map(|(_, c)| plain(*c)).collect());
			items.push(self.node_with(id, number, cover(&rest[..digits])));
			rest = &rest[digits..];
		}
		self.node(NodeKind::Row(items), cover(chars))
	}

	/// `row` as a script on `base`, or on nothing if there is none. The base may have the other script already, or primes, which a superscript goes after. What this gives is an item of a row nested `depth` constructs deep; the caller has asked [`Sink::can_wrap`] about the base.
	pub(crate) fn script_on(&mut self, base: Option<Node>, row: Node, superscript: bool, depth: usize) -> Node {
		let span = self.span(row.id);
		let mut base = base.unwrap_or_else(|| self.empty_row(span.start));
		let whole = self.span(base.id).cover(span);
		if let NodeKind::Scripts { base: inner, mut sub, mut sup, open: None } = base.kind {
			let slot = if superscript { &mut sup } else { &mut sub };
			let row = match slot.take() {
				None => Ok(row),
				Some(before) if superscript && is_primes(&before) => match row.kind {
					NodeKind::Row(more) => Ok(self.extend_row(*before, more, span.end)),
					kind => Ok(Node { id: row.id, kind }),
				},
				Some(before) => {
					*slot = Some(before);
					Err(row)
				}
			};
			match row {
				Ok(row) => {
					*slot = Some(Box::new(row));
					let kind = NodeKind::Scripts { base: inner, sub, sup, open: None };
					let node = self.node_with(base.id, kind, whole);
					return self.item(node, depth);
				}
				Err(row) => {
					base.kind = NodeKind::Scripts { base: inner, sub, sup, open: None };
					return self.new_script(base, row, superscript, whole, depth);
				}
			}
		}
		self.new_script(base, row, superscript, whole, depth)
	}

	fn new_script(&mut self, base: Node, row: Node, superscript: bool, span: Span, depth: usize) -> Node {
		let row = Some(Box::new(row));
		let (sub, sup) = if superscript { (None, row) } else { (row, None) };
		let node = self.node(NodeKind::Scripts { base: Box::new(base), sub, sup, open: None }, span);
		self.item(node, depth)
	}

	/// The fraction that `c`, which is at `span`, is, if it is one: the node `id`, or a new one, as an item of a row nested `depth` constructs deep.
	pub(crate) fn fraction_char(&mut self, id: Option<NodeId>, c: char, span: Span, depth: usize) -> Option<Node> {
		let (numerator, denominator) = fraction_char(c)?;
		let id = id.unwrap_or_else(|| self.fresh());
		self.seg(span, id, Part::Before(Slot::Denominator), "fraction");
		let mut part = |digits: &str| {
			let number = self.node(NodeKind::Number(digits.to_string()), span);
			Box::new(self.node(NodeKind::Row(vec![number]), span))
		};
		let (numerator, denominator) = (part(numerator), Some(part(denominator)));
		let node = self.node_with(id, NodeKind::Fraction { numerator, denominator, closed: true }, span);
		Some(self.item(node, depth))
	}
}

fn cover(chars: &[(Span, char)]) -> Span {
	match chars {
		[(first, _), .., (last, _)] => first.cover(*last),
		[(only, _)] => *only,
		[] => Span::default(),
	}
}
