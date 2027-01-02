//! The notations, one module for each.
//!
//! Each has a parser, a renderer, its options, and its tables of symbols. They do not refer to each other: what they share is the tree, the modules beside this one, and a check that the braille writers have in common. [`parse`](crate::parse) and [`render`](crate::render) call the right one for a [`Notation`](crate::Notation).

#[cfg(feature = "asciimath")]
pub mod asciimath;
#[cfg(feature = "latex")]
pub mod latex;
#[cfg(feature = "mathml")]
pub mod mathml;
#[cfg(feature = "nemeth")]
pub mod nemeth;
#[cfg(feature = "omml")]
pub mod omml;
#[cfg(feature = "ueb")]
pub mod ueb;
#[cfg(feature = "unicodemath")]
pub mod unicodemath;

pub(crate) mod options;
pub(crate) mod read_back;

/// What both braille writers say of a table.
pub(crate) const NO_TABLES_IN_BRAILLE: &str =
	"a table of rows and columns cannot be written in braille by this crate yet, and was left out";
