//! MathML to tree.
//!
//! Recursive descent over the tokens from [`xml::tokenize`]. MathML nests explicitly, so the tree mostly falls out of the element structure. Two things do not:
//!
//! * `<mrow>` has no printed form. Its children join the row they are in, unless the `<mrow>` is an argument (a numerator, a script, ...), where it marks the argument's extent.
//! * MathML has no element for a parenthesised group. Delimiters are plain `<mo>` elements, and [`Delimiters::pair`] pairs them within each row so that the tree matches what the other notations produce.
//!
//! Markup that is broken or cut off never stops the parser: an element with no end tag is closed where its parent ends or where the input does, and is reported.

use std::collections::HashSet;

use crate::{
	Notation, Options, Parsed,
	bars::{ends_operand, settle, settle_colons},
	characters::{self, script_char},
	delimiters::{Delimiters, content_end},
	diag::{Diagnostic, DiagnosticCode, quote},
	faces::{self, Variant},
	letters,
	map::Part,
	modified::{Modifiers, modify},
	quotes::settle_quotes,
	sink::Sink,
	symbols::{
		BLANK, DEGREE, DOUBLE_BAR, ELLIPSIS, INFINITY, MACRON, MINUS, OperatorClass, PARALLEL, PERCENT, PRIME,
		QUESTION, RING, canonical_operator, is_function_name, is_sign_identifier, operator_class, prime_count,
		single_char,
	},
	text::Span,
	tree::{Align, Column, Node, NodeId, NodeKind, fit_columns},
	words::tidy,
	xml::{self, End, Token},
};

pub(super) fn parse(input: &str, options: &Options) -> Parsed {
	let mut sink = Sink::new(input, Notation::MathMl, &options.limits);
	let root_id = sink.fresh();
	let mut parser = Parser {
		text: input,
		tokens: xml::tokenize(input),
		pos: 0,
		sink,
		open: Vec::new(),
		delimiters: Delimiters::default(),
		variants: Vec::new(),
		name_texts: HashSet::new(),
		loose: HashSet::new(),
	};
	let (arguments, _) = parser.children(root_id, 0);
	let items = arguments.into_iter().flat_map(|a| a.items).collect();
	let items = parser.pair(items, 0, false);
	let mut root = parser.sink.node_with(root_id, NodeKind::Row(items), Span::new(0, input.len()));
	let mut doubtful = Vec::new();
	settle(&mut root, false, &mut doubtful, &|id| parser.sink.span(id));
	settle_colons(&mut root, false, &HashSet::new(), &mut doubtful, &|id| parser.sink.span(id));
	doubtful.into_iter().for_each(|diagnostic| parser.sink.diag_full(diagnostic));
	settle_quotes(&mut root, &mut parser.sink);
	parser.delimiters.report_unpaired(&mut parser.sink, &root);
	parser.sink.finish(root)
}

/// What one child element contributes: usually one node, several for an `<mrow>`, none for an empty token element.
struct Argument {
	items: Vec<Node>,
	span: Span,
	/// It is the `<mprescripts/>` of an `<mmultiscripts>`.
	divides: bool,
	/// What of a table it is, if it is part of one.
	table: Option<TablePart>,
}

/// A part of an `<mtable>`.
enum TablePart {
	/// A cell, whose row is the one item, and where in its column it says it is.
	Cell(Option<Align>),
	/// A row, whose cells are the items, with the same for each.
	Row(Vec<Option<Align>>),
}

/// MathML elements this crate recognises but does not handle.
const UNSUPPORTED: &[&str] = &[
	"ms",
	"mglyph",
	"mfenced",
	"menclose",
	"merror",
	"mprescripts",
	"none",
	"mtr",
	"mlabeledtr",
	"mtd",
	"maction",
	"annotation",
	"annotation-xml",
];

/// Elements that only say how what is in them looks, or where it goes, which is not notation: what is in them is read as if they were not there.
const LAYOUT: &[&str] = &["mstyle", "mpadded", "semantics"];

/// Elements that print nothing: space, and what is laid out but not shown. They are passed over.
const NOTHING: &[&str] = &["mspace", "mphantom"];

/// What the `columnalign` among `attributes` says of each column. `None` for a value it does not have.
fn align_list(attributes: &str) -> Vec<Option<Align>> {
	let name =
		|word: &str| [Align::Left, Align::Center, Align::Right].into_iter().find(|a| super::align_name(*a) == word);
	xml::attribute(attributes, "columnalign").map_or(Vec::new(), |list| list.split_whitespace().map(name).collect())
}

struct Parser<'a> {
	text: &'a str,
	tokens: Vec<(Token<'a>, Span)>,
	pos: usize,
	sink: Sink<'a>,
	/// The names of the elements that are open, outermost first.
	open: Vec<&'a str>,
	delimiters: Delimiters,
	/// The `mathvariant` of each `<mstyle>` that is open and has one, outermost first: the letters in it are in that face.
	variants: Vec<&'a str>,
	/// `<mtext>` elements that hold only a function name and no `mathvariant`: see [`Parser::names_in_text`].
	name_texts: HashSet<NodeId>,
	/// The scripts that script characters such as `²` are at the beginning of their element, which are on nothing yet: see [`Parser::scripts_here`].
	loose: HashSet<NodeId>,
}

impl<'a> Parser<'a> {
	/// The offset of the token about to be read.
	fn offset(&self) -> usize {
		xml::offset(&self.tokens, self.pos, self.text)
	}

	fn unknown(&mut self, span: Span, code: DiagnosticCode, message: String) -> Argument {
		let text = self.text[span.start..span.end].to_string();
		let node = self.sink.node(NodeKind::Unknown { notation: Notation::MathMl, text }, span);
		self.sink.seg(span, node.id, Part::Atom, "unrecognized");
		self.sink.diag_full(Diagnostic::new(code, span, message).with_node(node.id));
		Argument { items: vec![node], span, divides: false, table: None }
	}

	/// Pairs the delimiters in a row, as [`Delimiters::pair`] does.
	fn pair(&mut self, mut items: Vec<Node>, depth: usize, in_mrow: bool) -> Vec<Node> {
		parallels_as_bars(&mut items);
		let items = self.delimiters.pair(&mut self.sink, items, depth, in_mrow);
		self.degrees(items, depth)
	}

	/// [`Parser::degrees_here`] for `items` and for what is in the groups among them, which pairing the delimiters made after their content was read.
	fn degrees(&mut self, items: Vec<Node>, depth: usize) -> Vec<Node> {
		let items = items
			.into_iter()
			.map(|mut item| {
				if let NodeKind::Group { body, .. } = &mut item.kind
					&& let NodeKind::Row(inner) = &mut body.kind
				{
					let inner_items = std::mem::take(inner);
					*inner = self.degrees(inner_items, depth + 1);
					// A superscript in it can have made it taller, and what comes after the group asks how tall it is.
					self.sink.measure(body);
					self.sink.measure(&item);
				}
				item
			})
			.collect();
		let items = self.names_in_text(items);
		let items = self.sink.marks_here(items, depth);
		self.scripts_here(items, depth)
	}

	/// A script character in a row, as in `<mi>x</mi><mo>²</mo>`, is a script on what comes before it. Those side by side are one script, as in `<mo>⁻</mo><mo>¹</mo>`.
	fn scripts_here(&mut self, items: Vec<Node>, depth: usize) -> Vec<Node> {
		if self.loose.is_empty() || !items.iter().any(|item| self.loose.contains(&item.id)) {
			return items;
		}
		let mut out: Vec<Node> = Vec::with_capacity(items.len());
		// The side of the script character that the item before is or ends in.
		let mut before = None;
		for item in items {
			if !self.loose.contains(&item.id) {
				before = None;
				out.push(item);
				continue;
			}
			let Node { id, kind: NodeKind::Scripts { base, sub, sup, open } } = item else {
				out.push(item);
				continue;
			};
			let last = if sup.is_some() { Some(true) } else { Some(false) };
			let goes_on = before == last && (sub.is_none() || sup.is_none());
			before = last;
			let superscript = last == Some(true);
			if goes_on
				&& let Some(Node { id: whole, kind: NodeKind::Scripts { sub: under, sup: over, .. } }) = out.last_mut()
				&& let Some(row) = if superscript { over } else { under }
				&& let NodeKind::Row(_) = row.kind
			{
				let more = sub.or(sup).map_or(Vec::new(), |more| match more.kind {
					NodeKind::Row(more) => more,
					_ => vec![*more],
				});
				let end = self.sink.span(id).end;
				let own = std::mem::replace(&mut **row, Node { id, kind: NodeKind::Row(Vec::new()) });
				**row = self.sink.extend_row(own, more, end);
				let whole = *whole;
				self.sink.lengthen(whole, end);
				continue;
			}
			if let Some(mut node) = out.pop_if(|base| characters::bears_script(base) && self.sink.can_wrap(base, depth))
			{
				for (row, superscript) in [(sub, false), (sup, true)] {
					if let Some(row) = row {
						node = self.sink.script_on(Some(node), *row, superscript, depth);
					}
				}
				out.push(node);
			} else {
				out.push(Node { id, kind: NodeKind::Scripts { base, sub, sup, open } });
			}
		}
		out
	}

	/// `items`, which are all there is in a script, with what script characters stand for in place of those that are on nothing, as in `<msup><mi>x</mi><mo>²</mo></msup>`.
	fn in_script(&mut self, items: Vec<Node>) -> Vec<Node> {
		let mut out = Vec::with_capacity(items.len());
		for item in items {
			match item.kind {
				NodeKind::Scripts { base, sub, sup, .. }
					if self.loose.contains(&item.id) && base.row_items().is_some_and(<[Node]>::is_empty) =>
				{
					for row in [sub, sup].into_iter().flatten() {
						if let NodeKind::Row(more) = row.kind {
							out.extend(more);
						}
					}
				}
				kind => out.push(Node { id: item.id, kind }),
			}
		}
		out
	}

	/// What the characters in `units` are, some of which are scripts or fractions. `before` is what is before them in the same element. The first of them has the id `id`, if there is one.
	fn notation(
		&mut self,
		units: &[(Span, char)],
		mut id: Option<NodeId>,
		before: Option<Node>,
		depth: usize,
	) -> Vec<Node> {
		let mut items: Vec<Node> = before.into_iter().collect();
		let mut rest = units;
		while let [(span, c), ..] = rest {
			if let Some((_, superscript)) = script_char(*c) {
				let run = characters::script_run(rest.iter().map(|unit| unit.1));
				let row = self.sink.script_row(&rest[..run], id.take());
				let base = items.pop_if(|base| characters::bears_script(base) && self.sink.can_wrap(base, depth));
				let first = base.is_none() && items.is_empty();
				let node = self.sink.script_on(base, row, superscript, depth);
				if first {
					self.loose.insert(node.id);
				}
				items.push(node);
				rest = &rest[run..];
				continue;
			}
			let own = id.take().unwrap_or_else(|| self.sink.fresh());
			if let Some(node) = self.sink.fraction_char(Some(own), *c, *span, depth) {
				items.push(node);
				rest = &rest[1..];
				continue;
			}
			let alike = |test: fn(char) -> bool| rest.iter().take_while(|unit| test(unit.1)).count();
			let digits = alike(|c| c.is_ascii_digit());
			let letters = alike(|c| c.is_alphabetic() && !characters::is_notation(c));
			let len = digits.max(letters).max(1);
			let whole = span.cover(rest[len - 1].0);
			let text: String = rest[..len].iter().map(|unit| unit.1).collect();
			let kind = if digits > 0 {
				for (unit, k) in rest[..len].iter().zip(0..) {
					self.sink.seg(unit.0, own, Part::Char(k), "digit");
				}
				NodeKind::Number(text)
			} else {
				self.sink.seg(whole, own, Part::Atom, "text");
				if letters > 0 { NodeKind::Identifier(text) } else { sign_kind(&text) }
			};
			items.push(self.sink.node_with(own, kind, whole));
			rest = &rest[len..];
		}
		items
	}

	/// A function name in `<mtext>`, as in `<mtext>sin</mtext><mi>x</mi>`, is one, as converters write it, except `min` and `sec` after a number with nothing after them to apply to: `5 min` is minutes, and `2 sec x` is a secant. With a `mathvariant`, it is words.
	fn names_in_text(&mut self, mut items: Vec<Node>) -> Vec<Node> {
		if self.name_texts.is_empty() {
			return items;
		}
		for i in 0..items.len() {
			let after_number = i > 0 && matches!(items[i - 1].kind, NodeKind::Number(_));
			let operand_after =
				items.get(i + 1).is_some_and(|next| !matches!(next.kind, NodeKind::Operator(_) | NodeKind::Text(_)));
			// The name, or the base of the scripts on it.
			let text: &mut Node = if matches!(items[i].kind, NodeKind::Scripts { .. }) {
				match &mut items[i].kind {
					NodeKind::Scripts { base, .. } => base,
					_ => continue,
				}
			} else {
				&mut items[i]
			};
			if let NodeKind::Text(name) = &mut text.kind
				&& self.name_texts.contains(&text.id)
				&& !(after_number && matches!(name.as_str(), "min" | "sec") && !operand_after)
			{
				let name = std::mem::take(name);
				text.kind = NodeKind::Identifier(name);
			}
		}
		items
	}

	/// Reads child elements until the end tag of the innermost open element, the end tag of one further out, or the end of the input. Text between them is attributed to `owner`.
	fn children(&mut self, owner: NodeId, depth: usize) -> (Vec<Argument>, End) {
		let mut arguments = Vec::new();
		loop {
			let Some(&(token, span)) = self.tokens.get(self.pos) else { return (arguments, End::Input) };
			match token {
				Token::Text(text) => {
					self.pos += 1;
					if text.trim().is_empty() {
						self.sink.seg(span, owner, Part::Extra, "white space");
					} else {
						let message = "text must be inside a token element such as <mi>, <mn>, or <mo>".to_string();
						arguments.push(self.unknown(span, DiagnosticCode::UnexpectedToken, message));
					}
				}
				Token::Ignorable => {
					self.pos += 1;
					self.sink.seg(span, owner, Part::Extra, "comment");
				}
				Token::CData => {
					self.pos += 1;
					let message = "a CDATA section is not supported".to_string();
					arguments.push(self.unknown(span, DiagnosticCode::UnsupportedConstruct, message));
				}
				Token::Partial => {
					self.pos += 1;
					let message = "this markup is cut off by the end of the input".to_string();
					arguments.push(self.unknown(span, DiagnosticCode::PartialToken, message));
				}
				Token::Stray => {
					self.pos += 1;
					let message = "this is not a complete tag; a `<` in text is written &lt;".to_string();
					arguments.push(self.unknown(span, DiagnosticCode::Syntax, message));
				}
				Token::End { name } => {
					if self.open.last() == Some(&name) {
						self.pos += 1;
						return (arguments, End::Tag(span));
					}
					if self.open.contains(&name) {
						return (arguments, End::Implied);
					}
					self.pos += 1;
					self.sink.seg(span, owner, Part::Extra, "end tag");
					self.sink.diag(DiagnosticCode::Syntax, span, format!("</{name}> matches no open element"));
				}
				Token::Start { .. } => arguments.push(self.element(owner, depth)),
			}
		}
	}

	/// Reads the children of the element whose start tag was just consumed.
	fn children_of(
		&mut self,
		name: &'a str,
		self_closing: bool,
		start: Span,
		owner: NodeId,
		depth: usize,
	) -> (Vec<Argument>, End) {
		if self_closing {
			return (Vec::new(), End::Tag(Span::empty(start.end)));
		}
		self.open.push(name);
		let result = self.children(owner, depth + 1);
		self.open.pop();
		result
	}

	/// Records how an element ended and returns whether it counts as closed.
	fn end(&mut self, end: End, id: NodeId, part: Part, start: Span, name: &str, report: bool) -> bool {
		end.record(&mut self.sink, id, part, start, name, report)
	}

	/// Reads the element whose start tag is the current token.
	fn element(&mut self, owner: NodeId, depth: usize) -> Argument {
		let Some(&(Token::Start { name, attributes, self_closing }, start)) = self.tokens.get(self.pos) else {
			// Only called at a start tag.
			return Argument { items: Vec::new(), span: Span::empty(self.offset()), divides: false, table: None };
		};
		let local = xml::local_name(name);
		// What is in a table and is neither a row nor a cell is what a cell holds, and as deep as that.
		let held =
			(self.is_in(&["mtable"]) && !matches!(local, "mtr" | "mtd")) || (self.is_in(&["mtr"]) && local != "mtd");
		let depth = depth + usize::from(held);
		match local {
			_ if NOTHING.contains(&local) => {
				let span = self.skip_span();
				self.sink.seg(span, owner, Part::Extra, "markup that prints nothing");
				Argument { items: Vec::new(), span, divides: false, table: None }
			}
			// What `<semantics>` says of the expression in other forms.
			"annotation" | "annotation-xml"
				if self.open.last().is_some_and(|open| xml::local_name(open) == "semantics") =>
			{
				let span = self.skip_span();
				self.sink.seg(span, owner, Part::Extra, "annotation");
				Argument { items: Vec::new(), span, divides: false, table: None }
			}
			_ if local == "math" || local == "mrow" || LAYOUT.contains(&local) => {
				if depth >= self.sink.max_depth() {
					return self.skip_element(
						DiagnosticCode::NestingTooDeep,
						"this is nested too deeply to be read".to_string(),
					);
				}
				self.pos += 1;
				// `<math>` wraps the whole expression; `<mrow>` is invisible.
				let (open, close) =
					if local == "math" { (Part::Open, Part::Close) } else { (Part::Extra, Part::Extra) };
				self.sink.seg(start, owner, open, "start tag");
				let variant = if local == "mstyle" { xml::attribute(attributes, "mathvariant") } else { None };
				self.variants.extend(variant);
				let (arguments, end) = self.children_of(name, self_closing, start, owner, depth);
				if variant.is_some() {
					self.variants.pop();
				}
				self.end(end, owner, close, start, name, true);
				let items = arguments.into_iter().flat_map(|a| a.items).collect();
				let items = self.pair(items, depth, local == "mrow");
				Argument { items, span: Span::new(start.start, self.offset()), divides: false, table: None }
			}
			"mn" | "mi" | "mo" | "mtext" => {
				self.token_element(local, name, attributes, self_closing, start, owner, depth)
			}
			"mfrac" | "msqrt" | "mroot" | "msub" | "msup" | "msubsup" | "munder" | "mover" | "munderover" => {
				if depth >= self.sink.max_depth() {
					return self.skip_element(
						DiagnosticCode::NestingTooDeep,
						"this is nested too deeply to be read".to_string(),
					);
				}
				let mut stacked = false;
				if local == "mfrac" {
					// Without its line `<mfrac>` is one thing over another, and with a slanted one it is different notation.
					let no_line = xml::attribute(attributes, "linethickness").is_some_and(is_zero_length);
					let bevelled = xml::attribute(attributes, "bevelled").is_some_and(|v| v.trim() == "true");
					stacked = no_line && !bevelled;
					if bevelled {
						let message = "an <mfrac> with a slanted line is not supported".to_string();
						return self.skip_element(DiagnosticCode::UnsupportedConstruct, message);
					}
				}
				self.pos += 1;
				let from = self.sink.mark();
				let id = self.sink.fresh();
				self.sink.seg(start, id, Part::Open, "start tag");
				let (arguments, end) = self.children_of(name, self_closing, start, id, depth);
				let has_flag = matches!(local, "mfrac" | "msqrt" | "mroot");
				let closed = self.end(end, id, Part::Close, start, name, !has_flag);
				let span = Span::new(start.start, self.offset());
				let node = match self.layout(local, from, id, arguments, closed, start, span, depth) {
					Node { id, kind: NodeKind::Fraction { numerator: upper, denominator: lower, closed } }
						if stacked =>
					{
						Node { id, kind: NodeKind::Stack { upper, lower, closed } }
					}
					node => node,
				};
				// Marks on a base that has marks can take more than the two levels of a construct.
				let node = self.sink.item(node, depth);
				Argument { items: vec![node], span, divides: false, table: None }
			}
			"none" | "mprescripts" if self.open.last().is_some_and(|open| xml::local_name(open) == "mmultiscripts") => {
				self.pos += 1;
				self.sink.seg(start, owner, Part::Extra, "start tag");
				let (arguments, end) = self.children_of(name, self_closing, start, owner, depth);
				self.end(end, owner, Part::Extra, start, name, true);
				let items = arguments.into_iter().flat_map(|a| a.items).collect();
				Argument {
					items,
					span: Span::new(start.start, self.offset()),
					divides: local == "mprescripts",
					table: None,
				}
			}
			"mmultiscripts" => {
				if depth >= self.sink.max_depth() {
					return self.skip_element(
						DiagnosticCode::NestingTooDeep,
						"this is nested too deeply to be read".to_string(),
					);
				}
				self.pos += 1;
				let from = self.sink.mark();
				let id = self.sink.fresh();
				self.sink.seg(start, id, Part::Open, "start tag");
				let (arguments, end) = self.children_of(name, self_closing, start, id, depth);
				self.end(end, id, Part::Close, start, name, true);
				let span = Span::new(start.start, self.offset());
				let items = self.multiscripts(from, id, owner, arguments, start, span, depth);
				Argument { items, span, divides: false, table: None }
			}
			"mtable" => self.table(name, attributes, self_closing, start, depth),
			"mtr" if self.is_in(&["mtable"]) => self.table_row(name, attributes, self_closing, start, owner, depth),
			"mtd" if self.is_in(&["mtable", "mtr"]) => self.table_cell(name, attributes, self_closing, start, depth),
			"merror" => self.error_element(attributes),
			_ if UNSUPPORTED.contains(&local) => self
				.skip_element(DiagnosticCode::UnsupportedConstruct, format!("the element <{name}> is not supported")),
			_ => {
				self.skip_element(DiagnosticCode::UnknownName, format!("<{name}> is not a Presentation MathML element"))
			}
		}
	}

	/// True if the innermost open element is one of `names`.
	fn is_in(&self, names: &[&str]) -> bool {
		self.open.last().is_some_and(|open| names.contains(&xml::local_name(open)))
	}

	/// Reads the children of a part of a table whose start tag was just consumed. Unlike [`Parser::children_of`] this does not count the part as a construct: a table is one, with all its rows and cells.
	fn children_in_table(
		&mut self,
		name: &'a str,
		self_closing: bool,
		start: Span,
		owner: NodeId,
		depth: usize,
	) -> (Vec<Argument>, End) {
		if self_closing {
			return (Vec::new(), End::Tag(Span::empty(start.end)));
		}
		self.open.push(name);
		let result = self.children(owner, depth);
		self.open.pop();
		result
	}

	/// `<mtable>`. Something in it that is not a row is one, and something in a row that is not a cell is one, as MathML 2 had it.
	fn table(&mut self, name: &'a str, attributes: &str, self_closing: bool, start: Span, depth: usize) -> Argument {
		if depth >= self.sink.max_depth() {
			return self
				.skip_element(DiagnosticCode::NestingTooDeep, "this is nested too deeply to be read".to_string());
		}
		self.pos += 1;
		let id = self.sink.fresh();
		self.sink.seg(start, id, Part::Open, "start tag");
		let (arguments, end) = self.children_in_table(name, self_closing, start, id, depth);
		let closed = self.end(end, id, Part::Close, start, name, false);
		let span = Span::new(start.start, self.offset());

		let mut rows: Vec<Vec<Node>> = Vec::new();
		// Where each column is, by the first cell in it that has anything in it, and by the first of all.
		let mut aligns: Vec<(bool, Option<Align>)> = Vec::new();
		for argument in arguments {
			let (mut cells, own) = match argument {
				Argument { items, table: Some(TablePart::Row(own)), .. } => (items, own),
				cell => {
					let (cell, own) = self.cell_of(cell);
					(vec![cell], vec![own])
				}
			};
			if cells.is_empty() {
				cells.push(self.sink.empty_row(span.end));
			}
			for (i, (cell, own)) in cells.iter().zip(own).enumerate() {
				let found = (!cell.is_empty_row(), own);
				match aligns.get_mut(i) {
					None => aligns.push(found),
					Some(known) if !known.0 && found.0 => *known = found,
					Some(_) => {}
				}
			}
			rows.push(cells);
		}
		if rows.is_empty() {
			rows.push(vec![self.sink.empty_row(start.end.min(span.end))]);
		}
		let width = rows.iter().map(Vec::len).max().unwrap_or(0);
		// The last of each list goes for all the columns after it.
		let all: Vec<Option<Align>> = align_list(attributes);
		let lines: Vec<&str> =
			xml::attribute(attributes, "columnlines").map_or(Vec::new(), |lines| lines.split_whitespace().collect());
		let columns = (0..width)
			.map(|i| {
				let own = aligns.get(i).and_then(|(_, own)| *own);
				let align = own.or_else(|| all.get(i).or(all.last()).copied().flatten());
				let rule = lines.get(i).or(lines.last()).is_some_and(|line| *line != "none");
				let column = Column::new(align.unwrap_or_default());
				if rule { column.with_rule() } else { column }
			})
			.collect();
		let columns = fit_columns(&rows, columns);
		let node = self.sink.node_with(id, NodeKind::Table { rows, columns, closed }, span);
		let node = self.sink.item(node, depth);
		Argument { items: vec![node], span, divides: false, table: None }
	}

	/// `<mtr>`, a row of the table `owner`.
	fn table_row(
		&mut self,
		name: &'a str,
		attributes: &str,
		self_closing: bool,
		start: Span,
		owner: NodeId,
		depth: usize,
	) -> Argument {
		self.pos += 1;
		self.sink.seg(start, owner, Part::Extra, "start tag");
		let (arguments, end) = self.children_in_table(name, self_closing, start, owner, depth);
		self.end(end, owner, Part::Extra, start, name, true);
		let all = align_list(attributes);
		let mut items = Vec::with_capacity(arguments.len());
		let mut aligns = Vec::with_capacity(arguments.len());
		for (i, argument) in arguments.into_iter().enumerate() {
			let (cell, own) = self.cell_of(argument);
			items.push(cell);
			aligns.push(own.or_else(|| all.get(i).or(all.last()).copied().flatten()));
		}
		let span = Span::new(start.start, self.offset());
		Argument { items, span, divides: false, table: Some(TablePart::Row(aligns)) }
	}

	/// `<mtd>`, a cell.
	fn table_cell(
		&mut self,
		name: &'a str,
		attributes: &str,
		self_closing: bool,
		start: Span,
		depth: usize,
	) -> Argument {
		self.pos += 1;
		let id = self.sink.fresh();
		self.sink.seg(start, id, Part::Open, "start tag");
		let (arguments, end) = self.children_in_table(name, self_closing, start, id, depth + 1);
		self.end(end, id, Part::Close, start, name, true);
		let span = Span::new(start.start, self.offset());
		if ["rowspan", "columnspan"]
			.iter()
			.any(|name| xml::attribute(attributes, name).is_some_and(|value| value.trim() != "1"))
		{
			let message = "a cell that takes up several rows or columns is not supported; it was read as taking up one";
			self.sink.diag_full(Diagnostic::new(DiagnosticCode::UnsupportedConstruct, start, message).with_node(id));
		}
		let items = arguments.into_iter().flat_map(|a| a.items).collect();
		let items = self.pair(items, depth + 1, false);
		let cell = self.sink.node_with(id, NodeKind::Row(items), span);
		let own = align_list(attributes).first().copied().flatten();
		Argument { items: vec![cell], span, divides: false, table: Some(TablePart::Cell(own)) }
	}

	/// The cell that `argument` is, or that it makes if it is anything else, and where in its column it is.
	fn cell_of(&mut self, argument: Argument) -> (Node, Option<Align>) {
		match argument {
			Argument { mut items, table: Some(TablePart::Cell(own)), .. } if items.len() == 1 => (items.remove(0), own),
			Argument { items, span, .. } => (self.sink.node(NodeKind::Row(items), span), None),
		}
	}

	/// Builds the items of an `<mmultiscripts>` from its children: the base with the scripts on its right, and before it those on its left.
	#[allow(clippy::too_many_arguments)]
	fn multiscripts(
		&mut self,
		from: usize,
		id: NodeId,
		owner: NodeId,
		arguments: Vec<Argument>,
		start: Span,
		span: Span,
		depth: usize,
	) -> Vec<Node> {
		let end = span.end;
		let mut arguments = arguments.into_iter().peekable();
		let base = arguments.next_if(|argument| !argument.divides);
		let mut sides: [Vec<Argument>; 2] = [Vec::new(), Vec::new()];
		let mut side = 0;
		for argument in arguments {
			if argument.divides && side == 0 {
				side = 1;
				if argument.items.is_empty() {
					continue;
				}
				// It is left open, most likely, and these are the scripts that were to come after it.
				let message = "<mprescripts> is always empty; what is in it was read as the scripts after it";
				self.sink.diag(DiagnosticCode::WrongArity, argument.span, message);
				for item in argument.items {
					let span = self.sink.span(item.id);
					sides[side].push(Argument { items: vec![item], span, divides: false, table: None });
				}
			} else {
				sides[side].push(argument);
			}
		}
		let has_base = base.is_some();
		if !has_base || sides.iter().any(|side| side.len() % 2 != 0) {
			let message = "<mmultiscripts> takes a base, and then pairs of a subscript and a superscript";
			self.sink.diag(DiagnosticCode::WrongArity, start, message.to_string());
		}
		let [right, left] = sides;
		// The tags belong to the first node there is.
		let mut free = Some(id);
		let mut base = base.map_or(Vec::new(), |base| base.items);
		for (sub, sup) in self.script_pairs(right) {
			let inner = match base.len() {
				1 => base.remove(0),
				_ => {
					let at = base.first().map_or(Span::empty(start.end.min(end)), |first| self.sink.span(first.id));
					let end = content_end(&self.sink, &base, at.end);
					self.sink.node(NodeKind::Row(base), Span::new(at.start, end.max(at.start)))
				}
			};
			let id = free.take().unwrap_or_else(|| self.sink.fresh());
			let kind = NodeKind::Scripts { base: Box::new(inner), sub, sup, open: None };
			let node = self.sink.node_with(id, kind, span);
			base = vec![self.sink.item(node, depth)];
		}
		let mut items = Vec::new();
		for (sub, sup) in self.script_pairs(left) {
			let empty = Box::new(self.sink.empty_row(start.end.min(end)));
			let id = free.take().unwrap_or_else(|| self.sink.fresh());
			let kind = NodeKind::Scripts { base: empty, sub, sup, open: None };
			items.push(self.sink.node_with(id, kind, span));
		}
		if free.is_some() {
			self.sink.reassign(from, id, owner);
		}
		items.append(&mut base);
		items
	}

	/// Pairs of a subscript and a superscript. One that is empty is not there.
	#[allow(clippy::type_complexity)]
	fn script_pairs(&mut self, scripts: Vec<Argument>) -> Vec<(Option<Box<Node>>, Option<Box<Node>>)> {
		let mut rows = scripts.into_iter().map(|argument| {
			let Argument { items, span, .. } = argument;
			let items = self.in_script(items);
			(!items.is_empty()).then(|| Box::new(self.sink.node(NodeKind::Row(items), span)))
		});
		let mut pairs = Vec::new();
		while let Some(sub) = rows.next() {
			let sup = rows.next().flatten();
			if sub.is_some() || sup.is_some() {
				pairs.push((sub, sup));
			}
		}
		pairs
	}

	/// Builds the node of a layout element from its children.
	#[allow(clippy::too_many_arguments)]
	fn layout(
		&mut self,
		local: &str,
		from: usize,
		id: NodeId,
		mut arguments: Vec<Argument>,
		closed: bool,
		start: Span,
		span: Span,
		depth: usize,
	) -> Node {
		// The inside of the element, for placing rows that have no content.
		let inside = start.end.min(span.end);

		if local == "msqrt" {
			// The children of `<msqrt>` form one row.
			let items = arguments.into_iter().flat_map(|a| a.items).collect();
			let items = self.pair(items, depth + 1, false);
			let content = Span::new(inside, content_end(&self.sink, &items, inside));
			let radicand = self.sink.node(NodeKind::Row(items), content);
			return self.sink.node_with(
				id,
				NodeKind::Radical { index: None, radicand: Box::new(radicand), closed },
				span,
			);
		}

		let wanted = if matches!(local, "msubsup" | "munderover") { 3 } else { 2 };
		if arguments.len() > wanted {
			self.sink.diag(
				DiagnosticCode::WrongArity,
				start,
				format!("<{local}> takes {wanted} children; the extra ones were read as part of the last"),
			);
			let extra: Vec<Argument> = arguments.drain(wanted..).collect();
			if let Some(last) = arguments.last_mut() {
				for argument in extra {
					last.span.end = last.span.end.max(argument.span.end);
					last.items.extend(argument.items);
				}
			}
		} else if arguments.len() < wanted && closed {
			let found = arguments.len();
			self.sink.diag(
				DiagnosticCode::WrongArity,
				start,
				format!("<{local}> takes {wanted} children, and this one has {found}"),
			);
		}

		// An argument that is a left delimiter alone begins a group that is not closed, as it would in a row. One that is a row was paired already.
		let lone_open = |items: &[Node]| matches!(items, [Node { kind: NodeKind::Operator(op), .. }] if crate::symbols::is_open_delimiter(op));
		for (i, argument) in arguments.iter_mut().enumerate() {
			let base = i == 0 && !matches!(local, "mfrac" | "mroot");
			if !base && lone_open(&argument.items) {
				argument.items = self.pair(std::mem::take(&mut argument.items), depth + 1, false);
			}
		}
		let mut arguments = arguments.into_iter();
		let first = arguments.next();
		let mut rows: Vec<Option<Node>> = Vec::new();
		for argument in arguments {
			// A degree sign that is a script on its own is the ring.
			let items = if local == "mfrac" { argument.items } else { self.in_script(argument.items) };
			let items = items.into_iter().map(|item| match item {
				Node { id, kind: NodeKind::Operator(op) } if op == DEGREE => {
					Node { id, kind: NodeKind::Operator(RING.to_string()) }
				}
				item => item,
			});
			rows.push(Some(self.sink.node(NodeKind::Row(items.collect()), argument.span)));
		}
		rows.resize_with(2, || None);
		let end = span.end;
		let second = rows[0].take();
		let third = rows[1].take();

		let kind = match local {
			"mfrac" => {
				let numerator = match first {
					Some(a) => self.sink.node(NodeKind::Row(a.items), a.span),
					None => self.sink.empty_row(inside),
				};
				let closed = closed && second.is_some();
				NodeKind::Fraction { numerator: Box::new(numerator), denominator: second.map(Box::new), closed }
			}
			"mroot" => {
				let radicand = match first {
					Some(a) => self.sink.node(NodeKind::Row(a.items), a.span),
					None => self.sink.empty_row(inside),
				};
				// `<mroot>` always has an index; one that is missing is empty.
				let index = match second {
					Some(index) => index,
					None => self.sink.empty_row(end),
				};
				NodeKind::Radical { index: Some(Box::new(index)), radicand: Box::new(radicand), closed }
			}
			_ => {
				let base = match first {
					Some(mut a) if a.items.len() == 1 => a.items.remove(0),
					Some(a) => self.sink.node(NodeKind::Row(a.items), a.span),
					None => self.sink.empty_row(inside),
				};
				let script = |row: Option<Node>, sink: &mut Sink<'a>| match row {
					Some(row) => row,
					None => sink.empty_row(end),
				};
				let (sub, sup) = match local {
					"munder" | "mover" | "munderover" => {
						let second = Some(line(script(second, &mut self.sink)));
						let (under, over) = match local {
							"munder" => (second, None),
							"mover" => (None, second),
							_ => (second, Some(line(script(third, &mut self.sink)))),
						};
						return modify(&mut self.sink, from, id, base, Modifiers { under, over, open: None }, span);
					}
					"msub" => (Some(script(second, &mut self.sink)), None),
					"msup" => (None, Some(script(second, &mut self.sink))),
					_ => (Some(script(second, &mut self.sink)), Some(script(third, &mut self.sink))),
				};
				NodeKind::Scripts { base: Box::new(base), sub: sub.map(Box::new), sup: sup.map(Box::new), open: None }
			}
		};
		self.sink.node_with(id, kind, span)
	}

	/// `<mn>`, `<mi>`, or `<mo>`: an element whose content is text.
	#[allow(clippy::too_many_arguments)]
	fn token_element(
		&mut self,
		local: &str,
		name: &'a str,
		attributes: &str,
		self_closing: bool,
		start: Span,
		owner: NodeId,
		depth: usize,
	) -> Argument {
		self.pos += 1;
		let first = self.sink.mark();
		let id = self.sink.fresh();
		self.sink.seg(start, id, Part::Extra, "start tag");
		let mut texts: Vec<Span> = Vec::new();
		if !self_closing {
			loop {
				let Some(&(token, span)) = self.tokens.get(self.pos) else {
					self.sink.diag(DiagnosticCode::UnclosedDelimiter, start, format!("<{name}> is not closed"));
					break;
				};
				match token {
					Token::Text(_) => {
						self.pos += 1;
						texts.push(span);
					}
					Token::Ignorable => {
						self.pos += 1;
						self.sink.seg(span, id, Part::Extra, "comment");
					}
					Token::End { name: end } if end == name => {
						self.pos += 1;
						self.sink.seg(span, id, Part::Extra, "end tag");
						break;
					}
					Token::End { name: end } if self.open.contains(&end) => {
						self.sink.diag(DiagnosticCode::Syntax, start, format!("<{name}> has no end tag of its own"));
						break;
					}
					Token::Start { .. } => {
						let skipped = self.skip_span();
						self.sink.seg(skipped, id, Part::Extra, "markup");
						self.sink.diag(
							DiagnosticCode::UnsupportedConstruct,
							skipped,
							format!("markup inside <{name}> is not supported and was passed over"),
						);
					}
					Token::CData => {
						self.pos += 1;
						self.sink.seg(span, id, Part::Extra, "markup");
						self.sink.diag(
							DiagnosticCode::UnsupportedConstruct,
							span,
							format!("a CDATA section inside <{name}> is not supported and was passed over"),
						);
					}
					Token::End { .. } | Token::Stray => {
						self.pos += 1;
						self.sink.seg(span, id, Part::Extra, "markup");
						self.sink.diag(DiagnosticCode::Syntax, span, "this does not belong here and was passed over");
					}
					Token::Partial => {
						self.pos += 1;
						self.sink.seg(span, id, Part::Extra, "markup");
						self.sink.diag(
							DiagnosticCode::PartialToken,
							span,
							"this markup is cut off by the end of the input",
						);
					}
				}
			}
		}
		let whole = Span::new(start.start, self.offset());

		// The content is the text with references decoded and the white space around it removed (MathML 3, section 2.1.7).
		let raw: String = texts.iter().map(|s| &self.text[s.start..s.end]).collect();
		let (decoded, unknown) = xml::decode(&raw, super::ENTITIES);
		for reference in unknown {
			let at = texts.first().copied().unwrap_or(start);
			self.sink.diag(
				DiagnosticCode::UnknownName,
				at,
				format!("the character reference {reference} is not known and was kept as written"),
			);
		}
		let content = decoded.trim_matches(is_space);
		// The masculine ordinal indicator, `º`, stands in for a degree sign.
		let content = if content == "\u{00BA}" { DEGREE } else { content };
		// Converters put signs and punctuation in tokens: a minus sign in a number, as in `<mn>−2</mn>`, and the comma or the full stop of a sentence after it, as in `<mn>2, </mn>` and `<mi>P.</mi>`. They are read as signs of their own, as they would be in `<mo>`.
		let simple = texts.len() == 1 && !raw.contains('&');
		// The characters of the content, each with the text it comes from.
		let units = match texts.as_slice() {
			[span] => {
				self.units(*span).filter(|units| !units.is_empty() && units.iter().map(|u| u.1).eq(content.chars()))
			}
			_ => None,
		};
		// From the first script or fraction that is a character on, as in `<mi>x²</mi>` and `<mn>3½</mn>`, the characters are things of their own.
		let (units, rest) = match units {
			Some(mut units) if has_notation(local, content) => {
				let at = units.iter().position(|unit| characters::is_notation(unit.1)).unwrap_or(units.len());
				let rest = units.split_off(at);
				(Some(units), rest)
			}
			units => (units, Vec::new()),
		};
		if let (Some([]), Some(first), Some(last), [text]) =
			(units.as_deref(), rest.first(), rest.last(), texts.as_slice())
		{
			self.sink.seg(Span::new(text.start, first.0.start), id, Part::Extra, "white space");
			let items = self.notation(&rest, Some(id), None, depth);
			self.sink.seg(Span::new(last.0.end, text.end), id, Part::Extra, "white space");
			return Argument { items, span: whole, divides: false, table: None };
		}
		let content = match &units {
			Some(units) if !rest.is_empty() => &content[..units.iter().map(|unit| unit.1.len_utf8()).sum()],
			_ => content,
		};
		// Digits in a face are read as plain ones, and the face is put back on the numeral.
		let numeral_face = faces::split_number(content);
		let content = numeral_face.as_ref().map_or(content, |(_, plain)| plain.as_str());
		// What the content is decides how it is read, whatever element it is in: converters put signs in `<mn>` and numbers in `<mo>`.
		let element = element_for(local, content);
		// The face of the letter, its own or that of the `<mstyle>` it is in.
		let own_variant = xml::attribute(attributes, "mathvariant").is_some();
		let variant =
			xml::attribute(attributes, "mathvariant").or_else(|| self.variants.last().copied()).map(str::trim);
		// One letter in `<mtext>` in a face is a letter in that face, as in `<mstyle mathvariant="bold"><mtext>v</mtext></mstyle>` for a vector.
		let element = if element == "mtext"
			&& variant.is_some_and(|v| v != "normal")
			&& single_char(content).is_some_and(|c| c.is_ascii_alphabetic())
		{
			"mi"
		} else {
			element
		};
		let (before, body, trail) = if units.is_some() {
			split_token(element, content, rest.is_empty() && self.at_end())
		} else {
			(None, content, Vec::new())
		};
		let minus = before.map(|_| self.sink.fresh());
		let stops: Vec<NodeId> = trail.iter().map(|_| self.sink.fresh()).collect();
		let content = body;

		let mut text_segment = None;
		// Where the characters begin and end, which is not where the text does if there are references to spaces.
		let ends = units.as_ref().and_then(|units| Some((units.first()?.0.start, rest.last().or(units.last())?.0.end)));
		for (k, span) in texts.iter().enumerate() {
			let text = &self.text[span.start..span.end];
			let lead = text.len() - text.trim_start().len();
			let (from, end) = ends.unwrap_or((span.start + lead, span.start + text.trim_end().len().max(lead)));
			let core = Span::new(from, rest.first().map_or(end, |unit| unit.0.start));
			self.sink.seg(Span::new(span.start, core.start), id, Part::Extra, "white space");
			if k > 0 || core.is_empty() {
				self.sink.seg(core, id, Part::Extra, "text");
			} else if let (Some(units), true) = (&units, minus.is_some() || !stops.is_empty()) {
				let first = usize::from(minus.is_some());
				let middle = &units[first..units.len() - stops.len()];
				if let Some(minus) = minus {
					self.sink.seg(units[0].0, minus, Part::Atom, "sign");
				}
				if element == "mn" {
					for (i, unit) in middle.iter().enumerate() {
						self.sink.seg(unit.0, id, Part::Char(i as u32), "digit");
					}
				} else if let (Some(a), Some(b)) = (middle.first(), middle.last()) {
					self.sink.seg(Span::new(a.0.start, b.0.end), id, Part::Atom, "text");
				}
				for (&stop, unit) in stops.iter().zip(&units[units.len() - stops.len()..]) {
					self.sink.seg(unit.0, stop, Part::Atom, "sign");
				}
			} else if element == "mn" && simple {
				self.digit_segs(core, id);
			} else if element == "mtext" && simple {
				self.sink.text_segs(core, id, 0, "text");
			} else if element == "mtext"
				&& let Some(units) = &units
			{
				// As in `Sink::text_segs`, a run of white space is one character.
				let (mut k, mut in_space) = (0, false);
				for unit in units {
					let space = unit.1.is_whitespace();
					let part = if space { Part::Extra } else { Part::Char(k) };
					self.sink.seg(unit.0, id, part, if space { "space" } else { "text" });
					k += u32::from(!space || !in_space);
					in_space = space;
				}
			} else if element == "mn" || element == "mtext" {
				self.sink.seg(core, id, Part::Char(0), "digits");
			} else {
				text_segment = Some(self.sink.mark());
				self.sink.seg(core, id, Part::Atom, "text");
			}
			self.sink.seg(Span::new(end, span.end), id, Part::Extra, "white space");
		}

		let all = first..self.sink.mark();
		if content.is_empty() {
			// An empty token element is a placeholder: nothing is there yet. It makes no node, so its markup belongs to what it is in.
			self.sink.give(all, owner, true);
			return Argument { items: Vec::new(), span: whole, divides: false, table: None };
		}
		if let ("mo", Some(text)) = (element, text_segment) {
			self.delimiters.add(id, all, text);
		}
		let kind = match element {
			// An ellipsis is one, whatever element it is in.
			"mn" if matches!(content, "..." | "\u{2026}") => NodeKind::Operator(ELLIPSIS.to_string()),
			"mn" => {
				// Only a numeral's own mathvariant: converters put a whole formula in a bold `<mstyle>` for a bold heading, and that says nothing of its numerals.
				let own = xml::attribute(attributes, "mathvariant").map(Variant::named);
				let face = numeral_face.as_ref().map(|&(face, _)| face).or(own.and_then(Variant::face));
				match face.map(|face| (face, faces::styled_number(face, content))) {
					Some((_, Some(styled))) => {
						if matches!(own, Some(Variant::WithoutBold(_))) && numeral_face.is_none() {
							self.sink.diag(DiagnosticCode::UnsupportedConstruct, start, faces::BOLD_LEFT_OUT);
						}
						NodeKind::Number(styled)
					}
					Some((face, None)) => {
						if own_variant {
							let message =
								format!("Unicode has no {} digits; the numeral was read as plain", face.name());
							self.sink.diag(DiagnosticCode::UnsupportedConstruct, start, message);
						}
						NodeKind::Number(content.to_string())
					}
					None => NodeKind::Number(content.to_string()),
				}
			}
			// It becomes a ring in a superscript: see `Parser::degrees`.
			"mi" | "mo" if content == DEGREE => NodeKind::Operator(DEGREE.to_string()),
			"mi" => {
				// The letter in its face, if it is one letter and the face is one that braille shows. Italic is not: see `crate::faces`.
				let named = variant.map(Variant::named);
				let face = match named {
					None | Some(Variant::Plain) => None,
					Some(Variant::Face(face) | Variant::WithoutBold(face)) => Some(face),
					// One that an `<mstyle>` gives says nothing of this letter.
					Some(Variant::Unknown) if !own_variant => None,
					Some(Variant::Unknown) => {
						let message = format!(
							"the mathvariant {} is not supported; the letter was read as plain",
							quote(variant.unwrap_or_default())
						);
						self.sink.diag(DiagnosticCode::UnsupportedConstruct, start, message);
						None
					}
				};
				let styled = face.and_then(|face| {
					let c = single_char(content).filter(|&c| letters::letter_spelling(c).is_some())?;
					faces::styled(face, c)
				});
				if face.is_some() && styled.is_none() && own_variant {
					let message = "mathvariant is supported only on one letter; this was read as plain";
					self.sink.diag(DiagnosticCode::UnsupportedConstruct, start, message);
				} else if styled.is_some() && own_variant && matches!(named, Some(Variant::WithoutBold(_))) {
					self.sink.diag(DiagnosticCode::UnsupportedConstruct, start, faces::BOLD_LEFT_OUT);
				}
				let styled = styled.map(String::from);
				let content = styled.as_deref().unwrap_or(content);
				// MathJax writes `∀`, `∃`, and `¬` as identifiers.
				let sign = canonical_operator(content);
				let left_out = sign == BLANK || sign == QUESTION;
				let class = operator_class(sign);
				let operation = matches!(
					class,
					OperatorClass::Prefix | OperatorClass::Sign | OperatorClass::Operation | OperatorClass::Comparison
				);
				if operation || left_out || sign == PERCENT {
					NodeKind::Operator(sign.to_string())
				} else if is_sign_identifier(sign) {
					NodeKind::Identifier(sign.to_string())
				} else {
					NodeKind::Identifier(content.to_string())
				}
			}
			"mtext" => NodeKind::Text(tidy(content)),
			// The empty set, infinity, and the like are identifiers, whatever element they are in, and so is a name such as `lim`, which MathJax writes as an operator.
			_ if is_sign_identifier(canonical_operator(content)) || is_function_name(content) => {
				NodeKind::Identifier(canonical_operator(content).to_string())
			}
			_ => NodeKind::Operator(canonical_operator(content).to_string()),
		};
		if element == "mtext" && !own_variant && is_function_name(content) {
			self.name_texts.insert(id);
		}
		let node = self.sink.node_with(id, kind, whole);
		let mut items = Vec::new();
		// A double prime and a triple prime are two primes and three, as they are when typed as apostrophes.
		let primes = match &node.kind {
			NodeKind::Operator(op) => prime_count(op),
			_ => 0,
		};
		if primes >= 2 {
			items.push(Node { id: node.id, kind: NodeKind::Operator(PRIME.to_string()) });
			for _ in 1..primes {
				items.push(self.sink.node(NodeKind::Operator(PRIME.to_string()), Span::empty(whole.end)));
			}
			return Argument { items, span: whole, divides: false, table: None };
		}
		if let (Some(minus), Some(sign)) = (minus, before) {
			// A hyphen or an en dash before the digits of a number is a minus sign.
			let kind =
				if matches!(sign, "-" | "\u{2013}") { NodeKind::Operator(MINUS.to_string()) } else { sign_kind(sign) };
			items.push(self.sink.node_with(minus, kind, whole));
		}
		items.push(node);
		for (&stop, mark) in stops.iter().zip(&trail) {
			items.push(self.sink.node_with(stop, sign_kind(mark), whole));
			if element == "mn" && *mark == "." {
				let diagnostic =
					Diagnostic::new(DiagnosticCode::AmbiguousSymbol, start, crate::symbols::FULL_STOP_AFTER_NUMERAL)
						.with_alternatives(&["a decimal point"])
						.with_node(stop);
				self.sink.diag_full(diagnostic);
			}
		}
		if !rest.is_empty() {
			let last = items.pop();
			items.extend(self.notation(&rest, None, last, depth));
		}
		Argument { items, span: whole, divides: false, table: None }
	}

	/// Segments for the digits of a number, one a character.
	fn digit_segs(&mut self, span: Span, id: NodeId) {
		for (i, (offset, c)) in self.text[span.start..span.end].char_indices().enumerate() {
			let at = span.start + offset;
			self.sink.seg(Span::new(at, at + c.len_utf8()), id, Part::Char(i as u32), "digit");
		}
	}

	/// The characters of the text at `span`, without the white space around it, each with the text it comes from: itself, or a character reference, which may be one to a space. `None` if a reference is not one character.
	fn units(&self, span: Span) -> Option<Vec<(Span, char)>> {
		let text = &self.text[span.start..span.end];
		let start = span.start + (text.len() - text.trim_start().len());
		let end = span.start + text.trim_end().len();
		let mut units = Vec::new();
		let mut at = start;
		while at < end {
			let rest = &self.text[at..end];
			// A reference is short, as `xml::decode` reads it.
			let len = if rest.starts_with('&') {
				rest.bytes().take(42).position(|b| b == b';')? + 1
			} else {
				rest.chars().next()?.len_utf8()
			};
			let (decoded, unknown) = xml::decode(&rest[..len], super::ENTITIES);
			let mut chars = decoded.chars();
			match (chars.next(), chars.next()) {
				(Some(c), None) if unknown.is_empty() => units.push((Span::new(at, at + len), c)),
				_ => return None,
			}
			at += len;
		}
		let from = units.iter().position(|unit| !is_space(unit.1)).unwrap_or(units.len());
		let to = units.iter().rposition(|unit| !is_space(unit.1)).map_or(from, |last| last + 1);
		units.truncate(to);
		units.drain(..from);
		Some(units)
	}

	/// Whether nothing but end tags, white space, and comments is left.
	fn at_end(&self) -> bool {
		self.tokens[self.pos..].iter().all(|&(token, span)| match token {
			Token::End { .. } | Token::Ignorable => true,
			Token::Text(_) => self.text[span.start..span.end].trim().is_empty(),
			_ => false,
		})
	}

	/// Passes over the element whose start tag is the current token and returns the text it covers.
	fn skip_span(&mut self) -> Span {
		let start = self.offset();
		self.pos = xml::past_element(&self.tokens, self.pos);
		Span::new(start, self.offset())
	}

	/// Keeps the element whose start tag is the current token as an unknown node.
	/// `<merror>`, which shows what a writer could not read. Where it is text that says what notation it is in, as this crate's writer says, it is that notation's again; anything else is reported as it is.
	fn error_element(&mut self, attributes: &str) -> Argument {
		let notation = xml::attribute(attributes, "data-notation").and_then(Notation::from_name);
		let from = self.pos;
		let span = self.skip_span();
		let inside: Vec<Token> = self.tokens[from..self.pos]
			.iter()
			.map(|&(token, _)| token)
			.filter(|token| !matches!(token, Token::Text(text) if text.trim().is_empty()))
			.collect();
		let text = match inside[..] {
			[
				_,
				Token::Start { name: open, self_closing: false, .. },
				Token::Text(raw),
				Token::End { name: close },
				Token::End { .. },
			] if xml::local_name(open) == "mtext" && xml::local_name(close) == "mtext" => {
				Some(xml::decode(raw, super::ENTITIES).0)
			}
			_ => None,
		};
		match (notation, text) {
			(Some(notation), Some(text)) if notation != Notation::MathMl => {
				let message =
					format!("this was not understood as {notation} where it was written, and is kept as it was");
				let node = self.sink.node(NodeKind::Unknown { notation, text }, span);
				self.sink.seg(span, node.id, Part::Atom, "unrecognized");
				self.sink
					.diag_full(Diagnostic::new(DiagnosticCode::UnsupportedConstruct, span, message).with_node(node.id));
				Argument { items: vec![node], span, divides: false, table: None }
			}
			_ => self.unknown(span, DiagnosticCode::UnsupportedConstruct, "the MathML shows an error here".to_string()),
		}
	}

	fn skip_element(&mut self, code: DiagnosticCode, message: String) -> Argument {
		let span = self.skip_span();
		self.unknown(span, code, message)
	}
}

/// A token's content as a sign before it, what is left, and the signs and marks of punctuation after it, for the converters that put those in the token, as in `<mn>−2</mn>`, `<mn>2,</mn>`, `<mn>45°</mn>`, and `<mi>P.</mi>`. A full stop after a number is split off only at the end, `at_end`, for elsewhere it may be a decimal point. Nothing is split unless what is left is a numeral, in `<mn>`, or letters, in `<mi>`.
fn split_token<'a>(local: &str, content: &'a str, at_end: bool) -> (Option<&'a str>, &'a str, Vec<&'a str>) {
	const BEFORE: &[char] = SIGNS_BEFORE;
	const AFTER: &[char] = PUNCTUATION;
	let numeral = |s: &str| {
		s.starts_with(|c: char| c.is_ascii_digit() || c == '.')
			&& s.chars().any(|c| c.is_ascii_digit())
			&& s.chars().all(|c| c.is_ascii_digit() || c == '.' || c == ',')
	};
	let nothing = (None, content, Vec::new());
	let mut end = content.len();
	while let Some(c) = content[..end].chars().next_back().filter(|c| AFTER.contains(c)) {
		end -= c.len_utf8();
	}
	if local == "mn" && content[end..].starts_with('.') && !at_end {
		end += 1;
	}
	let (lead, body) = match local {
		"mn" => match content[..end].chars().next().filter(|c| BEFORE.contains(c)) {
			Some(c) if numeral(&content[c.len_utf8()..end]) => {
				(Some(&content[..c.len_utf8()]), &content[c.len_utf8()..end])
			}
			_ if numeral(&content[..end]) => (None, &content[..end]),
			_ => return nothing,
		},
		"mi" => {
			let name = |s: &str| !s.is_empty() && (s.chars().all(char::is_alphabetic) || s == INFINITY);
			match content[..end].chars().next().filter(|&c| c != '$' && BEFORE.contains(&c)) {
				Some(c) if name(&content[c.len_utf8()..end]) => {
					(Some(&content[..c.len_utf8()]), &content[c.len_utf8()..end])
				}
				_ if name(&content[..end]) => (None, &content[..end]),
				_ => return nothing,
			}
		}
		_ => return nothing,
	};
	let trail = content[end..].char_indices().map(|(i, c)| &content[end + i..end + i + c.len_utf8()]).collect();
	(lead, body, trail)
}

/// Whether `c` is white space around the content of a token. A zero-width space is, as converters use it.
fn is_space(c: char) -> bool {
	c.is_whitespace() || c == '\u{200B}'
}

/// Whether scripts and fractions that are characters are to be read as such in the token element `local`, which has `content` in it: `x²`, `3½`, and `H₂O`. In `<mtext>` they are characters of the text, unless there is nothing else in it.
fn has_notation(local: &str, content: &str) -> bool {
	let others = |c: char| c.is_alphanumeric() || SIGNS_BEFORE.contains(&c) || PUNCTUATION.contains(&c);
	content.contains(characters::is_notation)
		&& content.chars().all(|c| characters::is_notation(c) || (local != "mtext" && others(c)))
}

/// The element a token is read as: its own, unless its content says otherwise. A numeral, perhaps with a sign before it and punctuation after it, is read as `<mn>`; a `<mn>` with no digits in it, as `<mi>` if it is a letter and as `<mo>` if not; and one character in `<mtext>` that is not an ASCII letter, as `<mi>` if it is a letter and `<mo>` if not.
fn element_for<'a>(local: &'a str, content: &str) -> &'a str {
	let bare = content.trim_end_matches(PUNCTUATION).trim_start_matches(SIGNS_BEFORE);
	let numeral = bare.starts_with(|c: char| c.is_ascii_digit())
		&& bare.chars().all(|c| c.is_ascii_digit() || c == '.' || c == ',');
	// The spacing marks, U+02B0 to U+02FF, such as `ˇ`, are letters to Unicode but accents here.
	let letter = |c: char| c.is_alphabetic() && !('\u{02B0}'..='\u{02FF}').contains(&c);
	let name = |c: char| letter(c) || c == '\u{221E}';
	let mut chars = content.chars();
	let one = match (chars.next(), chars.next()) {
		(Some(c), None) => Some(c),
		_ => None,
	};
	match local {
		"mi" | "mo" | "mtext" if numeral => "mn",
		// A letter is one, as in `<mo>ℝ</mo>` and `<mo>λ</mo>`.
		"mo" if one.is_some_and(letter) => "mi",
		"mn" if matches!(content, "..." | "\u{2026}") => "mn",
		"mn" if !content.contains(|c: char| c.is_ascii_digit()) => {
			if one.is_some_and(name) {
				"mi"
			} else {
				"mo"
			}
		}
		"mtext" => match one {
			Some(c) if c.is_ascii_alphabetic() => "mtext",
			Some(c) if name(c) => "mi",
			// Dashes and quotation marks in words are read as they are already.
			Some(c)
				if !c.is_alphanumeric()
					&& !c.is_whitespace()
					&& !"\u{2013}\u{2014}\u{201C}\u{201D}\u{2018}\u{2019}\u{00AB}\u{00BB}\"'".contains(c) =>
			{
				"mo"
			}
			_ => "mtext",
		},
		_ => local,
	}
}

/// The signs that converters put before a number.
const SIGNS_BEFORE: &[char] = &['\u{2212}', '-', '\u{2013}', '+', '\u{00B1}', '\u{2213}', '$'];

/// The signs and marks of punctuation that converters put after a number.
const PUNCTUATION: &[char] = &[',', '.', ':', ';', '?', '!', '%', '\u{00B0}', '\u{00BA}'];

/// What a sign split off a token is, as it would be in `<mo>`.
fn sign_kind(sign: &str) -> NodeKind {
	let sign = canonical_operator(sign);
	if is_sign_identifier(sign) { NodeKind::Identifier(sign.to_string()) } else { NodeKind::Operator(sign.to_string()) }
}

/// Makes double bars of the parallel signs that [`parallels_around`] finds in `items`.
fn parallels_as_bars(items: &mut [Node]) {
	fn sign(node: &mut Node) -> Option<&mut String> {
		match &mut node.kind {
			NodeKind::Operator(op) => Some(op),
			NodeKind::Scripts { base, .. } => sign(base),
			_ => None,
		}
	}
	for at in parallels_around(items) {
		if let Some(op) = sign(&mut items[at]) {
			*op = DOUBLE_BAR.to_string();
		}
	}
}

/// Where the parallel signs in `items` are that stand on either side of something, with nothing before the first for it to relate. MathJax and other converters write `∥` for double bars too.
pub(super) fn parallels_around(items: &[Node]) -> Vec<usize> {
	fn is_parallel(node: &Node) -> bool {
		match &node.kind {
			NodeKind::Operator(op) => op == PARALLEL,
			NodeKind::Scripts { base, .. } => is_parallel(base),
			_ => false,
		}
	}
	let (mut opens, mut found) = (Vec::new(), Vec::new());
	// The last right bar.
	let mut closed = None;
	for i in (0..items.len()).filter(|&i| is_parallel(&items[i])) {
		let after_operand = (i > 0 && closed == Some(i - 1)) || ends_operand(&items[..i]);
		if !after_operand {
			opens.push(i);
		} else if let Some(open) = opens.pop() {
			found.extend([open, i]);
			closed = Some(i);
		}
	}
	found
}

/// Over or under something, `<mo>_</mo>` is a line, and not a blank.
fn line(mut row: Node) -> Node {
	if let NodeKind::Row(items) = &mut row.kind
		&& let [Node { kind: NodeKind::Operator(op), .. }] = items.as_mut_slice()
		&& op == BLANK
	{
		*op = MACRON.to_string();
	}
	row
}

/// True for a length attribute value that is zero, such as `0` or `0px`.
fn is_zero_length(value: &str) -> bool {
	let number = value.trim().trim_end_matches(|c: char| c.is_ascii_alphabetic() || c == '%');
	number.parse::<f64>().is_ok_and(|n| n == 0.0)
}
