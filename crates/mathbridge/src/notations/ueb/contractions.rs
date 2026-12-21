//! Words of mathematics in their contracted form.
//!
//! GTM 1.7.6 prefers the words around mathematics "in their usual contracted form". Which contractions a word takes depends on how it is divided and pronounced (RUEB 10.7.3 and 10.11), which its letters do not say, so this crate contracts only the words in [`WORDS`], whose forms were worked out by hand from RUEB 10 and checked against its examples. Every other word is spelled out, in grade 1 mode.
//!
//! Each form is a list of pieces with spaces between them. A piece is letters written as they are, or letters, a bar, and the ASCII braille of the contraction for them.
//!
//! The list is not every word that UEB contracts, and should not be taken for a reference. These are left out by this crate's choice, not by any rule of UEB, which would contract them:
//!
//! * Words whose contraction is a letter on its own, as `x` is for `it` (RUEB 10.1), or letters, as `ab` is for `about` (RUEB 10.9). The reader would take those for letters that stand for quantities.
//! * Words in a script or an index, though GTM 1.7.9 does write the `cone` of `V_cone` in full.
//! * Words with a capital, an apostrophe, or a hyphen.

use std::sync::OnceLock;

use crate::braille::Cell;

/// The words that are contracted, and how. RUEB 10.10.2 to 10.10.5 decide between two ways of contracting the same letters, as in `ye>` for `year`, where the strong groupsign `ar` is used rather than the lower groupsign `ea`.
/// Checks that the braille of each piece of each form in `table` is ASCII braille, so that a mistake does not compile. Letters standing for themselves are, and a piece with braille of its own has it after a `|`, up to the next space.
const fn check_forms(table: &[(&str, &str)]) {
	let mut i = 0;
	while i < table.len() {
		let form = table[i].1.as_bytes();
		let (mut j, mut braille) = (0, false);
		while j < form.len() {
			match form[j] {
				b' ' => braille = false,
				b'|' if !braille => braille = true,
				b if (braille || b.is_ascii_lowercase()) && Cell::is_ascii_braille(b) => {}
				_ if braille => panic!("not ASCII braille"),
				_ => panic!("a letter of a contracted word that is not a small letter"),
			}
			j += 1;
		}
		i += 1;
	}
}

const _: () = check_forms(WORDS);
const _: () = check_forms(INSIDE);

pub(crate) static WORDS: &[(&str, &str)] = &[
	("and", "and|&"),
	("are", "ar|> e"),
	("area", "ar|> ea"),
	("average", "av er|] age"),
	("because", "because|2c"),
	("before", "before|2f"),
	("below", "below|2l"),
	("between", "between|2t"),
	("both", "bo th|?"),
	("cent", "c en|5 t"),
	("center", "c en|5 t er|]"),
	("cents", "c en|5 ts"),
	("change", "ch|* ange"),
	("cone", r#"c one|"o"#),
	("constant", "con|3 st|/ ant"),
	("cosine", "cos in|9 e"),
	("cost", "co st|/"),
	("cubed", "cub ed|$"),
	("day", r#"day|"d"#),
	("days", r#"day|"d s"#),
	("decrease", "decr ea|1 se"),
	("denominator", "d en|5 om in|9 ator"),
	("depth", "dep th|?"),
	("diameter", "diamet er|]"),
	("difference", "di ff|6 er|] ence|;e"),
	("distance", "dis|4 t ance|.e"),
	("divided", "divid ed|$"),
	("dividend", "divid en|5 d"),
	("dollar", "doll ar|>"),
	("dollars", "doll ar|> s"),
	("each", "ea ch|*"),
	("eight", "ei gh|< t"),
	("equilateral", "equilat er|] al"),
	("even", "ev en|5"),
	("event", "ev en|5 t"),
	("exists", "exi st|/ s"),
	("final", "f in|9 al"),
	("first", "first|f/"),
	("for", "for|="),
	("four", r#"f ou|\ r"#),
	("given", "giv en|5"),
	("greater", "great|grt er|]"),
	("green", "gre en|5"),
	("height", "hei gh|< t"),
	("hence", "h ence|;e"),
	("hour", r#"h ou|\ r"#),
	("hours", r#"h ou|\ rs"#),
	("hundred", "hundr ed|$"),
	("hypotenuse", "hypot en|5 use"),
	("inch", "in|9 ch|*"),
	("inches", "in|9 ch|* es"),
	("increase", "in|9 cr ea|1 se"),
	("initial", "in|9 itial"),
	("integer", "in|9 teg er|]"),
	("integers", "in|9 teg er|] s"),
	("interest", "in|9 t er|] e st|/"),
	("interval", "in|9 t er|] val"),
	("into", "in|9 to"),
	("joule", r#"j ou|\ le"#),
	("joules", r#"j ou|\ les"#),
	("kilometers", "kilomet er|] s"),
	("length", "l en|5 g th|?"),
	("line", "l in|9 e"),
	("liter", "lit er|]"),
	("liters", "lit er|] s"),
	("lower", "l ow|[ er|]"),
	("many", "many|_m"),
	("marbles", "m ar|> bles"),
	("mean", "m ea|1 n"),
	("measure", "m ea|1 sure"),
	("median", "m ed|$ ian"),
	("meter", "met er|]"),
	("meters", "met er|] s"),
	("minimum", "m in|9 imum"),
	("minus", "m in|9 us"),
	("minute", "m in|9 ute"),
	("minutes", "m in|9 utes"),
	("money", r#"m one|"o y"#),
	("month", "mon th|?"),
	("months", "mon th|? s"),
	("nine", "n in|9 e"),
	("none", r#"n one|"o"#),
	("number", "numb er|]"),
	("numbers", "numb er|] s"),
	("numerator", "num er|] ator"),
	("of", "of|("),
	("one", r#"one|"o"#),
	("original", "orig in|9 al"),
	("otherwise", "o the|! rwise"),
	("ounce", r#"ou|\ nce"#),
	("ounces", r#"ou|\ nces"#),
	("over", "ov er|]"),
	("part", r#"part|"p"#),
	("path", "pa th|?"),
	("pennies", "p en|5 nies"),
	("penny", "p en|5 ny"),
	("per", "p er|]"),
	("percent", "p er|] c en|5 t"),
	("perimeter", "p er|] imet er|]"),
	("point", "po in|9 t"),
	("points", "po in|9 ts"),
	("pound", "p ound|.d"),
	("pounds", "p ound|.d s"),
	("principal", "pr in|9 cipal"),
	("probability", "probabil ity|;y"),
	("profit", "pr of|( it"),
	("property", "prop er|] ty"),
	("quarter", "qu ar|> t er|]"),
	("quarters", "qu ar|> t er|] s"),
	("quotient", "quoti en|5 t"),
	("rational", "ra tion|;n al"),
	("real", "r ea|1 l"),
	("red", "r ed|$"),
	("regular", "regul ar|>"),
	("remainder", "rema in|9 d er|]"),
	("right", r#"right|"r"#),
	("seven", "sev en|5"),
	("sine", "s in|9 e"),
	("solution", "solu tion|;n"),
	("some", r#"some|"s"#),
	("speed", "spe ed|$"),
	("square", "squ ar|> e"),
	("squared", "squ ar|> ed|$"),
	("student", "st|/ ud en|5 t"),
	("students", "st|/ ud en|5 ts"),
	("such", "such|s*"),
	("tangent", "tang en|5 t"),
	("temperature", "temp er|] ature"),
	("ten", "t en|5"),
	("term", "t er|] m"),
	("terms", "t er|] ms"),
	("than", "th|? an"),
	("the", "the|!"),
	("then", "the|! n"),
	("there", r#"there|"!"#),
	("therefore", r#"there|"! for|= e"#),
	("thousand", r#"th|? ou|\ s and|&"#),
	("three", "th|? ree"),
	("time", r#"time|"t"#),
	("times", r#"time|"t s"#),
	("unless", "un less|.s"),
	("upper", "upp er|]"),
	("variable", "v ar|> iable"),
	("velocity", "veloc ity|;y"),
	("weight", "wei gh|< t"),
	("when", "wh|: en|5"),
	("where", r#"where|":"#),
	("which", "which|:"),
	("while", "wh|: ile"),
	("white", "wh|: ite"),
	("whole", "wh|: ole"),
	("width", "wid th|?"),
	("with", "with|)"),
	("work", r#"work|"w"#),
	("yard", "y ar|> d"),
	("yards", "y ar|> ds"),
	("year", "ye ar|>"),
	("years", "ye ar|> s"),
	("yellow", "yell ow|["),
	("zero", "z er|] o"),
];

/// Other forms of words in [`WORDS`], for where theirs may not be used. The lower groupsigns for `con` and `dis` are used only at the beginning of a word (RUEB 10.6.2), which an opening fraction indicator is not: GTM 1.7.5 (a) writes `distance` as `di/.e` after one. And the shortform for `great` in a longer word is used only where that word stands alone (RUEB 10.9.2).
pub(crate) static INSIDE: &[(&str, &str)] =
	&[("constant", "con st|/ ant"), ("distance", "di st|/ ance|.e"), ("greater", "gr ea|1 t er|]")];

/// The words whose contraction is used only where the word stands alone (RUEB 2.6): the shortforms (RUEB 10.9.1 and 10.9.2) and the strong wordsign for `which` (RUEB 10.2). This crate adds `of` and `with`, strong contractions that RUEB 10.3.1 uses anywhere, since `(` and `)` are also the fraction indicators, which the reader finds without their grade 1 indicators.
pub(crate) static ALONE: &[&str] =
	&["because", "before", "below", "between", "first", "greater", "of", "such", "which", "with"];

/// The words whose contraction this crate uses only where a space, a mark of punctuation, or the end comes after them: the strong contractions for `and`, `for`, and `the`, which RUEB 10.3.1 uses anywhere. A cell on its own that is followed by more would be taken for a sign, as `!` is the integral sign.
pub(crate) static BEFORE_SPACE: &[&str] = &["and", "for", "the"];

/// Where the contraction of a word may be used.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Place {
	Anywhere,
	/// Where the word stands alone.
	Alone,
	/// Where a space, a mark of punctuation, or the end comes after it.
	BeforeSpace,
}

/// Where the form of `word` in [`WORDS`] may be used.
pub(crate) fn place(word: &str) -> Place {
	if ALONE.contains(&word) {
		Place::Alone
	} else if BEFORE_SPACE.contains(&word) {
		Place::BeforeSpace
	} else {
		Place::Anywhere
	}
}

/// The form of `word` for where its usual one may not be used.
pub(crate) fn inside(word: &str) -> Option<&'static str> {
	INSIDE.iter().find(|&&(w, _)| w == word).map(|&(_, form)| form)
}

/// A piece of a contracted word.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Piece {
	/// The letters it stands for.
	pub letters: &'static str,
	/// Its ASCII braille.
	pub braille: &'static str,
}

/// The pieces of `form`, each letter written as it is a piece of its own.
pub(crate) fn pieces(form: &'static str) -> impl Iterator<Item = Piece> {
	form.split(' ').flat_map(|piece| {
		let pieces: Vec<Piece> = match piece.split_once('|') {
			Some((letters, braille)) => vec![Piece { letters, braille }],
			None => (0..piece.len()).map(|i| Piece { letters: &piece[i..=i], braille: &piece[i..=i] }).collect(),
		};
		pieces
	})
}

/// How `word` is contracted, where it begins a word (RUEB 10.6.2) or where it does not.
pub(crate) fn form(word: &str, begins: bool) -> Option<&'static str> {
	if begins { None } else { inside(word) }.or_else(|| WORDS.iter().find(|&&(w, _)| w == word).map(|&(_, form)| form))
}

/// A form of a contracted word, as it is read.
pub(crate) struct Reading {
	pub word: &'static str,
	pub cells: Vec<Cell>,
	/// For each piece, how many letters and how many cells it has.
	pub pieces: Vec<(usize, usize)>,
	/// Where the form is used.
	pub place: Place,
}

/// Every form of every word, the longest first.
pub(crate) fn readings() -> &'static [Reading] {
	static READINGS: OnceLock<Vec<Reading>> = OnceLock::new();
	READINGS.get_or_init(|| {
		let usual = WORDS.iter().map(|&(word, form)| (word, form, place(word)));
		let inside = INSIDE.iter().map(|&(word, form)| (word, form, Place::Anywhere));
		let mut readings: Vec<Reading> = usual
			.chain(inside)
			.map(|(word, form, place)| {
				let pieces: Vec<Piece> = pieces(form).collect();
				Reading {
					word,
					cells: pieces.iter().flat_map(|p| Cell::of_table(p.braille)).collect(),
					pieces: pieces.iter().map(|p| (p.letters.len(), p.braille.len())).collect(),
					place,
				}
			})
			.collect();
		readings.sort_by_key(|r| std::cmp::Reverse(r.cells.len()));
		readings
	})
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn forms_spell_their_words() {
		for &(word, form) in WORDS.iter().chain(INSIDE) {
			let letters: String = pieces(form).map(|p| p.letters).collect();
			assert_eq!(letters, word, "{form}");
			assert!(pieces(form).any(|p| p.letters != p.braille), "{word} is not contracted");
		}
		for &(word, _) in INSIDE {
			assert!(form(word, true).is_some(), "{word}");
		}
		for word in ALONE.iter().chain(BEFORE_SPACE) {
			assert!(form(word, true).is_some(), "{word}");
		}
	}

	#[test]
	fn the_words_are_known() {
		for &(word, _) in WORDS {
			assert_eq!(crate::words::spells(word), crate::words::Spells::Known, "{word}");
		}
	}

	/// Each word is written contracted, read back as the same word, and spelled out in grade 1 mode.
	#[cfg(feature = "latex")]
	#[test]
	fn each_word_is_written_and_read() {
		use crate::{Notation, Options, braille::BrailleEncoding, translate};
		let mut options = Options::default();
		options.ueb.output = BrailleEncoding::Ascii;
		for &(word, form) in WORDS {
			let latex = format!(r"\text{{{word}}}=1");
			let braille: String = pieces(form).map(|p| p.braille).collect();
			let t = translate(&latex, Notation::Latex, Notation::Ueb, &options);
			assert_eq!(t.text(), format!("{braille} \"7 #a"), "{word}");
			assert!(t.is_clean(), "{word}: {:?}", t.diagnostics().collect::<Vec<_>>());
			let back = translate(t.text(), Notation::Ueb, Notation::Latex, &options);
			assert_eq!(back.text(), latex);
			assert!(back.is_clean(), "{word}: {:?}", back.diagnostics().collect::<Vec<_>>());
		}
		options.ueb.grade1 = true;
		for &(word, _) in WORDS {
			let t = translate(&format!(r"\text{{{word}}}"), Notation::Latex, Notation::Ueb, &options);
			assert_eq!(t.text(), word);
		}
	}

	#[test]
	fn no_two_forms_are_the_same() {
		let readings = readings();
		for (i, a) in readings.iter().enumerate() {
			for b in &readings[i + 1..] {
				assert!(a.cells != b.cells, "{} and {}", a.word, b.word);
			}
		}
	}
}
