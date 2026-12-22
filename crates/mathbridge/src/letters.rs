//! The letters of braille that Nemeth and UEB have in common.
//!
//! Both codes write the English alphabet alike, a Greek letter as dots 4-6 and a letter cell, and a capital with dot 6 before it. What else goes around a letter (the English-letter indicator, the grade 1 indicator) is each code's own.

use crate::braille::Cell;

/// The Greek alphabet: lower case, capital, and the letter cell that follows the Greek-letter indicator. Nemeth Rule 6.1.4; *The Rules of Unified English Braille* (2024), 4.5.
pub(crate) static GREEK: &[(char, char, u8)] = &[
	('α', 'Α', b'a'),
	('β', 'Β', b'b'),
	('γ', 'Γ', b'g'),
	('δ', 'Δ', b'd'),
	('ϵ', 'Ε', b'e'),
	('ζ', 'Ζ', b'z'),
	('η', 'Η', b':'),
	('θ', 'Θ', b'?'),
	('ι', 'Ι', b'i'),
	('κ', 'Κ', b'k'),
	('λ', 'Λ', b'l'),
	('μ', 'Μ', b'm'),
	('ν', 'Ν', b'n'),
	('ξ', 'Ξ', b'x'),
	('ο', 'Ο', b'o'),
	('π', 'Π', b'p'),
	('ρ', 'Ρ', b'r'),
	('σ', 'Σ', b's'),
	('τ', 'Τ', b't'),
	('υ', 'Υ', b'u'),
	('ϕ', 'Φ', b'f'),
	('χ', 'Χ', b'&'),
	('ψ', 'Ψ', b'y'),
	('ω', 'Ω', b'w'),
];

/// The Nemeth code book prints epsilon as "ϵ or ε" with one braille symbol, and prints phi as ϕ. Unicode has two code points for each, so both are read as the standard letter. Rule 6.2.2 reserves the alternative-letter indicator for texts that give the two forms different meanings, which this crate cannot know; see `docs/limitations.md`.
pub(crate) fn greek_spelling_variant(c: char) -> char {
	match c {
		'ε' => 'ϵ',
		'φ' => 'ϕ',
		other => other,
	}
}

/// The lower-case English letter a cell stands for, if it is a letter cell.
pub(crate) fn cell_letter(cell: Cell) -> Option<char> {
	let c = cell.to_ascii();
	c.is_ascii_uppercase().then(|| c.to_ascii_lowercase())
}

/// Letters side by side in braille, each with the capital sign it has, or all of them after two capital signs.
pub(crate) struct Run {
	/// The letters, in capitals where they are.
	pub letters: String,
	/// The cells of each letter, with its capital signs.
	pub cells: Vec<(usize, usize)>,
	/// Where the cells end.
	pub end: usize,
	/// Two capital signs before it apply to all of it.
	pub all_capital: bool,
}

/// How a braille code writes capitals: its capital sign, which is dot 6 in Nemeth and UEB alike, and the fewest letters that two of them may stand before. That is two in Nemeth (Rule 5.3.2), where dot 6 is also the comma, so that `⠠⠠⠁` is a comma and a capital A; and one in UEB.
#[derive(Clone, Copy)]
pub(crate) struct Capitals {
	pub sign: Cell,
	pub fewest_after_two: usize,
}

/// The letters that begin at `i`, where `cell` gives the cell at each place, if any do.
pub(crate) fn run_at(cell: impl Fn(usize) -> Option<Cell>, i: usize, capitals: Capitals) -> Option<Run> {
	let all_capital = cell(i) == Some(capitals.sign) && cell(i + 1) == Some(capitals.sign);
	let mut run =
		Run { letters: String::new(), cells: Vec::new(), end: if all_capital { i + 2 } else { i }, all_capital };
	loop {
		let capital = !all_capital && cell(run.end) == Some(capitals.sign);
		let at = run.end + usize::from(capital);
		let Some(c) = cell(at).and_then(cell_letter) else { break };
		let from = if run.cells.is_empty() { i } else { run.end };
		run.letters.push(if capital || all_capital { c.to_ascii_uppercase() } else { c });
		run.cells.push((from, at + 1));
		run.end = at + 1;
	}
	let enough = if all_capital { capitals.fewest_after_two } else { 1 };
	(run.letters.len() >= enough).then_some(run)
}

/// The Greek letter a cell stands for after the Greek-letter indicator.
pub(crate) fn cell_greek(cell: Cell, capital: bool) -> Option<char> {
	GREEK.iter().find(|(_, _, b)| Cell::ascii(*b) == cell).map(|&(lower, upper, _)| if capital { upper } else { lower })
}

/// How a letter is written, apart from the English-letter indicator.
pub(crate) struct LetterSpelling {
	/// True for a Greek letter.
	pub(crate) greek: bool,
	/// True for a capital.
	pub(crate) capital: bool,
	/// The letter cell.
	pub(crate) cell: Cell,
}

/// Looks up a letter the renderer was given.
pub(crate) fn letter_spelling(c: char) -> Option<LetterSpelling> {
	if c.is_ascii_alphabetic() {
		let cell = Cell::ascii(c.to_ascii_uppercase() as u8);
		return Some(LetterSpelling { greek: false, capital: c.is_ascii_uppercase(), cell });
	}
	let c = greek_spelling_variant(c);
	GREEK.iter().find_map(|&(lower, upper, b)| {
		(c == lower || c == upper).then(|| LetterSpelling { greek: true, capital: c == upper, cell: Cell::ascii(b) })
	})
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_greek_table_has_no_duplicates() {
		for (i, a) in GREEK.iter().enumerate() {
			for b in &GREEK[i + 1..] {
				assert_ne!(a.0, b.0);
				assert_ne!(a.1, b.1);
				assert_ne!(a.2, b.2);
			}
		}
	}

	#[test]
	fn letters() {
		let s = letter_spelling('x').unwrap();
		assert!(!s.greek && !s.capital && s.cell == Cell::ascii(b'x'));
		let s = letter_spelling('Σ').unwrap();
		assert!(s.greek && s.capital && s.cell == Cell::ascii(b's'));
		assert!(letter_spelling('ε').unwrap().cell == Cell::ascii(b'e'));
		assert!(letter_spelling('φ').unwrap().cell == Cell::ascii(b'f'));
		assert!(letter_spelling('ϑ').is_none(), "alternative theta is not supported");
		assert!(letter_spelling('é').is_none());
		assert_eq!(cell_greek(Cell::ascii(b'?'), false), Some('θ'));
		assert_eq!(cell_greek(Cell::ascii(b'g'), true), Some('Γ'));
		assert_eq!(cell_greek(Cell::ascii(b'c'), false), None);
		assert_eq!(cell_letter(Cell::ascii(b'k')), Some('k'));
		assert_eq!(cell_letter(Cell::ascii(b'1')), None);
	}
}
