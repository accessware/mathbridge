//! Nemeth braille.
//!
//! The rules implemented here are taken from *The Nemeth Braille Code for Mathematics and Science Notation 2022* (Braille Authority of North America), as amended by its October 2025 errata. Comments cite the rule that justifies each decision, and `docs/coverage.md` lists exactly which rules are covered and which are not.
//!
//! Only the mathematics is handled: what goes between the opening and closing Nemeth Code indicators, on one braille line. The switch indicators themselves, literary text, line division, and spatial arrangements are out of scope.
//!
//! # Structure
//!
//! * `symbols`: tables of signs, as data.
//! * `parser`: braille to tree. The cells are read from left to right with an explicit stack, looking ahead a bounded way where that decides what a cell means, because Nemeth's structure is carried by indicators that say what level or construct is in effect from here on, not by brackets.
//! * `render`: tree to braille, in two steps. The tree is first flattened into the signs it needs, each tagged with the level it sits at; then the signs are written out, and the indicators that depend on neighbours (numeric, level, multipurpose, English-letter) and the spaces are added.

mod parser;
mod render;
pub(crate) mod symbols;

pub use super::options::NemethOptions;
use crate::{Options, Parsed, Rendered, tree::Node};

/// One step away from the baseline: down into a subscript or up into a superscript. A level is a sequence of steps (Rule 14).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Step {
	Sub,
	Sup,
}

pub(crate) fn parse(input: &str, options: &Options) -> Parsed {
	parser::parse(input, options)
}

pub(crate) fn render(tree: &Node, options: &Options) -> Rendered {
	render::render(tree, options)
}
