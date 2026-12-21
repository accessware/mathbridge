//! Runs the checks of the targets on files, such as those in `artifacts/`, and prints what each has to say, the shortest input first.
//!
//! ```text
//! cargo run --release --example replay artifacts/*/*
//! ```

use std::{fs, panic, process::ExitCode};

use mathbridge::{Limits, parse};
use mathbridge_fuzz::{
	Editing, check_binding,
	checks::check_everything,
	decode, decode_edits,
	editing::check_edits,
	equivalence::{check_read_back, check_through_others},
};

fn main() -> ExitCode {
	let paths: Vec<String> = std::env::args().skip(1).collect();
	if paths.is_empty() {
		eprintln!("give the files to replay, as in: replay artifacts/*/*");
		return ExitCode::FAILURE;
	}
	// A path that cannot be read is a failure, so that a glob that matched nothing, which the shell passes on as it is, is not a pass.
	let mut failures = 0;
	let mut inputs: Vec<Vec<u8>> = Vec::new();
	for path in &paths {
		match fs::read(path) {
			Ok(input) => inputs.push(input),
			Err(error) => {
				eprintln!("{path}: {error}");
				failures += 1;
			}
		}
	}
	inputs.sort_by_key(Vec::len);
	let mut undecoded = 0;
	for input in &inputs {
		if let Some(editing) = decode_edits(input) {
			let Editing { braille, print, options, start, edits } = &editing;
			println!("{braille} and {print} from {start:?}, {} edits", edits.len());
			let result = panic::catch_unwind(|| {
				check_edits(*braille, *print, start, edits, options);
				check_binding(&editing);
			});
			failures += usize::from(result.is_err());
			continue;
		}
		// Bytes the targets do not decode are what a fuzzer passes over too.
		let Some((notation, options, text)) = decode(input) else {
			undecoded += 1;
			continue;
		};
		println!("{notation} {text:?}");
		let result = panic::catch_unwind(|| {
			check_everything(text, notation, &options);
			let mut options = options.clone();
			options.limits = Limits::default();
			let parsed = parse(text, notation, &options);
			if parsed.diagnostics.is_empty() {
				check_read_back(parsed.tree(), &options);
				check_through_others(parsed.tree(), &options);
			}
		});
		failures += usize::from(result.is_err());
	}
	println!("{} inputs, {undecoded} not decoded, {failures} failures", inputs.len());
	ExitCode::from(u8::from(failures > 0))
}
