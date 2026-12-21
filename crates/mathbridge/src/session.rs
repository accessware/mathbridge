//! Stateful editing: an input buffer that is reparsed after every change.
//!
//! A [`Session`] is what an interactive caller holds: an equation editor, a calculator's entry line, or a braille notetaker. Each keystroke becomes an [`Edit`]; after it, [`Session::parsed`] and [`Session::translate`] describe the buffer as it now stands, however unfinished.
//!
//! The whole buffer is reparsed on every edit. Expressions are short, parsing is linear, and this keeps the session trivially correct: its state after any sequence of edits is exactly what parsing the final text from scratch gives. See `docs/architecture.md` for when that would need revisiting.

use crate::{
	Notation, Options, Parsed, Translation, parse,
	text::{Affinity, Span},
};

/// A change to a text: replace the bytes in `range` with `replacement`.
#[derive(Clone, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub struct Edit {
	/// The stretch of the current text to remove. Empty for a pure insertion.
	pub range: Span,
	/// The text to put in its place. Empty for a pure deletion.
	pub replacement: String,
}

impl Edit {
	/// Inserts `text` at `offset`.
	pub fn insert(offset: usize, text: impl Into<String>) -> Edit {
		Edit { range: Span::empty(offset), replacement: text.into() }
	}

	/// Removes `range`.
	pub fn delete(range: impl Into<Span>) -> Edit {
		Edit { range: range.into(), replacement: String::new() }
	}

	/// Replaces `range` with `text`.
	pub fn replace(range: impl Into<Span>, text: impl Into<String>) -> Edit {
		Edit { range: range.into(), replacement: text.into() }
	}

	/// Where a position in the text before this edit ends up after it.
	///
	/// Positions before the edit stay put, and positions after it shift by the change in length. A position inside the replaced stretch, or exactly at an insertion point, has no single image: `Before` keeps it in front of the new text and `After` puts it behind.
	pub fn transform_offset(&self, offset: usize, affinity: Affinity) -> usize {
		let Span { start, end } = self.range;
		// Offsets near `usize::MAX` cannot be in any text, but this must not overflow on them.
		let new_end = start.saturating_add(self.replacement.len());
		if offset < start || (offset == start && start < end) {
			offset
		} else if offset > end || (offset == end && start < end) {
			(offset - end).saturating_add(new_end)
		} else {
			match affinity {
				Affinity::Before => start,
				Affinity::After => new_end,
			}
		}
	}
}

/// Why an [`Edit`] could not be applied. The session is unchanged.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub enum EditError {
	/// The range ends before it begins.
	Reversed {
		/// Where the range begins.
		start: usize,
		/// Where it ends.
		end: usize,
	},
	/// The range reaches past the end of the text.
	OutOfRange {
		/// The end of the offending range.
		end: usize,
		/// The length of the text.
		len: usize,
	},
	/// An end of the range falls inside a multi-byte character.
	NotCharBoundary {
		/// The offending offset.
		offset: usize,
	},
}

impl std::fmt::Display for EditError {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		match self {
			EditError::Reversed { start, end } => {
				write!(f, "the edit ends at offset {end}, before it begins at offset {start}")
			}
			EditError::OutOfRange { end, len } => {
				write!(f, "the edit reaches offset {end}, but the text is {len} bytes long")
			}
			EditError::NotCharBoundary { offset } => {
				write!(f, "offset {offset} is inside a character")
			}
		}
	}
}

impl std::error::Error for EditError {}

/// `text` after `edit`.
pub(crate) fn apply_edit(text: &str, edit: &Edit) -> Result<String, EditError> {
	let Span { start, end } = edit.range;
	if start > end {
		return Err(EditError::Reversed { start, end });
	}
	if end > text.len() {
		return Err(EditError::OutOfRange { end, len: text.len() });
	}
	for offset in [start, end] {
		if !text.is_char_boundary(offset) {
			return Err(EditError::NotCharBoundary { offset });
		}
	}
	let mut next = String::with_capacity(text.len() - (end - start) + edit.replacement.len());
	next.push_str(&text[..start]);
	next.push_str(&edit.replacement);
	next.push_str(&text[end..]);
	Ok(next)
}

/// An input buffer in one notation, kept parsed. See the [module docs](self).
#[derive(Clone, Debug)]
pub struct Session {
	options: Options,
	parsed: Parsed,
	revision: u64,
}

impl Session {
	/// An empty buffer.
	pub fn new(notation: Notation, options: Options) -> Session {
		Session::with_text(notation, options, "")
	}

	/// A buffer that starts out holding `text`.
	pub fn with_text(notation: Notation, options: Options, text: &str) -> Session {
		let parsed = parse(text, notation, &options);
		Session { options, parsed, revision: 0 }
	}

	/// The notation of the buffer.
	pub fn notation(&self) -> Notation {
		self.parsed.notation
	}

	/// The options the session parses and renders with.
	pub fn options(&self) -> &Options {
		&self.options
	}

	/// The current text.
	pub fn text(&self) -> &str {
		&self.parsed.source
	}

	/// The parse of the current text.
	pub fn parsed(&self) -> &Parsed {
		&self.parsed
	}

	/// How many edits have been applied. Useful for noticing stale results.
	pub fn revision(&self) -> u64 {
		self.revision
	}

	/// Applies an edit and reparses. On error nothing changes.
	pub fn apply(&mut self, edit: &Edit) -> Result<(), EditError> {
		let next = apply_edit(&self.parsed.source, edit)?;
		self.parsed = parse(&next, self.parsed.notation, &self.options);
		self.revision += 1;
		Ok(())
	}

	/// Inserts `text` at `offset`.
	pub fn insert(&mut self, offset: usize, text: &str) -> Result<(), EditError> {
		self.apply(&Edit::insert(offset, text))
	}

	/// Removes `range`.
	pub fn delete(&mut self, range: impl Into<Span>) -> Result<(), EditError> {
		self.apply(&Edit::delete(range))
	}

	/// Replaces the whole buffer.
	pub fn set_text(&mut self, text: &str) {
		self.parsed = parse(text, self.parsed.notation, &self.options);
		self.revision += 1;
	}

	/// Translates the current text into another notation. The result owns a copy of the parse, so it stays valid after further edits.
	pub fn translate(&self, to: Notation) -> Translation {
		let rendered = self.parsed.render(to, &self.options);
		let map = self.parsed.map_to(&rendered);
		Translation { parsed: self.parsed.clone(), rendered, map }
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn offsets_through_an_insertion() {
		let e = Edit::insert(3, "ab");
		assert_eq!(e.transform_offset(2, Affinity::Before), 2);
		assert_eq!(e.transform_offset(3, Affinity::Before), 3);
		assert_eq!(e.transform_offset(3, Affinity::After), 5);
		assert_eq!(e.transform_offset(4, Affinity::Before), 6);
	}

	#[test]
	fn offsets_through_a_deletion_and_a_replacement() {
		let d = Edit::delete(2..5);
		assert_eq!(d.transform_offset(1, Affinity::After), 1);
		assert_eq!(d.transform_offset(2, Affinity::After), 2);
		assert_eq!(d.transform_offset(3, Affinity::Before), 2);
		assert_eq!(d.transform_offset(3, Affinity::After), 2);
		assert_eq!(d.transform_offset(5, Affinity::Before), 2);
		assert_eq!(d.transform_offset(7, Affinity::Before), 4);

		let r = Edit::replace(2..5, "x");
		assert_eq!(r.transform_offset(2, Affinity::After), 2);
		assert_eq!(r.transform_offset(4, Affinity::Before), 2);
		assert_eq!(r.transform_offset(4, Affinity::After), 3);
		assert_eq!(r.transform_offset(5, Affinity::Before), 3);
		assert_eq!(r.transform_offset(6, Affinity::Before), 4);
	}

	#[test]
	fn offsets_far_past_any_text_do_not_overflow() {
		let e = Edit::insert(usize::MAX, "x");
		assert_eq!(e.transform_offset(usize::MAX, Affinity::After), usize::MAX);
		assert_eq!(e.transform_offset(usize::MAX, Affinity::Before), usize::MAX);
		assert_eq!(Edit::insert(5, "x").transform_offset(usize::MAX, Affinity::Before), usize::MAX);
	}

	#[test]
	fn bad_edits_are_rejected_and_change_nothing() {
		let mut s = Session::with_text(Notation::Nemeth, Options::default(), "⠼⠂");
		assert_eq!(s.insert(7, "⠬"), Err(EditError::OutOfRange { end: 7, len: 6 }));
		assert_eq!(s.insert(1, "⠬"), Err(EditError::NotCharBoundary { offset: 1 }));
		assert_eq!(s.delete(Span { start: 4, end: 3 }), Err(EditError::Reversed { start: 4, end: 3 }));
		assert_eq!(s.text(), "⠼⠂");
		assert_eq!(s.revision(), 0);
	}
}
