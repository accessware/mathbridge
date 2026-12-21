//! Diagnostics: what a parser or renderer wants the caller to know.
//!
//! Nothing in this crate fails on bad input. Parsing always yields a tree and rendering always yields text; a [`Diagnostic`] is how either one reports that the result is partial, uncertain, or lossy.
//!
//! Each diagnostic belongs to exactly one [`DiagnosticClass`], and the class is the part an interactive caller acts on:
//!
//! * [`Incomplete`](DiagnosticClass::Incomplete): more typing can fix it. Do not treat it as an error while the user is still entering the expression.
//! * [`Ambiguous`](DiagnosticClass::Ambiguous): there was more than one reading and one was chosen. The alternatives are listed.
//! * [`Unsupported`](DiagnosticClass::Unsupported): the input may well be valid, but this crate does not handle it. The translation is missing something, or will be read as something else ([`DiagnosticCode::ReadOtherwise`]).
//! * [`Malformed`](DiagnosticClass::Malformed): the input breaks a rule of its notation in a way that more typing at the end cannot repair.

use std::fmt;

use crate::{text::Span, tree::NodeId};

/// The four kinds of problem. See the [module docs](self).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[non_exhaustive]
pub enum DiagnosticClass {
	/// Something is missing that further input could supply.
	Incomplete,
	/// More than one reading was possible.
	Ambiguous,
	/// Recognised or plausible notation that this crate does not handle.
	Unsupported,
	/// The input breaks a rule of its notation.
	Malformed,
}

impl DiagnosticClass {
	/// A lower-case name: `incomplete`, `ambiguous`, `unsupported`, `malformed`.
	pub fn name(self) -> &'static str {
		match self {
			DiagnosticClass::Incomplete => "incomplete",
			DiagnosticClass::Ambiguous => "ambiguous",
			DiagnosticClass::Unsupported => "unsupported",
			DiagnosticClass::Malformed => "malformed",
		}
	}
}

impl fmt::Display for DiagnosticClass {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.write_str(self.name())
	}
}

/// What exactly was found. Every code belongs to one [`DiagnosticClass`].
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[non_exhaustive]
pub enum DiagnosticCode {
	// Incomplete
	/// A grouping delimiter was opened and not closed.
	UnclosedGroup,
	/// A fraction was started and not finished.
	UnclosedFraction,
	/// A radical was started and not terminated.
	UnclosedRadical,
	/// A superscript or subscript was enclosed, and the enclosing not finished.
	UnclosedScript,
	/// A LaTeX `{` or a MathML element was opened and not closed.
	UnclosedDelimiter,
	/// An operator or relation has nothing on a side where it needs something.
	MissingOperand,
	/// A fraction has an empty numerator, or nothing is above in a stack.
	MissingNumerator,
	/// A fraction has no denominator, or an empty one, or nothing is below in a stack.
	MissingDenominator,
	/// A radical has nothing under it.
	MissingRadicand,
	/// A radical index was announced but is empty.
	MissingIndex,
	/// A subscript or superscript was announced but is empty.
	MissingScript,
	/// Something over or under an expression was enclosed, or the expression was, and the enclosing not finished.
	UnclosedModified,
	/// Something over or under an expression was announced but is empty.
	MissingModifier,
	/// A subscript, a superscript, or something over or under an expression has nothing to attach to.
	MissingBase,
	/// The input ends in the middle of a symbol, command, tag, or indicator.
	PartialToken,

	// Ambiguous
	/// The same characters have more than one reading here.
	AmbiguousSymbol,
	/// A vertical bar is read as a single one, since nothing after it pairs with it, and may yet be the first of a pair whose partner is still to be typed.
	BarMayOpen,
	/// Unicode braille and ASCII braille in one input, with no encoding given. Each character is read as the braille it stands for, but print may have been meant.
	MixedBraille,

	// Unsupported
	/// What a renderer wrote here will be read as something other than what it was given: its own reader, reading the output, gets another tree. The output is the best this crate can write, and it is not faithful.
	ReadOtherwise,
	/// A construct this crate recognises but does not implement.
	UnsupportedConstruct,
	/// A name this crate has no meaning for, such as an unknown LaTeX command.
	UnknownName,
	/// A node cannot be written in the target notation by this crate.
	NotRepresentable,
	/// A space that carries meaning the tree cannot hold.
	SignificantSpace,
	/// Structures are nested more deeply than the configured limit. The notation may be perfectly good; this crate declines to follow it.
	NestingTooDeep,
	/// The input is longer than the configured limit.
	InputTooLong,

	// Malformed
	/// A closing delimiter or terminator with nothing open to close.
	UnmatchedClose,
	/// A token that cannot appear where it is.
	UnexpectedToken,
	/// A character that is not part of the notation at all.
	InvalidCharacter,
	/// Two superscripts, or two subscripts, on the same base.
	DoubleScript,
	/// An indicator the notation requires here is absent.
	MissingIndicator,
	/// An indicator that is redundant, misplaced, or at the wrong level.
	MisplacedIndicator,
	/// A space the notation requires here is absent.
	MissingSpace,
	/// The markup itself is broken (XML syntax, mismatched tags).
	Syntax,
	/// A construct has the wrong number of parts.
	WrongArity,
}

impl DiagnosticCode {
	/// Every code, in the order of their classes.
	pub const ALL: &[DiagnosticCode] = {
		use DiagnosticCode::*;
		&[
			UnclosedGroup,
			UnclosedFraction,
			UnclosedRadical,
			UnclosedScript,
			UnclosedDelimiter,
			MissingOperand,
			MissingNumerator,
			MissingDenominator,
			MissingRadicand,
			MissingIndex,
			MissingScript,
			UnclosedModified,
			MissingModifier,
			MissingBase,
			PartialToken,
			AmbiguousSymbol,
			BarMayOpen,
			MixedBraille,
			ReadOtherwise,
			UnsupportedConstruct,
			UnknownName,
			NotRepresentable,
			SignificantSpace,
			NestingTooDeep,
			InputTooLong,
			UnmatchedClose,
			UnexpectedToken,
			InvalidCharacter,
			DoubleScript,
			MissingIndicator,
			MisplacedIndicator,
			MissingSpace,
			Syntax,
			WrongArity,
		]
	};

	/// A lower-case name, such as `missing_denominator`. Names are stable: a code is not renamed.
	pub fn name(self) -> &'static str {
		use DiagnosticCode::*;
		match self {
			UnclosedGroup => "unclosed_group",
			UnclosedFraction => "unclosed_fraction",
			UnclosedRadical => "unclosed_radical",
			UnclosedScript => "unclosed_script",
			UnclosedDelimiter => "unclosed_delimiter",
			MissingOperand => "missing_operand",
			MissingNumerator => "missing_numerator",
			MissingDenominator => "missing_denominator",
			MissingRadicand => "missing_radicand",
			MissingIndex => "missing_index",
			MissingScript => "missing_script",
			UnclosedModified => "unclosed_modified",
			MissingModifier => "missing_modifier",
			MissingBase => "missing_base",
			PartialToken => "partial_token",
			AmbiguousSymbol => "ambiguous_symbol",
			BarMayOpen => "bar_may_open",
			MixedBraille => "mixed_braille",
			ReadOtherwise => "read_otherwise",
			UnsupportedConstruct => "unsupported_construct",
			UnknownName => "unknown_name",
			NotRepresentable => "not_representable",
			SignificantSpace => "significant_space",
			NestingTooDeep => "nesting_too_deep",
			InputTooLong => "input_too_long",
			UnmatchedClose => "unmatched_close",
			UnexpectedToken => "unexpected_token",
			InvalidCharacter => "invalid_character",
			DoubleScript => "double_script",
			MissingIndicator => "missing_indicator",
			MisplacedIndicator => "misplaced_indicator",
			MissingSpace => "missing_space",
			Syntax => "syntax",
			WrongArity => "wrong_arity",
		}
	}

	/// The class this code belongs to.
	pub fn class(self) -> DiagnosticClass {
		use DiagnosticCode::*;
		match self {
			UnclosedGroup | UnclosedFraction | UnclosedRadical | UnclosedScript | UnclosedDelimiter
			| MissingOperand | MissingNumerator | MissingDenominator | MissingRadicand | MissingIndex
			| MissingScript | MissingBase | UnclosedModified | MissingModifier | PartialToken => DiagnosticClass::Incomplete,
			AmbiguousSymbol | BarMayOpen | MixedBraille => DiagnosticClass::Ambiguous,
			ReadOtherwise | UnsupportedConstruct | UnknownName | NotRepresentable | SignificantSpace
			| NestingTooDeep | InputTooLong => DiagnosticClass::Unsupported,
			UnmatchedClose | UnexpectedToken | InvalidCharacter | DoubleScript | MissingIndicator
			| MisplacedIndicator | MissingSpace | Syntax | WrongArity => DiagnosticClass::Malformed,
		}
	}
}

impl fmt::Display for DiagnosticCode {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.write_str(self.name())
	}
}

/// One finding from a parser or a renderer.
#[derive(Clone, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub struct Diagnostic {
	/// What was found.
	pub code: DiagnosticCode,
	/// A sentence for people. The wording is not stable; match on `code`.
	pub message: String,
	/// Where in the **source** text, if known. Parsers always set this. For a renderer's finding it is the source span of the node concerned, which only exists if the tree came from parsing.
	pub span: Option<Span>,
	/// The tree node concerned, if any.
	pub node: Option<NodeId>,
	/// For [`DiagnosticClass::Ambiguous`]: the readings that were not chosen.
	pub alternatives: Vec<String>,
}

impl Diagnostic {
	/// A diagnostic at `span` with no node and no alternatives.
	pub fn new(code: DiagnosticCode, span: Span, message: impl Into<String>) -> Self {
		Diagnostic { code, message: message.into(), span: Some(span), node: None, alternatives: Vec::new() }
	}

	/// A diagnostic about a tree node whose source position is not known yet.
	pub fn for_node(code: DiagnosticCode, node: NodeId, message: impl Into<String>) -> Self {
		Diagnostic { code, message: message.into(), span: None, node: Some(node), alternatives: Vec::new() }
	}

	/// Attaches the node concerned.
	pub fn with_node(mut self, node: NodeId) -> Self {
		self.node = Some(node);
		self
	}

	/// Attaches the readings that were not chosen.
	pub fn with_alternatives(mut self, alternatives: &[&str]) -> Self {
		self.alternatives = alternatives.iter().map(|s| s.to_string()).collect();
		self
	}

	/// The class of this diagnostic.
	pub fn class(&self) -> DiagnosticClass {
		self.code.class()
	}
}

impl fmt::Display for Diagnostic {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "{}", self.class().name())?;
		if let Some(span) = self.span {
			write!(f, " at {span}")?;
		}
		write!(f, ": {}", self.message)?;
		if !self.alternatives.is_empty() {
			write!(f, " (other readings: {})", self.alternatives.join("; "))?;
		}
		Ok(())
	}
}

/// How many diagnostics one parse or render keeps. Hostile input could otherwise produce one per byte; past this the list just stops growing.
pub(crate) const MAX_DIAGNOSTICS: usize = 256;

/// Appends `d` unless the list is full.
pub(crate) fn push_capped(list: &mut Vec<Diagnostic>, d: Diagnostic) {
	if list.len() < MAX_DIAGNOSTICS {
		list.push(d);
	}
}

/// `text` in quotation marks, for a message. It is shown as it was written, but for characters that cannot be seen, which are named by their code points: a message is read by people, not by a compiler, so `\frac` keeps its one backslash.
pub(crate) fn quote(text: impl std::fmt::Display) -> String {
	let text = text.to_string();
	let mark = if text.contains('"') { '\'' } else { '"' };
	let mut out = String::from(mark);
	for c in text.chars() {
		match c {
			'\\' | '"' | '\'' => out.push(c),
			_ => out.extend(c.escape_debug()),
		}
	}
	out.push(mark);
	out
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn display_mentions_class_span_and_alternatives() {
		let d = Diagnostic::new(DiagnosticCode::AmbiguousSymbol, Span::new(2, 4), "read as equals")
			.with_alternatives(&["Greek kappa"]);
		assert_eq!(d.class(), DiagnosticClass::Ambiguous);
		assert_eq!(d.to_string(), "ambiguous at 2..4: read as equals (other readings: Greek kappa)");
	}

	#[test]
	fn cap_holds() {
		let mut v = Vec::new();
		for _ in 0..(MAX_DIAGNOSTICS + 10) {
			push_capped(&mut v, Diagnostic::new(DiagnosticCode::InvalidCharacter, Span::empty(0), "x"));
		}
		assert_eq!(v.len(), MAX_DIAGNOSTICS);
	}
}

#[cfg(test)]
mod name_tests {
	use super::DiagnosticCode::{self, *};

	/// The bindings send these names, so they are part of the API: change one only in a breaking release.
	#[test]
	fn every_code_has_its_name() {
		let pinned = [
			(UnclosedGroup, "unclosed_group"),
			(UnclosedFraction, "unclosed_fraction"),
			(UnclosedRadical, "unclosed_radical"),
			(UnclosedScript, "unclosed_script"),
			(UnclosedDelimiter, "unclosed_delimiter"),
			(MissingOperand, "missing_operand"),
			(MissingNumerator, "missing_numerator"),
			(MissingDenominator, "missing_denominator"),
			(MissingRadicand, "missing_radicand"),
			(MissingIndex, "missing_index"),
			(MissingScript, "missing_script"),
			(UnclosedModified, "unclosed_modified"),
			(MissingModifier, "missing_modifier"),
			(MissingBase, "missing_base"),
			(PartialToken, "partial_token"),
			(AmbiguousSymbol, "ambiguous_symbol"),
			(BarMayOpen, "bar_may_open"),
			(MixedBraille, "mixed_braille"),
			(ReadOtherwise, "read_otherwise"),
			(UnsupportedConstruct, "unsupported_construct"),
			(UnknownName, "unknown_name"),
			(NotRepresentable, "not_representable"),
			(SignificantSpace, "significant_space"),
			(NestingTooDeep, "nesting_too_deep"),
			(InputTooLong, "input_too_long"),
			(UnmatchedClose, "unmatched_close"),
			(UnexpectedToken, "unexpected_token"),
			(InvalidCharacter, "invalid_character"),
			(DoubleScript, "double_script"),
			(MissingIndicator, "missing_indicator"),
			(MisplacedIndicator, "misplaced_indicator"),
			(MissingSpace, "missing_space"),
			(Syntax, "syntax"),
			(WrongArity, "wrong_arity"),
		];
		assert_eq!(pinned.len(), DiagnosticCode::ALL.len());
		for ((code, name), &listed) in pinned.into_iter().zip(DiagnosticCode::ALL) {
			assert_eq!(code, listed);
			assert_eq!(code.name(), name);
			assert_eq!(code.to_string(), name);
		}
	}
}
