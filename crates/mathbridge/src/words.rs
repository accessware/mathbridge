//! Words and abbreviations.
//!
//! In print a typeface shows that `ft` is feet and not f times t. Braille has the same cells for both, so a reader goes by what is around them and by whether they spell something. The two lists here serve the second. They were drawn up for this crate from the words in the code book's examples, units of measurement, and words that are common in mathematics. They are not part of any braille code, and a reading that rests on them alone is reported as ambiguous.

use crate::{
	characters::script_char,
	symbols::{FUNCTION_NAMES, MODULO, OperatorClass, SLASH, canonical_operator, operator_class},
	tree::{Node, NodeKind},
};

/// Abbreviations, as they are capitalized.
const ABBREVIATIONS: &[&str] = &[
	"amp", "atm", "avg", "bu", "cal", "cc", "cd", "cg", "cl", "cm", "cu", "cwt", "dB", "deg", "dg", "dl", "dm", "doz",
	"eV", "fl", "fps", "ft", "gal", "GHz", "gm", "gr", "ha", "hp", "hr", "hrs", "Hz", "in", "kcal", "kg", "kHz", "kJ",
	"km", "kmol", "kPa", "kph", "kV", "kW", "kWh", "lat", "lb", "lbs", "lg", "mA", "max", "mg", "MHz", "mi", "min",
	"mL", "ml", "mm", "mo", "mol", "mpg", "mph", "ms", "mV", "MW", "nm", "ns", "oz", "Pa", "pkg", "ppm", "psi", "pt",
	"qt", "rad", "reg", "rpm", "sec", "sq", "tbsp", "tsp", "wk", "yd", "yds", "yr", "yrs",
];

const WORDS: &[&str] = &[
	"about",
	"above",
	"absolute",
	"acute",
	"add",
	"admin",
	"after",
	"all",
	"an",
	"and",
	"angle",
	"any",
	"are",
	"area",
	"argue",
	"as",
	"at",
	"average",
	"bag",
	"bags",
	"base",
	"basin",
	"because",
	"before",
	"below",
	"between",
	"black",
	"blue",
	"both",
	"but",
	"by",
	"can",
	"case",
	"cent",
	"center",
	"cents",
	"change",
	"circle",
	"cone",
	"constant",
	"cosine",
	"cost",
	"costs",
	"cube",
	"cubed",
	"day",
	"days",
	"decrease",
	"degree",
	"degrees",
	"denominator",
	"depth",
	"diameter",
	"difference",
	"dime",
	"dimes",
	"distance",
	"divided",
	"dividend",
	"divisor",
	"does",
	"dollar",
	"dollars",
	"each",
	"eight",
	"either",
	"else",
	"equal",
	"equals",
	"equilateral",
	"even",
	"event",
	"every",
	"exists",
	"explain",
	"factor",
	"false",
	"feet",
	"final",
	"first",
	"five",
	"foot",
	"for",
	"four",
	"from",
	"given",
	"gram",
	"grams",
	"greater",
	"green",
	"half",
	"has",
	"have",
	"height",
	"hence",
	"hour",
	"hours",
	"hundred",
	"hypotenuse",
	"if",
	"iff",
	"implies",
	"inch",
	"inches",
	"increase",
	"infer",
	"initial",
	"integer",
	"integers",
	"interest",
	"interval",
	"into",
	"is",
	"it",
	"joule",
	"joules",
	"kilogram",
	"kilometers",
	"left",
	"length",
	"less",
	"let",
	"limit",
	"limits",
	"line",
	"liter",
	"liters",
	"logarithm",
	"logic",
	"login",
	"lower",
	"many",
	"marbles",
	"mass",
	"maximal",
	"maximum",
	"mean",
	"measure",
	"median",
	"meter",
	"meters",
	"mile",
	"miles",
	"mines",
	"minimal",
	"minimum",
	"minor",
	"minus",
	"minute",
	"minutes",
	"mode",
	"money",
	"month",
	"months",
	"more",
	"multiple",
	"natural",
	"negative",
	"nickel",
	"nickels",
	"nine",
	"no",
	"none",
	"not",
	"number",
	"numbers",
	"numerator",
	"odd",
	"of",
	"on",
	"one",
	"opposite",
	"or",
	"original",
	"otherwise",
	"ounce",
	"ounces",
	"over",
	"part",
	"path",
	"pennies",
	"penny",
	"people",
	"per",
	"percent",
	"perimeter",
	"plane",
	"plus",
	"point",
	"points",
	"polygon",
	"positive",
	"pound",
	"pounds",
	"pressure",
	"price",
	"prime",
	"principal",
	"probability",
	"product",
	"profit",
	"property",
	"purple",
	"quarter",
	"quarters",
	"quotient",
	"radius",
	"rate",
	"ratio",
	"rational",
	"real",
	"red",
	"regular",
	"remainder",
	"right",
	"rise",
	"root",
	"run",
	"same",
	"sample",
	"score",
	"second",
	"seconds",
	"set",
	"seven",
	"side",
	"sides",
	"sine",
	"single",
	"six",
	"slope",
	"solution",
	"some",
	"speed",
	"square",
	"squared",
	"student",
	"students",
	"such",
	"sum",
	"super",
	"surface",
	"tangent",
	"tango",
	"tanks",
	"tax",
	"temperature",
	"ten",
	"term",
	"terms",
	"than",
	"that",
	"the",
	"then",
	"there",
	"therefore",
	"thousand",
	"three",
	"time",
	"times",
	"to",
	"total",
	"triangle",
	"true",
	"two",
	"unit",
	"units",
	"unless",
	"upper",
	"value",
	"values",
	"variable",
	"velocity",
	"volt",
	"volts",
	"volume",
	"watt",
	"watts",
	"week",
	"weeks",
	"weight",
	"when",
	"where",
	"which",
	"while",
	"white",
	"whole",
	"width",
	"with",
	"work",
	"yard",
	"yards",
	"year",
	"years",
	"yellow",
	"yes",
	"zero",
];

/// Function names that are not abbreviated (Nemeth Rule 18.1). A letter after one is its argument.
const FUNCTION_WORDS: &[&str] =
	&["cosecant", "cosine", "cotangent", "logarithm", "secant", "sine", "tangent", "limit", "maximum", "minimum"];

/// How much letters written side by side look like a word.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Spells {
	/// Letters that could only be an abbreviation not in the lists.
	Nothing,
	/// Something that could be a word.
	Perhaps,
	/// A word or an abbreviation in the lists.
	Known,
}

fn is_roman_numeral(letters: &str) -> bool {
	letters.bytes().all(|b| matches!(b, b'I' | b'V' | b'X' | b'L' | b'C' | b'D' | b'M'))
}

/// What `letters` look like, with their capitals as written.
pub(crate) fn spells(letters: &str) -> Spells {
	let mut chars = letters.chars();
	let rest_is_lower = chars.next().is_some() && chars.all(|c| c.is_ascii_lowercase());
	let lower = letters.to_ascii_lowercase();
	let listed = |list: &[&str], word: &str| list.contains(&word);
	if listed(ABBREVIATIONS, letters) || (rest_is_lower && (listed(WORDS, &lower) || listed(ABBREVIATIONS, &lower))) {
		return Spells::Known;
	}
	let bytes = lower.as_bytes();
	let vowel = |b: u8| matches!(b, b'a' | b'e' | b'i' | b'o' | b'u');
	let consonants = bytes.split(|&b| vowel(b) || b == b'y').map(<[u8]>::len).max().unwrap_or(0);
	// `abcd`, which is how letters are chosen and not how words are spelled.
	let alphabetical = bytes.windows(2).all(|pair| pair[1] == pair[0] + 1);
	let word_like = rest_is_lower
		&& bytes.len() >= 3
		&& bytes.iter().any(|&b| vowel(b))
		&& bytes.iter().any(|&b| !vowel(b))
		&& consonants <= 4
		&& !alphabetical;
	if word_like { Spells::Perhaps } else { Spells::Nothing }
}

/// True if `letters` spell a word of a length that nobody would take for a product.
pub(crate) fn is_plainly_a_word(letters: &str) -> bool {
	match spells(letters) {
		Spells::Known => letters.len() >= 5,
		Spells::Perhaps => letters.len() >= 8,
		Spells::Nothing => false,
	}
}

/// True if letters with nothing else to show what they are would be taken for a word: one in the lists, or a longer one that looks like a word.
pub(crate) fn reads_as_word(letters: &str) -> bool {
	match spells(letters) {
		Spells::Known => letters.len() >= 4,
		Spells::Perhaps => letters.len() >= 5,
		Spells::Nothing => false,
	}
}

/// Whether the letters after an apostrophe go on with the word before it, in braille: `'s`, `'t`, `'re`, `'ll`, and `'ve`, as in "it's" and "don't".
pub(crate) fn goes_on_after_apostrophe(letters: &str) -> bool {
	matches!(letters, "s" | "t" | "re" | "ll" | "ve")
}

/// Whether the letters after a hyphen, in braille, are a word, so that the hyphen joins two words: they spell one, or read as one.
pub(crate) fn is_word_after_hyphen(letters: &str) -> bool {
	spells(letters) == Spells::Known || reads_as_word(letters)
}

/// True if `letters` look like function names with letters beside them and the space between left out, as in `sinab`, and not like a word that begins or ends as a name does, as in `single`. What is left without the names tells: of a word, it is still like a word.
pub(crate) fn is_name_beside_letters(letters: &str) -> bool {
	// Longer than any word, and too long to look at again for each name in it.
	const LONGEST: usize = 40;
	let mut rest = letters;
	while rest.len() <= LONGEST {
		// `mod` has a space on both sides wherever it is a name, so it is no sign of one here, as in `model`.
		let names = FUNCTION_NAMES.iter().filter(|name| **name != MODULO);
		let without = names.filter_map(|name| rest.strip_prefix(name).or_else(|| rest.strip_suffix(name)));
		let Some(shortest) = without.min_by_key(|without| without.len()) else { return false };
		if spells(shortest) == Spells::Nothing {
			return true;
		}
		rest = shortest;
	}
	true
}

/// True if `word`, one word as printed, is an abbreviation, which takes spaces where a whole word does not (Nemeth Rules 10.6 and 20.1).
pub(crate) fn is_abbreviation(word: &str) -> bool {
	let letters: String = word.chars().filter(char::is_ascii_alphabetic).collect();
	// `time.` is a word and the end of a sentence.
	(word.ends_with('.') && !WORDS.contains(&letters.to_ascii_lowercase().as_str()))
		|| letters.len() == 1
		|| ABBREVIATIONS.contains(&letters.as_str())
		|| (letters.bytes().all(|b| b.is_ascii_uppercase()) && !is_roman_numeral(&letters))
}

pub(crate) fn is_function_word(word: &str) -> bool {
	FUNCTION_WORDS.contains(&word.to_ascii_lowercase().as_str())
}

/// Text with one space between words and none around them. The spaces around text say only how print sets it.
pub(crate) fn tidy(text: &str) -> String {
	text.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(crate) fn is_text(node: &Node) -> bool {
	matches!(node.kind, NodeKind::Text(_))
}

/// True for text, or text with superscripts or subscripts.
pub(crate) fn ends_in_text(node: &Node) -> bool {
	match &node.kind {
		NodeKind::Scripts { base, .. } => is_text(base),
		_ => is_text(node),
	}
}

/// Whether `word` is the ending of the ordinal that `numeral` begins: `st` after `1` and `21`, and `th` after `4` and `11`.
pub(crate) fn is_ordinal_ending(numeral: &str, word: &str) -> bool {
	let numeral = numeral.as_bytes();
	if !numeral.iter().all(|&b| b.is_ascii_digit() || b == b',') {
		return false;
	}
	let ending = match numeral {
		[.., b'1', b'0'..=b'9'] => "th",
		[.., b'1'] => "st",
		[.., b'2'] => "nd",
		[.., b'3'] => "rd",
		[.., b'0'..=b'9'] => "th",
		_ => return false,
	};
	word == ending
}

/// Whether `letters` straight after a numeral are a unit or an abbreviation, as in `20yr` and `5m`, and not a letter that is one word with it, as in `4B` and `1990s`, or something like the ending of an ordinal.
pub(crate) fn is_unit_of_numeral(letters: &str) -> bool {
	let ending = ["st", "nd", "rd", "th"].iter().any(|ending| letters.eq_ignore_ascii_case(ending));
	letters.bytes().all(|b| b.is_ascii_alphabetic())
		&& ((letters.len() > 1 && !ending) || matches!(letters, "m" | "g" | "h" | "L"))
}

/// How many characters the numeral is that something begins with: digits, with commas before each group of three and a decimal point between digits. `char_at` gives the characters of it.
pub(crate) fn numeral_length(char_at: impl Fn(usize) -> Option<char>) -> usize {
	let digits = |from: usize| (from..).take_while(|&i| char_at(i).is_some_and(|c| c.is_ascii_digit())).count();
	let mut len = digits(0);
	if (1..=3).contains(&len) {
		while char_at(len) == Some(',') && digits(len + 1) == 3 {
			len += 4;
		}
	}
	if char_at(len) == Some('.') && digits(len + 1) > 0 {
		len += 1 + digits(len + 1);
	}
	len
}

/// True for a character that is a sign of operation or comparison wherever it is in a text, such as `=`, `<`, and `+`. A hyphen, a slash, a dot, and an asterisk can be something else.
pub(crate) fn is_text_sign(c: char) -> bool {
	let mut bytes = [0; 4];
	let sign = canonical_operator(c.encode_utf8(&mut bytes));
	!matches!(
		c,
		'-' | '/' | '\\' | '*' | '&' | '|' | '~' | '\u{B7}' | '\u{22C5}' | '\u{2215}' | '\u{2236}' | '\u{2237}'
	) && matches!(operator_class(sign), OperatorClass::Sign | OperatorClass::Operation | OperatorClass::Comparison)
}

/// The first character of `text` that the braille of a text is not written with, if there is one: anything but letters, digits, spaces, `. - ' , ; : ?`, round and square brackets, signs, and the degree sign after a numeral. A point before a digit, as in `.5`, is one too, since it is a decimal point. So is a mark inside a word, as in `a,b`, without `inner_marks`, but not the colon of a time of day.
pub(crate) fn not_written(text: &str, inner_marks: bool) -> Option<char> {
	let mut before = ' ';
	let mut in_numeral = 0;
	for (i, c) in text.char_indices() {
		let mut rest = text[i + c.len_utf8()..].chars();
		let next = rest.next().unwrap_or(' ');
		if in_numeral > 0 {
			in_numeral -= 1;
		} else if c.is_ascii_digit() {
			let bytes = &text.as_bytes()[i..];
			in_numeral = numeral_length(|k| bytes.get(k).map(|&b| char::from(b))) - 1;
		} else {
			let written = match c {
				'.' => !next.is_ascii_digit(),
				',' | ';' | ':' | '?' => {
					inner_marks
						|| (c == ':' && before.is_ascii_digit() && next.is_ascii_digit())
						|| matches!(next, ' ' | ',' | ';' | ':' | '?' | '(' | ')' | '[' | ']')
				}
				'\u{B0}' => before.is_ascii_digit(),
				' ' | '-' | '\'' | '(' | ')' | '[' | ']' => true,
				_ => c.is_ascii_alphabetic() || is_text_sign(c),
			};
			if !written {
				return Some(c);
			}
		}
		before = c;
	}
	None
}

/// Whether `text` begins with a hyphen that joins it to what is before it, as `-day` does and `-5 of them` does not.
fn begins_with_hyphen(text: &str) -> bool {
	text.strip_prefix('-').is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_alphabetic()))
}

/// Whether nothing comes between `before` and `after`, one of which is a numeral and the other a text, because they are one word: `1st`, `3-day`, and `type-2`.
pub(crate) fn is_joined(before: &Node, after: &Node) -> bool {
	match (&before.kind, &after.kind) {
		(NodeKind::Number(numeral), NodeKind::Text(text)) => {
			let end = text.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(text.len());
			begins_with_hyphen(text) || is_ordinal_ending(numeral, &text[..end])
		}
		(NodeKind::Text(text), NodeKind::Number(_)) => {
			text.strip_suffix('-').is_some_and(|word| word.ends_with(|c: char| c.is_ascii_alphabetic()))
		}
		_ => false,
	}
}

/// Whether `items[i]` is in one text in print with the item before it, and with the one after it.
///
/// The slash in `km/h` is an item of its own in the tree, as braille writes it (see `sink/texts.rs`). Print has the whole in one text, `\text{km/h}`, and that is read as the same items again.
pub(crate) fn in_one_text(items: &[Node], i: usize) -> (bool, bool) {
	let word = |at: usize| match items.get(at).map(|item| &item.kind) {
		Some(NodeKind::Text(text)) if text.chars().all(|c| c.is_alphabetic() && script_char(c).is_none()) => {
			Some(text.as_str())
		}
		_ => None,
	};
	let slash =
		|at: usize| items.get(at).is_some_and(|item| matches!(&item.kind, NodeKind::Operator(op) if op == SLASH));
	// The words and slashes around `items[i]`, from the first word to the last: a word, a slash, a word, and so on.
	let is_word_at =
		|at: usize, first: usize| if (at - first).is_multiple_of(2) { word(at).is_some() } else { slash(at) };
	let first = if word(i).is_some() {
		i
	} else if slash(i) && i > 0 {
		i - 1
	} else {
		return (false, false);
	};
	let mut first = first;
	while first >= 2 && slash(first - 1) && word(first - 2).is_some() && i - first < MOST_IN_ONE_TEXT {
		first -= 2;
	}
	let mut last = first;
	while is_word_at(last + 1, first) && is_word_at(last + 2, first) && last - first < 2 * MOST_IN_ONE_TEXT {
		last += 2;
	}
	if !(first..=last).contains(&i) || last == first || !is_word_at(first, first) {
		return (false, false);
	}
	let words: Vec<&str> = (first..=last).step_by(2).filter_map(word).collect();
	if !crate::sink::reads_apart(&words) {
		return (false, false);
	}
	(i > first, i < last)
}

/// The most words that are put in one text with slashes between them. More are written apart, so that this stays quick.
const MOST_IN_ONE_TEXT: usize = 8;

/// Whether print needs a space before and after `items[i]`, if it is text. Signs make their own space, and an operand does not.
pub(crate) fn printed_spaces(items: &[Node], i: usize) -> (bool, bool) {
	let text = match &items[i].kind {
		NodeKind::Text(text) => Some(text),
		NodeKind::Scripts { base, .. } => match &base.kind {
			NodeKind::Text(text) => Some(text),
			_ => None,
		},
		_ => None,
	};
	let Some(text) = text else { return (false, false) };
	let operand = |node: &Node, quote: OperatorClass| match &node.kind {
		NodeKind::Operator(op) => {
			let class = operator_class(op);
			matches!(class, OperatorClass::Prefix | OperatorClass::Ellipsis) || class == quote
		}
		_ => true,
	};
	// So does a mark of punctuation, in words: `Step 1: add`.
	let mark = |node: &Node| match &node.kind {
		NodeKind::Operator(op) => matches!(op.as_str(), "," | ";" | ":" | "." | "?" | "!" | "%"),
		_ => false,
	};
	let before = i.checked_sub(1).map(|j| &items[j]).filter(|before| !is_joined(before, &items[i]));
	let after = items.get(i + 1).filter(|after| !is_joined(&items[i], after));
	(
		before.is_some_and(|n| (operand(n, OperatorClass::CloseQuote) && !is_text(n)) || mark(n))
			&& !begins_with_hyphen(text),
		after.is_some_and(|n| operand(n, OperatorClass::OpenQuote)),
	)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn names_beside_letters() {
		for letters in ["sinab", "sinx", "logabc", "cosxyz", "arcsinxy", "sinhx", "absin", "sincosx", "argmax", "lnabc"]
		{
			assert!(is_name_beside_letters(letters), "{letters}");
		}
		assert!(is_name_beside_letters(&"sin".repeat(1000)));
		for word in
			["single", "explain", "logarithm", "maximal", "tangle", "cosmic", "sinusoid", "cousin", "model", "table"]
		{
			assert!(!is_name_beside_letters(word), "{word}");
		}
	}

	#[test]
	fn letters_chosen_as_variables_are_not_words() {
		for letters in ["abcd", "xyz", "xy", "wxyz", "bcdfg", "ABC", "AB"] {
			assert_eq!(spells(letters), Spells::Nothing, "{letters}");
		}
		for word in ["ft", "rate", "Rate", "kWh", "polygon"] {
			assert_eq!(spells(word), Spells::Known, "{word}");
		}
		assert_eq!(spells("Minnesota"), Spells::Perhaps);
		assert!(!reads_as_word("ft") && !reads_as_word("the") && reads_as_word("rate"));
	}

	#[test]
	fn abbreviations_are_told_from_words() {
		for word in ["ft", "ft.", "p.e.", "g", "SD", "foo."] {
			assert!(is_abbreviation(word), "{word}");
		}
		for word in ["rate", "time.", "seven", "hour", "XII"] {
			assert!(!is_abbreviation(word), "{word}");
		}
	}
}
