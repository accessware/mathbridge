//! `mathbridge`: a command-line front end for the `mathbridge` library.
//!
//! It translates between notations, shows how an expression was read (the tree, the diagnostics, the segments, and the source mapping), replays an expression prefix by prefix, and runs a line-oriented interactive editor. Run `mathbridge help` for the details.

mod repl;
mod report;

use std::{
	io::{self, IsTerminal, Read, Write},
	process::ExitCode,
};

use mathbridge::{Notation, Options, Tables, Unclosed, braille::BrailleEncoding, parse, translate};

const USAGE: &str = "\
mathbridge: experimental translation between mathematical notations

Usage:
  mathbridge translate --from NOTATION --to NOTATION [OPTIONS] [TEXT]
      Write the translation. Diagnostics go to standard error. With --strict,
      exit with 1 if there are any.
  mathbridge inspect --from NOTATION [--to NOTATION] [OPTIONS] [TEXT]
      Show how TEXT was read: the tree, the diagnostics, and the segments.
      With --to, also the translation and how positions correspond.
  mathbridge prefixes --from NOTATION --to NOTATION [OPTIONS] [TEXT]
      Translate TEXT as it would be typed, one more character each time.
  mathbridge edit --from NOTATION --to NOTATION [OPTIONS] [TEXT]
      Edit interactively, starting from TEXT if it is given.
  mathbridge help

NOTATION is latex, mathml, asciimath, unicodemath, nemeth, ueb, or omml,
which is Office Math, the XML of an equation in Word. Braille is read as
Unicode braille or ASCII braille, whichever the text is. If TEXT is left out
(or is -), it is read from standard input. Put -- before a TEXT that begins
with a hyphen.

Options:
  -f, --from NOTATION   the notation of TEXT
  -t, --to NOTATION     the notation to translate to
  --ascii               write braille as ASCII braille, not Unicode braille
  --grade1              take UEB to be in grade 1 mode throughout, so that it
                        needs no grade 1 indicators
  --no-tables           keep braille on one line: leave out matrices and
                        definitions by cases, which take several, and say so
  --unclosed MODE       how LaTeX, AsciiMath, UnicodeMath, and braille write
                        a fraction or radical that was not closed: as-typed
                        leaves it open, close writes the closing. Braille
                        leaves it open by default, and the others close it.
  --no-xmlns            write <math> and <m:oMath> without the namespace
                        declaration
  --max-depth N         the deepest nesting that is read (default 64)
  --strict              exit with 1, not 0, when translate reports anything

Exit status: 0 on success, 1 with --strict when something was reported, and
2 when the command line or the input could not be used.

Positions in reports count characters, which for braille are cells.
";

struct Args {
	command: String,
	from: Option<Notation>,
	to: Option<Notation>,
	options: Options,
	text: Option<String>,
	strict: bool,
}

/// Why a command stopped early.
enum Stop {
	/// The command line or the input could not be used.
	Usage(String),
	/// What was written is no longer being read, as when the output is piped to `head`: nothing is left to do.
	Closed,
	/// Writing failed for another reason.
	Failed(io::Error),
}

impl From<io::Error> for Stop {
	fn from(e: io::Error) -> Self {
		if e.kind() == io::ErrorKind::BrokenPipe { Stop::Closed } else { Stop::Failed(e) }
	}
}

fn notation(value: Option<String>, flag: &str) -> Result<Notation, String> {
	let value = value.ok_or_else(|| format!("{flag} needs a notation"))?;
	Notation::from_name(&value).ok_or_else(|| {
		format!("{value:?} is not a notation; use latex, mathml, asciimath, unicodemath, nemeth, ueb, or omml")
	})
}

fn parse_args(mut args: impl Iterator<Item = String>) -> Result<Args, String> {
	let command = args.next().ok_or("no command given")?;
	let mut parsed = Args { command, from: None, to: None, options: Options::default(), text: None, strict: false };
	let mut words: Vec<String> = Vec::new();
	let mut only_text = false;
	while let Some(arg) = args.next() {
		if only_text || arg == "-" || !arg.starts_with('-') {
			words.push(arg);
			continue;
		}
		match arg.as_str() {
			"--" => only_text = true,
			"-f" | "--from" => parsed.from = Some(notation(args.next(), "--from")?),
			"-t" | "--to" => parsed.to = Some(notation(args.next(), "--to")?),
			"--ascii" => {
				parsed.options.nemeth.output = BrailleEncoding::Ascii;
				parsed.options.ueb.output = BrailleEncoding::Ascii;
			}
			"--grade1" => parsed.options.ueb.grade1 = true,
			"--no-tables" => {
				parsed.options.nemeth.tables = Tables::LeaveOut;
				parsed.options.ueb.tables = Tables::LeaveOut;
			}
			"--strict" => parsed.strict = true,
			"--no-xmlns" => {
				parsed.options.mathml.xmlns = false;
				parsed.options.omml.xmlns = false;
			}
			"--unclosed" => {
				let mode = match args.next().as_deref() {
					Some("as-typed") => Unclosed::AsTyped,
					Some("close") => Unclosed::Close,
					_ => return Err("--unclosed needs as-typed or close".to_string()),
				};
				parsed.options.latex.unclosed = mode;
				parsed.options.asciimath.unclosed = mode;
				parsed.options.nemeth.unclosed = mode;
				parsed.options.ueb.unclosed = mode;
				parsed.options.unicodemath.unclosed = mode;
			}
			"--max-depth" => {
				let depth = args.next().and_then(|v| v.parse::<usize>().ok()).filter(|d| (1..=1024).contains(d));
				parsed.options.limits.max_depth = depth.ok_or("--max-depth needs a number from 1 to 1024")?;
			}
			"-h" | "--help" => parsed.command = "help".to_string(),
			other => return Err(format!("{other:?} is not an option; put -- before text that begins with a hyphen")),
		}
	}
	if !(words.is_empty() || words.len() == 1 && words[0] == "-") {
		parsed.text = Some(words.join(" "));
	}
	Ok(parsed)
}

fn read_stdin() -> io::Result<String> {
	let mut text = String::new();
	io::stdin().read_to_string(&mut text)?;
	// One trailing line break is the shell's, not the expression's.
	if text.ends_with('\n') {
		text.pop();
		if text.ends_with('\r') {
			text.pop();
		}
	}
	Ok(text)
}

/// Runs the command, writing to `out`. Returns whether what was read and written is clean, with nothing reported.
fn run(args: &Args, out: &mut impl Write) -> Result<bool, Stop> {
	let need = |notation: Option<Notation>, flag: &str| {
		notation.ok_or_else(|| Stop::Usage(format!("{} needs {flag}", args.command)))
	};
	let text = |args: &Args| match &args.text {
		Some(text) => Ok(text.clone()),
		None => read_stdin().map_err(|e| Stop::Usage(format!("could not read standard input: {e}"))),
	};
	match args.command.as_str() {
		"help" | "-h" | "--help" => write!(out, "{USAGE}")?,
		"translate" => {
			let (from, to) = (need(args.from, "--from")?, need(args.to, "--to")?);
			let t = translate(&text(args)?, from, to, &args.options);
			writeln!(out, "{}", t.text())?;
			out.flush()?;
			for d in t.diagnostics() {
				eprintln!("{}", report::diagnostic(d, t.parsed()));
			}
			return Ok(t.is_clean());
		}
		"inspect" => {
			let from = need(args.from, "--from")?;
			let text = text(args)?;
			match args.to {
				Some(to) => {
					let t = translate(&text, from, to, &args.options);
					write!(out, "{}\n{}", report::parsed(t.parsed()), report::translation(&t))?;
				}
				None => write!(out, "{}", report::parsed(&parse(&text, from, &args.options)))?,
			}
		}
		"prefixes" => {
			let (from, to) = (need(args.from, "--from")?, need(args.to, "--to")?);
			let text = text(args)?;
			let ends = text.char_indices().map(|(i, c)| i + c.len_utf8());
			for end in ends {
				let prefix = &text[..end];
				let t = translate(prefix, from, to, &args.options);
				let shown = if t.text().is_empty() { "(nothing)" } else { t.text() };
				let shown = report::after_label(shown);
				writeln!(out, "{prefix}  => {shown}  ({})", report::status(t.diagnostics()))?;
			}
		}
		"edit" => {
			let (from, to) = (need(args.from, "--from")?, need(args.to, "--to")?);
			let stdin = io::stdin();
			let prompt = stdin.is_terminal();
			let initial = args.text.as_deref().unwrap_or("");
			repl::run(from, to, args.options.clone(), initial, stdin.lock(), &mut *out, prompt)?;
		}
		other => return Err(Stop::Usage(format!("{other:?} is not a command"))),
	}
	out.flush()?;
	Ok(true)
}

fn main() -> ExitCode {
	let usage = |message: &str| {
		eprintln!("mathbridge: {message}\nRun `mathbridge help` for how to use it.");
		ExitCode::from(2)
	};
	let args = match parse_args(std::env::args().skip(1)) {
		Ok(args) => args,
		Err(message) => return usage(&message),
	};
	match run(&args, &mut io::stdout().lock()) {
		Ok(clean) if clean || !args.strict => ExitCode::SUCCESS,
		Ok(_) => ExitCode::from(1),
		Err(Stop::Closed) => ExitCode::SUCCESS,
		Err(Stop::Usage(message)) => usage(&message),
		Err(Stop::Failed(e)) => {
			eprintln!("mathbridge: could not write: {e}");
			ExitCode::from(2)
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn args(line: &str) -> Result<Args, String> {
		parse_args(line.split(' ').map(String::from))
	}

	#[test]
	fn arguments() {
		let a = args("translate -f latex --to nemeth --ascii x + 1").expect("valid");
		assert_eq!((a.from, a.to), (Some(Notation::Latex), Some(Notation::Nemeth)));
		assert_eq!(a.options.nemeth.output, BrailleEncoding::Ascii);
		assert_eq!(a.text.as_deref(), Some("x + 1"));

		let a = args("translate -f ueb -t latex --ascii --grade1 x").expect("valid");
		assert_eq!((a.from, a.options.ueb.output), (Some(Notation::Ueb), BrailleEncoding::Ascii));
		assert!(a.options.ueb.grade1);
		assert_eq!(a.options.ueb.tables, Tables::Lines);
		let a = args("translate -f latex -t ueb --no-tables x").expect("valid");
		assert_eq!((a.options.nemeth.tables, a.options.ueb.tables), (Tables::LeaveOut, Tables::LeaveOut));
		assert!(!a.strict);
		assert!(args("translate -f latex -t nemeth --strict x").expect("valid").strict);

		let a = args("translate -f latex -t mathml -- -x").expect("valid");
		assert_eq!(a.text.as_deref(), Some("-x"));

		assert!(args("translate -f latex -t mathml -").expect("valid").text.is_none());
		assert!(args("translate -f braille").is_err());
		assert!(args("translate -x").is_err());
		assert!(args("translate --max-depth 0").is_err());
		assert_eq!(args("inspect --unclosed as-typed").expect("valid").options.latex.unclosed, Unclosed::AsTyped);
	}
}
