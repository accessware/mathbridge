//! The first step: the tree as a list of tokens, with what depends on its structure decided.

use std::collections::HashMap;

use super::{
	BRACKETS, BrailleEncoding, Cell, DiagnosticCode, Face, Kind, Laid, Node, NodeId, NodeIds, NodeKind, Notation,
	OperatorClass, PUNCTUATION, Part, SIGNS, Sign, Slot, Token, Unclosed, cells, ends_in_text, ends_operand, faces,
	is_degree, is_function_name, is_grouped_number, is_joined, is_left_script, is_modified_numeral, is_numeral_start,
	is_primes, leading_primes, letters, modified, modifiers, operator_class, prime_count, sign_for, single_char,
	such_that_is_due, sym, ueb, words,
};
use crate::{
	diag::quote,
	spatial::{self, LeftOut, Plan},
	tree::are_aligned_equations,
};

pub(super) struct Linearizer {
	/// The encoding braille input is read in, if one was given.
	pub(super) input: Option<BrailleEncoding>,
	pub(super) tokens: Vec<Token>,
	pub(super) problems: Vec<(DiagnosticCode, NodeId, String)>,
	/// Something in the tree is unfinished.
	pub(super) incomplete: bool,
	/// Not inside a script or an index. GTM 3.1.3: comparison signs are unspaced when they are not on the baseline, and commas are written the same way here.
	pub(super) baseline: bool,
	/// Nothing will be written after the node being written.
	pub(super) tail: bool,
	/// What is being written comes after an operand in its row.
	pub(super) after_operand: bool,
	/// The item before the one written next is a numeral, or the beginning of one.
	pub(super) after_number: bool,
	/// The item after the one written next is digits with something over or under them.
	pub(super) digits_follow: bool,
	/// The text written next is one word with the numeral before it.
	pub(super) joined: bool,
	/// How many tokens there were after the last word, or its scripts.
	pub(super) after_word: Option<usize>,
	/// What is being written comes after a quantity and its unit.
	pub(super) after_unit: bool,
	pub(super) max_height: usize,
	pub(super) unclosed: Unclosed,
	/// There are dashes of both lengths.
	pub(super) two_dashes: bool,
	/// The tables that there is a line for.
	pub(super) on_the_line: HashMap<NodeId, bool>,
	pub(super) plan: Plan,
	/// A matrix with one row has been written with grouping signs of ordinary size.
	pub(super) ordinary: bool,
	pub(super) tables: Vec<Laid>,
}

impl Linearizer {
	pub(super) fn unsupported(&mut self, node: &Node, message: String) {
		self.problems.push((DiagnosticCode::NotRepresentable, node.id, message));
	}

	/// The last token that writes something.
	pub(super) fn last(&self) -> Option<Kind> {
		self.tokens.iter().rev().map(|t| t.kind).find(|&k| k != Kind::ItemEnd)
	}

	pub(super) fn space(&mut self, node: NodeId) {
		self.tokens.push(Token {
			kind: Kind::Space,
			cells: vec![Cell::BLANK],
			node,
			part: Part::Extra,
			label: "space",
			face: None,
		});
	}

	pub(super) fn push(&mut self, kind: Kind, cells: Vec<Cell>, node: NodeId, part: Part, label: &'static str) {
		let operand = !(kind.closes()
			|| matches!(
				kind,
				Kind::Operation
					| Kind::Comparison
					| Kind::Comma
					| Kind::Punctuation
					| Kind::Factorial
					| Kind::Percent
					| Kind::Degree
					| Kind::Level
					| Kind::Place
					| Kind::Mark
					| Kind::Prime
					| Kind::Dash
					| Kind::Hyphen
			));
		// The last token itself, not the last one that writes something: a level indicator already separates a function name from what follows its script (GTM 9.5, `log5bx`).
		let directly_after = self.tokens.last().map(|t| t.kind);
		let separate = match kind {
			// GTM 9.3.3: a space between a letter and a function name.
			Kind::Function(name) => {
				self.last().is_some_and(|k| k.is_latin_letter() || (name == sym::MODULO && k.is_operand()))
					|| matches!(directly_after, Some(Kind::Function(_)))
			}
			// `mod` has print's spaces on both sides, as GTM 3.1.1 has it.
			_ if directly_after == Some(Kind::Function(sym::MODULO)) => operand || kind == Kind::Operation,
			// GTM 9.3.2: a space between a function name and a lower-case Latin letter.
			Kind::Letter { greek: false, capital: false } => matches!(directly_after, Some(Kind::Function(_))),
			// RUEB 7.3.1: an ellipsis is spaced from what is next to it where print does not settle it. Signs of operation are not spaced (GTM 3.1.1). After a digit or a comma the space is also what keeps the first dots out of the numeral.
			Kind::Ellipsis => self.last().is_some_and(|k| !(k.opens() || matches!(k, Kind::Operation | Kind::Dash))),
			// RUEB 7.6.7: an opening quotation mark begins a word.
			Kind::OpenQuote => self.baseline && self.last().is_some_and(Kind::is_operand),
			_ => false,
		};
		let after_word =
			self.after_word == Some(self.tokens.len()) || (self.baseline && directly_after == Some(Kind::CloseQuote));
		if separate || (operand && (after_word || directly_after == Some(Kind::Ellipsis))) {
			self.space(node);
		}
		self.tokens.push(Token { kind, cells, node, part, label, face: None });
	}

	pub(super) fn sign(&mut self, kind: Kind, sign: &'static Sign, node: NodeId, part: Part) {
		self.push(kind, cells(sign.braille), node, part, sign.name);
	}

	/// Writes with something to follow if `more`.
	pub(super) fn followed(&mut self, more: bool, write: impl FnOnce(&mut Self)) {
		let tail = self.tail;
		self.tail &= !more;
		write(self);
		self.tail = tail;
	}

	/// True if `script`, written after `before`, will be read as a script on it. It mirrors what the parser takes for a base.
	fn takes_script(&self, before: &Node, script: &Node) -> bool {
		match &before.kind {
			// A subscript and then a superscript are simultaneous.
			NodeKind::Scripts { base, sup, .. } if base.is_empty_row() => {
				sup.is_none() && matches!(script.kind, NodeKind::Scripts { sub: None, .. })
			}
			NodeKind::Operator(op) => {
				op == sym::BAR
					|| !matches!(
						operator_class(op),
						OperatorClass::Sign
							| OperatorClass::Operation
							| OperatorClass::Comparison
							| OperatorClass::Separator
							| OperatorClass::Open
							| OperatorClass::OpenQuote
							| OperatorClass::Invisible
					)
			}
			_ => true,
		}
	}

	fn items(&mut self, items: &[Node], height: usize) {
		for (i, item) in items.iter().enumerate() {
			self.after_operand = ends_operand(&items[..i]);
			self.after_unit = self.baseline && i >= 2 && words::is_unit(&items[i - 2], &items[i - 1]);
			self.after_number = i
				.checked_sub(1)
				.is_some_and(|j| matches!(items[j].kind, NodeKind::Number(_)) || is_modified_numeral(&items[j]));
			self.digits_follow = items.get(i + 1).is_some_and(is_modified_numeral);
			self.joined = i > 0 && is_joined(&items[i - 1], item);
			if is_left_script(item)
				&& i > 0
				&& self.takes_script(&items[i - 1], item)
				&& self.tokens.last().is_some_and(|t| t.kind != Kind::Space)
			{
				let message =
					"with no space before it, this will be read as belonging to what is before it".to_string();
				self.problems.push((DiagnosticCode::AmbiguousSymbol, item.id, message));
			}
			self.followed(i + 1 < items.len(), |lin| lin.node(item, height));
			if ends_in_text(item) && !items.get(i + 1).is_some_and(|next| is_joined(item, next)) {
				self.after_word = Some(self.tokens.len());
			}
			let unclosed_bar = matches!(&item.kind, NodeKind::Group { open, close: None, .. } if open == sym::BAR);
			if unclosed_bar && self.unclosed == Unclosed::AsTyped && ends_operand(&items[..i]) {
				let message = "with no partner, this left bar will be read as a single one".to_string();
				self.problems.push((DiagnosticCode::AmbiguousSymbol, item.id, message));
			}
			// Nothing will be written that shows it is not the first of a pair.
			let single = matches!(&item.kind, NodeKind::Operator(op) if op == sym::BAR);
			// The second half of a double bar is the first one's concern.
			let half = i > 0 && items[i - 1].id == item.id;
			if single && !half && self.tail && !self.after_operand && i + 1 < items.len() {
				let message = "with nothing before it, this bar will be read as the first of a pair".to_string();
				self.problems.push((DiagnosticCode::AmbiguousSymbol, item.id, message));
			}
			let such_that = matches!(&item.kind, NodeKind::Operator(op) if op == sym::SUCH_THAT);
			if such_that && self.tail && i + 1 == items.len() && !such_that_is_due(&items[..i]) {
				let message = "with nothing after it, this bar will be read as the first of a pair".to_string();
				self.problems.push((DiagnosticCode::AmbiguousSymbol, item.id, message));
			}
		}
	}

	/// The tokens of an entry of a table, which stands by itself.
	fn entry(&mut self, cell: &Node, height: usize) -> Vec<Token> {
		let outer = std::mem::take(&mut self.tokens);
		let (tail, baseline) = (self.tail, self.baseline);
		let after = (self.after_operand, self.after_word, self.after_unit, self.joined);
		(self.tail, self.baseline) = (true, true);
		(self.after_operand, self.after_word, self.after_unit, self.joined) = (false, None, false, false);
		self.node(cell, height);
		(self.tail, self.baseline) = (tail, baseline);
		(self.after_operand, self.after_word, self.after_unit, self.joined) = after;
		std::mem::replace(&mut self.tokens, outer)
	}

	/// A matrix, a definition by cases, or the like, in its delimiters (GTM 15).
	fn table(&mut self, node: &Node, table: &Node, open: &str, close: Option<&str>, height: usize) {
		if let Plan::LeaveOut(why) = &self.plan {
			return self.unsupported(node, why.message());
		}
		let Some(&outermost) = self.on_the_line.get(&table.id) else {
			return self.unsupported(node, LeftOut::NoLines.message());
		};
		let cases = operator_class(open) == OperatorClass::Open && close.is_some_and(str::is_empty);
		let close_sign = match close {
			_ if cases => Some(None),
			Some(close) => ueb::enlarged(close).map(Some),
			None => Some(ueb::enlarged(ueb::partner(open))),
		};
		let (Some(mut open_sign), Some(mut close_sign)) = (ueb::enlarged(open), close_sign) else {
			return self.unsupported(node, LeftOut::Delimiters.message());
		};
		let aligned = matches!(&table.kind, NodeKind::Table { columns, .. } if are_aligned_equations(columns));
		let table = spatial::run_together(table, cases);
		let NodeKind::Table { rows, columns, .. } = &table.kind else { return };
		if columns.iter().any(|column| column.rule) {
			let message = "the rules of UEB do not say how the line between two columns of a matrix is written; it was \
			               left out";
			self.unsupported(node, message.to_string());
		}
		// GTM 15.1 has enlarged signs for what is enlarged in print, which a matrix with one row is not.
		if let [only] = rows.as_slice()
			&& outermost
			&& matches!(self.plan, Plan::Lines)
			&& spatial::stand_apart(&only.iter().filter_map(Node::row_items).collect::<Vec<_>>())
			&& let (Some(open), Some(close)) =
				(sign_for(BRACKETS, open), close.and_then(|close| sign_for(BRACKETS, close)))
		{
			(open_sign, close_sign) = ((cells(open.braille), open.name), Some((cells(close.braille), close.name)));
			self.ordinary = true;
		}
		self.incomplete |= close.is_none();
		let closed = cases || close.is_some() || self.unclosed == Unclosed::Close;
		let statements = cases || (aligned && columns.len() == 1) || spatial::are_statements(&table);
		let rows = rows
			.iter()
			.map(|cells| cells.iter().map(|cell| (cell.id, self.entry(cell, height + 3))).collect())
			.collect();
		let (opens, closes) = if [sym::BAR, sym::DOUBLE_BAR].contains(&open) {
			(Kind::OpenBar, Kind::CloseBar)
		} else {
			(Kind::OpenBracket, Kind::CloseBracket)
		};
		self.push(opens, open_sign.0.clone(), node.id, Part::Open, open_sign.1);
		let label = "";
		let index = self.tables.len();
		self.tokens.push(Token {
			kind: Kind::Table(index),
			cells: Vec::new(),
			node: table.id,
			part: Part::Extra,
			label,
			face: None,
		});
		if let Some((cells, name)) = close_sign.clone().filter(|_| closed) {
			self.push(closes, cells, node.id, Part::Close, name);
		}
		self.tables.push(Laid {
			group: node.id,
			table: table.id,
			open: open_sign,
			close: close_sign,
			closed,
			rows,
			columns: columns.len(),
			statements,
		});
	}

	pub(super) fn node(&mut self, node: &Node, height: usize) {
		let after_number = std::mem::take(&mut self.after_number);
		let digits_follow = std::mem::take(&mut self.digits_follow);
		if height > self.max_height {
			let message = "this part of the tree is nested too deeply and was left out".to_string();
			self.problems.push((DiagnosticCode::NestingTooDeep, node.id, message));
			return;
		}
		match &node.kind {
			NodeKind::Group { open, body, close } if let Some(table) = body.only_table() => {
				self.table(node, table, open, close.as_deref(), height);
			}
			NodeKind::Table { .. } => self.unsupported(node, LeftOut::Bare.message()),
			NodeKind::Row(items) => self.items(items, height + 1),
			NodeKind::Number(text) if let Some((face, plain)) = faces::split_number(text) => {
				self.styled_number(node, face, &plain);
			}
			NodeKind::Number(text) if digits_follow && is_numeral_start(text) => self.digits(node, text, 0, true),
			NodeKind::Number(text) => self.number(node, text, true),
			NodeKind::Identifier(text) => self.identifier(node, text),
			NodeKind::Text(text) => self.text(node, text),
			NodeKind::Operator(op) => self.operator(node, op),
			NodeKind::Group { open, body, close } => self.group(node, open, body, close.as_deref(), height),
			NodeKind::Fraction { numerator, denominator, closed } => {
				if *closed
					&& let Some(denominator) = denominator
					&& let (Some(above), Some(below)) = (numeral(numerator), numeral(denominator))
				{
					// GTM 6.1: a simple numeric fraction. Its numeric indicator is all the opening it has.
					let label = "numeric indicator";
					self.push(Kind::NumericIndicator, vec![ueb::NUMERIC], node.id, Part::Open, label);
					self.number(above.0, above.1, false);
					let part = Part::Before(Slot::Denominator);
					self.push(Kind::Digit, vec![ueb::NUMERIC_LINE], node.id, part, "numeric fraction line");
					self.number(below.0, below.1, false);
					return;
				}
				// GTM 6.4.
				let label = "opening fraction indicator";
				self.push(Kind::Open, vec![ueb::FRACTION_OPEN], node.id, Part::Open, label);
				self.followed(*closed || denominator.is_some(), |lin| lin.node(numerator, height + 1));
				if let Some(denominator) = denominator {
					let part = Part::Before(Slot::Denominator);
					self.push(Kind::FractionLine, cells("./"), node.id, part, "general fraction line");
					self.followed(*closed, |lin| lin.node(denominator, height + 1));
				}
				self.incomplete |= !closed || denominator.is_none();
				if *closed || self.unclosed == Unclosed::Close {
					let label = "closing fraction indicator";
					self.push(Kind::Close, vec![ueb::FRACTION_CLOSE], node.id, Part::Close, label);
				}
			}
			NodeKind::Stack { upper, lower, closed } => {
				// GTM 14.3.3, and GTM 11.5.3 for a binomial coefficient. The indicator joins the item before it to the one after it (GTM 14.3).
				match upper.row_items() {
					Some([only]) if is_item(only) => self.followed(true, |lin| lin.node(only, height + 2)),
					_ => self.grouped(upper, node.id, Slot::Upper, height),
				}
				let items = lower.as_deref().and_then(Node::row_items).unwrap_or_default();
				let item = items.is_empty() || matches!(items, [only] if is_item(only));
				let closes = *closed || item || self.unclosed == Unclosed::Close;
				self.incomplete |= !closed;
				self.followed(*closed, |lin| lin.script_items(node.id, items, Slot::Lower, closes, height));
			}
			NodeKind::Radical { index, radicand, closed } => {
				self.push(Kind::Open, vec![ueb::RADICAL_OPEN], node.id, Part::Open, "open radical");
				if let Some(index) = index {
					// GTM 8.2: the index is written as a superscript. With nothing after it, the index is as open as what it ends in: its closing sign would close that instead.
					let last = !closed && radicand.is_empty_row();
					let open = last && self.tail && index.ends_open();
					self.followed(!last, |lin| lin.script(node.id, index, Slot::Index, !open, height));
				}
				self.followed(*closed, |lin| lin.node(radicand, height + 1));
				self.incomplete |= !closed;
				if *closed || self.unclosed == Unclosed::Close {
					self.push(Kind::Close, vec![ueb::RADICAL_CLOSE], node.id, Part::Close, "close radical");
				}
			}
			NodeKind::Modified { .. } => self.modified(node, after_number, height),
			NodeKind::Scripts { base, sub, sup, open } => {
				self.incomplete |= open.is_some();
				let open = open.filter(|_| self.unclosed == Unclosed::AsTyped);
				self.after_number = after_number;
				self.scripts(node, base, [sub.as_deref(), sup.as_deref()], open, height);
			}
			NodeKind::Unknown { notation: Notation::Ueb, text } => {
				// Read as the parser read it, so that what was not braille to it is not made into braille here.
				let cells: Vec<Cell> = text.chars().filter_map(|c| crate::braille::decode(c, self.input)).collect();
				if cells.len() < text.chars().count() {
					let message = format!(
						"{text} contains characters that are not braille cells; they were left out",
						text = quote(text)
					);
					self.unsupported(node, message);
				}
				self.incomplete = true;
				self.push(Kind::Unknown, cells, node.id, Part::Atom, "unknown braille");
			}
			NodeKind::Unknown { notation, text } => {
				let message = format!(
					"{text} was not understood as {notation} and was left out of the braille",
					text = quote(text)
				);
				self.unsupported(node, message);
			}
		}
	}

	fn number(&mut self, node: &Node, text: &str, indicator: bool) {
		if !is_grouped_number(text) {
			self.unsupported(
				node,
				format!("the numeral {text} cannot be written in UEB by this crate", text = quote(text)),
			);
			return;
		}
		self.digits(node, text, 0, indicator);
	}

	/// A numeral in a typeface, whose indicator goes before the numeric indicator (GTM 2.7). A symbol indicator covers one digit (RUEB 9.2.1); for more, the word indicator covers the rest of the symbols-sequence, and the terminator ends it if something else follows.
	fn styled_number(&mut self, node: &Node, face: Face, plain: &str) {
		if !is_grouped_number(plain) {
			self.unsupported(
				node,
				format!("the numeral {plain} cannot be written in UEB by this crate", plain = quote(plain)),
			);
			return;
		}
		if plain.chars().count() == 1 {
			let at = self.tokens.len();
			self.digits(node, plain, 0, true);
			if let Some(indicator) = self.tokens[at..].iter_mut().find(|t| t.kind == Kind::NumericIndicator) {
				indicator.face = Some(face);
			}
			return;
		}
		let (word, terminator) = ueb::typeform_word(face);
		self.push(Kind::TypeformWord, word, node.id, Part::Extra, "typeform word indicator");
		self.digits(node, plain, 0, true);
		let (kind, label) = (Kind::TypeformEnd, "typeform terminator");
		self.tokens.push(Token { kind, cells: terminator, node: node.id, part: Part::Extra, label, face: None });
	}

	/// Writes a numeral, or the beginning of one, which is at `at` in what the node holds.
	pub(super) fn digits(&mut self, node: &Node, text: &str, at: usize, indicator: bool) {
		if indicator {
			let label = "numeric indicator";
			self.push(Kind::NumericIndicator, vec![ueb::NUMERIC], node.id, Part::Extra, label);
		}
		for (i, b) in text.bytes().enumerate() {
			let (cell, label) = match b {
				b'.' => (ueb::POINT, "decimal point"),
				b',' => (ueb::COMMA, "comma in a numeral"),
				digit => (ueb::digit_cell(digit), "digit"),
			};
			self.push(Kind::Digit, vec![cell], node.id, Part::Char((at + i) as u32), label);
		}
	}

	fn identifier(&mut self, node: &Node, text: &str) {
		if let Some(name) = sym::FUNCTION_NAMES.iter().find(|name| **name == text) {
			self.push(Kind::Function(name), cells(name), node.id, Part::Atom, "function name");
		} else if text == sym::EMPTY_SET {
			self.sign(Kind::Symbol, &ueb::EMPTY_SET, node.id, Part::Atom);
		} else if text == sym::INFINITY {
			self.sign(Kind::Symbol, &ueb::INFINITY, node.id, Part::Atom);
		} else if let Some(sign) = ueb::CURRENCY.iter().find(|sign| sign.print == text) {
			self.sign(Kind::Symbol, sign, node.id, Part::Atom);
		} else if let Some(sign) = match text {
			sym::PARTIAL => Some(&ueb::PARTIAL),
			sym::NABLA => Some(&ueb::NABLA),
			sym::ANGLE => Some(&ueb::ANGLE),
			_ => None,
		} {
			self.sign(Kind::Symbol, sign, node.id, Part::Atom);
		} else if let Some(sign) = sign_for(ueb::SHAPES, text) {
			self.sign(Kind::Shape, sign, node.id, Part::Atom);
		} else if sym::is_shape(text) {
			let message = format!(
				"UEB has no symbol for {text} but one that the transcriber makes up; it was left out",
				text = quote(text)
			);
			self.unsupported(node, message);
		} else if let Some((face, plain)) = single_char(text).and_then(faces::split)
			&& let Some(letter) = letters::letter_spelling(plain)
		{
			let kind = Kind::Letter { greek: letter.greek, capital: letter.capital };
			self.push(kind, vec![letter.cell], node.id, Part::Atom, "letter in a typeface");
			if let Some(token) = self.tokens.last_mut() {
				token.face = Some(face);
			}
			if face == Face::Fraktur {
				let message = "UEB has no indicator for Fraktur; the script one is written, as RUEB 9.2.1 writes ℜ, \
				               and it will be read as script";
				self.problems.push((DiagnosticCode::AmbiguousSymbol, node.id, message.to_string()));
			}
		} else if let Some(letter) = single_char(text).and_then(letters::letter_spelling) {
			let kind = Kind::Letter { greek: letter.greek, capital: letter.capital };
			let label = if letter.greek { "Greek letter" } else { "letter" };
			self.push(kind, vec![letter.cell], node.id, Part::Atom, label);
		} else {
			self.unsupported(
				node,
				format!("{text} is not a letter this crate can write in UEB; it was left out", text = quote(text)),
			);
		}
	}

	pub(super) fn operator(&mut self, node: &Node, op: &str) {
		let id = node.id;
		let class = operator_class(op);
		if prime_count(op) > 0 {
			self.push(Kind::Prime, vec![ueb::PRIME; prime_count(op)], id, Part::Atom, "prime");
		} else if op == sym::PERCENT {
			self.sign(Kind::Percent, &ueb::PERCENT, id, Part::Atom);
		} else if class == OperatorClass::Postfix {
			self.push(Kind::Factorial, vec![ueb::FACTORIAL], id, Part::Atom, "factorial sign");
		} else if op == sym::BLANK {
			self.sign(Kind::Symbol, &ueb::BLANK_LINE, id, Part::Atom);
		} else if let Some(sign) = sign_for(PUNCTUATION, op).filter(|_| op == sym::QUESTION && !self.after_operand) {
			// GTM 3.6. It stands for something left out, and is spaced as that would be.
			self.sign(Kind::Symbol, sign, id, Part::Atom);
		} else if class == OperatorClass::Ellipsis {
			self.push(Kind::Ellipsis, vec![ueb::POINT; 3], id, Part::Atom, "ellipsis");
		} else if op == sym::CONTOUR_INTEGRAL {
			self.sign(Kind::Integral, &ueb::CONTOUR_INTEGRAL, id, Part::Atom);
		} else if let Some(sign) = sign_for(ueb::CIRCLED, op) {
			// It is ended as a shape is (GTM 14.3.1).
			self.sign(Kind::Shape, sign, id, Part::Atom);
		} else if sym::is_integral(op) {
			let count = match op {
				sym::DOUBLE_INTEGRAL => 2,
				sym::TRIPLE_INTEGRAL => 3,
				_ => 1,
			};
			if self.tokens.last().is_some_and(|t| t.kind == Kind::Integral && t.cells.first() == Some(&ueb::INTEGRAL)) {
				let message = "integral signs side by side will be read as a double or a triple one".to_string();
				self.problems.push((DiagnosticCode::AmbiguousSymbol, id, message));
			}
			self.push(Kind::Integral, vec![ueb::INTEGRAL; count], id, Part::Atom, "integral sign");
		} else if let Some(braille) = large(op) {
			// GTM 7.9 writes a summation sign as the letter it looks like.
			self.push(Kind::Symbol, braille, id, Part::Atom, "large operator");
		} else if let Some(sign) = sign_for(ueb::QUOTES, op) {
			let kind = if class == OperatorClass::OpenQuote { Kind::OpenQuote } else { Kind::CloseQuote };
			self.sign(kind, sign, id, Part::Atom);
		} else if op == sym::HYPHEN {
			self.push(Kind::Hyphen, vec![ueb::HYPHEN], id, Part::Atom, "hyphen");
		} else if sym::is_dash(op) {
			// RUEB 7.2.4.
			let long = self.two_dashes && op == sym::EM_DASH;
			self.sign(Kind::Dash, &ueb::DASHES[usize::from(long)], id, Part::Atom);
		} else if op == sym::RATIO {
			// GTM 3.1.1: "it is best treated as an operation sign for purposes of spacing".
			self.push(Kind::Punctuation, vec![ueb::COLON], id, Part::Atom, "ratio sign");
		} else if let Some(sign) = sign_for(PUNCTUATION, op) {
			let mut before = self.tokens.iter().rev().filter(|t| t.kind != Kind::Space);
			let mut full_stop =
				|| before.next().is_some_and(|t| t.kind == Kind::Punctuation && t.cells == [ueb::POINT]);
			if op == sym::PERIOD && full_stop() && full_stop() {
				let message = "three full stops side by side will be read as an ellipsis".to_string();
				self.problems.push((DiagnosticCode::AmbiguousSymbol, id, message));
			}
			self.sign(Kind::Punctuation, sign, id, Part::Atom);
			// RUEB 7.1.1 follows print, which the tree does not keep. A space is what tells a colon from a ratio sign.
			if self.baseline {
				self.space(id);
			}
		} else if class == OperatorClass::Separator {
			self.push(Kind::Comma, vec![ueb::COMMA], id, Part::Atom, "comma");
			if self.baseline {
				self.space(id);
			}
		} else if let Some(sign) = match op {
			sym::BAR => Some(&ueb::BAR),
			sym::SUCH_THAT => Some(&ueb::SUCH_THAT),
			_ => sign_for(SIGNS, sym::ordinary_length(op)),
		} {
			// With nothing before it, a tilde means "not".
			if class == OperatorClass::Prefix || (op == sym::TILDE && !self.after_operand) {
				self.sign(Kind::Symbol, sign, id, Part::Atom);
			} else if class != OperatorClass::Comparison {
				let spaced = self.after_unit && words::may_be_spaced(op);
				if spaced {
					self.space(id);
				}
				self.sign(Kind::Operation, sign, id, Part::Atom);
				if spaced {
					self.space(id);
				}
			} else if self.baseline {
				// GTM 3.1.1.
				self.space(id);
				self.sign(Kind::Comparison, sign, id, Part::Atom);
				self.space(id);
			} else {
				self.sign(Kind::Comparison, sign, id, Part::Atom);
			}
		} else if let Some(sign) = sign_for(BRACKETS, op) {
			let kind = match (class == OperatorClass::Open, op == sym::OPEN_ANGLE || op == sym::CLOSE_ANGLE) {
				(true, false) => Kind::OpenBracket,
				(false, false) => Kind::CloseBracket,
				(true, true) => Kind::OpenAngle,
				(false, true) => Kind::CloseAngle,
			};
			self.sign(kind, sign, id, Part::Atom);
		} else if let Some(parts) = modified::decompose(op) {
			self.compound(id, parts);
		} else if class != OperatorClass::Invisible {
			self.unsupported(node, format!("the sign {op} is not supported and was left out", op = quote(op)));
		}
	}

	/// Writes a sign of comparison that UEB has no sign for as the sign it is made of, with what is under and over it.
	fn compound(&mut self, id: NodeId, (base, under, over): (&str, Option<&str>, Option<&str>)) {
		let ids = &mut NodeIds::default();
		let row = |ids: &mut NodeIds, sign: Option<&str>| {
			sign.map(|sign| {
				let kind = if sym::is_sign_identifier(sign) {
					NodeKind::Identifier(sign.to_string())
				} else {
					NodeKind::Operator(sign.to_string())
				};
				let item = Node { id: ids.fresh(), kind };
				Box::new(Node { id: ids.fresh(), kind: NodeKind::Row(vec![item]) })
			})
		};
		let base = Box::new(Node { id: ids.fresh(), kind: NodeKind::Operator(base.to_string()) });
		let (under, over) = (row(ids, under), row(ids, over));
		let node = Node { id: ids.fresh(), kind: NodeKind::Modified { base, under, over, open: None } };
		let (start, problems) = (self.tokens.len(), self.problems.len());
		self.modified(&node, false, 0);
		for token in &mut self.tokens[start..] {
			token.node = id;
			token.part = if token.part == Part::Atom { Part::Atom } else { Part::Extra };
		}
		for problem in &mut self.problems[problems..] {
			problem.1 = id;
		}
	}

	fn group(&mut self, node: &Node, open: &str, body: &Node, close: Option<&str>, height: usize) {
		let find = |print: &str| if print == sym::BAR { Some(&ueb::BAR) } else { sign_for(BRACKETS, print) };
		// A delimiter that prints nothing, as `\left.` makes, is written as nothing.
		match find(open) {
			_ if open.is_empty() => {}
			Some(sign) => {
				let kind = match open {
					sym::BAR => Kind::OpenBar,
					sym::OPEN_ANGLE => Kind::OpenAngle,
					_ => Kind::OpenBracket,
				};
				self.sign(kind, sign, node.id, Part::Open);
			}
			None => self.unsupported(
				node,
				format!("the delimiter {open} is not supported and was left out", open = quote(open)),
			),
		}
		self.followed(close.is_some(), |lin| lin.node(body, height + 1));
		self.incomplete |= close.is_none();
		let matching = sym::closing_delimiter(open);
		let Some(close) = close.or((self.unclosed == Unclosed::Close).then_some(matching)) else { return };
		if close.is_empty() {
			return;
		}
		match find(close) {
			Some(sign) => {
				let kind = match close {
					sym::BAR => Kind::CloseBar,
					sym::CLOSE_ANGLE => Kind::CloseAngle,
					_ => Kind::CloseBracket,
				};
				self.sign(kind, sign, node.id, Part::Close);
			}
			None => self.unsupported(
				node,
				format!("the delimiter {close} is not supported and was left out", close = quote(close)),
			),
		}
	}

	pub(super) fn grouped(&mut self, row: &Node, node: NodeId, slot: Slot, height: usize) {
		let label = "opening braille grouping indicator";
		self.push(Kind::Open, vec![ueb::GROUPING_OPEN], node, Part::Extra, label);
		self.followed(true, |lin| lin.node(row, height + 1));
		let label = "closing braille grouping indicator";
		self.push(Kind::Close, vec![ueb::GROUPING_CLOSE], node, Part::After(slot), label);
	}

	fn scripts(&mut self, node: &Node, base: &Node, scripts: [Option<&Node>; 2], open: Option<Slot>, height: usize) {
		let [sub, sup] = scripts;
		// A base that is several items, or that has scripts these would seem to belong with, is made one item with braille grouping indicators. The GTM does that for what a bar covers (12.1).
		let merges = match &base.kind {
			NodeKind::Row(items) => !items.is_empty(),
			NodeKind::Scripts { sup: None, .. } | NodeKind::Stack { .. } => true,
			NodeKind::Scripts { sup: Some(sup), .. } => sup.is_empty_row() || is_primes(sup) || is_degree(sup),
			// GTM 12.2. A prime is a sign and not an indicator, but after an indicator and its item it would seem to belong to that.
			NodeKind::Modified { under, over, .. } => {
				let marks = under.iter().chain(over).all(|row| modifiers::is_marks(row));
				sub.is_some() || !sup.is_some_and(is_primes) || !marks
			}
			_ => false,
		};
		if merges {
			self.grouped(base, node.id, Slot::Base, height);
		} else {
			self.followed(true, |lin| lin.node(base, height + 1));
		}
		// GTM 7.7: from bottom to top.
		if let Some(sub) = sub {
			// An open subscript has to be last, and a superscript cannot go before it here, so then it is closed.
			let closed = open != Some(Slot::Subscript) || sup.is_some();
			self.followed(sup.is_some(), |lin| lin.script(node.id, sub, Slot::Subscript, closed, height));
		}
		let Some(sup) = sup else { return };
		let closed = open != Some(Slot::Superscript);
		// RUEB 3.11: a degree sign is a sign, and not a superscript.
		if closed && is_degree(sup) {
			let ring = sup.row_items().and_then(<[Node]>::first).unwrap_or(sup);
			self.sign(Kind::Degree, &ueb::DEGREE, ring.id, Part::Atom);
			return;
		}
		// Primes are written straight after what they mark (GTM 11.5.1).
		let items = sup.row_items().unwrap_or_default();
		let primes = match leading_primes(items) {
			all if all == items.len() && !closed => 0,
			primes => primes,
		};
		items[..primes].iter().for_each(|prime| self.node(prime, height + 2));
		if primes == 0 {
			self.script(node.id, sup, Slot::Superscript, closed, height);
		} else if primes < items.len() {
			self.script_items(node.id, &items[primes..], Slot::Superscript, closed, height);
		}
	}

	pub(super) fn script(&mut self, owner: NodeId, row: &Node, slot: Slot, closed: bool, height: usize) {
		self.script_items(owner, row.row_items().unwrap_or_default(), slot, closed, height);
	}

	/// Writes a level indicator and its item (GTM 7.1). An item that is not `closed` gets an opening grouping indicator and no closing one.
	fn script_items(&mut self, owner: NodeId, items: &[Node], slot: Slot, closed: bool, height: usize) {
		let (indicator, label) = level(slot);
		let kind = if indicator.len() > 1 { Kind::Place } else { Kind::Level };
		self.push(kind, indicator, owner, Part::Before(slot), label);
		let baseline = std::mem::replace(&mut self.baseline, false);
		match items {
			[] if closed => {
				self.incomplete = true;
				self.push(Kind::EmptyItem, Vec::new(), owner, Part::After(slot), "");
			}
			// While an item is being typed its opening sign alone makes it one, if there is nothing after it that it must be kept from.
			[item] if closed && (is_item(item) || (self.tail && begins_item(item))) => self.node(item, height + 2),
			_ => {
				let label = "opening braille grouping indicator";
				self.push(Kind::Open, vec![ueb::GROUPING_OPEN], owner, Part::Extra, label);
				self.followed(closed, |lin| lin.items(items, height + 2));
				if closed {
					let label = "closing braille grouping indicator";
					self.push(Kind::Close, vec![ueb::GROUPING_CLOSE], owner, Part::After(slot), label);
				}
			}
		}
		self.push(Kind::ItemEnd, Vec::new(), owner, Part::After(slot), "");
		self.baseline = baseline;
	}
}

/// The indicator for what goes in `slot`, and what it is called.
pub(super) fn level(slot: Slot) -> (Vec<Cell>, &'static str) {
	match slot {
		Slot::Subscript => (vec![ueb::SUBSCRIPT], "subscript indicator"),
		Slot::Under => (cells(ueb::DIRECTLY_BELOW), "directly below indicator"),
		Slot::Lower => (vec![ueb::JUXTAPOSED], "vertical juxtaposition indicator"),
		Slot::Over => (cells(ueb::DIRECTLY_ABOVE), "directly above indicator"),
		_ => (vec![ueb::SUPERSCRIPT], "superscript indicator"),
	}
}

/// The cells for a sum, a product, or another large operator that is not an integral sign: those of the letter or the sign of ordinary size.
fn large(op: &str) -> Option<Vec<Cell>> {
	let &(_, small) = sym::LARGE.iter().find(|(large, _)| *large == op)?;
	if let Some(sign) = sign_for(SIGNS, small) {
		return Some(cells(sign.braille));
	}
	let letter = single_char(small).and_then(letters::letter_spelling)?;
	Some(vec![ueb::CAPITAL, ueb::DOTS46, letter.cell])
}

/// The numeral that is all of `row`.
fn numeral(row: &Node) -> Option<(&Node, &str)> {
	match row.row_items()? {
		[node @ Node { kind: NodeKind::Number(text), .. }] if is_grouped_number(text) => Some((node, text)),
		_ => None,
	}
}

/// True if `node` is one item by the definition in GTM 7.1, so that a level indicator applies to all of it without grouping indicators.
fn is_item(node: &Node) -> bool {
	match &node.kind {
		// One in a typeface too, with its indicator before it.
		NodeKind::Number(text) => {
			is_grouped_number(text) || faces::split_number(text).is_some_and(|(_, plain)| is_grouped_number(&plain))
		}
		// Several letters are several symbols.
		NodeKind::Identifier(text) => !is_function_name(text),
		NodeKind::Text(text) => words::is_one_letter(text),
		// These are two signs or three.
		NodeKind::Operator(op) if matches!(op.as_str(), sym::DOUBLE_INTEGRAL | sym::TRIPLE_INTEGRAL) => false,
		NodeKind::Operator(op) if op == sym::RING => true,
		NodeKind::Operator(op) => matches!(
			operator_class(op),
			OperatorClass::Sign
				| OperatorClass::Operation
				| OperatorClass::Comparison
				| OperatorClass::Prefix
				| OperatorClass::Postfix
		),
		NodeKind::Fraction { denominator, closed, .. } => *closed && denominator.is_some(),
		NodeKind::Radical { closed, .. } => *closed,
		// "Matching pairs of round parentheses, square brackets or curly braces". Vertical bars are not in the list.
		NodeKind::Group { open, close, .. } => {
			matches!((open.as_str(), close.as_deref()), ("(", Some(")")) | ("[", Some("]")) | ("{", Some("}")))
		}
		NodeKind::Row(_)
		| NodeKind::Stack { .. }
		| NodeKind::Table { .. }
		| NodeKind::Scripts { .. }
		| NodeKind::Modified { .. }
		| NodeKind::Unknown { .. } => false,
	}
}

/// True if `node` is the beginning of what would be one item.
fn begins_item(node: &Node) -> bool {
	match &node.kind {
		NodeKind::Fraction { closed, .. } | NodeKind::Radical { closed, .. } => !closed,
		NodeKind::Group { open, close: None, .. } => matches!(open.as_str(), "(" | "[" | "{"),
		_ => false,
	}
}
