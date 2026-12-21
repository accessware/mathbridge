//! What the repository's README shows of the command-line tool is what the tool writes.

use std::process::Command;

const README: &str = include_str!("../../../README.md");

fn run(args: &[&str]) -> String {
	let output = Command::new(env!("CARGO_BIN_EXE_mathbridge")).args(args).output().expect("the tool runs");
	let text = [output.stdout, output.stderr].concat();
	String::from_utf8(text).expect("UTF-8").replace("\r\n", "\n")
}

/// Each `$ mathbridge ...` in the README, with what is shown under it.
#[test]
fn the_commands_in_the_readme() {
	let readme = README.replace("\r\n", "\n");
	let mut count = 0;
	for example in readme.split("\n$ mathbridge ").skip(1) {
		// Up to the end of the block, or to the next command in it.
		let example = example.split("\n```").next().unwrap_or(example);
		let (command, shown) = example.split_once('\n').expect("a command and what it writes");
		// The one argument in quotation marks is the last.
		let (options, text) = command.split_once(" '").expect("an expression in quotation marks");
		let mut args: Vec<&str> = options.split(' ').collect();
		args.push(text.strip_suffix('\'').expect("a closing quotation mark"));
		assert_eq!(run(&args).trim_end(), shown.trim_end(), "{command}");
		count += 1;
	}
	assert!(count >= 2, "only {count} commands were found");
}

/// The fraction that is typed a cell at a time.
#[test]
fn the_prefixes_in_the_readme() {
	let readme = README.replace("\r\n", "\n");
	let shown = readme.split("```text\n").find(|block| block.starts_with("⠹  =>")).expect("the block");
	let shown = &shown[..shown.find("\n```").expect("the end of the block")];
	let whole = shown.lines().last().and_then(|line| line.split("  =>").next()).expect("the whole fraction");
	assert_eq!(run(&["prefixes", "--from", "nemeth", "--to", "latex", whole]).trim_end(), shown);
}
