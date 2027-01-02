//! Tree to Office Math.
//!
//! The output is always a well-formed `<m:oMath>` that the schema of ECMA-376 allows, whatever state the tree is in. A part that is missing is written as an empty element, which Word shows as a dotted box to be filled in.
//!
//! A sum, an integral, and a function name are written as the structures that Word has for them, which hold what they apply to. The tree does not say how far that goes, and print does not show it. The writer ends it where [`Renderer::argument_end`] says, and where nothing follows uses the general structures instead, so that Word asks for nothing that the source did not.

use super::{ACCENTS, BLANK_PART, NAMESPACE, WORD_NAMESPACE};
use crate::{
	Notation, Options, Rendered,
	bars::{colons_lost_in_print, double_bars_lost_in_print, is_bar, is_function_base, lost_in_print},
	diag::{DiagnosticCode, quote},
	left::carriers,
	map::Part,
	modified::{bars, is_accent, large_operator, only_sign},
	sink::Writer,
	symbols::{
		ARC, ARC_UP, BAR, BLANK, BRACE_OVER, BRACE_UNDER, BRACKET_OVER, BRACKET_UNDER, COMMA, OperatorClass, PERIOD,
		RATIO, SLASH, SUCH_THAT, is_arrow, is_dash, is_function_name, is_integral, is_large_operator, operator_class,
	},
	tree::{Align, Column, Node, NodeId, NodeKind, are_aligned_equations, can_be_padded},
	words::{in_one_text, printed_spaces},
	xml::{self, escape},
};

/// How many sums and functions are put into one another. The tree has them side by side, so there can be any number.
const MAX_NESTED_ARGUMENTS: usize = 8;

pub(super) fn render(tree: &Node, options: &Options) -> Rendered {
	let mut r = Renderer {
		w: Writer::new(),
		max_height: options.limits.max_tree_height(),
		run: None,
		last: Last::Nothing,
		text_spaces: (false, false),
		one_text: (false, false),
		nested: 0,
	};
	let mut open = "<m:oMath".to_string();
	if options.omml.xmlns {
		open.push_str(&format!(" xmlns:m=\"{NAMESPACE}\""));
		let mut word = false;
		tree.walk(&mut |node| {
			word |= matches!(&node.kind, NodeKind::Unknown { notation: Notation::Omml, text } if xml::uses_prefix(text, "w"));
		});
		if word {
			open.push_str(&format!(" xmlns:w=\"{WORD_NAMESPACE}\""));
		}
	}
	open.push('>');
	r.w.push(&open, tree.id, Part::Open, "start tag");
	match tree.row_items() {
		Some(items) => r.items(items, 2),
		None => r.node(tree, 1),
	}
	r.end_run();
	r.w.push("</m:oMath>", tree.id, Part::Close, "end tag");
	colons_lost_in_print(tree, RATIO).into_iter().for_each(|diagnostic| r.w.diag_full(diagnostic));
	lost_in_print(tree).into_iter().for_each(|diagnostic| r.w.diag_full(diagnostic));
	double_bars_lost_in_print(tree).into_iter().for_each(|diagnostic| r.w.diag_full(diagnostic));
	r.w.finish(Notation::Omml)
}

/// What the characters of a run are.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Style {
	/// Signs, numerals, and letters.
	Math,
	/// A function name.
	Upright,
	/// A sign that does not join what is beside it.
	Literal,
	/// Words.
	Normal,
	/// A space, which Word keeps only if it is told to.
	Space,
}

impl Style {
	fn tags(self) -> &'static str {
		match self {
			Style::Math => "<m:r><m:t>",
			Style::Upright => "<m:r><m:rPr><m:sty m:val=\"p\"/></m:rPr><m:t>",
			Style::Literal => "<m:r><m:rPr><m:lit/></m:rPr><m:t>",
			Style::Normal => "<m:r><m:rPr><m:nor/></m:rPr><m:t xml:space=\"preserve\">",
			Style::Space => "<m:r><m:t xml:space=\"preserve\">",
		}
	}
}

/// What the text before this point, with no structure since, ends with.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Last {
	Nothing,
	Number,
	/// A comma after a numeral.
	Comma,
	Name,
	Words,
	/// A blank to be filled in.
	Blank,
	Other,
}

/// What can be written around an expression for something over or under it.
enum Mark<'t> {
	/// `<m:bar>`, for one bar.
	Bar(&'t Node),
	/// `<m:acc>`, with its character.
	Accent(&'t Node, &'static str),
	/// `<m:groupChr>`, with its character.
	Brace(&'t Node, &'t str),
	/// `<m:limLow>` or `<m:limUpp>`, for anything.
	Limit(&'t Node),
}

struct Renderer {
	w: Writer,
	max_height: usize,
	/// The run that is open, and the node written in it last.
	run: Option<(Style, NodeId)>,
	last: Last,
	/// Whether the item written next is text that needs a space before it and after it.
	text_spaces: (bool, bool),
	/// Whether the item that comes next is in one text with the one before it, and with the one after it.
	one_text: (bool, bool),
	/// How many arguments of sums and functions this is inside.
	nested: usize,
}

impl Renderer {
	// ----- markup -----

	fn end_run(&mut self) {
		if let Some((_, node)) = self.run.take() {
			self.w.push("</m:t></m:r>", node, Part::Extra, "end tag");
		}
	}

	/// Goes on in a run of the given style.
	fn begin_run(&mut self, style: Style, node: NodeId) {
		if !matches!(self.run, Some((open, _)) if open == style) {
			self.end_run();
			self.w.push(style.tags(), node, Part::Extra, "start tag");
		}
		self.run = Some((style, node));
	}

	/// Markup of a structure.
	fn tag(&mut self, text: &str, node: NodeId, part: Part) {
		self.end_run();
		self.last = Last::Nothing;
		self.w.push(text, node, part, if text.starts_with("</") { "end tag" } else { "start tag" });
	}

	fn space(&mut self, node: NodeId) {
		self.begin_run(Style::Space, node);
		self.w.push(" ", node, Part::Extra, "space");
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

	fn text(&mut self, style: Style, text: &str, node: NodeId, part: Part, label: &'static str) {
		let escaped = self.escaped(text, node);
		self.begin_run(style, node);
		self.w.push(&escaped, node, part, label);
	}

	/// A part of a structure: an element with a row in it.
	fn part(&mut self, name: &str, row: &Node, owner: NodeId, height: usize) {
		self.tag(&format!("<m:{name}>"), owner, Part::Extra);
		match row.row_items() {
			Some(items) => self.items(items, height + 1),
			None => self.node(row, height),
		}
		self.tag(&format!("</m:{name}>"), owner, Part::Extra);
	}

	/// A part that is there because the structure must have it. With `blank`, Word is not to ask for anything in it.
	fn empty_part(&mut self, name: &str, owner: NodeId, blank: bool) {
		self.tag(&format!("<m:{name}>"), owner, Part::Extra);
		if blank {
			self.begin_run(Style::Math, owner);
			self.w.push(BLANK_PART.encode_utf8(&mut [0; 4]), owner, Part::Extra, "blank");
		}
		self.tag(&format!("</m:{name}>"), owner, Part::Extra);
	}

	// ----- rows -----

	fn items(&mut self, items: &[Node], height: usize) {
		let carriers = carriers(items);
		let mut i = 0;
		// What has left scripts, or is applied to what follows, is an element of its own, and in no text with what comes after it.
		let mut from = 0;
		while i < items.len() {
			// Left scripts are written around what they belong to, the farthest on the outside.
			let at = carriers.get(i).copied().flatten().filter(|at| height + at - i < self.max_height).unwrap_or(i);
			let lefts = &items[i..at];
			for left in lefts {
				self.tag("<m:sPre>", left.id, Part::Open);
				if let NodeKind::Scripts { sub, sup, .. } = &left.kind {
					for (name, script) in [("sub", sub), ("sup", sup)] {
						match script {
							Some(script) => self.part(name, script, left.id, height + 1),
							None => self.empty_part(name, left.id, true),
						}
					}
				}
				self.tag("<m:e>", left.id, Part::Extra);
			}
			self.text_spaces = printed_spaces(items, at);
			let end = if lefts.is_empty() { self.argument_end(items, at, &carriers) } else { at + 1 };
			if lefts.is_empty() && end == at + 1 {
				self.one_text = in_one_text(&items[from..], at - from);
			} else {
				from = end;
			}
			if end > at + 1 {
				self.applied(&items[at], &items[at + 1..end], height);
			} else {
				self.node(&items[at], height + lefts.len());
			}
			for left in lefts.iter().rev() {
				self.tag("</m:e>", left.id, Part::Extra);
				self.tag("</m:sPre>", left.id, Part::Close);
			}
			i = end;
		}
	}

	/// Where in `items` what the sum or the function at `at` applies to ends, as far as Word is to know. That is the next position if it has nothing after it, or is neither.
	///
	/// A function applies to what follows it up to the next sign, and only to a group if that comes first. An integral applies to what follows up to a sign of comparison, and a sum or the like to what follows up to a sign such as `+` too.
	fn argument_end(&self, items: &[Node], at: usize, carriers: &[Option<usize>]) -> usize {
		let start = at + 1;
		let function = is_function_base(&items[at]);
		let sign = large_operator(&items[at]);
		if self.nested >= MAX_NESTED_ARGUMENTS || !(function || (sign.is_some() && nary(&items[at]).is_some())) {
			return start;
		}
		let integral = sign.is_some_and(is_integral);
		let mut end = start;
		while let Some(item) = items.get(end) {
			let first = end == start;
			let goes_on = match &item.kind {
				NodeKind::Operator(op) => match operator_class(op) {
					// A sign before the first term belongs to it.
					OperatorClass::Sign => integral || first,
					OperatorClass::Operation => !first && !function && op != BAR,
					OperatorClass::Prefix => !function,
					OperatorClass::Postfix => !first,
					OperatorClass::Ellipsis => first || !function,
					OperatorClass::Invisible => true,
					_ => false,
				},
				NodeKind::Text(_) | NodeKind::Unknown { .. } => first && !function,
				_ if function => !is_function_base(item) && large_operator(item).is_none(),
				_ => true,
			};
			if !goes_on {
				break;
			}
			end += 1;
			let group = |node: &Node| match &node.kind {
				NodeKind::Group { .. } => true,
				NodeKind::Scripts { base, .. } => matches!(base.kind, NodeKind::Group { .. }),
				_ => false,
			};
			if function && first && group(item) {
				break;
			}
		}
		// It does not end between a left script and what that belongs to, or with a sign that has nothing after it.
		while end > start
			&& (carriers.get(end - 1).copied().flatten().is_some_and(|carrier| carrier >= end)
				|| matches!(&items[end - 1].kind, NodeKind::Operator(op) if matches!(
					operator_class(op),
					OperatorClass::Sign | OperatorClass::Operation | OperatorClass::Invisible
				))) {
			end -= 1;
		}
		end
	}

	/// A sum or a function, `node`, with what it applies to.
	fn applied(&mut self, node: &Node, argument: &[Node], height: usize) {
		self.nested += 1;
		if let Some((sign, under, over, beside)) = nary(node) {
			let NodeKind::Operator(op) = &sign.kind else { return };
			let chr = self.escaped(op, sign.id);
			let place = if beside { "subSup" } else { "undOvr" };
			let hide = |name: &str, row: Option<&Node>| {
				if row.is_none() { format!("<m:{name}Hide m:val=\"1\"/>") } else { String::new() }
			};
			let head = format!(
				"<m:nary><m:naryPr><m:chr m:val=\"{chr}\"/><m:limLoc m:val=\"{place}\"/>{}{}</m:naryPr>",
				hide("sub", under),
				hide("sup", over)
			);
			self.tag(&head, sign.id, Part::Atom);
			for (name, row) in [("sub", under), ("sup", over)] {
				match row {
					Some(row) => self.part(name, row, node.id, height + 1),
					None => self.empty_part(name, node.id, false),
				}
			}
			self.tag("<m:e>", node.id, Part::Extra);
			self.items(argument, height);
			self.tag("</m:e>", node.id, Part::Extra);
			self.tag("</m:nary>", node.id, if node.id == sign.id { Part::Extra } else { Part::Close });
		} else {
			self.tag("<m:func>", node.id, Part::Extra);
			self.tag("<m:fName>", node.id, Part::Extra);
			self.node(node, height);
			self.tag("</m:fName>", node.id, Part::Extra);
			self.tag("<m:e>", node.id, Part::Extra);
			self.items(argument, height);
			self.tag("</m:e>", node.id, Part::Extra);
			self.tag("</m:func>", node.id, Part::Extra);
		}
		self.nested -= 1;
	}

	// ----- items -----

	fn node(&mut self, node: &Node, height: usize) {
		if height > self.max_height {
			let message = "this part of the tree is nested too deeply and was left out";
			self.w.diag(DiagnosticCode::NestingTooDeep, node.id, message);
			return;
		}
		let text_spaces = std::mem::take(&mut self.text_spaces);
		let one_text = std::mem::take(&mut self.one_text);
		let id = node.id;
		match &node.kind {
			NodeKind::Row(items) => self.items(items, height + 1),
			NodeKind::Number(text) => self.number(text, id),
			NodeKind::Identifier(text) => {
				let name = text.chars().nth(1).is_some();
				if name {
					if self.last == Last::Name {
						self.space(id);
					}
					self.text(Style::Upright, text, id, Part::Atom, "name");
					self.last = Last::Name;
					if !is_function_name(text) {
						let message = format!(
							"{text} is not a function name that this crate knows, and was written upright",
							text = quote(text)
						);
						self.w.diag(DiagnosticCode::UnknownName, id, message);
					}
				} else {
					self.text(Style::Math, text, id, Part::Atom, "letter");
					self.last = Last::Other;
				}
			}
			NodeKind::Text(text) => self.words(text, id, text_spaces, one_text),
			NodeKind::Operator(op) if op == SLASH && one_text.0 => {
				self.text(Style::Normal, op, id, Part::Atom, "operator");
			}
			NodeKind::Operator(text) => self.operator(text, id),
			NodeKind::Group { open, body, close } => {
				let mut head = "<m:d>".to_string();
				if (open.as_str(), close.as_deref()) != ("(", Some(")")) {
					let (open, close) = (self.escaped(open, id), self.escaped(close.as_deref().unwrap_or(""), id));
					head.push_str(&format!(
						"<m:dPr><m:begChr m:val=\"{}\"/><m:endChr m:val=\"{}\"/></m:dPr>",
						open.replace('"', "&quot;"),
						close.replace('"', "&quot;")
					));
				}
				self.tag(&head, id, Part::Open);
				self.part("e", body, id, height + 1);
				self.tag("</m:d>", id, Part::Close);
			}
			NodeKind::Fraction { numerator, denominator, .. }
			| NodeKind::Stack { upper: numerator, lower: denominator, .. } => {
				let line = matches!(node.kind, NodeKind::Fraction { .. });
				let head = if line { "<m:f>" } else { "<m:f><m:fPr><m:type m:val=\"noBar\"/></m:fPr>" };
				self.tag(head, id, Part::Open);
				self.part("num", numerator, id, height + 1);
				match denominator {
					Some(denominator) => self.part("den", denominator, id, height + 1),
					None => self.empty_part("den", id, false),
				}
				self.tag("</m:f>", id, Part::Close);
			}
			NodeKind::Table { rows, columns, .. } => self.table(rows, columns, id, height),
			NodeKind::Radical { index, radicand, .. } => {
				match index {
					Some(index) => {
						self.tag("<m:rad>", id, Part::Open);
						self.part("deg", index, id, height + 1);
					}
					None => {
						self.tag("<m:rad><m:radPr><m:degHide m:val=\"1\"/></m:radPr>", id, Part::Open);
						self.empty_part("deg", id, false);
					}
				}
				self.part("e", radicand, id, height + 1);
				self.tag("</m:rad>", id, Part::Close);
			}
			NodeKind::Scripts { base, sub, sup, .. } => {
				let name = match (sub, sup) {
					(Some(_), Some(_)) => "sSubSup",
					(Some(_), None) => "sSub",
					(None, Some(_)) => "sSup",
					(None, None) => return self.node(base, height + 1),
				};
				self.tag(&format!("<m:{name}>"), id, Part::Open);
				self.tag("<m:e>", id, Part::Extra);
				self.text_spaces = (text_spaces.0, false);
				self.base(base, height);
				self.tag("</m:e>", id, Part::Extra);
				for (name, script) in [("sub", sub), ("sup", sup)] {
					if let Some(script) = script {
						self.part(name, script, id, height + 1);
					}
				}
				self.tag(&format!("</m:{name}>"), id, Part::Close);
			}
			NodeKind::Modified { base, under, over, .. } => {
				let mut marks = marks(under, false);
				marks.extend(marks_over(over));
				// The last is the outermost.
				for (i, (mark, over)) in marks.iter().enumerate().rev() {
					self.open_mark(mark, *over, id, i + 1 == marks.len());
				}
				self.text_spaces = (text_spaces.0, false);
				self.base(base, height);
				for (i, (mark, over)) in marks.iter().enumerate() {
					self.close_mark(mark, *over, id, i + 1 == marks.len(), height);
				}
			}
			// What this crate does not read is written again as it was, made well formed, if it can be.
			NodeKind::Unknown { notation: Notation::Omml, text }
				if let Some(text) = xml::rewrite(text, xml::XML_ENTITIES, &["m", "w"]) =>
			{
				self.tag(&text, id, Part::Atom);
			}
			NodeKind::Unknown { notation, text } => {
				self.text(Style::Normal, text, id, Part::Atom, "unrecognized");
				self.last = Last::Words;
				let message =
					format!("{text} was not understood as {notation}; it is shown as written", text = quote(text));
				self.w.diag(DiagnosticCode::NotRepresentable, id, message);
			}
		}
	}

	/// Equations whose signs are lined up are an `<m:eqArr>`, which sets them with no gap there, and any other table is an `<m:m>`.
	fn table(&mut self, rows: &[Vec<Node>], columns: &[Column], id: NodeId, height: usize) {
		if columns.iter().any(|column| column.rule) {
			let message = "Office Math has no lines between the columns of a matrix; they were left out";
			self.w.diag(DiagnosticCode::NotRepresentable, id, message);
		}
		let ampersand = |cell: &Node| {
			let items = cell.row_items().unwrap_or_default();
			items.iter().any(|item| matches!(&item.kind, NodeKind::Operator(op) if op == "&"))
		};
		if are_aligned_equations(columns) && !rows.iter().flatten().any(ampersand) {
			self.tag("<m:eqArr>", id, Part::Open);
			for cells in rows {
				for (i, cell) in cells.iter().enumerate() {
					if i == 0 {
						self.tag("<m:e>", cell.id, Part::Open);
					} else {
						self.text(Style::Math, "&", cell.id, Part::Open, "column separator");
						self.last = Last::Nothing;
					}
					self.items(cell.row_items().unwrap_or_default(), height + 2);
				}
				self.tag("</m:e>", cells.first().map_or(id, |cell| cell.id), Part::Close);
			}
			self.tag("</m:eqArr>", id, Part::Close);
			return;
		}
		let mut head = "<m:m><m:mPr><m:mcs>".to_string();
		for group in columns.chunk_by(|a, b| a.align == b.align) {
			let align = match group[0].align {
				Align::Left => "left",
				Align::Center => "center",
				Align::Right => "right",
			};
			head.push_str(&format!(
				"<m:mc><m:mcPr><m:count m:val=\"{}\"/><m:mcJc m:val=\"{align}\"/></m:mcPr></m:mc>",
				group.len()
			));
		}
		head.push_str("</m:mcs></m:mPr>");
		self.tag(&head, id, Part::Open);
		let padded = can_be_padded(rows, columns.len());
		for cells in rows {
			self.tag("<m:mr>", id, Part::Extra);
			for cell in cells {
				self.tag("<m:e>", cell.id, Part::Open);
				self.items(cell.row_items().unwrap_or_default(), height + 2);
				self.tag("</m:e>", cell.id, Part::Close);
			}
			// Word has as many cells in every row.
			for _ in cells.len()..if padded { columns.len() } else { 0 } {
				self.empty_part("e", id, false);
			}
			self.tag("</m:mr>", id, Part::Extra);
		}
		self.tag("</m:m>", id, Part::Close);
	}

	/// What scripts or marks are on, which is in an `<m:e>` already.
	fn base(&mut self, base: &Node, height: usize) {
		if is_bar(base) {
			// "Evaluated at", which is as tall as what it follows.
			self.text(Style::Math, BAR, base.id, Part::Atom, "operator");
		} else {
			self.node(base, height + 1);
		}
	}

	fn number(&mut self, text: &str, id: NodeId) {
		// Word sets two numerals side by side as one.
		if matches!(self.last, Last::Number | Last::Comma) {
			self.space(id);
		}
		self.begin_run(Style::Math, id);
		if text.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'.' | b',')) {
			self.w.push_chars(text, id, "digit");
		} else {
			self.text(Style::Math, text, id, Part::Char(0), "digits");
		}
		self.last = Last::Number;
	}

	fn words(&mut self, text: &str, id: NodeId, spaces: (bool, bool), one_text: (bool, bool)) {
		if self.last == Last::Words && !one_text.0 {
			self.space(id);
		}
		self.begin_run(Style::Normal, id);
		if spaces.0 {
			self.w.push(" ", id, Part::Extra, "space");
		}
		for (i, c) in text.chars().enumerate() {
			let escaped = self.escaped(c.encode_utf8(&mut [0; 4]), id);
			self.w.push_text_char(i, c, &escaped, id);
		}
		if spaces.1 {
			self.w.push(" ", id, Part::Extra, "space");
		}
		self.last = Last::Words;
	}

	fn operator(&mut self, op: &str, id: NodeId) {
		let before = self.last;
		self.last = Last::Other;
		match op {
			// `|` is for pairs: it would be read as one of them.
			BAR => self.text(Style::Math, SUCH_THAT, id, Part::Atom, "operator"),
			BLANK => {
				if before == Last::Blank {
					self.space(id);
				}
				// Typed in Word, the character makes a subscript.
				self.text(Style::Literal, "___", id, Part::Atom, "blank");
				self.last = Last::Blank;
			}
			// Beside a digit it would be a decimal point.
			PERIOD => self.text(Style::Literal, op, id, Part::Atom, "operator"),
			COMMA => {
				self.text(Style::Math, op, id, Part::Atom, "operator");
				self.last = if before == Last::Number { Last::Comma } else { Last::Other };
			}
			// An operator would have a space on each side of it (22.1.2.58).
			_ if is_dash(op) => self.text(Style::Literal, op, id, Part::Atom, "dash"),
			_ => self.text(Style::Math, op, id, Part::Atom, "operator"),
		}
	}

	// ----- things over and under -----

	fn open_mark(&mut self, mark: &Mark, over: bool, owner: NodeId, outermost: bool) {
		let part = if outermost { Part::Open } else { Part::Extra };
		match mark {
			Mark::Bar(sign) => {
				self.tag("<m:bar>", owner, part);
				let place = if over { "top" } else { "bot" };
				self.tag(&format!("<m:barPr><m:pos m:val=\"{place}\"/></m:barPr>"), sign.id, Part::Atom);
			}
			Mark::Accent(sign, chr) => {
				self.tag("<m:acc>", owner, part);
				self.tag(&format!("<m:accPr><m:chr m:val=\"{chr}\"/></m:accPr>"), sign.id, Part::Atom);
			}
			Mark::Brace(sign, chr) => {
				self.tag("<m:groupChr>", owner, part);
				// The baseline is that of what the mark is on (22.1.2.119).
				let place =
					if over { "<m:pos m:val=\"top\"/><m:vertJc m:val=\"bot\"/>" } else { "<m:pos m:val=\"bot\"/>" };
				self.tag(&format!("<m:groupChrPr><m:chr m:val=\"{chr}\"/>{place}</m:groupChrPr>"), sign.id, Part::Atom);
			}
			Mark::Limit(_) => self.tag(if over { "<m:limUpp>" } else { "<m:limLow>" }, owner, part),
		}
		self.tag("<m:e>", owner, Part::Extra);
	}

	fn close_mark(&mut self, mark: &Mark, over: bool, owner: NodeId, outermost: bool, height: usize) {
		let part = if outermost { Part::Close } else { Part::Extra };
		self.tag("</m:e>", owner, Part::Extra);
		let end = match mark {
			Mark::Bar(_) => "</m:bar>",
			Mark::Accent(..) => "</m:acc>",
			Mark::Brace(..) => "</m:groupChr>",
			Mark::Limit(row) => {
				self.part("lim", row, owner, height + 1);
				if over { "</m:limUpp>" } else { "</m:limLow>" }
			}
		};
		self.tag(end, owner, part);
	}
}

/// The sign, what is under it or a subscript, and what is over it or a superscript, if `node` is a large operator that `<m:nary>` can write; and whether these are beside it.
fn nary(node: &Node) -> Option<(&Node, Option<&Node>, Option<&Node>, bool)> {
	let large = |node: &Node| matches!(&node.kind, NodeKind::Operator(op) if is_large_operator(op));
	match &node.kind {
		NodeKind::Operator(op) if large(node) => Some((node, None, None, is_integral(op))),
		NodeKind::Scripts { base, sub, sup, open: None } if large(base) => {
			Some((base, sub.as_deref(), sup.as_deref(), true))
		}
		NodeKind::Modified { base, under, over, open: None }
			if large(base) && !under.iter().chain(over).any(|row| is_accent(row)) =>
		{
			Some((base, under.as_deref(), over.as_deref(), false))
		}
		_ => None,
	}
}

fn marks_over(row: &Option<Box<Node>>) -> Vec<(Mark<'_>, bool)> {
	marks(row, true)
}

/// How to write what is over, or under, an expression, from the nearest out.
fn marks(row: &Option<Box<Node>>, over: bool) -> Vec<(Mark<'_>, bool)> {
	let Some(row) = row.as_deref() else { return Vec::new() };
	let items = row.row_items().unwrap_or_default();
	if bars(row).is_some() {
		return items.iter().map(|bar| (Mark::Bar(bar), over)).collect();
	}
	let mark = match (only_sign(row), items.first()) {
		(Some(op), Some(sign)) => {
			let accent = ACCENTS.iter().find(|(mark, _)| over && *mark == op);
			match (accent, op) {
				(Some((_, chr)), _) => Mark::Accent(sign, chr),
				(None, BRACE_OVER | BRACE_UNDER | BRACKET_OVER | BRACKET_UNDER) => Mark::Brace(sign, op),
				(None, ARC) => Mark::Brace(sign, "\u{23DC}"),
				(None, ARC_UP) => Mark::Brace(sign, "\u{23DD}"),
				(None, op) if is_arrow(op) => Mark::Brace(sign, op),
				_ => Mark::Limit(row),
			}
		}
		_ => Mark::Limit(row),
	};
	vec![(mark, over)]
}
