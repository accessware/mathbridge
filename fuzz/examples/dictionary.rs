//! Writes `pieces.dict`, the dictionary for libFuzzer, from the pieces that the property tests use.
//!
//! ```text
//! cargo run --example dictionary > pieces.dict
//! ```

use std::collections::HashSet;

use mathbridge::Notation;
use mathbridge_fuzz::pieces::{STRAY, pieces_of};

/// The longest entry that libFuzzer takes, in bytes.
const LONGEST: usize = 64;

fn entry(piece: &str) -> String {
	let escaped = piece.bytes().map(|byte| match byte {
		b'"' | b'\\' => format!("\\{}", char::from(byte)),
		b' '..=b'~' => char::from(byte).to_string(),
		_ => format!("\\x{byte:02x}"),
	});
	format!("\"{}\"", escaped.collect::<String>())
}

fn main() {
	println!("# Written by examples/dictionary.rs from crates/mathbridge/tests/support/pieces.rs.");
	let mut seen = HashSet::new();
	for (name, pieces) in Notation::ALL.map(|n| (n.name(), pieces_of(n))).into_iter().chain([("anywhere", STRAY)]) {
		println!("# {name}");
		for piece in pieces.iter().filter(|piece| piece.len() <= LONGEST && seen.insert(**piece)) {
			println!("{}", entry(piece));
		}
	}
}
