//! Office Math to tree.
//!
//! Recursive descent over the tokens from [`xml::tokenize`]. Every structure is an element whose parts are elements with names of their own, so the tree mostly falls out of that. What does not:
//!
//! * The text of a formula comes in runs, `<m:r>`, which Word divides by their formatting and the history of the document, not by their meaning: `x+12` may be one run or four. All the runs that follow one another are read as one text, which [`Parser::tokens`] divides into numerals, letters, and signs.
//! * A sum (`<m:nary>`) and a function (`<m:func>`) have what they apply to as a part. Print does not show how far that goes, and the tree does not have it, so what is in the part follows in the row.
//! * Delimiters may be a structure (`<m:d>`) or characters in a run. The latter are paired as in MathML.
//!
//! Markup that is broken or cut off never stops the parser.

use std::collections::HashSet;

use super::{BLANK_PART, DOUBLE_OVERLINE};
use crate::{
	Notation, Options, Parsed,
	bars::{settle, settle_colons},
	characters,
	delimiters::{Delimiters, content_end},
	diag::{Diagnostic, DiagnosticCode},
	faces::{self, Face, Variant},
	letters,
	map::Part,
	modified::{Modifiers, modify},
	quotes::settle_quotes,
	sink::Sink,
	symbols::{
		BAR, BRACE_UNDER, DEGREE, DOUBLE_BAR, INTEGRAL, MACRON, MINUS, MODULO, OperatorClass, PARALLEL, SLASH,
		canonical_operator, is_dash, is_function_name, is_integral, is_sign_identifier, operator_class, prime_count,
	},
	text::Span,
	tree::{Align, Column, Node, NodeId, NodeKind, fit_columns},
	words::{Spells, spells},
	xml::{self, End, Token},
};

pub(super) fn parse(input: &str, options: &Options) -> Parsed {
	let mut sink = Sink::new(input, Notation::Omml, &options.limits);
	let root_id = sink.fresh();
	let tokens = xml::tokenize(input);
	let prefix = tokens.iter().find_map(|(token, _)| match token {
		Token::Start { name, .. } if matches!(xml::local_name(name), "oMath" | "oMathPara") => Some(prefix_of(name)),
		_ => None,
	});
	let mut parser = Parser {
		text: input,
		tokens,
		pos: 0,
		sink,
		prefix,
		open: Vec::new(),
		delimiters: Delimiters::default(),
		in_name: false,
		formulas: 0,
		blanks: 0,
		gaps: Vec::new(),
	};
	let (items, _) = parser.row(root_id, 0, false);
	let mut root = parser.sink.node_with(root_id, NodeKind::Row(items), Span::new(0, input.len()));
	let mut doubtful = Vec::new();
	settle(&mut root, false, &mut doubtful, &|id| parser.sink.span(id));
	settle_colons(&mut root, false, &HashSet::new(), &mut doubtful, &|id| parser.sink.span(id));
	doubtful.into_iter().for_each(|diagnostic| parser.sink.diag_full(diagnostic));
	settle_quotes(&mut root, &mut parser.sink);
	parser.delimiters.report_unpaired(&mut parser.sink, &root);
	parser.report_gaps(&root);
	parser.sink.finish(root)
}

fn prefix_of(name: &str) -> &str {
	name.rsplit_once(':').map_or("", |(prefix, _)| prefix)
}

/// How a run is set.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
struct Style {
	/// `<m:nor/>`: words, and not mathematics.
	normal: bool,
	/// `<m:sty m:val="p"/>`: the letters are upright, as in a function name.
	upright: bool,
	/// `<m:lit/>`: the characters do not combine with those around them.
	literal: bool,
	/// `<m:scr>`, or bold `<m:sty>`: the typeface of the letters.
	face: Option<Face>,
}

/// A character of a run.
#[derive(Clone, Copy)]
struct Glyph {
	c: char,
	span: Span,
	style: Style,
}

/// The properties of a structure: the names of the elements in its `<m:...Pr>`, and their values.
#[derive(Default)]
struct Properties<'a> {
	span: Option<Span>,
	values: Vec<(&'a str, Option<String>)>,
}

impl Properties<'_> {
	/// The value of `name`. `None` if it is not there, and otherwise what its `m:val` is, if it has one.
	fn get(&self, name: &str) -> Option<Option<&str>> {
		self.values.iter().find(|(found, _)| *found == name).map(|(_, value)| value.as_deref())
	}

	/// A character: `absent` if the element is not there, and nothing if it has no value.
	fn character<'v>(&'v self, name: &str, absent: &'v str) -> &'v str {
		self.get(name).map_or(absent, |value| value.unwrap_or(""))
	}

	/// True if `name` is turned on, which it is if it has no value.
	fn on(&self, name: &str) -> bool {
		self.get(name).is_some_and(|value| !matches!(value.map(str::trim), Some("0" | "false" | "off")))
	}

	fn is(&self, name: &str, value: &str) -> bool {
		self.get(name).flatten().is_some_and(|found| found.trim() == value)
	}
}

/// A part of a structure, such as `<m:num>`.
struct Filled {
	items: Vec<Node>,
	span: Span,
	/// There is nothing in it, and something that says there should not be.
	blank: bool,
	/// The node it is, if it is a cell of a table.
	cell: Option<NodeId>,
}

/// What was read of a structure.
struct Structure<'a> {
	properties: Properties<'a>,
	/// The parts asked for, in that order. Only the last can be there more than once, and only if that was allowed.
	parts: Vec<Option<Filled>>,
	more: Vec<Filled>,
	/// The rows of a matrix, each with its cells.
	rows: Vec<Vec<Filled>>,
	/// What was in it and does not belong there.
	strays: Vec<Node>,
	closed: bool,
	/// The start tag, and the properties if they come straight after it.
	head: Span,
	span: Span,
}

impl Structure<'_> {
	fn take(&mut self, part: usize) -> Option<Filled> {
		self.parts.get_mut(part).and_then(Option::take)
	}
}

/// Which parts a structure has.
struct Shape {
	names: &'static [&'static str],
	/// The last part can be repeated.
	repeats: bool,
	/// The parts that follow in the row that the structure is in, and are not inside anything.
	spliced: &'static [&'static str],
	/// The parts that may be missing.
	optional: &'static [&'static str],
	/// Each part is a cell of a table.
	cells: bool,
}

/// The cells of `<m:mr>`, and the lines of `<m:eqArr>`.
const CELLS: Shape = Shape { repeats: true, optional: &["e"], cells: true, ..shape(&["e"]) };

/// The sign that divides a line of an `<m:eqArr>` into columns.
fn divides_columns(node: &Node) -> bool {
	matches!(&node.kind, NodeKind::Operator(op) if op == "&")
}

const fn shape(names: &'static [&'static str]) -> Shape {
	Shape { names, repeats: false, spliced: &[], optional: &[], cells: false }
}

/// Elements that this crate recognises but does not handle.
const UNSUPPORTED: &[(&str, &str)] = &[("borderBox", "a box with lines around it"), ("phant", "a phantom")];

/// Elements of Word itself that hold part of a formula, and print nothing of their own.
/// The most upright letters side by side that are read together, as a name, a unit, or a word. No word that people put in mathematics is longer.
const LONGEST_WORD: usize = 32;

const TRANSPARENT: &[&str] = &["ins", "moveTo", "smartTag", "hyperlink", "sdt", "sdtContent", "customXml"];

/// Elements of Word itself that mark a place.
const MARKERS: &[&str] = &[
	"bookmarkStart",
	"bookmarkEnd",
	"commentRangeStart",
	"commentRangeEnd",
	"moveFromRangeStart",
	"moveFromRangeEnd",
	"moveToRangeStart",
	"moveToRangeEnd",
	"permStart",
	"permEnd",
	"proofErr",
	"sdtPr",
	"sdtEndPr",
	"smartTagPr",
	"customXmlPr",
	"lastRenderedPageBreak",
];

/// How the columns of a matrix are set: `<m:mcs>` has them in groups, each with how many it is and where in them their cells are.
fn matrix_columns(properties: &Properties) -> Vec<Column> {
	/// The most columns that are taken from one group.
	const MOST: usize = 1000;
	let mut groups: Vec<(usize, Align)> = Vec::new();
	for (name, value) in &properties.values {
		let value = value.as_deref().unwrap_or_default().trim();
		match (*name, groups.last_mut()) {
			("mc", _) => groups.push((1, Align::Center)),
			("count", Some((count, _))) => *count = value.parse().unwrap_or(1).min(MOST),
			("mcJc", Some((_, align))) => {
				*align = match value {
					"left" => Align::Left,
					"right" => Align::Right,
					_ => Align::Center,
				};
			}
			_ => {}
		}
	}
	groups
		.into_iter()
		.take(MOST)
		.flat_map(|(count, align)| std::iter::repeat_n(Column::new(align), count))
		.take(MOST)
		.collect()
}

struct Parser<'a> {
	text: &'a str,
	tokens: Vec<(Token<'a>, Span)>,
	pos: usize,
	sink: Sink<'a>,
	/// The prefix that Office Math has here, if the input shows it.
	prefix: Option<&'a str>,
	/// The names of the elements that are open, outermost first.
	open: Vec<&'a str>,
	delimiters: Delimiters,
	/// The text being read is the name of a function.
	in_name: bool,
	/// How many `<m:oMath>` there have been.
	formulas: usize,
	/// How many times [`BLANK_PART`] has been read.
	blanks: usize,
	/// Nodes with a part after them that is empty.
	gaps: Vec<(NodeId, Span, DiagnosticCode, &'static str)>,
}

impl<'a> Parser<'a> {
	fn offset(&self) -> usize {
		xml::offset(&self.tokens, self.pos, self.text)
	}

	fn max_depth(&self) -> usize {
		self.sink.max_depth()
	}

	/// True if `name` is in the namespace of Office Math. Word's own elements can have the same names: `<w:r>` is not `<m:r>`.
	fn is_math(&self, name: &str) -> bool {
		match self.prefix {
			Some(prefix) => prefix_of(name) == prefix,
			None => matches!(prefix_of(name), "" | "m"),
		}
	}

	fn unknown(&mut self, span: Span, code: DiagnosticCode, message: impl Into<String>) -> Node {
		let text = self.text[span.start..span.end].to_string();
		let node = self.sink.node(NodeKind::Unknown { notation: Notation::Omml, text }, span);
		self.sink.seg(span, node.id, Part::Atom, "unrecognized");
		self.sink.diag_full(Diagnostic::new(code, span, message).with_node(node.id));
		node
	}

	/// Reads items until the end tag of the innermost open element, the end tag of one further out, or the end of the input, and pairs the delimiters among them. Markup between them is attributed to `owner`. With `spliced`, the items go into the row around them.
	fn row(&mut self, owner: NodeId, depth: usize, spliced: bool) -> (Vec<Node>, End) {
		let mut items = Vec::new();
		let mut glyphs: Vec<Glyph> = Vec::new();
		let end = loop {
			let Some(&(token, span)) = self.tokens.get(self.pos) else { break End::Input };
			// A run joins the one before it. Anything else that is printed ends the text.
			if let Token::Start { name, .. } = token
				&& self.is_math(name)
				&& xml::local_name(name) == "r"
			{
				self.run(owner, &mut glyphs, &mut items, depth);
				continue;
			}
			match token {
				Token::Ignorable => {
					self.pos += 1;
					self.sink.seg(span, owner, Part::Extra, "comment");
					continue;
				}
				Token::Text(text) if text.trim().is_empty() => {
					self.pos += 1;
					self.sink.seg(span, owner, Part::Extra, "white space");
					continue;
				}
				Token::Start { name, .. } if !self.is_math(name) && MARKERS.contains(&xml::local_name(name)) => {
					let span = self.skip_span();
					self.sink.seg(span, owner, Part::Extra, "marker");
					continue;
				}
				Token::End { name } => {
					if self.open.last() == Some(&name) {
						self.pos += 1;
						break End::Tag(span);
					}
					if self.open.contains(&name) {
						break End::Implied;
					}
					self.pos += 1;
					self.sink.seg(span, owner, Part::Extra, "end tag");
					self.sink.diag(DiagnosticCode::Syntax, span, format!("</{name}> matches no open element"));
					continue;
				}
				_ => {}
			}
			self.flush(&mut glyphs, &mut items, owner, depth);
			match token {
				Token::Start { .. } => self.element(owner, depth, &mut items),
				Token::Text(_) => {
					self.pos += 1;
					let message = "text must be in a run, as in <m:r><m:t>x</m:t></m:r>";
					items.push(self.unknown(span, DiagnosticCode::UnexpectedToken, message));
				}
				Token::CData => {
					self.pos += 1;
					let message = "a CDATA section is not supported";
					items.push(self.unknown(span, DiagnosticCode::UnsupportedConstruct, message));
				}
				Token::Partial => {
					self.pos += 1;
					let message = "this markup is cut off by the end of the input";
					items.push(self.unknown(span, DiagnosticCode::PartialToken, message));
				}
				_ => {
					self.pos += 1;
					let message = "this is not a complete tag; a `<` in text is written &lt;";
					items.push(self.unknown(span, DiagnosticCode::Syntax, message));
				}
			}
		};
		let at_end =
			depth == 0 && self.tokens[self.pos..].iter().all(|(token, _)| !matches!(token, Token::Start { .. }));
		// A point after a numeral at the very end is a full stop: see `sym::point_is_decimal`. It is read on its own.
		if let (true, [.., before, Glyph { c: '.', span, style }]) = (at_end, glyphs.as_slice())
			&& before.c.is_ascii_digit()
			&& before.style == *style
			&& !style.literal
			&& !style.normal
		{
			self.sink.diag_full(
				Diagnostic::new(DiagnosticCode::AmbiguousSymbol, *span, crate::symbols::FULL_STOP_AFTER_NUMERAL)
					.with_alternatives(&["a decimal point"]),
			);
			let point = glyphs.pop();
			self.flush(&mut glyphs, &mut items, owner, depth);
			glyphs.extend(point);
		}
		self.flush(&mut glyphs, &mut items, owner, depth);
		// Before the delimiters are paired, as they are typed: a closing bracket takes primes, as in `(x)′`.
		let items = self.sink.marks_here(items, depth);
		let items = self.delimiters.pair(&mut self.sink, items, depth, spliced);
		(items, end)
	}

	/// Opens the element whose start tag was just consumed and reads what is in it.
	fn contents(
		&mut self,
		name: &'a str,
		self_closing: bool,
		start: Span,
		owner: NodeId,
		depth: usize,
		spliced: bool,
	) -> Vec<Node> {
		if self_closing {
			return Vec::new();
		}
		self.open.push(name);
		let (items, end) = self.row(owner, depth, spliced);
		self.open.pop();
		self.end(end, owner, Part::Extra, start, name, true);
		items
	}

	/// Records how an element ended and returns whether it counts as closed.
	fn end(&mut self, end: End, id: NodeId, part: Part, start: Span, name: &str, report: bool) -> bool {
		end.record(&mut self.sink, id, part, start, name, report)
	}

	/// Reads the element whose start tag is the current token, and adds what it contributes to `items`.
	fn element(&mut self, owner: NodeId, depth: usize, items: &mut Vec<Node>) {
		let Some(&(Token::Start { name, self_closing, .. }, start)) = self.tokens.get(self.pos) else { return };
		let local = xml::local_name(name);
		let math = self.is_math(name);
		// A structure, with the part that the next one is in, adds to the height of the tree. Some elements do not, but add to the depth of this recursion.
		if depth >= self.max_depth() || self.open.len() >= 2 * self.max_depth() + 40 {
			let message = "this is nested too deeply to be read";
			items.push(self.skip_element(DiagnosticCode::NestingTooDeep, message));
			return;
		}
		if !math {
			if TRANSPARENT.contains(&local) {
				self.pos += 1;
				self.sink.seg(start, owner, Part::Extra, "start tag");
				let contents = self.contents(name, self_closing, start, owner, depth, true);
				items.extend(contents);
			} else if matches!(local, "del" | "moveFrom") {
				let span = self.skip_span();
				self.sink.seg(span, owner, Part::Extra, "markup");
				let message = "a deletion that is being tracked was passed over";
				self.sink.diag(DiagnosticCode::UnsupportedConstruct, span, message);
			} else {
				let message = format!("the element <{name}> is not supported in a formula");
				items.push(self.skip_element(DiagnosticCode::UnsupportedConstruct, message));
			}
			return;
		}
		match local {
			"oMath" | "oMathPara" => {
				if local == "oMath" {
					self.formulas += 1;
					if self.formulas > 1 {
						let message = "only one formula can be read at a time";
						items.push(self.skip_element(DiagnosticCode::UnsupportedConstruct, message));
						return;
					}
				}
				self.pos += 1;
				self.sink.seg(start, owner, Part::Open, "start tag");
				if self_closing {
					return;
				}
				self.open.push(name);
				let (contents, end) = self.row(owner, depth, false);
				self.open.pop();
				self.end(end, owner, Part::Close, start, name, true);
				items.extend(contents);
			}
			"oMathParaPr" | "argPr" | "ctrlPr" => {
				let span = self.skip_span();
				self.sink.seg(span, owner, Part::Extra, "properties");
			}
			"f" => self.fraction(owner, depth, items),
			"m" | "eqArr" => self.table(local == "m", owner, depth, items),
			"rad" => self.radical(owner, depth, items),
			"sSub" | "sSup" | "sSubSup" => self.scripts(local, owner, depth, items),
			"sPre" => self.left_scripts(owner, depth, items),
			"nary" => self.large_operator(owner, depth, items),
			"func" => self.function(owner, depth, items),
			"d" => self.group(owner, depth, items),
			"acc" | "bar" | "groupChr" => self.accent(local, owner, depth, items),
			"limLow" | "limUpp" => self.limit(local == "limUpp", owner, depth, items),
			"box" => {
				let shape = Shape { spliced: &["e"], ..shape(&["e"]) };
				let mut parts = self.structure(&shape, None, owner, depth);
				self.sink.seg(parts.head, owner, Part::Extra, "start tag");
				items.extend(parts.take(0).into_iter().flat_map(|part| part.items));
				items.append(&mut parts.strays);
			}
			_ => {
				let node = match UNSUPPORTED.iter().find(|(unsupported, _)| *unsupported == local) {
					Some((_, what)) => self.skip_element(
						DiagnosticCode::UnsupportedConstruct,
						format!("{what}, <{name}>, is not supported"),
					),
					None => self.skip_element(
						DiagnosticCode::UnknownName,
						format!("<{name}> does not belong in Office Math here"),
					),
				};
				items.push(node);
			}
		}
	}

	/// Reads the structure whose start tag is the current token. The markup in it is attributed to `id`, or to `owner` if it has no node of its own, except for the start tag and the properties.
	fn structure(&mut self, shape: &Shape, id: Option<NodeId>, owner: NodeId, depth: usize) -> Structure<'a> {
		let Some(&(Token::Start { name, self_closing, .. }, start)) = self.tokens.get(self.pos) else {
			// Only called at a start tag.
			let span = Span::empty(self.offset());
			return Structure {
				properties: Properties::default(),
				parts: Vec::new(),
				more: Vec::new(),
				rows: Vec::new(),
				strays: Vec::new(),
				closed: false,
				head: span,
				span,
			};
		};
		self.pos += 1;
		let local = xml::local_name(name);
		let own = id.unwrap_or(owner);
		let mut found = Structure {
			properties: Properties::default(),
			parts: shape.names.iter().map(|_| None).collect(),
			more: Vec::new(),
			rows: Vec::new(),
			strays: Vec::new(),
			closed: true,
			head: start,
			span: start,
		};
		self.open.push(name);
		let end = loop {
			if self_closing {
				break End::Tag(Span::empty(start.end));
			}
			let Some(&(token, span)) = self.tokens.get(self.pos) else { break End::Input };
			match token {
				Token::Start { name: part, self_closing, .. } if self.is_math(part) => {
					let part_local = xml::local_name(part);
					if part_local.strip_suffix("Pr") == Some(local) {
						let properties = self.properties();
						let at = properties.span.unwrap_or_default();
						if at.start == found.head.end {
							found.head.end = at.end;
						} else {
							self.sink.seg(at, own, Part::Extra, "properties");
						}
						found.properties = properties;
						continue;
					}
					let Some(at) = shape.names.iter().position(|wanted| *wanted == part_local) else {
						self.element(owner, depth + 1, &mut found.strays);
						continue;
					};
					if part_local == "mr" {
						let mut row = self.structure(&CELLS, None, own, depth);
						self.sink.seg(row.head, own, Part::Extra, "start tag");
						found.rows.push(row.take(0).into_iter().chain(row.more).collect());
						found.strays.append(&mut row.strays);
						continue;
					}
					let again = found.parts[at].is_some();
					if again && !(shape.repeats && at + 1 == shape.names.len()) {
						let message = format!("<{name}> has more than one <{part}>");
						found.strays.push(self.skip_element(DiagnosticCode::WrongArity, message));
						continue;
					}
					// One that is hidden is there, and empty.
					let hidden = match part_local {
						"deg" => found.properties.on("degHide"),
						"sub" => local == "nary" && found.properties.on("subHide"),
						"sup" => local == "nary" && found.properties.on("supHide"),
						_ => false,
					};
					if hidden {
						let first = self.pos;
						let span = self.skip_span();
						self.sink.seg(span, own, Part::Extra, "hidden");
						// Whatever the prefix: Word writes `m:`, and other writers need not.
						let has_text = self.tokens[first..self.pos]
							.iter()
							.any(|(token, _)| matches!(token, Token::Text(text) if !text.trim().is_empty()));
						if has_text {
							let message = "this is hidden, and was passed over";
							self.sink.diag(DiagnosticCode::UnsupportedConstruct, span, message);
						}
						continue;
					}
					self.pos += 1;
					if shape.cells {
						let id = self.sink.fresh();
						self.sink.seg(span, id, Part::Open, "start tag");
						let mut items = Vec::new();
						if !self_closing {
							self.open.push(part);
							let (contents, end) = self.row(id, depth + 1, false);
							self.open.pop();
							self.end(end, id, Part::Close, span, part, true);
							items = contents;
						}
						let span = Span::new(span.end, content_end(&self.sink, &items, span.end));
						let filled = Filled { items, span, blank: false, cell: Some(id) };
						if again {
							found.more.push(filled);
						} else {
							found.parts[at] = Some(filled);
						}
						continue;
					}
					let spliced = shape.spliced.contains(&part_local);
					let (of, depth) = if spliced { (owner, depth) } else { (own, depth + 1) };
					self.sink.seg(span, of, Part::Extra, "start tag");
					let in_name = part_local == "fName" || (self.in_name && part_local == "e" && local != "func");
					let outer = std::mem::replace(&mut self.in_name, in_name);
					let (from, blanks) = (span.end, self.blanks);
					// A bar that has scripts is not the first of a pair.
					let loose = spliced || (part_local == "e" && local.starts_with("sS"));
					let items = self.contents(part, self_closing, span, of, depth, loose);
					self.in_name = outer;
					let span = Span::new(from, content_end(&self.sink, &items, from));
					let filled = Filled { blank: items.is_empty() && self.blanks > blanks, span, items, cell: None };
					if again {
						found.more.push(filled);
					} else {
						found.parts[at] = Some(filled);
					}
				}
				Token::Text(text) if text.trim().is_empty() => {
					self.pos += 1;
					self.sink.seg(span, own, Part::Extra, "white space");
				}
				Token::Ignorable => {
					self.pos += 1;
					self.sink.seg(span, own, Part::Extra, "comment");
				}
				Token::End { name: end } => {
					if end == name {
						self.pos += 1;
						break End::Tag(span);
					}
					if self.open.contains(&end) {
						break End::Implied;
					}
					self.pos += 1;
					self.sink.seg(span, own, Part::Extra, "end tag");
					self.sink.diag(DiagnosticCode::Syntax, span, format!("</{end}> matches no open element"));
				}
				Token::Start { .. } => self.element(owner, depth + 1, &mut found.strays),
				Token::Partial => {
					self.pos += 1;
					let message = "this markup is cut off by the end of the input";
					found.strays.push(self.unknown(span, DiagnosticCode::PartialToken, message));
				}
				Token::Text(_) | Token::CData | Token::Stray => {
					self.pos += 1;
					let message = format!("this does not belong directly in <{name}>");
					found.strays.push(self.unknown(span, DiagnosticCode::UnexpectedToken, message));
				}
			}
		};
		self.open.pop();
		let part = if id.is_some() { Part::Close } else { Part::Extra };
		let has_flag = matches!(local, "f" | "rad" | "m" | "eqArr");
		found.closed = self.end(end, own, part, start, name, !has_flag);
		found.span = Span::new(start.start, self.offset());
		for (at, part) in shape.names.iter().enumerate() {
			let hidden = match *part {
				"sub" => found.properties.on("subHide"),
				"sup" => found.properties.on("supHide"),
				_ => false,
			};
			if found.closed && found.parts[at].is_none() && !hidden && !shape.optional.contains(part) {
				let message = format!("<{name}> needs a part named {part}, and this one has none");
				self.sink.diag(DiagnosticCode::WrongArity, start, message);
			}
		}
		found
	}

	/// Reads the properties whose start tag is the current token.
	fn properties(&mut self) -> Properties<'a> {
		let first = self.pos;
		let span = self.skip_span();
		let mut values = Vec::new();
		let mut level = 0usize;
		for &(token, _) in &self.tokens[first..self.pos] {
			match token {
				Token::Start { name, attributes, self_closing } => {
					// What a matrix says of its columns is further in.
					if (level == 1 || matches!(xml::local_name(name), "mc" | "count" | "mcJc")) && self.is_math(name) {
						let value = xml::attribute(attributes, "val");
						let value = value.map(|raw| xml::decode(raw, xml::XML_ENTITIES).0);
						values.push((xml::local_name(name), value));
					}
					level += usize::from(!self_closing);
				}
				Token::End { .. } => level = level.saturating_sub(1),
				_ => {}
			}
		}
		Properties { span: Some(span), values }
	}

	/// A row for a part, which is empty if the part is not there.
	fn part(&mut self, part: Option<Filled>, otherwise: usize) -> Node {
		match part {
			Some(Filled { items, span, .. }) => self.sink.node(NodeKind::Row(items), span),
			None => self.sink.empty_row(otherwise),
		}
	}

	/// What scripts or marks are on: the only item of a part, or all of it as one.
	fn base(&mut self, part: Option<Filled>, otherwise: usize) -> Node {
		match part {
			Some(Filled { mut items, .. }) if items.len() == 1 => items.remove(0),
			part => self.part(part, otherwise),
		}
	}

	fn push(&mut self, node: Node, depth: usize, items: &mut Vec<Node>) {
		let node = self.sink.item(node, depth);
		items.push(node);
	}

	fn fraction(&mut self, owner: NodeId, depth: usize, items: &mut Vec<Node>) {
		// What kind it is decides what the parts are.
		let kind = self.peek_properties();
		let is = |value| kind.is("type", value);
		let stacked = is("noBar");
		if is("skw") {
			let message = "a fraction with a slanted line is not supported".to_string();
			items.push(self.skip_element(DiagnosticCode::UnsupportedConstruct, message));
			return;
		}
		if is("lin") {
			// `a/b` on the line: two things with a slash between them.
			let shape = Shape { spliced: &["num", "den"], ..shape(&["num", "den"]) };
			let mut parts = self.structure(&shape, None, owner, depth);
			items.extend(parts.take(0).into_iter().flat_map(|part| part.items));
			let slash = self.sink.node(NodeKind::Operator(SLASH.to_string()), parts.head);
			self.sink.seg(parts.head, slash.id, Part::Atom, "slash");
			items.push(slash);
			items.extend(parts.take(1).into_iter().flat_map(|part| part.items));
			items.append(&mut parts.strays);
			return;
		}
		let id = self.sink.fresh();
		let mut parts = self.structure(&shape(&["num", "den"]), Some(id), owner, depth);
		self.sink.seg(parts.head, id, Part::Open, "start tag");
		let (numerator, denominator) = (parts.take(0), parts.take(1));
		let numerator = self.part(numerator, parts.head.end);
		let denominator = denominator.map(|part| Box::new(self.part(Some(part), parts.span.end)));
		let closed = parts.closed && denominator.is_some();
		let kind = if stacked {
			NodeKind::Stack { upper: Box::new(numerator), lower: denominator, closed }
		} else {
			NodeKind::Fraction { numerator: Box::new(numerator), denominator, closed }
		};
		let node = self.sink.node_with(id, kind, parts.span);
		self.push(node, depth, items);
		items.append(&mut parts.strays);
	}

	/// `<m:m>`, if it is a `matrix`, or `<m:eqArr>`, equations one under another, in which `&` divides the columns: at the right and at the left by turns, so that what comes after every other one is lined up. Without one, Word sets them in the middle.
	fn table(&mut self, matrix: bool, owner: NodeId, depth: usize, items: &mut Vec<Node>) {
		let id = self.sink.fresh();
		let from = self.sink.mark();
		let shape = if matrix { Shape { repeats: true, optional: &["mr"], ..shape(&["mr"]) } } else { CELLS };
		let mut parts = self.structure(&shape, Some(id), owner, depth);
		self.sink.seg(parts.head, id, Part::Open, "start tag");
		let mut rows: Vec<Vec<Node>> = Vec::new();
		let mut columns = Vec::new();
		if matrix {
			for cells in std::mem::take(&mut parts.rows) {
				rows.push(cells.into_iter().map(|cell| self.cell(cell)).collect());
			}
			columns = matrix_columns(&parts.properties);
		} else {
			let mut separators = HashSet::new();
			for line in parts.take(0).into_iter().chain(std::mem::take(&mut parts.more)) {
				let Filled { items, span, cell: Some(first), .. } = line else { continue };
				rows.push(self.sink.cells(first, items, divides_columns, &mut separators, [span.start, span.end]));
			}
			self.sink.begin_cells(from, &separators);
			let width = rows.iter().map(Vec::len).max().unwrap_or(0);
			if width > 1 {
				columns.extend([Align::Right, Align::Left].into_iter().cycle().take(width).map(Column::new));
			}
		}
		if rows.is_empty() {
			rows.push(Vec::new());
		}
		for cells in rows.iter_mut().filter(|cells| cells.is_empty()) {
			cells.push(self.sink.empty_row(parts.head.end));
		}
		let columns = fit_columns(&rows, columns);
		let node = self.sink.node_with(id, NodeKind::Table { rows, columns, closed: parts.closed }, parts.span);
		self.push(node, depth, items);
		items.append(&mut parts.strays);
	}

	/// The cell of a matrix that was read as `cell`.
	fn cell(&mut self, cell: Filled) -> Node {
		let Filled { items, span, cell, .. } = cell;
		let id = cell.unwrap_or_else(|| self.sink.fresh());
		self.sink.node_with(id, NodeKind::Row(items), span)
	}

	/// The properties of the structure whose start tag is the current token, without reading them.
	fn peek_properties(&mut self) -> Properties<'a> {
		let here = self.pos;
		self.pos += 1;
		while matches!(self.tokens.get(self.pos), Some((Token::Ignorable, _)))
			|| matches!(self.tokens.get(self.pos), Some((Token::Text(text), _)) if text.trim().is_empty())
		{
			self.pos += 1;
		}
		let properties = match self.tokens.get(self.pos) {
			Some((Token::Start { name, .. }, _)) if self.is_math(name) && name.ends_with("Pr") => self.properties(),
			_ => Properties::default(),
		};
		self.pos = here;
		properties
	}

	fn radical(&mut self, owner: NodeId, depth: usize, items: &mut Vec<Node>) {
		let id = self.sink.fresh();
		let shape = Shape { optional: &["deg"], ..shape(&["deg", "e"]) };
		let mut parts = self.structure(&shape, Some(id), owner, depth);
		self.sink.seg(parts.head, id, Part::Open, "start tag");
		// With no degree it is a square root (22.1.2.26). One that is there and empty is still to be filled in.
		let (degree, radicand) = (parts.take(0), parts.take(1));
		let index = degree.map(|part| Box::new(self.part(Some(part), parts.head.end)));
		let radicand = Box::new(self.part(radicand, parts.span.end));
		let node = self.sink.node_with(id, NodeKind::Radical { index, radicand, closed: parts.closed }, parts.span);
		self.push(node, depth, items);
		items.append(&mut parts.strays);
	}

	fn scripts(&mut self, local: &str, owner: NodeId, depth: usize, items: &mut Vec<Node>) {
		let from = self.sink.mark();
		let id = self.sink.fresh();
		let names = match local {
			"sSub" => shape(&["e", "sub"]),
			"sSup" => shape(&["e", "sup"]),
			_ => shape(&["e", "sub", "sup"]),
		};
		let mut parts = self.structure(&names, Some(id), owner, depth);
		self.sink.seg(parts.head, id, Part::Open, "start tag");
		let base = parts.take(0);
		let mut base = self.base(base, parts.head.end);
		// Evaluated at: Word writes the bar as the right delimiter of a group with no left one, and puts the scripts on the group. The tree has what is evaluated, and then the bar with the scripts, as LaTeX's `\left. x \right|_0^1` is read.
		if let NodeKind::Group { open, body, close: Some(close) } = &mut base.kind
			&& open.is_empty()
			&& (close == BAR || close == DOUBLE_BAR)
		{
			let bar = std::mem::take(close);
			if let NodeKind::Row(inside) = &mut body.kind {
				items.append(inside);
			}
			self.sink.demote(from, base.id);
			let at = Span::empty(self.sink.span(base.id).end);
			base = self.sink.node_with(base.id, NodeKind::Operator(bar), at);
		}
		if base.is_empty_row() {
			let message = "the script has nothing to attach to";
			self.gaps.push((id, self.sink.span(base.id), DiagnosticCode::MissingBase, message));
		}
		let mut script = |at: usize, parser: &mut Self| {
			let part = parts.take(at);
			Some(Box::new(parser.part(part, parts.span.end)))
		};
		let (sub, sup) = match local {
			"sSub" => (script(1, self), None),
			"sSup" => (None, script(1, self)),
			_ => (script(1, self), script(2, self)),
		};
		let node =
			self.sink.node_with(id, NodeKind::Scripts { base: Box::new(base), sub, sup, open: None }, parts.span);
		self.push(node, depth, items);
		items.append(&mut parts.strays);
	}

	/// Scripts on the left, which the tree has before what they belong to.
	fn left_scripts(&mut self, owner: NodeId, depth: usize, items: &mut Vec<Node>) {
		let id = self.sink.fresh();
		let shape = Shape { spliced: &["e"], ..shape(&["sub", "sup", "e"]) };
		let mut parts = self.structure(&shape, Some(id), owner, depth);
		self.sink.seg(parts.head, id, Part::Open, "start tag");
		let (sub, sup, base) = (parts.take(0), parts.take(1), parts.take(2));
		// One that is meant to be empty is not there.
		let mut script = |part: Option<Filled>| {
			part.filter(|part| !part.blank).map(|part| Box::new(self.part(Some(part), parts.head.end)))
		};
		let (sub, mut sup) = (script(sub), script(sup));
		if sub.is_none() && sup.is_none() {
			sup = Some(Box::new(self.sink.empty_row(parts.head.end)));
		}
		let empty = Box::new(self.sink.empty_row(parts.head.end));
		let end = base.as_ref().map_or(parts.span.end, |base| base.span.start);
		let kind = NodeKind::Scripts { base: empty, sub, sup, open: None };
		let node = self.sink.node_with(id, kind, Span::new(parts.span.start, end.max(parts.span.start)));
		let base =
			base.unwrap_or(Filled { items: Vec::new(), span: Span::empty(parts.span.end), blank: false, cell: None });
		if base.items.is_empty() {
			self.gaps.push((id, base.span, DiagnosticCode::MissingBase, "the script has nothing to attach to"));
		}
		self.push(node, depth, items);
		items.extend(base.items);
		items.append(&mut parts.strays);
	}

	/// A sum, an integral, or another large operator.
	fn large_operator(&mut self, owner: NodeId, depth: usize, items: &mut Vec<Node>) {
		let from = self.sink.mark();
		let id = self.sink.fresh();
		let shape = Shape { spliced: &["e"], ..shape(&["sub", "sup", "e"]) };
		let mut parts = self.structure(&shape, Some(id), owner, depth);
		let sign = canonical_operator(parts.properties.character("chr", INTEGRAL)).to_string();
		let (sub, sup, operand) = (parts.take(0), parts.take(1), parts.take(2));
		let scripted = sub.is_some() || sup.is_some();
		// Where the limits go if that is not said is a setting of the document, `m:intLim` and `m:naryLim`. These are what Word sets.
		let beside = match parts.properties.get("limLoc") {
			Some(place) => place.is_some_and(|place| place.trim() == "subSup"),
			None => is_integral(&sign),
		};
		let base_id = if scripted { self.sink.fresh() } else { id };
		self.sink.seg(parts.head, base_id, if sign.is_empty() { Part::Extra } else { Part::Atom }, "operator");
		let base = if sign.is_empty() {
			self.sink.node_with(base_id, NodeKind::Row(Vec::new()), Span::empty(parts.head.end))
		} else {
			self.sink.node_with(base_id, NodeKind::Operator(sign), parts.head)
		};
		let nothing = Filled { items: Vec::new(), span: Span::empty(parts.span.end), blank: false, cell: None };
		let operand = operand.unwrap_or(nothing);
		let span = Span::new(parts.span.start, operand.span.start.max(parts.head.end));
		let node = if !scripted {
			if base.row_items().is_some() {
				// No sign and no limits: there is nothing here but the rest.
				self.sink.reassign(from, id, owner);
				None
			} else {
				Some(base)
			}
		} else {
			let mut row = |part: Option<Filled>| part.map(|part| self.part(Some(part), parts.head.end));
			let (sub, sup) = (row(sub), row(sup));
			if beside {
				let kind = NodeKind::Scripts {
					base: Box::new(base),
					sub: sub.map(Box::new),
					sup: sup.map(Box::new),
					open: None,
				};
				Some(self.sink.node_with(id, kind, span))
			} else {
				Some(modify(&mut self.sink, from, id, base, Modifiers { under: sub, over: sup, open: None }, span))
			}
		};
		if let Some(node) = node {
			if operand.items.is_empty() && !operand.blank {
				let message = "there is nothing here for the operator to apply to";
				self.gaps.push((node.id, operand.span, DiagnosticCode::MissingOperand, message));
			}
			self.push(node, depth, items);
		}
		items.extend(operand.items);
		items.append(&mut parts.strays);
	}

	fn function(&mut self, owner: NodeId, depth: usize, items: &mut Vec<Node>) {
		let shape = Shape { spliced: &["fName", "e"], ..shape(&["fName", "e"]) };
		let mut parts = self.structure(&shape, None, owner, depth);
		self.sink.seg(parts.head, owner, Part::Extra, "start tag");
		let (name, argument) = (parts.take(0), parts.take(1));
		if let Some(name) = name {
			if name.items.is_empty() {
				let message = "the function has no name";
				self.sink.diag(DiagnosticCode::MissingOperand, name.span, message);
			}
			items.extend(name.items);
		}
		if let Some(argument) = argument {
			if argument.items.is_empty() && !argument.blank {
				let message = "there is nothing here for the function to apply to";
				self.sink.diag(DiagnosticCode::MissingOperand, argument.span, message);
			}
			items.extend(argument.items);
		}
		items.append(&mut parts.strays);
	}

	/// Delimiters and what is in them.
	fn group(&mut self, owner: NodeId, depth: usize, items: &mut Vec<Node>) {
		let id = self.sink.fresh();
		let shape = Shape { repeats: true, ..shape(&["e"]) };
		let properties = self.peek_properties();
		let delimiter = |name: &str, absent: &str| match properties.character(name, absent) {
			"\u{2223}" => BAR.to_string(),
			PARALLEL => DOUBLE_BAR.to_string(),
			other => canonical_operator(other).to_string(),
		};
		let (open, close) = (delimiter("begChr", "("), delimiter("endChr", ")"));
		// The tree has no group without a left delimiter, or with one that this crate does not know.
		let known = |op: &str| op == BAR || op == DOUBLE_BAR || operator_class(op) == OperatorClass::Open;
		let closes = |op: &str| {
			op == BAR || op == DOUBLE_BAR || matches!(operator_class(op), OperatorClass::Open | OperatorClass::Close)
		};
		// An empty `begChr` is a left delimiter that prints nothing, as LaTeX's `\left.` is: a group, if something closes it.
		let is_group =
			if open.is_empty() { closes(&close) } else { known(&open) && (close.is_empty() || closes(&close)) };
		let own = is_group.then_some(id);
		let shape = if is_group { shape } else { Shape { spliced: &["e"], ..shape } };
		let mut parts = self.structure(&shape, own, owner, depth);
		let first = parts.take(0);
		let start = first.as_ref().map_or(parts.head.end, |part| part.span.start);
		let mut body = first.map_or(Vec::new(), |part| part.items);
		// What separates the parts, if there are several.
		let separator = match parts.properties.character("sepChr", "|") {
			"\u{2502}" | "\u{2223}" => BAR.to_string(),
			other => canonical_operator(other).to_string(),
		};
		for part in std::mem::take(&mut parts.more) {
			if !separator.is_empty() {
				let at = Span::empty(content_end(&self.sink, &body, start));
				body.push(self.sink.node(NodeKind::Operator(separator.clone()), at));
			}
			body.extend(part.items);
		}
		if is_group {
			self.sink.seg(parts.head, id, Part::Open, "left delimiter");
			let end = content_end(&self.sink, &body, start).max(start);
			let body = Box::new(self.sink.node(NodeKind::Row(body), Span::new(start, end)));
			// An empty `endChr` is a delimiter that prints nothing, as Word writes for a brace on the left of cases: closed all the same.
			let close = parts.closed.then_some(close);
			let node = self.sink.node_with(id, NodeKind::Group { open, body, close }, parts.span);
			self.push(node, depth, items);
		} else {
			// The delimiters are signs like any others.
			let left = (!open.is_empty()).then(|| self.sink.node_with(id, NodeKind::Operator(open), parts.head));
			let of = left.as_ref().map_or(owner, |left| left.id);
			let part = if left.is_some() { Part::Atom } else { Part::Extra };
			let at = self.sink.mark();
			self.sink.seg(parts.head, of, part, "left delimiter");
			if let Some(left) = &left {
				// It may open a group with what comes after it, or close one that is open before it.
				self.delimiters.add(left.id, at..at + 1, at);
			}
			items.extend(left);
			items.extend(body);
			if parts.closed && !close.is_empty() {
				let at = Span::empty(parts.span.end);
				let close = self.sink.node(NodeKind::Operator(close), at);
				items.push(close);
			}
		}
		items.append(&mut parts.strays);
	}

	/// A mark over or under an expression.
	fn accent(&mut self, local: &str, owner: NodeId, depth: usize, items: &mut Vec<Node>) {
		let from = self.sink.mark();
		let id = self.sink.fresh();
		let mut parts = self.structure(&shape(&["e"]), Some(id), owner, depth);
		let (sign, over) = match local {
			"acc" => (parts.properties.character("chr", "\u{0302}"), true),
			"bar" => (MACRON, parts.properties.is("pos", "top")),
			_ => (parts.properties.character("chr", BRACE_UNDER), parts.properties.is("pos", "top")),
		};
		let signs = match sign {
			"" => Vec::new(),
			DOUBLE_OVERLINE => vec![MACRON; 2],
			sign => vec![canonical_operator(sign)],
		};
		let signs: Vec<String> = signs.into_iter().map(str::to_string).collect();
		let base = parts.take(0);
		if signs.is_empty() {
			self.sink.seg(parts.head, owner, Part::Extra, "start tag");
			self.sink.reassign(from, id, owner);
			items.extend(base.into_iter().flat_map(|part| part.items));
			items.append(&mut parts.strays);
			return;
		}
		// The sign is in the properties, if it is written at all.
		let start = self.tokens_start(parts.head);
		self.sink.seg(start, id, Part::Open, "start tag");
		let properties = Span::new(start.end, parts.head.end);
		let marks: Vec<Node> =
			signs.into_iter().map(|sign| self.sink.node(NodeKind::Operator(sign), properties)).collect();
		self.sink.seg(properties, marks[0].id, Part::Atom, "mark");
		let row = self.sink.node(NodeKind::Row(marks), properties);
		let base = self.base(base, parts.head.end);
		let modifiers = if over {
			Modifiers { over: Some(row), ..Modifiers::default() }
		} else {
			Modifiers { under: Some(row), ..Modifiers::default() }
		};
		let node = modify(&mut self.sink, from, id, base, modifiers, parts.span);
		self.push(node, depth, items);
		items.append(&mut parts.strays);
	}

	/// The start tag that `head` begins with.
	fn tokens_start(&self, head: Span) -> Span {
		let at = self.tokens.partition_point(|(_, span)| span.start < head.start);
		self.tokens.get(at).map_or(head, |(_, span)| *span)
	}

	fn limit(&mut self, over: bool, owner: NodeId, depth: usize, items: &mut Vec<Node>) {
		let from = self.sink.mark();
		let id = self.sink.fresh();
		let mut parts = self.structure(&shape(&["e", "lim"]), Some(id), owner, depth);
		self.sink.seg(parts.head, id, Part::Open, "start tag");
		let (base, limit) = (parts.take(0), parts.take(1));
		let base = self.base(base, parts.head.end);
		let limit = Some(self.part(limit, parts.span.end));
		let modifiers = if over {
			Modifiers { over: limit, ..Modifiers::default() }
		} else {
			Modifiers { under: limit, ..Modifiers::default() }
		};
		let node = modify(&mut self.sink, from, id, base, modifiers, parts.span);
		self.push(node, depth, items);
		items.append(&mut parts.strays);
	}

	/// Reads the `<m:r>` whose start tag is the current token.
	fn run(&mut self, owner: NodeId, glyphs: &mut Vec<Glyph>, items: &mut Vec<Node>, depth: usize) {
		let Some(&(Token::Start { name, self_closing, .. }, start)) = self.tokens.get(self.pos) else { return };
		self.pos += 1;
		self.sink.seg(start, owner, Part::Extra, "start tag");
		if self_closing {
			return;
		}
		let mut style = Style::default();
		self.open.push(name);
		let end = loop {
			let Some(&(token, span)) = self.tokens.get(self.pos) else { break End::Input };
			match token {
				Token::Start { name: inner, self_closing, .. } => match xml::local_name(inner) {
					"rPr" if self.is_math(inner) => {
						let properties = self.properties();
						self.sink.seg(properties.span.unwrap_or(span), owner, Part::Extra, "properties");
						style = self.style(&properties);
					}
					"rPr" | "lastRenderedPageBreak" => {
						let span = self.skip_span();
						self.sink.seg(span, owner, Part::Extra, "properties");
					}
					"t" => {
						self.pos += 1;
						self.sink.seg(span, owner, Part::Extra, "start tag");
						if !self_closing {
							self.run_text(inner, span, style, owner, glyphs);
						}
					}
					"br" | "tab" | "cr" => {
						let span = self.skip_span();
						glyphs.push(Glyph { c: ' ', span, style });
					}
					_ => {
						self.flush(glyphs, items, owner, depth);
						let message = format!("<{inner}> is not supported in a run");
						items.push(self.skip_element(DiagnosticCode::UnsupportedConstruct, message));
					}
				},
				Token::End { name: end } => {
					if end == name {
						self.pos += 1;
						break End::Tag(span);
					}
					if self.open.contains(&end) {
						break End::Implied;
					}
					self.pos += 1;
					self.sink.seg(span, owner, Part::Extra, "end tag");
					self.sink.diag(DiagnosticCode::Syntax, span, format!("</{end}> matches no open element"));
				}
				Token::Ignorable => {
					self.pos += 1;
					self.sink.seg(span, owner, Part::Extra, "comment");
				}
				Token::Text(text) if text.trim().is_empty() => {
					self.pos += 1;
					self.sink.seg(span, owner, Part::Extra, "white space");
				}
				_ => {
					self.pos += 1;
					self.flush(glyphs, items, owner, depth);
					let (code, message) = match token {
						Token::Partial => {
							(DiagnosticCode::PartialToken, "this markup is cut off by the end of the input")
						}
						_ => (DiagnosticCode::UnexpectedToken, "the text of a run must be in <m:t>"),
					};
					items.push(self.unknown(span, code, message));
				}
			}
		};
		self.open.pop();
		self.end(end, owner, Part::Extra, start, name, true);
	}

	fn style(&mut self, properties: &Properties) -> Style {
		let normal = properties.on("nor");
		let script = properties.get("scr").flatten().map(str::trim);
		let bold = properties.is("sty", "b") || properties.is("sty", "bi");
		// Office Math names its typefaces as MathML does, apart from bold, which it gives on its own.
		let variant = match script {
			None | Some("roman") => Variant::Plain,
			Some(name @ ("double-struck" | "script" | "fraktur" | "sans-serif")) => Variant::named(name),
			Some(_) => Variant::Unknown,
		};
		let face = match if bold { variant.bold() } else { variant } {
			Variant::Plain => None,
			Variant::Face(face) => Some(face),
			// Bold Fraktur and the like are not written; the face without the bold is kept.
			Variant::WithoutBold(face) => {
				if !normal {
					self.typeface_not_supported(properties, faces::BOLD_LEFT_OUT);
				}
				Some(face)
			}
			Variant::Unknown => {
				if !normal {
					self.typeface_not_supported(
						properties,
						"this typeface is not supported; the letters were read as plain",
					);
				}
				None
			}
		};
		Style {
			normal,
			upright: face.is_none() && (properties.is("sty", "p") || properties.is("sty", "b")),
			literal: properties.on("lit"),
			face: face.filter(|_| !normal),
		}
	}

	fn typeface_not_supported(&mut self, properties: &Properties, message: &'static str) {
		self.sink.diag(DiagnosticCode::UnsupportedConstruct, properties.span.unwrap_or_default(), message);
	}

	/// The characters of an `<m:t>` whose start tag was just consumed.
	fn run_text(&mut self, name: &'a str, start: Span, style: Style, owner: NodeId, glyphs: &mut Vec<Glyph>) {
		loop {
			let Some(&(token, span)) = self.tokens.get(self.pos) else {
				self.sink.diag(DiagnosticCode::UnclosedDelimiter, start, format!("<{name}> is not closed"));
				return;
			};
			match token {
				Token::Text(text) => {
					self.pos += 1;
					self.characters(text, span, style, glyphs);
				}
				Token::End { name: end } => {
					if end != name && self.open.contains(&end) {
						self.sink.diag(DiagnosticCode::Syntax, start, format!("<{name}> has no end tag of its own"));
						return;
					}
					self.pos += 1;
					self.sink.seg(span, owner, Part::Extra, "end tag");
					if end == name {
						return;
					}
					self.sink.diag(DiagnosticCode::Syntax, span, format!("</{end}> matches no open element"));
				}
				Token::Ignorable => {
					self.pos += 1;
					self.sink.seg(span, owner, Part::Extra, "comment");
				}
				_ => {
					let span = if matches!(token, Token::Start { .. }) {
						self.skip_span()
					} else {
						self.pos += 1;
						span
					};
					self.sink.seg(span, owner, Part::Extra, "markup");
					let (code, message) = match token {
						Token::Partial => {
							(DiagnosticCode::PartialToken, "this markup is cut off by the end of the input")
						}
						Token::Stray => (DiagnosticCode::Syntax, "this does not belong here and was passed over"),
						_ => (DiagnosticCode::UnsupportedConstruct, "markup inside text was passed over"),
					};
					self.sink.diag(code, span, message);
				}
			}
		}
	}

	/// Adds the characters of `text`, which is at `span`.
	fn characters(&mut self, text: &'a str, span: Span, style: Style, glyphs: &mut Vec<Glyph>) {
		let mut at = 0;
		while let Some(c) = text[at..].chars().next() {
			let mut len = c.len_utf8();
			let mut meant = c;
			if c == '&' {
				let reference = text[at..].bytes().take(13).position(|b| b == b';').map(|end| &text[at..=at + end]);
				let decoded = reference.map(|reference| (reference, xml::decode(reference, xml::XML_ENTITIES)));
				match decoded {
					Some((reference, (decoded, unknown))) if unknown.is_empty() => {
						len = reference.len();
						meant = decoded.chars().next().unwrap_or(c);
					}
					_ => {
						let at = Span::new(span.start + at, span.start + at + len);
						let message =
							"this does not begin a character reference that is known, and was kept as written";
						self.sink.diag(DiagnosticCode::UnknownName, at, message);
					}
				}
			}
			// A digit in a face is the plain digit in a run in that face, as Word writes a bold one.
			let (meant, style) = match faces::split_digit(meant) {
				Some((face, digit)) => (digit, Style { face: Some(face), ..style }),
				None => (meant, style),
			};
			// So is a decimal point between two such digits.
			if let [.., digit, point] = glyphs.as_mut_slice()
				&& point.c == '.'
				&& digit.c.is_ascii_digit()
				&& digit.style.face.is_some()
				&& digit.style == style
				&& meant.is_ascii_digit()
			{
				point.style = style;
			}
			glyphs.push(Glyph { c: meant, span: Span::new(span.start + at, span.start + at + len), style });
			at += len;
		}
	}

	/// Divides the text that has been collected and adds it to `items`.
	fn flush(&mut self, glyphs: &mut Vec<Glyph>, items: &mut Vec<Node>, owner: NodeId, depth: usize) {
		let glyphs = std::mem::take(glyphs);
		self.tokens(&glyphs, items, owner, depth);
	}

	fn tokens(&mut self, glyphs: &[Glyph], items: &mut Vec<Node>, owner: NodeId, depth: usize) {
		let mut i = 0;
		// Where the characters of this style end.
		let mut end = 0;
		while i < glyphs.len() {
			let Glyph { c, span, style } = glyphs[i];
			let rest = &glyphs[i..];
			if i >= end {
				end = i + rest.iter().take_while(|glyph| glyph.style == style).count();
			}
			let alike = end - i;
			let len = if style.normal {
				self.words(&rest[..alike], items, owner);
				alike
			} else if is_space(c) || matches!(c, BLANK_PART | '\u{200C}' | '\u{200D}' | '\u{FEFF}') {
				self.sink.seg(span, owner, Part::Extra, "space");
				self.blanks += usize::from(c == BLANK_PART);
				1
			} else if let Some(len) = numeral(&rest[..alike]).filter(|_| !style.literal) {
				let text: String = rest[..len].iter().map(|glyph| glyph.c).collect();
				let styled = style.face.and_then(|face| faces::styled_number(face, &text));
				if let (Some(face), None) = (style.face, &styled) {
					let message = format!("Unicode has no {} digits; the numeral was read as plain", face.name());
					self.sink.diag(DiagnosticCode::UnsupportedConstruct, cover(&rest[..len]), message);
				}
				let node = self.sink.node(NodeKind::Number(styled.unwrap_or(text)), cover(&rest[..len]));
				for (k, glyph) in rest[..len].iter().enumerate() {
					self.sink.seg(glyph.span, node.id, Part::Char(k as u32), "digit");
				}
				items.push(node);
				len
			} else if characters::is_notation(c) && !style.literal {
				self.notation(&rest[..alike], items, depth)
			} else if is_letter(c) {
				self.letters(&rest[..alike], items)
			} else {
				self.sign(&rest[..alike], items)
			};
			i += len;
		}
	}

	/// Text that is not mathematics.
	fn words(&mut self, glyphs: &[Glyph], items: &mut Vec<Node>, owner: NodeId) {
		let is_empty = |glyph: &Glyph| glyph.c.is_whitespace() || glyph.c == BLANK_PART;
		let Some(first) = glyphs.iter().position(|glyph| !is_empty(glyph)) else {
			glyphs.iter().for_each(|glyph| self.sink.seg(glyph.span, owner, Part::Extra, "space"));
			return;
		};
		let last = glyphs.iter().rposition(|glyph| !is_empty(glyph)).unwrap_or(first);
		let id = self.sink.fresh();
		if glyphs[first..=last].iter().map(|glyph| glyph.c).eq(MODULO.chars()) {
			for glyph in glyphs[..first].iter().chain(&glyphs[last + 1..]) {
				self.sink.seg(glyph.span, id, Part::Extra, "space");
			}
			self.whole(&glyphs[first..=last], id, "name");
			let name = NodeKind::Identifier(MODULO.to_string());
			items.push(self.sink.node_with(id, name, cover(&glyphs[first..=last])));
			return;
		}
		let mut text = String::new();
		let mut count = 0;
		let mut space = false;
		for (i, glyph) in glyphs.iter().enumerate() {
			if is_empty(glyph) {
				space = (first..last).contains(&i);
				self.sink.seg(glyph.span, id, Part::Extra, "space");
				continue;
			}
			if std::mem::take(&mut space) {
				text.push(' ');
				count += 1;
			}
			text.push(glyph.c);
			self.sink.seg(glyph.span, id, Part::Char(count), "text");
			count += 1;
		}
		let node = self.sink.node_with(id, NodeKind::Text(text), cover(&glyphs[first..=last]));
		items.push(node);
	}

	/// Letters: one identifier each, unless they are upright, as a name is. Upright letters are a name, a unit, or a word only up to [`LONGEST_WORD`] of them.
	fn letters(&mut self, glyphs: &[Glyph], items: &mut Vec<Node>) -> usize {
		let style = glyphs[0].style;
		// Letters that are not upright are not looked at together, and that is most of them.
		let together = if style.upright || self.in_name { glyphs } else { &glyphs[..1] };
		let word: String =
			together.iter().map(|glyph| glyph.c).take_while(char::is_ascii_alphabetic).take(LONGEST_WORD + 1).collect();
		if word.len() > LONGEST_WORD && !self.in_name {
			// Too long for a name, a unit, or a word: letters, each of them, read at once so that the rest is not looked at again for each.
			let run = together.iter().take_while(|glyph| glyph.c.is_ascii_alphabetic()).count();
			glyphs[..run].iter().for_each(|glyph| self.letter(glyph, items));
			return run;
		}
		let len = word.len();
		if len > 1 {
			let span = cover(&glyphs[..len]);
			if is_function_name(&word) || self.in_name {
				let node = self.sink.node(NodeKind::Identifier(word), span);
				self.whole(&glyphs[..len], node.id, "name");
				items.push(node);
				return len;
			}
			// Other upright letters side by side are most often a unit.
			if word.bytes().any(|b| b.is_ascii_lowercase()) && spells(&word) != Spells::Nothing {
				let node = self.sink.node(NodeKind::Text(word), span);
				for (k, glyph) in glyphs[..len].iter().enumerate() {
					self.sink.seg(glyph.span, node.id, Part::Char(k as u32), "text");
				}
				items.push(node);
				return len;
			}
		}
		self.letter(&glyphs[0], items);
		1
	}

	/// A letter that is an identifier of its own.
	fn letter(&mut self, glyph: &Glyph, items: &mut Vec<Node>) {
		let Glyph { c, span, style } = *glyph;
		let styled =
			style.face.and_then(|face| faces::styled(face, c).filter(|_| letters::letter_spelling(c).is_some()));
		if style.face.is_some() && styled.is_none() {
			let message = "the typeface of this letter is not supported; it was read as plain";
			self.sink.diag(DiagnosticCode::UnsupportedConstruct, span, message);
		}
		let node = self.sink.node(NodeKind::Identifier(styled.unwrap_or(c).to_string()), span);
		self.sink.seg(span, node.id, Part::Atom, "letter");
		items.push(node);
	}

	/// Records that the characters of `glyphs` are one thing, whatever runs they are divided into.
	fn whole(&mut self, glyphs: &[Glyph], node: NodeId, label: &'static str) {
		if glyphs.windows(2).all(|pair| pair[0].span.end == pair[1].span.start) {
			self.sink.seg(cover(glyphs), node, Part::Atom, label);
			return;
		}
		for (k, glyph) in glyphs.iter().enumerate() {
			self.sink.seg(glyph.span, node, if k == 0 { Part::Atom } else { Part::Extra }, label);
		}
	}

	/// A sign that is not a letter or a numeral.
	fn sign(&mut self, glyphs: &[Glyph], items: &mut Vec<Node>) -> usize {
		let mut text = glyphs[0].c.to_string();
		let mut len = 1;
		if glyphs.get(1).is_some_and(|glyph| glyph.c == '\u{0338}') {
			text.push('\u{0338}');
			len = 2;
		} else if text == "_" {
			len = glyphs.iter().take_while(|glyph| glyph.c == '_').count();
			text = "_".repeat(len);
		}
		let sign = canonical_operator(&text);
		if prime_count(sign) > 0 {
			return self.primes(glyphs, items);
		}
		if sign == DEGREE {
			return self.degree(glyphs, items);
		}
		let span = cover(&glyphs[..len]);
		if glyphs[0].style.literal && is_dash(sign) {
			// It is not an operator, so it is no minus sign.
			let node = self.sink.node(NodeKind::Text(sign.to_string()), span);
			self.sink.seg(span, node.id, Part::Char(0), "dash");
			items.push(node);
			return len;
		}
		let kind = if is_sign_identifier(sign) {
			NodeKind::Identifier(sign.to_string())
		} else {
			// U+2011 is a hyphen that does not end a line.
			NodeKind::Operator(if sign == "\u{2011}" { MINUS } else { sign }.to_string())
		};
		let first = self.sink.mark();
		let node = self.sink.node(kind, span);
		self.whole(&glyphs[..len], node.id, "sign");
		self.delimiters.add(node.id, first..first + 1, first);
		items.push(node);
		len
	}

	/// A character that is a fraction, or characters that are a script on what comes before them.
	fn notation(&mut self, glyphs: &[Glyph], items: &mut Vec<Node>, depth: usize) -> usize {
		if let Some(node) = self.sink.fraction_char(None, glyphs[0].c, glyphs[0].span, depth) {
			items.push(node);
			return 1;
		}
		let superscript = characters::script_char(glyphs[0].c).is_none_or(|(_, superscript)| superscript);
		let len = characters::script_run(glyphs.iter().map(|glyph| glyph.c)).max(1);
		let chars: Vec<_> = glyphs[..len].iter().map(|glyph| (glyph.span, glyph.c)).collect();
		let row = self.sink.script_row(&chars, None);
		// Primes just before are on what is before them first, so that `y′²` has one superscript.
		let primes = items
			.iter()
			.rev()
			.take_while(|item| matches!(&item.kind, NodeKind::Operator(op) if prime_count(op) > 0))
			.count();
		if primes > 0 {
			let tail = items.split_off(items.len().saturating_sub(primes + 1));
			items.extend(self.sink.marks_here(tail, depth));
		}
		let base = items.pop_if(|base| characters::bears_script(base) && self.sink.can_wrap(base, depth));
		let node = self.sink.script_on(base, row, superscript, depth);
		items.push(node);
		len
	}

	/// Primes, each a sign for now: [`Sink::marks_here`] puts them on what is before them when the row is read.
	fn primes(&mut self, glyphs: &[Glyph], items: &mut Vec<Node>) -> usize {
		let mut len = 0;
		for glyph in glyphs {
			let text = glyph.c.to_string();
			let sign = canonical_operator(&text);
			if prime_count(sign) == 0 {
				break;
			}
			let node = self.sink.node(NodeKind::Operator(sign.to_string()), glyph.span);
			self.sink.seg(glyph.span, node.id, Part::Atom, "prime");
			items.push(node);
			len += 1;
		}
		len
	}

	/// A degree sign, a sign for now: [`Sink::marks_here`] makes it a ring in a superscript when the row is read.
	fn degree(&mut self, glyphs: &[Glyph], items: &mut Vec<Node>) -> usize {
		let span = glyphs[0].span;
		let node = self.sink.node(NodeKind::Operator(DEGREE.to_string()), span);
		self.sink.seg(span, node.id, Part::Atom, "degree sign");
		items.push(node);
		1
	}

	/// Passes over the element whose start tag is the current token and returns the text it covers.
	fn skip_span(&mut self) -> Span {
		let start = self.offset();
		self.pos = xml::past_element(&self.tokens, self.pos);
		Span::new(start, self.offset())
	}

	fn skip_element(&mut self, code: DiagnosticCode, message: impl Into<String>) -> Node {
		let span = self.skip_span();
		self.unknown(span, code, message)
	}

	/// Reports the parts that were empty and that the tree does not show to be, because something else follows.
	fn report_gaps(&mut self, root: &Node) {
		if self.gaps.is_empty() {
			return;
		}
		let mut followed = HashSet::new();
		root.walk(&mut |node| {
			if let Some([before @ .., _]) = node.row_items() {
				followed.extend(before.iter().map(|item| item.id));
			}
		});
		for (id, span, code, message) in std::mem::take(&mut self.gaps) {
			if followed.contains(&id) {
				self.sink.diag_full(Diagnostic::new(code, span, message).with_node(id));
			}
		}
	}
}

fn is_space(c: char) -> bool {
	// The fixed spaces of Unicode are white space too.
	c.is_whitespace()
}

/// Unicode has marks such as `ˇ` among its letters.
fn is_letter(c: char) -> bool {
	c.is_alphabetic() && !('\u{02B0}'..='\u{02FF}').contains(&c)
}

fn cover(glyphs: &[Glyph]) -> Span {
	match glyphs {
		[first, .., last] => first.span.cover(last.span),
		[only] => only.span,
		[] => Span::default(),
	}
}

/// How many characters the numeral at the start of `glyphs` has, if there is one: digits with a decimal point, and with commas before each group of three.
fn numeral(glyphs: &[Glyph]) -> Option<usize> {
	let digits = |from: usize| glyphs[from.min(glyphs.len())..].iter().take_while(|g| g.c.is_ascii_digit()).count();
	let is = |at: usize, c: char| glyphs.get(at).is_some_and(|glyph| glyph.c == c);
	let mut len = digits(0);
	if len == 0 {
		let more = if is(0, '.') { digits(1) } else { 0 };
		return (more > 0).then_some(1 + more);
	}
	if len <= 3 {
		while is(len, ',') && digits(len + 1) == 3 {
			len += 4;
		}
	}
	if is(len, '.') {
		len += 1 + digits(len + 1);
	}
	Some(len)
}
