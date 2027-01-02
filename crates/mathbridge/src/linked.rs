//! Two texts of one expression, either of which can be edited.
//!
//! A [`Session`](crate::Session) has one text, and what it translates to is written anew each time. [`Linked`] has two, in two notations, and an edit to either is carried to the other. What the author of the other text wrote stays as they wrote it: an edit to the braille of `\dfrac{1}{2} + x` that makes the `x` a `y` gives `\dfrac{1}{2} + y`, and not `\frac{1}{2}+y`.
//!
//! # How an edit is carried over
//!
//! The text that was edited is translated as it was before the edit and as it is after. The difference between the two translations is what has to happen to the other text, which may be spelled differently from either. So the three are merged, piece by piece, in the way that version control merges two changes to one file. The pieces are the [segments](crate::map) of the texts, and two of them match if they write the same part of the same kind of node, however they are spelled.
//!
//! A merge can go wrong, so its result is read again, and passes only if it says the same as the new translation, or translates to what reads as just what was typed. Of those that pass, the one that changes the author's text least is used. If nothing that was tried passes, the other text is replaced by the new translation, and [`Change::Rewritten`] says so.
//!
//! # Unfinished input
//!
//! A fraction that is open in one text is open in the other. So LaTeX, AsciiMath and UnicodeMath are written as far as the expression has got, whatever [`Options`] says. MathML and Office Math have no way to leave one open.

use std::sync::OnceLock;

use crate::{
	Notation, Options, Parsed, Rendered, Unclosed,
	braille::{BrailleEncoding, Cell},
	diag::{Diagnostic, DiagnosticClass, DiagnosticCode},
	map::{MapKind, MappedOffset, OffsetOutOfRange, Part, Segment, SourceMap, map_offset},
	parse,
	session::{Edit, EditError, apply_edit},
	text::Affinity,
	tree::{NodeId, NodeKind, Slot},
};

/// One of the two texts of a [`Linked`].
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Side {
	/// The first text.
	First,
	/// The second text.
	Second,
}

impl Side {
	/// The other one.
	pub fn other(self) -> Side {
		match self {
			Side::First => Side::Second,
			Side::Second => Side::First,
		}
	}
}

/// What an edit to one text did to the other.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Change {
	/// Nothing. The edit makes no difference there.
	None,
	/// It was changed where the edit made a difference, and is otherwise as its author wrote it.
	Merged,
	/// It was replaced by a new translation. Spacing and spelling that were its author's own are gone, and so is anything in it that could not be translated.
	Rewritten,
}

/// Two texts of one expression. See the [module docs](self).
#[derive(Clone, Debug)]
pub struct Linked {
	options: Options,
	first: Text,
	second: Text,
}

/// One of the texts, with what is worked out from it when it is first asked for, and kept until it is no longer true: a cursor moves far more often than a text changes.
#[derive(Debug)]
struct Text {
	parsed: Parsed,
	/// The text, translated into the notation of the other. It holds as long as this text does.
	translation: OnceLock<Rendered>,
	/// How the two texts go together. It holds as long as both do.
	link: OnceLock<Link>,
}

/// How positions in a text go to the other.
#[derive(Clone, Debug)]
struct Link {
	/// From the text to its translation.
	map: SourceMap,
	/// From the segments of the translation to those of the other text.
	pairs: Vec<Option<usize>>,
}

impl Clone for Text {
	/// A copy works things out for itself. Copies are kept to undo edits with, and most are never asked for anything.
	fn clone(&self) -> Text {
		Text::new(self.parsed.clone())
	}
}

impl Text {
	fn new(parsed: Parsed) -> Text {
		Text { parsed, translation: OnceLock::new(), link: OnceLock::new() }
	}
}

impl Linked {
	/// Two empty texts.
	pub fn new(first: Notation, second: Notation, options: Options) -> Linked {
		let mut options = options;
		options.latex.unclosed = Unclosed::AsTyped;
		options.asciimath.unclosed = Unclosed::AsTyped;
		options.nemeth.unclosed = Unclosed::AsTyped;
		options.ueb.unclosed = Unclosed::AsTyped;
		options.unicodemath.unclosed = Unclosed::AsTyped;
		let empty = |notation| Text::new(parse("", notation, &options));
		Linked { first: empty(first), second: empty(second), options }
	}

	/// Puts back two texts that were linked before. If they do not say the same, `second` is replaced by a translation of `first`, and the result is [`Change::Rewritten`].
	pub fn restore(&mut self, first: &str, second: &str) -> Change {
		let options = &self.options;
		let first = parse(first, self.first.parsed.notation, options);
		let second = parse(second, self.second.parsed.notation, options);
		let goal = |from: &Parsed, to: &Parsed| Goal::new(None, &from.render(to.notation, options), from, to, options);
		let of_second = goal(&first, &second);
		let (second, change) =
			if of_second.is_met_by(&second, options) || goal(&second, &first).is_met_by(&first, options) {
				(second, Change::None)
			} else {
				(of_second.read, Change::Rewritten)
			};
		(self.first, self.second) = (Text::new(first), Text::new(second));
		change
	}

	/// The parse of a text as it stands.
	pub fn parsed(&self, side: Side) -> &Parsed {
		&self.of(side).parsed
	}

	fn of(&self, side: Side) -> &Text {
		match side {
			Side::First => &self.first,
			Side::Second => &self.second,
		}
	}

	/// The text of `side` as it is translated into the notation of the other. The text there can be spelled otherwise: it is its author's.
	///
	/// This is worked out once for each text, however often it is asked for.
	pub fn translation(&self, side: Side) -> &Rendered {
		let text = self.of(side);
		text.translation.get_or_init(|| text.parsed.render(self.parsed(side.other()).notation, &self.options))
	}

	/// How positions in the text of `side` go to the other.
	fn link(&self, side: Side) -> &Link {
		self.of(side).link.get_or_init(|| {
			let (this, that, translation) = (self.parsed(side), self.parsed(side.other()), self.translation(side));
			let from = Pieces::of(&translation.text, &translation.segments, this);
			let to = Pieces::of(&that.source, &that.segments, that);
			Link {
				map: SourceMap::new(&this.segments, this.source.len(), &translation.segments, translation.text.len()),
				pairs: pair_up(&from, &to),
			}
		})
	}

	/// A text as it stands.
	pub fn text(&self, side: Side) -> &str {
		&self.parsed(side).source
	}

	/// The options that the texts are read and written with.
	pub fn options(&self) -> &Options {
		&self.options
	}

	/// Edits the text of `side`, and carries the edit to the other. On error nothing changes.
	pub fn apply(&mut self, side: Side, edit: &Edit) -> Result<Change, EditError> {
		let text = apply_edit(self.text(side), edit)?;
		Ok(self.set_text(side, &text))
	}

	/// Replaces the text of `side`, and carries the difference to the other.
	pub fn set_text(&mut self, side: Side, text: &str) -> Change {
		let edited = parse(text, self.parsed(side).notation, &self.options);
		let other = self.parsed(side.other());
		let after = edited.render(other.notation, &self.options);
		let (change, carried) = carry(self.translation(side), &after, other, &edited, &self.options);
		let (this, that) = match side {
			Side::First => (&mut self.first, &mut self.second),
			Side::Second => (&mut self.second, &mut self.first),
		};
		*this = Text { translation: OnceLock::from(after), ..Text::new(edited) };
		match carried {
			Some(carried) => *that = Text::new(carried),
			// It still says what it did, but goes with another text now.
			None => that.link = OnceLock::new(),
		}
		change
	}

	/// Where a cursor at `offset` in the text of `side` belongs in the other.
	///
	/// A cursor is between two things, and what is there in the other text can be several characters long. This takes the place next to the letter, sign, or digit that the cursor is next to, so that typing there does what typing here would.
	pub fn locate(&self, side: Side, offset: usize) -> Result<MappedOffset, OffsetOutOfRange> {
		let (this, that) = (self.parsed(side), self.parsed(side.other()));
		let is_leaf = |s: &Segment| matches!(s.part, Part::Atom | Part::Char(_));
		let left = this.segments.iter().rfind(|s| s.span.start < offset && offset <= s.span.end);
		let right = this.segments.iter().find(|s| s.span.start >= offset);
		let affinity = match (left, right) {
			(Some(Segment { part: Part::Open | Part::Before(_) | Part::Extra, .. }), Some(right)) if is_leaf(right) => {
				Affinity::After
			}
			_ => Affinity::Before,
		};
		let link = self.link(side);
		let there = link.map.to_target(offset, affinity)?;
		let mut mapped =
			map_offset(&self.translation(side).segments, &link.pairs, &that.segments, there.offset, affinity);
		if there.kind != MapKind::Exact {
			mapped.kind = there.kind;
		}
		// After `\frac`, go past the brace as well.
		if left.is_some_and(|s| s.part == Part::Open)
			&& let Some(next) = that.segments.iter().find(|s| s.span.start == mapped.offset)
			&& let Part::Before(Slot::Numerator | Slot::Upper | Slot::Index | Slot::Radicand | Slot::Base) = next.part
		{
			mapped.offset = next.span.end;
		}
		Ok(mapped)
	}

	/// What was found in reading the text of `side`, and then what could not be carried to the other. All of the positions are in the text of `side`.
	pub fn diagnostics(&self, side: Side) -> Vec<Diagnostic> {
		self.parsed(side).diagnostics.iter().chain(&self.translation(side).diagnostics).cloned().collect()
	}
}

/// What the text that was not edited has to say.
struct Goal {
	/// The new translation, read.
	read: Parsed,
	/// The same, written in its own notation and in that of the edited text.
	said: [String; 2],
	/// The edited text, as it was typed, read.
	typed: crate::Node,
	/// The same without what in it could not be read, if the translation leaves that out as well.
	readable: Option<crate::Node>,
	edited: Notation,
	/// How many faults the result may have.
	faults: usize,
}

impl Goal {
	/// `before` is the translation that `other` goes with, if it goes with one.
	fn new(
		before: Option<&Rendered>,
		translation: &Rendered,
		edited: &Parsed,
		other: &Parsed,
		options: &Options,
	) -> Goal {
		let read = parse(&translation.text, translation.notation, options);
		let said = [read.render(read.notation, options).text, read.render(edited.notation, options).text];
		let typed = edited.tree.clone();
		let readable = (has_unknown(&typed) && !has_unknown(&read.tree)).then(|| {
			let mut readable = typed.clone();
			leave_out_unknown(&mut readable);
			readable
		});
		// What is wrong with the other text and not with its translation is its author's, and stays: the edit can add faults to it.
		let own = before
			.map_or(0, |before| faults(other).saturating_sub(faults(&parse(&before.text, before.notation, options))));
		let faults = (faults(&read) + own).max(faults(other));
		Goal { read, said, typed, readable, edited: edited.notation, faults }
	}

	/// True if `text` says the same as the new translation.
	///
	/// It is enough if the two are the same in one of the notations. What one side has and the other cannot express, such as a typeface, is not in the translation, and is no reason to take it from the author. And it is enough if `text` translates, with nothing left out, to what reads as just what was typed: the new translation, read, can have lost what the typed text has, such as the difference between the word `C` and the letter.
	fn is_met_by(&self, text: &Parsed, options: &Options) -> bool {
		if text.source == self.read.source {
			return true;
		}
		if faults(text) > self.faults {
			return false;
		}
		let in_edited = text.render(self.edited, options);
		// Only a translation made without a complaint: one that leaves out what it cannot write can read as anything.
		let reads_as_typed = || {
			let clean =
				|d: &Diagnostic| d.class() == DiagnosticClass::Ambiguous || d.code == DiagnosticCode::ReadOtherwise;
			in_edited.diagnostics.iter().all(clean) && {
				let back = parse(&in_edited.text, self.edited, options).tree;
				back.same_structure(&self.typed)
					|| self.readable.as_ref().is_some_and(|typed| back.same_structure(typed))
			}
		};
		in_edited.text == self.said[1] || text.render(text.notation, options).text == self.said[0] || reads_as_typed()
	}
}

fn has_unknown(node: &crate::Node) -> bool {
	let mut found = false;
	node.walk(&mut |node| found |= matches!(node.kind, NodeKind::Unknown { .. }));
	found
}

/// Takes the unknown items out of the rows in `node`.
fn leave_out_unknown(node: &mut crate::Node) {
	let mut left = vec![node];
	while let Some(node) = left.pop() {
		if let NodeKind::Row(items) = &mut node.kind {
			items.retain(|item| !matches!(item.kind, NodeKind::Unknown { .. }));
		}
		left.extend(node.children_mut());
	}
}

/// How many things are wrong with a text or missing from it.
fn faults(parsed: &Parsed) -> usize {
	let counts = |c| matches!(c, DiagnosticClass::Incomplete | DiagnosticClass::Malformed);
	parsed.diagnostics.iter().filter(|d| counts(d.class())).count()
}

/// Makes the change from `before` to `after` in `other`. `None` if it stays as it is.
fn carry(
	before: &Rendered,
	after: &Rendered,
	other: &Parsed,
	edited: &Parsed,
	options: &Options,
) -> (Change, Option<Parsed>) {
	if before.text == after.text {
		return (Change::None, None);
	}
	// The author of this text has no spelling of their own to keep. An empty text is not always the translation of an empty one: MathML writes its root element even then.
	if other.source == before.text || other.source.trim().is_empty() {
		return (Change::Merged, Some(parse(&after.text, other.notation, options)));
	}
	let goal = Goal::new(Some(before), after, edited, other, options);
	if goal.is_met_by(other, options) {
		return (Change::None, None);
	}
	// Of the merges that say what the new translation does, the one that changes the least of what the author wrote. Two can both say it when one has something more that reads as nothing, as `10^{{}}` and `\left\left(` do.
	// What is not a space counts first: a space is the author's to keep where it can be, but a brace that reads as nothing is worse. Between two that change as much, the likelier.
	let bare = |s: &str| s.replace(char::is_whitespace, "");
	let author = bare(&other.source);
	let mut best: Option<((usize, usize), Parsed)> = None;
	for (tried, text) in merges(before, after, other, options).into_iter().enumerate() {
		if best.is_some() && tried >= LOOK_FURTHER {
			break;
		}
		let read = |text: &str| parse(text, other.notation, options);
		let mut found = (read(&text), text);
		if !goal.is_met_by(&found.0, options) {
			let Some(text) = with_indicators(&found.0) else { continue };
			found = (read(&text), text);
			if !goal.is_met_by(&found.0, options) {
				continue;
			}
		}
		let (merged, text) = found;
		let changed = (changed(&author, &bare(&text)), changed(&other.source, &text));
		if best.as_ref().is_none_or(|(least, _)| changed < *least) {
			best = Some((changed, merged));
		}
	}
	match best {
		Some((_, merged)) => (Change::Merged, Some(merged)),
		None => (Change::Rewritten, Some(goal.read)),
	}
}

/// `parsed`, with an indicator put in wherever one was missed. What an edit takes away can leave its author's spaces around a letter that needs one there: `2x + 5` in UEB without its `2` has an `x` that stands alone, and is a word. `None` if none is missing.
fn with_indicators(parsed: &Parsed) -> Option<String> {
	let indicator = match parsed.notation {
		// The grade 1 indicator, before a letter.
		Notation::Ueb => Cell::from_dots("56"),
		// The numeric indicator, before a numeral.
		Notation::Nemeth => Cell::from_dots("3456"),
		_ => return None,
	};
	let indicator = BrailleEncoding::detect(&parsed.source).encode(indicator);
	let mut places: Vec<usize> = parsed
		.diagnostics
		.iter()
		.filter(|d| d.code == DiagnosticCode::MissingIndicator)
		.filter_map(|d| Some(d.span?.start))
		.collect();
	places.sort_unstable();
	places.dedup();
	let mut text = parsed.source.clone();
	for &at in places.iter().rev() {
		text.insert(at, indicator);
	}
	(!places.is_empty()).then_some(text)
}

/// How many merges [`carry`] tries in all, once one of them will do, for one that changes less.
const LOOK_FURTHER: usize = 24;

/// How much of `a` has to change to make it `b`: the characters taken out and put in, between what they begin and end with alike. A character is never counted as changed into another, so a merge that keeps one of the author's, such as a space at the end, always counts less than one that takes it out and puts something else in its place. Where that is long, every character between is counted.
fn changed(a: &str, b: &str) -> usize {
	let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
	let prefix = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
	let suffix =
		a.iter().rev().zip(b.iter().rev()).take(a.len().min(b.len()) - prefix).take_while(|(x, y)| x == y).count();
	let (x, y) = (&a[prefix..a.len() - suffix], &b[prefix..b.len() - suffix]);
	if x.len().saturating_mul(y.len()) > MAX_COMPARISONS {
		return x.len() + y.len();
	}
	let mut row: Vec<usize> = (0..=y.len()).collect();
	for (i, p) in x.iter().enumerate() {
		let mut diagonal = row[0];
		row[0] = i + 1;
		for (j, q) in y.iter().enumerate() {
			let kept = if p == q { diagonal } else { usize::MAX };
			let next = kept.min(row[j] + 1).min(row[j + 1] + 1);
			diagonal = row[j + 1];
			row[j + 1] = next;
		}
	}
	row[y.len()]
}

/// What a piece of text writes, in terms that two trees have in common.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Key {
	/// A sign, a letter, or a character of a number or of text.
	Leaf(&'static str, String),
	/// What opens, closes, or divides a node.
	Mark(&'static str, Part),
	/// Text that no node accounts for, such as a space.
	Extra(String),
}

/// The pieces of a text.
struct Pieces<'a> {
	texts: Vec<&'a str>,
	keys: Vec<Key>,
}

impl<'a> Pieces<'a> {
	/// `segments` are those of `text`, and `parsed` has the tree that they refer to.
	fn of(text: &'a str, segments: &[Segment], parsed: &Parsed) -> Pieces<'a> {
		let mut nodes: std::collections::HashMap<NodeId, &NodeKind> = std::collections::HashMap::new();
		parsed.tree.walk(&mut |node| {
			nodes.insert(node.id, &node.kind);
		});
		let mut pieces = Pieces { texts: Vec::new(), keys: Vec::new() };
		for segment in segments {
			let written = segment.span.slice(text).unwrap_or_default();
			pieces.texts.push(written);
			pieces.keys.push(match nodes.get(&segment.node) {
				Some(kind) if segment.part != Part::Extra => key(kind, segment.part),
				_ => Key::Extra(written.to_string()),
			});
		}
		pieces
	}

	fn len(&self) -> usize {
		self.keys.len()
	}
}

fn key(kind: &NodeKind, part: Part) -> Key {
	let (name, text) = match kind {
		NodeKind::Row(_) => ("row", None),
		NodeKind::Number(text) => ("number", Some(text)),
		NodeKind::Identifier(text) => ("identifier", Some(text)),
		NodeKind::Text(text) => ("text", Some(text)),
		NodeKind::Operator(text) => ("operator", Some(text)),
		NodeKind::Group { open, close, .. } => ("group", if part == Part::Open { Some(open) } else { close.as_ref() }),
		NodeKind::Fraction { .. } => ("fraction", None),
		NodeKind::Stack { .. } => ("stack", None),
		NodeKind::Table { .. } => ("table", None),
		NodeKind::Radical { .. } => ("radical", None),
		NodeKind::Scripts { .. } => ("scripts", None),
		NodeKind::Modified { .. } => ("modified", None),
		NodeKind::Unknown { text, .. } => ("unknown", Some(text)),
	};
	match (part, text) {
		(Part::Char(n), Some(text)) => Key::Leaf(name, text.chars().nth(n as usize).into_iter().collect()),
		(_, Some(text)) => Key::Leaf(name, text.clone()),
		(_, None) => Key::Mark(name, part),
	}
}

/// The most comparisons made to match two texts. Beyond it, only what they begin and end with is matched.
const MAX_COMPARISONS: usize = 1 << 20;

/// Matches the items of two lists, in order, as many as can be. For each of the `a` items of the first, the one of the `b` items of the second that it goes with.
fn matching(a: usize, b: usize, same: impl Fn(usize, usize) -> bool) -> Vec<Option<usize>> {
	let mut found = vec![None; a];
	let start = (0..a.min(b)).take_while(|&i| same(i, i)).count();
	let end = (0..a.min(b) - start).take_while(|&i| same(a - 1 - i, b - 1 - i)).count();
	for (i, slot) in found.iter_mut().enumerate() {
		if i < start {
			*slot = Some(i);
		} else if i >= a - end {
			*slot = Some(i + b - a);
		}
	}
	let (rows, columns) = (a - start - end, b - start - end);
	if rows == 0 || columns == 0 || rows.saturating_mul(columns) > MAX_COMPARISONS {
		return found;
	}
	// The longest common subsequence of what is left: `best` has its length from each pair of positions on.
	let at = |i: usize, j: usize| i * (columns + 1) + j;
	let mut best = vec![0u32; (rows + 1) * (columns + 1)];
	for i in (0..rows).rev() {
		for j in (0..columns).rev() {
			best[at(i, j)] = if same(start + i, start + j) {
				best[at(i + 1, j + 1)] + 1
			} else {
				best[at(i + 1, j)].max(best[at(i, j + 1)])
			};
		}
	}
	let (mut i, mut j) = (0, 0);
	while i < rows && j < columns {
		if same(start + i, start + j) {
			found[start + i] = Some(start + j);
			i += 1;
			j += 1;
		} else if best[at(i + 1, j)] >= best[at(i, j + 1)] {
			i += 1;
		} else {
			j += 1;
		}
	}
	found
}

/// Matches the pieces of a translation with those of a text that says the same.
fn pair_up(from: &Pieces, to: &Pieces) -> Vec<Option<usize>> {
	let mut pairs = matching(from.len(), to.len(), |i, j| from.keys[i] == to.keys[j]);
	// Two signs can be one sign in the other notation, so that what comes back is not what its author wrote: `\varepsilon` is `\epsilon` then. If as many leaves are left over on each side between two matches, they go together.
	let is_leaf = |key: &Key| matches!(key, Key::Leaf(..));
	let (mut i, mut j) = (0, 0);
	while i <= from.len() {
		let next = (i..from.len()).find(|&k| pairs[k].is_some()).unwrap_or(from.len());
		let next_to = pairs.get(next).copied().flatten().unwrap_or(to.len());
		let left: Vec<usize> = (i..next).filter(|&k| is_leaf(&from.keys[k])).collect();
		let right: Vec<usize> = (j..next_to).filter(|&k| is_leaf(&to.keys[k])).collect();
		if left.len() == right.len() {
			for (l, r) in left.into_iter().zip(right) {
				pairs[l] = Some(r);
			}
		}
		i = next + 1;
		j = next_to + 1;
	}
	pairs
}

/// A stretch of the merged text.
enum Stretch {
	Settled(String),
	/// Changed by the edit where the author has something of their own. The ways to write it, the likeliest first.
	Open(Vec<String>),
}

/// The most ways of merging that are tried.
const MAX_MERGES: usize = 200;

/// The ways to make the change from `before` to `after` in `other`, the likeliest first.
fn merges(before: &Rendered, after: &Rendered, other: &Parsed, options: &Options) -> Vec<String> {
	// The trees of the translations are not at hand here, but reading them gives trees like them, and is what `other` is compared by anyway.
	let (old, new) = (parse(&before.text, before.notation, options), parse(&after.text, after.notation, options));
	let base = Pieces::of(&old.source, &old.segments, &old);
	let theirs = Pieces::of(&new.source, &new.segments, &new);
	let mine = Pieces::of(&other.source, &other.segments, other);
	let to_mine = pair_up(&base, &mine);
	let to_theirs =
		matching(base.len(), theirs.len(), |i, j| base.keys[i] == theirs.keys[j] && base.texts[i] == theirs.texts[j]);

	let mut stretches = Vec::new();
	let (mut b, mut m, mut t) = (0, 0, 0);
	for i in 0..=base.len() {
		// Between two pieces that are in all three texts, or from one to an end.
		let (to_m, to_t) = if i == base.len() {
			(mine.len(), theirs.len())
		} else if let (Some(to_m), Some(to_t)) = (to_mine[i], to_theirs[i]) {
			(to_m, to_t)
		} else {
			continue;
		};
		let edited = base.texts[b..i] != theirs.texts[t..to_t];
		let replacement = theirs.texts[t..to_t].concat();
		let own = mine.texts[m..to_m].concat();
		stretches.push(if !edited {
			// The author did without something here, such as braces around a single sign. After an edit nearby it can be needed.
			match to_mine[b..i].iter().any(Option::is_none) && own != replacement {
				true => Stretch::Open(vec![own, replacement]),
				false => Stretch::Settled(own),
			}
		} else if base.texts[b..i] == mine.texts[m..to_m] || theirs.texts[t..to_t] == mine.texts[m..to_m] {
			Stretch::Settled(replacement)
		} else {
			// Those of the author's pieces that the edit takes away.
			let gone: Vec<usize> = to_mine[b..i].iter().flatten().copied().collect();
			// What both translations have and the author does without, such as the braces of `^{\\circ}`, is not part of the edit.
			let spared = |j: &usize| (b..i).any(|k| to_theirs[k] == Some(*j) && to_mine[k].is_none());
			let new: String = (t..to_t).filter(|j| !spared(j)).map(|j| theirs.texts[j]).collect();
			let mut all = ways(&mine, m..to_m, &gone, &new);
			if new != replacement {
				all.extend(ways(&mine, m..to_m, &gone, &replacement));
			}
			if new.starts_with(char::is_alphabetic) {
				// A command ends where a space does, if a letter comes next.
				all.extend(ways(&mine, m..to_m, &gone, &format!(" {new}")));
			}
			Stretch::Open(all)
		});
		if i < base.len() {
			let (own, translated) = (mine.texts[to_m].to_string(), theirs.texts[to_t].to_string());
			// The author can have another sign for the same braille, which it is not once something is next to it: `\sum` and `\Sigma` are alike in both codes, and with a subscript they are not.
			let edited_after = to_theirs.get(i + 1).copied().flatten().unwrap_or(theirs.len()) != to_t + 1;
			let other_sign = base.keys[i] != mine.keys[to_m] && own != translated;
			stretches.push(if other_sign && (edited || edited_after) {
				Stretch::Open(vec![own, translated])
			} else {
				Stretch::Settled(own)
			});
			(b, m, t) = (i + 1, to_m + 1, to_t + 1);
		}
	}
	combine(&stretches)
}

/// True if `text` ends in a command of letters, as `\times` does, which a letter after it would run on.
fn ends_in_command(text: &str) -> bool {
	let word = text.trim_end_matches(|c: char| c.is_ascii_alphabetic());
	word.len() < text.len() && word.ends_with('\\') && !word.ends_with("\\\\")
}

/// The ways to put `replacement` where the author has `range`, of which the pieces in `gone` go.
fn ways(mine: &Pieces, range: std::ops::Range<usize>, gone: &[usize], replacement: &str) -> Vec<String> {
	let (before, after) = match (gone.iter().min(), gone.iter().max()) {
		(Some(&first), Some(&last)) => (range.start..first, last + 1..range.end),
		_ => {
			// A `}` here closes something before the edit, and a space at the end of the text waits for what is written now.
			let closes = |i: &usize| mine.texts[*i].starts_with('}');
			let split = match range.end == mine.len() {
				true => range.end,
				// A space straight after a command belongs to it, as the space that ends `\times ` does. Any other is the author's before what comes next.
				false => range.clone().filter(closes).max().map_or_else(
					|| match range.start.checked_sub(1).is_some_and(|i| ends_in_command(mine.texts[i])) {
						true => {
							range.start
								+ mine.texts[range.clone()]
									.iter()
									.take_while(|t| !t.is_empty() && t.trim().is_empty())
									.count()
						}
						false => range.start,
					},
					|i| i + 1,
				),
			};
			(range.start..split, split..range.end)
		}
	};
	let own = range.clone().any(|i| !gone.contains(&i) && !matches!(mine.keys[i], Key::Extra(_)));
	let (before, after) = (mine.texts[before].concat(), mine.texts[after].concat());
	let (b, a, r) = (before.as_str(), after.as_str(), replacement);
	let mut ways = vec![
		join(&[b, r, a]),
		join(&[b, a, r]),
		join(&[r, b, a]),
		join(&[b, r]),
		join(&[r, a]),
		replacement.to_string(),
	];
	if replacement.is_empty() && !own {
		// Only spaces and braces were around what has gone, and one side of them is enough.
		ways.rotate_right(3);
	}
	let mut seen = std::collections::HashSet::new();
	ways.retain(|way| seen.insert(way.clone()));
	ways
}

/// `parts` one after another, with one space where one ends in a space and the next begins with one: the author's space after a command and the one a translation writes there are one space.
fn join(parts: &[&str]) -> String {
	let mut text = String::new();
	for part in parts {
		let part = if text.ends_with(char::is_whitespace) { part.trim_start() } else { part };
		text.push_str(part);
	}
	text
}

/// The whole texts that the stretches can give, the likeliest first.
fn combine(stretches: &[Stretch]) -> Vec<String> {
	let size = |s: &Stretch| match s {
		Stretch::Open(ways) => Some(ways.len()),
		Stretch::Settled(_) => None,
	};
	let sizes: Vec<usize> = stretches.iter().filter_map(size).collect();
	// The most that the stretches from each one on can make up.
	let mut most = vec![0; sizes.len() + 1];
	for i in (0..sizes.len()).rev() {
		most[i] = most[i + 1] + sizes[i].saturating_sub(1);
	}
	let mut choices = Vec::new();
	for total in 0..=most[0] {
		choose(&sizes, &most, total, &mut choices);
		if choices.len() >= MAX_MERGES {
			break;
		}
	}
	let write = |choice: Vec<usize>| {
		let mut choice = choice.into_iter();
		let parts: Vec<&str> = stretches
			.iter()
			.map(|stretch| match stretch {
				Stretch::Settled(written) => written.as_str(),
				Stretch::Open(ways) => choice.next().map_or("", |at| &ways[at]),
			})
			.collect();
		// What was between two spaces of the author's can be gone, and then one is enough.
		join(&parts)
	};
	choices.into_iter().map(write).collect()
}

/// Adds to `found` the ways to take one of each of `sizes` so that the positions of what is taken add up to `total`, in order, up to [`MAX_MERGES`] of them. `most[i]` is the most that the sizes from the `i`th on can make up.
///
/// It is a loop and not a recursion, since there can be thousands of sizes: one for each place in a long text where its author left out what a translation writes.
fn choose(sizes: &[usize], most: &[usize], total: usize, found: &mut Vec<Vec<usize>>) {
	let Some(last) = sizes.len().checked_sub(1) else {
		if total == 0 && found.len() < MAX_MERGES {
			found.push(Vec::new());
		}
		return;
	};
	// `taken[d]` is the position taken from the `d`th size, and `left[d]` what that one and those after it have to make up. No position is lower than what the rest could make up for.
	let mut taken = vec![total.saturating_sub(most[1])];
	let mut left = vec![total];
	while let Some(&at) = taken.last() {
		if found.len() >= MAX_MERGES {
			return;
		}
		let d = taken.len() - 1;
		if at >= sizes[d].min(left[d] + 1) {
			taken.pop();
			left.pop();
			if let Some(previous) = taken.last_mut() {
				*previous += 1;
			}
		} else if d == last {
			if left[d] == at {
				found.push(taken.clone());
			}
			taken[d] += 1;
		} else {
			let rest = left[d] - at;
			left.push(rest);
			taken.push(rest.saturating_sub(most[d + 2]));
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	/// What is kept from one question to the next is what would be worked out anew, after every kind of edit, on either side.
	#[test]
	#[cfg(all(feature = "latex", feature = "nemeth"))]
	fn what_is_kept_is_still_true() {
		fn check(linked: &Linked, after: &str) {
			let fresh = Linked {
				options: linked.options.clone(),
				first: Text::new(linked.first.parsed.clone()),
				second: Text::new(linked.second.parsed.clone()),
			};
			// Asked twice, so that the second answer is from what was kept.
			for _ in 0..2 {
				for side in [Side::First, Side::Second] {
					for offset in 0..=linked.text(side).len() + 1 {
						assert_eq!(
							linked.locate(side, offset),
							fresh.locate(side, offset),
							"{after}: {side:?} {offset}"
						);
					}
					assert_eq!(linked.diagnostics(side), fresh.diagnostics(side), "{after}: {side:?}");
					let other = linked.parsed(side.other()).notation;
					let anew = linked.parsed(side).render(other, &linked.options);
					assert_eq!(linked.translation(side).text, anew.text, "{after}: {side:?}");
				}
			}
		}
		let mut linked = Linked::new(Notation::Nemeth, Notation::Latex, Options::default());
		check(&linked, "nothing");
		let edits: [(Side, &str, Change); 8] = [
			(Side::Second, r"\dfrac{1}{2} + x", Change::Merged),
			// Only the spacing, which the braille does not have.
			(Side::Second, r"\dfrac{1}{2}  +  x", Change::None),
			(Side::First, "⠹⠂⠌⠆⠼⠬⠽", Change::Merged),
			// A superscript that is open here is open there.
			(Side::First, "⠹⠂⠌⠆⠼⠬⠽⠘", Change::Merged),
			(Side::First, "⠹⠂⠌⠆⠼⠬⠽⠘⠆", Change::Merged),
			(Side::Second, r"\dfrac{1}{2}+\cancel{y", Change::Merged),
			(Side::Second, "", Change::Merged),
			(Side::First, "⠜⠭", Change::Merged),
		];
		for (side, text, change) in edits {
			let found = linked.set_text(side, text);
			assert_eq!((found == Change::None), (change == Change::None), "{text}: {found:?}");
			check(&linked, text);
		}
		linked.restore("⠭⠬⠂", "x + 1");
		check(&linked, "restore");
		linked.restore("⠭⠬⠂", "y");
		check(&linked, "restore and rewrite");
	}

	/// A cursor that moves does not have the text translated again.
	#[test]
	#[cfg(all(feature = "latex", feature = "nemeth"))]
	fn a_text_is_translated_once() {
		let mut linked = Linked::new(Notation::Nemeth, Notation::Latex, Options::default());
		linked.set_text(Side::Second, "x+1");
		let (first, second): (*const _, *const _) = (linked.translation(Side::First), linked.link(Side::First));
		for offset in 0..3 {
			linked.locate(Side::First, offset * 3).expect("an offset in the text");
			linked.diagnostics(Side::First);
		}
		assert!(std::ptr::eq(first, linked.translation(Side::First)) && std::ptr::eq(second, linked.link(Side::First)));
		// It can still be shared between threads.
		fn shared<T: Send + Sync>(_: &T) {}
		shared(&linked);
	}

	/// Every way, in order, by counting through all of them.
	fn every_way(sizes: &[usize], total: usize) -> Vec<Vec<usize>> {
		let mut all = vec![Vec::new()];
		for &size in sizes {
			all = all
				.into_iter()
				.flat_map(|taken: Vec<usize>| (0..size).map(move |at| [taken.clone(), vec![at]].concat()))
				.collect();
		}
		all.retain(|taken| taken.iter().sum::<usize>() == total);
		all
	}

	#[test]
	fn the_ways_to_choose_are_all_there_in_order() {
		for sizes in [vec![], vec![1], vec![3], vec![2, 2], vec![1, 3, 2], vec![4, 1, 1, 3], vec![2, 2, 2, 2, 2]] {
			let mut most = vec![0; sizes.len() + 1];
			for i in (0..sizes.len()).rev() {
				most[i] = most[i + 1] + sizes[i] - 1;
			}
			for total in 0..=most[0] + 1 {
				let mut found = Vec::new();
				choose(&sizes, &most, total, &mut found);
				assert_eq!(found, every_way(&sizes, total), "{sizes:?} adding up to {total}");
			}
		}
	}
}
