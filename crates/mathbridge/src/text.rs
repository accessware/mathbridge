//! Positions in text: spans, offset units, and cursor affinity.
//!
//! Every position this crate reports or accepts is a **UTF-8 byte offset** into a string, and always falls on a `char` boundary. That is the unit Rust strings index by, so no conversion is needed to slice with it.
//!
//! Callers on other platforms count differently, so [`convert_offset`] turns an offset in one [`OffsetUnit`] into another:
//!
//! * [`OffsetUnit::Utf8`]: bytes. What this crate uses everywhere.
//! * [`OffsetUnit::Utf16`]: UTF-16 code units. What JavaScript, Java, .NET, Objective-C `NSString`, and most platform accessibility APIs count.
//! * [`OffsetUnit::Scalar`]: Unicode scalar values (`char`s). For braille this is also the **cell index**: one braille cell is one scalar value both in Unicode braille (U+2800..=U+283F) and in ASCII braille.
//!
//! A cursor sits *between* two characters, so an offset alone does not say which neighbour it belongs to. [`Affinity`] does, and it matters as soon as a translation inserts text (an indicator, a closing delimiter) at exactly that point.

use std::fmt;

/// A half-open range of UTF-8 byte offsets, `start..end`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
#[non_exhaustive]
pub struct Span {
	/// Offset of the first byte.
	pub start: usize,
	/// Offset one past the last byte.
	pub end: usize,
}

impl Span {
	/// The range `start..end`. If `end < start` the span is empty at `start`.
	pub fn new(start: usize, end: usize) -> Self {
		Span { start, end: end.max(start) }
	}

	/// The empty range at `offset`.
	pub fn empty(offset: usize) -> Self {
		Span { start: offset, end: offset }
	}

	/// Number of bytes covered. A span made with its end before its start, which the public fields allow, covers none.
	pub fn len(self) -> usize {
		self.end.saturating_sub(self.start)
	}

	/// True if no bytes are covered, as [`Span::len`] counts them.
	pub fn is_empty(self) -> bool {
		self.len() == 0
	}

	/// The smallest span that contains both `self` and `other`.
	pub fn cover(self, other: Span) -> Span {
		Span { start: self.start.min(other.start), end: self.end.max(other.end) }
	}

	/// True if `other` lies entirely inside `self`.
	pub fn contains_span(self, other: Span) -> bool {
		self.start <= other.start && other.end <= self.end
	}

	/// True if the two spans share at least one byte.
	pub fn intersects(self, other: Span) -> bool {
		self.start < other.end && other.start < self.end
	}

	/// The text this span covers, or `None` if the span does not fit `text` or cuts a character in half.
	pub fn slice(self, text: &str) -> Option<&str> {
		text.get(self.start..self.end)
	}
}

impl fmt::Debug for Span {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "{}..{}", self.start, self.end)
	}
}

impl fmt::Display for Span {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "{}..{}", self.start, self.end)
	}
}

impl From<std::ops::Range<usize>> for Span {
	fn from(r: std::ops::Range<usize>) -> Self {
		Span::new(r.start, r.end)
	}
}

/// Which neighbour a cursor position belongs to.
///
/// In `x^2+1` the cursor between `2` and `+` is one position. In the Nemeth translation `⠭⠘⠆⠐⠬⠂` there are two candidates for it: before the baseline indicator `⠐` (still attached to the `2`) and after it (attached to the `+`). Affinity picks one.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Affinity {
	/// The cursor belongs to the character before it. This is where a cursor naturally is after typing that character.
	#[default]
	Before,
	/// The cursor belongs to the character after it.
	After,
}

/// A unit that text offsets can be counted in. See the [module docs](self).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum OffsetUnit {
	/// UTF-8 bytes.
	Utf8,
	/// UTF-16 code units.
	Utf16,
	/// Unicode scalar values. For braille text, braille cells.
	Scalar,
}

/// Converts `offset`, counted in `from` units from the start of `text`, into `to` units.
///
/// Returns `None` if `offset` is past the end of `text` or does not fall on a character boundary (inside a multi-byte UTF-8 sequence, or between the two halves of a UTF-16 surrogate pair). It never panics.
///
/// This is a linear scan. That is fine for single expressions, which is what this crate handles; a caller converting many offsets into the same long text should build its own table.
///
/// ```
/// use mathbridge::text::{convert_offset, OffsetUnit};
/// // "⠼⠂" is two braille cells, six UTF-8 bytes, two UTF-16 units.
/// assert_eq!(convert_offset("⠼⠂", 1, OffsetUnit::Scalar, OffsetUnit::Utf8), Some(3));
/// assert_eq!(convert_offset("⠼⠂", 6, OffsetUnit::Utf8, OffsetUnit::Utf16), Some(2));
/// assert_eq!(convert_offset("⠼⠂", 4, OffsetUnit::Utf8, OffsetUnit::Scalar), None);
/// ```
pub fn convert_offset(text: &str, offset: usize, from: OffsetUnit, to: OffsetUnit) -> Option<usize> {
	let mut utf8 = 0usize;
	let mut utf16 = 0usize;
	let mut scalar = 0usize;
	let pick = |unit: OffsetUnit, utf8: usize, utf16: usize, scalar: usize| match unit {
		OffsetUnit::Utf8 => utf8,
		OffsetUnit::Utf16 => utf16,
		OffsetUnit::Scalar => scalar,
	};
	for ch in text.chars() {
		let here = pick(from, utf8, utf16, scalar);
		if here == offset {
			return Some(pick(to, utf8, utf16, scalar));
		}
		if here > offset {
			return None;
		}
		utf8 += ch.len_utf8();
		utf16 += ch.len_utf16();
		scalar += 1;
	}
	(pick(from, utf8, utf16, scalar) == offset).then(|| pick(to, utf8, utf16, scalar))
}

/// The largest character boundary of `text` that is not after `offset`.
///
/// Offsets past the end clamp to `text.len()`.
pub fn floor_char_boundary(text: &str, offset: usize) -> usize {
	let mut i = offset.min(text.len());
	while !text.is_char_boundary(i) {
		i -= 1;
	}
	i
}

/// How far an input begins and ends with nothing but delimiters around the whole of it and spaces, as LaTeX's `$` and AsciiMath's `` ` ``, which are accepted and ignored there.
#[derive(Clone, Copy)]
pub(crate) struct Outer {
	/// Where what is inside them begins.
	start: usize,
	/// Where what is inside them ends.
	end: usize,
}

impl Outer {
	/// The outer delimiters of `input`, where `outer` is true of a delimiter or a space.
	pub(crate) fn of(input: &str, outer: impl Fn(char) -> bool + Copy) -> Self {
		Self { start: input.len() - input.trim_start_matches(outer).len(), end: input.trim_end_matches(outer).len() }
	}

	/// True if `span` is among the outer delimiters: none of it is inside them.
	pub(crate) fn holds(self, span: Span) -> bool {
		span.start < self.start || span.end > self.end
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn outer_delimiters_are_those_at_either_end() {
		let text = " $$x$y$ ";
		let outer = Outer::of(text, |c| c == '$' || c.is_whitespace());
		let at = |i: usize| outer.holds(Span::new(i, i + 1));
		assert!(at(1) && at(2) && at(6) && at(7));
		assert!(!at(3) && !at(4) && !at(5));
	}

	#[test]
	fn span_basics() {
		let s = Span::new(2, 5);
		assert_eq!(s.len(), 3);
		assert!(!s.is_empty());
		assert!(Span::empty(4).is_empty());
		assert_eq!(Span::new(5, 2), Span::empty(5));
		assert_eq!(s.cover(Span::new(4, 9)), Span::new(2, 9));
		assert!(s.contains_span(Span::new(3, 5)));
		assert!(!s.contains_span(Span::new(3, 6)));
		assert!(s.intersects(Span::new(4, 9)));
		assert!(!s.intersects(Span::new(5, 9)));
		assert_eq!(s.slice("abcdefg"), Some("cde"));
		assert_eq!(s.slice("abc"), None);
		assert_eq!(Span::new(1, 2).slice("⠼"), None, "cuts a character");
	}

	#[test]
	fn offsets_ascii_are_identical_in_every_unit() {
		for unit in [OffsetUnit::Utf8, OffsetUnit::Utf16, OffsetUnit::Scalar] {
			for i in 0..=5 {
				assert_eq!(convert_offset("x^2+1", i, OffsetUnit::Utf8, unit), Some(i));
			}
			assert_eq!(convert_offset("x^2+1", 6, OffsetUnit::Utf8, unit), None);
		}
	}

	#[test]
	fn offsets_braille_cells() {
		let text = "⠭⠘⠆";
		assert_eq!(convert_offset(text, 2, OffsetUnit::Scalar, OffsetUnit::Utf8), Some(6));
		assert_eq!(convert_offset(text, 9, OffsetUnit::Utf8, OffsetUnit::Scalar), Some(3));
		assert_eq!(convert_offset(text, 3, OffsetUnit::Utf16, OffsetUnit::Utf8), Some(9));
		assert_eq!(convert_offset(text, 5, OffsetUnit::Utf8, OffsetUnit::Scalar), None);
		assert_eq!(convert_offset(text, 4, OffsetUnit::Scalar, OffsetUnit::Utf8), None);
	}

	#[test]
	fn offsets_outside_the_bmp() {
		// U+1D465 MATHEMATICAL ITALIC SMALL X: 4 UTF-8 bytes, 2 UTF-16 units.
		let text = "a\u{1D465}b";
		assert_eq!(convert_offset(text, 5, OffsetUnit::Utf8, OffsetUnit::Utf16), Some(3));
		assert_eq!(convert_offset(text, 3, OffsetUnit::Utf16, OffsetUnit::Scalar), Some(2));
		assert_eq!(convert_offset(text, 2, OffsetUnit::Utf16, OffsetUnit::Utf8), None, "inside a surrogate pair");
		assert_eq!(convert_offset(text, 2, OffsetUnit::Scalar, OffsetUnit::Utf16), Some(3));
	}

	#[test]
	fn floor_boundary() {
		assert_eq!(floor_char_boundary("⠭⠘", 4), 3);
		assert_eq!(floor_char_boundary("⠭⠘", 3), 3);
		assert_eq!(floor_char_boundary("⠭⠘", 99), 6);
		assert_eq!(floor_char_boundary("", 3), 0);
	}
}
