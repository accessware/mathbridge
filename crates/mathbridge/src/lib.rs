//! MathBridge translates mathematical notation between Nemeth braille, Unified English Braille (UEB), LaTeX, AsciiMath, Presentation MathML, Office Math (the XML of equations in Word), and UnicodeMath (the linear format of Word's equation editor), and keeps doing so while the expression is still being typed.
//!
//! **Experimental.** The supported subset is small and documented in `docs/coverage.md`. The API will change.
//!
//! # Model
//!
//! Each notation has a parser and a renderer. They meet in a shared [notation tree](tree) that records what is written (grouping, fraction layout, script placement) rather than what it means.
//!
//! * [`parse`] never fails. It returns a [`Parsed`] holding the tree, the original text, a lossless list of [segments](map) accounting for every byte of it, and [diagnostics](diag).
//! * [`render`] never fails either. What it cannot write in the target notation it reports and leaves out.
//! * [`translate`] does both and adds a [`SourceMap`] between the two texts.
//! * [`Session`] keeps an input buffer, applies edits to it, and reparses.
//! * [`Linked`] keeps two texts of one expression, and carries an edit to either over to the other.
//!
//! ```
//! use mathbridge::{translate, Notation, Options};
//!
//! let t = translate(r"\frac{1}{2}", Notation::Latex, Notation::Nemeth, &Options::default());
//! assert_eq!(t.text(), "⠹⠂⠌⠆⠼");
//! assert!(t.diagnostics().next().is_none());
//!
//! // Half-typed input still translates, and says what is missing.
//! let t = translate("⠹⠂⠌", Notation::Nemeth, Notation::Latex, &Options::default());
//! assert_eq!(t.text(), r"\frac{1}{}");
//! assert!(t.diagnostics().all(|d| d.class() == mathbridge::DiagnosticClass::Incomplete));
//! ```
//!
//! # Positions
//!
//! All offsets are UTF-8 byte offsets on character boundaries. See [`text`] for conversion to UTF-16 units and braille cells, and [`map`] for how a position in one notation relates to a position in another.
//!
//! # Features
//!
//! Each notation has a feature of its own, named as [`Notation::name`] gives it, and all seven are on by default. A build that needs only some of them can leave the others out, to be smaller, with `default-features = false` and `features = ["latex", "nemeth", "ueb"]`, say. [`parse`] and [`render`] report a notation that is left out as unsupported.

// The helpers that the notations share are not all used by each of them.
#![cfg_attr(
	not(all(
		feature = "latex",
		feature = "mathml",
		feature = "nemeth",
		feature = "ueb",
		feature = "asciimath",
		feature = "omml",
		feature = "unicodemath"
	)),
	allow(dead_code, unused_imports)
)]

pub mod braille;
mod characters;
#[cfg(any(feature = "mathml", feature = "omml"))]
mod delimiters;
pub mod diag;
pub mod linked;
pub mod map;
pub mod notations;
/// The settings of each notation, which [`Options`] holds. They can be named in every build, whichever notations its features leave out.
pub mod options {
	pub use crate::notations::options::{
		AsciiMathOptions, LatexOptions, MathMlOptions, NemethOptions, OmmlOptions, UebOptions, UnicodeMathOptions,
	};
}
pub mod session;
pub mod symbols;
pub mod text;
pub mod tree;

mod analysis;
mod bars;
mod double_bars;
mod faces;
mod left;
mod letters;
mod modified;
mod quotes;
mod sink;
#[cfg(any(feature = "nemeth", feature = "ueb"))]
mod spatial;
mod words;
#[cfg(any(feature = "mathml", feature = "omml"))]
mod xml;

/// Compiles and runs the Rust example in the repository's README as a documentation test, so that it cannot go stale.
#[cfg(doctest)]
#[doc = include_str!("../../../README.md")]
struct ReadmeExamples;

pub use diag::{Diagnostic, DiagnosticClass, DiagnosticCode};
pub use linked::{Change, Linked, Side};
pub use map::{MapKind, MappedOffset, OffsetOutOfRange, Part, Segment, SourceMap};
#[cfg(feature = "asciimath")]
use notations::asciimath;
#[cfg(feature = "latex")]
use notations::latex;
#[cfg(feature = "mathml")]
use notations::mathml;
#[cfg(feature = "nemeth")]
use notations::nemeth;
#[cfg(feature = "omml")]
use notations::omml;
#[cfg(feature = "ueb")]
use notations::ueb;
#[cfg(feature = "unicodemath")]
use notations::unicodemath;
pub use session::{Edit, EditError, Session};
pub use text::{Affinity, OffsetUnit, Span};
pub use tree::{Node, NodeId, NodeKind, Slot};

/// A notation this crate can read and write.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[non_exhaustive]
pub enum Notation {
	/// LaTeX mathematics, as written between `$` signs.
	Latex,
	/// Presentation MathML.
	MathMl,
	/// Nemeth braille, in Unicode braille patterns or ASCII braille.
	Nemeth,
	/// Unified English Braille, with the mathematics of its *Guidelines for Technical Material*, in Unicode braille patterns or ASCII braille.
	Ueb,
	/// AsciiMath, the notation of <https://asciimath.org>.
	AsciiMath,
	/// Office Math, the XML in which Word keeps an equation.
	Omml,
	/// UnicodeMath, the linear format of Word's equation editor: Unicode Technical Note 28.
	UnicodeMath,
}

impl Notation {
	/// Every notation, in a fixed order.
	pub const ALL: [Notation; 7] = [
		Notation::Latex,
		Notation::MathMl,
		Notation::Nemeth,
		Notation::Ueb,
		Notation::AsciiMath,
		Notation::Omml,
		Notation::UnicodeMath,
	];

	/// A lower-case name: `latex`, `mathml`, `nemeth`, `ueb`, `asciimath`, `omml`, or `unicodemath`.
	pub fn name(self) -> &'static str {
		match self {
			Notation::Latex => "latex",
			Notation::MathMl => "mathml",
			Notation::Nemeth => "nemeth",
			Notation::Ueb => "ueb",
			Notation::AsciiMath => "asciimath",
			Notation::Omml => "omml",
			Notation::UnicodeMath => "unicodemath",
		}
	}

	/// The notation with the given [`name`](Notation::name), ignoring case.
	pub fn from_name(name: &str) -> Option<Notation> {
		Notation::ALL.into_iter().find(|n| n.name().eq_ignore_ascii_case(name))
	}
}

impl std::fmt::Display for Notation {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.write_str(self.name())
	}
}

/// Bounds that keep hostile input from exhausting the stack or memory.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Limits {
	/// How deeply constructs may nest. Deeper input is kept as unknown text and reported, not parsed. The default is 64.
	pub max_depth: usize,
	/// The longest input, in bytes, that is parsed. Longer input is kept whole as unknown text and reported. The default is 1 MiB.
	pub max_input_bytes: usize,
}

impl Limits {
	/// The tallest tree a parser will build, in levels of nodes. Each nested construct adds two levels (itself and the row it holds), under one root row and above one leaf.
	pub fn max_tree_height(&self) -> usize {
		self.max_depth.saturating_mul(2).saturating_add(2)
	}
}

impl Default for Limits {
	fn default() -> Self {
		Limits { max_depth: 64, max_input_bytes: 1 << 20 }
	}
}

/// How a renderer writes a construct the source left unfinished.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[non_exhaustive]
pub enum Unclosed {
	/// Leave it open, as the source did. A braille reader following along sees exactly how far the entry has got.
	AsTyped,
	/// Write the closing delimiter anyway, so that the output is well formed and other software can display it. The diagnostics still say that the source was unfinished.
	Close,
}

/// What a braille renderer does with a matrix, a definition by cases, or anything else in rows and columns.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[non_exhaustive]
pub enum Tables {
	/// Lay it out as the codes do, with each row on a line of its own, so that the braille has line breaks in it. For it to be read, each line has to be shown from its first cell on, and under the one before it.
	Lines,
	/// Leave it out and report that, so that the braille is always one line.
	LeaveOut,
}

/// Settings for parsing and rendering. `Options::default()` is a sensible starting point for every notation.
#[derive(Clone, Debug, Default)]
#[non_exhaustive]
pub struct Options {
	/// Resource bounds.
	pub limits: Limits,
	/// LaTeX settings.
	pub latex: options::LatexOptions,
	/// MathML settings.
	pub mathml: options::MathMlOptions,
	/// Nemeth settings.
	pub nemeth: options::NemethOptions,
	/// UEB settings.
	pub ueb: options::UebOptions,
	/// AsciiMath settings.
	pub asciimath: options::AsciiMathOptions,
	/// Office Math settings.
	pub omml: options::OmmlOptions,
	/// UnicodeMath settings.
	pub unicodemath: options::UnicodeMathOptions,
}

/// The result of parsing: the tree, plus everything needed to relate it back to the text it came from.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Parsed {
	/// The notation the input was read as.
	pub notation: Notation,
	pub(crate) source: String,
	pub(crate) tree: Node,
	pub(crate) segments: Vec<Segment>,
	/// What the parser found, in source order.
	pub diagnostics: Vec<Diagnostic>,
	pub(crate) spans: Vec<Span>,
}

impl Parsed {
	/// The input, unchanged.
	pub fn source(&self) -> &str {
		&self.source
	}

	/// The notation tree. Its root is always a row.
	pub fn tree(&self) -> &Node {
		&self.tree
	}

	/// The input cut into pieces, each attributed to a node. Sorted, and covering every byte exactly once. See [`map`].
	pub fn segments(&self) -> &[Segment] {
		&self.segments
	}

	/// The stretch of source text `node` was parsed from. `None` if the node is not from this parse.
	pub fn span_of(&self, node: NodeId) -> Option<Span> {
		self.spans.get(node.0 as usize).copied()
	}

	/// True if no diagnostic says more input is needed.
	pub fn is_complete(&self) -> bool {
		!self.has(DiagnosticClass::Incomplete)
	}

	/// True if some diagnostic has the given class.
	pub fn has(&self, class: DiagnosticClass) -> bool {
		self.diagnostics.iter().any(|d| d.class() == class)
	}

	/// Writes the tree in another notation (or the same one). Diagnostics from the renderer get the source span of the node they concern.
	pub fn render(&self, to: Notation, options: &Options) -> Rendered {
		let mut rendered = render(&self.tree, to, options);
		for d in &mut rendered.diagnostics {
			if d.span.is_none() {
				d.span = d.node.and_then(|n| self.span_of(n));
			}
		}
		rendered
	}

	/// The correspondence between this parse's source text and `rendered`, which must be a rendering of this parse's tree.
	pub fn map_to(&self, rendered: &Rendered) -> SourceMap {
		SourceMap::new(&self.segments, self.source.len(), &rendered.segments, rendered.text.len())
	}
}

/// The result of rendering a tree.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Rendered {
	/// The notation that was written.
	pub notation: Notation,
	pub(crate) text: String,
	pub(crate) segments: Vec<Segment>,
	/// What could not be written faithfully.
	pub diagnostics: Vec<Diagnostic>,
}

impl Rendered {
	/// The text.
	pub fn text(&self) -> &str {
		&self.text
	}

	/// The text, for a caller that wants only that.
	pub fn into_text(self) -> String {
		self.text
	}

	/// The text cut into pieces, each attributed to a node. Sorted, and covering every byte exactly once. See [`map`].
	pub fn segments(&self) -> &[Segment] {
		&self.segments
	}
}

/// A parse, a rendering of it, and the map between the two texts.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Translation {
	parsed: Parsed,
	rendered: Rendered,
	map: SourceMap,
}

impl Translation {
	/// The translation of what was parsed into what was written from it, with the map between them.
	pub fn new(parsed: Parsed, rendered: Rendered) -> Translation {
		let map = parsed.map_to(&rendered);
		Translation { parsed, rendered, map }
	}

	/// The parse of the input.
	pub fn parsed(&self) -> &Parsed {
		&self.parsed
	}

	/// The output.
	pub fn rendered(&self) -> &Rendered {
		&self.rendered
	}

	/// How positions in the input relate to positions in the output.
	pub fn map(&self) -> &SourceMap {
		&self.map
	}

	/// The parse, the output, and the map, for a caller that wants to keep them.
	pub fn into_parts(self) -> (Parsed, Rendered, SourceMap) {
		(self.parsed, self.rendered, self.map)
	}

	/// The translated text.
	pub fn text(&self) -> &str {
		&self.rendered.text
	}

	/// Every diagnostic: the parser's first, then the renderer's.
	pub fn diagnostics(&self) -> impl Iterator<Item = &Diagnostic> {
		self.parsed.diagnostics.iter().chain(&self.rendered.diagnostics)
	}

	/// True if the input parsed without any diagnostic and the output lost nothing. This is the only case in which the translation can be taken at face value.
	pub fn is_clean(&self) -> bool {
		self.diagnostics().next().is_none()
	}

	/// Maps an input offset to the output. See [`SourceMap::to_target`].
	pub fn to_target(&self, offset: usize, affinity: Affinity) -> Result<MappedOffset, OffsetOutOfRange> {
		self.map.to_target(offset, affinity)
	}

	/// Maps an output offset to the input. See [`SourceMap::to_source`].
	pub fn to_source(&self, offset: usize, affinity: Affinity) -> Result<MappedOffset, OffsetOutOfRange> {
		self.map.to_source(offset, affinity)
	}
}

/// Parses `input` as `notation`.
///
/// This never fails and never panics. Input that is incomplete, ambiguous, unsupported, or wrong still yields a tree, with [`Parsed::diagnostics`] saying which of those it was and where. A notation that this build leaves out (see the crate's features) is kept whole and reported as unsupported.
pub fn parse(input: &str, notation: Notation, options: &Options) -> Parsed {
	if input.len() > options.limits.max_input_bytes {
		return sink::too_long(input, notation, &options.limits);
	}
	match notation {
		#[cfg(feature = "latex")]
		Notation::Latex => latex::parse(input, options),
		#[cfg(feature = "mathml")]
		Notation::MathMl => mathml::parse(input, options),
		#[cfg(feature = "nemeth")]
		Notation::Nemeth => nemeth::parse(input, options),
		#[cfg(feature = "ueb")]
		Notation::Ueb => ueb::parse(input, options),
		#[cfg(feature = "asciimath")]
		Notation::AsciiMath => asciimath::parse(input, options),
		#[cfg(feature = "omml")]
		Notation::Omml => omml::parse(input, options),
		#[cfg(feature = "unicodemath")]
		Notation::UnicodeMath => unicodemath::parse(input, options),
		#[allow(unreachable_patterns, reason = "reached when a feature is off")]
		_ => sink::not_built(input, notation, &options.limits),
	}
}

/// Writes `tree` in `notation`.
///
/// This never fails and never panics. Whatever the target notation cannot express (or this crate cannot yet write) is left out of the text and listed in [`Rendered::diagnostics`].
///
/// A tree taller than [`Limits::max_tree_height`], which only a tree built by hand can be, is not written at all, and that is reported.
///
/// What was written is also read again, and anything that would be read as something different is reported. A notation that this build leaves out is written as nothing, and that is reported.
pub fn render(tree: &Node, notation: Notation, options: &Options) -> Rendered {
	// A tree built by hand can be taller than any parser builds. Measuring it, reading it back, and some of the writers' own passes recurse over it, so it is refused before any of them.
	let height = options.limits.max_tree_height();
	if tree.is_taller_than(height) {
		let mut writer = sink::Writer::new();
		let message = format!("this tree is more than {height} levels high, the limit, and was not written");
		writer.diag(DiagnosticCode::NestingTooDeep, tree.id, message);
		return writer.finish(notation);
	}
	type Read = fn(&str, &Options) -> Parsed;
	let (mut rendered, read): (Rendered, Option<Read>) = match notation {
		// These two compare what they wrote themselves.
		#[cfg(feature = "nemeth")]
		Notation::Nemeth => (nemeth::render(tree, options), None),
		#[cfg(feature = "ueb")]
		Notation::Ueb => (ueb::render(tree, options), None),
		#[cfg(feature = "latex")]
		Notation::Latex => (latex::render(tree, options), Some(latex::parse)),
		#[cfg(feature = "mathml")]
		Notation::MathMl => (mathml::render(tree, options), Some(mathml::parse)),
		#[cfg(feature = "asciimath")]
		Notation::AsciiMath => (asciimath::render(tree, options), Some(asciimath::parse)),
		#[cfg(feature = "omml")]
		Notation::Omml => (omml::render(tree, options), Some(omml::parse)),
		#[cfg(feature = "unicodemath")]
		Notation::UnicodeMath => (unicodemath::render(tree, options), Some(unicodemath::parse)),
		#[allow(unreachable_patterns, reason = "reached when a feature is off")]
		_ => (sink::not_built_render(tree, notation), None),
	};
	if let Some(read) = read {
		notations::read_back::read_back_print(tree, &mut rendered, options, read);
	}
	rendered
}

/// Parses `input` as `from` and writes it as `to`.
pub fn translate(input: &str, from: Notation, to: Notation, options: &Options) -> Translation {
	let parsed = parse(input, from, options);
	let rendered = parsed.render(to, options);
	Translation::new(parsed, rendered)
}

#[cfg(test)]
mod tests {
	use super::*;

	/// Run with the `omml` feature off: `cargo test --lib --no-default-features --features latex`.
	#[test]
	#[cfg(not(feature = "omml"))]
	fn a_notation_left_out_is_unsupported() {
		let options = Options::default();
		let parsed = parse("<m:oMath/>", Notation::Omml, &options);
		assert_eq!(parsed.diagnostics.len(), 1);
		assert_eq!(parsed.diagnostics[0].code.class(), diag::DiagnosticClass::Unsupported);
		assert!(parsed.diagnostics[0].message.contains("Office Math"));
		map::check_coverage(&parsed.segments, parsed.source.len()).unwrap();
		let rendered = parsed.render(Notation::Omml, &options);
		assert_eq!(rendered.text, "");
		assert_eq!(rendered.diagnostics[0].code.class(), diag::DiagnosticClass::Unsupported);
		let empty = parse("", Notation::Omml, &options);
		map::check_coverage(&empty.segments, 0).unwrap();
	}

	/// Built with each set of features in CI: the settings of a notation left out can still be named and set.
	#[test]
	fn every_option_type_can_be_named() {
		let mut options = Options::default();
		let _: &options::LatexOptions = &options.latex;
		let _: &options::MathMlOptions = &options.mathml;
		let _: &options::NemethOptions = &options.nemeth;
		let _: &options::UebOptions = &options.ueb;
		let _: &options::AsciiMathOptions = &options.asciimath;
		let _: &options::OmmlOptions = &options.omml;
		options.unicodemath = options::UnicodeMathOptions::default();
		assert_eq!(options.unicodemath.unclosed, Unclosed::Close);
	}

	#[test]
	fn notation_names_round_trip() {
		for n in Notation::ALL {
			assert_eq!(Notation::from_name(n.name()), Some(n));
			assert_eq!(Notation::from_name(&n.name().to_uppercase()), Some(n));
		}
		assert_eq!(Notation::from_name("troff"), None);
	}
}
