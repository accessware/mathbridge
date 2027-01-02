//! Plain-text reports about a parse or a translation.
//!
//! Everything here is written one item per line with words, not layout, so that it reads well with a screen reader or on a braille display. Positions are counted in characters (Unicode scalar values), which for braille are cells; the library itself counts in UTF-8 bytes.

use std::{collections::HashMap, fmt::Write};

use mathbridge::{
	Notation, Parsed, Rendered, Translation,
	braille::{BrailleEncoding, unicode_to_ascii},
	diag::{Diagnostic, DiagnosticClass},
	map::{MapKind, Segment},
	text::{Affinity, OffsetUnit, Span, convert_offset},
	tree::{Node, NodeId, NodeKind},
};

/// A byte offset in `text` as a character position.
pub fn char_offset(text: &str, offset: usize) -> usize {
	convert_offset(text, offset, OffsetUnit::Utf8, OffsetUnit::Scalar).unwrap_or_else(|| text.chars().count())
}

/// A character position in `text` as a byte offset, if it is in range.
pub fn byte_offset(text: &str, position: usize) -> Option<usize> {
	convert_offset(text, position, OffsetUnit::Scalar, OffsetUnit::Utf8)
}

fn char_span(text: &str, span: Span) -> String {
	format!("{}..{}", char_offset(text, span.start), char_offset(text, span.end))
}

/// Where each character of a text begins, so that many byte offsets can be made character positions without counting from the start each time.
struct Chars(Vec<usize>);

impl Chars {
	fn new(text: &str) -> Self {
		Chars(text.char_indices().map(|(i, _)| i).collect())
	}

	/// The character position of byte `offset`.
	fn at(&self, offset: usize) -> usize {
		self.0.partition_point(|&start| start < offset)
	}

	fn span(&self, span: Span) -> String {
		format!("{}..{}", self.at(span.start), self.at(span.end))
	}
}

/// `text` in quotation marks, with control characters made visible.
fn quoted(text: &str) -> String {
	let mut out = String::from("\"");
	for c in text.chars() {
		match c {
			'\n' => out.push_str("\\n"),
			'\t' => out.push_str("\\t"),
			'\r' => out.push_str("\\r"),
			c if c.is_control() => write!(out, "\\u{{{:x}}}", c as u32).unwrap_or(()),
			c => out.push(c),
		}
	}
	out.push('"');
	out
}

/// One line for a diagnostic. Diagnostics from rendering have no position of their own; they are placed at the source text of the node they are about.
pub fn diagnostic(d: &Diagnostic, parsed: &Parsed) -> String {
	let span = d.span.or_else(|| d.node.and_then(|id| parsed.span_of(id)));
	let mut line = d.class().name().to_string();
	if let Some(span) = span {
		write!(line, " at {}", char_span(parsed.source(), span)).unwrap_or(());
	}
	write!(line, ": {}", d.message).unwrap_or(());
	if !d.alternatives.is_empty() {
		write!(line, " (other readings: {})", d.alternatives.join("; ")).unwrap_or(());
	}
	line
}

/// A few words on the state of things: `complete`, or the classes of the diagnostics present.
pub fn status<'a>(diagnostics: impl Iterator<Item = &'a Diagnostic>) -> String {
	let mut present: Vec<DiagnosticClass> = Vec::new();
	for d in diagnostics {
		if !present.contains(&d.class()) {
			present.push(d.class());
		}
	}
	if present.is_empty() {
		return "complete".to_string();
	}
	present.iter().map(|c| c.name()).collect::<Vec<_>>().join(", ")
}

/// `text` after a label: on lines of its own if it has several, since the rows of a matrix in braille have to be under each other.
pub fn after_label(text: &str) -> String {
	if text.contains('\n') { format!("\n{text}") } else { format!(" {text}") }
}

/// `label: text`, and for Unicode braille the same cells as ASCII braille.
pub fn text_lines(notation: Notation, text: &str) -> String {
	let mut out = format!("{notation}:{}\n", after_label(text));
	let braille = matches!(notation, Notation::Nemeth | Notation::Ueb);
	if braille && !text.is_empty() && BrailleEncoding::detect(text) == BrailleEncoding::Unicode {
		writeln!(out, "{notation} as ASCII braille:{}", after_label(&unicode_to_ascii(text))).unwrap_or(());
	}
	out
}

fn kinds(tree: &Node) -> HashMap<NodeId, &'static str> {
	let mut kinds = HashMap::new();
	tree.walk(&mut |node| {
		let name = match node.kind {
			NodeKind::Row(_) => "row",
			NodeKind::Number(_) => "number",
			NodeKind::Identifier(_) => "identifier",
			NodeKind::Text(_) => "text",
			NodeKind::Operator(_) => "operator",
			NodeKind::Group { .. } => "group",
			NodeKind::Fraction { .. } => "fraction",
			NodeKind::Stack { .. } => "stack",
			NodeKind::Table { .. } => "table",
			NodeKind::Radical { .. } => "radical",
			NodeKind::Scripts { .. } => "scripts",
			NodeKind::Modified { .. } => "modified",
			NodeKind::Unknown { .. } => "unknown",
			_ => "other",
		};
		kinds.insert(node.id, name);
	});
	kinds
}

fn segment_line(text: &str, chars: &Chars, segment: &Segment, kinds: &HashMap<NodeId, &'static str>) -> String {
	let piece = segment.span.slice(text).unwrap_or("");
	let kind = kinds.get(&segment.node).copied().unwrap_or("node");
	format!(
		"{} {}: {}, {} of {kind} {}",
		chars.span(segment.span),
		quoted(piece),
		segment.label,
		segment.part,
		segment.node.index()
	)
}

/// The tree, the diagnostics, and the segments of a parse.
pub fn parsed(parsed: &Parsed) -> String {
	let mut out = String::new();
	out.push_str(&text_lines(parsed.notation, parsed.source()));
	writeln!(out, "status: {}", status(parsed.diagnostics.iter())).unwrap_or(());
	out.push_str("\ntree:\n");
	for line in parsed.tree().pretty().lines() {
		writeln!(out, "  {line}").unwrap_or(());
	}
	writeln!(out, "\ntree on one line: {}", parsed.tree()).unwrap_or(());
	out.push_str(&diagnostics("diagnostics from reading", parsed.diagnostics.iter(), parsed));
	out.push_str("\nsegments (positions in characters):\n");
	let kinds = kinds(parsed.tree());
	let chars = Chars::new(parsed.source());
	for segment in parsed.segments() {
		writeln!(out, "  {}", segment_line(parsed.source(), &chars, segment, &kinds)).unwrap_or(());
	}
	out
}

/// A headed list of diagnostics, or a line saying there are none.
pub fn diagnostics<'a>(heading: &str, list: impl Iterator<Item = &'a Diagnostic>, parsed: &Parsed) -> String {
	let lines: Vec<String> = list.map(|d| diagnostic(d, parsed)).collect();
	if lines.is_empty() {
		return format!("\n{heading}: none\n");
	}
	let mut out = format!("\n{heading}:\n");
	for line in lines {
		writeln!(out, "  {line}").unwrap_or(());
	}
	out
}

/// The translation and how its text corresponds to the source text.
pub fn translation(t: &Translation) -> String {
	let mut out = String::new();
	out.push_str(&text_lines(t.rendered().notation, t.rendered().text()));
	out.push_str(&diagnostics("diagnostics from writing", t.rendered().diagnostics.iter(), t.parsed()));
	out.push_str(&correspondence(t));
	out.push_str(&cursors(t));
	out
}

fn correspondence(t: &Translation) -> String {
	let source = &t.parsed().source();
	let target = &t.rendered().text();
	let kinds = kinds(t.parsed().tree());
	let (source_chars, target_chars) = (Chars::new(source), Chars::new(target));
	let mut out =
		format!("\ncorrespondence, {} to {} (positions in characters):\n", t.parsed().notation, t.rendered().notation);
	for (segment, counterpart) in t.map().source_segments() {
		let from = format!("{} {}", source_chars.span(segment.span), quoted(segment.span.slice(source).unwrap_or("")));
		let kind = kinds.get(&segment.node).copied().unwrap_or("node");
		match counterpart {
			Some(c) => writeln!(
				out,
				"  {from} is {} {} ({} of {kind} {})",
				target_chars.span(c.span),
				quoted(c.span.slice(target).unwrap_or("")),
				segment.part,
				segment.node.index()
			),
			None => writeln!(out, "  {from} has no counterpart ({})", segment.label),
		}
		.unwrap_or(());
	}
	let unmatched: Vec<&Segment> = t.map().target_segments().filter(|(_, c)| c.is_none()).map(|(s, _)| s).collect();
	if !unmatched.is_empty() {
		writeln!(out, "\nonly in the {}:", t.rendered().notation).unwrap_or(());
		for segment in unmatched {
			let piece = quoted(segment.span.slice(target).unwrap_or(""));
			writeln!(out, "  {} {piece} ({})", target_chars.span(segment.span), segment.label).unwrap_or(());
		}
	}
	out
}

fn kind_name(kind: MapKind) -> &'static str {
	match kind {
		MapKind::Exact => "exact",
		MapKind::Interior => "inside a symbol",
		MapKind::Snapped => "moved to the nearest mapped text",
		MapKind::Unmapped => "nothing corresponds",
		_ => "another kind of match",
	}
}

/// Where a cursor at byte `offset` of the source is in the translation, for one affinity.
pub fn cursor(t: &Translation, offset: usize, affinity: Affinity) -> String {
	cursor_in(t, offset, affinity, &Chars::new(t.rendered().text()))
}

/// [`cursor`], with the characters of the translation found already.
fn cursor_in(t: &Translation, offset: usize, affinity: Affinity, target: &Chars) -> String {
	match t.to_target(offset, affinity) {
		Ok(mapped) => format!("{} ({})", target.at(mapped.offset), kind_name(mapped.kind)),
		Err(e) => e.to_string(),
	}
}

fn cursors(t: &Translation) -> String {
	let source = &t.parsed().source();
	let mut out = String::from(
		"\ncursor positions (source, then target for a cursor attached to the character before it, then after it):\n",
	);
	let target = Chars::new(t.rendered().text());
	let boundaries = source.char_indices().map(|(i, _)| i).chain([source.len()]);
	for (position, offset) in boundaries.enumerate() {
		let before = cursor_in(t, offset, Affinity::Before, &target);
		let after = cursor_in(t, offset, Affinity::After, &target);
		if before == after {
			writeln!(out, "  {position} is {before}").unwrap_or(());
		} else {
			writeln!(out, "  {position} is {before}, or {after}").unwrap_or(());
		}
	}
	out
}

/// The current state of an editing session in a few lines.
pub fn summary(parsed: &Parsed, rendered: &Rendered) -> String {
	let mut out = String::new();
	out.push_str(&text_lines(parsed.notation, parsed.source()));
	out.push_str(&text_lines(rendered.notation, rendered.text()));
	let all = parsed.diagnostics.iter().chain(&rendered.diagnostics);
	writeln!(out, "status: {}", status(all.clone())).unwrap_or(());
	for d in all {
		writeln!(out, "  {}", diagnostic(d, parsed)).unwrap_or(());
	}
	out
}

#[cfg(test)]
mod tests {
	use super::*;

	/// The table gives what counting from the start gives, for every offset, on characters of one to four bytes.
	#[test]
	fn character_positions_agree_with_counting() {
		let text = "a\u{e9}\u{2800}\u{1d465}+\u{3b1}";
		let chars = Chars::new(text);
		for offset in (0..=text.len()).filter(|&offset| text.is_char_boundary(offset)) {
			assert_eq!(chars.at(offset), char_offset(text, offset), "{offset}");
		}
	}
}
