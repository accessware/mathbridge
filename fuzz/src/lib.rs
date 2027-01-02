//! What the fuzz targets share.
//!
//! An input is one letter for the notation, one for the options, and then the text. Seeds and crashes can therefore be read, and typed by hand.

use calls::{Call, check_calls};
use editing::TypedEdit;
use mathbridge::{Limits, Notation, Options, Tables, Unclosed, braille::BrailleEncoding};
use mathbridge_api::{OffsetUnit, Settings};

#[path = "../../bindings/api/tests/support/calls.rs"]
pub mod calls;
#[path = "../../crates/mathbridge/tests/support/checks.rs"]
pub mod checks;
#[path = "../../crates/mathbridge/tests/support/editing.rs"]
pub mod editing;
#[path = "../../crates/mathbridge/tests/support/equivalence.rs"]
pub mod equivalence;
#[path = "../../crates/mathbridge/tests/support/pieces.rs"]
pub mod pieces;

/// The longest text that is tried. Every position in it is mapped to every notation, so long ones are slow, and find nothing that short ones do not.
const MAX_LEN: usize = 400;

/// The letter for each notation, in the order of [`Notation::ALL`].
const LETTERS: &[u8] = b"lmnuaow";

pub fn letter(notation: Notation) -> char {
	let at = Notation::ALL.iter().position(|n| *n == notation).unwrap_or(0);
	char::from(LETTERS[at])
}

/// The notation, the options, and the text of an input, if it is one.
pub fn decode(data: &[u8]) -> Option<(Notation, Options, &str)> {
	let [letter, bits, text @ ..] = data else { return None };
	let notation = Notation::ALL[LETTERS.iter().position(|l| l == letter)?];
	let text = std::str::from_utf8(text).ok().filter(|text| text.len() <= MAX_LEN)?;
	Some((notation, decode_options(*bits)?, text))
}

/// The options that a character stands for: `@` for the default ones, and `A` to `~` for the rest.
fn decode_options(bits: u8) -> Option<Options> {
	if !(b'@'..=b'~').contains(&bits) {
		return None;
	}
	let on = |bit: u8| bits & (1 << bit) != 0;
	let mut options = Options::default();
	options.ueb.grade1 = on(0);
	if on(1) {
		options.latex.unclosed = Unclosed::AsTyped;
		options.asciimath.unclosed = Unclosed::AsTyped;
		options.unicodemath.unclosed = Unclosed::AsTyped;
		options.nemeth.unclosed = Unclosed::Close;
		options.ueb.unclosed = Unclosed::Close;
	}
	if on(2) {
		options.nemeth.output = BrailleEncoding::Ascii;
		options.ueb.output = BrailleEncoding::Ascii;
	}
	options.mathml.xmlns = !on(3);
	options.omml.xmlns = !on(3);
	if on(4) {
		options.limits.max_depth = 3;
	}
	if on(5) {
		options.nemeth.tables = Tables::LeaveOut;
		options.ueb.tables = Tables::LeaveOut;
	}
	Some(options)
}

/// The print notations an editing input can have, by letter.
const PRINT_LETTERS: &[(u8, Notation)] = &[
	(b'l', Notation::Latex),
	(b'a', Notation::AsciiMath),
	(b'w', Notation::UnicodeMath),
	(b'm', Notation::MathMl),
	(b'o', Notation::Omml),
];

/// Two texts to begin with, and what is done to them.
pub struct Editing<'a> {
	/// The braille code.
	pub braille: Notation,
	/// The print notation.
	pub print: Notation,
	/// Never with a limit on the depth, which what is carried over can pass.
	pub options: Options,
	/// The print to begin with.
	pub start: &'a str,
	/// The edits, in turn.
	pub edits: Vec<TypedEdit>,
}

/// The editing that an input stands for, if it is one.
///
/// It is a letter for the braille code (`n` or `u`), one for the print (`l`, `a`, `w`, `m`, or `o`), a character for the options, and the print, and then one line for each edit: `b` or `p` for the braille or the print, a character whose code says where (from 0 at the start to 255 at the end), a digit for how many characters are deleted, and what is typed. So `nl@x+1\nb\u{ff}0+y` starts from `x+1` and types `+y` at the end of its Nemeth. Braille is typed as ASCII braille.
pub fn decode_edits(data: &[u8]) -> Option<Editing<'_>> {
	let [code, print, bits, rest @ ..] = data else { return None };
	let braille = match code {
		b'n' => Notation::Nemeth,
		b'u' => Notation::Ueb,
		_ => return None,
	};
	let print = PRINT_LETTERS.iter().find(|(letter, _)| letter == print)?.1;
	let mut options = decode_options(*bits)?;
	options.limits = Limits::default();
	let rest = std::str::from_utf8(rest).ok().filter(|text| text.len() <= MAX_LEN)?;
	let mut lines = rest.split('\n');
	let start = lines.next()?;
	let mut edits = Vec::new();
	for line in lines {
		let mut chars = line.chars();
		let on_braille = match chars.next()? {
			'b' => true,
			'p' => false,
			_ => return None,
		};
		let at = f64::from(u8::try_from(u32::from(chars.next()?)).unwrap_or(u8::MAX)) / 255.0;
		let delete = chars.next()?.to_digit(10)? as usize;
		let typed = chars.as_str();
		let insert = if on_braille { mathbridge::braille::ascii_to_unicode(typed) } else { typed.to_string() };
		edits.push(TypedEdit { braille: on_braille, at, delete, insert });
	}
	Some(Editing { braille, print, options, start, edits })
}

/// Makes the calls that a binding can with what is in `editing`: each edit gives an offset, which can be past the end or inside a character, and what is typed there.
pub fn check_binding(editing: &Editing) {
	let options = &editing.options;
	let settings = Settings {
		ascii_braille: options.ueb.output == BrailleEncoding::Ascii,
		close_unfinished: None,
		ueb_grade1: options.ueb.grade1,
		omit_namespaces: !options.mathml.xmlns,
		leave_out_tables: options.ueb.tables == Tables::LeaveOut,
	};
	let units = [OffsetUnit::Utf8, OffsetUnit::Utf16, OffsetUnit::Scalar];
	for (edit, unit) in editing.edits.iter().zip(units.into_iter().cycle()) {
		// Truncation is the point: the place was a byte.
		#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
		let start = (edit.at * 255.0).round() as usize;
		let (from, to) = (editing.print, editing.braille);
		check_calls(&Call {
			from,
			to,
			text: editing.start,
			settings: settings.clone(),
			unit,
			offset: start + edit.delete,
			start,
			end: start + edit.delete,
			insert: &edit.insert,
		});
	}
}
