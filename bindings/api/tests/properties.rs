//! Any call that a binding can make is answered, or is an error, whatever offsets it has and whatever they count.

#[path = "support/calls.rs"]
mod calls;
#[path = "../../../crates/mathbridge/tests/support/pieces.rs"]
mod pieces;

use calls::{Call, check_calls};
use mathbridge::Notation;
use mathbridge_api::{OffsetUnit, Settings};
use proptest::{collection::vec, option, prelude::*, sample::select, test_runner::Config};

fn config(cases: u32) -> Config {
	// As in the property tests of the library: a longer look takes `MATHBRIDGE_PROPTEST_SCALE` times as many.
	let scale = std::env::var("MATHBRIDGE_PROPTEST_SCALE").ok().and_then(|v| v.parse::<u32>().ok()).unwrap_or(1);
	Config { cases: cases * scale, failure_persistence: None, ..Config::default() }
}

/// A short text in some notation, with a character now and then that is two UTF-16 units long.
fn any_input() -> impl Strategy<Value = (Notation, String)> {
	select(&Notation::ALL[..]).prop_flat_map(|notation| {
		let piece = prop_oneof![9 => select(pieces::pieces_of(notation)), 1 => select(pieces::STRAY), 1 => Just("𝑥")];
		(Just(notation), vec(piece, 0..12).prop_map(|parts| parts.concat()))
	})
}

/// An offset in a short text, past its end, or as far past it as there is.
fn any_offset() -> impl Strategy<Value = usize> {
	prop_oneof![12 => 0usize..40, 1 => 40usize..1000, 1 => usize::MAX - 2..=usize::MAX]
}

fn any_settings() -> impl Strategy<Value = Settings> {
	(any::<bool>(), option::of(any::<bool>()), any::<bool>(), any::<bool>(), any::<bool>()).prop_map(
		|(ascii_braille, close_unfinished, ueb_grade1, omit_namespaces, leave_out_tables)| Settings {
			ascii_braille,
			close_unfinished,
			ueb_grade1,
			omit_namespaces,
			leave_out_tables,
		},
	)
}

proptest! {
	#![proptest_config(config(300))]

	#[test]
	fn any_call_is_answered(
		(from, text) in any_input(),
		to in select(&Notation::ALL[..]),
		settings in any_settings(),
		unit in select(&[OffsetUnit::Utf8, OffsetUnit::Utf16, OffsetUnit::Scalar][..]),
		(offset, start, end) in (any_offset(), any_offset(), any_offset()),
		insert in select(&["", "x", "⠼", "𝑥", "\\frac{", "\n"][..]),
	) {
		check_calls(&Call { from, to, text: &text, settings, unit, offset, start, end, insert });
	}
}
