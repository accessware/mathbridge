//! Letters in a typeface: bold, double-struck, script, Fraktur, and sans serif.
//!
//! The tree holds such a letter as its character in Unicode's Mathematical Alphanumeric Symbols, `𝐯` or `ℝ`, which is how MathML writes it too, so that the face is part of the letter wherever the letter goes. Italic is not a face here: letters in mathematics are italic anyway, and the Nemeth Code (Rule 7.4.3) and UEB (RUEB 9.1.1) both say to leave that out. An italic letter is read as the plain one, a bold italic one as bold.

use crate::{
	letters,
	symbols::single_char,
	tree::{Node, NodeKind},
};

/// A typeface that braille can show.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Face {
	Bold,
	DoubleStruck,
	Script,
	Fraktur,
	SansSerif,
}

impl Face {
	/// What the face is called in a message.
	pub(crate) fn name(self) -> &'static str {
		match self {
			Face::Bold => "bold",
			Face::DoubleStruck => "double-struck",
			Face::Script => "script",
			Face::Fraktur => "Fraktur",
			Face::SansSerif => "sans-serif",
		}
	}
}

/// What a typeface named as MathML's `mathvariant` names it makes of a letter here. Office Math names its typefaces the same way, and gives bold apart from them: see [`Variant::bold`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Variant {
	/// The plain letter: upright and italic are the same here.
	Plain,
	/// A face that braille shows.
	Face(Face),
	/// Bold and another face together, which are not written: the other face, without the bold.
	WithoutBold(Face),
	/// A face that braille does not show, such as monospace.
	Unknown,
}

/// What is said where bold and another face are given together.
pub(crate) const BOLD_LEFT_OUT: &str = "bold and another typeface together are not supported; the bold was left out";

impl Variant {
	/// The typeface with this `mathvariant` name.
	pub(crate) fn named(name: &str) -> Variant {
		match name.trim() {
			"normal" | "italic" => Variant::Plain,
			"bold" | "bold-italic" => Variant::Face(Face::Bold),
			"double-struck" => Variant::Face(Face::DoubleStruck),
			"script" => Variant::Face(Face::Script),
			"fraktur" => Variant::Face(Face::Fraktur),
			"sans-serif" | "sans-serif-italic" => Variant::Face(Face::SansSerif),
			"bold-script" => Variant::WithoutBold(Face::Script),
			"bold-fraktur" => Variant::WithoutBold(Face::Fraktur),
			"bold-sans-serif" | "sans-serif-bold-italic" => Variant::WithoutBold(Face::SansSerif),
			_ => Variant::Unknown,
		}
	}

	/// The same in bold.
	pub(crate) fn bold(self) -> Variant {
		match self {
			Variant::Plain | Variant::Face(Face::Bold) => Variant::Face(Face::Bold),
			Variant::Face(face) | Variant::WithoutBold(face) => Variant::WithoutBold(face),
			Variant::Unknown => Variant::Unknown,
		}
	}

	/// The face that is written, if any.
	pub(crate) fn face(self) -> Option<Face> {
		match self {
			Variant::Face(face) | Variant::WithoutBold(face) => Some(face),
			Variant::Plain | Variant::Unknown => None,
		}
	}
}

/// Puts the letters and numerals of `items` in `face`, as LaTeX's `\mathbf` and AsciiMath's `bb` do. True if something in them is neither, and was left as it is.
pub(crate) fn apply(face: Face, items: &mut [Node]) -> bool {
	let mut others = false;
	for item in items {
		let styled = match &item.kind {
			NodeKind::Identifier(text) => single_char(text)
				.filter(|&c| letters::letter_spelling(c).is_some())
				.and_then(|c| styled(face, c))
				.map(|c| NodeKind::Identifier(c.to_string())),
			NodeKind::Number(text) => styled_number(face, text).map(NodeKind::Number),
			_ => None,
		};
		match styled {
			Some(kind) => item.kind = kind,
			None => others = true,
		}
	}
	others
}

/// Where each style of Latin letters begins: 52 code points each, A to Z and then a to z.
const LATIN: u32 = 0x1D400;

/// The styles of Latin letters, in Unicode's order.
const LATIN_STYLES: [Style; 13] = [
	Style::Face(Face::Bold),
	Style::Italic,
	Style::Italic2(Face::Bold),
	Style::Face(Face::Script),
	Style::Other,
	Style::Face(Face::Fraktur),
	Style::Face(Face::DoubleStruck),
	Style::Other,
	Style::Face(Face::SansSerif),
	Style::Other,
	Style::Italic2(Face::SansSerif),
	Style::Other,
	Style::Other,
];

/// Where each style of Greek letters begins, 58 code points each.
const GREEK: u32 = 0x1D6A8;

/// The styles of Greek letters, in Unicode's order.
const GREEK_STYLES: [Style; 5] =
	[Style::Face(Face::Bold), Style::Italic, Style::Italic2(Face::Bold), Style::Other, Style::Other];

/// The letters of one style of Greek, in Unicode's order.
const GREEK_ORDER: [char; 58] = [
	'Α', 'Β', 'Γ', 'Δ', 'Ε', 'Ζ', 'Η', 'Θ', 'Ι', 'Κ', 'Λ', 'Μ', 'Ν', 'Ξ', 'Ο', 'Π', 'Ρ', 'ϴ', 'Σ', 'Τ', 'Υ', 'Φ', 'Χ',
	'Ψ', 'Ω', '∇', 'α', 'β', 'γ', 'δ', 'ε', 'ζ', 'η', 'θ', 'ι', 'κ', 'λ', 'μ', 'ν', 'ξ', 'ο', 'π', 'ρ', 'ς', 'σ', 'τ',
	'υ', 'φ', 'χ', 'ψ', 'ω', '∂', 'ϵ', 'ϑ', 'ϰ', 'ϕ', 'ϱ', 'ϖ',
];

/// Letters that Unicode had before it had the block, and that stand in for the holes in it.
const EARLIER: [(char, Style, char); 24] = [
	('ℎ', Style::Italic, 'h'),
	('ℬ', Style::Face(Face::Script), 'B'),
	('ℰ', Style::Face(Face::Script), 'E'),
	('ℱ', Style::Face(Face::Script), 'F'),
	('ℋ', Style::Face(Face::Script), 'H'),
	('ℐ', Style::Face(Face::Script), 'I'),
	('ℒ', Style::Face(Face::Script), 'L'),
	('ℳ', Style::Face(Face::Script), 'M'),
	('ℛ', Style::Face(Face::Script), 'R'),
	('ℯ', Style::Face(Face::Script), 'e'),
	('ℊ', Style::Face(Face::Script), 'g'),
	('ℴ', Style::Face(Face::Script), 'o'),
	('ℭ', Style::Face(Face::Fraktur), 'C'),
	('ℌ', Style::Face(Face::Fraktur), 'H'),
	('ℑ', Style::Face(Face::Fraktur), 'I'),
	('ℜ', Style::Face(Face::Fraktur), 'R'),
	('ℨ', Style::Face(Face::Fraktur), 'Z'),
	('ℂ', Style::Face(Face::DoubleStruck), 'C'),
	('ℍ', Style::Face(Face::DoubleStruck), 'H'),
	('ℕ', Style::Face(Face::DoubleStruck), 'N'),
	('ℙ', Style::Face(Face::DoubleStruck), 'P'),
	('ℚ', Style::Face(Face::DoubleStruck), 'Q'),
	('ℝ', Style::Face(Face::DoubleStruck), 'R'),
	('ℤ', Style::Face(Face::DoubleStruck), 'Z'),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Style {
	Face(Face),
	/// Italic, which is no face.
	Italic,
	/// Italic and a face, which is that face.
	Italic2(Face),
	/// A style this crate does not write, such as bold script.
	Other,
}

/// The style and the plain letter of a styled letter.
fn decompose(c: char) -> Option<(Style, char)> {
	if let Some(&(_, style, plain)) = EARLIER.iter().find(|(e, _, _)| *e == c) {
		return Some((style, plain));
	}
	let code = c as u32;
	if (LATIN..LATIN + 52 * 13).contains(&code) {
		let (style, index) = ((code - LATIN) / 52, (code - LATIN) % 52);
		let plain = (if index < 26 { b'A' + index as u8 } else { b'a' + (index - 26) as u8 }) as char;
		let style = LATIN_STYLES[style as usize];
		// Where an earlier letter stands in, the code point is reserved.
		let reserved = EARLIER.iter().any(|&(_, s, p)| s == style && p == plain);
		return (!reserved).then_some((style, plain));
	}
	if (GREEK..GREEK + 58 * 5).contains(&code) {
		let (style, index) = ((code - GREEK) / 58, (code - GREEK) % 58);
		return Some((GREEK_STYLES[style as usize], GREEK_ORDER[index as usize]));
	}
	None
}

/// The face and the plain letter of a letter in one of the faces, if it is one.
pub(crate) fn split(c: char) -> Option<(Face, char)> {
	match decompose(c)? {
		(Style::Face(face) | Style::Italic2(face), plain) => Some((face, plain)),
		_ => None,
	}
}

/// The letter `c` in `face`, if Unicode has it.
pub(crate) fn styled(face: Face, c: char) -> Option<char> {
	if let Some(&(earlier, _, _)) = EARLIER.iter().find(|(_, style, plain)| *style == Style::Face(face) && *plain == c)
	{
		return Some(earlier);
	}
	let index = if c.is_ascii_uppercase() {
		c as u32 - 'A' as u32
	} else if c.is_ascii_lowercase() {
		c as u32 - 'a' as u32 + 26
	} else {
		let index = GREEK_ORDER.iter().position(|&g| g == c)? as u32;
		let style = GREEK_STYLES.iter().position(|&s| s == Style::Face(face))? as u32;
		return char::from_u32(GREEK + 58 * style + index);
	};
	let style = LATIN_STYLES.iter().position(|&s| s == Style::Face(face))? as u32;
	char::from_u32(LATIN + 52 * style + index)
}

/// Where the digits in a face begin, ten code points each: bold, double-struck, sans-serif, sans-serif bold, and monospace. There are no script or Fraktur digits.
const DIGITS: u32 = 0x1D7CE;

/// The faces of the digits, in Unicode's order. Sans-serif bold and monospace are not written.
const DIGIT_STYLES: [Style; 5] = [
	Style::Face(Face::Bold),
	Style::Face(Face::DoubleStruck),
	Style::Face(Face::SansSerif),
	Style::Other,
	Style::Other,
];

/// The face and the plain digit of a digit in one of the faces, if it is one.
pub(crate) fn split_digit(c: char) -> Option<(Face, char)> {
	let code = c as u32;
	if !(DIGITS..DIGITS + 50).contains(&code) {
		return None;
	}
	let Style::Face(face) = DIGIT_STYLES[((code - DIGITS) / 10) as usize] else { return None };
	Some((face, char::from_digit((code - DIGITS) % 10, 10)?))
}

/// The digit `c` in `face`, if Unicode has it.
pub(crate) fn styled_digit(face: Face, c: char) -> Option<char> {
	let digit = c.to_digit(10)?;
	let style = DIGIT_STYLES.iter().position(|&s| s == Style::Face(face))? as u32;
	char::from_u32(DIGITS + 10 * style + digit)
}

/// The face of a numeral whose digits are all in one, and the numeral in plain digits. Its other characters, such as a decimal point, have no face. None for a numeral with no digit in a face, or digits in more than one face or none.
pub(crate) fn split_number(text: &str) -> Option<(Face, String)> {
	let mut face = None;
	let mut plain = String::with_capacity(text.len());
	for c in text.chars() {
		if let Some((f, digit)) = split_digit(c) {
			if face.is_some_and(|other| other != f) {
				return None;
			}
			face = Some(f);
			plain.push(digit);
		} else if c.is_ascii_digit() {
			return None;
		} else {
			plain.push(c);
		}
	}
	Some((face?, plain))
}

/// `text` with its digits in `face`, if Unicode has them in it.
pub(crate) fn styled_number(face: Face, text: &str) -> Option<String> {
	text.chars().map(|c| if c.is_ascii_digit() { styled_digit(face, c) } else { Some(c) }).collect()
}

/// The letter that `c` is read as, if not itself: an italic letter is the plain one, and a letter in italic and a face is the letter in the face.
pub(crate) fn normalize(c: char) -> Option<char> {
	match decompose(c)? {
		(Style::Italic, plain) => Some(plain),
		(Style::Italic2(face), plain) => styled(face, plain),
		_ => None,
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	const FACES: [Face; 5] = [Face::Bold, Face::DoubleStruck, Face::Script, Face::Fraktur, Face::SansSerif];

	#[test]
	fn every_latin_letter_in_every_face() {
		for face in FACES {
			for plain in ('A'..='Z').chain('a'..='z') {
				let c = styled(face, plain).unwrap_or_else(|| panic!("{plain} in {face:?}"));
				assert_eq!(split(c), Some((face, plain)), "{c}");
				assert_eq!(normalize(c), None);
			}
		}
	}

	#[test]
	fn the_letters_unicode_had_before() {
		assert_eq!(styled(Face::DoubleStruck, 'R'), Some('ℝ'));
		assert_eq!(styled(Face::DoubleStruck, 'N'), Some('ℕ'));
		assert_eq!(styled(Face::Script, 'L'), Some('ℒ'));
		assert_eq!(styled(Face::Fraktur, 'R'), Some('ℜ'));
		assert_eq!(split('ℝ'), Some((Face::DoubleStruck, 'R')));
		assert_eq!(split('ℊ'), Some((Face::Script, 'g')));
		// The reserved code points in the block are left alone.
		assert_eq!(split('\u{1D53A}'), None, "double-struck C is ℂ");
	}

	#[test]
	fn bold_greek() {
		assert_eq!(styled(Face::Bold, 'α'), Some('𝛂'));
		assert_eq!(styled(Face::Bold, 'Ω'), Some('𝛀'));
		assert_eq!(styled(Face::Bold, 'ϵ'), Some('𝛜'));
		assert_eq!(styled(Face::Bold, 'ϕ'), Some('𝛟'));
		assert_eq!(split('𝛂'), Some((Face::Bold, 'α')));
		assert_eq!(split('𝛆'), Some((Face::Bold, 'ε')));
		assert_eq!(styled(Face::Script, 'α'), None);
		assert_eq!(styled(Face::Bold, 'é'), None);
	}

	#[test]
	fn digits() {
		assert_eq!(styled_digit(Face::Bold, '0'), Some('𝟎'));
		assert_eq!(styled_digit(Face::DoubleStruck, '1'), Some('𝟙'));
		assert_eq!(styled_digit(Face::SansSerif, '9'), Some('𝟫'));
		assert_eq!(styled_digit(Face::Script, '2'), None);
		assert_eq!(styled_digit(Face::Bold, 'x'), None);
		for face in [Face::Bold, Face::DoubleStruck, Face::SansSerif] {
			for digit in '0'..='9' {
				assert_eq!(split_digit(styled_digit(face, digit).unwrap()), Some((face, digit)));
			}
		}
		assert_eq!(split_digit('𝟬'), None, "sans-serif bold is not written");
		assert_eq!(split_digit('0'), None);
		assert_eq!(styled_number(Face::Bold, "3.5"), Some("𝟑.𝟓".to_string()));
		assert_eq!(split_number("𝟑.𝟓"), Some((Face::Bold, "3.5".to_string())));
		assert_eq!(split_number("𝟑5"), None, "one digit is plain");
		assert_eq!(split_number("𝟑𝟛"), None, "two faces");
		assert_eq!(split_number("35"), None);
	}

	#[test]
	fn italic_is_no_face() {
		assert_eq!(normalize('𝑥'), Some('x'));
		assert_eq!(normalize('ℎ'), Some('h'));
		assert_eq!(normalize('𝜋'), Some('π'));
		assert_eq!(normalize('𝒗'), Some('𝐯'), "bold italic is bold");
		assert_eq!(normalize('𝜶'), Some('𝛂'));
		assert_eq!(split('𝒗'), Some((Face::Bold, 'v')));
		assert_eq!(split('𝑥'), None);
		assert_eq!(normalize('x'), None);
		assert_eq!(normalize('𝐯'), None);
		assert_eq!(split('𝓿'), None, "bold script is not written");
	}
}
