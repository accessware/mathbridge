//! Tree to UnicodeMath.
//!
//! The output is what a person types into Word: `x^2`, `(a+b)/2`, `√(x+1)`, `∑_(k=1)^n a_k`. Letters are written plainly, as Word italicises them itself, a minus sign as `-`, and a function name with a space before its argument, not U+2061.
//!
//! Two things take care. An operand runs on until a sign or a space, so a space is written after a script, a root, or a fraction that something follows: `x^2 y` and not `x^2y`. And brackets that are all there is of the part of a fraction, a script, or a root are not printed, so the brackets that are printed there are written twice: `((a+b))/2`.

use super::{BRACKETS_OVER_UNDER, CASES, EQUATION_ARRAY, MATRIX, OVER_MARKS, UNDER_MARKS, has_limits, lexer};
use crate::{
	Notation, Options, Rendered, Unclosed,
	bars::lost_in_print,
	diag::{DiagnosticCode, quote},
	map::Part,
	modified::{bars, is_accent, only_sign},
	sink::{Debts, Owed, Writer},
	symbols::{
		self as sym, FUNCTION_NAMES, OperatorClass, is_degree, is_function_name, is_large_operator, leading_primes,
		operator_class, prime_count, single_char,
	},
	tree::{Align, Column, Node, NodeId, NodeKind, Slot, are_aligned_equations},
	words::{in_one_text, printed_spaces},
};

pub(super) fn render(tree: &Node, options: &Options) -> Rendered {
	let mut r = Renderer {
		w: Writer::new(),
		reach: false,
		after_function: false,
		after_script: false,
		text_spaces: (false, false),
		one_text: (false, false),
		close_unclosed: options.unicodemath.unclosed == Unclosed::Close,
		owed: Debts::default(),
		max_height: options.limits.max_tree_height(),
		last: match &tree.kind {
			NodeKind::Row(items) => items.last().map_or(tree.id, |item| item.id),
			_ => tree.id,
		},
	};
	r.node(tree, 1);
	r.w.keep_final_point("〖〗");
	lost_in_print(tree).into_iter().for_each(|diagnostic| r.w.diag_full(diagnostic));
	r.w.finish(Notation::UnicodeMath)
}

struct Renderer {
	w: Writer,
	/// The last thing in the expression. A full stop straight after a digit is one only there; anywhere else it would be a decimal point.
	last: NodeId,
	/// What was written last ends in an operand that a factor written straight after it would join: a script, a root, or the denominator of a fraction. A space has to come between.
	reach: bool,
	/// What was written last is a function name, with any scripts it has.
	after_function: bool,
	/// A script was the last thing written: what follows it is not the argument of a function name it is on, and needs a space.
	after_script: bool,
	/// Whether the item written next is text that needs a space inside its quotation marks, before it and after it.
	text_spaces: (bool, bool),
	/// Whether the item that comes next is in one text with the one before it, and with the one after it.
	one_text: (bool, bool),
	close_unclosed: bool,
	/// The right brackets left out so far.
	owed: Debts,
	max_height: usize,
}

/// Which part of a structure a row is, for how it can be written bare.
#[derive(Clone, Copy, PartialEq)]
enum Place {
	Numerator,
	/// The denominator of a fraction, a root's radicand, or what a mark such as `¯` is over.
	Operand,
	/// A script, or what is under or over something.
	Script,
	/// What a mark written before it, such as `¯`, is over. Like a script, it takes no scripts of its own.
	Prefixed,
}

/// True if `node` is a function name, or one with scripts.
fn is_function(node: &Node) -> bool {
	match &node.kind {
		NodeKind::Identifier(name) => is_function_name(name),
		NodeKind::Scripts { base, .. } | NodeKind::Modified { base, .. } => is_function(base),
		_ => false,
	}
}

/// The combining mark for a sign over or under something, if it has one.
fn combining(sign: &str, over: bool) -> Option<char> {
	let marks = if over { OVER_MARKS } else { UNDER_MARKS };
	marks.iter().find(|(_, other)| *other == sign).map(|&(mark, _)| mark)
}

/// The prefix that puts `sign` over or under what follows it.
fn prefix(sign: &str, over: bool) -> Option<char> {
	if sign == sym::MACRON {
		return Some(if over { '\u{00AF}' } else { '\u{2581}' });
	}
	BRACKETS_OVER_UNDER.iter().find(|(_, other, o)| *other == sign && *o == over).map(|&(c, ..)| c)
}

/// How `node`, an item with something over or under it, is written.
enum Marked<'a> {
	/// A combining mark after it.
	Combining(char),
	/// A prefix before it, as many times as there are bars.
	Prefix(char, usize),
	/// Limits or labels, after a `_`, `^`, `┬`, or `┴`.
	Limits,
	/// Something the note has no way of writing.
	None(&'a str),
}

fn marked(row: &Node, over: bool) -> Marked<'_> {
	if !is_accent(row) {
		return Marked::Limits;
	}
	if let Some(count) = bars(row) {
		return Marked::Prefix(if over { '\u{00AF}' } else { '\u{2581}' }, count);
	}
	let sign = only_sign(row).unwrap_or_default();
	if let Some(c) = prefix(sign, over) {
		return Marked::Prefix(c, 1);
	}
	match combining(sign, over) {
		Some(c) => Marked::Combining(c),
		None => Marked::None(sign),
	}
}

/// True for marks that are all combining ones, written after the base.
fn only_combining(node: &Node) -> bool {
	match &node.kind {
		NodeKind::Modified { under, over, .. } => [(under, false), (over, true)].into_iter().all(|(row, is_over)| {
			row.as_deref().is_none_or(|row| matches!(marked(row, is_over), Marked::Combining(_)))
		}),
		_ => false,
	}
}

/// True for limits or labels, written with `┬`, `┴`, `_`, or `^`.
fn has_limits_written(node: &Node) -> bool {
	match &node.kind {
		NodeKind::Modified { under, over, .. } => {
			[under, over].into_iter().any(|row| row.as_deref().is_some_and(|row| !is_accent(row)))
		}
		_ => false,
	}
}

/// True for a node with a mark that is written before it, such as `¯`.
fn has_prefix(node: &Node) -> bool {
	match &node.kind {
		NodeKind::Modified { under, over, .. } => [(under, false), (over, true)]
			.into_iter()
			.any(|(row, is_over)| row.as_deref().is_some_and(|row| matches!(marked(row, is_over), Marked::Prefix(..)))),
		_ => false,
	}
}

/// True for a node that is written as one factor, with nothing after it that a factor written next would join.
fn is_closed_factor(node: &Node) -> bool {
	match &node.kind {
		NodeKind::Identifier(name) => !is_function_name(name),
		NodeKind::Number(_) | NodeKind::Text(_) | NodeKind::Group { .. } | NodeKind::Table { .. } => true,
		NodeKind::Modified { base, under, over, open: None } => {
			let rows = [(under.as_deref(), false), (over.as_deref(), true)];
			rows.iter().all(|(row, over)| row.is_none_or(|row| matches!(marked(row, *over), Marked::Combining(_))))
				&& is_closed_factor(base)
		}
		NodeKind::Operator(op) => sym::is_sign_identifier(op),
		_ => false,
	}
}

/// True for a node that ends in an operand that would take more factors.
fn reaches(node: &Node) -> bool {
	!is_closed_factor(node)
}

/// True if `items` can be written as one operand, side by side, with no brackets: in `place`, they then are what is read there.
fn is_bare(items: &[Node], place: Place) -> bool {
	if items.is_empty() {
		return false;
	}
	// Brackets that are all there is would be taken off.
	if let [Node { kind: NodeKind::Group { open, close, .. }, .. }] = items
		&& open == "("
		&& close.as_deref().is_none_or(|close| close == ")")
	{
		return false;
	}
	if place == Place::Numerator
		&& matches!(items, [Node { kind: NodeKind::Fraction { .. } | NodeKind::Stack { .. }, .. }])
	{
		return true;
	}
	let mut start = 0;
	if place == Place::Script {
		start = items
			.iter()
			.take_while(|item| {
				matches!(&item.kind, NodeKind::Operator(op) if operator_class(op) == OperatorClass::Sign || op == sym::ASTERISK)
			})
			.count();
		if start == items.len() {
			return true;
		}
	}
	let rest = &items[start..];
	let factor = |node: &Node| match &node.kind {
		NodeKind::Identifier(name) => !is_function_name(name),
		NodeKind::Number(_) | NodeKind::Text(_) | NodeKind::Group { .. } => true,
		// In a script, what follows `√x` or `¯x` would be on the x.
		NodeKind::Radical { .. } => place != Place::Script,
		// Limits would go on what has the factor, and a prefix take the next script. A sum is not a factor: it begins an element of its own.
		NodeKind::Modified { base, .. } if matches!(base.kind, NodeKind::Operator(_)) => false,
		NodeKind::Modified { open: None, .. } => match place {
			Place::Script => only_combining(node),
			Place::Prefixed => !has_limits_written(node),
			_ => true,
		},
		// Scripts on a sign are not an operand either, as the sign is not: `…^0/0` has nothing over its fraction line.
		NodeKind::Scripts { open: None, base, .. } => {
			!matches!(place, Place::Script | Place::Prefixed)
				&& !is_function(base)
				&& !matches!(&base.kind, NodeKind::Operator(op) if !sym::is_sign_identifier(op))
		}
		NodeKind::Operator(op) => sym::is_sign_identifier(op),
		_ => false,
	};
	rest.iter().enumerate().all(|(i, item)| {
		let last = i + 1 == rest.len();
		let postfix = |node: &Node| matches!(&node.kind, NodeKind::Operator(op) if op == sym::FACTORIAL);
		if postfix(item) {
			// A script ends before `!`, which goes on what the script is on.
			return i > 0 && !matches!(place, Place::Script | Place::Prefixed);
		}
		let next_postfix = rest.get(i + 1).is_some_and(postfix);
		let numbers = matches!(item.kind, NodeKind::Number(_))
			&& matches!(rest.get(i + 1).map(|n| &n.kind), Some(NodeKind::Number(_)));
		factor(item) && !numbers && (last || next_postfix || !reaches(item))
	})
}

/// True if a factor begins with `c`.
fn begins_factor(c: char) -> bool {
	c.is_alphanumeric()
		|| matches!(
			c,
			'(' | '['
				| '{'
				| '|'
				| '\u{2016}'
				| '"'
				| '\u{221A}'
				| '\u{221B}'
				| '\u{221C}'
				| '\u{00AF}'
				| '\u{2581}'
				| '\u{3016}'
		)
		|| super::table(c).is_some()
		|| BRACKETS_OVER_UNDER.iter().any(|(other, ..)| *other == c)
		|| sym::is_sign_identifier(&c.to_string())
}

/// True if `c`, written last, ends a factor, which a script or a fraction line written next would take.
fn ends_factor(c: char) -> bool {
	c.is_alphanumeric()
		|| matches!(c, ')' | ']' | '}' | '|' | '\u{2016}' | '"' | '\'' | '!' | '\u{3017}' | '\u{200B}')
		|| super::is_combining(c)
		|| sym::is_sign_identifier(&c.to_string())
}

impl Renderer {
	fn last_char(&self) -> Option<char> {
		self.w.text.chars().next_back()
	}

	/// Writes what is owed, since something is about to follow it.
	fn settle(&mut self) {
		for Owed { text, node, part, label } in self.owed.take() {
			self.w.push(text, node, part, label);
			self.reach = false;
		}
	}

	fn space(&mut self, node: NodeId) {
		if self.last_char().is_some_and(|c| c != ' ') {
			self.w.push(" ", node, Part::Extra, "space");
		}
	}

	fn put(&mut self, text: &str, node: NodeId, part: Part, label: &'static str) {
		self.settle();
		let Some(first) = text.chars().next() else { return };
		if let Some(last) = self.last_char() {
			let joins =
				self.reach && begins_factor(first) && !(self.after_function && !self.after_script && first == '(');
			// `/` before a sign puts a stroke through it.
			let negates = last == '/' && sym::negated(sym::canonical_operator(&first.to_string())).is_some();
			// And a bracket after `□` or `■` would make a box or a matrix.
			let structure = first == '(' && (super::unsupported(last).is_some() || super::table(last).is_some());
			// `(` then a script mark begins `(_2^4)He`, scripts on the left.
			let prescript = last == '(' && matches!(first, '_' | '^');
			if joins || negates || structure || prescript {
				self.space(node);
			}
		}
		self.w.push(text, node, part, label);
		self.reach = false;
		self.after_function = false;
		self.after_script = false;
	}

	/// Writes a sign, escaped if it would make a shorthand with the one before it, or be read as something else alone.
	fn sign(&mut self, text: &str, node: NodeId, label: &'static str) {
		let first = text.chars().next().unwrap_or(' ');
		let shorthand = self.last_char().is_some_and(|last| lexer::is_shorthand(last, first));
		let ratio = first == ':' && self.last_char() == Some(' ');
		if shorthand || ratio {
			self.put(&format!("\\{text}"), node, Part::Atom, label);
		} else {
			self.put(text, node, Part::Atom, label);
		}
	}

	fn problem(&mut self, node: &Node, message: String) {
		self.w.diag(DiagnosticCode::NotRepresentable, node.id, message);
	}

	fn items(&mut self, row: &Node, height: usize) {
		match row.row_items() {
			Some(items) => self.row(items, height + 1),
			None => self.node(row, height),
		}
	}

	fn row(&mut self, items: &[Node], height: usize) {
		for (i, item) in items.iter().enumerate() {
			self.text_spaces = printed_spaces(items, i);
			self.one_text = in_one_text(items, i);
			let scripts_on_nothing = matches!(&item.kind, NodeKind::Scripts { base, .. } if base.is_empty_row());
			let fraction = matches!(item.kind, NodeKind::Fraction { .. } | NodeKind::Stack { .. });
			// A fraction line or a script would take what is before it. And scripts right after a sign are on the sign.
			let after_sign = i > 0 && matches!(items[i - 1].kind, NodeKind::Operator(_));
			// `.5` after a script would be part of it.
			if matches!(&item.kind, NodeKind::Number(n) if n.starts_with('.'))
				&& i > 0
				&& matches!(items[i - 1].kind, NodeKind::Scripts { .. })
			{
				self.space(item.id);
			}
			// A comma or a full stop after a script, with something after it, would be part of the script: `a_i,j`.
			if matches!(&item.kind, NodeKind::Operator(op) if op == "," || op == ".")
				&& i > 0
				&& i + 1 < items.len()
				&& matches!(items[i - 1].kind, NodeKind::Scripts { .. })
			{
				self.space(item.id);
			}
			if matches!(&item.kind, NodeKind::Operator(op) if op == sym::PERIOD)
				&& item.id != self.last
				&& self.last_char().is_some_and(|c| c.is_ascii_digit())
			{
				self.space(item.id);
			}
			// A comma between digits would join two numbers into one.
			let joins = |n: &str| n.bytes().take_while(u8::is_ascii_digit).count() == 3;
			if matches!(&item.kind, NodeKind::Number(n) if joins(n)) && self.w.text.ends_with(',') {
				let before = self.w.text[..self.w.text.len() - 1].chars().next_back();
				if before.is_some_and(|c| c.is_ascii_digit()) {
					self.space(item.id);
				}
			}
			if (fraction || scripts_on_nothing) && !self.after_function && self.last_char().is_some_and(ends_factor)
				|| (scripts_on_nothing && after_sign)
			{
				self.space(item.id);
			}
			// A factorial sign is read as part of the operand before it, which is the denominator: `1/2!` is a half of two factorial.
			let factorial_after =
				matches!(items.get(i + 1), Some(Node { kind: NodeKind::Operator(op), .. }) if op == sym::FACTORIAL);
			if fraction && (self.after_function || factorial_after) {
				// What a function applies to is all one operand with it, so a fraction after it goes in brackets that are not printed. So does a fraction that a factorial is on.
				self.put("\u{3016}", item.id, Part::Extra, "left grouping bracket");
				self.node(item, height);
				self.put("\u{3017}", item.id, Part::Extra, "right grouping bracket");
				continue;
			}
			self.node(item, height);
		}
	}

	fn node(&mut self, node: &Node, height: usize) {
		if height > self.max_height {
			let message = "this part of the tree is nested too deeply and was left out".to_string();
			self.w.diag(DiagnosticCode::NestingTooDeep, node.id, message);
			return;
		}
		let text_spaces = std::mem::take(&mut self.text_spaces);
		let one_text = std::mem::take(&mut self.one_text);
		match &node.kind {
			NodeKind::Row(_) => self.items(node, height),
			NodeKind::Number(text) => {
				if self.last_char().is_some_and(|c| c.is_ascii_digit() || c == '.') {
					self.space(node.id);
				}
				self.settle();
				// By character, as every notation counts them: a digit in a face, as in `𝟐`, takes four bytes.
				for (i, c) in text.chars().enumerate() {
					let label = if c == '.' { "decimal point" } else { "digit" };
					self.put(&c.to_string(), node.id, Part::Char(i as u32), label);
				}
			}
			NodeKind::Identifier(name) if is_function_name(name) => {
				if self.last_char().is_some_and(|c| c.is_ascii_alphabetic()) {
					self.space(node.id);
				}
				self.put(name, node.id, Part::Atom, "function name");
				self.reach = true;
				self.after_function = true;
			}
			NodeKind::Identifier(name) => match single_char(name) {
				Some(c) => self.letter(c, node),
				None => {
					// A name of several letters that is no function name is read back as letters.
					for c in name.chars() {
						self.letter(c, node);
					}
				}
			},
			NodeKind::Text(text) => self.text(node, text, text_spaces, one_text),
			NodeKind::Operator(op) if op == sym::SLASH && one_text.0 => {
				self.w.push("/", node.id, Part::Atom, "operator")
			}
			NodeKind::Operator(op) => self.operator(node, op),
			NodeKind::Group { open, body, close } => {
				// Bars around what does not end an operand, such as a function name, would not be paired; `├` and `┤` say which is which.
				let items = body.row_items().unwrap_or(std::slice::from_ref(body.as_ref()));
				let bars = matches!(open.as_str(), sym::BAR | sym::DOUBLE_BAR) && close.is_some();
				let explicit = bars && !crate::bars::ends_operand(items);
				if close.as_deref() == Some("")
					&& let Some(Node { kind: NodeKind::Table { rows, columns, .. }, .. }) = body.only_table()
				{
					// Cases, or any other table with only a left delimiter.
					if open == "{" && columns.iter().all(|column| *column == Column::new(Align::Left)) {
						self.table(CASES, rows, true, node.id, height + 2);
						return;
					}
					self.put(open, node.id, Part::Open, "left bracket");
					self.items(body, height + 1);
					self.put("\u{2524}", node.id, Part::Close, "right bracket mark");
					return;
				}
				if explicit {
					self.put("\u{251C}", node.id, Part::Extra, "left bracket mark");
				}
				self.put(open, node.id, Part::Open, "left bracket");
				self.items(body, height + 1);
				if let Some(close) = close {
					if explicit {
						self.put("\u{2524}", node.id, Part::Extra, "right bracket mark");
					}
					self.put(close, node.id, Part::Close, "right bracket");
				}
			}
			NodeKind::Fraction { numerator, denominator, closed }
			| NodeKind::Stack { upper: numerator, lower: denominator, closed } => {
				let line = matches!(node.kind, NodeKind::Fraction { .. });
				let (first, second) =
					if line { (Slot::Numerator, Slot::Denominator) } else { (Slot::Upper, Slot::Lower) };
				let (mark, label) = if line { ("/", "fraction line") } else { ("\u{A6}", "stack mark") };
				self.part(numerator, Place::Numerator, true, node.id, [Part::Open, Part::After(first)], height);
				self.put(mark, node.id, Part::Before(second), label);
				if let Some(denominator) = denominator {
					let parts = [Part::Before(second), Part::Close];
					self.part(denominator, Place::Operand, *closed, node.id, parts, height);
				} else if self.close_unclosed {
					// No denominator yet, which closed is an empty one, as an empty denominator is written.
					self.put("(", node.id, Part::Before(second), "left parenthesis");
					self.put(")", node.id, Part::Close, "right parenthesis");
				}
				self.reach = true;
			}
			NodeKind::Table { rows, columns, closed } => {
				if columns.iter().any(|column| column.rule) {
					let message = "UnicodeMath has no lines between the columns of a matrix; they were left out";
					self.problem(node, message.to_string());
				}
				let sign = if are_aligned_equations(columns) { EQUATION_ARRAY } else { MATRIX };
				self.table(sign, rows, *closed, node.id, height);
			}
			NodeKind::Radical { index, radicand, closed } => {
				let digit = index.as_deref().and_then(Node::row_items).and_then(|items| match items {
					[Node { kind: NodeKind::Number(n), .. }] if n == "3" || n == "4" => Some(n.as_str()),
					_ => None,
				});
				match (index, digit) {
					(_, Some(digit)) => {
						let sign = if digit == "3" { "\u{221B}" } else { "\u{221C}" };
						self.put(sign, node.id, Part::Open, "root sign");
					}
					(Some(index), None) => {
						self.put("\u{221A}(", node.id, Part::Open, "root sign");
						self.items(index, height + 1);
						self.put("&", node.id, Part::After(Slot::Index), "index mark");
						self.items(radicand, height + 1);
						self.close_bracket(*closed, node.id, Part::Close);
						return;
					}
					(None, None) => self.put("\u{221A}", node.id, Part::Open, "root sign"),
				}
				self.part(
					radicand,
					Place::Prefixed,
					*closed,
					node.id,
					[Part::Before(Slot::Radicand), Part::Close],
					height,
				);
				self.reach = true;
			}
			NodeKind::Scripts { base, sub, sup, open } => self.scripts(node, base, [sub, sup], *open, height),
			NodeKind::Modified { base, under, over, open } => {
				self.modified(node, base, [under.as_deref(), over.as_deref()], *open, height)
			}
			NodeKind::Unknown { notation: Notation::UnicodeMath, text } => {
				self.put(text, node.id, Part::Atom, "unrecognized");
				self.reach = true;
			}
			NodeKind::Unknown { notation, text } => {
				self.problem(
					node,
					format!(
						"{text} was not understood as {notation} and was left out of the UnicodeMath",
						text = quote(text)
					),
				);
			}
		}
	}

	/// The table that `sign` begins, which is `id`.
	fn table(&mut self, sign: char, rows: &[Vec<Node>], closed: bool, id: NodeId, height: usize) {
		self.put(&format!("{sign}("), id, Part::Open, "table sign");
		for (i, cells) in rows.iter().enumerate() {
			for (j, cell) in cells.iter().enumerate() {
				match (i, j) {
					(0, 0) => {}
					(_, 0) => self.put("@", cell.id, Part::Open, "row separator"),
					_ => self.put("&", cell.id, Part::Open, "column separator"),
				}
				self.items(cell, height + 1);
			}
		}
		self.close_bracket(closed, id, Part::Close);
	}

	/// A letter. Letters side by side that spell a function name would be read as it, so a space with no width goes between them.
	fn letter(&mut self, c: char, node: &Node) {
		if c.is_ascii_alphabetic() {
			// No function name is longer than six letters.
			let run: String = self.w.text.chars().rev().take(7).take_while(char::is_ascii_alphabetic).collect();
			let mut joined: String = run.chars().rev().collect();
			joined.push(c);
			if !run.is_empty() && FUNCTION_NAMES.iter().any(|name| name.starts_with(&joined)) {
				self.put("\u{200B}", node.id, Part::Extra, "space");
			}
		}
		self.put(&c.to_string(), node.id, Part::Atom, "letter");
	}

	/// Writes `row`, the part of a structure, with brackets if it needs them to be read as that part.
	fn part(&mut self, row: &Node, place: Place, closed: bool, id: NodeId, [before, after]: [Part; 2], height: usize) {
		let items = row.row_items().unwrap_or(std::slice::from_ref(row));
		if closed && is_bare(items, place) {
			self.row(items, height + 2);
			return;
		}
		self.put("(", id, before, "left bracket");
		self.row(items, height + 2);
		self.close_bracket(closed, id, after);
	}

	fn close_bracket(&mut self, closed: bool, id: NodeId, part: Part) {
		if let Some(owed) = self.owed.unless(closed || self.close_unclosed, Owed::new(")", id, part, "right bracket")) {
			self.put(owed.text, owed.node, owed.part, owed.label);
		}
	}

	fn scripts(
		&mut self,
		node: &Node,
		base: &Node,
		[sub, sup]: [&Option<Box<Node>>; 2],
		open: Option<Slot>,
		height: usize,
	) {
		let sup_items = sup.as_deref().and_then(Node::row_items).unwrap_or(&[]);
		let primes = leading_primes(sup_items);
		if crate::bars::is_bar(base) {
			// "Evaluated at": a bar with scripts is read as one.
			self.put("|", base.id, Part::Atom, "vertical bar");
		} else if primes > 0 && matches!(&base.kind, NodeKind::Modified { .. }) && has_prefix(base) {
			// A prime after `¯x` would go on the x.
			self.put("\u{3016}", base.id, Part::Extra, "left grouping bracket");
			self.node(base, height + 1);
			self.put("\u{3017}", base.id, Part::Extra, "right grouping bracket");
		} else {
			self.base(base, height);
		}
		let function = is_function(base);
		for prime in &sup_items[..primes] {
			let count = match &prime.kind {
				NodeKind::Operator(op) => prime_count(op),
				_ => 0,
			};
			self.put(&"'".repeat(count), prime.id, Part::Atom, "prime");
		}
		// A ring in a superscript is a degree, which UnicodeMath writes as the sign. Like a prime, it goes before a subscript, which would take it. After a sign it would be on nothing, and is written as a script.
		let on_sign = matches!(&base.kind, NodeKind::Operator(op) if !sym::is_sign_identifier(op));
		let degree = sup.as_deref().filter(|sup| open.is_none() && !on_sign && is_degree(sup));
		if let Some(sup) = degree {
			let ring = sup.row_items().and_then(<[Node]>::first).unwrap_or(sup);
			self.put("\u{B0}", ring.id, Part::Atom, "degree sign");
		}
		let sub = sub.as_deref().map(|row| (Slot::Subscript, row.row_items().unwrap_or_default()));
		let sup = (sup.is_some() && degree.is_none()).then_some((Slot::Superscript, &sup_items[primes..]));
		let sup = sup.filter(|(_, items)| primes == 0 || !items.is_empty());
		// What follows an open script is part of it, so it goes last.
		let open = open.filter(|_| !self.close_unclosed);
		let order = if open == Some(Slot::Subscript) { [sup, sub] } else { [sub, sup] };
		for (slot, items) in order.into_iter().flatten() {
			let mark = if slot == Slot::Subscript { "_" } else { "^" };
			self.script(mark, slot, items, open != Some(slot), node.id, height);
		}
		self.after_function = function;
	}

	/// What scripts go on: one factor, or several in brackets that are not printed.
	fn base(&mut self, base: &Node, height: usize) {
		if base.is_empty_row() {
			return;
		}
		let one = base.row_items().map_or(Some(base), |items| match items {
			[only] => Some(only),
			_ => None,
		});
		match one {
			Some(node)
				if is_closed_factor(node)
					|| (is_function(node)
						&& !matches!(node.kind, NodeKind::Scripts { .. })
						&& !has_limits_written(node))
					|| matches!(node.kind, NodeKind::Operator(_))
					|| (matches!(node.kind, NodeKind::Modified { open: None, .. }) && !has_limits_written(node)) =>
			{
				self.node(node, height + 1);
			}
			_ => {
				self.put("\u{3016}", base.id, Part::Extra, "left grouping bracket");
				self.items(base, height + 1);
				self.put("\u{3017}", base.id, Part::Extra, "right grouping bracket");
			}
		}
	}

	fn script(&mut self, mark: &str, slot: Slot, items: &[Node], closed: bool, id: NodeId, height: usize) {
		let label = match slot {
			Slot::Subscript => "subscript mark",
			Slot::Superscript => "superscript mark",
			Slot::Under => "below mark",
			_ => "above mark",
		};
		self.put(mark, id, Part::Before(slot), label);
		let row = Node { id, kind: NodeKind::Row(items.to_vec()) };
		self.part(&row, Place::Script, closed, id, [Part::Extra, Part::After(slot)], height);
		self.reach = true;
		self.after_script = true;
	}

	fn modified(
		&mut self,
		node: &Node,
		base: &Node,
		[under, over]: [Option<&Node>; 2],
		open: Option<Slot>,
		height: usize,
	) {
		let open = open.filter(|_| !self.close_unclosed);
		let limits = [under, over].iter().any(|row| row.is_some_and(|row| !is_accent(row)));
		if limits {
			// Limits or labels: written as scripts on what has them.
			let (mark_under, mark_over) = if has_limits(base) { ("_", "^") } else { ("\u{252C}", "\u{2534}") };
			let accents = [under, over].map(|row| row.filter(|row| is_accent(row)));
			if accents.iter().any(Option::is_some) {
				// Marks nearer than the limits: those go first, around the base.
				let inner = Node {
					id: base.id,
					kind: NodeKind::Modified {
						base: Box::new(base.clone()),
						under: accents[0].cloned().map(Box::new),
						over: accents[1].cloned().map(Box::new),
						open: None,
					},
				};
				self.base(&inner, height);
			} else {
				self.base(base, height);
			}
			let rows = [(Slot::Under, mark_under, under), (Slot::Over, mark_over, over)];
			let rows = rows.into_iter().filter(|(_, _, row)| row.is_some_and(|row| !is_accent(row)));
			let order: Vec<_> = if open == Some(Slot::Under) { rows.rev().collect() } else { rows.collect() };
			for (slot, mark, row) in order {
				let items = row.and_then(Node::row_items).unwrap_or_default();
				self.script(mark, slot, items, open != Some(slot), node.id, height);
			}
			self.after_function = is_function(base);
			return;
		}
		// Marks: prefixes on the outside, then combining marks after the base.
		let mut combining = Vec::new();
		let mut prefixes = Vec::new();
		for (row, is_over) in [(under, false), (over, true)] {
			let Some(row) = row else { continue };
			match marked(row, is_over) {
				Marked::Combining(c) => combining.push((c, row)),
				Marked::Prefix(c, count) => prefixes.push((c, count, row)),
				Marked::None(sign) => {
					self.problem(
						node,
						format!(
							"UnicodeMath has no way of writing {sign} over or under something; it was left out",
							sign = quote(sign)
						),
					);
				}
				Marked::Limits => {}
			}
		}
		// The reader gives a mark, and the brackets after a prefix, to the sign in the row over or under, so the two pair up.
		let sign = |row: &Node| row.row_items().and_then(<[Node]>::first).map_or(row.id, |sign| sign.id);
		if !prefixes.is_empty() {
			for (c, count, row) in &prefixes {
				// The reader puts the innermost of several marks first.
				let signs = row.row_items().unwrap_or_default();
				for k in (0..*count).rev() {
					let id = signs.get(k).map_or(row.id, |sign| sign.id);
					self.put(&c.to_string(), id, Part::Atom, "mark");
				}
			}
			let owner = sign(prefixes[0].2);
			let closed = open != Some(Slot::Base);
			// The combining marks go inside, on the base.
			let inner = if combining.is_empty() {
				base.clone()
			} else {
				let combining = |row: Option<&Node>, is_over| {
					row.filter(|row| matches!(marked(row, is_over), Marked::Combining(_))).cloned().map(Box::new)
				};
				let kind = NodeKind::Modified {
					base: Box::new(base.clone()),
					under: combining(under, false),
					over: combining(over, true),
					open: None,
				};
				Node { id: base.id, kind }
			};
			let row = Node { id: base.id, kind: NodeKind::Row(vec![inner]) };
			self.part(&row, Place::Prefixed, closed, owner, [Part::Extra, Part::Extra], height);
			self.reach = true;
			return;
		}
		// A combining mark goes on one factor, and on what brackets hold with them taken off.
		let items = base.row_items().unwrap_or(std::slice::from_ref(base));
		match items {
			[only]
				if is_closed_factor(only) && !matches!(only.kind, NodeKind::Group { ref open, .. } if open == "(") =>
			{
				self.node(only, height + 1);
			}
			_ => {
				self.put("(", node.id, Part::Extra, "left bracket");
				self.row(items, height + 2);
				self.put(")", node.id, Part::Extra, "right bracket");
			}
		}
		for (c, row) in combining {
			self.put(&c.to_string(), sign(row), Part::Atom, "accent");
		}
	}

	/// Text goes in quotation marks, with the spaces that print needs around it.
	fn text(&mut self, node: &Node, text: &str, (before, after): (bool, bool), (goes_on, more): (bool, bool)) {
		if !goes_on {
			self.put("\"", node.id, Part::Extra, "quotation mark");
		}
		if before {
			self.w.push(" ", node.id, Part::Extra, "space");
		}
		for (i, c) in text.chars().enumerate() {
			// The reader takes a backslash before either of these as making it part of the text.
			let written = if matches!(c, '"' | '\\') { format!("\\{c}") } else { c.to_string() };
			self.w.push_text_char(i, c, &written, node.id);
		}
		if after {
			self.w.push(" ", node.id, Part::Extra, "space");
		}
		if !more {
			self.w.push("\"", node.id, Part::Extra, "quotation mark");
		}
		self.reach = false;
	}

	fn operator(&mut self, node: &Node, op: &str) {
		let text = match op {
			sym::MINUS => "-",
			sym::ASTERISK => "*",
			// Each of these alone is something else.
			sym::SLASH => "\\/",
			sym::BAR => "\\|",
			sym::DOUBLE_BAR => "\\\u{2016}",
			sym::BLANK => "\\_",
			sym::HAT => "\\^",
			"&" | "@" | "#" | "\"" => {
				self.put(&format!("\\{op}"), node.id, Part::Atom, "escaped sign");
				return;
			}
			_ if operator_class(op) == OperatorClass::Invisible => return,
			_ => op,
		};
		if text.starts_with('\\') {
			self.put(text, node.id, Part::Atom, "escaped sign");
		} else {
			self.sign(text, node.id, "operator");
		}
		if operator_class(op) == OperatorClass::Prefix && is_large_operator(op) {
			// What a sum applies to follows it.
			self.reach = false;
		}
	}
}
