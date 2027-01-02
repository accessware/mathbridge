//! Tree to AsciiMath.
//!
//! The output is what people type: `x^2`, `x_(n+1)`, `(a+b)/2`, `sqrt(x)`. AsciiMath puts no marks around most things, so two kinds of care are needed.
//!
//! Names run together: `i` and `n` side by side are the sign `in`. The renderer cuts what it has written with the parser's own lexer, and puts a space wherever the next symbol would change how the last few are cut.
//!
//! And a symbol can reach further than it is meant to: the fraction after `sin` in `sin x/2` would take the `sin` with it. `{:` and `:}`, which print nothing, go around what has to be kept together.

use std::collections::HashSet;

use super::{
	Quoted, Symbol, are_rows, is_comma,
	lexer::{self, Kind, is_blank},
	name_for_accent, name_for_face, name_for_function, name_for_identifier, name_for_operator, quoted,
};
use crate::{
	Notation, Options, Rendered, Unclosed,
	bars::{Place, colons_lost_in_print, colons_to_spell_out, ends_operand, is_bar_group, lost_in_print},
	diag::{Diagnostic, DiagnosticCode, quote},
	faces,
	map::Part,
	modified::{bars, has_limits, is_accent, is_mark, is_modified_numeral, only_sign},
	sink::{Debts, Owed, Writer},
	symbols::{self as sym, OperatorClass, is_function_name, leading_primes, operator_class, prime_count, single_char},
	tree::{Column, Node, NodeId, NodeKind, Slot, can_be_padded},
	words::{in_one_text, printed_spaces},
};

pub(super) fn render(tree: &Node, options: &Options) -> Rendered {
	let mut r = Renderer {
		w: Writer::new(),
		recent: Vec::new(),
		gap: Gap::None,
		after_name: false,
		after_number: false,
		after_opening: true,
		after_period: false,
		differential: false,
		brackets: 0,
		lone_bar: false,
		in_table: false,
		in_braces: false,
		text_spaces: (false, false),
		one_text: (false, false),
		digits_follow: false,
		spelled_out: HashSet::new(),
		place: Place::default(),
		close_unclosed: options.asciimath.unclosed == Unclosed::Close,
		owed: Debts::default(),
		max_height: options.limits.max_tree_height(),
	};
	r.node(tree, 1);
	r.w.keep_final_point("{::}");
	colons_lost_in_print(tree, sym::COLON).into_iter().for_each(|diagnostic| r.w.diag_full(diagnostic));
	lost_in_print(tree).into_iter().for_each(|diagnostic| r.w.diag_full(diagnostic));
	r.w.finish(Notation::AsciiMath)
}

/// What has to come between the last thing written and the next.
#[derive(Clone, Copy, PartialEq)]
enum Gap {
	None,
	/// A space, if the next thing begins with a letter or a digit.
	Letter,
	/// A space, unless the next thing is a right bracket.
	Any,
}

/// How far a function name written in a row reaches.
#[derive(Clone, Copy, PartialEq)]
enum Reach {
	Nothing,
	/// To brackets that come straight after it: `f` and `g`.
	Brackets,
	/// To whatever comes after it.
	Anything,
}

struct Renderer {
	w: Writer,
	/// The last few symbols written since the last space: where each begins and how long it is.
	recent: Vec<(usize, usize)>,
	gap: Gap,
	/// The last thing written was a name of several letters.
	after_name: bool,
	/// The last thing written was a numeral.
	after_number: bool,
	/// Nothing has been written, or a left bracket was the last thing.
	after_opening: bool,
	/// The last thing written was a full stop.
	after_period: bool,
	/// The letter written next goes with the `d` before it.
	differential: bool,
	/// How many brackets are open.
	brackets: usize,
	/// The single bar in the row is the only bar in the brackets around it.
	lone_bar: bool,
	/// The row written next is a cell of a table, in which a comma begins another cell.
	in_table: bool,
	/// The row written next stands directly between braces.
	in_braces: bool,
	/// Whether the item written next is text that needs a space inside its quotation marks, before it and after it.
	text_spaces: (bool, bool),
	/// Whether the item that comes next is in one text with the one before it, and with the one after it.
	one_text: (bool, bool),
	/// The numeral written next has digits after it that have something over or under them, so that it may be no more than a decimal point.
	digits_follow: bool,
	/// Colons to be written in quotation marks.
	spelled_out: HashSet<NodeId>,
	/// Where the node written next stands, as far as vertical bars care.
	place: Place,
	close_unclosed: bool,
	/// The brackets left out so far.
	owed: Debts,
	max_height: usize,
}

/// True for a letter or a numeral that is one symbol, and that takes nothing after it for an argument. No brackets are needed around it.
fn is_single(node: &Node) -> bool {
	match &node.kind {
		NodeKind::Number(text) => sym::is_plain_number(text),
		NodeKind::Identifier(text) => single_char(text).is_some() && text != "f" && text != "g",
		_ => false,
	}
}

/// True for the letter that makes a differential with a `d` before it.
fn is_differential(node: &Node) -> bool {
	match &node.kind {
		NodeKind::Identifier(text) => matches!(text.as_str(), "x" | "y" | "z" | "t"),
		NodeKind::Scripts { base, .. } => matches!(base.kind, NodeKind::Identifier(_)) && is_differential(base),
		_ => false,
	}
}

fn is_d(node: &Node) -> bool {
	matches!(&node.kind, NodeKind::Identifier(text) if text == "d")
}

/// True if `node` is brackets around a table and nothing else, which AsciiMath has no row of a matrix in.
fn is_table(node: &Node) -> bool {
	matches!(&node.kind, NodeKind::Group { body, .. } if body.only_table().is_some())
}

/// True if AsciiMath takes `rows`, each in brackets, for a matrix, which it does not if there is only one cell.
fn has_rows(rows: &[Vec<Node>], columns: &[Column]) -> bool {
	rows.len() > 1 || columns.len() > 1
}

/// True if `items` need no brackets around them as a part of a fraction.
fn is_plain_part(items: &[Node]) -> bool {
	match items {
		[only] if only.ends_open() => false,
		[d, x] => is_d(d) && is_differential(x) && matches!(x.kind, NodeKind::Identifier(_)),
		[Node { kind: NodeKind::Scripts { base, sup, .. }, .. }] => {
			let primes = sup.as_deref().and_then(Node::row_items).is_some_and(|items| leading_primes(items) > 0);
			is_single(base) && !primes
		}
		[Node { kind: NodeKind::Radical { .. }, .. }] => true,
		[only] => is_single(only),
		_ => false,
	}
}

/// True if `node` is written with `obrace` or `ubrace`, whose scripts go over and under what it makes.
fn ends_in_brace(node: &Node) -> bool {
	let NodeKind::Modified { base, under, over, open: None } = &node.kind else { return false };
	!is_written_with_limits(base, [under.as_deref(), over.as_deref()], None)
		&& over
			.as_deref()
			.or(under.as_deref())
			.and_then(only_sign)
			.is_some_and(|op| matches!(op, sym::BRACE_OVER | sym::BRACE_UNDER))
}

/// True if what is under and over `base` is written as scripts on it.
fn is_written_with_limits(base: &Node, rows: [Option<&Node>; 2], open: Option<Slot>) -> bool {
	let plain = |row: Option<&Node>, slot| row.is_none_or(|row| open == Some(slot) || !is_accent(row));
	(has_limits(base, super::is_limit_name) || ends_in_brace(base))
		&& open != Some(Slot::Base)
		&& plain(rows[0], Slot::Under)
		&& plain(rows[1], Slot::Over)
}

fn is_limits(node: &Node) -> bool {
	match &node.kind {
		NodeKind::Modified { base, under, over, open } => {
			is_written_with_limits(base, [under.as_deref(), over.as_deref()], *open)
		}
		_ => false,
	}
}

/// How a sign that stands alone over or under something is written there, if not as it is written elsewhere.
fn mark_text(op: &str) -> Option<&str> {
	match op {
		sym::ONE_DOT => Some("*"),
		sym::TWO_DOTS => Some("* *"),
		sym::THREE_DOTS => Some("* * *"),
		// `^` would be a superscript.
		sym::HAT => Some("\u{02C6}"),
		sym::TILDE | sym::RING | sym::ARC => None,
		_ => is_mark(op).then_some(op),
	}
}

/// How far `item` reaches, if what comes before it in the row reaches as far as `before`.
fn reach(item: &Node, before: Reach) -> Reach {
	match &item.kind {
		NodeKind::Identifier(text) if text == "f" || text == "g" => match before {
			Reach::Anything => before,
			_ => Reach::Brackets,
		},
		NodeKind::Identifier(text)
			if is_function_name(text) && !has_limits(item, super::is_limit_name) && text != sym::MODULO =>
		{
			Reach::Anything
		}
		NodeKind::Unknown { .. } => Reach::Anything,
		// `sin x^2 y` is all of one piece too.
		NodeKind::Scripts { base, .. } => match reach(base, before) {
			Reach::Nothing => before,
			further => further,
		},
		_ => Reach::Nothing,
	}
}

impl Renderer {
	/// Writes what is owed, since something is about to follow it.
	fn settle(&mut self) {
		for Owed { text, node, part, label } in self.owed.take() {
			if text == "(" { self.open(text, node, part, label) } else { self.close(text, node, part, label) }
		}
	}

	fn space(&mut self, node: NodeId) {
		if !self.w.text.is_empty() && !self.w.text.ends_with(' ') {
			self.w.push(" ", node, Part::Extra, "space");
		}
		self.recent.clear();
		(self.after_number, self.after_period, self.after_name) = (false, false, false);
	}

	/// True if a symbol just written would be cut differently with `text` straight after it.
	fn joins(&self, text: &str) -> bool {
		if self.after_number && text.starts_with(|c: char| c.is_ascii_digit() || c == '.') {
			return true;
		}
		self.recent.iter().any(|&(start, len)| {
			let mut together = self.w.text[start..].to_string();
			together.push_str(text);
			lexer::next(&together, 0).span.end != len
		})
	}

	/// Gets ready to write `text`, which is one symbol.
	fn make_room(&mut self, text: &str, node: NodeId) {
		self.settle();
		let letter = text.starts_with(|c: char| c.is_alphanumeric());
		let name = letter && text.chars().nth(1).is_some_and(char::is_alphabetic);
		let after_letter = self.w.text.ends_with(|c: char| c.is_alphanumeric());
		let due = match self.gap {
			Gap::Any => true,
			Gap::Letter => letter,
			Gap::None => letter && after_letter && (name || self.after_name),
		};
		if std::mem::take(&mut self.differential) && !due {
			// `dx` is the same two letters.
			let start = self.w.text.len() - 1;
			self.recent.retain(|&(at, _)| at != start);
			if !self.joins(text) {
				return;
			}
		}
		if due || self.joins(text) {
			self.space(node);
		}
	}

	/// Notes that `text` has been written, as one symbol, at the end.
	fn wrote(&mut self, text: &str) {
		let end = self.w.text.len();
		let start = end - text.len();
		self.recent.retain(|&(at, _)| at + lexer::LONGEST > end);
		if text.len() <= lexer::LONGEST {
			self.recent.push((start, text.len()));
		}
		self.gap = Gap::None;
		self.after_name = text.len() > 1 && text.chars().all(char::is_alphabetic);
		self.after_number = false;
		self.after_opening = false;
		self.after_period = false;
	}

	fn put(&mut self, text: &str, node: NodeId, part: Part, label: &'static str) {
		self.make_room(text, node);
		self.w.push(text, node, part, label);
		self.wrote(text);
	}

	/// Writes a sign with a space on each side of it.
	fn put_spaced(&mut self, text: &str, node: NodeId, label: &'static str) {
		self.settle();
		if !self.after_opening {
			self.gap = Gap::Any;
		}
		self.put(text, node, Part::Atom, label);
		self.gap = Gap::Any;
	}

	fn open(&mut self, text: &str, node: NodeId, part: Part, label: &'static str) {
		self.put(text, node, part, label);
		self.brackets += 1;
		self.after_opening = true;
	}

	fn close(&mut self, text: &str, node: NodeId, part: Part, label: &'static str) {
		// With nothing but a right bracket after it, what an empty argument is owed is not needed.
		self.owed.forgive_pair("(", ")");
		self.settle();
		self.gap = Gap::None;
		self.put(text, node, part, label);
		self.brackets = self.brackets.saturating_sub(1);
	}

	/// Writes a right bracket, or notes that it is owed.
	fn close_if(&mut self, now: bool, text: &'static str, node: NodeId, part: Part, label: &'static str) {
		if let Some(owed) = self.owed.unless(now || self.close_unclosed, Owed::new(text, node, part, label)) {
			self.close(owed.text, owed.node, owed.part, owed.label);
		}
	}

	fn problem(&mut self, node: &Node, message: String) {
		self.w.diag(DiagnosticCode::NotRepresentable, node.id, message);
	}

	/// Writes `node`, as `write` does, in brackets that print nothing.
	fn kept_together(&mut self, node: &Node, write: impl FnOnce(&mut Self)) {
		self.open("{:", node.id, Part::Extra, "invisible bracket");
		write(self);
		// What is left open at the end leaves this open too.
		let now = self.owed.is_empty();
		self.close_if(now, ":}", node.id, Part::Extra, "invisible bracket");
	}

	fn items(&mut self, row: &Node, height: usize) {
		match row.row_items() {
			Some(items) => self.row(items, height + 1),
			None => self.node(row, height),
		}
	}

	/// Items that brackets are written around.
	fn inside(&mut self, row: &Node, close: &str, height: usize) {
		match row.row_items() {
			// Written as it stands, this would be a matrix.
			Some(items) if are_rows(items, close, &is_table, &is_comma) => self.row_from(items, height + 1, true),
			_ => self.items(row, height),
		}
	}

	fn row(&mut self, items: &[Node], height: usize) {
		self.row_from(items, height, false);
	}

	/// The items of a row that begins at `self.place`. With `apart`, an empty pair of invisible brackets goes first: what follows is then not a matrix. (Around the first item they would not do, as AsciiMath looks for a matrix in those brackets too.)
	fn row_from(&mut self, items: &[Node], height: usize, apart: bool) {
		let mut place = std::mem::take(&mut self.place);
		let lone_bar = std::mem::take(&mut self.lone_bar);
		let in_table = std::mem::take(&mut self.in_table);
		self.spelled_out.extend(colons_to_spell_out(items, std::mem::take(&mut self.in_braces)));
		let mut before = Reach::Nothing;
		if let (true, Some(first)) = (apart, items.first()) {
			self.open("{:", first.id, Part::Extra, "invisible bracket");
			self.close(":}", first.id, Part::Extra, "invisible bracket");
		}
		for (i, item) in items.iter().enumerate() {
			let taken = match &item.kind {
				NodeKind::Fraction { numerator, .. } => {
					before == Reach::Anything
						|| (before == Reach::Brackets && !numerator.row_items().is_some_and(is_plain_part))
				}
				_ => before == Reach::Anything && is_limits(item),
			};
			let prime = matches!(&item.kind, NodeKind::Operator(op) if prime_count(op) > 0);
			let spaces = printed_spaces(items, i);
			self.one_text = in_one_text(items, i);
			let digits_follow = items.get(i + 1).is_some_and(is_modified_numeral);
			self.differential = i > 0 && is_d(&items[i - 1]) && is_differential(item);
			if taken || prime || (in_table && is_comma(item)) {
				self.kept_together(item, |r| {
					(r.text_spaces, r.digits_follow) = (spaces, digits_follow);
					r.node(item, height);
				});
				before = Reach::Nothing;
			} else {
				(self.place, self.lone_bar) = (place, lone_bar);
				(self.text_spaces, self.digits_follow) = (spaces, digits_follow);
				self.node(item, height);
				before = reach(item, before);
			}
			self.differential = false;
			self.lone_bar = false;
			place.pass(item);
		}
		self.place = Place::default();
	}

	fn node(&mut self, node: &Node, height: usize) {
		if height > self.max_height {
			let message = "this part of the tree is nested too deeply and was left out".to_string();
			self.w.diag(DiagnosticCode::NestingTooDeep, node.id, message);
			return;
		}
		let place = std::mem::take(&mut self.place);
		let text_spaces = std::mem::take(&mut self.text_spaces);
		let one_text = std::mem::take(&mut self.one_text);
		let digits_follow = std::mem::take(&mut self.digits_follow);
		let lone_bar = std::mem::take(&mut self.lone_bar);
		if self.after_period && is_modified_numeral(node) {
			// Not a decimal point.
			self.settle();
			self.space(node.id);
		}
		match &node.kind {
			NodeKind::Row(_) => {
				(self.place, self.lone_bar) = (place, lone_bar);
				self.items(node, height);
			}
			NodeKind::Number(text) if let Some((face, plain)) = faces::split_number(text) => {
				self.put(name_for_face(face), node.id, Part::Extra, "typeface symbol");
				self.open("(", node.id, Part::Extra, "left bracket");
				self.number(node, &plain, false);
				self.close(")", node.id, Part::Extra, "right bracket");
			}
			NodeKind::Number(text) => self.number(node, text, digits_follow),
			NodeKind::Identifier(text) if is_function_name(text) => match name_for_function(text) {
				Some(name) => self.put(name, node.id, Part::Atom, "function name"),
				None => self.quote(node.id, text),
			},
			NodeKind::Identifier(text) => match single_char(text) {
				Some(c) if c.is_ascii_alphabetic() => self.put(text, node.id, Part::Atom, "letter"),
				Some(c)
					if name_for_identifier(text).is_none()
						&& let Some((face, plain)) = faces::split(c) =>
				{
					let plain = plain.to_string();
					let letter = name_for_identifier(&plain).unwrap_or(&plain);
					self.put(name_for_face(face), node.id, Part::Extra, "typeface symbol");
					self.open("(", node.id, Part::Extra, "left bracket");
					self.put(letter, node.id, Part::Atom, "letter");
					self.close(")", node.id, Part::Extra, "right bracket");
				}
				Some(c) => match name_for_identifier(text) {
					Some(name) => self.put(name, node.id, Part::Atom, "letter name"),
					// AsciiMath prints any character it has no name for.
					None if c.is_alphabetic() || sym::is_shape(text) || sym::is_currency(text) => {
						self.put(text, node.id, Part::Atom, "letter");
					}
					None => self.problem(node, format!("{text} is not a letter and was left out", text = quote(text))),
				},
				None => self.problem(
					node,
					format!("the multi-letter name {text} is not supported and was left out", text = quote(text)),
				),
			},
			NodeKind::Text(text) if one_text != (false, false) => self.part_of_text(node, text, text_spaces, one_text),
			NodeKind::Text(text) => self.text(node, text, text_spaces),
			NodeKind::Operator(op) if op == sym::SLASH && one_text.0 => {
				self.w.push("/", node.id, Part::Atom, "operator")
			}
			NodeKind::Operator(op) => self.operator(node, op, lone_bar),
			NodeKind::Group { open, body, close } => self.group(node, open, body, close.as_deref(), place, height),
			NodeKind::Fraction { numerator, denominator, closed } => {
				self.fraction(node.id, numerator, denominator.as_deref(), *closed, height);
			}
			NodeKind::Table { rows, columns, .. } if has_rows(rows, columns) => {
				self.open("{:", node.id, Part::Open, "invisible bracket");
				self.table(node, rows, columns, height);
				self.close(":}", node.id, Part::Close, "invisible bracket");
			}
			NodeKind::Table { rows, .. } => {
				let message = "AsciiMath has no table of one cell, and only what is in it was written";
				self.problem(node, message.to_string());
				rows.iter().flatten().for_each(|cell| self.items(cell, height + 1));
			}
			NodeKind::Stack { .. } => {
				// AsciiMath looks for a matrix in invisible brackets too.
				self.open("{:", node.id, Part::Extra, "invisible bracket");
				self.stack(node, height);
				self.close(":}", node.id, Part::Extra, "invisible bracket");
			}
			NodeKind::Radical { index, radicand, closed } => {
				// With nothing after it, the bracket after the index can be left out, and has to be if it would close something in it.
				let mut now = true;
				self.put(if index.is_some() { "root" } else { "sqrt" }, node.id, Part::Open, "root symbol");
				if let Some(index) = index {
					now = *closed || !radicand.is_empty_row() || !index.ends_open();
					self.open("(", node.id, Part::Before(Slot::Index), "left bracket");
					self.inside(index, ")", height + 1);
					self.close_if(now, ")", node.id, Part::After(Slot::Index), "right bracket");
				}
				let nothing = !closed && radicand.is_empty_row();
				if self.close_unclosed || (now && !nothing) {
					self.open("(", node.id, Part::Before(Slot::Radicand), "left bracket");
				} else {
					self.owed.owe(Owed::new("(", node.id, Part::Before(Slot::Radicand), "left bracket"));
				}
				self.inside(radicand, ")", height + 1);
				self.close_if(*closed, ")", node.id, Part::Close, "right bracket");
			}
			NodeKind::Scripts { base, sub, sup, open } => {
				let rows = [sub.as_deref(), sup.as_deref()];
				self.scripts(node.id, base, rows, *open, (place, text_spaces), height);
			}
			NodeKind::Modified { base, under, over, open } => {
				self.modified(node, base, [under, over].map(|row| row.as_deref()), *open, height);
			}
			NodeKind::Unknown { notation: Notation::AsciiMath, text } => {
				self.put(text, node.id, Part::Atom, "unrecognized");
				self.gap = Gap::Letter;
			}
			NodeKind::Unknown { notation, text } => {
				self.problem(
					node,
					format!(
						"{text} was not understood as {notation} and was left out of the AsciiMath",
						text = quote(text)
					),
				);
			}
		}
	}

	fn number(&mut self, node: &Node, text: &str, digits_follow: bool) {
		// Read with something after it, as a point that ends the input is a full stop; at the end, `{::}` is written after it (see `Writer::keep_final_point`).
		let written = lexer::next(&format!("{text}+"), 0);
		let whole = written.kind == Kind::Number && written.span.end == text.len();
		if whole || (digits_follow && text == ".") {
			self.make_room(text, node.id);
			for (i, c) in text.char_indices() {
				let label = if c == '.' { "decimal point" } else { "digit" };
				self.w.push(&text[i..=i], node.id, Part::Char(i as u32), label);
			}
			self.wrote(text);
			self.after_number = true;
		} else if quoted(text) == Quoted::Number && (digits_follow || sym::is_grouped_number(text)) {
			// Without quotation marks, the commas would be commas between numbers.
			self.make_room("\"", node.id);
			self.w.push("\"", node.id, Part::Extra, "quotation mark");
			self.w.push_chars(text, node.id, "digit");
			self.w.push("\"", node.id, Part::Extra, "quotation mark");
			self.wrote_quoted();
		} else {
			let message = format!(
				"the numeral {text} cannot be written in AsciiMath as it stands and was left out",
				text = quote(text)
			);
			self.problem(node, message);
		}
	}

	fn wrote_quoted(&mut self) {
		self.wrote("\"");
		self.recent.clear();
	}

	/// Writes something that is not text in quotation marks: see [`super::quoted`].
	fn quote(&mut self, node: NodeId, text: &str) {
		self.make_room("\"", node);
		self.w.push("\"", node, Part::Extra, "quotation mark");
		self.w.push(text, node, Part::Atom, "quoted sign");
		self.w.push("\"", node, Part::Extra, "quotation mark");
		self.wrote_quoted();
	}

	/// A word that is in one text with what is before it (`goes_on`) or after it (`more`), as those of `"km/h"` are.
	fn part_of_text(&mut self, node: &Node, text: &str, (before, after): (bool, bool), (goes_on, more): (bool, bool)) {
		if !goes_on {
			self.make_room("\"", node.id);
			self.w.push("\"", node.id, Part::Extra, "text mark");
		}
		if before {
			self.w.push(" ", node.id, Part::Extra, "space");
		}
		for (i, c) in text.chars().enumerate() {
			self.w.push_text_char(i, c, &c.to_string(), node.id);
		}
		if after {
			self.w.push(" ", node.id, Part::Extra, "space");
		}
		if !more {
			self.w.push("\"", node.id, Part::Extra, "text mark");
			self.wrote_quoted();
		}
	}

	/// Text goes in quotation marks, with the spaces that print needs around it.
	fn text(&mut self, node: &Node, text: &str, (before, after): (bool, bool)) {
		if quoted(text) != Quoted::Text {
			let message = "AsciiMath prints this as it prints text, and it will not be read as text";
			self.w.diag_full(
				Diagnostic::for_node(DiagnosticCode::AmbiguousSymbol, node.id, message).with_alternatives(&["text"]),
			);
		}
		if before && after && name_for_word(text) {
			self.gap = Gap::Any;
			self.make_room(text, node.id);
			for (i, c) in text.chars().enumerate() {
				self.w.push_text_char(i, c, &c.to_string(), node.id);
			}
			self.wrote(text);
			self.gap = Gap::Any;
			return;
		}
		let marks = [("\"", "\""), ("text(", ")"), ("text[", "]"), ("text{", "}")];
		let Some((open, close)) = marks.into_iter().find(|(_, close)| !text.contains(close)) else {
			self.problem(
				node,
				format!("the text {text} cannot be written in AsciiMath and was left out", text = quote(text)),
			);
			return;
		};
		self.make_room(open, node.id);
		self.w.push(open, node.id, Part::Extra, "text mark");
		if before {
			self.w.push(" ", node.id, Part::Extra, "space");
		}
		for (i, c) in text.chars().enumerate() {
			self.w.push_text_char(i, c, &c.to_string(), node.id);
		}
		if after {
			self.w.push(" ", node.id, Part::Extra, "space");
		}
		self.w.push(close, node.id, Part::Extra, "text mark");
		self.wrote_quoted();
	}

	/// The same for brackets that are printed: around a table and nothing else, they make a matrix of its rows. Those that are not printed, as around the parts of a fraction, would be printed then.
	fn inside_printed(&mut self, row: &Node, close: &str, height: usize) {
		match row.only_table() {
			Some(table @ Node { kind: NodeKind::Table { rows, columns, .. }, .. }) if has_rows(rows, columns) => {
				self.table(table, rows, columns, height + 1);
			}
			_ => self.inside(row, close, height),
		}
	}

	/// The rows of a table, `[a,b],[c,d]`, for the brackets around them to make a matrix. The line after a column is a column of its own, with a bar in every row.
	fn table(&mut self, node: &Node, rows: &[Vec<Node>], columns: &[Column], height: usize) {
		let NodeKind::Table { closed, .. } = &node.kind else { return };
		if !closed && !self.close_unclosed {
			self.problem(node, "AsciiMath has no way to show that this is not finished".to_string());
		}
		let id = node.id;
		let padded = can_be_padded(rows, columns.len());
		if !padded {
			self.problem(
				node,
				"AsciiMath has as many cells in every row, and the rows here are too uneven".to_string(),
			);
		}
		for (i, cells) in rows.iter().enumerate() {
			if i > 0 {
				self.put(",", id, Part::Extra, "comma");
			}
			let width = if padded { columns.len() } else { cells.len().min(columns.len()) };
			for (j, column) in columns[..width].iter().enumerate() {
				let cell = cells.get(j);
				let owner = cell.map_or(id, |cell| cell.id);
				let part = if cell.is_some() { Part::Open } else { Part::Extra };
				if j == 0 {
					self.open("[", owner, part, "left bracket");
				} else {
					self.put(",", owner, part, "column separator");
				}
				self.in_table = true;
				cell.and_then(Node::row_items).into_iter().for_each(|items| self.row(items, height + 2));
				self.in_table = false;
				if column.rule {
					self.put(",", id, Part::Extra, "comma");
					self.put("|", id, Part::Extra, "line between columns");
				}
			}
			self.close("]", id, Part::Extra, "right bracket");
		}
	}

	/// One thing over another, which AsciiMath has as a matrix of two rows: `(n),(k)`, for the brackets around it to make one. A comma in either would begin another column, which reading it back finds.
	fn stack(&mut self, node: &Node, height: usize) {
		let NodeKind::Stack { upper, lower, closed } = &node.kind else { return };
		let id = node.id;
		if !closed && !self.close_unclosed {
			self.problem(node, "AsciiMath has no way to show that this is not finished".to_string());
		}
		self.open("(", id, Part::Before(Slot::Upper), "left bracket");
		self.inside(upper, ")", height + 1);
		self.close(")", id, Part::After(Slot::Upper), "right bracket");
		self.put(",", id, Part::Extra, "comma");
		self.open("(", id, Part::Before(Slot::Lower), "left bracket");
		if let Some(lower) = lower {
			self.inside(lower, ")", height + 1);
		}
		self.close(")", id, Part::Close, "right bracket");
	}

	fn group(&mut self, node: &Node, open: &str, body: &Node, close: Option<&str>, place: Place, height: usize) {
		let items = body.row_items().unwrap_or_default();
		let is_bracket = |sign: &str| sym::is_open_delimiter(sign) || sym::is_close_delimiter(sign);
		self.in_braces = open == "{";
		if is_bar_group(node) {
			// `|` serves if it will be read as it is meant: see `bars`. Otherwise `abs` says what it is.
			let comma = matches!(items.first(), Some(Node { kind: NodeKind::Operator(op), .. }) if op == sym::COMMA);
			let plain = ends_operand(items)
				&& !comma
				&& !place.doubtful()
				&& !(place.in_bars && place.after_operand)
				&& !body.ends_open();
			if plain {
				self.open("|", node.id, Part::Open, "left vertical bar");
				self.place = Place::inside(open);
				self.inside_printed(body, sym::BAR, height + 1);
				self.close("|", node.id, Part::Close, "right vertical bar");
			} else {
				self.put("abs", node.id, Part::Open, "absolute value symbol");
				self.open("(", node.id, Part::Extra, "left bracket");
				self.inside(body, ")", height + 1);
				self.close(")", node.id, Part::Close, "right bracket");
			}
			return;
		}
		// AsciiMath's `|__` and its like are signs and not brackets, so that `1/|__x__|` would have only the first of them under the line.
		let function = match open {
			sym::DOUBLE_BAR => Some(("norm", "norm symbol")),
			sym::OPEN_FLOOR => Some(("floor", "floor symbol")),
			sym::OPEN_CEILING => Some(("ceil", "ceiling symbol")),
			_ => None,
		};
		if let Some((name, label)) =
			function.filter(|_| close.is_none_or(|close| close == sym::closing_delimiter(open)))
		{
			self.put(name, node.id, Part::Open, label);
			self.open("(", node.id, Part::Extra, "left bracket");
			self.inside(body, ")", height + 1);
			match close {
				Some(_) => self.close(")", node.id, Part::Close, "right bracket"),
				None => self.owed.owe(Owed::new(":}", node.id, Part::Extra, "invisible bracket")),
			}
			return;
		}
		if open == "("
			&& close.is_none_or(|close| close == ")")
			&& let Some(stack) = body.only_stack()
		{
			self.open("(", node.id, Part::Open, "left bracket");
			self.stack(stack, height + 2);
			self.close(")", node.id, Part::Close, "right bracket");
			return;
		}
		match open {
			sym::BAR => self.open("|:", node.id, Part::Open, "left bracket"),
			_ if is_bracket(open) => self.open(spelling(open), node.id, Part::Open, "left bracket"),
			_ => self
				.problem(node, format!("the delimiter {open} is not supported and was left out", open = quote(open))),
		}
		if close.is_some() && open != sym::BAR {
			let is_single_bar =
				|node: &Node| matches!(&node.kind, NodeKind::Operator(op) if op == sym::BAR || op == sym::SUCH_THAT);
			let mut count = 0usize;
			body.walk(&mut |n| {
				let paired = matches!(&n.kind, NodeKind::Group { open, close, .. }
					if open == sym::BAR || close.as_deref() == Some(sym::BAR));
				count += usize::from(paired || is_single_bar(n));
			});
			let after = items.iter().position(is_single_bar).and_then(|at| items.get(at + 1));
			let comma = matches!(after, Some(Node { kind: NodeKind::Operator(op), .. }) if op == sym::COMMA);
			self.lone_bar = count == 1 && !comma;
		}
		self.inside_printed(body, close.unwrap_or_default(), height + 1);
		self.lone_bar = false;
		match close {
			Some(sym::BAR) => self.close(":|", node.id, Part::Close, "right bracket"),
			Some("") if body.only_table().is_some() => {
				self.close(":}", node.id, Part::Close, "invisible bracket");
			}
			Some(close) if is_bracket(close) => self.close(spelling(close), node.id, Part::Close, "right bracket"),
			Some(close) => self.problem(
				node,
				format!("the delimiter {close} is not supported and was left out", close = quote(close)),
			),
			// With nothing after it, this is all. Otherwise something has to say where it ends, and `:}` prints nothing.
			None => self.owed.owe(Owed::new(":}", node.id, Part::Extra, "invisible bracket")),
		}
	}

	fn fraction(&mut self, id: NodeId, numerator: &Node, denominator: Option<&Node>, closed: bool, height: usize) {
		self.settle();
		if self.w.text.ends_with(|c: char| c.is_alphanumeric() || c == ')') {
			// `x (a+b)/2` shows that the `x` is not over the line.
			self.gap = Gap::Any;
		}
		if denominator.is_none() && !self.close_unclosed {
			// There is no fraction line yet, and only `frac` can say so.
			self.put("frac", id, Part::Open, "fraction symbol");
			if numerator.is_empty_row() {
				self.owed.owe(Owed::new("(", id, Part::Before(Slot::Numerator), "left bracket"));
				self.owed.owe(Owed::new(")", id, Part::After(Slot::Numerator), "right bracket"));
			} else {
				self.open("(", id, Part::Before(Slot::Numerator), "left bracket");
				self.inside(numerator, ")", height + 1);
				self.close_if(!numerator.ends_open(), ")", id, Part::After(Slot::Numerator), "right bracket");
			}
			self.owed.owe(Owed::new("(", id, Part::Before(Slot::Denominator), "left bracket"));
			self.owed.owe(Owed::new(")", id, Part::Close, "right bracket"));
			return;
		}
		if numerator.row_items().is_some_and(is_plain_part) {
			self.items(numerator, height + 1);
		} else {
			self.open("(", id, Part::Open, "left bracket");
			self.inside(numerator, ")", height + 1);
			self.close(")", id, Part::After(Slot::Numerator), "right bracket");
		}
		self.put("/", id, Part::Before(Slot::Denominator), "fraction line");
		match denominator {
			Some(row) if closed && row.row_items().is_some_and(is_plain_part) => self.items(row, height + 1),
			Some(row) if !closed && !self.close_unclosed && row.is_empty_row() => {
				self.owed.owe(Owed::new("(", id, Part::Before(Slot::Denominator), "left bracket"));
				self.owed.owe(Owed::new(")", id, Part::Close, "right bracket"));
			}
			Some(row) => {
				self.open("(", id, Part::Before(Slot::Denominator), "left bracket");
				self.inside(row, ")", height + 1);
				self.close_if(closed, ")", id, Part::Close, "right bracket");
			}
			None => {
				self.open("(", id, Part::Before(Slot::Denominator), "left bracket");
				self.close(")", id, Part::Close, "right bracket");
			}
		}
		if self.owed.is_empty() {
			self.gap = Gap::Letter;
		}
	}

	fn scripts(
		&mut self,
		id: NodeId,
		base: &Node,
		[sub, sup]: [Option<&Node>; 2],
		open: Option<Slot>,
		(place, text_spaces): (Place, (bool, bool)),
		height: usize,
	) {
		let sup_items = sup.and_then(Node::row_items).unwrap_or(&[]);
		let primed = leading_primes(sup_items) > 0;
		// What a script can follow is one letter, one sign, or one thing in brackets.
		let apart = match &base.kind {
			NodeKind::Row(_) | NodeKind::Scripts { .. } | NodeKind::Fraction { .. } | NodeKind::Stack { .. } => true,
			NodeKind::Operator(op) if prime_count(op) > 0 => true,
			NodeKind::Modified { .. } => is_limits(base) || ends_in_brace(base),
			_ => has_limits(base, super::is_limit_name) && (sub.is_some() || !primed),
		};
		if apart {
			self.differential = false;
			self.kept_together(base, |r| r.node(base, height + 1));
		} else if matches!(&base.kind, NodeKind::Operator(op) if op == sym::BAR) && place.fits_single_bar() && !primed {
			// "Evaluated at".
			self.put("|", base.id, Part::Atom, "vertical bar");
		} else {
			self.place = place;
			self.text_spaces = (text_spaces.0, false);
			self.node(base, height + 1);
		}
		self.gap = Gap::None;
		// Primes that begin the superscript are written `'`, and a `^` after them adds to the same superscript. An open script is written with its bracket even if there is nothing in it but primes.
		let open = open.filter(|_| !self.close_unclosed);
		let primes = match leading_primes(sup_items) {
			all if all == sup_items.len() && open == Some(Slot::Superscript) => 0,
			primes => primes,
		};
		let sub = sub.and_then(Node::row_items).map(|items| (Slot::Subscript, items));
		let rest = sup.is_some().then_some((Slot::Superscript, &sup_items[primes..]));
		let rest = rest.filter(|(_, items)| primes == 0 || !items.is_empty());
		// What follows an open script is part of it, so it goes last.
		let sub_last = open == Some(Slot::Subscript);
		if let (Some((slot, items)), false) = (sub, sub_last) {
			self.script(slot, items, true, id, height);
		}
		for prime in &sup_items[..primes] {
			let NodeKind::Operator(op) = &prime.kind else { continue };
			for _ in 0..prime_count(op) {
				self.gap = Gap::None;
				self.put("'", prime.id, Part::Atom, "prime");
			}
		}
		if let Some((slot, items)) = rest {
			self.script(slot, items, open != Some(slot), id, height);
		}
		if let (Some((slot, items)), true) = (sub, sub_last) {
			self.script(slot, items, false, id, height);
		}
		if self.owed.is_empty() && self.gap == Gap::None {
			self.gap = Gap::Letter;
		}
	}

	fn script(&mut self, slot: Slot, items: &[Node], closed: bool, id: NodeId, height: usize) {
		let (mark, label) = match slot {
			Slot::Subscript | Slot::Under => ("_", "subscript mark"),
			_ => ("^", "superscript mark"),
		};
		self.settle();
		self.gap = Gap::None;
		self.put(mark, id, Part::Before(slot), label);
		if let [only] = items
			&& is_single(only)
			&& closed
		{
			self.node(only, height + 2);
			self.gap = Gap::Letter;
			return;
		}
		self.open("(", id, Part::Extra, "left bracket");
		self.row_from(items, height + 2, are_rows(items, ")", &is_table, &is_comma));
		self.close_if(closed, ")", id, Part::After(slot), "right bracket");
	}

	fn modified(&mut self, node: &Node, base: &Node, rows: [Option<&Node>; 2], open: Option<Slot>, height: usize) {
		let open = open.filter(|_| !self.close_unclosed);
		let [under, over] = rows;
		if is_written_with_limits(base, rows, open) {
			self.node(base, height + 1);
			let items = |row: Option<&Node>| row.and_then(Node::row_items).map(<[Node]>::to_vec);
			let under = items(under).map(|items| (Slot::Under, items));
			let over = items(over).map(|items| (Slot::Over, items));
			let order = if open == Some(Slot::Under) { [over, under] } else { [under, over] };
			for (slot, items) in order.into_iter().flatten() {
				self.script(slot, &items, open != Some(slot), node.id, height);
			}
			if self.owed.is_empty() && self.gap == Gap::None {
				self.gap = Gap::Letter;
			}
			return;
		}
		// Otherwise each is a symbol around the rest, and one that is open has to be the innermost.
		let mut symbols: Vec<(Slot, &Node)> = Vec::new();
		symbols.extend(over.map(|row| (Slot::Over, row)));
		symbols.extend(under.map(|row| (Slot::Under, row)));
		let mut closing = Vec::new();
		for (at, &(slot, row)) in symbols.iter().enumerate() {
			let inner = at + 1 == symbols.len();
			let closed = !(inner && open == Some(Slot::Base));
			let marks = row.row_items().unwrap_or_default();
			let accent = match (bars(row), only_sign(row)) {
				_ if open == Some(slot) => None,
				(Some(_), _) => name_for_accent(slot, sym::MACRON),
				(None, Some(sign)) => name_for_accent(slot, sign),
				_ => None,
			};
			if let Some(name) = accent {
				for mark in marks {
					self.put(name, mark.id, Part::Atom, "accent symbol");
					self.open("(", mark.id, Part::Extra, "left bracket");
					closing.push((mark.id, Part::Extra, closed));
				}
				continue;
			}
			self.put(if slot == Slot::Over { "overset" } else { "underset" }, node.id, Part::Open, "symbol");
			self.open("(", node.id, Part::Before(slot), "left bracket");
			match marks {
				[Node { id, kind: NodeKind::Operator(op) }] if mark_text(op).is_some() => {
					self.put(mark_text(op).unwrap_or_default(), *id, Part::Atom, "operator");
				}
				_ => self.row_from(marks, height + 2, are_rows(marks, ")", &is_table, &is_comma)),
			}
			self.close_if(open != Some(slot), ")", node.id, Part::After(slot), "right bracket");
			if open == Some(slot) && base.is_empty_row() {
				self.owed.owe(Owed::new("(", node.id, Part::Before(Slot::Base), "left bracket"));
				self.owed.owe(Owed::new(")", node.id, Part::Close, "right bracket"));
				continue;
			}
			self.open("(", node.id, Part::Before(Slot::Base), "left bracket");
			closing.push((node.id, Part::Close, closed));
		}
		if !base.is_empty_row() {
			let alone = std::slice::from_ref(base);
			self.row_from(base.row_items().unwrap_or(alone), height + 1, {
				are_rows(base.row_items().unwrap_or(alone), ")", &is_table, &is_comma)
			});
		}
		for (id, part, closed) in closing.into_iter().rev() {
			self.close_if(closed, ")", id, part, "right bracket");
		}
	}

	fn operator(&mut self, node: &Node, op: &str, lone_bar: bool) {
		let id = node.id;
		match op {
			sym::MINUS => self.put("-", id, Part::Atom, "operator"),
			sym::BLANK => self.quote(id, "___"),
			// A plain `|` could be read as one of a pair.
			sym::BAR | sym::SUCH_THAT if lone_bar => self.put_spaced("|", id, "vertical bar"),
			sym::BAR | sym::SUCH_THAT => self.put_spaced(":|:", id, "vertical bar"),
			sym::COLON if self.spelled_out.contains(&id) => self.quote(id, op),
			sym::COLON | sym::RATIO => self.put(":", id, Part::Atom, "operator"),
			sym::PROPORTION => self.put("::", id, Part::Atom, "operator"),
			")" | "]" | "}" if self.brackets == 0 => {
				self.settle();
				self.gap = Gap::None;
				self.put(op, id, Part::Atom, "right bracket");
			}
			// It would open or close something.
			"(" | "[" | "{" | ")" | "]" | "}" => self.quote(id, op),
			// Outside quotation marks an en dash could be a minus sign.
			sym::DASH | sym::EM_DASH => self.quote(id, op),
			sym::HYPHEN => self.quote(id, "-"),
			"+" | "=" | "!" | "%" | "&" | "," | ";" | "?" => self.put(op, id, Part::Atom, "operator"),
			sym::PERIOD => {
				self.put(op, id, Part::Atom, "operator");
				self.after_period = true;
			}
			_ if prime_count(op) > 0 => {
				for _ in 0..prime_count(op) {
					self.put("'", id, Part::Atom, "prime");
				}
			}
			_ => {
				let class = operator_class(op);
				let joins_two =
					matches!(class, OperatorClass::Sign | OperatorClass::Operation | OperatorClass::Comparison);
				match name_for_operator(sym::ordinary_length(op)) {
					Some(name) => {
						let letters = name.bytes().any(|b| b.is_ascii_alphabetic());
						let spaced = letters || sym::is_arrow(op) || op == sym::AND || op == sym::DIVIDE;
						if joins_two && spaced {
							self.put_spaced(name, id, "operator");
						} else {
							self.put(name, id, Part::Atom, "operator");
						}
					}
					// AsciiMath prints any character it has no name for.
					None if !matches!(class, OperatorClass::Other | OperatorClass::Invisible) => {
						self.put(op, id, Part::Atom, "operator");
					}
					None if class == OperatorClass::Invisible => {}
					None => {
						self.problem(node, format!("the sign {op} is not supported and was left out", op = quote(op)))
					}
				}
			}
		}
	}
}

/// True for a word that AsciiMath has a symbol for, which prints it with a space on each side.
/// How a bracket is written: the angle brackets as `(:` and `:)`, those of a floor and a ceiling as `|__ __|` and `|~ ~|`, and the others as themselves.
fn spelling(bracket: &str) -> &str {
	match bracket {
		sym::OPEN_ANGLE => "(:",
		sym::CLOSE_ANGLE => ":)",
		sym::OPEN_FLOOR => "|__",
		sym::CLOSE_FLOOR => "__|",
		sym::OPEN_CEILING => "|~",
		sym::CLOSE_CEILING => "~|",
		_ => bracket,
	}
}

fn name_for_word(text: &str) -> bool {
	matches!(lexer::next(text, 0), lexer::Token { kind: Kind::Symbol(Symbol::Word(_)), span } if span.end == text.len())
		&& !text.contains(is_blank)
}
