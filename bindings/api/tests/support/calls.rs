//! What must hold for every call that a binding can make, whatever it is given. Included with `#[path]` by the tests here and by the fuzz targets in `fuzz/`.

use mathbridge_api::{Change, Editor, Error, Notation, OffsetUnit, Settings, Side, translate};

/// One set of arguments. The offsets are counted in `unit`, and can be anywhere.
#[derive(Clone, Debug)]
pub struct Call<'a> {
	pub from: Notation,
	pub to: Notation,
	pub text: &'a str,
	pub settings: Settings,
	pub unit: OffsetUnit,
	pub offset: usize,
	pub start: usize,
	pub end: usize,
	pub insert: &'a str,
}

/// Where `offset` is in `text` in bytes, if it is a place in it: counted one character at a time, and not as the library does.
fn place(text: &str, offset: usize, unit: OffsetUnit) -> Option<usize> {
	let size = |c: char| match unit {
		OffsetUnit::Utf8 => c.len_utf8(),
		OffsetUnit::Utf16 => c.len_utf16(),
		OffsetUnit::Scalar => 1,
	};
	let mut count = 0;
	for (at, c) in text.char_indices() {
		if count >= offset {
			return (count == offset).then_some(at);
		}
		count += size(c);
	}
	(count == offset).then_some(text.len())
}

/// Checks that `answer`, for an offset in `text`, is a place in `other`, or an error exactly if the offset is no place in `text`.
fn check_mapped(call: &Call, answer: Result<usize, Error>, text: &str, other: &str) {
	match (answer, place(text, call.offset, call.unit)) {
		(Ok(there), Some(_)) => {
			assert!(place(other, there, call.unit).is_some(), "{there} is no place in {other:?}: {call:?}");
		}
		(Err(Error::BadOffset { offset, .. }), None) => assert_eq!(offset, call.offset),
		(answer, _) => panic!("{answer:?} for {call:?}"),
	}
}

/// Makes every call with these arguments, and panics if an answer is wrong.
pub fn check_calls(call: &Call) {
	let Call { from, to, text, unit, .. } = *call;
	let translated = translate(text, from, to, &call.settings, unit);
	assert_eq!(translated.source(), text);
	assert_eq!(translated.is_clean(), translated.problems().is_empty());
	for after in [false, true] {
		check_mapped(call, translated.to_target(call.offset, after), text, translated.text());
		check_mapped(call, translated.to_source(call.offset, after), translated.text(), text);
	}

	for (answer, text, other) in [
		(translated.target_ranges(call.start, call.end), text, translated.text()),
		(translated.source_ranges(call.start, call.end), translated.text(), text),
	] {
		let taken = call.start <= call.end && [call.start, call.end].iter().all(|at| place(text, *at, unit).is_some());
		assert_eq!(answer.is_ok(), taken, "{answer:?} for {call:?}");
		let mut last = None;
		for range in answer.into_iter().flatten() {
			assert!(range.start < range.end && last < Some(range.start), "{range:?} after {last:?}: {call:?}");
			assert!([range.start, range.end].iter().all(|at| place(other, *at, unit).is_some()), "{range:?}: {call:?}");
			last = Some(range.end);
		}
	}

	let mut editor = Editor::new(from, to, &call.settings, unit);
	editor.set_text(Side::First, text);
	let before = (editor.text(Side::First).to_string(), editor.text(Side::Second).to_string());
	assert_eq!(before.0, text);
	let answer = editor.replace(Side::First, call.start, call.end, call.insert);
	match (place(text, call.start, unit), place(text, call.end, unit)) {
		(Some(start), Some(end)) if start <= end => {
			assert!(answer.is_ok(), "{answer:?} for {call:?}");
			assert_eq!(editor.text(Side::First), format!("{}{}{}", &text[..start], call.insert, &text[end..]));
		}
		_ => {
			assert!(answer.is_err(), "{answer:?} for {call:?}");
			assert_eq!((editor.text(Side::First), editor.text(Side::Second)), (before.0.as_str(), before.1.as_str()));
		}
	}
	for (side, other) in [(Side::First, Side::Second), (Side::Second, Side::First)] {
		check_mapped(call, editor.locate(side, call.offset), editor.text(side), editor.text(other));
		for problem in editor.problems(side) {
			for at in [problem.start, problem.end].into_iter().flatten() {
				assert!(place(editor.text(side), at, unit).is_some(), "{problem:?} for {call:?}");
			}
		}
	}
	let kept = (editor.text(Side::First).to_string(), editor.text(Side::Second).to_string());
	if editor.restore(&kept.0, &kept.1) == Change::None {
		assert_eq!((editor.text(Side::First), editor.text(Side::Second)), (kept.0.as_str(), kept.1.as_str()));
	}
	for (side, other) in [(Side::First, Side::Second), (Side::Second, Side::First)] {
		let kept = editor.text(other).to_string();
		for notation in Notation::ALL {
			let changes = editor.notation(side) != notation;
			editor.set_notation(side, notation);
			assert_eq!((editor.notation(side), editor.text(other)), (notation, kept.as_str()), "{call:?}");
			// Where the other has nothing in it, there is nothing to write, not even an empty `<math>`.
			assert!(!changes || editor.follows(side) || editor.text(side).is_empty(), "{call:?}");
		}
	}
}
