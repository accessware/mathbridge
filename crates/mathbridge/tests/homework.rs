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
	const REWRITTEN: usize = 34;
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

/// One edit at every place in the homework, in each code with each print notation, on either side: how many there were, and those that wrote the other text anew.
///
/// The other text is spelled as an author can spell it and a translation does not, or it would have nothing to lose. In print that is spaces. In braille it is each of a few ways that are as right as the translation's.
fn edits_to_homework(code: Notation, print: Notation, options: &Options) -> (usize, Vec<String>) {
	use mathbridge::{Change, Linked, Side, diag::DiagnosticClass};
	let xml = matches!(print, Notation::MathMl | Notation::Omml);
	let (mut edits, mut rewritten) = (0, Vec::new());
	for (_, latex) in HOMEWORK {
		let write = |to| translate(latex, Notation::Latex, to, options).text().to_string();
		let plain = if print == Notation::Latex { latex.to_string() } else { write(print) };
		let spaced = if xml { plain.replace("><", "> <") } else { plain.replace('=', " = ").replace('+', " + ") };
		let braille = write(code);
		let own: Vec<String> = if code == Notation::Ueb {
			let spaced = braille.replace("⠐⠖", "⠀⠐⠖⠀").replace("⠐⠤", "⠀⠐⠤⠀");
			vec![format!("⠰⠰{}", braille.trim_start_matches('⠰')), spaced]
		} else {
			vec![braille.replace("⠀⠨⠅⠀", "⠀⠀⠨⠅⠀⠀"), format!("⠀{braille}⠀")]
		};
		let mut starts = vec![(Side::First, &braille, &spaced)];
		// An edit to a tag is not one that anyone types.
		if !xml {
			let right = |own: &&String| {
				let read = parse(own, code, options);
				**own != braille && read.diagnostics.iter().all(|d| d.class() == DiagnosticClass::Ambiguous)
			};
			starts.extend(own.iter().filter(right).map(|own| (Side::Second, own, &plain)));
		}
		for (side, first, second) in starts {
			let mut linked = Linked::new(code, print, options.clone());
			if linked.restore(first, second) != Change::None {
				continue;
			}
			let text: Vec<char> = linked.text(side).chars().collect();
			let typed = if side == Side::First { ['⠭', '⠆', '⠬', '⠐'] } else { ['x', '2', '+', '('] };
			for at in 0..text.len() {
				// Something typed before the character, the character gone, or another in its place.
				let edited: String = match at % 6 {
					4 => [&text[..at], &text[at + 1..]].concat(),
					5 => [&text[..at], &typed[..1], &text[at + 1..]].concat(),
					kind => [&text[..at], &[typed[kind]], &text[at..]].concat(),
				}
				.into_iter()
				.collect();
				let mut copy = linked.clone();
				edits += 1;
				if copy.set_text(side, &edited) == Change::Rewritten {
					rewritten.push(format!(
						"{code} and {print}, {:?} -> {edited:?}, {:?} -> {:?}",
						linked.text(side),
						linked.text(side.other()),
						copy.text(side.other())
					));
				}
			}
		}
	}
	(edits, rewritten)
}

/// An edit to either text is carried to the other by changing it, and not by writing it anew, which would take what its author did their own way. The few that are not are counted, and there may not be more.
#[test]
fn edits_to_homework_seldom_rewrite_the_other_text() {
	// The number when this was written. It may only go down.
	const REWRITTEN: usize = 28;
	let options = &Options::default();
	let (mut edits, mut rewritten) = (0, Vec::new());
	std::thread::scope(|scope| {
		let running: Vec<_> = [Notation::Nemeth, Notation::Ueb]
			.into_iter()
			.flat_map(|code| NOTATIONS[2..].iter().map(move |&print| (code, print)))
			.map(|(code, print)| scope.spawn(move || edits_to_homework(code, print, options)))
			.collect();
		for one in running {
			let (some, more) = one.join().expect("edits that are taken");
			edits += some;
			rewritten.extend(more);
		}
	});
	assert!(edits > 50_000, "only {edits} edits were made");
	assert!(
		rewritten.len() <= REWRITTEN,
		"{} of {edits} edits rewrote the other text, more than {REWRITTEN}:\n{}",
		rewritten.len(),
		rewritten[..rewritten.len().min(20)].join("\n")
	);
	if rewritten.len() < REWRITTEN {
		println!("{} edits rewrote the other text: lower REWRITTEN to that", rewritten.len());
	}
}
