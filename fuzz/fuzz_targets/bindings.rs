//! What the bindings to other languages share answers every call or gives an error, with offsets anywhere, in each unit that they count in.

#![no_main]

use libfuzzer_sys::{Corpus, fuzz_target};
use mathbridge_fuzz::{check_binding, decode_edits};

fuzz_target!(|data: &[u8]| -> Corpus {
	let Some(editing) = decode_edits(data) else { return Corpus::Reject };
	check_binding(&editing);
	Corpus::Keep
});
