//! mathbridge for Swift and Kotlin, through UniFFI.
//!
//! Offsets are counted in UTF-16 units, as a Kotlin `String` and an `NSString` count them. Swift's `String.utf16` view counts the same way.

use std::sync::{Arc, Mutex};

use mathbridge_api::{self as api, OffsetUnit};

uniffi::setup_scaffolding!();

/// Kotlin and Swift count UTF-16 units.
const UNIT: OffsetUnit = OffsetUnit::Utf16;

/// A notation.
#[derive(Clone, Copy, Debug, uniffi::Enum)]
pub enum Notation {
	/// LaTeX.
	Latex,
	/// Presentation MathML.
	MathMl,
	/// Nemeth braille.
	Nemeth,
	/// Unified English Braille.
	Ueb,
	/// AsciiMath.
	AsciiMath,
	/// The Office Math of Word.
	Omml,
	/// UnicodeMath, the linear format of Word's equation editor.
	UnicodeMath,
}

impl From<Notation> for api::Notation {
	fn from(notation: Notation) -> Self {
		match notation {
			Notation::Latex => api::Notation::Latex,
			Notation::MathMl => api::Notation::MathMl,
			Notation::Nemeth => api::Notation::Nemeth,
			Notation::Ueb => api::Notation::Ueb,
			Notation::AsciiMath => api::Notation::AsciiMath,
			Notation::Omml => api::Notation::Omml,
			Notation::UnicodeMath => api::Notation::UnicodeMath,
		}
	}
}

impl Notation {
	/// The notation here for one of the library's. The library may add notations, so it cannot be matched exhaustively from here; `every_notation_and_kind_is_here` fails until one it adds is here too.
	fn of(notation: api::Notation) -> Option<Notation> {
		Some(match notation {
			api::Notation::Latex => Notation::Latex,
			api::Notation::MathMl => Notation::MathMl,
			api::Notation::Nemeth => Notation::Nemeth,
			api::Notation::Ueb => Notation::Ueb,
			api::Notation::AsciiMath => Notation::AsciiMath,
			api::Notation::Omml => Notation::Omml,
			api::Notation::UnicodeMath => Notation::UnicodeMath,
			_ => return None,
		})
	}
}

/// The settings. Every field has a default.
#[derive(Clone, Debug, uniffi::Record)]
pub struct Settings {
	/// Write braille in North American Braille ASCII, not Unicode braille. Braille that is read may be either.
	#[uniffi(default = false)]
	pub ascii_braille: bool,
	/// Whether to write the closing signs of what the input left open. Null leaves it to each notation: the braille codes write what was typed, and LaTeX, AsciiMath, and UnicodeMath close their brackets.
	#[uniffi(default = None)]
	pub close_unfinished: Option<bool>,
	/// Whether grade 1 mode is in effect around UEB already.
	#[uniffi(default = false)]
	pub ueb_grade1: bool,
	/// Whether to leave the namespace declaration off the MathML and the Office Math that are written.
	#[uniffi(default = false)]
	pub omit_namespaces: bool,
	/// Whether to keep braille on one line by leaving out matrices and definitions by cases, which take several. What is left out is reported.
	#[uniffi(default = false)]
	pub leave_out_tables: bool,
}

impl From<Settings> for api::Settings {
	fn from(s: Settings) -> Self {
		api::Settings {
			ascii_braille: s.ascii_braille,
			close_unfinished: s.close_unfinished,
			ueb_grade1: s.ueb_grade1,
			omit_namespaces: s.omit_namespaces,
			leave_out_tables: s.leave_out_tables,
		}
	}
}

/// An offset outside the text, or a negative one. Bad math is never an error: it is reported in the problems of the result.
#[derive(Debug, uniffi::Error)]
pub enum MathBridgeError {
	/// An offset is negative, past the end of its text, or inside a character.
	BadOffset {
		/// The offset given.
		offset: i32,
		/// The length of the text.
		length: i32,
	},
	/// The start of a range is after its end.
	BadRange {
		/// The start given.
		start: i32,
		/// The end given.
		end: i32,
	},
}

impl std::fmt::Display for MathBridgeError {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		match self {
			MathBridgeError::BadOffset { offset, length } => {
				write!(f, "offset {offset} is past the end of the text, which is {length} long, or inside a character")
			}
			MathBridgeError::BadRange { start, end } => {
				write!(f, "the range starts at {start}, after its end at {end}")
			}
		}
	}
}

impl std::error::Error for MathBridgeError {}

/// A count, as Kotlin's `Int`. Single expressions are short.
fn count(n: usize) -> i32 {
	i32::try_from(n).unwrap_or(i32::MAX)
}

/// An offset that was given, which may be negative.
fn offset(offset: i32, text: &str) -> Result<usize, MathBridgeError> {
	usize::try_from(offset)
		.map_err(|_| MathBridgeError::BadOffset { offset, length: count(text.encode_utf16().count()) })
}

impl From<api::Error> for MathBridgeError {
	fn from(e: api::Error) -> Self {
		match e {
			api::Error::BadRange { start, end } => MathBridgeError::BadRange { start: count(start), end: count(end) },
			api::Error::BadOffset { offset, len } => {
				MathBridgeError::BadOffset { offset: count(offset), length: count(len) }
			}
			api::Error::UnknownNotation(_) | api::Error::UnknownSide { .. } | api::Error::SameNotation(_) => {
				unreachable!("notations and sides are enums here")
			}
		}
	}
}

/// The four kinds of problem.
#[derive(Clone, Copy, Debug, uniffi::Enum)]
pub enum ProblemKind {
	/// Something is missing that more input could supply.
	Incomplete,
	/// More than one reading was possible.
	Ambiguous,
	/// Notation that the library does not handle.
	Unsupported,
	/// The input breaks a rule of its notation.
	Malformed,
}

/// One problem that was found in reading or writing.
#[derive(Clone, Debug, uniffi::Record)]
pub struct Problem {
	/// Which kind.
	pub kind: ProblemKind,
	/// What exactly, such as `missing_denominator`. Codes may be added.
	pub code: String,
	/// A sentence for people. The wording may change; match on `code`.
	pub message: String,
	/// Where it begins in the text that was read, if that is known.
	pub start: Option<i32>,
	/// Where it ends.
	pub end: Option<i32>,
	/// For an ambiguous reading, the readings that were not chosen.
	pub alternatives: Vec<String>,
}

/// The kind here of one of the library's classes of problem. The library may add classes, so it cannot be matched exhaustively from here; `every_notation_and_kind_is_here` fails until one it adds is here too, and until then such a problem is called malformed, which tells the user that something is wrong.
fn kind(class: api::DiagnosticClass) -> ProblemKind {
	match class {
		api::DiagnosticClass::Incomplete => ProblemKind::Incomplete,
		api::DiagnosticClass::Ambiguous => ProblemKind::Ambiguous,
		api::DiagnosticClass::Unsupported => ProblemKind::Unsupported,
		_ => ProblemKind::Malformed,
	}
}

fn problems(found: Vec<api::Problem>) -> Vec<Problem> {
	found
		.into_iter()
		.map(|p| Problem {
			kind: kind(p.class),
			code: p.code,
			message: p.message,
			start: p.start.map(count),
			end: p.end.map(count),
			alternatives: p.alternatives,
		})
		.collect()
}

/// A stretch of a text, from `start` up to `end`.
#[derive(Clone, Copy, Debug, uniffi::Record)]
pub struct TextRange {
	/// Where it begins.
	pub start: i32,
	/// Where it ends.
	pub end: i32,
}

fn ranges(found: Vec<std::ops::Range<usize>>) -> Vec<TextRange> {
	found.into_iter().map(|range| TextRange { start: count(range.start), end: count(range.end) }).collect()
}

/// A translation of one text, with the problems found and a map between positions in the two texts.
#[derive(uniffi::Object)]
pub struct Translation {
	inner: api::Translation,
}

#[uniffi::export]
impl Translation {
	/// The text that was written.
	pub fn text(&self) -> String {
		self.inner.text().to_string()
	}

	/// The text that was read.
	pub fn source(&self) -> String {
		self.inner.source().to_string()
	}

	/// What was found in reading the source, then what could not be written. All of the positions are in the source.
	pub fn problems(&self) -> Vec<Problem> {
		problems(self.inner.problems())
	}

	/// True if nothing was found: the only case in which the translation can be taken at face value.
	pub fn is_clean(&self) -> bool {
		self.inner.is_clean()
	}

	/// Where a position in the source is in the text that was written. With `after`, a position between two things goes with the one after it.
	#[uniffi::method(default(after = false))]
	pub fn to_target(&self, offset: i32, after: bool) -> Result<i32, MathBridgeError> {
		let at = crate::offset(offset, self.inner.source())?;
		Ok(count(self.inner.to_target(at, after)?))
	}

	/// Where a position in the text that was written is in the source.
	#[uniffi::method(default(after = false))]
	pub fn to_source(&self, offset: i32, after: bool) -> Result<i32, MathBridgeError> {
		let at = crate::offset(offset, self.inner.text())?;
		Ok(count(self.inner.to_source(at, after)?))
	}

	/// The parts of the text that was written that a stretch of the source is, as to show what is selected in one in the other. There can be several, or none. They are in order and apart.
	pub fn target_ranges(&self, start: i32, end: i32) -> Result<Vec<TextRange>, MathBridgeError> {
		let (start, end) = (offset(start, self.inner.source())?, offset(end, self.inner.source())?);
		Ok(ranges(self.inner.target_ranges(start, end)?))
	}

	/// The parts of the source that a stretch of the text that was written is.
	pub fn source_ranges(&self, start: i32, end: i32) -> Result<Vec<TextRange>, MathBridgeError> {
		let (start, end) = (offset(start, self.inner.text())?, offset(end, self.inner.text())?);
		Ok(ranges(self.inner.source_ranges(start, end)?))
	}
}

/// Translates `text` from one notation to another.
#[uniffi::export(default(settings = None))]
pub fn translate(text: String, from: Notation, to: Notation, settings: Option<Settings>) -> Arc<Translation> {
	let settings: api::Settings = settings.map(Into::into).unwrap_or_default();
	let inner = api::translate(&text, from.into(), to.into(), &settings, UNIT);
	Arc::new(Translation { inner })
}

/// One of the two texts of an [`Editor`].
#[derive(Clone, Copy, Debug, uniffi::Enum)]
pub enum Side {
	/// The first.
	First,
	/// The second.
	Second,
}

impl From<Side> for api::Side {
	fn from(side: Side) -> Self {
		match side {
			Side::First => api::Side::First,
			Side::Second => api::Side::Second,
		}
	}
}

/// What an edit to one text did to the other.
#[derive(Clone, Copy, Debug, uniffi::Enum)]
pub enum Change {
	/// Nothing.
	None,
	/// It was changed where the edit made a difference, and kept as it was written everywhere else.
	Merged,
	/// It was translated again as a whole.
	Rewritten,
}

impl From<api::Change> for Change {
	fn from(change: api::Change) -> Self {
		match change {
			api::Change::None => Change::None,
			api::Change::Merged => Change::Merged,
			api::Change::Rewritten => Change::Rewritten,
		}
	}
}

/// Two texts of one expression, such as its braille and its LaTeX, kept in step: an edit to either is carried to the other, and changes the other only where it makes a difference.
#[derive(uniffi::Object)]
pub struct Editor {
	inner: Mutex<api::Editor>,
}

impl Editor {
	fn with<T>(&self, f: impl FnOnce(&mut api::Editor) -> T) -> T {
		// A panic cannot happen while it is held, but go on if one did.
		let mut editor = self.inner.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
		f(&mut editor)
	}
}

#[uniffi::export]
impl Editor {
	/// Two empty texts, in these notations.
	#[uniffi::constructor(default(settings = None))]
	pub fn new(first: Notation, second: Notation, settings: Option<Settings>) -> Arc<Editor> {
		let settings: api::Settings = settings.map(Into::into).unwrap_or_default();
		let inner = api::Editor::new(first.into(), second.into(), &settings, UNIT);
		Arc::new(Editor { inner: Mutex::new(inner) })
	}

	/// The notation of a side.
	pub fn notation(&self, side: Side) -> Notation {
		self.with(|e| Notation::of(e.notation(side.into())))
			.unwrap_or_else(|| unreachable!("the editor was made with two notations from here"))
	}

	/// Changes the notation of a side, and writes its text anew in it, from the other. The other text stays as it is.
	pub fn set_notation(&self, side: Side, notation: Notation) {
		self.with(|e| e.set_notation(side.into(), notation.into()));
	}

	/// The text of a side.
	pub fn text(&self, side: Side) -> String {
		self.with(|e| e.text(side.into()).to_string())
	}

	/// Replaces the text of a side, and carries the difference to the other.
	pub fn set_text(&self, side: Side, text: String) -> Change {
		self.with(|e| e.set_text(side.into(), &text).into())
	}

	/// Replaces what is between `start` and `end` in the text of a side, and carries that to the other. On error nothing changes.
	pub fn replace(&self, side: Side, start: i32, end: i32, text: String) -> Result<Change, MathBridgeError> {
		self.with(|e| {
			let current = e.text(side.into());
			let (from, to) = (offset(start, current)?, offset(end, current)?);
			Ok(e.replace(side.into(), from, to, &text)?.into())
		})
	}

	/// Sets both texts as they were saved. The second is kept if it still says the same as the first, and translated again if not.
	pub fn restore(&self, first: String, second: String) -> Change {
		self.with(|e| e.restore(&first, &second).into())
	}

	/// What was found in reading the text of a side, and then what could not be carried to the other. The positions are in the text of that side.
	pub fn problems(&self, side: Side) -> Vec<Problem> {
		self.with(|e| problems(e.problems(side.into())))
	}

	/// Where a cursor at `offset` in the text of a side belongs in the other, so that typing there does what typing here would.
	pub fn locate(&self, side: Side, offset: i32) -> Result<i32, MathBridgeError> {
		self.with(|e| {
			let at = crate::offset(offset, e.text(side.into()))?;
			Ok(count(e.locate(side.into(), at)?))
		})
	}

	/// The text of a side in another notation, such as MathML for a screen reader to speak.
	pub fn render(&self, side: Side, to: Notation) -> String {
		self.with(|e| e.render(side.into(), to.into()))
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	/// The library may add notations and classes of problem, which cannot be matched exhaustively from here. This fails until each is here too.
	#[test]
	fn every_notation_and_kind_is_here() {
		for notation in api::Notation::ALL {
			let here = Notation::of(notation).unwrap_or_else(|| panic!("{notation:?} is not a Notation here"));
			assert_eq!(api::Notation::from(here), notation);
		}
		for code in mathbridge::DiagnosticCode::ALL {
			let class = code.class();
			let named = format!("{:?}", kind(class)).to_lowercase();
			assert_eq!(named, class.name(), "{code:?}");
		}
	}
}
