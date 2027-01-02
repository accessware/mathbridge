//! Braille cells and their two text encodings.
//!
//! This module is shared by every braille code. It knows what a cell is and how cells are written as text; it knows nothing about what any cell means.
//!
//! # Encodings
//!
//! * **Unicode braille**: the Braille Patterns block. A six-dot cell is U+2800 plus a bit mask in which bit 0 is dot 1 and bit 5 is dot 6. One cell is one `char`, three UTF-8 bytes, and one UTF-16 unit.
//! * **ASCII braille** (North American Braille ASCII, the encoding of BRF files): each of the 64 cells is one ASCII character from U+0020 to U+005F. Lower-case letters and `` ` { | } ~ `` stand for the same cells as their upper-case counterparts `@ [ \ ] ^`. One cell is one byte.
//!
//! The 64-character table below is the de facto standard one. It was checked against the liblouis display table `en-us-brf.dis` and BANA's Computer Braille Code (2000); see `docs/research.md`.

use std::fmt;

use crate::text::Span;

/// ASCII braille, indexed by dot mask.
const ASCII: &[u8; 64] = b" A1B'K2L@CIF/MSP\"E3H9O6R^DJG>NTQ,*5<-U8V.%[$+X!&;:4\\0Z7(_?W]#Y)=";

/// The cell each ASCII braille character stands for: `ASCII` the other way round.
const FROM_ASCII: [Option<Cell>; 128] = {
	let mut cells = [None; 128];
	let mut i = 0;
	while i < 64 {
		cells[ASCII[i] as usize] = Some(Cell(i as u8));
		i += 1;
	}
	cells
};

/// A sign of a braille code: a printed character and the cells that stand for it. Nemeth and UEB keep their tables of them in their own `symbols`.
#[derive(PartialEq, Eq, Debug)]
pub(crate) struct Sign {
	/// The character, as the tree stores it.
	pub(crate) print: &'static str,
	/// The cells, in ASCII braille.
	pub(crate) braille: &'static str,
	/// What the sign is called in messages and segment labels.
	pub(crate) name: &'static str,
}

/// A sign for a table. Braille that is not ASCII braille does not compile.
pub(crate) const fn sign(print: &'static str, braille: &'static str, name: &'static str) -> Sign {
	Sign { print, braille: Cell::checked(braille), name }
}

/// The sign of `table` for a printed character.
pub(crate) fn sign_for(table: &'static [Sign], print: &str) -> Option<&'static Sign> {
	table.iter().find(|s| s.print == print)
}

/// The longest sign of `table` whose cells are those at `i`, where `cell` gives the cell at each place; of two as long, the first. So which sign is read does not hang on the order of the table.
pub(crate) fn longest_sign_at(
	table: &'static [Sign],
	cell: impl Fn(usize) -> Option<Cell>,
	i: usize,
) -> Option<&'static Sign> {
	let spells = |sign: &&Sign| sign.braille.bytes().enumerate().all(|(k, b)| cell(i + k) == Some(Cell::ascii(b)));
	// `max_by_key` gives the last of equals, which is the first of the table read backwards.
	table.iter().rev().filter(spells).max_by_key(|sign| sign.braille.len())
}

/// A six-dot braille cell.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Cell(u8);

impl Cell {
	/// The blank cell (no dots).
	pub const BLANK: Cell = Cell(0);

	/// The cell with the given dots raised, written as digits: `"3456"`. Characters other than `1` to `6` are ignored.
	pub const fn from_dots(dots: &str) -> Cell {
		let bytes = dots.as_bytes();
		let mut mask = 0u8;
		let mut i = 0;
		while i < bytes.len() {
			let b = bytes[i];
			if b >= b'1' && b <= b'6' {
				mask |= 1 << (b - b'1');
			}
			i += 1;
		}
		Cell(mask)
	}

	/// The cell an ASCII braille character stands for, for a character known to be one: in a constant, or a letter. [`Cell::from_ascii`] is the public form.
	///
	/// Panics (at compile time, when used in a constant) if `c` is not an ASCII braille character.
	pub(crate) const fn ascii(c: u8) -> Cell {
		match Cell::from_ascii_byte(c) {
			Some(cell) => cell,
			None => panic!("not an ASCII braille character"),
		}
	}

	const fn from_ascii_byte(c: u8) -> Option<Cell> {
		// Fold U+0060..=U+007E onto U+0040..=U+005E.
		let c = if c >= 0x60 && c <= 0x7E { c - 0x20 } else { c };
		if c < 128 { FROM_ASCII[c as usize] } else { None }
	}

	/// `text`, which has to be ASCII braille: in a constant, anything else does not compile. The tables of signs are made with this, so that a mistake in one is found at once and not left out of what is written.
	pub(crate) const fn checked(text: &'static str) -> &'static str {
		let bytes = text.as_bytes();
		let mut i = 0;
		while i < bytes.len() {
			if !Cell::is_ascii_braille(bytes[i]) {
				panic!("not ASCII braille");
			}
			i += 1;
		}
		text
	}

	/// Whether `b` is an ASCII braille character.
	pub(crate) const fn is_ascii_braille(b: u8) -> bool {
		Cell::from_ascii_byte(b).is_some()
	}

	/// The same as [`Cell::checked`] for the second of each pair in `table`.
	pub(crate) const fn check_pairs<T>(table: &[(T, &'static str)]) {
		let mut i = 0;
		while i < table.len() {
			Cell::checked(table[i].1);
			i += 1;
		}
	}

	/// The cells of `text`, which is ASCII braille from a table or a constant of this crate.
	///
	/// Panics if it is not, which is a mistake in the crate: such a character was once left out without a word.
	pub(crate) fn of_table(text: &str) -> Vec<Cell> {
		text.chars()
			.map(|c| Cell::from_ascii(c).unwrap_or_else(|| panic!("{c:?} in {text:?} is not ASCII braille")))
			.collect()
	}

	/// The cell an ASCII braille character stands for.
	pub fn from_ascii(c: char) -> Option<Cell> {
		u8::try_from(c).ok().and_then(Cell::from_ascii_byte)
	}

	/// The cell a Unicode braille pattern stands for. Patterns with dot 7 or dot 8 are not six-dot cells and give `None`.
	pub fn from_unicode(c: char) -> Option<Cell> {
		let code = c as u32;
		(0x2800..=0x283F).contains(&code).then(|| Cell((code - 0x2800) as u8))
	}

	/// The dot mask: bit 0 is dot 1, bit 5 is dot 6.
	pub fn mask(self) -> u8 {
		self.0
	}

	/// The Unicode braille pattern for this cell.
	pub fn to_unicode(self) -> char {
		char::from_u32(0x2800 + self.0 as u32).expect("U+2800..=U+283F are all valid")
	}

	/// The ASCII braille character for this cell (upper case for letters).
	pub fn to_ascii(self) -> char {
		ASCII[self.0 as usize] as char
	}

	/// The raised dots as digits, for example `"3456"`. The blank cell gives an empty string.
	pub fn dots(self) -> String {
		(0..6).filter(|i| self.0 & (1 << i) != 0).map(|i| (b'1' + i) as char).collect()
	}
}

impl fmt::Debug for Cell {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "{}(dots {})", self.to_unicode(), self.dots())
	}
}

/// How braille cells are written as text. See the [module docs](self).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
#[non_exhaustive]
pub enum BrailleEncoding {
	/// Unicode braille patterns.
	#[default]
	Unicode,
	/// North American Braille ASCII.
	Ascii,
}

impl BrailleEncoding {
	/// Guesses the encoding of `text`: Unicode if it contains any braille pattern, ASCII otherwise.
	pub fn detect(text: &str) -> BrailleEncoding {
		if text.chars().any(|c| ('\u{2800}'..='\u{28FF}').contains(&c)) {
			BrailleEncoding::Unicode
		} else {
			BrailleEncoding::Ascii
		}
	}

	/// The cell `c` stands for in this encoding. In both encodings an ASCII space is the blank cell.
	pub fn decode(self, c: char) -> Option<Cell> {
		match self {
			BrailleEncoding::Unicode if c == ' ' => Some(Cell::BLANK),
			BrailleEncoding::Unicode => Cell::from_unicode(c),
			BrailleEncoding::Ascii => Cell::from_ascii(c),
		}
	}

	/// How this encoding writes `cell`. Letters come out in lower case in ASCII braille, which is how braille examples are usually printed.
	pub fn encode(self, cell: Cell) -> char {
		match self {
			BrailleEncoding::Unicode => cell.to_unicode(),
			BrailleEncoding::Ascii => cell.to_ascii().to_ascii_lowercase(),
		}
	}
}

/// Rewrites ASCII braille as Unicode braille. Characters that are not ASCII braille are copied unchanged.
pub fn ascii_to_unicode(text: &str) -> String {
	text.chars().map(|c| Cell::from_ascii(c).map_or(c, Cell::to_unicode)).collect()
}

/// Rewrites Unicode braille as ASCII braille (lower-case letters). Characters that are not six-dot braille patterns are copied unchanged.
pub fn unicode_to_ascii(text: &str) -> String {
	text.chars().map(|c| Cell::from_unicode(c).map_or(c, |cell| BrailleEncoding::Ascii.encode(cell))).collect()
}

/// The cell `c` stands for, read as `encoding`, or with none given, as what it is: a braille pattern as Unicode braille and anything else as ASCII braille. White space is a blank cell in both.
pub(crate) fn decode(c: char, encoding: Option<BrailleEncoding>) -> Option<Cell> {
	match encoding {
		_ if c.is_ascii_whitespace() => Some(Cell::BLANK),
		Some(encoding) => encoding.decode(c),
		None => Cell::from_unicode(c).or_else(|| Cell::from_ascii(c)),
	}
}

/// The cells of `input`, each with the span of its character, read as [`decode`] reads them. A carriage return before a line feed is part of the one line break, and of its cell. Also the span of the first character of the fewer encoding, if `input` has no encoding given and mixes Unicode braille with ASCII braille. The blank pattern and white space belong to neither.
#[allow(clippy::type_complexity, reason = "cells with their spans, and a span")]
pub(crate) fn cells(input: &str, encoding: Option<BrailleEncoding>) -> (Vec<(Option<Cell>, Span)>, Option<Span>) {
	let mut cells = Vec::with_capacity(input.len());
	let (mut unicode, mut ascii): ((usize, Option<Span>), (usize, Option<Span>)) = ((0, None), (0, None));
	let mut chars = input.char_indices().peekable();
	let mut line_break = None;
	while let Some((start, ch)) = chars.next() {
		if ch == '\r' && chars.peek().is_some_and(|&(_, next)| next == '\n') {
			line_break = Some(start);
			continue;
		}
		let span = Span::new(line_break.take().unwrap_or(start), start + ch.len_utf8());
		let cell = decode(ch, encoding);
		if encoding.is_none() && cell.is_some_and(|cell| cell != Cell::BLANK) {
			let kind = if Cell::from_unicode(ch).is_some() { &mut unicode } else { &mut ascii };
			kind.0 += 1;
			kind.1.get_or_insert(span);
		}
		cells.push((cell, span));
	}
	let mixed = match (unicode, ascii) {
		((u, Some(first)), (a, Some(_))) if u < a => Some(first),
		((_, Some(_)), (_, Some(first))) => Some(first),
		_ => None,
	};
	(cells, mixed)
}

/// Reports that Unicode braille and ASCII braille are mixed in what `parsed` was read from, at `span`.
#[cfg(any(feature = "nemeth", feature = "ueb"))]
pub(crate) fn report_mixed(parsed: &mut crate::Parsed, span: crate::text::Span) {
	let message =
		"Unicode braille and ASCII braille are mixed here; each character was read as the braille it stands for";
	let at = parsed.diagnostics.partition_point(|d| d.span.is_some_and(|other| other.start < span.start));
	let diagnostic = crate::diag::Diagnostic::new(crate::diag::DiagnosticCode::MixedBraille, span, message);
	parsed.diagnostics.insert(at, diagnostic.with_alternatives(&["print"]));
}

#[cfg(test)]
mod tests {
	use super::*;

	/// The longest sign is read whatever the order of the table, and of two alike the first.
	#[test]
	fn the_longest_sign_is_read_in_either_order() {
		static SHORT_FIRST: [Sign; 3] = [sign("a", "44", "short"), sign("b", "444", "long"), sign("c", "444", "alike")];
		static LONG_FIRST: [Sign; 2] = [sign("b", "444", "long"), sign("a", "44", "short")];
		let cells: Vec<Cell> = Cell::of_table("4444");
		let at = |i: usize| cells.get(i).copied();
		assert_eq!(longest_sign_at(&SHORT_FIRST, at, 0).map(|s| s.name), Some("long"));
		assert_eq!(longest_sign_at(&LONG_FIRST, at, 0).map(|s| s.name), Some("long"));
		assert_eq!(longest_sign_at(&SHORT_FIRST, at, 2).map(|s| s.name), Some("short"));
		assert_eq!(longest_sign_at(&SHORT_FIRST, at, 4), None);
	}

	#[test]
	fn table_is_a_bijection() {
		let mut seen = std::collections::HashSet::new();
		for (mask, &b) in ASCII.iter().enumerate() {
			assert!((0x20..=0x5F).contains(&b));
			assert!(seen.insert(b), "duplicate {}", b as char);
			assert_eq!(Cell::from_ascii(b as char), Some(Cell(mask as u8)));
			assert_eq!(Cell(mask as u8).to_ascii(), b as char);
		}
	}

	#[test]
	fn unicode_round_trip() {
		for mask in 0..64u8 {
			let cell = Cell(mask);
			assert_eq!(Cell::from_unicode(cell.to_unicode()), Some(cell));
		}
		assert_eq!(Cell::from_unicode('\u{2840}'), None, "dot 7 is not a six-dot cell");
		assert_eq!(Cell::from_unicode('a'), None);
	}

	/// Cells whose dot numbers the Nemeth code book states in words or that can be read off its indicator list (Rule 2), against the table.
	#[test]
	fn known_cells() {
		let cases = [
			('#', "3456"), // numeric indicator
			('"', "5"),    // baseline indicator
			('^', "45"),   // superscript indicator
			(';', "56"),   // subscript indicator
			(',', "6"),    // capitalization indicator
			('.', "46"),   // decimal point, Greek-letter indicator
			('_', "456"),  // punctuation indicator
			('@', "4"),
			('?', "1456"),
			('/', "34"),
			('>', "345"),
			(']', "12456"),
			('<', "126"),
			('(', "12356"),
			(')', "23456"),
			('+', "346"),
			('-', "36"),
			('*', "16"),
			('=', "123456"),
			('1', "2"),
			('0', "356"),
			('a', "1"),
			('k', "13"),
		];
		for (ascii, dots) in cases {
			assert_eq!(Cell::from_ascii(ascii), Some(Cell::from_dots(dots)), "{ascii}");
			assert_eq!(Cell::from_dots(dots).dots(), dots);
		}
	}

	#[test]
	fn lower_case_and_high_punctuation_fold() {
		assert_eq!(Cell::from_ascii('k'), Cell::from_ascii('K'));
		assert_eq!(Cell::from_ascii('`'), Cell::from_ascii('@'));
		assert_eq!(Cell::from_ascii('{'), Cell::from_ascii('['));
		assert_eq!(Cell::from_ascii('|'), Cell::from_ascii('\\'));
		assert_eq!(Cell::from_ascii('}'), Cell::from_ascii(']'));
		assert_eq!(Cell::from_ascii('~'), Cell::from_ascii('^'));
		assert_eq!(Cell::from_ascii('\u{7F}'), None);
		assert_eq!(Cell::from_ascii('é'), None);
	}

	/// The same expressions as transcribed independently in the Nemeth code book (ASCII braille, via its SimBraille font) and in MathCAT's test suite (Unicode braille). They agree only if the table is right.
	#[test]
	fn agrees_with_independent_transcriptions() {
		// Nemeth 2022 Example 3-11 and MathCAT `num_indicator_9_a_14`: -1
		assert_eq!(ascii_to_unicode("-#1"), "⠤⠼⠂");
		// Nemeth 2022 Example 3-12 and MathCAT `num_indicator_9_a_15`: -.3
		assert_eq!(ascii_to_unicode("-#.3"), "⠤⠼⠨⠒");
		// Nemeth 2022 Example 3-15 and MathCAT `num_indicator_9_a_4`: y = 2 sin x
		assert_eq!(ascii_to_unicode("y .k #2sin x"), "⠽⠀⠨⠅⠀⠼⠆⠎⠊⠝⠀⠭");
		assert_eq!(unicode_to_ascii("⠽⠀⠨⠅⠀⠼⠆⠎⠊⠝⠀⠭"), "y .k #2sin x");
	}

	#[test]
	fn detection_and_decoding() {
		assert_eq!(BrailleEncoding::detect("⠼⠂"), BrailleEncoding::Unicode);
		assert_eq!(BrailleEncoding::detect("#1"), BrailleEncoding::Ascii);
		assert_eq!(BrailleEncoding::detect(""), BrailleEncoding::Ascii);
		assert_eq!(BrailleEncoding::Unicode.decode(' '), Some(Cell::BLANK));
		assert_eq!(BrailleEncoding::Unicode.decode('⠀'), Some(Cell::BLANK));
		assert_eq!(BrailleEncoding::Unicode.decode('#'), None);
		assert_eq!(BrailleEncoding::Ascii.decode('#'), Some(Cell::from_dots("3456")));
		assert_eq!(BrailleEncoding::Ascii.encode(Cell::from_dots("13")), 'k');
	}
}
