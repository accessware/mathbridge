//! What every binding of mathbridge needs, in plain Rust: the notations, which [`notation`] finds by name, the settings as plain fields, and offsets counted in the unit that the host language counts in. Python counts characters, and Swift, Kotlin, and JavaScript count UTF-16 units; the library itself counts UTF-8 bytes.
//!
//! Each binding wraps this thinly, so that what they offer is the same, and is written once. Nothing here panics on any input.

#![forbid(unsafe_code)]

use std::{fmt, ops::Range};

use mathbridge::{
	Affinity, Diagnostic, Edit, Linked, Options, Span, Tables, Unclosed, braille::BrailleEncoding, text::convert_offset,
};
pub use mathbridge::{DiagnosticClass, Notation, text::OffsetUnit};

/// What went wrong in a call. Bad input to the library itself is never an error: it is reported in the problems of the result.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Error {
	/// No notation has this name.
	UnknownNotation(String),
	/// An offset is past the end of its text, or inside a character.
	BadOffset {
		/// The offset given.
		offset: usize,
		/// The length of the text, in the same unit.
		len: usize,
	},
	/// The start of a range is after its end.
	BadRange {
		/// The start given.
		start: usize,
		/// The end given.
		end: usize,
	},
	/// No side of an [`Editor`] has this name.
	UnknownSide {
		/// The name given.
		name: String,
		/// The notations of the two sides.
		notations: [&'static str; 2],
	},
	/// Both sides of an [`Editor`] are in the notation given as a side.
	SameNotation(&'static str),
}

impl fmt::Display for Error {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		match self {
			Error::UnknownNotation(name) => {
				write!(f, "no notation is called {name:?}; the notations are {}", notation_names().join(", "))
			}
			Error::BadOffset { offset, len } => {
				write!(f, "offset {offset} is past the end of the text, which is {len} long, or inside a character")
			}
			Error::BadRange { start, end } => write!(f, "the range starts at {start}, after its end at {end}"),
			Error::UnknownSide { name, notations: [first, second] } => {
				write!(f, "no side is called {name:?}; the sides are \"first\" ({first}) and \"second\" ({second})")
			}
			Error::SameNotation(name) => write!(f, "both sides are {name}; name them \"first\" and \"second\""),
		}
	}
}

impl std::error::Error for Error {}

/// The names of the notations: `latex`, `mathml`, `nemeth`, `ueb`, `asciimath`, `omml`, and `unicodemath`.
pub fn notation_names() -> Vec<&'static str> {
	Notation::ALL.iter().map(|n| n.name()).collect()
}

/// The notation with this name, ignoring case.
pub fn notation(name: &str) -> Result<Notation, Error> {
	Notation::from_name(name).ok_or_else(|| Error::UnknownNotation(name.to_string()))
}

/// The settings, as plain fields. The default is the library's.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings {
	/// Write braille in North American Braille ASCII, not Unicode braille. Braille that is read may be either, whatever this says.
	pub ascii_braille: bool,
	/// Whether to write the closing signs of what the input left open. `None` leaves it to each notation: the braille codes write what was typed, and LaTeX, AsciiMath, and UnicodeMath close their brackets.
	pub close_unfinished: Option<bool>,
	/// Whether grade 1 mode is in effect around UEB already, as in a work without contractions.
	pub ueb_grade1: bool,
	/// Whether to leave the namespace declaration off the MathML and the Office Math that are written, for a document that declares it.
	pub omit_namespaces: bool,
	/// Whether to keep braille on one line by leaving out matrices and definitions by cases, which take several. What is left out is reported.
	pub leave_out_tables: bool,
}

impl Settings {
	/// The library's options for these settings.
	pub fn options(&self) -> Options {
		let mut options = Options::default();
		let encoding = if self.ascii_braille { BrailleEncoding::Ascii } else { BrailleEncoding::Unicode };
		options.nemeth.output = encoding;
		options.ueb.output = encoding;
		options.ueb.grade1 = self.ueb_grade1;
		let tables = if self.leave_out_tables { Tables::LeaveOut } else { Tables::Lines };
		options.nemeth.tables = tables;
		options.ueb.tables = tables;
		options.mathml.xmlns = !self.omit_namespaces;
		options.omml.xmlns = !self.omit_namespaces;
		if let Some(close) = self.close_unfinished {
			let unclosed = if close { Unclosed::Close } else { Unclosed::AsTyped };
			options.nemeth.unclosed = unclosed;
			options.ueb.unclosed = unclosed;
			options.latex.unclosed = unclosed;
			options.asciimath.unclosed = unclosed;
			options.unicodemath.unclosed = unclosed;
		}
		options
	}
}

/// One problem that was found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
	/// Which kind: incomplete, ambiguous, unsupported, or malformed. [`DiagnosticClass::name`] names it.
	pub class: DiagnosticClass,
	/// What exactly, in snake case, such as `missing_denominator`. Codes may be added.
	pub code: String,
	/// A sentence for people. The wording may change; match on `code`.
	pub message: String,
	/// Where it begins in the text that was read, if that is known.
	pub start: Option<usize>,
	/// Where it ends.
	pub end: Option<usize>,
	/// For an ambiguous reading, the readings that were not chosen.
	pub alternatives: Vec<String>,
}

/// Counts a library offset, in UTF-8 bytes, in `unit`. The library's offsets are always on character boundaries.
fn out(text: &str, offset: usize, unit: OffsetUnit) -> usize {
	convert_offset(text, offset, OffsetUnit::Utf8, unit).unwrap_or_else(|| length(text, unit))
}

/// Counts spans of `text`, which are in order and apart, in `unit`. Each is counted from the one before, so that many take no longer than one.
fn ranges(spans: &[Span], text: &str, unit: OffsetUnit) -> Vec<Range<usize>> {
	let (mut at, mut counted) = (0, 0);
	let mut count = |to: usize| {
		counted += length(&text[at..to], unit);
		at = to;
		counted
	};
	spans.iter().map(|span| count(span.start)..count(span.end)).collect()
}

/// Counts an offset given in `unit` in UTF-8 bytes.
fn into(text: &str, offset: usize, unit: OffsetUnit) -> Result<usize, Error> {
	convert_offset(text, offset, unit, OffsetUnit::Utf8).ok_or(Error::BadOffset { offset, len: length(text, unit) })
}

/// The length of `text` in `unit`.
fn length(text: &str, unit: OffsetUnit) -> usize {
	match unit {
		OffsetUnit::Utf8 => text.len(),
		OffsetUnit::Utf16 => text.encode_utf16().count(),
		OffsetUnit::Scalar => text.chars().count(),
	}
}

fn problems<'a>(diagnostics: impl Iterator<Item = &'a Diagnostic>, text: &str, unit: OffsetUnit) -> Vec<Problem> {
	diagnostics
		.map(|d| Problem {
			class: d.class(),
			code: d.code.name().to_string(),
			message: d.message.clone(),
			start: d.span.map(|s| out(text, s.start, unit)),
			end: d.span.map(|s| out(text, s.end, unit)),
			alternatives: d.alternatives.clone(),
		})
		.collect()
}

/// A translation of one text.
#[derive(Clone, Debug)]
pub struct Translation {
	inner: mathbridge::Translation,
	unit: OffsetUnit,
}

impl Translation {
	/// The text that was written.
	pub fn text(&self) -> &str {
		self.inner.text()
	}

	/// The text that was read.
	pub fn source(&self) -> &str {
		self.inner.parsed().source()
	}

	/// What was found in reading the source, and then what could not be written. All of the positions are in the source.
	pub fn problems(&self) -> Vec<Problem> {
		problems(self.inner.diagnostics(), self.source(), self.unit)
	}

	/// True if nothing was found: the only case in which the translation can be taken at face value.
	pub fn is_clean(&self) -> bool {
		self.inner.is_clean()
	}

	/// Where a position in the source is in the text that was written. With `after`, a position between two things goes with the one after it.
	pub fn to_target(&self, offset: usize, after: bool) -> Result<usize, Error> {
		let at = into(self.source(), offset, self.unit)?;
		let mapped = self.inner.to_target(at, affinity(after)).map_err(|_| self.bad(self.source(), offset))?;
		Ok(out(self.text(), mapped.offset, self.unit))
	}

	/// Where a position in the text that was written is in the source.
	pub fn to_source(&self, offset: usize, after: bool) -> Result<usize, Error> {
		let at = into(self.text(), offset, self.unit)?;
		let mapped = self.inner.to_source(at, affinity(after)).map_err(|_| self.bad(self.text(), offset))?;
		Ok(out(self.source(), mapped.offset, self.unit))
	}

	/// The parts of the text that was written that a stretch of the source is, as to show what is selected in one of them in the other. There can be several, where the other notation writes those parts in another order or with something between them, and there are none for a stretch that has nothing of its own there, such as a brace, or for an empty one. They are in order and apart.
	pub fn target_ranges(&self, start: usize, end: usize) -> Result<Vec<Range<usize>>, Error> {
		let span = self.span(self.source(), start, end)?;
		Ok(ranges(&self.inner.map().target_spans(span), self.text(), self.unit))
	}

	/// The parts of the source that a stretch of the text that was written is. See [`Translation::target_ranges`].
	pub fn source_ranges(&self, start: usize, end: usize) -> Result<Vec<Range<usize>>, Error> {
		let span = self.span(self.text(), start, end)?;
		Ok(ranges(&self.inner.map().source_spans(span), self.source(), self.unit))
	}

	fn span(&self, text: &str, start: usize, end: usize) -> Result<Span, Error> {
		if start > end {
			return Err(Error::BadRange { start, end });
		}
		Ok(Span::new(into(text, start, self.unit)?, into(text, end, self.unit)?))
	}

	fn bad(&self, text: &str, offset: usize) -> Error {
		Error::BadOffset { offset, len: length(text, self.unit) }
	}
}

fn affinity(after: bool) -> Affinity {
	if after { Affinity::After } else { Affinity::Before }
}

/// Translates `text` from one notation to another, with offsets counted in `unit`.
pub fn translate(text: &str, from: Notation, to: Notation, settings: &Settings, unit: OffsetUnit) -> Translation {
	Translation { inner: mathbridge::translate(text, from, to, &settings.options()), unit }
}

/// One of the two texts of an [`Editor`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
	/// The first.
	First,
	/// The second.
	Second,
}

impl From<Side> for mathbridge::Side {
	fn from(side: Side) -> Self {
		match side {
			Side::First => mathbridge::Side::First,
			Side::Second => mathbridge::Side::Second,
		}
	}
}

/// What an edit to one text did to the other.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Change {
	/// Nothing.
	None,
	/// It was changed where the edit made a difference, and kept as it was written everywhere else.
	Merged,
	/// It was translated again as a whole.
	Rewritten,
}

impl Change {
	/// `none`, `merged`, or `rewritten`.
	pub fn name(self) -> &'static str {
		match self {
			Change::None => "none",
			Change::Merged => "merged",
			Change::Rewritten => "rewritten",
		}
	}
}

impl From<mathbridge::Change> for Change {
	fn from(change: mathbridge::Change) -> Self {
		match change {
			mathbridge::Change::None => Change::None,
			mathbridge::Change::Merged => Change::Merged,
			mathbridge::Change::Rewritten => Change::Rewritten,
		}
	}
}

/// Two texts of one expression, such as its braille and its LaTeX, kept in step: an edit to either is carried to the other.
#[derive(Clone, Debug)]
pub struct Editor {
	linked: Linked,
	unit: OffsetUnit,
}

impl Editor {
	/// Two empty texts, in these notations.
	pub fn new(first: Notation, second: Notation, settings: &Settings, unit: OffsetUnit) -> Editor {
		Editor { linked: Linked::new(first, second, settings.options()), unit }
	}

	/// The side with this name: `first` or `second`, or the name of its notation if the two sides are in different notations.
	pub fn side_named(&self, name: &str) -> Result<Side, Error> {
		match name {
			"first" => return Ok(Side::First),
			"second" => return Ok(Side::Second),
			_ => {}
		}
		let notations = [self.notation(Side::First).name(), self.notation(Side::Second).name()];
		match notations.map(|n| n.eq_ignore_ascii_case(name)) {
			[true, true] => Err(Error::SameNotation(notations[0])),
			[true, false] => Ok(Side::First),
			[false, true] => Ok(Side::Second),
			[false, false] => Err(Error::UnknownSide { name: name.to_string(), notations }),
		}
	}

	/// The notation of `side`.
	pub fn notation(&self, side: Side) -> Notation {
		self.linked.parsed(side.into()).notation
	}

	/// The text of `side`.
	pub fn text(&self, side: Side) -> &str {
		self.linked.text(side.into())
	}

	/// Replaces the text of `side`, and carries the difference to the other.
	pub fn set_text(&mut self, side: Side, text: &str) -> Change {
		self.linked.set_text(side.into(), text).into()
	}

	/// Replaces what is between `start` and `end` in the text of `side` with `text`, and carries that to the other. On error nothing changes.
	pub fn replace(&mut self, side: Side, start: usize, end: usize, text: &str) -> Result<Change, Error> {
		if start > end {
			return Err(Error::BadRange { start, end });
		}
		let current = self.text(side);
		let range = into(current, start, self.unit)?..into(current, end, self.unit)?;
		let edit = Edit::replace(range, text);
		// The offsets were checked, so this does not fail.
		self.linked.apply(side.into(), &edit).map(Change::from).map_err(|_| Error::BadRange { start, end })
	}

	/// Sets both texts as they were, as when a document is opened again. The second is kept if it still says the same as the first, and translated again if not.
	pub fn restore(&mut self, first: &str, second: &str) -> Change {
		self.linked.restore(first, second).into()
	}

	/// What was found in reading the text of `side`, and then what could not be carried to the other. All of the positions are in the text of `side`.
	pub fn problems(&self, side: Side) -> Vec<Problem> {
		problems(self.linked.diagnostics(side.into()).iter(), self.text(side), self.unit)
	}

	/// Where a cursor at `offset` in the text of `side` belongs in the other, so that typing there does what typing here would.
	pub fn locate(&self, side: Side, offset: usize) -> Result<usize, Error> {
		let at = into(self.text(side), offset, self.unit)?;
		let other = side_other(side);
		let mapped = self
			.linked
			.locate(side.into(), at)
			.map_err(|_| Error::BadOffset { offset, len: length(self.text(side), self.unit) })?;
		Ok(out(self.text(other), mapped.offset, self.unit))
	}

	/// Changes the notation of `side`, and writes its text anew in it. The other text stays as it is.
	pub fn set_notation(&mut self, side: Side, notation: Notation) {
		if notation == self.notation(side) {
			return;
		}
		let kept = side_other(side);
		let (first, second) = match side {
			Side::First => (notation, self.notation(kept)),
			Side::Second => (self.notation(kept), notation),
		};
		let text = self.text(kept).to_string();
		self.linked = Linked::new(first, second, self.linked.options().clone());
		self.set_text(kept, &text);
	}

	/// True if the text of `side` is just what the other translates to, so that the other is enough to have both again.
	pub fn follows(&self, side: Side) -> bool {
		self.linked.translation(side_other(side).into()).text() == self.text(side)
	}

	/// The text of `side` in another notation, such as MathML for a screen reader to speak.
	pub fn render(&self, side: Side, to: Notation) -> String {
		self.linked.parsed(side.into()).render(to, self.linked.options()).into_text()
	}
}

fn side_other(side: Side) -> Side {
	match side {
		Side::First => Side::Second,
		Side::Second => Side::First,
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn translates_and_counts_offsets_in_the_host_unit() {
		let t = translate(r"\frac{1}{2}", Notation::Latex, Notation::Nemeth, &Settings::default(), OffsetUnit::Scalar);
		assert_eq!(t.text(), "⠹⠂⠌⠆⠼");
		assert!(t.is_clean());
		// The end of the LaTeX is the end of the braille: five cells.
		assert_eq!(t.to_target(11, false), Ok(5));
		assert_eq!(t.to_source(5, false), Ok(11));
		assert_eq!(t.to_target(12, false), Err(Error::BadOffset { offset: 12, len: 11 }));
		let utf8 = translate(r"\frac{1}{2}", Notation::Latex, Notation::Nemeth, &Settings::default(), OffsetUnit::Utf8);
		assert_eq!(utf8.to_target(11, false), Ok(15));
	}

	#[test]
	fn a_selection_can_be_in_several_places() {
		// The letters are two UTF-16 units each in print, and one cell or two in braille.
		let of = |unit| translate("𝐱+𝐲", Notation::Latex, Notation::MathMl, &Settings::default(), unit);
		let t = of(OffsetUnit::Utf16);
		let units: Vec<u16> = t.text().encode_utf16().collect();
		let written = |ranges: Vec<Range<usize>>| {
			ranges.into_iter().map(|r| String::from_utf16(&units[r]).unwrap()).collect::<Vec<_>>()
		};
		assert_eq!(written(t.target_ranges(0, 5).unwrap()), ["𝐱", "+", "𝐲"], "with tags between them");
		assert_eq!(written(t.target_ranges(3, 5).unwrap()), ["𝐲"]);
		assert_eq!(t.target_ranges(2, 2), Ok(vec![]), "nothing is selected");
		let all = t.source_ranges(0, units.len()).unwrap();
		assert_eq!(all, [Range { start: 0, end: 5 }], "touching parts are one");
		assert_eq!(t.target_ranges(3, 2), Err(Error::BadRange { start: 3, end: 2 }));
		assert_eq!(t.target_ranges(0, 1), Err(Error::BadOffset { offset: 1, len: 5 }), "inside a letter");
		assert_eq!(of(OffsetUnit::Scalar).source_ranges(0, 0), Ok(vec![]));
	}

	#[test]
	fn problems_have_names_and_positions() {
		let t = translate("⠹⠂⠌", Notation::Nemeth, Notation::Latex, &Settings::default(), OffsetUnit::Scalar);
		assert_eq!(t.text(), r"\frac{1}{}");
		let problems = t.problems();
		assert!(!problems.is_empty());
		assert!(problems.iter().all(|p| p.class == DiagnosticClass::Incomplete), "{problems:?}");
		assert!(problems.iter().all(|p| p.end.is_some_and(|end| end <= 3)), "{problems:?}");
		assert!(problems.iter().all(|p| p.code.chars().all(|c| c.is_ascii_lowercase() || c == '_')));
	}

	#[test]
	fn settings_reach_the_library() {
		let settings = Settings { ascii_braille: true, ..Settings::default() };
		let t = translate(r"\frac{1}{2}", Notation::Latex, Notation::Ueb, &settings, OffsetUnit::Scalar);
		assert_eq!(t.text(), "#a/b");
		let settings = Settings { omit_namespaces: true, ..Settings::default() };
		let t = translate("x", Notation::Latex, Notation::MathMl, &settings, OffsetUnit::Scalar);
		assert!(!t.text().contains("xmlns"));
		let closed = Settings { close_unfinished: Some(true), ..Settings::default() };
		let t = translate("⠹⠂⠌⠆", Notation::Nemeth, Notation::Nemeth, &closed, OffsetUnit::Scalar);
		assert_eq!(t.text(), "⠹⠂⠌⠆⠼");
		let matrix = r"\begin{pmatrix}1\\2\end{pmatrix}";
		for code in [Notation::Nemeth, Notation::Ueb] {
			let t = translate(matrix, Notation::Latex, code, &Settings::default(), OffsetUnit::Scalar);
			assert_eq!((t.text().lines().count(), t.problems().len()), (2, 0));
			let one_line = Settings { leave_out_tables: true, ..Settings::default() };
			let t = translate(matrix, Notation::Latex, code, &one_line, OffsetUnit::Scalar);
			assert_eq!((t.text(), t.problems().len()), ("", 1));
		}
	}

	#[test]
	fn unknown_notations_are_errors() {
		assert_eq!(notation("LaTeX"), Ok(Notation::Latex));
		let error = notation("klingon").unwrap_err();
		assert_eq!(error, Error::UnknownNotation("klingon".into()));
		assert!(error.to_string().contains("nemeth"));
	}

	#[test]
	fn a_side_changes_its_notation() {
		let mut editor = Editor::new(Notation::Nemeth, Notation::Latex, &Settings::default(), OffsetUnit::Utf16);
		editor.set_text(Side::Second, r"\dfrac{1}{2}");
		assert!(editor.follows(Side::First));
		assert!(!editor.follows(Side::Second), "the braille does not say \\dfrac");
		// The print is as it was typed, and the braille is written anew.
		editor.set_notation(Side::First, Notation::Ueb);
		assert_eq!((editor.notation(Side::First), editor.text(Side::First)), (Notation::Ueb, "⠼⠁⠌⠃"));
		assert_eq!(editor.text(Side::Second), r"\dfrac{1}{2}");
		editor.set_notation(Side::Second, Notation::Latex);
		assert_eq!(editor.text(Side::Second), r"\dfrac{1}{2}", "it was in that notation already");
		editor.set_notation(Side::Second, Notation::AsciiMath);
		assert_eq!(editor.text(Side::Second), "1/2");
	}

	#[test]
	fn an_editor_keeps_two_texts_in_step() {
		let mut editor = Editor::new(Notation::Nemeth, Notation::Latex, &Settings::default(), OffsetUnit::Utf16);
		assert_eq!(editor.notation(Side::First), Notation::Nemeth);
		editor.set_text(Side::Second, r"\frac{1}{2}");
		assert_eq!(editor.text(Side::First), "⠹⠂⠌⠆⠼");
		// Change the numerator in the braille: cell 1 of 5.
		assert_eq!(editor.replace(Side::First, 1, 2, "⠒"), Ok(Change::Merged));
		assert_eq!(editor.text(Side::Second), r"\frac{3}{2}");
		assert_eq!(editor.locate(Side::First, 2), Ok(7));
		assert_eq!(editor.replace(Side::First, 2, 1, ""), Err(Error::BadRange { start: 2, end: 1 }));
		assert_eq!(editor.replace(Side::First, 0, 9, ""), Err(Error::BadOffset { offset: 9, len: 5 }));
		assert!(editor.problems(Side::First).is_empty());
		assert!(editor.render(Side::Second, Notation::MathMl).contains("<mfrac>"));
		assert_eq!(editor.side_named("LaTeX"), Ok(Side::Second));
		assert_eq!(editor.side_named("first"), Ok(Side::First));
		assert!(matches!(editor.side_named("ueb"), Err(Error::UnknownSide { .. })));
		let same = Editor::new(Notation::Ueb, Notation::Ueb, &Settings::default(), OffsetUnit::Utf16);
		assert_eq!(same.side_named("ueb"), Err(Error::SameNotation("ueb")));
	}
}
