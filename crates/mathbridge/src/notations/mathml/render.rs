//! Tree to MathML.
//!
//! The output is always well-formed XML, whatever state the tree is in: a part that is missing is written as an empty `<mrow>`, because `<mfrac>` and the script elements require a fixed number of children. What was incomplete is in the diagnostics of the parse, not in broken markup.
//!
//! Characters are written as themselves (`−`, not `&minus;`), apart from the three that XML reserves.

use super::{NAMESPACE, parser::parallels_around};
use crate::{
	Notation, Options, Rendered,
	bars::{colons_lost_in_print, double_bars_lost_in_print, is_bar, lost_in_print},
	diag::{Diagnostic, DiagnosticCode, quote},
	left::carriers,
	map::Part,
	modified::bars,
	sink::Writer,
	symbols::{BAR, BLANK, RATIO, SLASH, SUCH_THAT, is_dash, is_function_name},
	tree::{Align, Column, Node, NodeId, NodeKind},
	words::{in_one_text, printed_spaces},
	xml::{self, escape},
};

pub(super) fn render(tree: &Node, options: &Options) -> Rendered {
	let mut r = Renderer {
		w: Writer::new(),
		max_height: options.limits.max_tree_height(),
		in_bars: false,
		text_spaces: (false, false),
		one_text: (false, false),
	};
	let open = if options.mathml.xmlns { format!("<math xmlns=\"{NAMESPACE}\">") } else { "<math>".to_string() };
	r.w.push(&open, tree.id, Part::Open, "start tag");
	match tree.row_items() {
		Some(items) => {
			r.items(items, 2, false);
		}
		None => r.node(tree, 1),
	}
	r.w.push("</math>", tree.id, Part::Close, "end tag");
	colons_lost_in_print(tree, RATIO).into_iter().for_each(|diagnostic| r.w.diag_full(diagnostic));
	lost_in_print(tree).into_iter().for_each(|diagnostic| r.w.diag_full(diagnostic));
	double_bars_lost_in_print(tree).into_iter().for_each(|diagnostic| r.w.diag_full(diagnostic));
	tree.walk(&mut |node| {
		for at in parallels_around(node.row_items().unwrap_or_default()) {
			let id = node.row_items().unwrap_or_default()[at].id;
			let message = "by where they stand, these signs for \"parallel to\" will be read as double vertical bars";
			r.w.diag_full(
				Diagnostic::for_node(DiagnosticCode::AmbiguousSymbol, id, message)
					.with_alternatives(&["the sign that was meant"]),
			);
		}
	});
	r.w.finish(Notation::MathMl)
}

struct Renderer {
	w: Writer,
	max_height: usize,
	/// What is written next stands directly between two vertical bars.
	in_bars: bool,
	/// Whether the item written next is text that needs a space before it and after it.
	text_spaces: (bool, bool),
	/// Whether the item that comes next is in one text with the one before it, and with the one after it.
	one_text: (bool, bool),
}

impl Renderer {
	fn tag(&mut self, text: &str, node: NodeId) {
		let label = if text.starts_with("</") { "end tag" } else { "start tag" };
		self.w.push(text, node, Part::Extra, label);
	}

	/// `text` as it can stand in XML, which has no control characters. One that is left out is reported.
	fn escaped(&mut self, text: &str, node: NodeId) -> String {
		let mut out = String::with_capacity(text.len());
		if escape(text, &mut out) {
			let message = "a control character cannot be written in XML; U+FFFD was written for it";
			self.w.diag(DiagnosticCode::NotRepresentable, node, message);
		}
		out
	}

	/// A token element holding `text`.
	fn token(&mut self, name: &str, text: &str, node: NodeId, part: Part, label: &'static str) {
		self.tag(&format!("<{name}>"), node);
		let escaped = self.escaped(text, node);
		self.w.push(&escaped, node, part, label);
		self.tag(&format!("</{name}>"), node);
	}

	/// Writes a row as exactly one element: its only item if it has one, otherwise an `<mrow>`.
	fn argument(&mut self, row: &Node, height: usize) {
		match row.row_items() {
			Some([only]) if !matches!(only.kind, NodeKind::Row(_)) && height < self.max_height => {
				self.node(only, height + 1);
			}
			Some(items) => {
				self.tag("<mrow>", row.id);
				self.items(items, height + 1, false);
				self.tag("</mrow>", row.id);
			}
			None => self.node(row, height),
		}
	}

	fn items(&mut self, items: &[Node], height: usize, in_bars: bool) {
		let carriers = carriers(items);
		let mut i = 0;
		// What has left scripts is an element of its own, and in no text with what comes after it.
		let mut from = 0;
		while i < items.len() {
			// Left scripts are written with what they belong to, the farthest on the outside.
			let at = carriers.get(i).copied().flatten().filter(|at| height + at - i < self.max_height).unwrap_or(i);
			let lefts = &items[i..at];
			for left in lefts {
				self.w.push("<mmultiscripts>", left.id, Part::Open, "start tag");
			}
			self.in_bars = in_bars;
			self.text_spaces = printed_spaces(items, at);
			if lefts.is_empty() {
				self.one_text = in_one_text(&items[from..], at - from);
			} else {
				from = at + 1;
			}
			self.node(&items[at], height + lefts.len());
			for left in lefts.iter().rev() {
				self.tag("<mprescripts/>", left.id);
				if let NodeKind::Scripts { sub, sup, .. } = &left.kind {
					for script in [sub, sup] {
						match script {
							Some(script) => self.argument(script, height + 1),
							None => self.tag("<none/>", left.id),
						}
					}
				}
				self.w.push("</mmultiscripts>", left.id, Part::Close, "end tag");
			}
			i = at + 1;
		}
		self.in_bars = false;
	}

	fn node(&mut self, node: &Node, height: usize) {
		if height > self.max_height {
			let message = "this part of the tree is nested too deeply and was left out".to_string();
			self.w.diag(DiagnosticCode::NestingTooDeep, node.id, message);
			return;
		}
		let in_bars = std::mem::take(&mut self.in_bars);
		let text_spaces = std::mem::take(&mut self.text_spaces);
		let one_text = std::mem::take(&mut self.one_text);
		match &node.kind {
			NodeKind::Row(items) => {
				self.tag("<mrow>", node.id);
				self.items(items, height + 1, false);
				self.tag("</mrow>", node.id);
			}
			NodeKind::Number(text) => {
				// A numeral that was not understood may have anything in it, even a character that XML does not allow.
				if text.contains(['<', '>', '&']) || escape(text, &mut String::new()) {
					self.token("mn", text, node.id, Part::Char(0), "digits");
				} else {
					self.tag("<mn>", node.id);
					self.w.push_chars(text, node.id, "digit");
					self.tag("</mn>", node.id);
				}
			}
			NodeKind::Identifier(text) => self.token("mi", text, node.id, Part::Atom, "letter"),
			NodeKind::Text(text) => {
				// White space at either end of the element is ignored, and a no-break space is not white space to MathML (MathML 3, section 2.1.7). A function name in `<mtext>` is read as one unless it says it is upright words.
				let tag =
					if is_function_name(text) && !one_text.1 { "<mtext mathvariant=\"normal\">" } else { "<mtext>" };
				if !one_text.0 {
					self.tag(tag, node.id);
				}
				if text_spaces.0 {
					self.w.push("\u{00A0}", node.id, Part::Extra, "space");
				}
				for (i, c) in text.chars().enumerate() {
					let escaped = self.escaped(c.encode_utf8(&mut [0; 4]), node.id);
					self.w.push_text_char(i, c, &escaped, node.id);
				}
				if text_spaces.1 {
					self.w.push("\u{00A0}", node.id, Part::Extra, "space");
				}
				if !one_text.1 {
					self.tag("</mtext>", node.id);
				}
			}
			NodeKind::Operator(op) if op == SLASH && one_text.0 => self.w.push("/", node.id, Part::Atom, "operator"),
			// `|` is for pairs: it would be read as one of them.
			NodeKind::Operator(text) if text == BAR => {
				self.token("mo", SUCH_THAT, node.id, Part::Atom, "operator");
			}
			NodeKind::Operator(text) if text == BLANK => self.token("mtext", "___", node.id, Part::Atom, "blank"),
			// An operator would have a space on each side of it.
			NodeKind::Operator(text) if is_dash(text) => self.token("mtext", text, node.id, Part::Atom, "dash"),
			NodeKind::Operator(text) => self.token("mo", text, node.id, Part::Atom, "operator"),
			NodeKind::Group { open, body, close } => {
				// The `<mrow>` keeps the group one element, as the MathML specification recommends for fenced expressions.
				self.tag("<mrow>", node.id);
				self.token("mo", open, node.id, Part::Open, "left delimiter");
				match body.row_items() {
					Some(items) => {
						self.items(items, height + 2, open == BAR);
					}
					None => self.node(body, height + 1),
				}
				if let Some(close) = close {
					self.token("mo", close, node.id, Part::Close, "right delimiter");
				}
				self.tag("</mrow>", node.id);
			}
			NodeKind::Fraction { numerator, denominator, .. }
			| NodeKind::Stack { upper: numerator, lower: denominator, .. } => {
				let line = matches!(node.kind, NodeKind::Fraction { .. });
				let start = if line { "<mfrac>" } else { "<mfrac linethickness=\"0\">" };
				self.w.push(start, node.id, Part::Open, "start tag");
				self.argument(numerator, height + 1);
				match denominator {
					Some(denominator) => self.argument(denominator, height + 1),
					None => self.placeholder(node.id),
				}
				self.w.push("</mfrac>", node.id, Part::Close, "end tag");
			}
			NodeKind::Table { rows, columns, .. } => self.table(node, rows, columns, height),
			NodeKind::Radical { index: None, radicand, .. } => {
				// `<msqrt>` treats its children as one row.
				self.w.push("<msqrt>", node.id, Part::Open, "start tag");
				match radicand.row_items() {
					Some(items) => {
						self.items(items, height + 2, false);
					}
					None => self.node(radicand, height + 1),
				}
				self.w.push("</msqrt>", node.id, Part::Close, "end tag");
			}
			NodeKind::Radical { index: Some(index), radicand, .. } => {
				// The radicand comes first in `<mroot>`, the index second.
				self.w.push("<mroot>", node.id, Part::Open, "start tag");
				self.argument(radicand, height + 1);
				self.argument(index, height + 1);
				self.w.push("</mroot>", node.id, Part::Close, "end tag");
			}
			NodeKind::Scripts { base, sub, sup, .. } => {
				let name = match (sub, sup) {
					(Some(_), Some(_)) => "msubsup",
					(Some(_), None) => "msub",
					(None, Some(_)) => "msup",
					(None, None) => {
						self.node(base, height + 1);
						return;
					}
				};
				self.w.push(&format!("<{name}>"), node.id, Part::Open, "start tag");
				// A base that is a row is an argument like the others; any other base is one element already.
				if is_bar(base) && !in_bars {
					// "Evaluated at", which is as tall as what it follows.
					self.token("mo", BAR, base.id, Part::Atom, "operator");
				} else {
					self.text_spaces = (text_spaces.0, false);
					self.node(base, height + 1);
				}
				for script in [sub, sup].into_iter().flatten() {
					self.argument(script, height + 1);
				}
				self.w.push(&format!("</{name}>"), node.id, Part::Close, "end tag");
			}
			NodeKind::Modified { base, under, over, .. } => {
				// A double bar is a bar over a bar.
				fn farther(row: &Option<Box<Node>>) -> &[Node] {
					match row.as_deref().and_then(bars) {
						Some(2..) => row.as_deref().and_then(Node::row_items).unwrap_or_default(),
						_ => &[],
					}
				}
				let (unders, overs) = (farther(under), farther(over));
				for _ in overs.iter().skip(1) {
					self.tag("<mover>", node.id);
				}
				for _ in unders.iter().skip(1) {
					self.tag("<munder>", node.id);
				}
				let name = match (under, over) {
					(Some(_), Some(_)) => "munderover",
					(Some(_), None) => "munder",
					_ => "mover",
				};
				self.w.push(&format!("<{name}>"), node.id, Part::Open, "start tag");
				self.text_spaces = (text_spaces.0, false);
				self.node(base, height + 1);
				for (row, bars) in [(under, unders), (over, overs)] {
					match bars.first() {
						Some(bar) => self.node(bar, height + 1),
						None => row.iter().for_each(|row| self.argument(row, height + 1)),
					}
				}
				self.w.push(&format!("</{name}>"), node.id, Part::Close, "end tag");
				for (bars, end) in [(unders, "</munder>"), (overs, "</mover>")] {
					for bar in bars.iter().skip(1) {
						self.node(bar, height + 1);
						self.tag(end, node.id);
					}
				}
			}
			// What this crate does not read is written again as it was, made well formed, if it can be: in the default namespace, with its attributes quoted.
			NodeKind::Unknown { notation: Notation::MathMl, text }
				if let Some(text) = xml::rewrite(text, super::ENTITIES, &[]) =>
			{
				self.w.push(&text, node.id, Part::Atom, "unrecognized");
			}
			NodeKind::Unknown { notation, text } => {
				// What could not be read is shown as it was written, in the element MathML provides for reporting errors.
				// Which notation it is in, so that it can be read as that again. `data-` attributes are MathML Core's own.
				let open = match notation {
					Notation::MathMl => "<merror>".to_string(),
					_ => format!("<merror data-notation=\"{}\">", notation.name()),
				};
				self.tag(&open, node.id);
				self.token("mtext", text, node.id, Part::Atom, "unrecognized");
				self.tag("</merror>", node.id);
				let message = format!(
					"{text} was not understood as {notation}; it is shown as written inside <merror>",
					text = quote(text)
				);
				self.w.diag(DiagnosticCode::NotRepresentable, node.id, message);
			}
		}
	}

	/// An `<mtable>`. What a cell holds is one row, as what `<msqrt>` does is.
	fn table(&mut self, node: &Node, rows: &[Vec<Node>], columns: &[Column], height: usize) {
		let mut start = "<mtable".to_string();
		if columns.iter().any(|column| column.align != Align::Center) {
			let names: Vec<&str> = columns.iter().map(|column| super::align_name(column.align)).collect();
			start.push_str(&format!(" columnalign=\"{}\"", names.join(" ")));
		}
		if columns.iter().any(|column| column.rule) {
			let between = &columns[..columns.len() - 1];
			let lines: Vec<&str> = between.iter().map(|column| if column.rule { "solid" } else { "none" }).collect();
			start.push_str(&format!(" columnlines=\"{}\"", lines.join(" ")));
		}
		start.push('>');
		self.w.push(&start, node.id, Part::Open, "start tag");
		for cells in rows {
			self.tag("<mtr>", node.id);
			for cell in cells {
				self.w.push("<mtd>", cell.id, Part::Open, "start tag");
				match cell.row_items() {
					Some(items) => self.items(items, height + 2, false),
					None => self.node(cell, height + 1),
				}
				self.w.push("</mtd>", cell.id, Part::Close, "end tag");
			}
			self.tag("</mtr>", node.id);
		}
		self.w.push("</mtable>", node.id, Part::Close, "end tag");
	}

	/// An empty `<mrow>` where a required child does not exist.
	fn placeholder(&mut self, node: NodeId) {
		self.tag("<mrow>", node);
		self.tag("</mrow>", node);
	}
}
