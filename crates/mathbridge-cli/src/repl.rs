//! The interactive editor: a line-oriented session in which each command edits the source text and the translation is shown again.
//!
//! It deliberately draws nothing on the screen. Every command is a line and every answer is a few lines of text, which is what works with speech and braille.

use std::io::{self, BufRead, Write};

use mathbridge::{Affinity, Edit, Notation, Options, Session, Span};

use crate::report;

pub const HELP: &str = "\
Commands. Positions count characters from 0; for braille they count cells.
  a TEXT             append TEXT at the end
  i POS TEXT         insert TEXT before position POS
  d START [END]      delete the characters from START up to END (one character if END is left out)
  b [N]              delete the last N characters (one if N is left out)
  r START END TEXT   replace the characters from START up to END with TEXT
  = TEXT             replace everything with TEXT (nothing after = clears it)
  to NOTATION        translate to NOTATION from now on
  c POS              say where a cursor at POS is in the translation
  show               show the text, the translation, and the diagnostics again
  tree               show how the text was read
  map                show which part of the text is which part of the translation
  help               show this list
  quit               leave
";

/// Runs the editor, reading commands from `input` and writing to `out`. With `prompt`, a `> ` is written before each command is read.
pub fn run(
	from: Notation,
	to: Notation,
	options: Options,
	initial: &str,
	input: impl BufRead,
	mut out: impl Write,
	prompt: bool,
) -> io::Result<()> {
	let mut session = Session::with_text(from, options, initial);
	let mut to = to;
	writeln!(out, "Editing {from}, translating to {to}. Type help for the commands.")?;
	show(&session, to, None, &mut out)?;
	if prompt {
		write!(out, "> ")?;
		out.flush()?;
	}
	for line in input.lines() {
		let line = line?;
		let line = line.strip_suffix('\r').unwrap_or(&line);
		match command(&mut session, &mut to, line, &mut out)? {
			Outcome::Quit => break,
			Outcome::Continue => {}
		}
		if prompt {
			write!(out, "> ")?;
			out.flush()?;
		}
	}
	Ok(())
}

enum Outcome {
	Continue,
	Quit,
}

/// Splits off the first word of `text`. The rest is everything after the single space that follows the word, kept exactly, because spaces can be part of what is being typed.
fn word(text: &str) -> (&str, &str) {
	text.split_once(' ').unwrap_or((text, ""))
}

fn position(session: &Session, text: &str) -> Result<usize, String> {
	let position: usize = text.parse().map_err(|_| format!("{text:?} is not a position"))?;
	report::byte_offset(session.text(), position).ok_or_else(|| {
		format!("position {position} is past the end; the text has {} characters", session.text().chars().count())
	})
}

fn command(session: &mut Session, to: &mut Notation, line: &str, out: &mut impl Write) -> io::Result<Outcome> {
	let (name, rest) = word(line);
	let edit: Result<Option<Edit>, String> = match name {
		"" => Ok(None),
		"quit" | "q" | "exit" => return Ok(Outcome::Quit),
		"help" | "h" | "?" => {
			write!(out, "{HELP}")?;
			return Ok(Outcome::Continue);
		}
		"show" | "s" => {
			show(session, *to, None, out)?;
			return Ok(Outcome::Continue);
		}
		"tree" => {
			write!(out, "{}", report::parsed(session.parsed()))?;
			return Ok(Outcome::Continue);
		}
		"map" => {
			write!(out, "{}", report::translation(&session.translate(*to)))?;
			return Ok(Outcome::Continue);
		}
		"to" => {
			match Notation::from_name(rest.trim()) {
				Some(notation) => {
					*to = notation;
					show(session, *to, None, out)?;
				}
				None => writeln!(
					out,
					"{:?} is not a notation; use latex, mathml, asciimath, nemeth, ueb, or omml",
					rest.trim()
				)?,
			}
			return Ok(Outcome::Continue);
		}
		"c" | "cursor" => {
			match position(session, rest.trim()) {
				Ok(offset) => {
					let t = session.translate(*to);
					let before = report::cursor(&t, offset, Affinity::Before);
					let after = report::cursor(&t, offset, Affinity::After);
					if before == after {
						writeln!(out, "in the {to}: {before}")?;
					} else {
						writeln!(
							out,
							"in the {to}: {before} if the cursor belongs to the character before it, {after} if to the one after"
						)?;
					}
				}
				Err(message) => writeln!(out, "{message}")?,
			}
			return Ok(Outcome::Continue);
		}
		"a" | "append" => Ok(Some(Edit::insert(session.text().len(), rest))),
		"i" | "insert" => {
			let (at, text) = word(rest);
			position(session, at).map(|offset| Some(Edit::insert(offset, text)))
		}
		"d" | "delete" => {
			let (start, end) = word(rest.trim());
			position(session, start).and_then(|start| {
				let end = if end.trim().is_empty() {
					// One character.
					let next = session.text()[start..].chars().next().map_or(0, char::len_utf8);
					Ok(start + next)
				} else {
					position(session, end.trim())
				}?;
				if end < start {
					return Err("the end is before the start".to_string());
				}
				Ok(Some(Edit::delete(Span::new(start, end))))
			})
		}
		"b" | "backspace" => {
			let count = if rest.trim().is_empty() {
				Ok(1)
			} else {
				rest.trim().parse::<usize>().map_err(|_| format!("{:?} is not a count", rest.trim()))
			};
			count.map(|count| {
				let text = session.text();
				let start = text.char_indices().rev().nth(count.saturating_sub(1)).map_or(0, |(i, _)| i);
				let start = if count == 0 { text.len() } else { start };
				Some(Edit::delete(Span::new(start, text.len())))
			})
		}
		"r" | "replace" => {
			let (start, rest) = word(rest);
			let (end, text) = word(rest);
			position(session, start).and_then(|start| {
				let end = position(session, end)?;
				if end < start {
					return Err("the end is before the start".to_string());
				}
				Ok(Some(Edit::replace(Span::new(start, end), text)))
			})
		}
		"=" | "set" => Ok(Some(Edit::replace(Span::new(0, session.text().len()), rest))),
		other => Err(format!("{other:?} is not a command; type help for the list")),
	};
	match edit {
		Ok(Some(edit)) => match session.apply(&edit) {
			Ok(()) => {
				// A cursor that was at the end of the replaced range is now at the end of what replaced it, after what was typed.
				let cursor = edit.transform_offset(edit.range.end, Affinity::After);
				show(session, *to, Some(cursor), out)?;
			}
			Err(e) => writeln!(out, "{e}")?,
		},
		Ok(None) => {}
		Err(message) => writeln!(out, "{message}")?,
	}
	Ok(Outcome::Continue)
}

fn show(session: &Session, to: Notation, cursor: Option<usize>, out: &mut impl Write) -> io::Result<()> {
	let t = session.translate(to);
	writeln!(out, "revision {}", session.revision())?;
	write!(out, "{}", report::summary(t.parsed(), t.rendered()))?;
	if let Some(offset) = cursor {
		let position = report::char_offset(session.text(), offset);
		writeln!(
			out,
			"cursor: {position} in the {}, {} in the {to}",
			session.notation(),
			report::cursor(&t, offset, Affinity::Before)
		)?;
	}
	Ok(())
}

#[cfg(test)]
mod tests {
	use super::*;

	fn script(from: Notation, to: Notation, commands: &str) -> String {
		let mut out = Vec::new();
		run(from, to, Options::default(), "", commands.as_bytes(), &mut out, false)
			.expect("writing to memory cannot fail");
		String::from_utf8(out).expect("the editor writes UTF-8")
	}

	#[test]
	fn typing_a_fraction_one_piece_at_a_time() {
		let out = script(Notation::Latex, Notation::Nemeth, "a \\frac\na {1}\na {2}\nquit\n");
		let translations: Vec<&str> = out.lines().filter_map(|l| l.strip_prefix("nemeth: ")).collect();
		// After `\\frac{1}` there is a numerator and no fraction line yet.
		assert_eq!(translations, ["", "⠹", "⠹⠂", "⠹⠂⠌⠆⠼"]);
		let statuses: Vec<&str> = out.lines().filter_map(|l| l.strip_prefix("status: ")).collect();
		assert_eq!(statuses, ["complete", "incomplete", "incomplete", "complete"]);
	}

	#[test]
	fn edits_in_the_middle_and_mistakes() {
		let out = script(Notation::Latex, Notation::Latex, "= x+y\ni 1 ^2\nd 0\nb 2\nr 0 1 z\nd 9\ni x y\nnonsense\n");
		let texts: Vec<&str> = out.lines().filter_map(|l| l.strip_prefix("latex: ")).step_by(2).collect();
		assert_eq!(texts, ["", "x+y", "x^2+y", "^2+y", "^2", "z2"]);
		assert!(out.contains("position 9 is past the end; the text has 2 characters"));
		assert!(out.contains("\"x\" is not a position"));
		assert!(out.contains("\"nonsense\" is not a command"));
	}

	#[test]
	fn positions_are_cells_for_braille() {
		let out = script(Notation::Nemeth, Notation::Latex, "= ⠹⠂⠌⠆⠼\nd 3\nc 2\nto mathml\n");
		assert!(out.contains("latex: \\frac{1}{2}"));
		assert!(out.contains("nemeth: ⠹⠂⠌⠼"));
		assert!(out.contains("latex: \\frac{1}{}"));
		assert!(out.contains("in the latex: "));
		assert!(out.contains("mathml: <math"));
	}

	#[test]
	fn the_cursor_is_after_what_was_typed() {
		let out = script(Notation::Latex, Notation::Nemeth, "a x\na +1\ni 1 y\n");
		let cursors: Vec<&str> =
			out.lines().filter_map(|l| l.strip_prefix("cursor: ")?.split(" in the latex").next()).collect();
		assert_eq!(cursors, ["1", "3", "2"]);
	}
}
