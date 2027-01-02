//! LaTeX to tree.
//!
//! A recursive-descent parser over the characters of the input. There is no separate token list; [`Parser::peek`] reads the token at the current position when it is asked.
//!
//! Braces are TeX's own grouping and bound everything: a parenthesis opened inside `{...}` cannot be closed outside it. Parentheses and brackets are only characters to TeX, but they are notation, so they are paired into [`NodeKind::Group`] nodes here, and one that is never closed stays open in the tree.
//!
//! Nothing stops the parser. A missing argument leaves an empty or absent slot, an unknown command becomes an unknown node, and a `}` or `)` with nothing to close is kept and reported.

use std::collections::HashSet;

use super::{Columns, CommandKind, Side, command, is_command_prefix};
use crate::{
	Notation, Options, Parsed,
	bars::{bar_sign, could_pair_otherwise, ends_operand, may_open, settle, settle_colons},
	characters::{script_char, script_run},
	diag::{Diagnostic, DiagnosticCode, quote},
	faces::{self, Face},
	map::Part,
	modified::{Modifiers, large_operator, modify},
	quotes::settle_quotes,
	sink::Sink,
	symbols::{self as sym, OperatorClass, canonical_operator, operator_class},
	text::{Outer, Span},
	tree::{Align, Column, Node, NodeId, NodeKind, Slot, fit_columns},
	words,
};

pub(super) fn parse(input: &str, options: &Options) -> Parsed {
	let mut sink = Sink::new(input, Notation::Latex, &options.limits);
	let root_id = sink.fresh();
	let outer = Outer::of(input, |c| c == '$' || c.is_whitespace());
	let mut parser = Parser {
		text: input,
		outer,
		pos: 0,
		sink,
		sized: None,
		single: None,
		after_operand: None,
		colons: HashSet::new(),
		takes_limits: None,
		tables: Vec::new(),
	};
	let display = parser.display();
	if let Some((begin, end)) = display {
		parser.skip_space(root_id);
		parser.sink.seg(begin, root_id, Part::Extra, "environment");
		parser.pos = begin.end;
		// What is inside is the whole of the expression, so it is read as if the input ended there.
		parser.text = &input[..end.map_or(input.len(), |end| end.start)];
		parser.outer = Outer::of(parser.text, |_| false);
	}
	let items = parser.row(root_id, Stop::NOTHING, 0);
	match display {
		Some((_, Some(end))) => {
			parser.sink.seg(end, root_id, Part::Extra, "environment");
			parser.sink.seg(Span::new(end.end, input.len()), root_id, Part::Extra, "space");
		}
		Some((begin, None)) => parser.not_ended(begin, root_id),
		None => {}
	}
	let mut root = parser.sink.node_with(root_id, NodeKind::Row(items), Span::new(0, input.len()));
	let mut doubtful = Vec::new();
	settle(&mut root, false, &mut doubtful, &|id| parser.sink.span(id));
	settle_colons(&mut root, false, &parser.colons, &mut doubtful, &|id| parser.sink.span(id));
	doubtful.into_iter().for_each(|diagnostic| parser.sink.diag_full(diagnostic));
	settle_quotes(&mut root, &mut parser.sink);
	parser.sink.finish(root)
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Tok<'a> {
	End,
	Space,
	/// A control word or control symbol, without its backslash. Empty for a backslash at the very end of the input.
	Command(&'a str),
	Char(char),
}

/// The environments that only set off a formula, as `$` and `$$` do.
const DISPLAYS: &[&str] = &["equation", "equation*", "displaymath", "math"];

/// The degree sign, as a character or as the `gensymb` command.
fn is_degree(tok: Tok) -> bool {
	matches!(tok, Tok::Char('\u{B0}') | Tok::Command("degree"))
}

/// True for what comes after the thing it is a script on: a mark of a script, a prime, a degree sign, or a script character, such as `²`.
fn begins_script(tok: Tok) -> bool {
	matches!(tok, Tok::Char('^' | '_' | '\'' | '\u{2032}')) || is_degree(tok) || is_script(tok)
}

/// True for a script character.
fn is_script(tok: Tok) -> bool {
	matches!(tok, Tok::Char(c) if script_char(c).is_some())
}

/// True for `^` and for a superscript character, and false for `_` and for a subscript one.
fn script_side(tok: Tok) -> Option<bool> {
	match tok {
		Tok::Char('^') => Some(true),
		Tok::Char('_') => Some(false),
		Tok::Char(c) => script_char(c).map(|(_, superscript)| superscript),
		_ => None,
	}
}

/// What ends the row being parsed, besides the end of the input.
#[derive(Clone, Copy)]
struct Stop {
	/// A `}`: the row is somewhere inside a brace group.
	brace: bool,
	/// A right delimiter: the row is the body of a group.
	close: bool,
	/// A `]`: the row is the optional argument of `\sqrt`.
	bracket: bool,
	/// A right vertical bar of this kind: the row is directly between bars.
	bar: Option<&'static str>,
	/// A `\right`: the row is somewhere inside a group that `\left` began.
	right: bool,
	/// `&` and `\\`: the row is a cell of a table, or is in brackets there.
	cell: bool,
}

impl Stop {
	const NOTHING: Stop = Stop { brace: false, close: false, bracket: false, bar: None, right: false, cell: false };
	const BRACE: Stop = Stop { brace: true, ..Stop::NOTHING };
}

/// What [`Parser::atom`] found.
enum Piece {
	One(Node),
	/// The contents of a brace group, which has no node of its own.
	Many(Vec<Node>, Span),
	Nothing,
}

fn open_delimiter(tok: Tok) -> Option<&'static str> {
	match tok {
		Tok::Char('(') => Some("("),
		Tok::Char('[') => Some("["),
		Tok::Command(name) => match command(name) {
			Some(CommandKind::Open(c)) => Some(c),
			_ => None,
		},
		_ => None,
	}
}

fn close_delimiter(tok: Tok) -> Option<&'static str> {
	match tok {
		Tok::Char(')') => Some(")"),
		Tok::Char(']') => Some("]"),
		Tok::Command(name) => match command(name) {
			Some(CommandKind::Close(c)) => Some(c),
			_ => None,
		},
		_ => None,
	}
}

/// True if `text` begins with a command for a space that is not a word, so that a letter may follow it.
fn space_symbol(text: &str) -> bool {
	!text.strip_prefix('\\').is_some_and(|name| name.starts_with(|c: char| c.is_ascii_alphabetic()))
}

/// The function name `node` is, whatever is over or under it.
fn core_name(node: &Node) -> Option<&str> {
	match &node.kind {
		NodeKind::Identifier(name) if sym::is_function_name(name) => Some(name),
		NodeKind::Modified { base, .. } => core_name(base),
		_ => None,
	}
}

struct Parser<'a> {
	text: &'a str,
	outer: Outer,
	pos: usize,
	sink: Sink<'a>,
	/// The delimiter at this position comes after `\left` or `\right`.
	sized: Option<(usize, Side)>,
	/// The vertical bar at this position is not one of a pair.
	single: Option<usize>,
	/// The vertical bar at this position comes after an operand.
	after_operand: Option<usize>,
	/// The colons written `\colon`, which are not ratio signs.
	colons: HashSet<NodeId>,
	/// The node just read, if it is one that TeX puts scripts over and under in a displayed formula.
	takes_limits: Option<NodeId>,
	/// The names of the environments that are being read as tables, outermost first.
	tables: Vec<&'a str>,
}

/// What the argument of `array` says of its columns.
enum ColumnArgument {
	/// The columns, whether there is a line at the left or the right of them all, and where the argument ends.
	Read(Vec<Column>, bool, usize),
	/// It has not ended yet.
	Partial,
	/// It has something this crate does not read, or is not there.
	Unsupported,
}

/// The columns that `text`, the argument of `array` without its braces, has, and whether there is a line before the first. `None` if it has something this crate does not read.
fn read_columns(text: &str) -> Option<(Vec<Column>, bool)> {
	/// The most columns that are taken from one argument.
	const MOST: usize = 1000;
	/// What is in the braces that `text` begins with, and what comes after them.
	fn braces(text: &str) -> Option<(&str, &str)> {
		let inside = text.trim_start().strip_prefix('{')?;
		let mut open = 1;
		let end = inside.find(|c| {
			open += i32::from(c == '{') - i32::from(c == '}');
			open == 0
		})?;
		Some((&inside[..end], &inside[end + 1..]))
	}
	let mut columns: Vec<Column> = Vec::new();
	let mut before = false;
	let mut rest = text.trim_start();
	while let Some(c) = rest.chars().next() {
		rest = &rest[c.len_utf8()..];
		match c {
			'l' => columns.push(Column::new(Align::Left)),
			'c' => columns.push(Column::new(Align::Center)),
			'r' => columns.push(Column::new(Align::Right)),
			'|' => match columns.last_mut() {
				Some(last) => last.rule = true,
				None => before = true,
			},
			// What goes between two columns, which is passed over if it is only space.
			'@' | '!' => {
				let (between, after) = braces(rest)?;
				let space = |word: &str| {
					word.is_empty() || matches!(command(word), Some(CommandKind::Spacing)) || word == "extracolsep"
				};
				between.split('\\').map(str::trim).all(space).then_some(())?;
				rest = after;
			}
			// `*{3}{c}` is three of them.
			'*' => {
				let (times, after) = braces(rest)?;
				let (repeated, after) = braces(after)?;
				let times: usize = times.trim().parse().ok()?;
				(!repeated.contains('*')).then_some(())?;
				let (repeated, rule) = read_columns(repeated)?;
				let count = repeated.len().checked_mul(times)?;
				(count <= MOST).then_some(())?;
				for _ in 0..times {
					if rule {
						match columns.last_mut() {
							Some(last) => last.rule = true,
							None => before = true,
						}
					}
					columns.extend(&repeated);
				}
				rest = after;
			}
			_ => return None,
		}
		rest = rest.trim_start();
	}
	(columns.len() <= MOST).then_some((columns, before))
}

/// True for `\\` and for TeX's own `\cr`, which end a row of a table.
fn ends_row(tok: Tok) -> bool {
	matches!(tok, Tok::Command("\\" | "cr"))
}

impl<'a> Parser<'a> {
	/// The token at the current position and where it ends.
	fn peek(&self) -> (Tok<'a>, usize) {
		let rest = &self.text[self.pos..];
		let Some(c) = rest.chars().next() else { return (Tok::End, self.pos) };
		if c.is_whitespace() {
			return (Tok::Space, self.pos + rest.len() - rest.trim_start().len());
		}
		if c != '\\' {
			return (Tok::Char(c), self.pos + c.len_utf8());
		}
		let after = &rest[1..];
		match after.chars().next() {
			None => (Tok::Command(""), self.pos + 1),
			Some(a) if a.is_ascii_alphabetic() => {
				let len = after.bytes().take_while(u8::is_ascii_alphabetic).count();
				(Tok::Command(&after[..len]), self.pos + 1 + len)
			}
			Some(a) => (Tok::Command(&after[..a.len_utf8()]), self.pos + 1 + a.len_utf8()),
		}
	}

	/// If `tok`, the token at the current position, is a single or a double vertical bar, which of them it is and which way it is known to face.
	fn bar_side(&self, tok: Tok) -> Option<(&'static str, Side)> {
		let (sign, side) = match tok {
			Tok::Char('|') => (sym::BAR, Side::Either),
			Tok::Char('‖') => (sym::DOUBLE_BAR, Side::Either),
			Tok::Command(name) => match command(name) {
				Some(CommandKind::Bar(sign, side)) => (sign, side),
				_ => return None,
			},
			_ => return None,
		};
		match self.sized {
			Some((at, sized)) if at == self.pos => Some((sign, sized)),
			_ => Some((sign, side)),
		}
	}

	fn skip_space(&mut self, owner: NodeId) {
		while let (Tok::Space, end) = self.peek() {
			self.sink.seg(Span::new(self.pos, end), owner, Part::Extra, "space");
			self.pos = end;
		}
	}

	fn leaf(&mut self, kind: NodeKind, span: Span, label: &'static str) -> Node {
		self.pos = span.end;
		let node = self.sink.node(kind, span);
		self.sink.seg(span, node.id, Part::Atom, label);
		node
	}

	fn unknown(&mut self, span: Span, code: DiagnosticCode, message: String) -> Node {
		let text = self.text[span.start..span.end].to_string();
		let node = self.leaf(NodeKind::Unknown { notation: Notation::Latex, text }, span, "unrecognized");
		self.sink.diag_full(Diagnostic::new(code, span, message).with_node(node.id));
		node
	}

	/// Parses items until something in `stop` (which is left unread) or the end of the input. `depth` counts the constructs the row is inside.
	fn row(&mut self, owner: NodeId, stop: Stop, depth: usize) -> Vec<Node> {
		let mut items = Vec::new();
		loop {
			self.skip_space(owner);
			let (tok, end) = self.peek();
			let span = Span::new(self.pos, end);
			if tok == Tok::End || (stop.right && tok == Tok::Command("right")) || self.ends_cell(tok, end, stop) {
				break;
			}
			if tok == Tok::Char('}') {
				if stop.brace {
					break;
				}
				let node =
					self.unknown(span, DiagnosticCode::UnmatchedClose, "this right brace closes nothing".to_string());
				items.push(node);
				continue;
			}
			if let Some(close) = close_delimiter(tok) {
				if stop.close || (stop.bracket && tok == Tok::Char(']')) {
					break;
				}
				let node = self.leaf(NodeKind::Operator(close.to_string()), span, "right delimiter");
				let message = format!("this {close} closes nothing", close = quote(close));
				self.sink.diag_full(Diagnostic::new(DiagnosticCode::UnmatchedClose, span, message).with_node(node.id));
				items.push(node);
				continue;
			}
			if let Some((sign, side)) = self.bar_side(tok) {
				let after_operand = ends_operand(&items);
				let right = side == Side::Right || (side == Side::Either && after_operand);
				if stop.bar == Some(sign) && right {
					break;
				}
				// What is between two bars does not begin with a script, so in `f(x)|_a^b` the bar carries the scripts.
				let scripted = self.text[end..].trim_start().starts_with(|c| script_side(Tok::Char(c)).is_some());
				if side == Side::Right || (side == Side::Either && after_operand && scripted) {
					self.single = Some(self.pos);
					self.item(owner, stop, depth, &mut items);
					continue;
				}
				if side == Side::Either && could_pair_otherwise(&items) {
					self.sink.diag_full(
						Diagnostic::new(DiagnosticCode::AmbiguousSymbol, span, "read as a left vertical bar")
							.with_alternatives(&["a right vertical bar, with the bars before it paired differently"]),
					);
				}
				let before = items.len();
				self.after_operand = after_operand.then_some(self.pos);
				self.item(owner, stop, depth, &mut items);
				if self.peek().0 == Tok::End
					&& let Some(bar) = items.get(before).filter(|item| bar_sign(item).is_some())
				{
					self.sink.diag_full(may_open(bar.id, span));
				}
				continue;
			}
			let before = self.pos;
			self.item(owner, stop, depth, &mut items);
			if self.pos == before {
				// Every path through `item` consumes something. This keeps a mistake there from becoming an endless loop.
				debug_assert!(false, "the LaTeX parser stalled at {before}");
				let node = self.unknown(span, DiagnosticCode::UnexpectedToken, "this could not be read".to_string());
				items.push(node);
			}
		}
		items
	}

	/// One atom with the scripts attached to it.
	fn item(&mut self, owner: NodeId, stop: Stop, depth: usize, out: &mut Vec<Node>) {
		self.takes_limits = None;
		let from = self.sink.mark();
		let piece = self.atom(owner, stop, depth, false);
		self.skip_space(owner);
		let mut limits = matches!(&piece, Piece::One(node) if self.takes_limits == Some(node.id));
		while let Piece::One(node) = &piece
			&& large_operator(node).or(core_name(node)).is_some()
			&& let (Tok::Command(name), end) = self.peek()
			&& let Some(CommandKind::Limits(over_and_under)) = command(name)
		{
			self.sink.seg(Span::new(self.pos, end), node.id, Part::Extra, "limits command");
			self.pos = end;
			self.skip_space(owner);
			limits = over_and_under;
		}
		let (tok, end) = self.peek();
		// A degree sign after a sign of operation is on nothing: `1+°C`.
		let piece = match piece {
			Piece::One(node) if is_degree(tok) && !sym::bears_degree(&node) => {
				out.push(node);
				Piece::Nothing
			}
			piece => piece,
		};
		if !begins_script(tok) {
			match piece {
				Piece::One(node) => out.push(node),
				Piece::Many(items, _) => out.extend(items),
				Piece::Nothing => {}
			}
			return;
		}
		if depth >= self.sink.max_depth() {
			match piece {
				Piece::One(node) => out.push(node),
				Piece::Many(items, _) => out.extend(items),
				Piece::Nothing => {}
			}
			let span = Span::new(self.pos, end);
			out.push(self.unknown(
				span,
				DiagnosticCode::NestingTooDeep,
				"this is nested too deeply to be read".to_string(),
			));
			return;
		}

		let mut base = match piece {
			Piece::One(node) => node,
			Piece::Many(mut items, span) => match items.len() {
				1 => items.remove(0),
				_ => self.sink.node(NodeKind::Row(items), span),
			},
			Piece::Nothing => self.sink.empty_row(self.pos),
		};
		if !self.sink.can_wrap(&base, depth) {
			let span = Span::new(self.pos, end);
			self.sink.diag(
				DiagnosticCode::NestingTooDeep,
				span,
				"scripts are stacked too deeply; this one was read as having no base",
			);
			out.push(base);
			base = self.sink.empty_row(self.pos);
		}
		if limits && script_side(tok).is_some() {
			base = self.limits(from, base, stop, depth);
			let (tok, end) = self.peek();
			if !begins_script(tok) {
				out.push(base);
				return;
			}
			if let Some(superscript) = script_side(tok) {
				let which = if superscript { "over" } else { "under" };
				let mark = Span::new(self.pos, end);
				self.sink.diag(
					DiagnosticCode::DoubleScript,
					mark,
					format!("the base already has something {which} it"),
				);
			}
			if !self.sink.can_wrap(&base, depth) {
				out.push(base);
				base = self.sink.empty_row(self.pos);
			}
		}
		let mut scripted = self.sink.scripted(base);
		// TeX reads `'` as `^\prime`, and a `^` straight after primes adds to the same superscript: `x'^2` is `x^{\prime 2}`.
		let mut primes_only = false;
		loop {
			self.skip_space(owner);
			let (tok, end) = self.peek();
			if matches!(tok, Tok::Char('\'' | '\u{2032}')) {
				let mark = Span::new(self.pos, end);
				if scripted.sup.is_some() && !primes_only {
					self.sink.diag(DiagnosticCode::DoubleScript, mark, "the base already has a superscript");
					out.push(self.sink.restart_scripts(&mut scripted, self.pos));
				}
				let prime = self.leaf(NodeKind::Operator(sym::PRIME.to_string()), mark, "prime");
				scripted.sup = Some(self.sink.join_row(scripted.sup.take(), vec![prime], mark.start, mark.end));
				primes_only = true;
				continue;
			}
			if is_degree(tok) {
				// A superscript ring, as TeX writes a degree.
				let mark = Span::new(self.pos, end);
				if scripted.sup.is_some() {
					self.sink.diag(DiagnosticCode::DoubleScript, mark, "the base already has a superscript");
					out.push(self.sink.restart_scripts(&mut scripted, self.pos));
				}
				let ring = self.leaf(NodeKind::Operator(sym::RING.to_string()), mark, "degree sign");
				scripted.sup = Some(self.sink.node(NodeKind::Row(vec![ring]), mark));
				primes_only = false;
				continue;
			}
			let slot = match script_side(tok) {
				Some(true) => Slot::Superscript,
				Some(false) => Slot::Subscript,
				None => break,
			};
			let mark = Span::new(self.pos, end);
			if slot == Slot::Superscript && primes_only {
				let (script, closed) = self.script(scripted.id, slot, stop, depth);
				scripted.open = (!closed).then_some(slot);
				if let Some(row @ Node { kind: NodeKind::Row(_), .. }) = scripted.sup.take() {
					let more = match script.kind {
						NodeKind::Row(more) => more,
						_ => vec![script],
					};
					scripted.sup = Some(self.sink.extend_row(row, more, self.pos));
				}
				primes_only = false;
				continue;
			}
			let taken = if slot == Slot::Superscript { scripted.sup.is_some() } else { scripted.sub.is_some() };
			if taken {
				// TeX reports "Double superscript" (or subscript) and then carries on as if `{}` stood before the second one.
				let which = if slot == Slot::Superscript { "superscript" } else { "subscript" };
				self.sink.diag(DiagnosticCode::DoubleScript, mark, format!("the base already has a {which}"));
				out.push(self.sink.restart_scripts(&mut scripted, self.pos));
				primes_only = false;
			}
			let (script, closed) = self.script(scripted.id, slot, stop, depth);
			scripted.open = (!closed).then_some(slot);
			if slot == Slot::Superscript {
				scripted.sup = Some(script);
			} else {
				scripted.sub = Some(script);
			}
		}
		out.push(self.sink.finish_scripts(scripted, self.pos));
	}

	/// The script that begins here, with its mark, or that the characters here are, and whether it is closed.
	fn script(&mut self, id: NodeId, slot: Slot, stop: Stop, depth: usize) -> (Node, bool) {
		let (tok, end) = self.peek();
		if !is_script(tok) {
			let above = matches!(slot, Slot::Superscript | Slot::Over);
			let label = if above { "superscript mark" } else { "subscript mark" };
			self.sink.seg(Span::new(self.pos, end), id, Part::Before(slot), label);
			self.pos = end;
			return self.script_argument(id, slot, stop, depth);
		}
		let start = self.pos;
		let rest = &self.text[start..];
		let chars: Vec<_> = rest
			.char_indices()
			.take(script_run(rest.chars()))
			.map(|(i, c)| (Span::new(start + i, start + i + c.len_utf8()), c))
			.collect();
		self.pos = chars.last().map_or(end, |(span, _)| span.end);
		(self.sink.script_row(&chars, None), true)
	}

	/// What follows `^` and `_` after an operator that has them over and under it.
	fn limits(&mut self, from: usize, base: Node, stop: Stop, depth: usize) -> Node {
		let id = self.sink.fresh();
		let start = self.sink.span(base.id).start;
		let mut modifiers = Modifiers::default();
		let mut end = self.pos;
		loop {
			self.skip_space(id);
			let (slot, taken) = match script_side(self.peek().0) {
				Some(true) => (Slot::Over, modifiers.over.is_some()),
				Some(false) => (Slot::Under, modifiers.under.is_some()),
				None => break,
			};
			if taken {
				break;
			}
			let (script, closed) = self.script(id, slot, stop, depth);
			modifiers.open = (!closed).then_some(slot);
			*(if slot == Slot::Over { &mut modifiers.over } else { &mut modifiers.under }) = Some(script);
			end = self.pos;
		}
		let node = modify(&mut self.sink, from, id, base, modifiers, Span::new(start, end));
		self.sink.item(node, depth)
	}

	/// What follows `^` or `_`: a brace group or a single token. The flag is false for a brace group that is not closed.
	fn script_argument(&mut self, id: NodeId, slot: Slot, stop: Stop, depth: usize) -> (Node, bool) {
		self.skip_space(id);
		let (tok, end) = self.peek();
		match tok {
			Tok::Char('{') => {
				self.sink.seg(Span::new(self.pos, end), id, Part::Extra, "left brace");
				self.pos = end;
				let start = self.pos;
				let items = self.row(id, Stop::BRACE, depth + 1);
				let row = self.sink.node(NodeKind::Row(items), Span::new(start, self.pos));
				let closed = match self.peek() {
					(Tok::Char('}'), end) => {
						self.sink.seg(Span::new(self.pos, end), id, Part::After(slot), "right brace");
						self.pos = end;
						true
					}
					_ => false,
				};
				(row, closed)
			}
			Tok::End | Tok::Char('}' | '^' | '_') => (self.sink.empty_row(self.pos), true),
			_ if close_delimiter(tok).is_some() => (self.sink.empty_row(self.pos), true),
			_ => {
				let start = self.pos;
				let items = match self.atom(id, stop, depth + 1, true) {
					Piece::One(node) => vec![node],
					Piece::Many(items, _) => items,
					Piece::Nothing => Vec::new(),
				};
				(self.sink.node(NodeKind::Row(items), Span::new(start, self.pos)), true)
			}
		}
	}

	/// One atom: a leaf, a group, or a command with its arguments. With `single`, exactly one token is taken, as TeX does for an argument without braces: one digit, not a whole numeral, and a delimiter on its own.
	fn atom(&mut self, owner: NodeId, stop: Stop, depth: usize, single: bool) -> Piece {
		let start = self.pos;
		loop {
			let (tok, end) = self.peek();
			let span = Span::new(self.pos, end);
			if self.ends_cell(tok, end, stop) {
				return Piece::Nothing;
			}
			if let Some((sign, side)) = self.bar_side(tok) {
				if single || self.single == Some(self.pos) {
					return Piece::One(self.single_bar(sign, span));
				}
				if self.pos != start || side == Side::Right {
					// Which way it faces depends on the items before it, which `row` has.
					return Piece::Nothing;
				}
				if depth >= self.sink.max_depth() {
					let node = self.single_bar(sign, span);
					self.sink.diag(
						DiagnosticCode::NestingTooDeep,
						span,
						"groups are nested too deeply; this delimiter was left unpaired",
					);
					return Piece::One(node);
				}
				return self.bar_group(sign, side, span, stop, depth);
			}
			if let Some(open) = open_delimiter(tok) {
				if single || depth >= self.sink.max_depth() {
					let node = self.leaf(NodeKind::Operator(open.to_string()), span, "left delimiter");
					if !single {
						self.sink.diag(
							DiagnosticCode::NestingTooDeep,
							span,
							"groups are nested too deeply; this delimiter was left unpaired",
						);
					}
					return Piece::One(node);
				}
				return Piece::One(self.group(open, span, stop, depth));
			}
			if close_delimiter(tok).is_some() {
				return Piece::Nothing;
			}
			if let Some(end) = self.blank_line(tok) {
				let span = Span::new(span.start, end);
				return Piece::One(self.leaf(NodeKind::Operator(sym::BLANK.to_string()), span, "blank"));
			}
			match tok {
				Tok::End => return Piece::Nothing,
				// What it follows takes it as a superscript, or it has nothing.
				_ if is_degree(tok) || is_script(tok) => return Piece::Nothing,
				Tok::Space => self.skip_space(owner),
				Tok::Char(c) => match c {
					'0'..='9' => return Piece::One(self.number(single)),
					'.' if !single
						&& (self.text[end..].starts_with(|d: char| d.is_ascii_digit())
							|| self.modified_digit_at(end)) =>
					{
						return Piece::One(self.number(false));
					}
					'a'..='z' | 'A'..='Z' => {
						return Piece::One(self.leaf(NodeKind::Identifier(c.to_string()), span, "letter"));
					}
					'{' => return self.brace_group(owner, depth),
					'}' | '^' | '_' => return Piece::Nothing,
					':' if self.text[end..].starts_with(':') => {
						let span = Span::new(span.start, end + 1);
						return Piece::One(self.leaf(
							NodeKind::Operator(sym::PROPORTION.to_string()),
							span,
							"operator",
						));
					}
					'+' | '-' | '=' | '<' | '>' | '/' | '!' | ',' | ';' | ':' | '*' | '.' | '?' => {
						let op = canonical_operator(&self.text[span.start..span.end]).to_string();
						let groups_digits = c == ',' && sym::comma_may_group_digits(self.text, span.start, span.end);
						let node = self.leaf(NodeKind::Operator(op), span, "operator");
						if groups_digits {
							// TeX sets `1,000` as two numbers with a comma and a space between them, and that is how it is read. Whoever typed it may have meant one numeral.
							self.sink.diag_full(
								Diagnostic::new(
									DiagnosticCode::AmbiguousSymbol,
									span,
									"read as a comma between two numbers",
								)
								.with_node(node.id)
								.with_alternatives(&[
									"a comma that groups the digits of one numeral, which LaTeX writes {,}",
								]),
							);
						}
						return Piece::One(node);
					}
					'"' | '`' => {
						// It is settled later which way a straight one faces.
						let op = if c == '`' { sym::OPEN_SINGLE_QUOTE } else { "\"" };
						return Piece::One(self.leaf(NodeKind::Operator(op.to_string()), span, "quotation mark"));
					}
					'$' if self.is_outer_math_shift(span) => {
						self.sink.seg(span, owner, Part::Extra, "math shift");
						self.pos = end;
					}
					c if let Some(node) = self.sink.fraction_char(None, c, span, depth) => {
						self.pos = end;
						return Piece::One(node);
					}
					c if !c.is_ascii() => {
						let written = &self.text[span.start..span.end];
						let op = canonical_operator(written);
						if operator_class(op) != OperatorClass::Other {
							// `∑` is what `\sum` prints, and is read as that is.
							let limits = sym::has_limits(op);
							let node = self.leaf(NodeKind::Operator(op.to_string()), span, "operator");
							if limits {
								self.takes_limits = Some(node.id);
							}
							return Piece::One(node);
						}
						if c.is_alphabetic() || sym::is_sign_identifier(op) {
							let op = op.to_string();
							return Piece::One(self.leaf(NodeKind::Identifier(op), span, "letter"));
						}
						let message = format!("the character {c} is not supported", c = quote(c));
						return Piece::One(self.unknown(span, DiagnosticCode::UnsupportedConstruct, message));
					}
					c => {
						let message = format!("the character {c} is not supported here", c = quote(c));
						return Piece::One(self.unknown(span, DiagnosticCode::UnsupportedConstruct, message));
					}
				},
				Tok::Command(name) => match command(name) {
					Some(CommandKind::Identifier(c)) => {
						return Piece::One(self.leaf(NodeKind::Identifier(c.to_string()), span, "letter command"));
					}
					Some(CommandKind::Operator(c)) if c == sym::COLON => {
						let node = self.leaf(NodeKind::Operator(c.to_string()), span, "operator command");
						self.colons.insert(node.id);
						return Piece::One(node);
					}
					Some(CommandKind::Operator(c)) => {
						let node = self.leaf(NodeKind::Operator(c.to_string()), span, "operator command");
						if sym::has_limits(c) {
							self.takes_limits = Some(node.id);
						}
						return Piece::One(node);
					}
					Some(CommandKind::Function(name)) => {
						let node = self.leaf(NodeKind::Identifier(name.to_string()), span, "function name");
						if sym::takes_limits(name) {
							self.takes_limits = Some(node.id);
						}
						return Piece::One(node);
					}
					Some(CommandKind::OperatorName) => return Piece::One(self.operator_name(span)),
					Some(CommandKind::Accent(place, sign)) => {
						return Piece::One(self.accent(span, place, sign, stop, depth));
					}
					Some(CommandKind::UnderAccent) => {
						let Some((end, sign)) = self.under_accent(end) else {
							let message = "\\underaccent has to have the command for an accent in braces after it";
							return Piece::One(self.unknown(
								span,
								DiagnosticCode::UnexpectedToken,
								message.to_string(),
							));
						};
						let span = Span::new(span.start, end);
						return Piece::One(self.accent(span, Slot::Under, sign, stop, depth));
					}
					Some(CommandKind::Place(place)) => return Piece::One(self.placed(span, place, stop, depth)),
					Some(CommandKind::Limit(place)) => {
						// The one command is the name and its bar.
						let from = self.sink.mark();
						let name = self.leaf(NodeKind::Identifier(sym::LIMIT.to_string()), span, "function name");
						let bar = self.sink.node(NodeKind::Operator(sym::MACRON.to_string()), span);
						let row = self.sink.node(NodeKind::Row(vec![bar]), span);
						let node = self.modified(from, name, place, row, None, span);
						self.takes_limits = Some(node.id);
						return Piece::One(self.sink.item(node, depth));
					}
					Some(CommandKind::Limits(_)) => {
						let message = format!("\\{name} comes after a large operator or a function name");
						return Piece::One(self.unknown(span, DiagnosticCode::UnexpectedToken, message));
					}
					Some(CommandKind::Fraction) => return Piece::One(self.fraction(span, stop, depth)),
					Some(CommandKind::Binomial) => {
						return Piece::One(self.stack(span, span, Some(("(", ")")), stop, depth));
					}
					Some(CommandKind::GeneralFraction) => return Piece::One(self.general_fraction(span, stop, depth)),
					Some(CommandKind::Modulus) => return Piece::One(self.modulus(span, stop, depth)),
					Some(CommandKind::Root) => return Piece::One(self.root(span, stop, depth)),
					Some(CommandKind::Not) => return Piece::One(self.negation(span)),
					Some(CommandKind::Text) => match self.text_command(span, owner) {
						Some(node) => return Piece::One(node),
						None => continue,
					},
					Some(CommandKind::Sizing(side)) => {
						if side == Side::Left
							&& depth < self.sink.max_depth()
							&& let Some(piece) = self.sized_group(owner, span, stop, depth)
						{
							return piece;
						}
						// A `\right` with no `\left`, or a `\left` with no delimiter after it or too deep to pair: it sizes the delimiter that follows, if there is one, and `.` is a delimiter that prints nothing.
						self.sink.seg(span, owner, Part::Extra, "sizing command");
						self.pos = end;
						self.skip_space(owner);
						if let (Tok::Char('.'), end) = self.peek() {
							self.sink.seg(Span::new(self.pos, end), owner, Part::Extra, "null delimiter");
							self.pos = end;
						} else {
							self.sized = Some((self.pos, side));
						}
					}
					Some(CommandKind::NoNumber) => {
						self.sink.seg(span, owner, Part::Extra, "numbering command");
						self.pos = end;
					}
					Some(CommandKind::Label) => match self.annotation(span) {
						Ok(end) => {
							self.sink.seg(Span::new(span.start, end), owner, Part::Extra, "label");
							self.pos = end;
						}
						Err(node) => return Piece::One(node),
					},
					Some(CommandKind::Tag) => {
						// It is printed, but it is not of the formula, and side by side they would run together.
						return Piece::One(match self.annotation(span) {
							Ok(end) => {
								let message = "the tag of a formula is not supported".to_string();
								let span = Span::new(span.start, end);
								self.unknown(span, DiagnosticCode::UnsupportedConstruct, message)
							}
							Err(node) => node,
						});
					}
					Some(CommandKind::Begin) => return Piece::One(self.environment(span, stop, depth)),
					Some(CommandKind::InTable(arguments)) => {
						let mut end = end;
						for _ in 0..arguments {
							let at = end + (self.text[end..].len() - self.text[end..].trim_start().len());
							if !self.text[at..].starts_with('{') {
								break;
							}
							end = self.matching_brace(at).unwrap_or(self.text.len());
						}
						let message = format!("\\{name} is not supported in a table");
						let span = Span::new(span.start, end);
						return Piece::One(self.unknown(span, DiagnosticCode::UnsupportedConstruct, message));
					}
					Some(CommandKind::End) => return Piece::One(self.stray_end(span)),
					Some(CommandKind::Face(face)) => return self.face(span, Some(face), owner, stop, depth),
					Some(kind @ (CommandKind::Plain | CommandKind::Monospace)) => {
						if kind == CommandKind::Monospace {
							let message = "\\mathtt is not supported; the letters were read as plain";
							self.sink.diag(DiagnosticCode::UnsupportedConstruct, span, message);
						}
						if !self.is_around_a_word(span) {
							return self.face(span, None, owner, stop, depth);
						}
						if let Some(node) = self.text_command(span, owner) {
							return Piece::One(node);
						}
					}
					Some(CommandKind::Spacing) => {
						self.sink.seg(span, owner, Part::Extra, "spacing command");
						self.pos = end;
					}
					// Delimiters were dealt with above.
					Some(CommandKind::Open(_) | CommandKind::Close(_) | CommandKind::Bar(..)) => return Piece::Nothing,
					None => {
						let at_end = end == self.text.len();
						let (code, message) = if name.is_empty() {
							(DiagnosticCode::PartialToken, "a backslash with no command name after it yet".to_string())
						} else if at_end && is_command_prefix(name) {
							(
								DiagnosticCode::PartialToken,
								format!("\\{name} is not a command, but it is the beginning of one"),
							)
						} else {
							(DiagnosticCode::UnknownName, format!("the command \\{name} is not supported"))
						};
						return Piece::One(self.unknown(span, code, message));
					}
				},
			}
		}
	}

	/// A `$` or `$$` around the whole input is accepted and ignored.
	fn is_outer_math_shift(&self, span: Span) -> bool {
		self.outer.holds(span)
	}

	/// True if a numeral with something over or under it is at `pos`, as in `\bar{3}` and `\overline{29}`: what comes before it can be the beginning of the same numeral.
	fn modified_digit_at(&self, pos: usize) -> bool {
		/// How far ahead to look.
		const FAR: usize = 1024;
		let Some(text) = self.text.get(pos..) else { return false };
		let text = text.as_bytes();
		let text = &text[..text.len().min(FAR)];
		let mut at = 0;
		let mut found = false;
		// The braces that what comes next is in.
		let mut depth = 0;
		while text.get(at) == Some(&b'\\') {
			let start = at + 1;
			at = start + text[start..].iter().take_while(|b| b.is_ascii_alphabetic()).count();
			match std::str::from_utf8(&text[start..at]).ok().and_then(command) {
				Some(CommandKind::Accent(..)) => {}
				Some(CommandKind::Place(_) | CommandKind::UnderAccent) if text.get(at) == Some(&b'{') => {
					// The first argument is what goes over or under.
					let mut open = 0usize;
					let Some(end) = text[at..].iter().position(|b| {
						match b {
							b'{' => open += 1,
							b'}' => open -= 1,
							_ => {}
						}
						open == 0
					}) else {
						return false;
					};
					at += end + 1;
				}
				_ => return false,
			}
			found = true;
			let braced = text.get(at) == Some(&b'{');
			at += usize::from(braced);
			depth += usize::from(braced);
		}
		let digits = text[at.min(text.len())..].iter();
		let digits = digits.take_while(|b| b.is_ascii_digit() || (depth > 0 && matches!(b, b'.' | b'{' | b',' | b'}')));
		let digits: Vec<u8> = digits.copied().collect();
		// `{,}` groups digits, and `{.}` is a full stop.
		let grouped = digits.iter().enumerate().all(|(i, &b)| b != b'{' || digits[i..].starts_with(b"{,}"));
		// All that each of the commands applies to is a numeral.
		let end = digits.iter().enumerate().position(|(i, &b)| b == b'}' && !digits[..i].ends_with(b"{,"));
		found
			&& grouped
			&& digits.iter().any(u8::is_ascii_digit)
			&& (depth == 0
				|| end.is_some_and(|end| {
					end > 0
						&& matches!(digits[end - 1], b'0'..=b'9' | b'.')
						&& digits[end..].iter().take_while(|&&b| b == b'}').count() >= depth
				}))
	}

	/// `\underaccent{\check}{x}`: where the first argument, which is the command for an accent, ends, and the sign it is for.
	fn under_accent(&self, pos: usize) -> Option<(usize, &'static str)> {
		let rest = self.text[pos..].strip_prefix("{\\")?;
		let name = &rest[..rest.find('}')?];
		match command(name) {
			Some(CommandKind::Accent(Slot::Over, sign)) => Some((pos + name.len() + 3, sign)),
			_ => None,
		}
	}

	fn number(&mut self, single: bool) -> Node {
		let bytes = self.text.as_bytes();
		let start = self.pos;
		let mut end = start;
		// The numeral as the tree keeps it, and where each of its characters is in the source.
		let mut text = String::new();
		let mut characters: Vec<(Span, &'static str)> = Vec::new();
		if single {
			end += 1;
			text.push(bytes[start] as char);
			characters.push((Span::new(start, end), "digit"));
		} else {
			let mut point = false;
			while end < bytes.len() {
				match bytes[end] {
					b'0'..=b'9' => {
						text.push(bytes[end] as char);
						characters.push((Span::new(end, end + 1), "digit"));
						end += 1;
					}
					// A point is part of the numeral if a digit follows it, or comes before it and something follows it (`3.` is written as such, and `3.{}` at the end).
					b'.' if !point
						&& ((end > start && sym::point_is_decimal(self.after_annotations(end + 1)))
							|| bytes.get(end + 1).is_some_and(u8::is_ascii_digit)
							|| self.modified_digit_at(end + 1)) =>
					{
						point = true;
						text.push('.');
						characters.push((Span::new(end, end + 1), "decimal point"));
						end += 1;
					}
					// `{,}` between two digits is the comma that groups the digits of a numeral: the braces keep TeX from setting it as punctuation, with a space after it.
					b'{' if !point
						&& end > start
						&& bytes[end - 1].is_ascii_digit()
						&& bytes[end..].starts_with(b"{,}")
						&& (bytes.get(end + 3).is_some_and(u8::is_ascii_digit) || self.modified_digit_at(end + 3)) =>
					{
						text.push(',');
						characters.push((Span::new(end, end + 3), "comma"));
						end += 3;
					}
					_ => break,
				}
			}
		}
		let node = self.sink.node(NodeKind::Number(text), Span::new(start, end));
		for (i, (span, label)) in characters.into_iter().enumerate() {
			self.sink.seg(span, node.id, Part::Char(i as u32), label);
		}
		self.pos = end;
		if !single
			&& end > start
			&& bytes.get(end) == Some(&b'.')
			&& !sym::point_is_decimal(self.after_annotations(end + 1))
		{
			let diagnostic =
				Diagnostic::new(DiagnosticCode::AmbiguousSymbol, Span::new(end, end + 1), sym::FULL_STOP_AFTER_NUMERAL)
					.with_alternatives(&["a decimal point, which can be written with {} after it to say so"])
					.with_node(node.id);
			self.sink.diag_full(diagnostic);
		}
		node
	}

	/// `\text{...}`. `None` if there is nothing in it but spaces.
	fn text_command(&mut self, command: Span, owner: NodeId) -> Option<Node> {
		let rest = &self.text[command.end..];
		let start = command.end + (rest.len() - rest.trim_start().len());
		if !self.text[start..].starts_with('{') {
			let (code, message) = if start == self.text.len() {
				(DiagnosticCode::PartialToken, "\\text has nothing after it yet")
			} else {
				(DiagnosticCode::UnsupportedConstruct, "\\text is supported only with braces after it")
			};
			return Some(self.unknown(command, code, message.to_string()));
		}
		let (end, closed) = match self.matching_brace(start) {
			Some(end) => (end, true),
			None => (self.text.len(), false),
		};
		let inside = Span::new(start + 1, if closed { end - 1 } else { end });
		let written = &self.text[inside.start..inside.end];
		// Where each character is, with what TeX escapes taken as itself.
		let mut text = String::new();
		let mut characters: Vec<(Span, char)> = Vec::new();
		// Empty groups, which stand for nothing: they keep TeX from making a ligature, as in `-{}-`.
		let mut empty: Vec<Span> = Vec::new();
		let mut chars = written.char_indices().peekable();
		while let Some((offset, c)) = chars.next() {
			let at = inside.start + offset;
			let (c, len) = match (c, chars.peek()) {
				('{', Some(&(_, '}'))) => {
					chars.next();
					empty.push(Span::new(at, at + 2));
					continue;
				}
				('\\', Some(&(_, next))) if matches!(next, '{' | '}' | '$' | '%' | '#' | '&' | '_' | ' ') => {
					chars.next();
					(next, 2)
				}
				('\\' | '{' | '}' | '$' | '%' | '#' | '&' | '_' | '^', _) => {
					let span = Span::new(command.start, end);
					let message = "only words are supported in \\text, and not commands or mathematics".to_string();
					return Some(self.unknown(span, DiagnosticCode::UnsupportedConstruct, message));
				}
				('~', _) => (' ', 1),
				// The ligatures that TeX's fonts make.
				('`', Some(&(_, '`'))) => {
					chars.next();
					('“', 2)
				}
				('\'', Some(&(_, '\''))) => {
					chars.next();
					('”', 2)
				}
				('`', _) => ('‘', 1),
				('-', Some(&(_, '-'))) => {
					chars.next();
					if chars.next_if(|&(_, next)| next == '-').is_some() { ('—', 3) } else { ('–', 2) }
				}
				(c, _) => (c, c.len_utf8()),
			};
			text.push(c);
			characters.push((Span::new(at, at + len), c));
		}
		if !closed {
			let span = Span::new(start, start + 1);
			self.sink.diag(DiagnosticCode::UnclosedDelimiter, span, "this left brace is not closed");
		}
		let text = words::tidy(&text);
		let id = if text.is_empty() { owner } else { self.sink.fresh() };
		self.sink.seg(Span::new(command.start, start), id, Part::Extra, "text command");
		self.sink.seg(Span::new(start, start + 1), id, Part::Extra, "left brace");
		for span in empty {
			self.sink.seg(span, id, Part::Extra, "empty group");
		}
		let written = characters.iter().filter(|(_, c)| !c.is_whitespace()).map(|&(span, _)| span);
		let word = written.reduce(|all, span| Span::new(all.start, span.end));
		let modulo = word.filter(|word| text == sym::MODULO && word.end - word.start == text.len());
		if let Some(word) = modulo {
			self.sink.seg(word, id, Part::Atom, "function name");
		}
		let mut at = 0;
		let mut spaced = true;
		for (span, c) in characters {
			if modulo.is_some() && !c.is_whitespace() {
				continue;
			}
			if c.is_whitespace() {
				self.sink.seg(span, id, Part::Extra, "space");
				at += u32::from(!spaced);
			} else {
				self.sink.seg(span, id, Part::Char(at), "text");
				at += 1;
			}
			spaced = c.is_whitespace();
		}
		if closed {
			self.sink.seg(Span::new(end - 1, end), id, Part::Extra, "right brace");
		}
		self.pos = end;
		let kind = if modulo.is_some() { NodeKind::Identifier } else { NodeKind::Text };
		(!text.is_empty()).then(|| self.sink.node_with(id, kind(text), Span::new(command.start, end)))
	}

	/// `{...}`: invisible grouping. Its items join the row they are in, unless a script follows, in which case they are its base.
	fn brace_group(&mut self, owner: NodeId, depth: usize) -> Piece {
		let (_, end) = self.peek();
		let open = Span::new(self.pos, end);
		if depth >= self.sink.max_depth() {
			let span = Span::new(self.pos, self.matching_brace(self.pos).unwrap_or(self.text.len()));
			return Piece::One(self.unknown(
				span,
				DiagnosticCode::NestingTooDeep,
				"this is nested too deeply to be read".to_string(),
			));
		}
		self.sink.seg(open, owner, Part::Extra, "left brace");
		self.pos = end;
		let items = self.row(owner, Stop::BRACE, depth + 1);
		match self.peek() {
			(Tok::Char('}'), end) => {
				self.sink.seg(Span::new(self.pos, end), owner, Part::Extra, "right brace");
				self.pos = end;
			}
			_ => self.sink.diag(DiagnosticCode::UnclosedDelimiter, open, "this left brace is not closed"),
		}
		Piece::Many(items, Span::new(open.start, self.pos))
	}

	/// The offset just past the `}` that matches the `{` at `start`.
	fn matching_brace(&self, start: usize) -> Option<usize> {
		let mut open = 0usize;
		let mut chars = self.text[start..].char_indices();
		while let Some((i, c)) = chars.next() {
			match c {
				'\\' => {
					chars.next();
				}
				'{' => open += 1,
				'}' => {
					open = open.saturating_sub(1);
					if open == 0 {
						return Some(start + i + 1);
					}
				}
				_ => {}
			}
		}
		None
	}

	/// Where the braces after a `\label` or a `\tag` end, or a node for the command if there are none, or if they are not closed.
	fn annotation(&mut self, command: Span) -> Result<usize, Node> {
		let written = &self.text[command.start..command.end];
		match self.annotation_end(command) {
			Some(end) => Ok(end),
			None => {
				let rest = self.text[command.end..].trim_start_matches('*').trim_start();
				let (end, code, message) = if rest.is_empty() || rest.starts_with('{') {
					// What is in the braces so far are not letters of the formula.
					(self.text.len(), DiagnosticCode::PartialToken, "is not finished yet")
				} else {
					(command.end, DiagnosticCode::UnexpectedToken, "has to have braces after it")
				};
				Err(self.unknown(Span::new(command.start, end), code, format!("{written} {message}")))
			}
		}
	}

	/// Where the braces after a `\label`, a `\tag`, or a `\tag*` end.
	fn annotation_end(&self, command: Span) -> Option<usize> {
		let rest = &self.text[command.end..];
		let rest = rest.strip_prefix('*').filter(|_| self.text[command.start..command.end] == *"\\tag").unwrap_or(rest);
		let rest = rest.trim_start();
		rest.starts_with('{').then(|| self.matching_brace(self.text.len() - rest.len())).flatten()
	}

	/// What there is from `pos` on, but for labels, tags, and spaces, which are not of the formula: one that ends before them ends there.
	fn after_annotations(&self, pos: usize) -> &'a str {
		let mut rest = self.text[pos..].trim_start();
		while let Some(after) = rest.strip_prefix('\\') {
			let letters = after.bytes().take_while(u8::is_ascii_alphabetic).count();
			let start = self.text.len() - rest.len();
			let command = Span::new(start, start + 1 + letters);
			let end = match super::command(&after[..letters]) {
				Some(CommandKind::NoNumber) => Some(command.end),
				Some(CommandKind::Label | CommandKind::Tag) => self.annotation_end(command),
				_ => None,
			};
			let Some(end) = end else { break };
			rest = self.text[end..].trim_start();
		}
		rest
	}

	/// The name in braces after a `\begin` or an `\end` that ends at `pos`, and where its right brace ends. Without a right brace there is no name, and the offset is where what there is of it ends.
	fn environment_name(&self, pos: usize) -> (Option<&'a str>, usize) {
		let rest = &self.text[pos..];
		let open = pos + (rest.len() - rest.trim_start().len());
		let Some(inside) = self.text[open..].strip_prefix('{') else { return (None, pos) };
		let len = inside.find(['{', '}', '\\', '$']).unwrap_or(inside.len());
		let end = open + 1 + len;
		if inside[len..].starts_with('}') { (Some(&inside[..len]), end + 1) } else { (None, end) }
	}

	/// A `\begin` or an `\end` with no name after it, or with one that is not closed.
	fn unnamed(&mut self, command: Span, end: usize) -> Node {
		let written = &self.text[command.start..command.end];
		let (code, message) = if self.text[end..].trim_start().is_empty() {
			(DiagnosticCode::PartialToken, format!("{written} has no name of an environment after it yet"))
		} else {
			(
				DiagnosticCode::UnexpectedToken,
				format!("{written} has to have the name of an environment in braces after it"),
			)
		};
		self.unknown(Span::new(command.start, end), code, message)
	}

	/// The environment called `name`, whose `\begin` ends at `begun`: where it ends, and where its `\end` begins, if it has one. One that has none goes on to the end of the braces it is in, or of the input.
	fn environment_end(&self, name: &str, begun: usize) -> (usize, Option<usize>) {
		// The environments of the same name, and the braces, that are open.
		let mut environments = 1usize;
		let mut braces = 0usize;
		let mut at = begun;
		loop {
			let rest = &self.text[at..];
			let Some(found) = rest.find(['\\', '{', '}', '$']) else { return (self.text.len(), None) };
			at += found;
			let rest = &rest[found..];
			match rest.as_bytes()[0] {
				b'{' => braces += 1,
				b'}' if braces == 0 => return (at, None),
				b'}' => braces -= 1,
				b'$' if self.is_outer_math_shift(Span::new(at, at + 1)) => return (at, None),
				b'\\' => {
					let letters = rest[1..].bytes().take_while(u8::is_ascii_alphabetic).count();
					let after = at + 1 + letters;
					match &rest[1..=letters] {
						// The character after the backslash is itself, and not a brace that opens or closes.
						"" => at = after + rest[1..].chars().next().map_or(0, char::len_utf8),
						word @ ("begin" | "end") if let (Some(other), end) = self.environment_name(after) => {
							if other == name {
								environments = if word == "begin" { environments + 1 } else { environments - 1 };
							}
							if environments == 0 {
								return (end, Some(at));
							}
							at = end;
						}
						_ => at = after,
					}
					continue;
				}
				_ => {}
			}
			at += 1;
		}
	}

	/// Reports that the environment that `begin` begins has no `\end`.
	fn not_ended(&mut self, begin: Span, node: NodeId) {
		let message = "this environment has no \\end yet".to_string();
		self.sink.diag_full(Diagnostic::new(DiagnosticCode::UnclosedDelimiter, begin, message).with_node(node));
	}

	/// True if `tok`, the token at the current position, which ends at `end`, ends the cell that is being read: `&` or `\\`, or the `\end` of its table or of one further out.
	fn ends_cell(&self, tok: Tok, end: usize, stop: Stop) -> bool {
		(stop.cell && (tok == Tok::Char('&') || ends_row(tok)))
			|| (tok == Tok::Command("end")
				&& !self.tables.is_empty()
				&& self.environment_name(end).0.is_some_and(|name| self.tables.contains(&name)))
	}

	/// An environment: one of the [`TABLES`](super::TABLES), or `\begin{...}` and everything up to the `\end` with the same name, as one thing that is not understood: its `&` and `\\` say how its parts are laid out, and without them the parts would run together.
	fn environment(&mut self, command: Span, stop: Stop, depth: usize) -> Node {
		let (name, begun) = self.environment_name(command.end);
		let Some(name) = name else { return self.unnamed(command, begun) };
		let mut code = DiagnosticCode::UnsupportedConstruct;
		let mut message = format!("the environment {name} is not supported", name = quote(name));
		if let Some(&(_, open, close, columns)) = super::TABLES.iter().find(|table| table.0 == name) {
			// The delimiters are a construct of their own.
			let delimiters = (!open.is_empty() || !close.is_empty()).then_some((open, close));
			let inner = depth + usize::from(delimiters.is_some());
			match self.table_columns(columns, begun) {
				_ if inner >= self.sink.max_depth() => {
					code = DiagnosticCode::NestingTooDeep;
					message = "this is nested too deeply to be read".to_string();
				}
				ColumnArgument::Read(given, frame, end) => {
					let given = if columns == Columns::Given { Ok(given) } else { Err(columns) };
					let head = Span::new(command.start, end);
					return self.table(head, name, delimiters, given, frame, stop, inner);
				}
				ColumnArgument::Partial => {
					let span = Span::new(command.start, self.text.len());
					let message = "the columns of this table have not all been given yet".to_string();
					return self.unknown(span, DiagnosticCode::PartialToken, message);
				}
				ColumnArgument::Unsupported => {
					message = "the columns of this table are given in a way that is not supported".to_string();
				}
			}
		}
		let (end, ending) = self.environment_end(name, begun);
		let node = self.unknown(Span::new(command.start, end), code, message);
		if ending.is_none() {
			self.not_ended(Span::new(command.start, begun), node.id);
		}
		node
	}

	/// What comes after the name of a table, which ends at `pos`, and before its first cell: `[t]` and the like, which says how it stands to what is beside it, and is passed over, and the columns of an `array`.
	fn table_columns(&self, columns: Columns, pos: usize) -> ColumnArgument {
		let mut end = pos;
		if matches!(columns, Columns::ByTurns | Columns::Given | Columns::Centered) {
			let rest = self.text[pos..].trim_start();
			if let Some(after) = ["[t]", "[b]", "[c]"].iter().find_map(|place| rest.strip_prefix(place)) {
				end = self.text.len() - after.len();
			}
		}
		if columns != Columns::Given {
			return ColumnArgument::Read(Vec::new(), false, end);
		}
		let rest = self.text[end..].trim_start();
		if rest.is_empty() {
			return ColumnArgument::Partial;
		}
		if !rest.starts_with('{') {
			return ColumnArgument::Unsupported;
		}
		let start = self.text.len() - rest.len();
		let Some(end) = self.matching_brace(start) else { return ColumnArgument::Partial };
		match read_columns(&self.text[start + 1..end - 1]) {
			Some((mut columns, before)) => {
				let after = columns.last_mut().is_some_and(|last| std::mem::take(&mut last.rule));
				ColumnArgument::Read(columns, before || after, end)
			}
			None => ColumnArgument::Unsupported,
		}
	}

	/// The environment called `name`, whose `\begin`, with its arguments, is at `head`, as a table in `delimiters`, if it has those. `columns` are its columns as they were given, or how they are set. It is `depth` constructs deep, with its delimiters counted.
	#[allow(clippy::too_many_arguments)]
	fn table(
		&mut self,
		head: Span,
		name: &'a str,
		delimiters: Option<(&str, &str)>,
		columns: Result<Vec<Column>, Columns>,
		frame: bool,
		stop: Stop,
		depth: usize,
	) -> Node {
		let (outer, id) = (self.sink.fresh(), self.sink.fresh());
		let owner = if delimiters.is_some() { outer } else { id };
		self.sink.seg(head, owner, Part::Open, "environment");
		self.pos = head.end;
		// What is open around the table closes outside it, but a brace or a `\right` ends the table if its `\end` is missing.
		let inside = Stop { brace: stop.brace, right: stop.right, cell: true, ..Stop::NOTHING };
		self.tables.push(name);
		let mut rows: Vec<Vec<Node>> = Vec::new();
		let mut cells: Vec<Node> = Vec::new();
		let mut cell = self.sink.fresh();
		// Where the segments of the last row begin, with what ends the row before it.
		let mut last_row = self.sink.mark();
		loop {
			let start = self.pos;
			let items = self.row(cell, inside, depth + 1);
			cells.push(self.sink.node_with(cell, NodeKind::Row(items), Span::new(start, self.pos)));
			let (tok, end) = self.peek();
			if tok == Tok::Char('&') {
				cell = self.sink.fresh();
				self.sink.seg(Span::new(self.pos, end), cell, Part::Open, "column separator");
				self.pos = end;
			} else if ends_row(tok) {
				rows.push(std::mem::take(&mut cells));
				last_row = self.sink.mark();
				cell = self.sink.fresh();
				let end = self.row_separator_end(end);
				self.sink.seg(Span::new(self.pos, end), cell, Part::Open, "row separator");
				self.pos = end;
			} else {
				break;
			}
		}
		self.tables.pop();
		let (tok, end) = self.peek();
		let closed = match self.environment_name(end) {
			(Some(other), end) if tok == Tok::Command("end") && other == name => {
				// What comes after the last `\\`, if that is nothing, is not a row.
				if !rows.is_empty() && matches!(cells.as_slice(), [only] if only.is_empty_row()) {
					cells.clear();
					self.sink.give(last_row..self.sink.mark(), id, true);
				}
				self.sink.seg(Span::new(self.pos, end), owner, Part::Close, "environment");
				self.pos = end;
				true
			}
			_ => false,
		};
		if !cells.is_empty() {
			rows.push(cells);
		}
		let width = rows.iter().map(Vec::len).max().unwrap_or(0);
		let set = |aligns: &[Align]| aligns.iter().cycle().take(width).map(|align| Column::new(*align)).collect();
		let columns = match columns {
			Ok(given) => given,
			Err(Columns::Left) => set(&[Align::Left]),
			Err(Columns::ByTurns) => set(&[Align::Right, Align::Left]),
			Err(Columns::Equation) => set(&[Align::Right, Align::Center, Align::Left]),
			Err(Columns::Centered | Columns::Given) => Vec::new(),
		};
		let columns = fit_columns(&rows, columns);
		if frame {
			let message = "a line at the side of a table is not supported and was left out";
			self.sink.diag_full(Diagnostic::new(DiagnosticCode::UnsupportedConstruct, head, message).with_node(id));
		}
		let start = if delimiters.is_some() { head.end } else { head.start };
		let node = self.sink.node_with(id, NodeKind::Table { rows, columns, closed }, Span::new(start, self.pos));
		let Some((open, close)) = delimiters else { return node };
		let body = self.sink.node(NodeKind::Row(vec![node]), Span::new(head.end, self.pos));
		let close = closed.then(|| close.to_string());
		let kind = NodeKind::Group { open: open.to_string(), body: Box::new(body), close };
		self.sink.node_with(outer, kind, Span::new(head.start, self.pos))
	}

	/// Where what ends a row ends, given where its `\\` does: after it can come a star, which keeps the rows on one page, and how much space to leave, in brackets.
	fn row_separator_end(&self, end: usize) -> usize {
		let rest = &self.text[end..];
		let end = end + usize::from(rest.starts_with('*'));
		/// The most characters a length is looked for in.
		const FAR: usize = 32;
		let Some(inside) = self.text[end..].trim_start().strip_prefix('[') else { return end };
		let Some((close, _)) = inside.char_indices().take(FAR).find(|(_, c)| *c == ']') else { return end };
		let (space, after) = (&inside[..close], &inside[close + 1..]);
		let space = space.trim().trim_start_matches(['-', '+']);
		let number = space.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.');
		let units = ["pt", "em", "ex", "mm", "cm", "in", "mu", "pc", "\\baselineskip", "\\jot", "\\normalbaselineskip"];
		if number.len() < space.len() && units.contains(&number.trim()) { self.text.len() - after.len() } else { end }
	}

	/// The `\begin{equation}` and the `\end{equation}` around the whole input, or those of another of the [`DISPLAYS`]. They are passed over, as `$` is there. The second is missing while it is still to be typed. Where there is something else before or after, there are two formulas, which would run together.
	fn display(&self) -> Option<(Span, Option<Span>)> {
		let start = self.text.len() - self.text.trim_start().len();
		let command = "\\begin";
		self.text[start..].strip_prefix(command)?.starts_with(|c: char| c == '{' || c.is_whitespace()).then_some(())?;
		let (name, begun) = self.environment_name(start + command.len());
		let name = name.filter(|name| DISPLAYS.contains(name))?;
		let (end, ending) = self.environment_end(name, begun);
		let whole = self.text[end..].trim_start().is_empty();
		whole.then(|| (Span::new(start, begun), ending.map(|ending| Span::new(ending, end))))
	}

	/// An `\end` with no `\begin` before it, with its name, which is not letters of the expression.
	fn stray_end(&mut self, command: Span) -> Node {
		let (name, end) = self.environment_name(command.end);
		if name.is_none() {
			return self.unnamed(command, end);
		}
		let message = "this ends an environment that did not begin".to_string();
		self.unknown(Span::new(command.start, end), DiagnosticCode::UnmatchedClose, message)
	}

	/// A left delimiter, what it encloses, and the right delimiter if there is one.
	fn group(&mut self, open: &'static str, open_span: Span, stop: Stop, depth: usize) -> Node {
		let id = self.sink.fresh();
		self.sink.seg(open_span, id, Part::Open, "left delimiter");
		self.pos = open_span.end;
		let start = self.pos;
		let items = self.row(id, Stop { close: true, bar: None, ..stop }, depth + 1);
		let body = self.sink.node(NodeKind::Row(items), Span::new(start, self.pos));
		let (tok, end) = self.peek();
		let close = close_delimiter(tok).map(|close| {
			self.sink.seg(Span::new(self.pos, end), id, Part::Close, "right delimiter");
			self.pos = end;
			close.to_string()
		});
		let kind = NodeKind::Group { open: open.to_string(), body: Box::new(body), close };
		self.sink.node_with(id, kind, Span::new(open_span.start, self.pos))
	}

	/// The delimiter after `\left` or `\right` at the current position, which is the given span, and what it is: `.` is one that prints nothing, `""`.
	fn sized_delimiter(&self) -> Option<(&'static str, Span)> {
		let (tok, end) = self.peek();
		let span = Span::new(self.pos, end);
		let sign = match tok {
			Tok::Char('.') => "",
			_ => open_delimiter(tok)
				.or_else(|| close_delimiter(tok))
				.or_else(|| self.bar_side(tok).map(|(sign, _)| sign))?,
		};
		Some((sign, span))
	}

	/// `\left`, at `left`, its delimiter, what comes after it, and the `\right` that closes it, with its delimiter. Only that `\right` closes the group: a bracket inside it is paired with another or with nothing, as TeX does. `None`, with nothing read, if no delimiter follows `\left`.
	///
	/// `\left.` with a bar after its `\right` that has scripts, as in `\left. x^2 \right|_0^1`, is not a group: it is what is written before a bar that is evaluated at the scripts, which carries them.
	fn sized_group(&mut self, owner: NodeId, left: Span, stop: Stop, depth: usize) -> Option<Piece> {
		self.pos = left.end;
		while let (Tok::Space, end) = self.peek() {
			self.pos = end;
		}
		let Some((open, open_span)) = self.sized_delimiter() else {
			self.pos = left.start;
			return None;
		};
		let from = self.sink.mark();
		let id = self.sink.fresh();
		self.sink.seg(left, id, Part::Extra, "sizing command");
		if left.end < open_span.start {
			self.sink.seg(Span::new(left.end, open_span.start), id, Part::Extra, "space");
		}
		let label = if open.is_empty() { "null delimiter" } else { "left delimiter" };
		self.sink.seg(open_span, id, Part::Open, label);
		self.pos = open_span.end;
		let start = self.pos;
		let inside = Stop { close: false, bar: None, right: true, ..stop };
		let items = self.row(id, inside, depth + 1);
		let end = self.pos;
		let (tok, right_end) = self.peek();
		let mut close = None;
		if tok == Tok::Command("right") {
			let right = Span::new(self.pos, right_end);
			self.pos = right_end;
			self.sink.seg(right, id, Part::Extra, "sizing command");
			self.skip_space(id);
			match self.sized_delimiter() {
				Some((sign, span))
					if open.is_empty() && matches!(sign, sym::BAR | sym::DOUBLE_BAR) && {
						let after = self.text[span.end..].trim_start();
						after.starts_with(['^', '_'])
					} =>
				{
					// Evaluated at: the bar is read next, with its scripts, as one that is not of a pair.
					self.sink.reassign(from, id, owner);
					self.sized = Some((span.start, Side::Right));
					return Some(Piece::Many(items, Span::new(left.start, self.pos)));
				}
				Some((sign, span)) => {
					let label = if sign.is_empty() { "null delimiter" } else { "right delimiter" };
					self.sink.seg(span, id, Part::Close, label);
					self.pos = span.end;
					close = Some(sign.to_string());
				}
				None => {
					let message = "\\right has no delimiter after it".to_string();
					self.sink.diag(DiagnosticCode::UnexpectedToken, right, message);
					close = Some(String::new());
				}
			}
		}
		if open.is_empty() && close.as_deref() == Some("") {
			// Nothing printed on either side: what is inside is all there is.
			self.sink.reassign(from, id, owner);
			return Some(Piece::Many(items, Span::new(left.start, self.pos)));
		}
		let body = self.sink.node(NodeKind::Row(items), Span::new(start, end));
		let kind = NodeKind::Group { open: open.to_string(), body: Box::new(body), close };
		Some(Piece::One(self.sink.node_with(id, kind, Span::new(left.start, self.pos))))
	}

	/// A left vertical bar, what comes after it, and the right bar if there is one. If something around the bar closes first, or if it comes after an operand and the input ends, the bar was not one of a pair, and it and what follows it are items of the row it is in.
	fn bar_group(&mut self, sign: &'static str, side: Side, open_span: Span, stop: Stop, depth: usize) -> Piece {
		let after_operand = self.after_operand == Some(open_span.start);
		let id = self.sink.fresh();
		let opening = self.sink.mark();
		self.sink.seg(open_span, id, Part::Open, "left vertical bar");
		self.pos = open_span.end;
		let start = self.pos;
		let items = self.row(id, Stop { bar: Some(sign), ..stop }, depth + 1);
		let (tok, end) = self.peek();
		let closes = self.bar_side(tok).is_some_and(|(close, _)| close == sign);
		if !closes && side == Side::Either && (tok != Tok::End || after_operand) {
			self.sink.set_part(opening, Part::Atom, "vertical bar");
			let bar = self.sink.node_with(id, NodeKind::Operator(sign.to_string()), open_span);
			let mut all = vec![bar];
			all.extend(items);
			return Piece::Many(all, Span::new(open_span.start, self.pos));
		}
		let body = self.sink.node(NodeKind::Row(items), Span::new(start, self.pos));
		let close = closes.then(|| {
			self.sink.seg(Span::new(self.pos, end), id, Part::Close, "right vertical bar");
			self.pos = end;
			sign.to_string()
		});
		let kind = NodeKind::Group { open: sign.to_string(), body: Box::new(body), close };
		Piece::One(self.sink.node_with(id, kind, Span::new(open_span.start, self.pos)))
	}

	/// Where the blank that begins with `tok` ends: underscores, or spaces and nothing else with a line under them.
	fn blank_line(&self, tok: Tok) -> Option<usize> {
		let rest = &self.text[self.pos..];
		match tok {
			Tok::Command("_") => {
				let count = rest.as_bytes().as_chunks::<2>().0.iter().take_while(|pair| *pair == br"\_").count();
				Some(self.pos + 2 * count)
			}
			Tok::Command("underline") => {
				let mut inside = rest.strip_prefix("\\underline")?.trim_start().strip_prefix('{')?;
				let mut any = false;
				loop {
					let spaces = ["\\quad", "\\qquad", "\\,", "\\:", "\\;", "\\ ", "~", "\\hspace*", "\\hspace"];
					let found =
						spaces.iter().find_map(|space| Some((inside.strip_prefix(space)?, space.contains("hspace"))));
					match found {
						Some((after, true)) => {
							let length = after.trim_start().strip_prefix('{')?;
							let (length, after) = length.split_once('}')?;
							let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '\\' | ' ');
							inside = length.chars().all(plain).then_some(after)?;
						}
						Some((after, false)) => {
							inside = (!after.starts_with(|c: char| c.is_ascii_alphabetic()) || space_symbol(inside))
								.then_some(after)?;
						}
						None if inside.starts_with(char::is_whitespace) => {
							inside = inside.trim_start();
							continue;
						}
						None => break,
					}
					any = true;
				}
				let after = inside.strip_prefix('}').filter(|_| any)?;
				Some(self.text.len() - after.len())
			}
			_ => None,
		}
	}

	/// A vertical bar that is not one of a pair.
	fn single_bar(&mut self, sign: &str, span: Span) -> Node {
		self.leaf(NodeKind::Operator(sign.to_string()), span, "vertical bar")
	}

	/// `\not` and the sign after it, which are one sign.
	fn negation(&mut self, command_span: Span) -> Node {
		self.pos = command_span.end;
		while let (Tok::Space, end) = self.peek() {
			self.pos = end;
		}
		let (tok, end) = self.peek();
		let sign = match tok {
			Tok::Command(name) => match command(name) {
				Some(CommandKind::Operator(op)) => Some(op),
				_ => None,
			},
			Tok::Char('=') => Some(sym::EQUALS),
			Tok::Char('<') => Some(sym::LESS),
			Tok::Char('>') => Some(sym::GREATER),
			_ => None,
		};
		if let Some(negated) = sign.and_then(sym::negated) {
			let span = Span::new(command_span.start, end);
			return self.leaf(NodeKind::Operator(negated.to_string()), span, "negated operator");
		}
		self.pos = command_span.start;
		if tok == Tok::End {
			let message = "\\not has no sign after it yet".to_string();
			return self.unknown(command_span, DiagnosticCode::PartialToken, message);
		}
		let message = "\\not is not supported before this".to_string();
		self.unknown(command_span, DiagnosticCode::UnsupportedConstruct, message)
	}

	/// One argument of a command: a brace group or a single token. `None` if nothing is there. The flag is false if a brace was left open.
	fn argument(&mut self, id: NodeId, open: Part, close: Part, stop: Stop, depth: usize) -> Option<(Node, bool)> {
		self.skip_space(id);
		let (tok, end) = self.peek();
		match tok {
			Tok::Char('{') => {
				self.sink.seg(Span::new(self.pos, end), id, open, "left brace");
				self.pos = end;
				let start = self.pos;
				let items = self.row(id, Stop::BRACE, depth + 1);
				let row = self.sink.node(NodeKind::Row(items), Span::new(start, self.pos));
				let closed = match self.peek() {
					(Tok::Char('}'), end) => {
						self.sink.seg(Span::new(self.pos, end), id, close, "right brace");
						self.pos = end;
						true
					}
					_ => false,
				};
				Some((row, closed))
			}
			Tok::End | Tok::Char('}' | '^' | '_') => None,
			_ if close_delimiter(tok).is_some() => None,
			_ => {
				let start = self.pos;
				let items = match self.atom(id, stop, depth + 1, true) {
					Piece::One(node) => vec![node],
					Piece::Many(items, _) => items,
					Piece::Nothing => return None,
				};
				Some((self.sink.node(NodeKind::Row(items), Span::new(start, self.pos)), true))
			}
		}
	}

	/// `\pmod{n}`: a group that holds the name `mod` and the argument, as `(\bmod n)` does. The name is what the command spells after its `\p`.
	fn modulus(&mut self, command: Span, stop: Stop, depth: usize) -> Node {
		if depth >= self.sink.max_depth() {
			let message = "this is nested too deeply to be read".to_string();
			return self.unknown(command, DiagnosticCode::NestingTooDeep, message);
		}
		let id = self.sink.fresh();
		let letters = command.end - sym::MODULO.len();
		self.sink.seg(Span::new(command.start, letters), id, Part::Open, "modulus command");
		let name = NodeKind::Identifier(sym::MODULO.to_string());
		let mut items = vec![self.leaf(name, Span::new(letters, command.end), "function name")];
		self.pos = command.end;
		let closed = match self.argument(id, Part::Extra, Part::Close, stop, depth) {
			Some((Node { kind: NodeKind::Row(argument), .. }, closed)) => {
				items.extend(argument);
				closed
			}
			Some((node, closed)) => {
				items.push(node);
				closed
			}
			None => false,
		};
		let body = self.sink.node(NodeKind::Row(items), Span::new(letters, self.pos));
		let kind =
			NodeKind::Group { open: "(".to_string(), body: Box::new(body), close: closed.then(|| ")".to_string()) };
		self.sink.node_with(id, kind, Span::new(command.start, self.pos))
	}

	fn fraction(&mut self, command: Span, stop: Stop, depth: usize) -> Node {
		if depth >= self.sink.max_depth() {
			return self.unknown(
				command,
				DiagnosticCode::NestingTooDeep,
				"this is nested too deeply to be read".to_string(),
			);
		}
		self.fraction_after(command, stop, depth)
	}

	/// A fraction whose two arguments come after `head`.
	fn fraction_after(&mut self, head: Span, stop: Stop, depth: usize) -> Node {
		let id = self.sink.fresh();
		self.sink.seg(head, id, Part::Open, "fraction command");
		self.pos = head.end;
		let (numerator, denominator, closed) =
			self.two_arguments(id, [Slot::Numerator, Slot::Denominator], stop, depth);
		let kind =
			NodeKind::Fraction { numerator: Box::new(numerator), denominator: denominator.map(Box::new), closed };
		self.sink.node_with(id, kind, Span::new(head.start, self.pos))
	}

	/// Two arguments, for the parts `first` and `second` of `id`, and whether the second is finished.
	fn two_arguments(
		&mut self,
		id: NodeId,
		[first, second]: [Slot; 2],
		stop: Stop,
		depth: usize,
	) -> (Node, Option<Node>, bool) {
		match self.argument(id, Part::Before(first), Part::After(first), stop, depth) {
			None => (self.sink.empty_row(self.pos), None, false),
			Some((above, false)) => (above, None, false),
			Some((above, true)) => match self.argument(id, Part::Before(second), Part::Close, stop, depth) {
				None => (above, None, false),
				Some((below, closed)) => (above, Some(below), closed),
			},
		}
	}

	/// The two arguments after `head`, which begins with `command`, one over the other with no line, in `delimiters` if there are any.
	fn stack(&mut self, command: Span, head: Span, delimiters: Option<(&str, &str)>, stop: Stop, depth: usize) -> Node {
		// The delimiters are a construct of their own.
		let inner = depth + usize::from(delimiters.is_some());
		if inner >= self.sink.max_depth() {
			let message = "this is nested too deeply to be read".to_string();
			return self.unknown(command, DiagnosticCode::NestingTooDeep, message);
		}
		let (outer, id) = (self.sink.fresh(), self.sink.fresh());
		let owner = if delimiters.is_some() { outer } else { id };
		self.sink.seg(head, owner, Part::Open, "command for one over another");
		self.pos = head.end;
		let (upper, lower, closed) = self.two_arguments(id, [Slot::Upper, Slot::Lower], stop, inner);
		let kind = NodeKind::Stack { upper: Box::new(upper), lower: lower.map(Box::new), closed };
		let start = if delimiters.is_some() { head.end } else { head.start };
		let node = self.sink.node_with(id, kind, Span::new(start, self.pos));
		let Some((open, close)) = delimiters else { return node };
		let body = self.sink.node(NodeKind::Row(vec![node]), Span::new(head.end, self.pos));
		let close = closed.then(|| close.to_string());
		let kind = NodeKind::Group { open: open.to_string(), body: Box::new(body), close };
		self.sink.node_with(outer, kind, Span::new(command.start, self.pos))
	}

	/// `\genfrac{(}{)}{0pt}{}{a}{b}`: the delimiters, how thick the line is, and the size, and then what is above and below. With a line of no thickness there is none, and with no thickness given it is an ordinary one.
	fn general_fraction(&mut self, command: Span, stop: Stop, depth: usize) -> Node {
		let text = self.text;
		let mut end = command.end;
		let mut settings = [""; 4];
		for setting in &mut settings {
			let rest = text[end..].trim_start();
			let from = text.len() - rest.len();
			let inside = rest.strip_prefix('{').and_then(|inside| {
				let close = inside.char_indices().find(|&(i, c)| c == '}' && !inside[..i].ends_with('\\'))?.0;
				Some(&inside[..close])
			});
			let Some(inside) = inside else {
				let (code, message) = if rest.is_empty() || (rest.starts_with('{') && !rest.contains('}')) {
					(DiagnosticCode::PartialToken, "\\genfrac has six arguments, which have not all come yet")
				} else {
					(
						DiagnosticCode::UnsupportedConstruct,
						"the first four arguments of \\genfrac are read only in braces",
					)
				};
				return self.unknown(command, code, message.to_string());
			};
			*setting = inside.trim();
			end = from + inside.len() + 2;
		}
		let head = Span::new(command.start, end);
		let delimiters = match (settings[0], settings[1]) {
			("" | ".", "" | ".") => Some(None),
			("(", ")") => Some(Some(("(", ")"))),
			("[", "]") => Some(Some(("[", "]"))),
			("\\{", "\\}") => Some(Some(("{", "}"))),
			_ => None,
		};
		let no_line = settings[2].trim_end_matches(|c: char| c.is_ascii_alphabetic()).parse::<f64>() == Ok(0.0);
		match delimiters {
			Some(delimiters) if no_line => self.stack(command, head, delimiters, stop, depth),
			Some(None) if settings[2].is_empty() && depth < self.sink.max_depth() => {
				self.fraction_after(head, stop, depth)
			}
			_ => {
				let message = "\\genfrac is read only with no line, in parentheses, brackets, braces, or nothing, or as an \
				               ordinary fraction";
				self.unknown(command, DiagnosticCode::UnsupportedConstruct, message.to_string())
			}
		}
	}

	fn modified(&mut self, from: usize, base: Node, place: Slot, row: Node, open: Option<Slot>, span: Span) -> Node {
		let id = self.sink.fresh();
		modify(&mut self.sink, from, id, base, Modifiers::one(place, row, open), span)
	}

	/// True if the command at `command` has a word in braces after it: two letters or more, and nothing else.
	fn is_around_a_word(&self, command: Span) -> bool {
		let rest = self.text[command.end..].trim_start();
		let Some(inside) = rest.strip_prefix('{') else { return false };
		let word = inside.split('}').next().unwrap_or_default();
		inside.len() > word.len() && word.len() >= 2 && word.bytes().all(|b| b.is_ascii_alphabetic())
	}

	/// `\operatorname{...}`: a name of letters, which is one identifier, as a multi-letter `<mi>` in MathML is.
	fn operator_name(&mut self, command: Span) -> Node {
		let rest = &self.text[command.end..];
		let open = command.end + (rest.len() - rest.trim_start().len());
		let inside = self.text[open..].strip_prefix('{').unwrap_or_default();
		let letters = inside.bytes().take_while(u8::is_ascii_alphabetic).count();
		let word = &inside[..letters];
		if letters > 0 && inside[letters..].starts_with('}') {
			let span = Span::new(command.start, open + 1 + letters + 1);
			let node = self.leaf(NodeKind::Identifier(word.to_string()), span, "function name");
			if sym::takes_limits(word) {
				self.takes_limits = Some(node.id);
			}
			return node;
		}
		if self.text[open..].starts_with('{') && letters == inside.len() {
			let span = Span::new(command.start, self.text.len());
			let message = "this name is not closed yet".to_string();
			return self.unknown(span, DiagnosticCode::PartialToken, message);
		}
		let message = "\\operatorname is supported only with a name of letters in braces after it".to_string();
		self.unknown(command, DiagnosticCode::UnsupportedConstruct, message)
	}

	/// `\mathbf` and its like: the letters and numerals of the one argument, in the face. The command and the braces are the letter's if there is one letter, and otherwise the row's. Or with no face, `\mathrm` and its like around something other than a word.
	fn face(&mut self, command: Span, face: Option<Face>, owner: NodeId, stop: Stop, depth: usize) -> Piece {
		if depth >= self.sink.max_depth() {
			let message = "this is nested too deeply to be read".to_string();
			return Piece::One(self.unknown(command, DiagnosticCode::NestingTooDeep, message));
		}
		let from = self.sink.mark();
		self.sink.seg(command, owner, Part::Extra, "typeface command");
		self.pos = command.end;
		let Some((row, closed)) = self.argument(owner, Part::Extra, Part::Extra, stop, depth) else {
			let (code, message) = if self.pos >= self.text.len() {
				(DiagnosticCode::PartialToken, "has nothing after it yet")
			} else {
				(DiagnosticCode::UnexpectedToken, "has to have the letters it applies to after it")
			};
			let name = &self.text[command.start..command.end];
			self.sink.diag(code, command, format!("{name} {message}"));
			return Piece::Many(Vec::new(), command);
		};
		let mut items = match row.kind {
			NodeKind::Row(items) => items,
			// An argument is a row, unless the backstop in `Sink::node_with` made it unparsed text, which is then its one item.
			kind => vec![Node { id: row.id, kind }],
		};
		// Upright letters are the plain ones, and so are italic ones.
		let Some(face) = face else {
			let span = Span::new(command.start, self.pos);
			if !closed {
				self.sink.diag(DiagnosticCode::UnclosedDelimiter, span, "this left brace is not closed");
			}
			if let [letter] = items.as_slice() {
				self.sink.give(from..self.sink.mark(), letter.id, false);
			}
			return Piece::Many(items, span);
		};
		let others = faces::apply(face, &mut items);
		let span = Span::new(command.start, self.pos);
		if !closed {
			self.sink.diag(DiagnosticCode::UnclosedDelimiter, span, "this left brace is not closed");
		}
		if others {
			let name = &self.text[command.start..command.end];
			let message =
				format!("{name} is supported only around letters and numerals; what else is in it was read as it is");
			self.sink.diag(DiagnosticCode::UnsupportedConstruct, command, message);
		} else if let [one] = items.as_slice() {
			self.sink.give(from..self.sink.mark(), one.id, false);
		}
		Piece::Many(items, span)
	}

	/// `\bar` and its like, with the one argument that the sign goes over or under.
	fn accent(&mut self, command: Span, place: Slot, sign: &'static str, stop: Stop, depth: usize) -> Node {
		if depth >= self.sink.max_depth() {
			let message = "this is nested too deeply to be read".to_string();
			return self.unknown(command, DiagnosticCode::NestingTooDeep, message);
		}
		let from = self.sink.mark();
		let sign = self.leaf(NodeKind::Operator(sign.to_string()), command, "accent command");
		// The braces are the sign's, since its node is sure to stay.
		let argument = self.argument(sign.id, Part::Extra, Part::Extra, stop, depth);
		let open = matches!(argument, Some((_, false))).then_some(Slot::Base);
		let base = self.sink.as_base(argument.map(|(row, _)| row), self.pos);
		let brace = matches!(&sign.kind, NodeKind::Operator(op) if op == sym::BRACE_OVER || op == sym::BRACE_UNDER);
		let row = self.sink.node(NodeKind::Row(vec![sign]), command);
		let node = self.modified(from, base, place, row, open, Span::new(command.start, self.pos));
		self.takes_limits = brace.then_some(node.id);
		self.sink.item(node, depth)
	}

	/// `\overset` and its like: first what goes over or under, and then what it goes over or under.
	fn placed(&mut self, command: Span, place: Slot, stop: Stop, depth: usize) -> Node {
		if depth >= self.sink.max_depth() {
			let message = "this is nested too deeply to be read".to_string();
			return self.unknown(command, DiagnosticCode::NestingTooDeep, message);
		}
		let from = self.sink.mark();
		let id = self.sink.fresh();
		self.sink.seg(command, id, Part::Open, "command");
		self.pos = command.end;
		let (modifier, closed) = match self.argument(id, Part::Before(place), Part::After(place), stop, depth) {
			Some(found) => found,
			None => (self.sink.empty_row(self.pos), true),
		};
		let mut open = (!closed).then_some(place);
		let mut argument = None;
		if closed && let Some((row, closed)) = self.argument(id, Part::Before(Slot::Base), Part::Close, stop, depth) {
			argument = Some(row);
			open = (!closed).then_some(Slot::Base);
		}
		let base = self.sink.as_base(argument, self.pos);
		let span = Span::new(command.start, self.pos);
		let node = modify(&mut self.sink, from, id, base, Modifiers::one(place, modifier, open), span);
		self.takes_limits = None;
		self.sink.item(node, depth)
	}

	fn root(&mut self, command: Span, stop: Stop, depth: usize) -> Node {
		if depth >= self.sink.max_depth() {
			return self.unknown(
				command,
				DiagnosticCode::NestingTooDeep,
				"this is nested too deeply to be read".to_string(),
			);
		}
		let id = self.sink.fresh();
		self.sink.seg(command, id, Part::Open, "root command");
		self.pos = command.end;
		self.skip_space(id);
		let mut index = None;
		let mut index_closed = true;
		if let (Tok::Char('['), end) = self.peek() {
			self.sink.seg(Span::new(self.pos, end), id, Part::Before(Slot::Index), "left bracket");
			self.pos = end;
			let start = self.pos;
			let items = self.row(
				id,
				Stop { brace: stop.brace, close: false, bracket: true, bar: None, right: stop.right, cell: stop.cell },
				depth + 1,
			);
			index = Some(self.sink.node(NodeKind::Row(items), Span::new(start, self.pos)));
			match self.peek() {
				(Tok::Char(']'), end) => {
					self.sink.seg(Span::new(self.pos, end), id, Part::After(Slot::Index), "right bracket");
					self.pos = end;
				}
				_ => index_closed = false,
			}
		}
		let argument =
			if index_closed { self.argument(id, Part::Before(Slot::Radicand), Part::Close, stop, depth) } else { None };
		let (radicand, closed) = match argument {
			Some(found) => found,
			None => (self.sink.empty_row(self.pos), false),
		};
		let kind = NodeKind::Radical { index: index.map(Box::new), radicand: Box::new(radicand), closed };
		self.sink.node_with(id, kind, Span::new(command.start, self.pos))
	}
}
