//! UnicodeMath to tree.
//!
//! Section 3.9 of the note gives the precedence, from the loosest: brackets and the like; the signs of operation and comparison, and a space; the fraction line; the n-ary operators and their limits; subscripts and superscripts; roots and the marks over and under an expression; and the combining marks. An operand is what comes between two signs: letters, numerals, and the constructs that bind more tightly than the fraction line, side by side. So in `a+b/c` only `b` is over the line, in `ab/c` both letters are, and in `x^2y` both `2` and `y` are in the superscript. A space ends an operand, so `x^2 y` has only the `2`.
//!
//! [`Parser::row`] reads the signs and what is between them, [`Parser::element`] a fraction or an operand, [`Parser::operand`] the factors side by side, and [`Parser::factor`] one of them with its scripts and marks. When brackets are all there is of the part of a fraction, of a script, or of a root, they only group it, and are not printed, so they leave no group in the tree: `(a+b)/2` has no brackets in print. Those around what a function or a sum applies to are printed.
//!
//! A function name is followed by U+2061 in Word, by a space, or by brackets, and what follows it is its argument. As in the other print notations, the tree does not say how far that goes: it is what comes next in the row.

use std::{
	cell::OnceCell,
	collections::{HashMap, HashSet},
};

use super::{
	BRACKETS_OVER_UNDER, Columns, FUNCTION_APPLY, NARYAND, PLACEHOLDER, combining, has_limits, is_combining,
	keyword_begun_by,
	lexer::{self, Kind, Token, is_space},
	table, unsupported,
};
use crate::{
	Notation, Options, Parsed,
	bars::{ends_operand, may_open, settle, settle_colons},
	characters::{fraction_char, script_char},
	diag::{Diagnostic, DiagnosticCode, quote},
	map::Part,
	modified::{Modifiers, mark, modify},
	quotes::settle_quotes,
	sink::Sink,
	symbols::{self as sym, OperatorClass, canonical_operator, is_function_name, is_large_operator, operator_class},
	text::Span,
	tree::{Align, Column, Node, NodeId, NodeKind, Slot, fit_columns},
	words,
};

const TOO_DEEP: &str = "this is nested too deeply to be read";

pub(super) fn parse(input: &str, options: &Options) -> Parsed {
	let mut sink = Sink::new(input, Notation::UnicodeMath, &options.limits);
	let root_id = sink.fresh();
	let mut parser =
		Parser { text: input, pos: 0, sink, parens: HashMap::new(), plain_until: 0, indexed: OnceCell::new() };
	let items = parser.row(root_id, Stop::default(), 0);
	let mut root = parser.sink.node_with(root_id, NodeKind::Row(items), Span::new(0, input.len()));
	let mut doubtful = Vec::new();
	settle(&mut root, false, &mut doubtful, &|id| parser.sink.span(id));
	settle_colons(&mut root, false, &Default::default(), &mut doubtful, &|id| parser.sink.span(id));
	doubtful.into_iter().for_each(|diagnostic| parser.sink.diag_full(diagnostic));
	settle_quotes(&mut root, &mut parser.sink);
	parser.sink.finish(root)
}

/// What ends the row being parsed, besides the end of the input.
#[derive(Clone, Copy, Default)]
struct Stop {
	/// A right bracket: the row is somewhere inside brackets.
	close: bool,
	/// A vertical bar after an operand: the row is directly between bars.
	bar: bool,
	/// The same for a double bar.
	double_bar: bool,
	/// `&`: the row is the index of a root, or a cell of a table.
	cell: bool,
	/// `@`: the row is a cell of a table.
	line: bool,
}

/// What a factor comes to.
enum Last {
	One(Node),
	/// What brackets that make no group enclose, or nothing.
	Many(Vec<Node>, Span),
}

/// Where the brackets of a group written `(` and `)` are, so that they can be given to what they turn out to enclose: see [`Parser::part`].
struct Parens {
	/// Where the group's segments begin: see [`Sink::mark`].
	from: usize,
	open: Span,
	close: Option<Span>,
}

struct Parser<'a> {
	text: &'a str,
	pos: usize,
	sink: Sink<'a>,
	parens: HashMap<NodeId, Parens>,
	/// The letters before this position are known to be no function name.
	plain_until: usize,
	/// Where the brackets that hold the index of a radical and its `&` begin, just after the left one. Found when first asked for.
	indexed: OnceCell<HashSet<usize>>,
}

/// The right brackets, which close any left one.
fn is_close(c: char) -> bool {
	matches!(
		c,
		')' | ']' | '}' | '\u{3017}' | '\u{2524}' | '\u{27E9}' | '\u{230B}' | '\u{2309}' | '\u{27E7}' | '\u{27EB}'
	)
}

/// The left brackets other than `(`, `[`, and `{`. What they enclose is read as for any other. Only the angle bracket makes a group in the tree; for the others, they and the right one are signs in the row.
fn is_other_open(c: char) -> bool {
	matches!(c, '\u{27E8}' | '\u{230A}' | '\u{2308}' | '\u{27E6}' | '\u{27EA}')
}

/// The sign that a bracket after `├` or `┤` is, if the character is one.
fn override_sign(c: char) -> Option<&'static str> {
	Some(match c {
		'(' => "(",
		')' => ")",
		'[' => "[",
		']' => "]",
		'{' => "{",
		'}' => "}",
		'|' => sym::BAR,
		'\u{2016}' => sym::DOUBLE_BAR,
		'\u{27E8}' => "\u{27E8}",
		'\u{27E9}' => "\u{27E9}",
		'\u{230A}' => "\u{230A}",
		'\u{230B}' => "\u{230B}",
		'\u{2308}' => "\u{2308}",
		'\u{2309}' => "\u{2309}",
		_ => return None,
	})
}

/// True for the signs that the tree has a group for.
fn makes_group(open: &str, close: Option<&str>) -> bool {
	let group = |sign: &str| sym::is_open_delimiter(sign);
	let bar = |sign: &str| sign == sym::BAR || sign == sym::DOUBLE_BAR;
	match close {
		Some(close) => (group(open) && group_close(close)) || (bar(open) && close == open),
		None => group(open),
	}
}

fn group_close(sign: &str) -> bool {
	sym::is_close_delimiter(sign)
}

/// The degree sign, which is a ring in a superscript in the tree.
const DEGREE: char = '\u{B0}';

/// True for primes, written `'` or as the characters.
fn prime_count(c: char) -> usize {
	match c {
		'\'' | '\u{2032}' => 1,
		'\u{2033}' => 2,
		'\u{2034}' => 3,
		'\u{2057}' => 4,
		_ => 0,
	}
}

impl<'a> Parser<'a> {
	fn peek(&self) -> Token {
		lexer::next(self.text, self.pos)
	}

	/// The token after `token`.
	fn after(&self, token: Token) -> Token {
		lexer::next(self.text, token.span.end)
	}

	/// The first token at the current position that is not white space.
	fn peek_past_spaces(&self) -> Token {
		let mut token = self.peek();
		while matches!(token.kind, Kind::Space | Kind::Glue) {
			token = self.after(token);
		}
		token
	}

	fn take(&mut self, span: Span, owner: NodeId, part: Part, label: &'static str) {
		self.sink.seg(span, owner, part, label);
		self.pos = span.end;
	}

	/// Takes the white space at the current position. True if there was any.
	fn skip_spaces(&mut self, owner: NodeId) -> bool {
		let start = self.pos;
		while let Token { kind: Kind::Space | Kind::Glue, span } = self.peek() {
			self.take(span, owner, Part::Extra, "space");
		}
		self.pos > start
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
		let node = self.leaf(NodeKind::Unknown { notation: Notation::UnicodeMath, text }, span, "unrecognized");
		self.sink.diag_full(Diagnostic::new(code, span, message).with_node(node.id));
		node
	}

	fn too_deep(&mut self, span: Span) -> Node {
		self.unknown(span, DiagnosticCode::NestingTooDeep, TOO_DEEP)
	}

	/// Parses items until something in `stop` (which is left unread) or the end of the input. `depth` counts the constructs the row is inside.
	fn row(&mut self, owner: NodeId, stop: Stop, depth: usize) -> Vec<Node> {
		let mut items = Vec::new();
		loop {
			self.skip_spaces(owner);
			let token = self.peek();
			let Token { kind, span } = token;
			let c = match kind {
				Kind::End => break,
				Kind::Char(c) => Some(c),
				_ => None,
			};
			match c {
				Some(c) if is_close(c) => {
					if stop.close {
						break;
					}
					let message = format!("this {c} closes nothing", c = quote(c));
					let node = match override_sign(c) {
						Some(sign) if c != '\u{2524}' => self.operator(sign, span, "right bracket"),
						_ => self.unknown(span, DiagnosticCode::UnmatchedClose, message.clone()),
					};
					if matches!(node.kind, NodeKind::Operator(_)) {
						let diagnostic = Diagnostic::new(DiagnosticCode::UnmatchedClose, span, message);
						self.sink.diag_full(diagnostic.with_node(node.id));
					}
					items.push(node);
					continue;
				}
				Some('|') if stop.bar && ends_operand(&items) => break,
				Some('\u{2016}') if stop.double_bar && ends_operand(&items) => break,
				Some('&') if stop.cell => break,
				Some('@') if stop.line => break,
				_ => {}
			}
			let before = self.pos;
			let count = items.len();
			self.element(owner, stop, depth, &mut items);
			if self.pos == before {
				// Every path above consumes something. This keeps a mistake there from becoming an endless loop.
				debug_assert!(false, "the UnicodeMath parser stalled at {before}");
				let end = before + self.text[before..].chars().next().map_or(0, char::len_utf8);
				items.push(self.unknown(
					Span::new(before, end),
					DiagnosticCode::UnexpectedToken,
					"this could not be read",
				));
			}
			// A bar at the end of the input after an operand may be the first of a pair.
			if c == Some('|')
				&& self.peek().kind == Kind::End
				&& let [bar] = &items[count..]
				&& crate::bars::is_bar(bar)
				&& ends_operand(&items[..count])
			{
				self.sink.diag_full(may_open(bar.id, span));
			}
		}
		items
	}

	/// A fraction or an operand, or a sign, a sum, or anything else that is not part of one.
	fn element(&mut self, owner: NodeId, stop: Stop, depth: usize, out: &mut Vec<Node>) {
		let token = self.peek();
		if let Kind::Char(c) = token.kind
			&& is_large_operator(canonical_operator(&c.to_string()))
		{
			self.nary(owner, c, token.span, stop, depth, out);
			return;
		}
		let start = out.len();
		// `¦` puts one thing over another as `/` does, with no line.
		let fraction_line = |token: Token| matches!(token.kind, Kind::Char('/' | '\u{2044}' | '\u{00A6}'));
		if !fraction_line(token) && !self.starts_factor(token, stop, false) {
			let from = self.sink.mark();
			let node = self.sign(owner, token);
			// A script right after a sign is on it.
			let next = self.peek();
			let scripted = matches!(next.kind, Kind::Char(c) if matches!(c, '_' | '^' | '\u{252C}' | '\u{2534}') || prime_count(c) > 0)
				&& next.span.start == token.span.end;
			match node {
				Some(node) if scripted && matches!(node.kind, NodeKind::Operator(_)) => {
					match self.postfix(owner, from, Last::One(node), stop, depth, true) {
						Last::One(node) => out.push(node),
						Last::Many(items, _) => out.extend(items),
					}
				}
				Some(node) => out.push(node),
				None => {}
			}
			return;
		}
		self.operand(owner, stop, depth, out);
		while fraction_line(self.peek_past_spaces()) {
			self.skip_spaces(owner);
			let Token { kind, span: mark } = self.peek();
			let line = kind != Kind::Char('\u{00A6}');
			self.fraction(start, mark, line, stop, depth, out);
		}
	}

	/// The fraction line at `mark`, after the items from `start` on, which are what is over it. Fractions go from left to right, so that `a/b/c` has `a/b` over the second line. Without `line`, the mark is one that puts nothing between the two.
	#[allow(clippy::too_many_arguments)]
	fn fraction(&mut self, start: usize, mark: Span, line: bool, stop: Stop, depth: usize, out: &mut Vec<Node>) {
		let (first, second) = if line { (Slot::Numerator, Slot::Denominator) } else { (Slot::Upper, Slot::Lower) };
		// Fractions go to the left, so each line makes the numerator taller: a long run of them stops where the tree would be too tall.
		let tall = out[start..].iter().any(|item| !self.sink.can_enclose(item, depth, false));
		if depth >= self.sink.max_depth() || tall {
			out.push(self.too_deep(mark));
			return;
		}
		let id = self.sink.fresh();
		let begin = out.get(start).map_or(mark.start, |item| self.sink.span(item.id).start);
		let numerator = out.split_off(start);
		let (numerator, _) = if numerator.is_empty() {
			(self.sink.empty_row(mark.start), true)
		} else {
			self.part(id, [Part::Open, Part::After(first)], numerator)
		};
		self.take(mark, id, Part::Before(second), if line { "fraction line" } else { "stack mark" });
		self.skip_spaces(id);
		let mut below = Vec::new();
		self.operand(id, stop, depth + 1, &mut below);
		let (denominator, closed) = if below.is_empty() {
			(self.sink.empty_row(self.pos), false)
		} else {
			self.part(id, [Part::Before(second), Part::Close], below)
		};
		let (above, below) = (Box::new(numerator), Some(Box::new(denominator)));
		let kind = if line {
			NodeKind::Fraction { numerator: above, denominator: below, closed }
		} else {
			NodeKind::Stack { upper: above, lower: below, closed }
		};
		let node = self.sink.node_with(id, kind, Span::new(begin, self.pos));
		out.push(self.sink.item(node, depth));
	}

	/// The row for the part of a structure that `items` are, without the brackets around them if they are all there is, and whether it is closed. The brackets then belong to `id`, as `parts`.
	fn part(&mut self, id: NodeId, [before, after]: [Part; 2], mut items: Vec<Node>) -> (Node, bool) {
		if let [Node { id: group, kind: NodeKind::Group { open, close, .. } }] = items.as_slice()
			&& open == "("
			&& close.as_deref().is_none_or(|close| close == ")")
			&& let Some(parens) = self.parens.remove(group)
			&& let Some(Node { kind: NodeKind::Group { body, close, .. }, id: group }) = items.pop()
		{
			self.sink.claim(parens.from, parens.open, id, before, "left bracket");
			if let Some(span) = parens.close {
				self.sink.claim(parens.from, span, id, after, "right bracket");
			}
			self.sink.reassign(parens.from, group, id);
			let closed = close.is_some() && !body.ends_open();
			return (*body, closed);
		}
		let start = items.first().map_or(self.pos, |item| self.sink.span(item.id).start);
		let row = self.sink.node(NodeKind::Row(items), Span::new(start, self.pos));
		let closed = !row.ends_open();
		(row, closed)
	}

	/// True if `token` begins a factor. `after_factor` is true if a factor comes directly before it.
	fn starts_factor(&self, token: Token, stop: Stop, after_factor: bool) -> bool {
		let c = match token.kind {
			Kind::Letter(_) | Kind::Number | Kind::Text(..) => return true,
			Kind::Char(c) => c,
			_ => return false,
		};
		// A bar followed by a space closes, after an operand.
		let closes = || {
			let rest = &self.text[token.span.end..];
			after_factor && rest.chars().next().is_none_or(|c| is_space(c) || is_close(c))
		};
		match c {
			'(' | '[' | '{' | '\u{3016}' | '\u{251C}' => true,
			c if is_other_open(c) => true,
			'|' => !(after_factor && stop.bar) && !closes(),
			'\u{2016}' => !(after_factor && stop.double_bar) && !closes(),
			'\u{221A}' | '\u{221B}' | '\u{221C}' | '\u{24AD}' | '\u{00AF}' | '\u{2581}' | '\u{249C}' => true,
			PLACEHOLDER => true,
			'_' | '^' | '\u{252C}' | '\u{2534}' => !after_factor,
			c if script_char(c).is_some() => !after_factor,
			c if fraction_char(c).is_some() => true,
			c if BRACKETS_OVER_UNDER.iter().any(|(other, ..)| *other == c) => true,
			c if (table(c).is_some() || unsupported(c).is_some()) && self.text[token.span.end..].starts_with('(') => {
				true
			}
			c => sym::is_sign_identifier(canonical_operator(&c.to_string())),
		}
	}

	/// Factors side by side, with `!` after any of them. True if there was one.
	fn operand(&mut self, owner: NodeId, stop: Stop, depth: usize, out: &mut Vec<Node>) -> bool {
		self.factors(owner, stop, depth, [true, true], out)
	}

	/// [`Parser::operand`], with or without the scripts of the factors, and with or without `!` after them.
	fn factors(
		&mut self,
		owner: NodeId,
		stop: Stop,
		depth: usize,
		[scripts, bang]: [bool; 2],
		out: &mut Vec<Node>,
	) -> bool {
		let mut any = false;
		loop {
			let token = self.peek();
			if token.kind == Kind::Glue && any {
				self.take(token.span, owner, Part::Extra, "space");
				continue;
			}
			if any && bang && token.kind == Kind::Char('!') {
				out.push(self.operator(sym::FACTORIAL, token.span, "operator"));
				continue;
			}
			if !self.starts_factor(token, stop, any) {
				return any;
			}
			let before = self.pos;
			self.factor(owner, stop, depth, scripts, out);
			if self.pos == before {
				return any;
			}
			any = true;
		}
	}

	/// One factor: something that binds more tightly than the fraction line, with its scripts and the marks over and under it. Without `scripts`, it takes no `_`, `^`, `┬`, or `┴`, which in a script begin another.
	fn factor(&mut self, owner: NodeId, stop: Stop, depth: usize, scripts: bool, out: &mut Vec<Node>) {
		let from = self.sink.mark();
		let Some((last, function)) = self.primary(owner, stop, depth) else { return };
		let last = self.postfix(owner, from, last, stop, depth, scripts);
		// The empty base of scripts that did not come is nothing.
		let items = match last {
			Last::One(node) => vec![node],
			Last::Many(items, _) => items,
		};
		out.extend(items.into_iter().filter(|item| !matches!(item.kind, NodeKind::Row(_))));
		if !function {
			return;
		}
		// What a function applies to follows `⁡`, `▒`, a space, or nothing.
		let token = self.peek();
		let separated = match token.kind {
			Kind::Char(FUNCTION_APPLY | NARYAND) => {
				self.take(token.span, owner, Part::Extra, "function application");
				self.skip_spaces(owner);
				true
			}
			Kind::Space | Kind::Glue => {
				let next = lexer::next(self.text, self.peek_past_spaces().span.start);
				let next = Token { kind: next.kind, span: next.span };
				if self.starts_factor(next, stop, false) {
					self.skip_spaces(owner);
					true
				} else {
					false
				}
			}
			_ => false,
		};
		if (separated || self.starts_factor(self.peek(), stop, false)) && depth + 1 < self.sink.max_depth() {
			self.operand(owner, stop, depth + 1, out);
		}
	}

	/// What a factor begins with, and whether it is a function name. `None` at what is no factor.
	fn primary(&mut self, owner: NodeId, stop: Stop, depth: usize) -> Option<(Last, bool)> {
		let Token { kind, span } = self.peek();
		let node = match kind {
			// Some of the signs are letters in a circle.
			Kind::Letter(c) | Kind::Char(c)
				if let Some(around) = table(c)
					&& self.text[span.end..].starts_with('(') =>
			{
				self.table(span, around, depth)
			}
			Kind::Letter(c) => {
				if c.is_ascii_alphabetic() && self.text[span.start..].starts_with(c) && span.start >= self.plain_until {
					let rest = &self.text[span.start..];
					let run = rest.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(rest.len());
					let name = &rest[..run];
					self.plain_until = span.start + run;
					if is_function_name(name) {
						let span = Span::new(span.start, span.start + run);
						let node = self.leaf(NodeKind::Identifier(name.to_string()), span, "function name");
						return Some((Last::One(node), true));
					}
				}
				self.leaf(NodeKind::Identifier(c.to_string()), span, "letter")
			}
			Kind::Number => self.number(span),
			Kind::Text(inside, closed) => return Some((self.quoted(owner, span, inside, closed), false)),
			Kind::Char(c) => {
				let at_depth = depth >= self.sink.max_depth();
				match c {
					'(' | '[' | '{' | '\u{3016}' | '|' | '\u{2016}' | '\u{251C}' if at_depth => {
						let node = match override_sign(c) {
							Some(sign) => self.operator(sign, span, "left bracket"),
							None => self.too_deep(span),
						};
						let message = "brackets are nested too deeply; this one was left unpaired";
						self.sink.diag(DiagnosticCode::NestingTooDeep, span, message);
						node
					}
					c if is_other_open(c) && at_depth => self.too_deep(span),
					'(' if self.text[span.end..].starts_with(['_', '^']) => {
						return Some((self.prescript(span, depth), false));
					}
					'(' | '[' | '{' => return Some((self.group(owner, span, override_sign(c), depth), false)),
					c if is_other_open(c) => {
						return Some((self.group(owner, span, override_sign(c), depth), false));
					}
					'\u{3016}' => return Some((self.group(owner, span, None, depth), false)),
					'\u{251C}' => {
						// `├` and the bracket it makes a left one, if any.
						let next = self.text[span.end..].chars().next();
						let sign = next.and_then(override_sign);
						let span = match (sign, next) {
							(Some(_), Some(next)) => Span::new(span.start, span.end + next.len_utf8()),
							_ => span,
						};
						return Some((self.group(owner, span, sign, depth), false));
					}
					'|' if self.text[span.end..].starts_with(['_', '^']) => {
						// "Evaluated at", which carries scripts.
						self.operator(sym::BAR, span, "vertical bar")
					}
					'|' | '\u{2016}' => {
						let sign = if c == '|' { sym::BAR } else { sym::DOUBLE_BAR };
						return Some((self.bar(sign, span, stop, depth), false));
					}
					_ if at_depth => self.too_deep(span),
					'\u{221A}' | '\u{221B}' | '\u{221C}' => self.root(c, span, stop, depth),
					'\u{24AD}' => self.root_of(span, stop, depth),
					'\u{00AF}' => self.over_under(span, sym::MACRON, true, stop, depth),
					'\u{2581}' => self.over_under(span, sym::MACRON, false, stop, depth),
					'\u{249C}' => self.absolute(span, stop, depth),
					PLACEHOLDER => {
						self.take(span, owner, Part::Extra, "placeholder");
						return Some((Last::Many(Vec::new(), span), false));
					}
					'_' | '^' | '\u{252C}' | '\u{2534}' => self.sink.empty_row(span.start),
					c if script_char(c).is_some() => self.sink.empty_row(span.start),
					c if let Some(node) = self.sink.fraction_char(None, c, span, depth) => {
						self.pos = span.end;
						node
					}
					c if let Some(&(_, sign, over)) = BRACKETS_OVER_UNDER.iter().find(|(other, ..)| *other == c) => {
						self.over_under(span, sign, over, stop, depth)
					}
					// Alone, the sign of a structure is only a sign.
					c if let Some(name) = unsupported(c)
						&& self.text[span.end..].starts_with('(') =>
					{
						self.unsupported(span, name)
					}
					c => self.leaf(NodeKind::Identifier(canonical_operator(&c.to_string()).to_string()), span, "sign"),
				}
			}
			_ => return None,
		};
		Some((Last::One(node), false))
	}

	/// The scripts, primes, and marks after a factor.
	fn postfix(&mut self, owner: NodeId, from: usize, mut last: Last, stop: Stop, depth: usize, scripts: bool) -> Last {
		loop {
			let token = self.peek();
			let c = match token.kind {
				Kind::Char(c) => c,
				// A no-break space may stand between brackets and the mark over them.
				Kind::Glue if matches!(self.after(token).kind, Kind::Char(c) if is_combining(c)) => {
					self.take(token.span, owner, Part::Extra, "space");
					continue;
				}
				_ => return last,
			};
			let scripted = prime_count(c) > 0
				|| c == DEGREE
				|| script_char(c).is_some()
				|| (scripts && matches!(c, '_' | '^' | '\u{252C}' | '\u{2534}'));
			if !is_combining(c) && !scripted {
				return last;
			}
			let (base, many) = match last {
				Last::One(node) => (node, false),
				Last::Many(mut items, span) => match items.len() {
					1 => (items.remove(0), false),
					_ => (self.sink.node(NodeKind::Row(items), span), true),
				},
			};
			if depth >= self.sink.max_depth() || !self.sink.can_wrap(&base, depth) {
				// What was read stays as it was, items of the row, and not in a row of its own.
				let mut items = match base.kind {
					NodeKind::Row(items) if many => items,
					_ => vec![base],
				};
				let start = items.first().map_or(token.span.start, |item| self.sink.span(item.id).start);
				items.push(self.too_deep(token.span));
				return Last::Many(items, Span::new(start, self.pos));
			}
			last = Last::One(if is_combining(c) {
				self.accent(from, base, c, token.span)
			} else if matches!(c, '\u{252C}' | '\u{2534}') {
				self.limits(from, base, stop, depth)
			} else {
				self.scripts(from, base, stop, depth, scripts, None)
			});
		}
	}

	/// A combining mark over or under `base`. The brackets around what it is over are not printed.
	fn accent(&mut self, from: usize, base: Node, c: char, span: Span) -> Node {
		let id = self.sink.fresh();
		let start = self.sink.span(base.id).start;
		let written = c.to_string();
		let (sign, over) = combining(c).unwrap_or((mark(&written), true));
		let sign_node = self.operator(sign, span, "accent");
		if combining(c).is_none() {
			let message = format!("the mark {c} is not supported", c = quote(c));
			self.sink.diag_full(
				Diagnostic::new(DiagnosticCode::UnsupportedConstruct, span, message).with_node(sign_node.id),
			);
		}
		let (base, _) = self.part(id, [Part::Extra, Part::Extra], vec![base]);
		let base = match base.kind {
			NodeKind::Row(mut items) if items.len() == 1 => items.remove(0),
			kind => Node { id: base.id, kind },
		};
		let row = self.sink.node(NodeKind::Row(vec![sign_node]), span);
		let (under, over) = if over { (None, Some(row)) } else { (Some(row), None) };
		modify(&mut self.sink, from, id, base, Modifiers { under, over, open: None }, Span::new(start, self.pos))
	}

	/// `┬` and `┴`, which put what follows them under and over `base`.
	fn limits(&mut self, from: usize, base: Node, stop: Stop, depth: usize) -> Node {
		let id = self.sink.fresh();
		let start = self.sink.span(base.id).start;
		let mut modifiers = Modifiers::default();
		loop {
			let Token { kind, span } = self.peek();
			let slot = match kind {
				Kind::Char('\u{252C}') if modifiers.under.is_none() => Slot::Under,
				Kind::Char('\u{2534}') if modifiers.over.is_none() => Slot::Over,
				_ => break,
			};
			let label = if slot == Slot::Over { "above mark" } else { "below mark" };
			self.take(span, id, Part::Before(slot), label);
			let (row, closed) = self.script_argument(id, slot, stop, depth, None);
			modifiers.open = (!closed).then_some(slot);
			*(if slot == Slot::Over { &mut modifiers.over } else { &mut modifiers.under }) = Some(row);
		}
		let node = modify(&mut self.sink, from, id, base, modifiers, Span::new(start, self.pos));
		self.sink.item(node, depth)
	}

	/// The scripts and primes on `base`. With `only`, just the scripts that begin with that mark, for `a_b_c`, in which `b_c` is the subscript.
	#[allow(clippy::too_many_arguments)]
	fn scripts(
		&mut self,
		from: usize,
		base: Node,
		stop: Stop,
		depth: usize,
		scripts: bool,
		only: Option<char>,
	) -> Node {
		let id = self.sink.fresh();
		let start = self.sink.span(base.id).start.min(self.pos);
		let limits = has_limits(&base);
		let mut sub: Option<Node> = None;
		let mut sup: Option<Node> = None;
		let mut open = None;
		let mut after_prime = false;
		loop {
			let Token { kind, span } = self.peek();
			let c = match kind {
				Kind::Char(c) => c,
				_ => break,
			};
			if only.is_some_and(|only| only != c) {
				break;
			}
			if prime_count(c) > 0 {
				let mut primes = Vec::new();
				while let Token { kind: Kind::Char(c), span } = self.peek() {
					let count = prime_count(c);
					if count == 0 {
						break;
					}
					let first = self.operator(sym::PRIME, span, "prime");
					primes.push(first);
					for _ in 1..count {
						primes.push(self.sink.node(NodeKind::Operator(sym::PRIME.to_string()), Span::empty(span.end)));
					}
				}
				sup = Some(self.sink.join_row(sup.take(), primes, span.start, self.pos));
				after_prime = true;
				continue;
			}
			if c == DEGREE {
				if sup.is_some() {
					break;
				}
				// A ring in a superscript, as TeX writes a degree.
				let ring = self.operator(sym::RING, span, "degree sign");
				sup = Some(self.sink.node(NodeKind::Row(vec![ring]), span));
				after_prime = false;
				continue;
			}
			if let Some((_, superscript)) = script_char(c) {
				let taken = if superscript { sup.is_some() && !after_prime } else { sub.is_some() };
				if taken {
					break;
				}
				let row = self.unicode_script(superscript);
				if superscript {
					sup = Some(self.sink.join_script(sup.take(), row, span.start, self.pos));
					after_prime = false;
				} else {
					sub = Some(row);
				}
				continue;
			}
			let slot = match c {
				'_' if scripts && sub.is_none() => Slot::Subscript,
				'^' if scripts && (sup.is_none() || after_prime) => Slot::Superscript,
				_ => break,
			};
			if open.is_some() {
				break;
			}
			let label = if slot == Slot::Superscript { "superscript mark" } else { "subscript mark" };
			self.take(span, id, Part::Before(slot), label);
			let (script, closed) = self.script_argument(id, slot, stop, depth, Some(c));
			open = (!closed).then_some(slot);
			if slot == Slot::Subscript {
				sub = Some(script);
			} else if after_prime {
				sup = Some(self.sink.join_script(sup.take(), script, span.start, self.pos));
				after_prime = false;
			} else {
				sup = Some(script);
			}
		}
		let span = Span::new(start, self.pos);
		let primes_only = sub.is_none() && sup.as_ref().is_some_and(sym::is_primes);
		if limits && !primes_only && (sub.is_some() || sup.is_some()) {
			let modifiers = Modifiers {
				under: sub,
				over: sup,
				open: open.map(|slot| match slot {
					Slot::Subscript => Slot::Under,
					_ => Slot::Over,
				}),
			};
			let node = modify(&mut self.sink, from, id, base, modifiers, span);
			return self.sink.item(node, depth);
		}
		if sub.is_none() && sup.is_none() {
			self.sink.reassign(from, id, base.id);
			return base;
		}
		let kind = NodeKind::Scripts { base: Box::new(base), sub: sub.map(Box::new), sup: sup.map(Box::new), open };
		self.sink.node_with(id, kind, span)
	}

	/// What follows `_`, `^`, `┬`, or `┴`: signs that begin it, as in `x^-1` and `ℕ^+`, and then factors side by side, which take no scripts of their own. A comma or a full stop with a letter or a digit after it is part of it too: `a_i,j`. Another `mark` after it is a script on it: `a_b_c`. Returns the row, and whether it is closed.
	fn script_argument(
		&mut self,
		id: NodeId,
		slot: Slot,
		stop: Stop,
		depth: usize,
		mark: Option<char>,
	) -> (Node, bool) {
		let start = self.pos;
		if depth + 1 >= self.sink.max_depth() {
			return (self.sink.empty_row(start), true);
		}
		let mut items = Vec::new();
		loop {
			let token = self.peek();
			let sign = match token.kind {
				Kind::Char(c) => Some(canonical_operator(&c.to_string()).to_string()),
				Kind::Sign(sign) => Some(sign.to_string()),
				_ => None,
			};
			let leading = sign
				.as_deref()
				.is_some_and(|sign| operator_class(sign) == OperatorClass::Sign || sign == sym::ASTERISK);
			if items.is_empty() && leading {
				let sign = sign.unwrap_or_default();
				items.push(self.operator(&sign, token.span, "operator"));
				continue;
			}
			break;
		}
		let mut factors = false;
		loop {
			let token = self.peek();
			// Another script mark begins another script, not one on nothing.
			let mark = matches!(token.kind, Kind::Char('_' | '^' | '\u{252C}' | '\u{2534}'));
			if !mark && self.starts_factor(token, stop, factors) {
				let before = self.pos;
				self.factor(id, stop, depth + 1, false, &mut items);
				if self.pos == before {
					break;
				}
				factors = true;
				continue;
			}
			if factors
				&& let Kind::Char(c @ (',' | '.')) = token.kind
				&& self.text[token.span.end..].starts_with(|c: char| c.is_alphanumeric())
			{
				items.push(self.operator(&c.to_string(), token.span, "operator"));
				continue;
			}
			break;
		}
		let (parts, close) = (Part::Extra, Part::After(slot));
		let (mut row, mut closed) =
			if items.is_empty() { (self.sink.empty_row(start), false) } else { self.part(id, [parts, close], items) };
		// `a_b_c`: the second subscript is on the first, if the tree can be as tall as that makes it.
		let wraps = match &row.kind {
			NodeKind::Row(items) if items.len() == 1 => self.sink.can_wrap(&items[0], depth + 1),
			_ => self.sink.can_wrap(&row, depth + 1),
		};
		if let Some(mark) = mark
			&& self.peek().kind == Kind::Char(mark)
			&& closed
			&& wraps
		{
			let from = self.sink.mark();
			let base = match row.kind {
				NodeKind::Row(mut items) if items.len() == 1 => items.remove(0),
				kind => Node { id: row.id, kind },
			};
			let inner = self.scripts(from, base, stop, depth + 1, true, Some(mark));
			closed = !inner.ends_open();
			row = self.sink.node(NodeKind::Row(vec![inner]), Span::new(start, self.pos));
		}
		(row, closed)
	}

	/// A run of superscript or subscript characters, as the row of a script.
	fn unicode_script(&mut self, superscript: bool) -> Node {
		let mut chars = Vec::new();
		while let Token { kind: Kind::Char(c), span } = self.peek()
			&& script_char(c).is_some_and(|(_, side)| side == superscript)
		{
			chars.push((span, c));
			self.pos = span.end;
		}
		self.sink.script_row(&chars, None)
	}

	/// `(_c^b)`, scripts that go before what follows them.
	fn prescript(&mut self, open: Span, depth: usize) -> Last {
		let owner = self.sink.fresh();
		self.take(open, owner, Part::Extra, "left bracket");
		let from = self.sink.mark();
		let base = self.sink.empty_row(self.pos);
		let node = self.scripts(from, base, Stop { close: true, ..Stop::default() }, depth, true, None);
		let token = self.peek();
		if token.kind == Kind::Char(')') {
			self.take(token.span, node.id, Part::Extra, "right bracket");
		}
		self.sink.reassign(from.saturating_sub(1), owner, node.id);
		Last::One(node)
	}

	/// Brackets and what they enclose. `open` is the left bracket's sign, or nothing for `〖` and a bare `├`, which group and are not printed.
	fn group(&mut self, owner: NodeId, open_span: Span, open: Option<&'static str>, depth: usize) -> Last {
		let id = self.sink.fresh();
		let from = self.sink.mark();
		self.take(open_span, id, Part::Open, "left bracket");
		let start = self.pos;
		let items = self.row(id, Stop { close: true, ..Stop::default() }, depth + 1);
		let end = self.pos;
		let token = self.peek();
		// The right bracket: its sign, or nothing, and where it is.
		let (close, close_span) = match token.kind {
			Kind::Char('\u{2524}') => {
				let next = self.text[token.span.end..].chars().next();
				match next.and_then(override_sign) {
					Some(sign) => {
						(Some(sign), Span::new(token.span.start, token.span.end + next.map_or(0, char::len_utf8)))
					}
					None => (None, token.span),
				}
			}
			Kind::Char('\u{3017}') => (None, token.span),
			Kind::Char(c) if is_close(c) => (override_sign(c), token.span),
			_ => (None, Span::empty(self.pos)),
		};
		let closed = !close_span.is_empty();
		if closed {
			self.take(close_span, id, Part::Close, "right bracket");
		}
		// `{■(…)┤`: a table with a brace before it and nothing after it.
		let only_table = matches!(items.as_slice(), [Node { kind: NodeKind::Table { closed: true, .. }, .. }]);
		let close = if closed && close.is_none() && only_table && open.is_some_and(sym::is_open_delimiter) {
			Some("")
		} else {
			close
		};
		match open {
			Some(open) if close == Some("") => {
				let body = self.sink.node(NodeKind::Row(items), Span::new(start, end));
				let kind = NodeKind::Group { open: open.to_string(), body: Box::new(body), close: Some(String::new()) };
				Last::One(self.sink.node_with(id, kind, Span::new(open_span.start, self.pos)))
			}
			Some(open)
				if (closed && close.is_some() && makes_group(open, close)) || (!closed && makes_group(open, None)) =>
			{
				let body = self.sink.node(NodeKind::Row(items), Span::new(start, end));
				let close = close.filter(|_| closed).map(str::to_string);
				let kind = NodeKind::Group { open: open.to_string(), body: Box::new(body), close };
				if open == "(" && self.text[open_span.start..].starts_with('(') {
					let close = closed.then_some(close_span);
					self.parens.insert(id, Parens { from, open: open_span, close });
				}
				Last::One(self.sink.node_with(id, kind, Span::new(open_span.start, self.pos)))
			}
			_ => {
				// Signs in the row, for the brackets that are printed.
				let mut all = Vec::new();
				match open {
					Some(open) => {
						all.push(self.sink.node_with(id, NodeKind::Operator(open.to_string()), open_span));
						self.sink.set_part(from, Part::Atom, "left bracket");
					}
					None => self.sink.set_part(from, Part::Extra, "left bracket"),
				}
				all.extend(items);
				if closed {
					let at = self.sink.mark() - 1;
					match close {
						Some(close) => {
							let node = self.sink.node(NodeKind::Operator(close.to_string()), close_span);
							self.sink.give(at..at + 1, node.id, false);
							self.sink.set_part(at, Part::Atom, "right bracket");
							all.push(node);
						}
						None => self.sink.set_part(at, Part::Extra, "right bracket"),
					}
				} else {
					let written = &self.text[open_span.start..open_span.end];
					let message = format!("this {} is not closed", quote(open.unwrap_or(written)));
					self.sink.diag(DiagnosticCode::UnclosedDelimiter, open_span, message);
				}
				if open.is_none() {
					// No node has the group's id: what it owns goes to the row.
					self.sink.reassign(from, id, owner);
				}
				Last::Many(all, Span::new(open_span.start, self.pos))
			}
		}
	}

	/// A vertical bar, what comes after it, and the right bar if there is one. If something around the bar closes first, the bar was not one of a pair, and it and what follows it are items of the row it is in.
	fn bar(&mut self, sign: &'static str, open: Span, stop: Stop, depth: usize) -> Last {
		let id = self.sink.fresh();
		let opening = self.sink.mark();
		self.take(open, id, Part::Open, "left vertical bar");
		let start = self.pos;
		let double = sign == sym::DOUBLE_BAR;
		let inner = Stop { bar: !double, double_bar: double, ..stop };
		let items = self.row(id, inner, depth + 1);
		let token = self.peek();
		let closes = matches!(token.kind, Kind::Char(c) if override_sign(c) == Some(sign)) && !items.is_empty();
		if !closes {
			self.sink.set_part(opening, Part::Atom, "vertical bar");
			let bar = self.sink.node_with(id, NodeKind::Operator(sign.to_string()), open);
			let mut all = vec![bar];
			all.extend(items);
			return Last::Many(all, Span::new(open.start, self.pos));
		}
		let body = self.sink.node(NodeKind::Row(items), Span::new(start, self.pos));
		self.take(token.span, id, Part::Close, "right vertical bar");
		let kind = NodeKind::Group { open: sign.to_string(), body: Box::new(body), close: Some(sign.to_string()) };
		Last::One(self.sink.node_with(id, kind, Span::new(open.start, self.pos)))
	}

	/// What a prefix such as `√` or `¯` applies to: an operand, without the brackets around it if they are all there is of it.
	fn prefix_argument(&mut self, id: NodeId, parts: [Part; 2], stop: Stop, depth: usize) -> (Node, bool) {
		self.prefix_operand(id, parts, stop, depth, true)
	}

	/// The same, with or without the scripts of its factors. Those after a bracket over or under something are its labels.
	fn prefix_operand(
		&mut self,
		id: NodeId,
		parts: [Part; 2],
		stop: Stop,
		depth: usize,
		scripts: bool,
	) -> (Node, bool) {
		let mut items = Vec::new();
		// `!` after `√x` goes on the root.
		self.factors(id, stop, depth + 1, [scripts, false], &mut items);
		if items.is_empty() {
			return (self.sink.empty_row(self.pos), false);
		}
		self.part(id, parts, items)
	}

	/// `√x`, `∛x`, `∜x`, and `√(n&x)`, whose index is `n`.
	fn root(&mut self, sign: char, span: Span, stop: Stop, depth: usize) -> Node {
		let id = self.sink.fresh();
		let mut index = None;
		match sign {
			'\u{221B}' | '\u{221C}' => {
				let digit = if sign == '\u{221B}' { "3" } else { "4" };
				let number = self.leaf(NodeKind::Number(digit.to_string()), span, "root sign");
				index = Some(self.sink.node(NodeKind::Row(vec![number]), span));
			}
			_ => self.take(span, id, Part::Open, "root sign"),
		}
		let token = self.peek();
		let indexed = sign == '\u{221A}' && token.kind == Kind::Char('(') && self.has_index(token.span.end);
		let (radicand, closed) = if indexed {
			self.take(token.span, id, Part::Before(Slot::Index), "left bracket");
			let start = self.pos;
			let items = self.row(id, Stop { close: true, cell: true, ..Stop::default() }, depth + 1);
			index = Some(self.sink.node(NodeKind::Row(items), Span::new(start, self.pos)));
			let amp = self.peek();
			self.take(amp.span, id, Part::After(Slot::Index), "index mark");
			let start = self.pos;
			let items = self.row(id, Stop { close: true, ..Stop::default() }, depth + 1);
			let radicand = self.sink.node(NodeKind::Row(items), Span::new(start, self.pos));
			let close = self.peek();
			let closed = matches!(close.kind, Kind::Char(c) if is_close(c));
			if closed {
				self.take(close.span, id, Part::Close, "right bracket");
			}
			(radicand, closed)
		} else {
			self.prefix_argument(id, [Part::Before(Slot::Radicand), Part::Close], stop, depth)
		};
		let kind = NodeKind::Radical { index: index.map(Box::new), radicand: Box::new(radicand), closed };
		self.sink.node_with(id, kind, Span::new(span.start, self.pos))
	}

	/// True if the brackets that begin at `from` have `&` in them, not in other brackets, before they close.
	fn has_index(&self, from: usize) -> bool {
		// All of them are found at once: to look for each in turn would read what is in nested ones again and again.
		let find = || {
			let (mut open, mut indexed) = (Vec::new(), HashSet::new());
			for (i, c) in self.text.char_indices() {
				if c == '&' {
					indexed.extend(open.last().copied());
				} else if matches!(c, '(' | '[' | '{' | '\u{3016}' | '\u{251C}') || is_other_open(c) {
					open.push(i + c.len_utf8());
				} else if is_close(c) {
					open.pop();
				}
			}
			indexed
		};
		self.indexed.get_or_init(find).contains(&from)
	}

	/// `⒭n▒x`, the root of index `n` of `x`, which `\root n\of x` gives.
	fn root_of(&mut self, span: Span, stop: Stop, depth: usize) -> Node {
		let id = self.sink.fresh();
		self.take(span, id, Part::Open, "root sign");
		let (index, _) = self.prefix_argument(id, [Part::Before(Slot::Index), Part::After(Slot::Index)], stop, depth);
		let token = self.peek();
		let (radicand, closed) = if token.kind == Kind::Char(NARYAND) {
			self.take(token.span, id, Part::After(Slot::Index), "of mark");
			self.prefix_argument(id, [Part::Before(Slot::Radicand), Part::Close], stop, depth)
		} else {
			(self.sink.empty_row(self.pos), false)
		};
		let kind = NodeKind::Radical { index: Some(Box::new(index)), radicand: Box::new(radicand), closed };
		self.sink.node_with(id, kind, Span::new(span.start, self.pos))
	}

	/// `¯x`, `▁x`, and the brackets over and under an expression, `⏞(a+b)`.
	fn over_under(&mut self, span: Span, sign: &'static str, over: bool, stop: Stop, depth: usize) -> Node {
		let from = self.sink.mark();
		let sign_node = self.operator(sign, span, "mark");
		let (argument, closed) = self.prefix_operand(sign_node.id, [Part::Extra, Part::Extra], stop, depth, false);
		let base = match argument.kind {
			NodeKind::Row(mut items) if items.len() == 1 => items.remove(0),
			kind => Node { id: argument.id, kind },
		};
		let row = self.sink.node(NodeKind::Row(vec![sign_node]), span);
		let (under, over) = if over { (None, Some(row)) } else { (Some(row), None) };
		let open = (!closed).then_some(Slot::Base);
		let id = self.sink.fresh();
		let node =
			modify(&mut self.sink, from, id, base, Modifiers { under, over, open }, Span::new(span.start, self.pos));
		self.sink.item(node, depth)
	}

	/// `⒜x`, the absolute value of `x`, which `\abs` gives.
	fn absolute(&mut self, span: Span, stop: Stop, depth: usize) -> Node {
		let id = self.sink.fresh();
		self.take(span, id, Part::Open, "absolute value sign");
		let (body, closed) = self.prefix_argument(id, [Part::Extra, Part::Close], stop, depth);
		let close = closed.then(|| sym::BAR.to_string());
		let kind = NodeKind::Group { open: sym::BAR.to_string(), body: Box::new(body), close };
		self.sink.node_with(id, kind, Span::new(span.start, self.pos))
	}

	/// A table, whose sign is at `sign` and has a left parenthesis after it, with what the sign prints around it.
	fn table(&mut self, sign: Span, (open, close, columns): (&str, &str, Columns), depth: usize) -> Node {
		// With delimiters it is a table in a group.
		let inner = depth + usize::from(!open.is_empty());
		if inner >= self.sink.max_depth() {
			return self.too_deep(sign);
		}
		let owner = self.sink.fresh();
		let id = if open.is_empty() { owner } else { self.sink.fresh() };
		self.take(sign, owner, Part::Open, "table sign");
		self.take(Span::new(sign.end, sign.end + 1), owner, Part::Extra, "left bracket");
		let start = self.pos;
		let mut rows = vec![Vec::new()];
		let mut cell = self.sink.fresh();
		let closed = loop {
			let from = self.pos;
			let stop = Stop { close: true, cell: true, line: true, ..Stop::default() };
			let items = self.row(cell, stop, inner + 1);
			let node = self.sink.node_with(cell, NodeKind::Row(items), Span::new(from, self.pos));
			if let Some(cells) = rows.last_mut() {
				cells.push(node);
			}
			let Token { kind, span } = self.peek();
			let label = match kind {
				Kind::Char('&') => "column separator",
				Kind::Char('@') => {
					rows.push(Vec::new());
					"row separator"
				}
				Kind::Char(_) => break true,
				_ => break false,
			};
			cell = self.sink.fresh();
			self.take(span, cell, Part::Open, label);
		};
		let end = self.pos;
		if closed {
			let span = self.peek().span;
			self.take(span, owner, Part::Close, "right bracket");
		}
		let width = rows.iter().map(Vec::len).max().unwrap_or(0);
		let columns = match columns {
			Columns::ByTurns if width > 1 => {
				[Align::Right, Align::Left].into_iter().cycle().take(width).map(Column::new).collect()
			}
			Columns::Left => vec![Column::new(Align::Left); width],
			_ => Vec::new(),
		};
		let columns = fit_columns(&rows, columns);
		let whole = Span::new(sign.start, self.pos);
		let table = NodeKind::Table { rows, columns, closed };
		if open.is_empty() {
			return self.sink.node_with(id, table, whole);
		}
		let table = self.sink.node_with(id, table, Span::new(start, end));
		let body = Box::new(self.sink.node(NodeKind::Row(vec![table]), Span::new(start, end)));
		let close = closed.then(|| close.to_string());
		self.sink.node_with(owner, NodeKind::Group { open: open.to_string(), body, close }, whole)
	}

	/// A structure that the tree has nothing for, kept as it is written: the sign, and what follows it in brackets.
	fn unsupported(&mut self, span: Span, name: &str) -> Node {
		let mut end = span.end;
		let mut closed = true;
		if self.text[end..].starts_with('(') {
			let mut depth = 0usize;
			let mut found = None;
			for (at, c) in self.text[end..].char_indices() {
				match c {
					'(' => depth += 1,
					')' => {
						depth -= 1;
						if depth == 0 {
							found = Some(at + 1);
							break;
						}
					}
					_ => {}
				}
			}
			closed = found.is_some();
			end = found.map_or(self.text.len(), |at| end + at);
		}
		let message = format!("{name} is not supported in UnicodeMath yet; it was kept as it is written");
		let node = self.unknown(Span::new(span.start, end), DiagnosticCode::UnsupportedConstruct, message);
		if !closed {
			self.sink.diag(
				DiagnosticCode::UnclosedDelimiter,
				Span::new(span.end, span.end + 1),
				"this \"(\" is not closed",
			);
		}
		node
	}

	/// A sum, an integral, or another n-ary operator, with its limits. What it applies to follows `▒` or a space, and is what comes next in the row.
	fn nary(&mut self, owner: NodeId, c: char, span: Span, stop: Stop, depth: usize, out: &mut Vec<Node>) {
		let from = self.sink.mark();
		let sign = canonical_operator(&c.to_string()).to_string();
		let node = self.operator(&sign, span, "operator");
		let node = match self.postfix(owner, from, Last::One(node), stop, depth, true) {
			Last::One(node) => node,
			Last::Many(items, _) => {
				out.extend(items);
				return;
			}
		};
		out.push(node);
		let token = self.peek();
		if token.kind == Kind::Char(NARYAND) {
			self.take(token.span, owner, Part::Extra, "naryand mark");
		}
	}

	/// What is not part of an operand: a sign, mostly.
	fn sign(&mut self, owner: NodeId, token: Token) -> Option<Node> {
		let Token { kind, span } = token;
		let node = match kind {
			Kind::Sign(sign) => self.operator(sign, span, "operator"),
			Kind::Literal(c) => self.operator(canonical_operator(&c.to_string()), span, "escaped sign"),
			Kind::UnknownKeyword => {
				let name = &self.text[span.start + 1..span.end];
				let begun = (span.end == self.text.len()).then(|| keyword_begun_by(name)).flatten();
				match begun {
					Some(keyword) if !name.is_empty() => {
						let message = format!("this has not been finished yet, as \\{keyword} or another keyword");
						self.unknown(span, DiagnosticCode::PartialToken, message)
					}
					_ if name.is_empty() => {
						self.unknown(span, DiagnosticCode::PartialToken, "a backslash with nothing after it")
					}
					_ => {
						let message = format!("\\{name} is not a UnicodeMath keyword");
						self.unknown(span, DiagnosticCode::UnsupportedConstruct, message)
					}
				}
			}
			Kind::Char(c @ (NARYAND | FUNCTION_APPLY | '\u{2045}' | '\u{2046}')) => {
				let label = if c == NARYAND { "naryand mark" } else { "math zone mark" };
				self.take(span, owner, Part::Extra, label);
				return None;
			}
			Kind::Char(':') if self.text[..span.start].ends_with(' ') => self.operator(sym::RATIO, span, "operator"),
			Kind::Char(c @ ('&' | '@' | '\u{24AE}')) => {
				let message = match c {
					'&' => "an alignment mark is supported only in a table or a root's index",
					'@' => "a new row is supported only in a table",
					_ => "a system of several rows is not supported",
				};
				self.unknown(span, DiagnosticCode::UnsupportedConstruct, message)
			}
			Kind::Char(c) if prime_count(c) > 0 => self.operator(sym::PRIME, span, "prime"),
			Kind::Char(DEGREE) => {
				// A degree sign on nothing, as in `°C`.
				let ring = self.operator(sym::RING, span, "degree sign");
				let row = self.sink.node(NodeKind::Row(vec![ring]), span);
				let base = self.sink.empty_row(span.start);
				let kind = NodeKind::Scripts { base: Box::new(base), sub: None, sup: Some(Box::new(row)), open: None };
				self.sink.node(kind, span)
			}
			Kind::Char('|') => self.operator(sym::BAR, span, "vertical bar"),
			Kind::Char('\u{2016}') => self.operator(sym::DOUBLE_BAR, span, "double vertical bar"),
			Kind::Char('\u{2502}' | '\u{2223}') => self.operator(sym::SUCH_THAT, span, "vertical bar"),
			Kind::Char(c) => {
				let written = c.to_string();
				let op = canonical_operator(&written);
				if operator_class(op) != OperatorClass::Other
					|| crate::modified::is_mark(mark(op))
					|| sym::is_arrow(op)
					|| c.is_ascii_punctuation()
				{
					self.operator(op, span, "operator")
				} else if op == "\u{2062}" || op == "\u{2063}" || op == "\u{2064}" {
					self.operator(op, span, "invisible operator")
				} else {
					let message = format!("the character {c} is not supported", c = quote(c));
					self.unknown(span, DiagnosticCode::UnsupportedConstruct, message)
				}
			}
			Kind::Space | Kind::Glue | Kind::End | Kind::Letter(_) | Kind::Number | Kind::Text(..) => {
				// These are read elsewhere, but a token is consumed all the same.
				let end = span.end.max(span.start + self.text[span.start..].chars().next().map_or(0, char::len_utf8));
				self.unknown(Span::new(span.start, end), DiagnosticCode::UnexpectedToken, "this could not be read")
			}
		};
		Some(node)
	}

	fn number(&mut self, span: Span) -> Node {
		let written = &self.text[span.start..span.end];
		let node = self.sink.node(NodeKind::Number(written.to_string()), span);
		// The digits in a face, as in `𝟎`, take four bytes each.
		for (k, (i, c)) in written.char_indices().enumerate() {
			let label = if c == '.' { "decimal point" } else { "digit" };
			let at = span.start + i;
			self.sink.seg(Span::new(at, at + c.len_utf8()), node.id, Part::Char(k as u32), label);
		}
		self.pos = span.end;
		let rest = &self.text[span.end..];
		if written.ends_with(|c: char| c.is_ascii_digit())
			&& rest.starts_with('.')
			&& !sym::point_is_decimal(&rest[1..])
		{
			let diagnostic = Diagnostic::new(
				DiagnosticCode::AmbiguousSymbol,
				Span::new(span.end, span.end + 1),
				sym::FULL_STOP_AFTER_NUMERAL,
			)
			.with_alternatives(&["a decimal point, which can be written with 〖〗 after it to say so"])
			.with_node(node.id);
			self.sink.diag_full(diagnostic);
		}
		node
	}

	/// Text in quotation marks. Nothing at all if there is nothing in it but spaces.
	fn quoted(&mut self, owner: NodeId, span: Span, inside: Span, closed: bool) -> Last {
		let written = &self.text[inside.start..inside.end];
		let unescaped = unescape(written);
		let text = words::tidy(&unescaped);
		let id = if text.is_empty() { owner } else { self.sink.fresh() };
		self.sink.seg(Span::new(span.start, inside.start), id, Part::Extra, "quotation mark");
		if !closed {
			let open = Span::new(span.start, inside.start);
			self.sink.diag(DiagnosticCode::UnclosedDelimiter, open, "this text is not closed");
		}
		// Characters of the text, with white space as one, as `text_segs` has them, and the backslash of `\"` or `\\` as nothing.
		let lead = written.len() - written.trim_start().len();
		let trail = written.trim_end().len();
		let modulo = text == sym::MODULO && trail - lead == text.len();
		if modulo {
			let word = Span::new(inside.start + lead, inside.start + trail);
			self.sink.seg(word, id, Part::Atom, "function name");
		}
		let mut at = 0u32;
		let mut in_space = false;
		let mut escaped = false;
		let mut chars = written.char_indices().peekable();
		while let Some((offset, c)) = chars.next() {
			let here = Span::new(inside.start + offset, inside.start + offset + c.len_utf8());
			if text.is_empty() || offset < lead || offset >= trail {
				self.sink.seg(here, id, Part::Extra, "space");
				continue;
			}
			if modulo {
				continue;
			}
			let escapes = !escaped && c == '\\' && chars.peek().is_some_and(|&(_, next)| matches!(next, '"' | '\\'));
			escaped = escapes;
			if escapes {
				self.sink.seg(here, id, Part::Extra, "backslash");
				continue;
			}
			if c.is_whitespace() {
				self.sink.seg(here, id, Part::Extra, "space");
				at += u32::from(!in_space);
			} else {
				self.sink.seg(here, id, Part::Char(at), "text");
				at += 1;
			}
			in_space = c.is_whitespace();
		}
		self.sink.seg(Span::new(inside.end, span.end), id, Part::Extra, "quotation mark");
		self.pos = span.end;
		if text.is_empty() {
			return Last::Many(Vec::new(), span);
		}
		let kind = if modulo { NodeKind::Identifier } else { NodeKind::Text };
		Last::One(self.sink.node_with(id, kind(text), span))
	}
}

/// The text of a quotation as it is written, without the backslashes that make the next `"` or `\\` part of it.
fn unescape(written: &str) -> String {
	let mut out = String::with_capacity(written.len());
	let mut chars = written.chars().peekable();
	while let Some(c) = chars.next() {
		if c == '\\' && chars.peek().is_some_and(|&next| matches!(next, '"' | '\\')) {
			out.extend(chars.next());
		} else {
			out.push(c);
		}
	}
	out
}

#[cfg(test)]
mod tests {
	use super::*;

	fn tree(input: &str) -> String {
		let parsed = parse(input, &Options::default());
		format!("{:?}", parsed.tree)
	}

	#[test]
	fn a_space_ends_an_operand() {
		assert_ne!(tree("x^2y"), tree("x^2 y"));
	}
}
