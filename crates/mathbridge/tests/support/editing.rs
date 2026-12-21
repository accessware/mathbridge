//! Checks for two texts of one expression that are edited in turn, shared by the property tests and the fuzz targets.

use mathbridge::{
	Change, Diagnostic, DiagnosticClass, DiagnosticCode, Edit, Linked, Notation, Options, Parsed, Side,
	map::check_coverage, parse,
};

/// One edit to one of the two texts.
#[derive(Clone, Debug)]
pub struct TypedEdit {
	/// True for the braille, false for the print.
	pub braille: bool,
	/// Where, as a share of the text's length in characters, from 0 to 1.
	pub at: f64,
	/// How many characters go from there.
	pub delete: usize,
	/// What comes in their place.
	pub insert: String,
}

/// `edit` as one to `text`, with its place in bytes.
pub fn edit_in(text: &str, edit: &TypedEdit) -> Edit {
	let places: Vec<usize> = text.char_indices().map(|(at, _)| at).chain([text.len()]).collect();
	let last = places.len() - 1;
	// Truncation is the point: a share of the length, as a position.
	#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss)]
	let start = ((last as f64) * edit.at.clamp(0.0, 1.0)).floor() as usize;
	let start = start.min(last);
	let end = (start + edit.delete).min(last);
	Edit::replace(places[start]..places[end], edit.insert.as_str())
}

/// `text` with `edit` made to it.
pub fn edited_text(text: &str, edit: &TypedEdit) -> String {
	let Edit { range, replacement, .. } = edit_in(text, edit);
	format!("{}{replacement}{}", &text[..range.start], &text[range.end..])
}

/// True if `text` says what a new translation of `edited` says, in one of the two notations, or translates without a complaint to what reads as `edited` itself, as [`Linked`] promises. What in `edited` could not be read can be missing if the new translation leaves it out as well. This is the promise, and so the rule `Linked` keeps to; `tests/homework.rs` checks merges by another.
pub fn says_the_same(text: &Parsed, edited: &Parsed, options: &Options) -> bool {
	let fresh = parse(edited.render(text.notation, options).text(), text.notation, options);
	let in_edited = text.render(edited.notation, options);
	let (written, whole) = (fresh.tree().to_string(), edited.tree().to_string());
	let readable = if written.contains("(unknown ") { whole.clone() } else { without_unknown(&whole) };
	let clean = |d: &Diagnostic| d.class() == DiagnosticClass::Ambiguous || d.code == DiagnosticCode::ReadOtherwise;
	text.source() == fresh.source()
		|| text.render(text.notation, options).text() == fresh.render(text.notation, options).text()
		|| in_edited.text() == fresh.render(edited.notation, options).text()
		|| in_edited.diagnostics.iter().all(clean) && {
			let back = parse(in_edited.text(), edited.notation, options).tree().to_string();
			back == whole || back == readable
		}
}

/// A tree, as it is displayed, without the unknown items in its rows. One that has a script or something over it stays.
fn without_unknown(tree: &str) -> String {
	let mut out = String::new();
	let mut rest = tree;
	while let Some(at) = rest.find(" (unknown ") {
		out.push_str(&rest[..at]);
		let is_base = out.ends_with("(scripts") || out.ends_with("(modified");
		// What it is of is quoted, and a quotation mark in that has a backslash before it.
		let item = &rest[at..];
		let quoted = item.find('"').expect("a quoted text") + 1;
		let mut escaped = false;
		let end = item[quoted..].find(|c| {
			let ends = c == '"' && !escaped;
			escaped = c == '\\' && !escaped;
			ends
		});
		let end = quoted + end.expect("the end of a quoted text") + 2;
		if is_base {
			out.push_str(&item[..end]);
		}
		rest = &item[end..];
	}
	out + rest
}

/// Starts a [`Linked`] with `print`, makes `edits` to it in turn, and checks after each that both texts are whole, that the text that was not edited was left alone if the edit made no difference to it and says what the edited one says if it did, and that a cursor anywhere is carried to a place in the other text. Panics if not.
pub fn check_edits(braille: Notation, print: Notation, start: &str, edits: &[TypedEdit], options: &Options) {
	let mut linked = Linked::new(braille, print, options.clone());
	linked.set_text(Side::Second, start);
	for edit in edits {
		let side = if edit.braille { Side::First } else { Side::Second };
		let notation = linked.parsed(side).notation;
		let text = edited_text(linked.text(side), edit);
		let other_before = linked.text(side.other()).to_string();
		let edit = edit_in(linked.text(side), edit);
		let change = linked.apply(side, &edit).unwrap_or_else(|fault| panic!("{text:?}: {fault}"));
		let (this, that) = (linked.parsed(side), linked.parsed(side.other()));
		assert_eq!(this.source(), text);
		for parsed in [this, that] {
			if let Err(fault) = check_coverage(parsed.segments(), parsed.source().len()) {
				panic!("{:?} {:?}: {fault}", parsed.notation, parsed.source());
			}
		}
		for from in [side, side.other()] {
			let source = linked.text(from);
			let target = linked.text(from.other());
			// Every position would take minutes; sixteen spread over the text find the same faults.
			let len = source.len();
			let step = (len / 16).max(1);
			for offset in (0..=len).step_by(step).chain([len]).filter(|&o| source.is_char_boundary(o)) {
				let to = match linked.locate(from, offset) {
					Ok(mapped) => mapped.offset,
					Err(fault) => panic!("{source:?} at {offset}: {fault:?}"),
				};
				assert!(
					to <= target.len() && target.is_char_boundary(to),
					"{source:?} at {offset} went to {to} in {target:?}"
				);
			}
		}
		// Two texts can be put back at any time. The first is kept, and so is the second unless it says something else.
		let mut restored = Linked::new(braille, print, options.clone());
		let kept = restored.restore(linked.text(Side::First), linked.text(Side::Second));
		assert_eq!(restored.text(Side::First), linked.text(Side::First));
		if kept == Change::None {
			assert_eq!(restored.text(Side::Second), linked.text(Side::Second));
		}
		let (first, second) = (restored.text(Side::First).to_string(), restored.text(Side::Second).to_string());
		assert_eq!(restored.restore(&first, &second), Change::None, "{first:?} and {second:?} were not kept");
		// What is promised is that the text that was changed says what the edited one does. Where the edit makes no difference to the translation, nothing is changed, and the two may still differ in what one of them cannot say.
		if change == Change::None {
			assert_eq!(that.source(), other_before, "{notation:?} {text:?}: nothing was to change");
			continue;
		}
		assert!(
			says_the_same(that, this, linked.options()),
			"{notation:?} {text:?} gave {:?} {:?} ({change:?}), which says something else",
			that.notation,
			that.source()
		);
	}
}
