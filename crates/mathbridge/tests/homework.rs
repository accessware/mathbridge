//! Homework of every kind (`tests/support/homework.rs`), through every notation and back.

#[path = "support/homework.rs"]
mod homework;

use homework::{Failure, HOMEWORK, KNOWN};
use mathbridge::{Notation, Options, parse, translate};

const NOTATIONS: [Notation; 7] = [
	Notation::Nemeth,
	Notation::Ueb,
	Notation::Latex,
	Notation::MathMl,
	Notation::Omml,
	Notation::AsciiMath,
	Notation::UnicodeMath,
];

/// Each is read without a problem, written in every notation without a problem, and read back from each as the same tree. What is known to fail is listed by expression, notation, and the way it fails, so that a new failure of a listed expression is still caught.
#[test]
fn homework_goes_through_every_notation_and_back() {
	let options = Options::default();
	let mut unexpected = Vec::new();
	let mut met = vec![false; KNOWN.len()];
	for &(subject, latex) in HOMEWORK {
		for failure in check(latex, &options) {
			let known = KNOWN.iter().position(|known| {
				known.latex == latex && known.notation == failure.notation && known.failure == failure.kind
			});
			match known {
				Some(at) => met[at] = true,
				None => unexpected.push(format!("{subject}: {}", failure.message)),
			}
		}
	}
	for (known, met) in KNOWN.iter().zip(met) {
		if !met {
			let in_notation = known.notation.map_or(String::new(), |n| format!(" in {n:?}"));
			unexpected.push(format!(
				"{}{in_notation} is listed as known to fail as {:?}, but does not",
				known.latex, known.failure
			));
		}
	}
	assert!(unexpected.is_empty(), "{} failures:\n{}", unexpected.len(), unexpected.join("\n"));
}

/// One way an expression failed.
struct Found {
	/// The notation it failed in, or `None` if it was not read as LaTeX.
	notation: Option<Notation>,
	kind: Failure,
	message: String,
}

fn check(latex: &str, options: &Options) -> Vec<Found> {
	let mut found = Vec::new();
	let print = parse(latex, Notation::Latex, options);
	if !print.diagnostics.is_empty() {
		let message = format!("{latex} was read with {:?}", messages(&print.diagnostics));
		found.push(Found { notation: None, kind: Failure::Read, message });
		return found;
	}
	for notation in NOTATIONS {
		let t = translate(latex, Notation::Latex, notation, options);
		let mut fail = |kind, message| found.push(Found { notation: Some(notation), kind, message });
		if !t.rendered().diagnostics.is_empty() {
			let written = messages(&t.rendered().diagnostics);
			fail(Failure::Written, format!("{latex} in {notation:?} is {:?}, with {written:?}", t.text()));
		}
		let back = parse(t.text(), notation, options);
		if !back.tree().same_structure(print.tree()) {
			let message = format!(
				"{latex} in {notation:?} is {:?}, which is read as {}, not {}",
				t.text(),
				back.tree(),
				print.tree()
			);
			fail(Failure::ReadOtherwise, message);
		} else if !back.diagnostics.is_empty() {
			let read = messages(&back.diagnostics);
			fail(
				Failure::ReadWithNotes,
				format!("{latex} in {notation:?} is {:?}, which is read with {read:?}", t.text()),
			);
		}
	}
	found
}

fn messages(diagnostics: &[mathbridge::Diagnostic]) -> Vec<String> {
	diagnostics.iter().map(ToString::to_string).collect()
}

/// How many characters have to be taken out of `a` and put in to make it `b`. None is counted as changed into another, so what is kept of `a` counts, wherever it is.
fn distance(a: &str, b: &str) -> usize {
	let b: Vec<char> = b.chars().collect();
	let mut row: Vec<usize> = (0..=b.len()).collect();
	for (i, x) in a.chars().enumerate() {
		let mut diagonal = row[0];
		row[0] = i + 1;
		for (j, y) in b.iter().enumerate() {
			let kept = if x == *y { diagonal } else { usize::MAX };
			let next = kept.min(row[j] + 1).min(row[j + 1] + 1);
			diagonal = row[j + 1];
			row[j + 1] = next;
		}
	}
	row[b.len()]
}

/// An edit to the braille of homework, one cell deleted, inserted, or replaced anywhere, is carried to the LaTeX by changing it where the edit makes a difference, and not by writing it anew. Each is tried on the LaTeX as written here and with spaces around `=` and `+`, which a translation does not write.
///
/// Whether a merged text says what the braille does is what [`Linked`] itself checks. What is checked here, apart from that, is that a merge changes what the author wrote, spaces aside, no more than writing it anew would, and does not double a space, and that few edits are carried by writing it anew. Most of those that are come from an expression that is listed in `KNOWN`, or from an edit that leaves the braille malformed.
#[test]
fn braille_edits_to_homework_keep_the_latex_as_written() {
	use mathbridge::{Change, Linked, Side};
	// The number of edits carried by writing the LaTeX anew when this was written. It may only go down.
	const REWRITTEN: usize = 70;
	let options = Options::default();
	let mut rewritten = Vec::new();
	let mut lost = Vec::new();
	let mut merged = 0;
	for (_, latex) in HOMEWORK {
		let spaced = latex.replace('=', " = ").replace('+', " + ");
		for print in [latex.to_string(), spaced] {
			for code in [Notation::Nemeth, Notation::Ueb] {
				let mut linked = Linked::new(code, Notation::Latex, options.clone());
				linked.set_text(Side::Second, &print);
				let braille: Vec<char> = linked.text(Side::First).chars().collect();
				for at in 0..=braille.len() {
					let mut edits = vec![[&braille[..at], &['⠭'][..], &braille[at..]].concat()];
					if at < braille.len() {
						edits.push([&braille[..at], &braille[at + 1..]].concat());
						edits.push([&braille[..at], &['⠭'][..], &braille[at + 1..]].concat());
					}
					for edited in edits {
						let edited: String = edited.into_iter().collect();
						let mut copy = linked.clone();
						let change = copy.set_text(Side::First, &edited);
						let case = || {
							format!(
								"{code} {:?} -> {edited:?}, LaTeX {print:?} -> {:?}",
								linked.text(Side::First),
								copy.text(Side::Second)
							)
						};
						match change {
							Change::Rewritten => rewritten.push(case()),
							Change::Merged => {
								merged += 1;
								let anew = translate(&edited, code, Notation::Latex, linked.options())
									.rendered()
									.text()
									.to_string();
								let merged = copy.text(Side::Second);
								// Spaces are the author's to keep, and where a translation has one too there should not be two.
								let bare = |s: &str| s.replace(char::is_whitespace, "");
								if distance(&bare(&print), &bare(merged)) > distance(&bare(&print), &bare(&anew))
									|| merged.contains("  ") && !print.contains("  ")
								{
									lost.push(format!("{} rather than {anew:?}", case()));
								}
							}
							Change::None => {}
						}
					}
				}
			}
		}
	}
	assert!(merged > 30_000, "only {merged} edits were merged");
	assert!(
		lost.is_empty(),
		"{} merges changed the LaTeX more than writing it anew:\n{}",
		lost.len(),
		lost[..lost.len().min(20)].join("\n")
	);
	assert!(
		rewritten.len() <= REWRITTEN,
		"{} edits rewrote the LaTeX, more than {REWRITTEN}:\n{}",
		rewritten.len(),
		rewritten[..rewritten.len().min(20)].join("\n")
	);
	if rewritten.len() < REWRITTEN {
		println!("{} edits rewrote the LaTeX: lower REWRITTEN to that", rewritten.len());
	}
}
