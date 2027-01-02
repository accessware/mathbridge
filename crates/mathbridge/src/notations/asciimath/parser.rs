//! AsciiMath to tree.
//!
//! The grammar that asciimath.org publishes is, with `v` for a constant, `u` and `b` for symbols of one and two arguments, and `l` and `r` for brackets:
//!
//! ```text
//! S ::= v | l E r | u S | b S S
//! I ::= S_S | S^S | S_S^S | S
//! E ::= I E | I/I
//! ```
//!
//! [`Parser::simple`] reads an `S`, [`Parser::intermediate`] an `I`, and [`Parser::row`] an `E`. Brackets around an argument group it and are not printed, so they leave no group in the tree; any others are notation, and do. A function name is like a symbol of one argument: in `sin x/2`, all of `sin x` is over the line.
//!
//! The reference implementation reads anything, and where the grammar has no place for a symbol, it prints the symbol. A script or a fraction with a part missing is kept here as what it is, with the part left empty. In two places what is read is not quite what the reference implementation would print, because what was meant is plain and the other is not, and both are reported: `y'/2`, where it puts only the prime over the line, and `x^2_1`, where it prints the `_`.
//!
//! [`Parser::simple`]: Parser::simple

use std::collections::HashSet;

use super::{
	Quoted, Symbol, Takes, are_rows, is_comma,
	lexer::{self, Kind, Token, is_blank},
	name_begun_by, quoted,
};
use crate::{
	Notation, Options, Parsed,
	bars::{could_pair_otherwise, ends_operand, is_bar, may_open, settle, settle_colons},
	diag::{Diagnostic, DiagnosticCode, quote},
	faces::{self, Face},
	map::Part,
	modified::{Modifiers, is_mark, mark, modify},
	quotes::settle_quotes,
	sink::Sink,
	symbols::{self as sym, OperatorClass, canonical_operator, operator_class},
	text::{Outer, Span},
	tree::{Align, Column, Node, NodeId, NodeKind, Slot, fit_columns},
	words,
};

const TOO_DEEP: &str = "this is nested too deeply to be read";

pub(super) fn parse(input: &str, options: &Options) -> Parsed {
	let mut sink = Sink::new(input, Notation::AsciiMath, &options.limits);
	let root_id = sink.fresh();
	let outer = Outer::of(input, |c| c == '`' || is_blank(c));
	let mut parser = Parser {
		text: input,
		outer,
		pos: 0,
		sink,
		single: None,
		after_operand: None,
		colons: HashSet::new(),
		matrices: HashSet::new(),
		apart: HashSet::new(),
		kept: HashSet::new(),
		letters: Vec::new(),
	};
	let items = parser.row(root_id, Stop::default(), 0);
	let mut root = parser.sink.node_with(root_id, NodeKind::Row(items), Span::new(0, input.len()));
	parser.name_in_progress();
	let mut doubtful = Vec::new();
	settle(&mut root, false, &mut doubtful, &|id| parser.sink.span(id));
	settle_colons(&mut root, false, &parser.colons, &mut doubtful, &|id| parser.sink.span(id));
	doubtful.into_iter().for_each(|diagnostic| parser.sink.diag_full(diagnostic));
	settle_quotes(&mut root, &mut parser.sink);
	parser.sink.finish(root)
}

/// What ends the row being parsed, besides the end of the input.
#[derive(Clone, Copy, Default)]
struct Stop {
	/// A right bracket: the row is somewhere inside brackets.
	close: bool,
	/// A right vertical bar: the row is directly between bars.
	bar: bool,
}

/// What an `S` comes to.
struct Simple {
	/// What goes before the last part: function names, in the main.
	before: Vec<Node>,
	last: Last,
	/// It begins with a function name, which goes on to what comes after the scripts it has. True for one of a single letter, for which only brackets count.
	function: Option<bool>,
	/// Scripts go over and under it.
	limits: bool,
}

/// The last part of an `S`, which is what a script after it is on.
enum Last {
	One(Node),
	/// What invisible brackets enclose, which has no node of its own.
	Many(Vec<Node>, Span),
}

/// A pair of brackets that is all there is of an `I`, and which is not printed if the `I` is a part of a fraction.
struct Brackets {
	group: NodeId,
	/// Where its segments begin: see [`Sink::mark`].
	from: usize,
	open: Span,
	close: Option<Span>,
	/// It ends in a bracket, visible or not.
	closed: bool,
}

/// What [`Parser::intermediate`] found.
#[derive(Default)]
struct Found {
	brackets: Option<Brackets>,
	/// There are primes in it.
	primed: bool,
	/// It is a function name with primes and nothing after them.
	primed_function: bool,
}

struct Parser<'a> {
	text: &'a str,
	outer: Outer,
	pos: usize,
	sink: Sink<'a>,
	/// The vertical bar at this position is not one of a pair.
	single: Option<usize>,
	/// The vertical bar at this position comes after an operand.
	after_operand: Option<usize>,
	/// The colons that are certainly not ratio signs.
	colons: HashSet<NodeId>,
	/// The groups that AsciiMath prints as matrices.
	matrices: HashSet<NodeId>,
	/// The nodes with invisible brackets straight inside them, which what AsciiMath prints as a matrix does not have.
	apart: HashSet<NodeId>,
	/// The commas in invisible brackets, which divide nothing outside those.
	kept: HashSet<NodeId>,
	/// Where the letters that the text so far ends in begin.
	letters: Vec<usize>,
}

fn is_infix(kind: Kind) -> bool {
	matches!(kind, Kind::Symbol(Symbol::Over | Symbol::Sub | Symbol::Sup))
}

fn is_right_bracket(kind: Kind) -> bool {
	use Symbol::*;
	matches!(kind, Kind::Symbol(Close(_) | CloseInvisible | RightSign(_)))
}

impl<'a> Parser<'a> {
	fn peek(&self) -> Token {
		lexer::next(self.text, self.pos)
	}

	/// The first character at the current position that is not white space.
	fn next_char(&self) -> Option<char> {
		self.text[self.pos..].chars().find(|&c| !is_blank(c))
	}

	fn skip_space(&mut self, owner: NodeId) {
		let start = self.peek().span.start;
		self.sink.seg(Span::new(self.pos, start), owner, Part::Extra, "space");
		self.pos = start;
	}

	fn take(&mut self, span: Span, owner: NodeId, part: Part, label: &'static str) {
		self.sink.seg(span, owner, part, label);
		self.pos = span.end;
	}

	fn leaf(&mut self, kind: NodeKind, span: Span, label: &'static str) -> Node {
		let node = self.sink.node(kind, span);
		self.take(span, node.id, Part::Atom, label);
		node
	}

	fn operator(&mut self, op: &str, span: Span, label: &'static str) -> Node {
		self.leaf(NodeKind::Operator(op.to_string()), span, label)
	}

	fn unknown(&mut self, span: Span, code: DiagnosticCode, message: impl Into<String>) -> Node {
		let text = self.text[span.start..span.end].to_string();
		let node = self.leaf(NodeKind::Unknown { notation: Notation::AsciiMath, text }, span, "unrecognized");
		self.sink.diag_full(Diagnostic::new(code, span, message).with_node(node.id));
		node
	}

	fn unsupported(&mut self, span: Span) -> Node {
		let message = format!("{} is not supported", quote(&self.text[span.start..span.end]));
		self.unknown(span, DiagnosticCode::UnsupportedConstruct, message)
	}

	/// Several letters at the end of the input can be a name that is still being typed. They are letters for now.
	fn name_in_progress(&mut self) {
		/// Fewer letters than this begin too many names to be worth a word.
		const FEWEST: usize = 3;
		if self.letters.len() < FEWEST || self.letters.last().is_none_or(|at| at + 1 != self.text.len()) {
			return;
		}
		for &start in &self.letters[self.letters.len().saturating_sub(lexer::LONGEST)..=self.letters.len() - FEWEST] {
			if let Some(name) = name_begun_by(&self.text[start..]) {
				let span = Span::new(start, self.text.len());
				let diagnostic = Diagnostic::new(DiagnosticCode::AmbiguousSymbol, span, "read as separate letters");
				self.sink.diag_full(diagnostic.with_alternatives(&[&format!("the beginning of a name, as of {name}")]));
				return;
			}
		}
	}

	/// An `E`: parses items until something in `stop` (which is left unread) or the end of the input. `depth` counts the constructs the row is inside.
	fn row(&mut self, owner: NodeId, stop: Stop, depth: usize) -> Vec<Node> {
		let mut items = Vec::new();
		let mut after_primed_function = false;
		loop {
			self.skip_space(owner);
			let Token { kind, span } = self.peek();
			if kind == Kind::End || (stop.close && is_right_bracket(kind)) {
				break;
			}
			if is_right_bracket(kind) {
				let node = match kind {
					Kind::Symbol(Symbol::Close(close)) => self.operator(close, span, "right bracket"),
					Kind::Symbol(Symbol::RightSign(sign)) => self.operator(sign, span, "right bracket"),
					_ => self.leaf(
						NodeKind::Unknown {
							notation: Notation::AsciiMath,
							text: self.text[span.start..span.end].to_string(),
						},
						span,
						"right bracket",
					),
				};
				let message = format!("this {} closes nothing", quote(&self.text[span.start..span.end]));
				self.sink.diag_full(Diagnostic::new(DiagnosticCode::UnmatchedClose, span, message).with_node(node.id));
				items.push(node);
				continue;
			}
			let before = items.len();
			let is_bar_symbol = kind == Kind::Symbol(Symbol::Bar);
			if is_bar_symbol {
				let after_operand = ends_operand(&items);
				if stop.bar && after_operand {
					break;
				}
				// What is between two bars does not begin with a script or a comma, so in `f(x)|_a^b` the bar carries the scripts.
				let next = lexer::next(self.text, span.end).kind;
				let alone =
					matches!(next, Kind::Char(',') | Kind::Symbol(Symbol::Sub | Symbol::Sup | Symbol::Script(_)));
				if alone {
					self.single = Some(span.start);
				} else if could_pair_otherwise(&items) {
					self.sink.diag_full(
						Diagnostic::new(DiagnosticCode::AmbiguousSymbol, span, "read as a left vertical bar")
							.with_alternatives(&["a right vertical bar, with the bars before it paired differently"]),
					);
				}
				self.after_operand = after_operand.then_some(span.start);
			}
			let found = self.intermediate(owner, stop, depth, false, &mut items);
			let over = self.peek();
			if over.kind == Kind::Symbol(Symbol::Over) {
				self.fraction(owner, over.span, before, found, after_primed_function, stop, depth, &mut items);
				after_primed_function = false;
			} else {
				after_primed_function = found.primed_function;
			}
			if self.pos == span.start {
				// Every path above consumes something. This keeps a mistake there from becoming an endless loop.
				debug_assert!(false, "the AsciiMath parser stalled at {}", span.start);
				let node = self.unknown(span, DiagnosticCode::UnexpectedToken, "this could not be read");
				items.push(node);
			}
			if is_bar_symbol
				&& self.single != Some(span.start)
				&& self.peek().kind == Kind::End
				&& let Some(bar) = items.get(before).filter(|item| is_bar(item))
			{
				self.sink.diag_full(may_open(bar.id, span));
			}
		}
		items
	}

	/// `/`, after the items from `before` on, which are what is over it.
	#[allow(clippy::too_many_arguments)]
	fn fraction(
		&mut self,
		owner: NodeId,
		mark: Span,
		before: usize,
		over: Found,
		after_primed_function: bool,
		stop: Stop,
		depth: usize,
		items: &mut Vec<Node>,
	) {
		if items.len() == before {
			self.skip_space(owner);
			// The reference implementation prints it, and so does this.
			let node = self.operator(sym::SLASH, mark, "fraction line");
			items.push(node);
			return;
		}
		if depth >= self.sink.max_depth() {
			self.skip_space(owner);
			let node = self.unknown(mark, DiagnosticCode::NestingTooDeep, TOO_DEEP);
			items.push(node);
			return;
		}
		if after_primed_function && over.brackets.is_some() {
			let message = "read with only what is in the brackets before it over the line, as AsciiMath has it";
			self.sink.diag_full(
				Diagnostic::new(DiagnosticCode::AmbiguousSymbol, mark, message)
					.with_alternatives(&["a fraction line with the function name over it too"]),
			);
		}
		let mut primed = over.primed;
		let id = self.sink.fresh();
		let start = self.sink.span(items[before].id).start;
		let numerator = items.split_off(before);
		let (numerator, _) = self.part(id, [Part::Open, Part::After(Slot::Numerator)], numerator, over.brackets);
		self.skip_space(id);
		self.take(mark, id, Part::Before(Slot::Denominator), "fraction line");
		let mut below = Vec::new();
		let found = self.intermediate(id, stop, depth + 1, true, &mut below);
		primed |= found.primed;
		// With nothing under the line, the line is there all the same.
		let (denominator, closed) = if below.is_empty() {
			(self.sink.empty_row(self.pos), false)
		} else {
			self.part(id, [Part::Before(Slot::Denominator), Part::Close], below, found.brackets)
		};
		if primed {
			let message = "read with the primes and what they are on as one part of the fraction";
			self.sink.diag_full(
				Diagnostic::new(DiagnosticCode::AmbiguousSymbol, mark, message).with_alternatives(&[
					"a fraction with the primes apart from what they are on, as AsciiMath has it",
				]),
			);
		}
		let kind =
			NodeKind::Fraction { numerator: Box::new(numerator), denominator: Some(Box::new(denominator)), closed };
		let node = self.sink.node_with(id, kind, Span::new(start, self.pos));
		items.push(self.sink.item(node, depth));
		let next = self.peek();
		if next.kind == Kind::Symbol(Symbol::Over) {
			self.skip_space(owner);
			let node = self.operator(sym::SLASH, next.span, "solidus");
			self.sink.diag_full(
				Diagnostic::new(
					DiagnosticCode::AmbiguousSymbol,
					next.span,
					"read as a solidus after a fraction, as AsciiMath has it",
				)
				.with_alternatives(&["a fraction line with the fraction before it over it"])
				.with_node(node.id),
			);
			items.push(node);
		}
	}

	/// The row for what is over or under a fraction line, without the brackets around it, and whether it is closed.
	fn part(
		&mut self,
		id: NodeId,
		[before, after]: [Part; 2],
		mut items: Vec<Node>,
		brackets: Option<Brackets>,
	) -> (Node, bool) {
		if let (Some(brackets), 1) = (brackets, items.len())
			&& matches!(items[0].kind, NodeKind::Group { .. })
			&& !self.matrices.contains(&brackets.group)
			&& let Some(Node { kind: NodeKind::Group { body, .. }, .. }) = items.pop()
		{
			self.sink.claim(brackets.from, brackets.open, id, before, "left bracket");
			if let Some(close) = brackets.close {
				self.sink.claim(brackets.from, close, id, after, "right bracket");
			}
			self.sink.reassign(brackets.from, brackets.group, id);
			return (*body, brackets.closed);
		}
		let start = items.first().map_or(self.pos, |item| self.sink.span(item.id).start);
		let row = self.sink.node(NodeKind::Row(items), Span::new(start, self.pos));
		let closed = !row.ends_open();
		(row, closed)
	}

	/// An `I`: an `S` with the scripts attached to it and, if it is a function name with scripts, the `I` it applies to. `after_infix` is true directly after `/`.
	fn intermediate(
		&mut self,
		owner: NodeId,
		stop: Stop,
		depth: usize,
		mut after_infix: bool,
		out: &mut Vec<Node>,
	) -> Found {
		let mut found = Found::default();
		for turn in 0.. {
			self.skip_space(owner);
			let from = self.sink.mark();
			let start = self.pos;
			let simple = self.simple(owner, stop, depth, after_infix);
			after_infix = false;
			let next = self.peek();
			let scripted = matches!(
				next.kind,
				Kind::Symbol(Symbol::Sub | Symbol::Sup | Symbol::Prime | Symbol::Degree | Symbol::Script(_))
			);
			let Some(Simple { before, last, function, limits }) = simple else {
				if scripted && depth >= self.sink.max_depth() {
					self.skip_space(owner);
					out.push(self.unknown(next.span, DiagnosticCode::NestingTooDeep, TOO_DEEP));
				} else if next.kind == Kind::Symbol(Symbol::Degree) {
					// A degree sign on nothing, as in `°C`.
					let base = self.sink.empty_row(self.pos);
					self.scripts(owner, from, base, false, stop, depth, out);
				} else if scripted {
					self.sink.diag_full(
						Diagnostic::new(
							DiagnosticCode::AmbiguousSymbol,
							next.span,
							"read as a script with nothing before it that it is on",
						)
						.with_alternatives(&["a script whose base is missing"]),
					);
					let base = self.sink.empty_row(self.pos);
					found.primed |= self.scripts(owner, from, base, false, stop, depth, out).0;
				}
				break;
			};
			let limits = limits && before.is_empty();
			let alone = turn == 0 && before.is_empty();
			out.extend(before);
			if !scripted {
				match last {
					Last::One(node) => {
						if alone
							&& let NodeKind::Group { open, body, close } = &node.kind
							&& sym::is_open_delimiter(open)
							&& !matches!(open.as_str(), sym::OPEN_FLOOR | sym::OPEN_CEILING)
						{
							let all = self.sink.span(node.id);
							let inside = self.sink.span(body.id);
							let closed = inside.end < all.end;
							found.brackets = Some(Brackets {
								group: node.id,
								from,
								open: Span::new(start, inside.start),
								close: close.is_some().then(|| Span::new(inside.end, all.end)),
								closed,
							});
						}
						out.push(node);
					}
					Last::Many(items, _) => out.extend(items),
				}
				break;
			}
			if depth >= self.sink.max_depth() {
				match last {
					Last::One(node) => out.push(node),
					Last::Many(items, _) => out.extend(items),
				}
				self.skip_space(owner);
				out.push(self.unknown(next.span, DiagnosticCode::NestingTooDeep, TOO_DEEP));
				break;
			}
			// A degree sign after a sign of operation or comparison is on nothing: `1+°C`.
			if next.kind == Kind::Symbol(Symbol::Degree)
				&& let Last::One(node) = &last
				&& !sym::bears_degree(node)
			{
				out.extend(match last {
					Last::One(node) => vec![node],
					Last::Many(items, _) => items,
				});
				let base = self.sink.empty_row(self.pos);
				self.scripts(owner, from, base, false, stop, depth, out);
				break;
			}
			let base = match last {
				Last::One(node) => node,
				Last::Many(mut items, span) => match items.len() {
					1 => items.remove(0),
					_ => self.sink.node(NodeKind::Row(items), span),
				},
			};
			let (primed, infix) = self.scripts(owner, from, base, limits, stop, depth, out);
			found.primed |= primed;
			found.primed_function = primed && function.is_some() && alone;
			// `sin^2 x`
			let next = self.peek().kind;
			let goes_on = match function {
				Some(letter) => infix && (!letter || matches!(next, Kind::Symbol(symbol) if is_left_bracket(symbol))),
				None => false,
			};
			let ends = next == Kind::End
				|| is_infix(next)
				|| is_right_bracket(next)
				|| (next == Kind::Symbol(Symbol::Bar) && stop.bar);
			if !goes_on || ends {
				break;
			}
			found.primed_function = false;
		}
		found
	}

	/// An `S`. `None` if there is none here: at the end of the input, and at a right bracket, a script mark, or a fraction line.
	fn simple(&mut self, owner: NodeId, stop: Stop, depth: usize, after_infix: bool) -> Option<Simple> {
		let mut before: Vec<Node> = Vec::new();
		let mut function = None;
		// The brackets around what comes next are not printed.
		let mut strip = false;
		let mut after_infix = after_infix;
		loop {
			self.skip_space(owner);
			let Token { kind, span } = self.peek();
			let first = before.is_empty();
			let found = move |last: Last, before: Vec<Node>| Some(Simple { before, last, function, limits: false });
			let nothing = kind == Kind::End
				|| is_infix(kind)
				|| (matches!(kind, Kind::Symbol(Symbol::Prime | Symbol::Degree | Symbol::Script(_))) && !first)
				|| is_right_bracket(kind);
			if nothing {
				let last = Last::One(before.pop()?);
				return found(last, before);
			}
			let strips = std::mem::take(&mut strip);
			let negative =
				std::mem::take(&mut after_infix) && kind == Kind::Char('-') && !self.text[span.end..].starts_with(' ');
			let node = match kind {
				Kind::Symbol(symbol) => match symbol {
					Symbol::Function(_) | Symbol::Unsupported(Takes::Function) => {
						let node = match symbol {
							Symbol::Function(name) => {
								self.leaf(NodeKind::Identifier(name.to_string()), span, "function name")
							}
							_ => self.unsupported(span),
						};
						let letter = matches!(symbol, Symbol::Function(name) if name.len() == 1);
						if first {
							function = Some(letter);
						}
						if self.applies(letter) {
							before.push(node);
							continue;
						}
						node
					}
					Symbol::Unsupported(Takes::Argument | Takes::Attribute) => {
						before.push(self.unsupported(span));
						strip = true;
						continue;
					}
					Symbol::Unsupported(Takes::Nothing) => self.unsupported(span),
					Symbol::Identifier(c) => self.leaf(NodeKind::Identifier(c.to_string()), span, "letter name"),
					Symbol::LimitName(name) => {
						let last = Last::One(self.leaf(NodeKind::Identifier(name.to_string()), span, "function name"));
						return Some(Simple { before, last, function, limits: true });
					}
					Symbol::Operator(op) => {
						let last = Last::One(self.operator(op, span, "operator"));
						let limits = sym::has_limits(op);
						return Some(Simple { before, last, function, limits });
					}
					Symbol::Differential(letter) => {
						let middle = span.end - 1;
						before.push(self.leaf(
							NodeKind::Identifier("d".to_string()),
							Span::new(span.start, middle),
							"letter",
						));
						self.leaf(NodeKind::Identifier(letter.to_string()), Span::new(middle, span.end), "letter")
					}
					Symbol::Open(sign) | Symbol::LeftSign(sign) if depth >= self.sink.max_depth() => {
						let node = self.operator(sign, span, "left bracket");
						self.unpaired(span);
						node
					}
					Symbol::Open(open) if !strips => self.group(open, span, depth),
					Symbol::LeftSign(sign) => self.group(sign, span, depth),
					Symbol::OpenInvisible if depth >= self.sink.max_depth() => {
						self.unknown(span, DiagnosticCode::NestingTooDeep, TOO_DEEP)
					}
					Symbol::Open(_) | Symbol::OpenInvisible => {
						let last = self.enclosed(owner, symbol, span, depth);
						return found(last, before);
					}
					Symbol::Bar => match self.bar(span, stop, depth) {
						Last::One(node) => node,
						many => return found(many, before),
					},
					Symbol::SingleBar => self.operator(sym::BAR, span, "vertical bar"),
					Symbol::Sqrt
					| Symbol::Root
					| Symbol::Frac
					| Symbol::Abs(_)
					| Symbol::Accent(..)
					| Symbol::Place(_)
					| Symbol::Face(_)
					| Symbol::Plain
					| Symbol::Monospace
						if depth >= self.sink.max_depth() =>
					{
						self.unknown(span, DiagnosticCode::NestingTooDeep, TOO_DEEP)
					}
					Symbol::Sqrt => self.root(span, false, stop, depth),
					Symbol::Root => self.root(span, true, stop, depth),
					Symbol::Frac => self.prefix_fraction(span, stop, depth),
					Symbol::Abs(open) => self.absolute(open, span, stop, depth),
					Symbol::Accent(place, sign) => {
						let last = Last::One(self.accent(span, place, sign, stop, depth));
						let limits = sign == sym::BRACE_OVER || sign == sym::BRACE_UNDER;
						return Some(Simple { before, last, function, limits });
					}
					Symbol::Place(place) => self.placed(span, place, stop, depth),
					Symbol::Face(face) => {
						let last = self.face(owner, span, Some(face), stop, depth);
						return found(last, before);
					}
					Symbol::Plain | Symbol::Monospace => {
						if symbol == Symbol::Monospace {
							let message = "this typeface is not supported; the letters were read as plain";
							self.sink.diag(DiagnosticCode::UnsupportedConstruct, span, message);
						}
						let last = self.face(owner, span, None, stop, depth);
						return found(last, before);
					}
					Symbol::Word(word) => self.word(word, span),
					Symbol::Text => {
						let message = if span.end == self.text.len() {
							"this has nothing after it yet"
						} else {
							"this is supported only with brackets after it"
						};
						self.unknown(span, DiagnosticCode::PartialToken, message)
					}
					Symbol::Space | Symbol::WideSpace => {
						self.take(span, owner, Part::Extra, "spacing");
						return found(Last::Many(Vec::new(), span), before);
					}
					// These were dealt with above.
					Symbol::Close(_) | Symbol::CloseInvisible | Symbol::RightSign(_) => {
						return None;
					}
					Symbol::Over | Symbol::Sub | Symbol::Sup | Symbol::Degree | Symbol::Script(_) => return None,
					Symbol::Prime => self.operator(sym::PRIME, span, "prime"),
				},
				Kind::Number => self.number(span),
				Kind::Proportion => self.operator(sym::PROPORTION, span, "operator"),
				Kind::Quoted(inside, closed) => match self.quoted(span, inside, closed, owner) {
					Some(node) => node,
					None => return found(Last::Many(Vec::new(), span), before),
				},
				Kind::Backslash => {
					let code = DiagnosticCode::PartialToken;
					self.unknown(span, code, "a backslash with no name after it")
				}
				Kind::Char(c) => {
					let node = match self.character(c, span, depth) {
						Some(node) => node,
						None => {
							self.take(span, owner, Part::Extra, "math delimiter");
							return found(Last::Many(Vec::new(), span), before);
						}
					};
					if negative {
						// `x^-1` has both in the superscript.
						if first {
							function = Some(true);
						}
						if self.applies(false) {
							before.push(node);
							continue;
						}
					}
					node
				}
				// This was dealt with above.
				Kind::End => return None,
			};
			// `∑` is what `sum` prints, and is read as that is.
			let limits = matches!((kind, &node.kind), (Kind::Char(_), NodeKind::Operator(op)) if sym::has_limits(op));
			return Some(Simple { before, last: Last::One(node), function, limits });
		}
	}

	/// Whether the function name just read has what comes next for its argument. One that is a single `letter` has only brackets.
	fn applies(&self, letter: bool) -> bool {
		match self.next_char() {
			None | Some('^' | '_' | '/' | '|' | ',') => false,
			Some(c) => !letter || c == '(',
		}
	}

	fn character(&mut self, c: char, span: Span, depth: usize) -> Option<Node> {
		Some(match c {
			'a'..='z' | 'A'..='Z' => {
				if self.letters.last().is_none_or(|at| at + 1 != span.start) {
					self.letters.clear();
				}
				self.letters.push(span.start);
				self.leaf(NodeKind::Identifier(c.to_string()), span, "letter")
			}
			'.' if self.modified_digit_at(span.end) => {
				let node = self.sink.node(NodeKind::Number(".".to_string()), span);
				self.take(span, node.id, Part::Char(0), "decimal point");
				node
			}
			'+' | '-' | '=' | '!' | '%' | '&' | ',' | ';' | ':' | '.' | '?' => {
				let written = c.to_string();
				let node = self.operator(canonical_operator(&written), span, "operator");
				if c == ',' && sym::comma_may_group_digits(self.text, span.start, span.end) {
					// AsciiMath sets `1,000` as two numbers with a comma between them, and that is how it is read. Whoever typed it may have meant one numeral.
					self.sink.diag_full(
						Diagnostic::new(DiagnosticCode::AmbiguousSymbol, span, "read as a comma between two numbers")
							.with_node(node.id)
							.with_alternatives(&[
								"a comma that groups the digits of one numeral, which quotation marks around it say",
							]),
					);
				}
				node
			}
			'$' => self.leaf(NodeKind::Identifier(sym::DOLLAR.to_string()), span, "dollar sign"),
			'`' if self.is_outer_delimiter(span) => return None,
			c if let Some(node) = self.sink.fraction_char(None, c, span, depth) => {
				self.pos = span.end;
				node
			}
			c if !c.is_ascii() => {
				let written = c.to_string();
				let op = canonical_operator(&written);
				if operator_class(op) != OperatorClass::Other || is_mark(mark(op)) {
					self.operator(op, span, "operator")
				} else if sym::is_sign_identifier(op) || c.is_alphabetic() {
					self.leaf(NodeKind::Identifier(op.to_string()), span, "letter")
				} else {
					let message = format!("the character {c} is not supported", c = quote(c));
					self.unknown(span, DiagnosticCode::UnsupportedConstruct, message)
				}
			}
			c => {
				let message = format!("the character {c} is not supported here", c = quote(c));
				self.unknown(span, DiagnosticCode::UnsupportedConstruct, message)
			}
		})
	}

	/// A `` ` `` around the whole input, as in a web page, is accepted and ignored.
	fn is_outer_delimiter(&self, span: Span) -> bool {
		self.outer.holds(span)
	}

	/// True if a numeral with something over or under it is at `pos`, as in `bar(3)`: a decimal point before it is the beginning of the same numeral.
	fn modified_digit_at(&self, mut pos: usize) -> bool {
		/// How many symbols ahead to look.
		const FAR: usize = 64;
		// Only one bracket after each symbol is not printed.
		let (mut modified, mut groups, mut open) = (false, false, 0usize);
		for _ in 0..FAR {
			let token = lexer::next(self.text, pos);
			if token.span.start != pos {
				return false;
			}
			pos = token.span.end;
			match token.kind {
				Kind::Symbol(Symbol::Accent(..)) => (modified, groups) = (true, true),
				Kind::Symbol(Symbol::Place(_)) => {
					// Its first argument is what goes over or under.
					(modified, groups) = (true, true);
					let mut depth = 0usize;
					for _ in 0..FAR {
						let token = lexer::next(self.text, pos);
						pos = token.span.end;
						match token.kind {
							Kind::Symbol(symbol) if is_left_bracket(symbol) => depth += 1,
							kind if is_right_bracket(kind) => depth = depth.saturating_sub(1),
							Kind::End => return false,
							_ => {}
						}
						if depth == 0 {
							break;
						}
					}
					if depth > 0 {
						return false;
					}
				}
				Kind::Symbol(Symbol::Open(_)) if groups => {
					groups = false;
					open += 1;
				}
				Kind::Number => {
					return modified
						&& (0..open).all(|_| {
							let token = lexer::next(self.text, pos);
							pos = token.span.end;
							is_right_bracket(token.kind)
						});
				}
				// `"1,"` and the like are the beginning of a numeral too.
				_ => return false,
			}
		}
		false
	}

	fn number(&mut self, span: Span) -> Node {
		let written = &self.text[span.start..span.end];
		let digits = written.trim_start_matches('\\');
		let start = span.end - digits.len();
		let node = self.sink.node(NodeKind::Number(digits.to_string()), span);
		self.sink.seg(Span::new(span.start, start), node.id, Part::Extra, "backslash");
		for (i, c) in digits.char_indices() {
			let label = if c == '.' { "decimal point" } else { "digit" };
			self.sink.seg(Span::new(start + i, start + i + 1), node.id, Part::Char(i as u32), label);
		}
		self.pos = span.end;
		let rest = &self.text[span.end..];
		if !digits.ends_with('.') && rest.starts_with('.') && !sym::point_is_decimal(&rest[1..]) {
			let diagnostic = Diagnostic::new(
				DiagnosticCode::AmbiguousSymbol,
				Span::new(span.end, span.end + 1),
				sym::FULL_STOP_AFTER_NUMERAL,
			)
			.with_alternatives(&["a decimal point, which can be written with {::} after it to say so"])
			.with_node(node.id);
			self.sink.diag_full(diagnostic);
		}
		node
	}

	/// `and`, `or`, and `if`.
	fn word(&mut self, word: &str, span: Span) -> Node {
		let node = self.sink.node(NodeKind::Text(word.to_string()), span);
		let start = span.end - word.len();
		self.sink.seg(Span::new(span.start, start), node.id, Part::Extra, "backslash");
		self.sink.text_segs(Span::new(start, span.end), node.id, 0, "text");
		self.pos = span.end;
		node
	}

	/// Text in quotation marks or in the brackets of `text`. `None` if there is nothing in it but spaces.
	fn quoted(&mut self, span: Span, inside: Span, closed: bool, owner: NodeId) -> Option<Node> {
		let written = &self.text[inside.start..inside.end];
		let text = words::tidy(written);
		let id = if text.is_empty() { owner } else { self.sink.fresh() };
		self.sink.seg(Span::new(span.start, inside.start), id, Part::Extra, "text mark");
		if !closed {
			let open = Span::new(span.start, inside.start);
			self.sink.diag(DiagnosticCode::UnclosedDelimiter, open, "this text is not closed");
		}
		let lead = written.len() - written.trim_start().len();
		let lead = if text.is_empty() { written.len() } else { lead };
		self.sink.seg(Span::new(inside.start, inside.start + lead), id, Part::Extra, "space");
		let words = Span::new(inside.start + lead, inside.end);
		let kind = match quoted(&text) {
			_ if text.is_empty() => None,
			Quoted::Text => {
				self.sink.text_segs(words, id, 0, "text");
				Some(NodeKind::Text(text))
			}
			Quoted::Number => {
				self.sink.text_segs(words, id, 0, "digit");
				Some(NodeKind::Number(text))
			}
			sign => {
				let end = words.start + text.len();
				self.sink.seg(Span::new(words.start, end), id, Part::Atom, "quoted sign");
				self.sink.seg(Span::new(end, words.end), id, Part::Extra, "space");
				if text == sym::COLON {
					self.colons.insert(id);
				}
				Some(if sign == Quoted::Function { NodeKind::Identifier(text) } else { NodeKind::Operator(text) })
			}
		};
		self.sink.seg(Span::new(inside.end, span.end), id, Part::Extra, "text mark");
		self.pos = span.end;
		kind.map(|kind| self.sink.node_with(id, kind, span))
	}

	fn unpaired(&mut self, span: Span) {
		let message = "brackets are nested too deeply; this one was left unpaired";
		self.sink.diag(DiagnosticCode::NestingTooDeep, span, message);
	}

	/// What brackets enclose, up to the right bracket. Says so if AsciiMath prints it as a matrix. One of two rows with one entry in each is one thing over another, if the right bracket is `stacks`.
	fn inside(&mut self, owner: NodeId, open: Span, depth: usize, stacks: Option<Symbol>) -> (Vec<Node>, bool) {
		let from = self.sink.mark();
		let outer = self.apart.remove(&owner);
		let mut items = self.row(owner, Stop { close: true, bar: false }, depth + 1);
		let apart = self.apart.remove(&owner);
		if outer {
			self.apart.insert(owner);
		}
		let Token { kind, span } = self.peek();
		let close = match kind {
			Kind::Symbol(Symbol::Close(close)) => close,
			_ => "",
		};
		let is_matrix = kind != Kind::End && !apart && self.are_rows(&items, close);
		if is_matrix && stacks.is_some_and(|close| kind == Kind::Symbol(close)) && self.is_stack(&items) {
			if stacks != Some(Symbol::CloseInvisible) {
				let message = "read as one thing over another in parentheses, as in a binomial coefficient";
				self.sink.diag_full(
					Diagnostic::new(DiagnosticCode::AmbiguousSymbol, open.cover(span), message).with_alternatives(&[
						"a column vector, which can be written with square brackets around each entry",
					]),
				);
			}
			let (lower, comma, upper) = (items.pop(), items.pop(), items.pop());
			let stack =
				upper.zip(comma).zip(lower).map(|((upper, comma), lower)| self.stack(from, upper, &comma, lower));
			return (stack.into_iter().collect(), true);
		}
		if is_matrix {
			items = vec![self.table(from, items, kind == Kind::Symbol(Symbol::CloseInvisible))];
		}
		(items, is_matrix)
	}

	/// True if `items` are what AsciiMath takes for the rows of a matrix.
	fn are_rows(&self, items: &[Node], close: &str) -> bool {
		are_rows(items, close, &|node| self.matrices.contains(&node.id), &|node| {
			is_comma(node) && !self.kept.contains(&node.id)
		})
	}

	/// The rows `items`, in brackets with commas between them, as a table, which AsciiMath sets at the `left` if nothing prints to close it. A column that is a bar and nothing else in every row is a line between the two beside it.
	fn table(&mut self, from: usize, items: Vec<Node>, left: bool) -> Node {
		let id = self.sink.fresh();
		let bounds = |sink: &Sink, item: Option<&Node>| item.map_or(Span::empty(self.pos), |item| sink.span(item.id));
		let span = bounds(&self.sink, items.first()).cover(bounds(&self.sink, items.last()));
		if let [only] = items.as_slice()
			&& self.sink.text(self.sink.span(only.id)).starts_with('(')
		{
			let message = "read as a matrix of one row, as AsciiMath prints it";
			self.sink.diag_full(
				Diagnostic::new(DiagnosticCode::AmbiguousSymbol, span, message)
					.with_alternatives(&["brackets in brackets, which can be written with {::} between the two"])
					.with_node(id),
			);
		}
		let mut separators = HashSet::new();
		// The brackets of the rows, the commas between those, and the bars.
		let (mut brackets, mut others) = (HashSet::new(), HashSet::new());
		let mut rows: Vec<Vec<Node>> = Vec::new();
		for item in items {
			let NodeKind::Group { body, .. } = item.kind else {
				others.insert(item.id);
				continue;
			};
			brackets.insert(item.id);
			let inside = self.sink.span(body.id);
			let NodeKind::Row(items) = body.kind else { continue };
			let kept = &self.kept;
			let separates = |node: &Node| is_comma(node) && !kept.contains(&node.id);
			rows.push(self.sink.cells(item.id, items, separates, &mut separators, [inside.start, inside.end]));
		}
		let align = if left { Align::Left } else { Align::Center };
		let bar = |cells: &Vec<Node>, at: usize| matches!(cells.get(at).and_then(Node::row_items), Some([only]) if crate::bars::is_bar(only));
		let width = rows.first().map_or(0, Vec::len);
		let mut lines = vec![false; width];
		for at in 1..width.saturating_sub(1) {
			// Of two bars side by side, the second is a cell.
			lines[at] = !lines[at - 1] && rows.iter().all(|cells| bar(cells, at));
		}
		let mut columns: Vec<Column> = Vec::new();
		for &line in &lines {
			match columns.last_mut() {
				Some(before) if line => before.rule = true,
				_ => columns.push(Column::new(align)),
			}
		}
		for cells in rows.iter_mut().filter(|_| lines.contains(&true)) {
			let mut line = lines.iter();
			cells.retain(|cell| {
				let gone = line.next() == Some(&true);
				if gone {
					others.extend(cell.row_items().unwrap_or_default().iter().map(|bar| bar.id));
					others.insert(cell.id);
				}
				!gone
			});
		}
		self.sink.begin_cells(from, &separators);
		self.sink.revise(from, |segment| {
			if others.contains(&segment.node) || (segment.part == Part::Close && brackets.contains(&segment.node)) {
				(segment.node, segment.part) = (id, Part::Extra);
			}
		});
		let columns = fit_columns(&rows, columns);
		self.sink.node_with(id, NodeKind::Table { rows, columns, closed: true }, span)
	}

	/// True if `items`, which are the rows of a matrix, are two with one entry in each, in parentheses, as people write a binomial coefficient.
	fn is_stack(&self, items: &[Node]) -> bool {
		let one = |row: &Node| match &row.kind {
			NodeKind::Group { body, .. } => {
				let text = self.sink.text(self.sink.span(row.id));
				let separates = |item: &Node| is_comma(item) && !self.kept.contains(&item.id);
				text.starts_with('(')
					&& text.ends_with(')')
					&& !body.row_items().is_some_and(|items| items.iter().any(separates))
			}
			_ => false,
		};
		matches!(items, [upper, _, lower] if one(upper) && one(lower))
	}

	/// The groups `upper` and `lower`, with a comma between them, as one over the other. The brackets and the comma are then part of that.
	fn stack(&mut self, from: usize, upper: Node, comma: &Node, lower: Node) -> Node {
		let id = self.sink.fresh();
		let span = Span::new(self.sink.span(upper.id).start, self.sink.span(lower.id).end);
		let comma = self.sink.span(comma.id);
		self.sink.claim(from, comma, id, Part::Extra, "comma");
		let mut row = |group: Node, [before, after]: [Part; 2]| {
			let span = self.sink.span(group.id);
			self.sink.claim(from, Span::new(span.start, span.start + 1), id, before, "left bracket");
			self.sink.claim(from, Span::new(span.end - 1, span.end), id, after, "right bracket");
			self.sink.reassign(from, group.id, id);
			match group.kind {
				NodeKind::Group { body, .. } => body,
				kind => Box::new(Node { id: group.id, kind }),
			}
		};
		let upper = row(upper, [Part::Before(Slot::Upper), Part::After(Slot::Upper)]);
		let lower = Some(row(lower, [Part::Before(Slot::Lower), Part::Close]));
		self.sink.node_with(id, NodeKind::Stack { upper, lower, closed: true }, span)
	}

	/// The sign for a right bracket that closes a visible one, if the tree has it.
	fn right_bracket(kind: Kind) -> Option<&'static str> {
		match kind {
			Kind::Symbol(Symbol::Close(close) | Symbol::RightSign(close)) => Some(close),
			_ => None,
		}
	}

	/// A left bracket, what it encloses, and the right bracket if there is one. Any right bracket will do, and `:}` prints nothing.
	fn group(&mut self, open: &'static str, open_span: Span, depth: usize) -> Node {
		let id = self.sink.fresh();
		self.take(open_span, id, Part::Open, "left bracket");
		let start = self.pos;
		let stacks = (open == "(").then_some(Symbol::Close(")"));
		let (items, is_matrix) = self.inside(id, open_span, depth, stacks);
		let Token { kind, span } = self.peek();
		let mut close = Self::right_bracket(kind).map(str::to_string);
		let end = self.pos;
		if close.is_some() {
			self.take(span, id, Part::Close, "right bracket");
		} else if is_matrix && kind == Kind::Symbol(Symbol::CloseInvisible) {
			// As after the brace of several cases.
			self.take(span, id, Part::Close, "invisible bracket");
			close = Some(String::new());
		} else if kind == Kind::Symbol(Symbol::CloseInvisible) {
			self.take(span, id, Part::Extra, "invisible bracket");
		}
		let body = self.sink.node(NodeKind::Row(items), Span::new(start, end));
		let kind = NodeKind::Group { open: open.to_string(), body: Box::new(body), close };
		if is_matrix {
			self.matrices.insert(id);
		}
		self.sink.node_with(id, kind, Span::new(open_span.start, self.pos))
	}

	/// Brackets that leave no group in the tree: `{:` and `:}`, those that the tree has nothing for, and those around the argument of a symbol that it has nothing for.
	fn enclosed(&mut self, owner: NodeId, symbol: Symbol, open: Span, depth: usize) -> Last {
		let mut all = Vec::new();
		let from = self.sink.mark();
		self.take(open, owner, Part::Extra, "left bracket");
		let stacks = (symbol == Symbol::OpenInvisible).then_some(Symbol::CloseInvisible);
		let (items, is_matrix) = self.inside(owner, open, depth, stacks);
		self.apart.insert(owner);
		self.kept.extend(items.iter().filter(|item| is_comma(item)).map(|item| item.id));
		let table = items.first().filter(|_| is_matrix && symbol == Symbol::OpenInvisible).map(|table| table.id);
		all.extend(items);
		let Token { kind, span } = self.peek();
		match kind {
			Kind::Symbol(Symbol::CloseInvisible) if let Some(table) = table => {
				self.sink.claim(from, open, table, Part::Open, "invisible bracket");
				self.take(span, table, Part::Close, "invisible bracket");
			}
			Kind::End => self.sink.diag(DiagnosticCode::UnclosedDelimiter, open, "this bracket is not closed"),
			Kind::Symbol(Symbol::CloseInvisible) => self.take(span, owner, Part::Extra, "right bracket"),
			Kind::Symbol(Symbol::Close(_)) if matches!(symbol, Symbol::Open(_)) => {
				self.take(span, owner, Part::Extra, "right bracket");
			}
			_ => {
				// Only the right one of the two is printed.
				let sign = Self::right_bracket(kind).unwrap_or(sym::BAR);
				let node = self.operator(sign, span, "right bracket");
				let message = format!("this {sign} has no left bracket that is printed", sign = quote(sign));
				self.sink.diag_full(Diagnostic::new(DiagnosticCode::UnmatchedClose, span, message).with_node(node.id));
				all.push(node);
			}
		}
		Last::Many(all, Span::new(open.start, self.pos))
	}

	/// A vertical bar, what comes after it, and the right bar if there is one. If something around the bar closes first, or if it comes after an operand and the input ends, the bar was not one of a pair, and it and what follows it are items of the row it is in.
	fn bar(&mut self, open: Span, stop: Stop, depth: usize) -> Last {
		if self.single == Some(open.start) {
			return Last::One(self.operator(sym::BAR, open, "vertical bar"));
		}
		if depth >= self.sink.max_depth() {
			let node = self.operator(sym::BAR, open, "vertical bar");
			self.unpaired(open);
			return Last::One(node);
		}
		let after_operand = self.after_operand == Some(open.start);
		let id = self.sink.fresh();
		let opening = self.sink.mark();
		self.take(open, id, Part::Open, "left vertical bar");
		let start = self.pos;
		let mut items = self.row(id, Stop { bar: true, ..stop }, depth + 1);
		let Token { kind, span } = self.peek();
		let closes = kind == Kind::Symbol(Symbol::Bar);
		if !closes && (kind != Kind::End || after_operand) {
			self.sink.set_part(opening, Part::Atom, "vertical bar");
			let bar = self.sink.node_with(id, NodeKind::Operator(sym::BAR.to_string()), open);
			let mut all = vec![bar];
			all.extend(items);
			return Last::Many(all, Span::new(open.start, self.pos));
		}
		// A determinant.
		if closes && !self.apart.contains(&id) && self.are_rows(&items, sym::BAR) && !self.is_stack(&items) {
			items = vec![self.table(opening, items, false)];
		}
		let body = self.sink.node(NodeKind::Row(items), Span::new(start, self.pos));
		if closes {
			self.take(span, id, Part::Close, "right vertical bar");
		}
		let close = closes.then(|| sym::BAR.to_string());
		let kind = NodeKind::Group { open: sym::BAR.to_string(), body: Box::new(body), close };
		Last::One(self.sink.node_with(id, kind, Span::new(open.start, self.pos)))
	}

	/// One argument of a symbol: an `S`, without the brackets around it. `None` if nothing is there. The flag is false if a bracket was left open, or something in it was.
	fn argument(
		&mut self,
		id: NodeId,
		open: Part,
		close: Part,
		stop: Stop,
		depth: usize,
		after_infix: bool,
	) -> Option<(Node, bool)> {
		self.skip_space(id);
		let Token { kind, span } = self.peek();
		let start = self.pos;
		if !matches!(kind, Kind::Symbol(Symbol::Open(_))) {
			let Simple { before: mut items, last, .. } = self.simple(id, stop, depth + 1, after_infix)?;
			match last {
				Last::One(node) => items.push(node),
				Last::Many(more, _) => items.extend(more),
			}
			let row = self.sink.node(NodeKind::Row(items), Span::new(start, self.pos));
			// What is typed next goes in whatever is still open in it.
			let closed = !row.ends_open();
			return Some((row, closed));
		}
		self.take(span, id, open, "left bracket");
		let (left, from) = (kind, self.sink.mark() - 1);
		let start = self.pos;
		let (mut items, is_matrix) = self.inside(id, span, depth, None);
		let open = span;
		let Token { kind, span } = self.peek();
		// Brackets around an argument are not printed, but those of a matrix are.
		if is_matrix
			&& let Kind::Symbol(Symbol::Open(sign)) = left
			&& items.iter().all(|table| self.sink.can_enclose(table, depth + 1, false))
		{
			let group = self.sink.fresh();
			self.sink.claim(from, open, group, Part::Open, "left bracket");
			let body = Box::new(self.sink.node(NodeKind::Row(items), Span::new(start, self.pos)));
			let close = Self::right_bracket(kind).unwrap_or_default().to_string();
			self.take(span, group, Part::Close, "right bracket");
			let whole = Span::new(open.start, self.pos);
			let kind = NodeKind::Group { open: sign.to_string(), body, close: Some(close) };
			let group = self.sink.node_with(group, kind, whole);
			return Some((self.sink.node(NodeKind::Row(vec![group]), whole), true));
		}
		if let Kind::Symbol(Symbol::RightSign(sign)) = kind {
			let node = self.operator(sign, span, "right bracket");
			let message = "this has no left bracket that is printed";
			self.sink.diag_full(Diagnostic::new(DiagnosticCode::UnmatchedClose, span, message).with_node(node.id));
			items.push(node);
		}
		let row = self.sink.node(NodeKind::Row(items), Span::new(start, self.pos));
		if matches!(kind, Kind::Symbol(Symbol::Close(_) | Symbol::CloseInvisible)) {
			self.take(span, id, close, "right bracket");
		}
		Some((row, kind != Kind::End))
	}

	/// The scripts and primes on `base`, which is put in `out` with them. Returns whether there are primes, and whether there is anything else.
	#[allow(clippy::too_many_arguments)]
	fn scripts(
		&mut self,
		owner: NodeId,
		from: usize,
		mut base: Node,
		limits: bool,
		stop: Stop,
		depth: usize,
		out: &mut Vec<Node>,
	) -> (bool, bool) {
		let (mut primed, mut infix) = (false, false);
		if !self.sink.can_wrap(&base, depth) {
			let span = self.peek().span;
			self.sink.diag(
				DiagnosticCode::NestingTooDeep,
				span,
				"scripts are stacked too deeply; this one was read as having no base",
			);
			match base.kind {
				NodeKind::Row(items) => out.extend(items),
				_ => out.push(base),
			}
			base = self.sink.empty_row(self.pos);
		}
		if limits && matches!(self.peek().kind, Kind::Symbol(Symbol::Sub | Symbol::Sup | Symbol::Script(_))) {
			infix = true;
			base = self.limits(from, base, stop, depth);
			let next = self.peek();
			if !matches!(
				next.kind,
				Kind::Symbol(Symbol::Sub | Symbol::Sup | Symbol::Prime | Symbol::Degree | Symbol::Script(_))
			) {
				out.push(base);
				return (primed, infix);
			}
			if !matches!(next.kind, Kind::Symbol(Symbol::Prime | Symbol::Degree)) {
				let which = if matches!(next.kind, Kind::Symbol(Symbol::Sup | Symbol::Script(true))) {
					"over"
				} else {
					"under"
				};
				let message = format!("the base already has something {which} it");
				self.sink.diag(DiagnosticCode::DoubleScript, next.span, message);
			}
			if !self.sink.can_wrap(&base, depth) {
				out.push(base);
				base = self.sink.empty_row(self.pos);
			}
		}
		let mut scripted = self.sink.scripted(base);
		// A prime is a superscript, and so is a script on it: `x'^2` prints as `x` with both.
		let mut after_prime = false;
		loop {
			let Token { kind, span } = self.peek();
			let slot = match kind {
				Kind::Symbol(Symbol::Prime) => {
					primed = true;
					let mut primes = Vec::new();
					while let Token { kind: Kind::Symbol(Symbol::Prime), span } = self.peek() {
						self.skip_space(owner);
						primes.push(self.operator(sym::PRIME, span, "prime"));
					}
					scripted.sup = Some(self.sink.join_row(scripted.sup.take(), primes, span.start, self.pos));
					after_prime = true;
					continue;
				}
				Kind::Symbol(Symbol::Degree) if scripted.sup.is_none() => {
					// A ring in a superscript, as TeX writes a degree. A space before it is the row's, as one before a prime is.
					self.skip_space(owner);
					let ring = self.operator(sym::RING, span, "degree sign");
					scripted.sup = Some(self.sink.node(NodeKind::Row(vec![ring]), span));
					after_prime = false;
					continue;
				}
				Kind::Symbol(Symbol::Sup | Symbol::Script(true)) => Slot::Superscript,
				Kind::Symbol(Symbol::Sub | Symbol::Script(false)) => Slot::Subscript,
				_ => break,
			};
			self.skip_space(owner);
			infix = true;
			let joins = slot == Slot::Superscript && after_prime;
			let taken =
				if slot == Slot::Superscript { scripted.sup.is_some() && !joins } else { scripted.sub.is_some() };
			if taken {
				let which = if slot == Slot::Superscript { "superscript" } else { "subscript" };
				self.sink.diag(DiagnosticCode::DoubleScript, span, format!("the base already has a {which}"));
				out.push(self.sink.restart_scripts(&mut scripted, self.pos));
			} else if kind == Kind::Symbol(Symbol::Sub) && scripted.sup.is_some() && !after_prime {
				let message = "AsciiMath has a subscript only before a superscript; this was read as if it came first";
				self.sink.diag(DiagnosticCode::UnexpectedToken, span, message);
			}
			let (script, closed) = self.script(scripted.id, slot, Token { kind, span }, stop, depth);
			scripted.open = (!closed).then_some(slot);
			if slot == Slot::Subscript {
				scripted.sub = Some(script);
			} else if joins {
				let row_start = self.sink.span(script.id).start;
				scripted.sup = Some(self.sink.join_script(scripted.sup.take(), script, row_start, self.pos));
				after_prime = false;
			} else {
				scripted.sup = Some(script);
			}
		}
		out.push(self.sink.finish_scripts(scripted, self.pos));
		(primed, infix)
	}

	/// The script that `token` begins, or is, and whether it is closed: see [`Parser::argument`].
	fn script(&mut self, id: NodeId, slot: Slot, token: Token, stop: Stop, depth: usize) -> (Node, bool) {
		let Token { kind, span } = token;
		if matches!(kind, Kind::Symbol(Symbol::Script(_))) {
			let start = span.start + usize::from(self.text[span.start..].starts_with('\\'));
			self.sink.seg(Span::new(span.start, start), id, Part::Extra, "backslash");
			let chars: Vec<_> = self.text[start..span.end]
				.char_indices()
				.map(|(i, c)| (Span::new(start + i, start + i + c.len_utf8()), c))
				.collect();
			self.pos = span.end;
			return (self.sink.script_row(&chars, None), true);
		}
		let above = matches!(slot, Slot::Superscript | Slot::Over);
		self.take(span, id, Part::Before(slot), if above { "superscript mark" } else { "subscript mark" });
		match self.argument(id, Part::Extra, Part::After(slot), stop, depth, true) {
			Some(found) => found,
			None => (self.sink.empty_row(self.pos), true),
		}
	}

	/// What follows `^` and `_` after a symbol that has them over and under it.
	fn limits(&mut self, from: usize, base: Node, stop: Stop, depth: usize) -> Node {
		let id = self.sink.fresh();
		let start = self.sink.span(base.id).start;
		let mut modifiers = Modifiers::default();
		let mut end = self.pos;
		loop {
			let Token { kind, span } = self.peek();
			let (slot, taken) = match kind {
				Kind::Symbol(Symbol::Sup | Symbol::Script(true)) => (Slot::Over, modifiers.over.is_some()),
				Kind::Symbol(Symbol::Sub | Symbol::Script(false)) => (Slot::Under, modifiers.under.is_some()),
				_ => break,
			};
			if taken {
				break;
			}
			self.skip_space(id);
			if kind == Kind::Symbol(Symbol::Sub) && modifiers.over.is_some() {
				let message = "AsciiMath has a subscript only before a superscript; this was read as if it came first";
				self.sink.diag(DiagnosticCode::UnexpectedToken, span, message);
			}
			let (script, closed) = self.script(id, slot, Token { kind, span }, stop, depth);
			modifiers.open = (!closed).then_some(slot);
			*(if slot == Slot::Over { &mut modifiers.over } else { &mut modifiers.under }) = Some(script);
			end = self.pos;
		}
		let node = modify(&mut self.sink, from, id, base, modifiers, Span::new(start, end));
		self.sink.item(node, depth)
	}

	/// `frac(a)(b)`
	fn prefix_fraction(&mut self, name: Span, stop: Stop, depth: usize) -> Node {
		let id = self.sink.fresh();
		self.take(name, id, Part::Open, "fraction symbol");
		let part = |slot| (Part::Before(slot), Part::After(slot));
		let (open, close) = part(Slot::Numerator);
		let (numerator, denominator, closed) = match self.argument(id, open, close, stop, depth, false) {
			None => (self.sink.empty_row(self.pos), None, false),
			Some((numerator, false)) => (numerator, None, false),
			Some((numerator, true)) => {
				match self.argument(id, Part::Before(Slot::Denominator), Part::Close, stop, depth, false) {
					None => (numerator, None, false),
					Some((denominator, closed)) => (numerator, Some(denominator), closed),
				}
			}
		};
		let kind =
			NodeKind::Fraction { numerator: Box::new(numerator), denominator: denominator.map(Box::new), closed };
		self.sink.node_with(id, kind, Span::new(name.start, self.pos))
	}

	/// `sqrt(x)`, or `root(n)(x)`.
	fn root(&mut self, name: Span, indexed: bool, stop: Stop, depth: usize) -> Node {
		let id = self.sink.fresh();
		self.take(name, id, Part::Open, "root symbol");
		let mut index = None;
		let mut index_closed = true;
		if indexed {
			let (open, close) = (Part::Before(Slot::Index), Part::After(Slot::Index));
			let (row, closed) = match self.argument(id, open, close, stop, depth, false) {
				Some(found) => found,
				None => (self.sink.empty_row(self.pos), true),
			};
			index = Some(row);
			index_closed = closed;
		}
		let argument = if index_closed {
			self.argument(id, Part::Before(Slot::Radicand), Part::Close, stop, depth, false)
		} else {
			None
		};
		let (radicand, closed) = match argument {
			Some(found) => found,
			None => (self.sink.empty_row(self.pos), false),
		};
		let kind = NodeKind::Radical { index: index.map(Box::new), radicand: Box::new(radicand), closed };
		self.sink.node_with(id, kind, Span::new(name.start, self.pos))
	}

	/// `abs(x)`, `norm(x)`, `floor(x)`, or `ceil(x)`.
	fn absolute(&mut self, open: &str, name: Span, stop: Stop, depth: usize) -> Node {
		let id = self.sink.fresh();
		let close = || sym::closing_delimiter(open).to_string();
		self.take(name, id, Part::Open, "symbol for what encloses its argument");
		let (body, closed) = match self.argument(id, Part::Extra, Part::Close, stop, depth, false) {
			Some(found) => found,
			None => (self.sink.empty_row(self.pos), false),
		};
		let kind = NodeKind::Group { open: open.to_string(), body: Box::new(body), close: closed.then(close) };
		self.sink.node_with(id, kind, Span::new(name.start, self.pos))
	}

	/// `bar(x)` and its like, with the one argument that the sign goes over or under.
	fn accent(&mut self, name: Span, place: Slot, sign: &'static str, stop: Stop, depth: usize) -> Node {
		let from = self.sink.mark();
		let sign = self.operator(sign, name, "accent symbol");
		// The brackets are the sign's, since its node is sure to stay.
		let argument = self.argument(sign.id, Part::Extra, Part::Extra, stop, depth, false);
		let open = matches!(argument, Some((_, false))).then_some(Slot::Base);
		let base = self.sink.as_base(argument.map(|(row, _)| row), self.pos);
		let row = self.sink.node(NodeKind::Row(vec![sign]), name);
		let id = self.sink.fresh();
		let span = Span::new(name.start, self.pos);
		let node = modify(&mut self.sink, from, id, base, Modifiers::one(place, row, open), span);
		self.sink.item(node, depth)
	}

	/// `bb` and its like: the letters and numerals of the one argument, in the face, or as they are if there is none. The symbol and the brackets are the letter's or the numeral's if there is one, and otherwise the row's.
	fn face(&mut self, owner: NodeId, name: Span, face: Option<Face>, stop: Stop, depth: usize) -> Last {
		let from = self.sink.mark();
		self.take(name, owner, Part::Extra, "typeface symbol");
		let Some((row, closed)) = self.argument(owner, Part::Extra, Part::Extra, stop, depth, false) else {
			let message = if self.pos >= self.text.len() {
				"this has nothing after it yet"
			} else {
				"this has to have the letters it applies to after it"
			};
			self.sink.diag(DiagnosticCode::PartialToken, name, message);
			return Last::Many(Vec::new(), name);
		};
		let mut items = match row.kind {
			NodeKind::Row(items) => items,
			// An argument is a row, unless the backstop in `Sink::node_with` made it unparsed text, which is then its one item.
			kind => vec![Node { id: row.id, kind }],
		};
		let others = face.is_some_and(|face| faces::apply(face, &mut items));
		let span = Span::new(name.start, self.pos);
		if !closed {
			self.sink.diag(DiagnosticCode::UnclosedDelimiter, span, "this bracket is not closed");
		}
		if others {
			let message = "this is supported only around letters and numerals; what else is in it was read as it is";
			self.sink.diag(DiagnosticCode::UnsupportedConstruct, name, message);
		} else if let [one] = items.as_slice() {
			self.sink.give(from..self.sink.mark(), one.id, false);
		}
		match <[Node; 1]>::try_from(items) {
			Ok([one]) => Last::One(one),
			Err(items) => Last::Many(items, span),
		}
	}

	/// `overset(a)(x)` and its like: first what goes over or under, and then what it goes over or under.
	fn placed(&mut self, name: Span, place: Slot, stop: Stop, depth: usize) -> Node {
		let from = self.sink.mark();
		let id = self.sink.fresh();
		self.take(name, id, Part::Open, "symbol");
		let (modifier, closed) = match self.argument(id, Part::Before(place), Part::After(place), stop, depth, false) {
			Some(found) => found,
			None => (self.sink.empty_row(self.pos), true),
		};
		let mut open = (!closed).then_some(place);
		let mut argument = None;
		if closed
			&& let Some((row, closed)) = self.argument(id, Part::Before(Slot::Base), Part::Close, stop, depth, false)
		{
			argument = Some(row);
			open = (!closed).then_some(Slot::Base);
		}
		let base = self.sink.as_base(argument, self.pos);
		let span = Span::new(name.start, self.pos);
		let node = modify(&mut self.sink, from, id, base, Modifiers::one(place, modifier, open), span);
		self.sink.item(node, depth)
	}
}

fn is_left_bracket(symbol: Symbol) -> bool {
	use Symbol::*;
	matches!(symbol, Open(_) | OpenInvisible | LeftSign(_))
}
