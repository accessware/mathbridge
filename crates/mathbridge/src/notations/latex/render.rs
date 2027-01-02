//! Tree to LaTeX.
//!
//! The output is compact and conventional: `x^2`, `x_{12}`, `\frac{1}{2}`, `\sqrt[3]{x}`. A script is written without braces only when it is a single digit or letter, or the command for one letter: `x^2`, `x^\alpha`, `x^\mathbf{v}`.

use std::collections::HashSet;

use super::{
	WRITTEN_TABLES, command_for_accent, command_for_face, command_for_function, command_for_identifier,
	command_for_operator,
};
use crate::{
	Notation, Options, Rendered, Unclosed,
	bars::{
		Place, colons_lost_in_print, colons_to_spell_out, double_bars_lost_in_print, ends_operand, is_any_bar_group,
		is_bar, is_function_base, lost_in_print,
	},
	diag::{DiagnosticCode, quote},
	faces,
	map::Part,
	modified::{self, bars, has_limits, is_accent, is_modified_numeral, large_operator, only_sign},
	sink::{Debts, Owed, Writer},
	symbols::{
		self as sym, OperatorClass, is_function_name, is_grouped_number, is_primes, leading_primes, operator_class,
		prime_count, single_char, without_negation,
	},
	tree::{Align, Column, Node, NodeId, NodeKind, Slot, are_aligned_equations, column_letters},
	words::{in_one_text, printed_spaces},
};

pub(super) fn render(tree: &Node, options: &Options) -> Rendered {
	let mut r = Renderer {
		w: Writer::new(),
		after_word: false,
		after_digit: false,
		after_function: false,
		after_mark: None,
		in_braces: false,
		text_spaces: (false, false),
		one_text: (false, false),
		digits_follow: false,
		spelled_out: HashSet::new(),
		place: Place::default(),
		close_unclosed: options.latex.unclosed == Unclosed::Close,
		owed: Debts::default(),
		max_height: options.limits.max_tree_height(),
	};
	r.node(tree, 1);
	r.w.keep_final_point("{}");
	colons_lost_in_print(tree, sym::COLON).into_iter().for_each(|diagnostic| r.w.diag_full(diagnostic));
	lost_in_print(tree).into_iter().for_each(|diagnostic| r.w.diag_full(diagnostic));
	double_bars_lost_in_print(tree).into_iter().for_each(|diagnostic| r.w.diag_full(diagnostic));
	r.w.finish(Notation::Latex)
}

struct Renderer {
	w: Writer,
	/// The last thing written was a control word such as `\alpha`, so a letter written next needs a space before it.
	after_word: bool,
	/// The last thing written was a numeral, so a numeral written next needs a space before it to stay a numeral of its own. This also keeps `c_0 10` from being written `c_010`, which TeX reads correctly and people do not.
	after_digit: bool,
	/// The last thing written was a function name such as `\sin`. A numeral or a command written next gets a space before it: TeX does not need one, but `\sin 2x` is how people write it.
	after_function: bool,
	/// The last thing written was a colon, or a full stop, which a colon or a digit written straight after it would become part of.
	after_mark: Option<char>,
	/// The row written next stands directly between braces.
	in_braces: bool,
	/// Whether the item written next is text that needs a space inside its braces, before it and after it.
	text_spaces: (bool, bool),
	/// Whether the item that comes next is in one text with the one before it, and with the one after it.
	one_text: (bool, bool),
	/// The numeral written next has digits after it that have something over or under them, so that it may be no more than a decimal point.
	digits_follow: bool,
	/// Colons to be written as `\colon`.
	spelled_out: HashSet<NodeId>,
	/// Where the node written next stands, as far as vertical bars care.
	place: Place,
	close_unclosed: bool,
	/// The delimiters left out so far.
	owed: Debts,
	max_height: usize,
}

fn is_control_word(text: &str) -> bool {
	text.strip_prefix('\\').is_some_and(|name| !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphabetic()))
}

/// True if a script holding only `node` can be written without braces.
fn is_single_token(node: &Node) -> bool {
	match &node.kind {
		NodeKind::Number(t) => t.len() == 1 && t.as_bytes()[0].is_ascii_digit(),
		NodeKind::Identifier(t) => {
			single_char(t).is_some_and(|c| c.is_ascii_alphabetic())
				|| command_for_identifier(t).is_some()
				|| single_char(t).and_then(faces::split).is_some()
		}
		_ => false,
	}
}

/// True if `node` is written as a command whose scripts TeX puts over and under what it makes: `\overbrace`, `\underbrace`, or `\varliminf`.
fn ends_in_brace(node: &Node) -> bool {
	let NodeKind::Modified { base, under, over, open: None } = &node.kind else { return false };
	let outermost = over.as_deref().or(under.as_deref());
	let lower_limit = matches!(&base.kind, NodeKind::Identifier(name) if name == sym::LIMIT)
		&& over.is_none()
		&& under.as_deref().and_then(bars) == Some(1);
	lower_limit || outermost.and_then(only_sign).is_some_and(|op| matches!(op, sym::BRACE_OVER | sym::BRACE_UNDER))
}

/// True if TeX would put further scripts over and under `node`, or would join them to those it has.
fn ends_in_limits(node: &Node) -> bool {
	let NodeKind::Modified { base, .. } = &node.kind else { return false };
	has_limits(base, sym::takes_limits) || large_operator(base).is_some() || ends_in_brace(node) || ends_in_limits(base)
}

/// How a sign that stands alone over or under something is written there, if not as it is written elsewhere.
fn mark_command(op: &str) -> Option<&'static str> {
	match op {
		sym::ONE_DOT => Some("\\cdot"),
		sym::TWO_DOTS => Some("\\cdot\\cdot"),
		sym::THREE_DOTS => Some("\\cdot\\cdot\\cdot"),
		_ => None,
	}
}

/// The environment that writes a table with these columns with nothing around it. A matrix of `amsmath` has at most ten columns.
fn environment_for(columns: &[Column]) -> &'static str {
	if columns.len() <= 10 && columns.iter().all(|column| *column == Column::default()) {
		"matrix"
	} else if are_aligned_equations(columns) {
		"aligned"
	} else {
		"array"
	}
}

/// The environment that writes a table with these columns and its delimiters too, if there is one.
fn delimited_environment_for(open: &str, close: Option<&str>, columns: &[Column]) -> Option<&'static str> {
	if environment_for(columns) == "matrix" {
		return match (open, close) {
			("(", Some(")") | None) => Some("pmatrix"),
			("[", Some("]") | None) => Some("bmatrix"),
			("{", Some("}") | None) => Some("Bmatrix"),
			(sym::BAR, Some(sym::BAR) | None) => Some("vmatrix"),
			(sym::DOUBLE_BAR, Some(sym::DOUBLE_BAR) | None) => Some("Vmatrix"),
			_ => None,
		};
	}
	let left = columns.len() <= 2 && columns.iter().all(|column| *column == Column::new(Align::Left));
	(left && open == "{" && close.is_none_or(str::is_empty)).then_some("cases")
}

impl Renderer {
	/// The table `node` as the environment called `name`, which writes the beginning and the end of `owner`: the table, or the group it is all of.
	fn table(&mut self, node: &Node, owner: NodeId, name: &str, height: usize) {
		let NodeKind::Table { rows, columns, closed } = &node.kind else { return };
		let Some((_, begin, end)) = WRITTEN_TABLES.iter().find(|(other, ..)| *other == name) else { return };
		if name == "array" {
			self.put(&format!("{begin}{{{}}}", column_letters(columns)), owner, Part::Open, "environment");
		} else {
			self.put(begin, owner, Part::Open, "environment");
		}
		for (i, cells) in rows.iter().enumerate() {
			for (j, cell) in cells.iter().enumerate() {
				match (i, j) {
					(0, 0) => {}
					(_, 0) => self.put("\\\\", cell.id, Part::Open, "row separator"),
					_ => self.put("&", cell.id, Part::Open, "column separator"),
				}
				self.items(cell, height + 1);
			}
		}
		let ends_empty =
			rows.len() > 1 && matches!(rows.last().map(Vec::as_slice), Some([only]) if only.is_empty_row());
		if ends_empty && *closed {
			// Without this the empty row would be only the end of the one before it.
			self.put("\\\\", node.id, Part::Extra, "row separator");
		}
		self.put_if(*closed, end, owner, Part::Close, "environment");
	}

	/// Writes what is owed, since something is about to follow it.
	fn settle(&mut self) {
		for Owed { text, node, part, label } in self.owed.take() {
			self.w.push(text, node, part, label);
			(self.after_word, self.after_digit, self.after_function) = (false, false, false);
		}
	}

	/// Writes a delimiter, or notes that it is owed.
	fn put_if(&mut self, now: bool, text: &'static str, node: NodeId, part: Part, label: &'static str) {
		if let Some(owed) = self.owed.unless(now || self.close_unclosed, Owed::new(text, node, part, label)) {
			self.put(owed.text, owed.node, owed.part, owed.label);
		}
	}

	fn put(&mut self, text: &str, node: NodeId, part: Part, label: &'static str) {
		self.settle();
		let mark = self.after_mark.take();
		let letter = text.starts_with(|c: char| c.is_ascii_alphabetic());
		let needs_space = self.after_word && letter;
		let reads_better = self.after_function && (letter || is_control_word(text));
		let joins = mark == Some(':') && text.starts_with(':');
		if text.starts_with(['[', '*']) && self.w.text.ends_with("\\\\") {
			// After the end of a row these would say how much space to leave, or that the page is not to end there.
			self.w.push("{}", node, Part::Extra, "empty group");
		}
		if needs_space || reads_better || joins {
			self.w.push(" ", node, Part::Extra, "space");
		}
		self.w.push(text, node, part, label);
		// `\not\in` is two.
		let last = text.rfind('\\').map_or(text, |at| &text[at..]);
		self.after_word = is_control_word(last);
		self.after_digit = false;
		self.after_function = false;
	}

	fn problem(&mut self, node: &Node, message: String) {
		self.w.diag(DiagnosticCode::NotRepresentable, node.id, message);
	}

	/// The two arguments of a command for a fraction or for one thing over another, which are the parts `first` and `second` of `id`.
	fn two_arguments(
		&mut self,
		id: NodeId,
		[first, second]: [Slot; 2],
		above: &Node,
		below: Option<&Node>,
		closed: bool,
		height: usize,
	) {
		self.put("{", id, Part::Before(first), "left brace");
		self.items(above, height + 1);
		// With nothing after it, this brace can be left out, and has to be if it would close something in what is above.
		let now = below.is_some() || !above.ends_open();
		self.put_if(now, "}", id, Part::After(first), "right brace");
		if below.is_some() || self.close_unclosed {
			self.put("{", id, Part::Before(second), "left brace");
			if let Some(below) = below {
				self.items(below, height + 1);
			}
			self.put_if(closed, "}", id, Part::Close, "right brace");
		}
	}

	fn items(&mut self, row: &Node, height: usize) {
		match row.row_items() {
			Some(items) => self.row(items, height + 1),
			None => self.node(row, height),
		}
	}

	/// The items of a row that begins at `self.place`.
	fn row(&mut self, items: &[Node], height: usize) {
		let mut place = std::mem::take(&mut self.place);
		self.spelled_out.extend(colons_to_spell_out(items, std::mem::take(&mut self.in_braces)));
		for (i, item) in items.iter().enumerate() {
			self.place = place;
			self.text_spaces = printed_spaces(items, i);
			self.one_text = in_one_text(items, i);
			self.digits_follow = items.get(i + 1).is_some_and(is_modified_numeral);
			self.node(item, height);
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
		if self.after_mark == Some('.') && is_modified_numeral(node) {
			// Not a decimal point.
			self.after_mark = None;
			self.settle();
			self.w.push(" ", node.id, Part::Extra, "space");
		}
		match &node.kind {
			NodeKind::Row(_) => {
				self.place = place;
				self.items(node, height);
			}
			NodeKind::Number(text) if let Some((face, plain)) = faces::split_number(text) => {
				self.settle();
				self.after_mark = None;
				let command = format!("\\{}{{", command_for_face(face, false));
				self.w.push(&command, node.id, Part::Extra, "typeface command");
				for (i, c) in plain.chars().enumerate() {
					let (written, label) = match c {
						',' => ("{,}".to_string(), "comma"),
						'.' => (".".to_string(), "decimal point"),
						c => (c.to_string(), "digit"),
					};
					self.w.push(&written, node.id, Part::Char(i as u32), label);
				}
				self.w.push("}", node.id, Part::Extra, "right brace");
				self.after_word = false;
				self.after_digit = false;
				self.after_function = false;
			}
			NodeKind::Number(text) => {
				self.settle();
				let digits_and_points = !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit() || b == b'.');
				if digits_and_points || is_grouped_number(text) || (digits_follow && sym::is_numeral_start(text)) {
					let joins = self.after_mark.take() == Some('.');
					if self.after_digit || self.after_function || joins {
						self.w.push(" ", node.id, Part::Extra, "space");
					}
					for (i, c) in text.chars().enumerate() {
						// A comma that groups digits is written `{,}`, so that TeX does not set it as punctuation.
						let (written, label) = match c {
							',' => ("{,}".to_string(), "comma"),
							'.' => (".".to_string(), "decimal point"),
							c => (c.to_string(), "digit"),
						};
						self.w.push(&written, node.id, Part::Char(i as u32), label);
					}
					self.after_word = false;
					self.after_digit = true;
					self.after_function = false;
				} else {
					self.problem(
						node,
						format!(
							"the numeral {text} cannot be written in LaTeX as it stands and was left out",
							text = quote(text)
						),
					);
				}
			}
			NodeKind::Identifier(text) if let Some(name) = command_for_function(text) => {
				self.put(&format!("\\{name}"), node.id, Part::Atom, "function name");
				self.after_function = true;
			}
			NodeKind::Identifier(text) => match single_char(text) {
				Some(c) if c.is_ascii_alphabetic() => self.put(text, node.id, Part::Atom, "letter"),
				Some(c) if let Some((face, plain)) = faces::split(c) => {
					let letter = match command_for_identifier(&plain.to_string()) {
						Some(name) => format!("\\{name}"),
						None => plain.to_string(),
					};
					let command = command_for_face(face, !plain.is_ascii());
					self.put(&format!("\\{command}{{{letter}}}"), node.id, Part::Atom, "letter in a typeface");
				}
				Some(c) => match command_for_identifier(text) {
					Some(name) => self.put(&format!("\\{name}"), node.id, Part::Atom, "letter command"),
					None if c.is_alphabetic() || sym::is_shape(text) || sym::is_currency(text) => {
						// Capital Greek letters that look like Latin ones, letters of other alphabets, some shapes, and the euro and cent signs have no command for mathematics.
						self.put(text, node.id, Part::Atom, "letter");
						self.problem(
							node,
							format!(
								"LaTeX has no command for {text}; it was written as the character itself, which needs a Unicode-aware engine",
								text = quote(text)
							),
						);
					}
					None => self.problem(node, format!("{text} is not a letter and was left out", text = quote(text))),
				},
				// A name of several letters, which is upright as a function name is.
				None if text.bytes().all(|b| b.is_ascii_alphabetic()) => {
					self.put(&format!("\\operatorname{{{text}}}"), node.id, Part::Atom, "function name");
					self.after_function = true;
				}
				None => self.problem(
					node,
					format!("the multi-letter name {text} is not supported and was left out", text = quote(text)),
				),
			},
			NodeKind::Text(text) => self.text(node, text, text_spaces, one_text),
			NodeKind::Operator(op) if op == sym::SLASH && one_text.0 => {
				self.w.push("/", node.id, Part::Atom, "operator")
			}
			NodeKind::Operator(op) => self.operator(node, op),
			NodeKind::Group { open, body, close } => {
				// `|` serves if it will be read as it is meant: see `bars`. Otherwise `\lvert` and `\rvert` say which way it faces.
				let plain_bars = is_any_bar_group(node)
					&& body.row_items().is_some_and(ends_operand)
					&& !place.doubtful()
					&& !(place.in_bars && place.after_operand)
					&& !(open == sym::DOUBLE_BAR && place.after_lone_double_bar);
				let delimiter = |print: &str, sided: &'static str| match print {
					sym::BAR if plain_bars => Some("|"),
					sym::BAR => Some(sided),
					sym::DOUBLE_BAR if plain_bars => Some("\\|"),
					sym::DOUBLE_BAR if sided == "\\lvert" => Some("\\lVert"),
					sym::DOUBLE_BAR => Some("\\rVert"),
					_ => delimiter(print),
				};
				// A delimiter that prints nothing is `.` after `\left` or `\right`, and the other one of the pair then needs the other command. Those pair their delimiters, whatever they are, and so they are needed too where something left open inside would take the closing one.
				let tall = |item: &Node| matches!(item.kind, NodeKind::Table { .. });
				let sized = open.is_empty()
					|| close.as_deref() == Some("")
					|| (close.is_some()
						&& (body.ends_open() || body.row_items().is_some_and(|items| items.iter().any(tall))));
				if let Some(table @ Node { kind: NodeKind::Table { columns, closed, .. }, .. }) = body.only_table()
					&& close.is_some() == *closed
					&& let Some(name) = delimited_environment_for(open, close.as_deref(), columns)
				{
					self.table(table, node.id, name, height + 2);
					return;
				}
				if open == "("
					&& close.as_deref() == Some(")")
					&& !sized
					&& let Some([name, argument @ ..]) = body.row_items()
					&& matches!(&name.kind, NodeKind::Identifier(text) if text == sym::MODULO)
					&& !argument.is_empty()
				{
					self.put("\\p", node.id, Part::Open, "modulus command");
					self.w.push(sym::MODULO, name.id, Part::Atom, "function name");
					self.after_word = false;
					self.put("{", node.id, Part::Extra, "left brace");
					self.place = Place::default();
					self.row(argument, height + 2);
					self.put("}", node.id, Part::Close, "right brace");
					return;
				}
				let stack = body.only_stack().filter(|stack| close.is_some() != stack.ends_open());
				if open == "("
					&& close.as_deref().is_none_or(|close| close == ")")
					&& let Some(Node { id, kind: NodeKind::Stack { upper, lower, closed } }) = stack
				{
					self.put("\\binom", node.id, Part::Open, "command for one over another");
					let slots = [Slot::Upper, Slot::Lower];
					self.two_arguments(*id, slots, upper, lower.as_deref(), *closed, height + 2);
					return;
				}
				if sized {
					let side = |sign: &str| match sign {
						"" => Some("."),
						sym::BAR => Some("|"),
						sym::DOUBLE_BAR => Some("\\|"),
						sign => self::delimiter(sign),
					};
					match side(open) {
						Some(text) => self.put(&format!("\\left{text}"), node.id, Part::Open, "left delimiter"),
						None => self.problem(
							node,
							format!("the delimiter {open} is not supported and was left out", open = quote(open)),
						),
					}
					self.place = Place::inside(open);
					self.in_braces = false;
					self.items(body, height + 1);
					if let Some(close) = close {
						match side(close) {
							Some(text) => self.put(&format!("\\right{text}"), node.id, Part::Close, "right delimiter"),
							None => self.problem(
								node,
								format!(
									"the delimiter {close} is not supported and was left out",
									close = quote(close)
								),
							),
						}
					}
					return;
				}
				if close.as_ref().is_some_and(|close| {
					close != open && [open, close].iter().any(|sign| *sign == sym::BAR || *sign == sym::DOUBLE_BAR)
				}) {
					self.problem(
						node,
						"a vertical bar paired with another delimiter will not be read as a pair".into(),
					);
				}
				match delimiter(open, "\\lvert") {
					Some(text) => self.put(text, node.id, Part::Open, "left delimiter"),
					None => self.problem(
						node,
						format!("the delimiter {open} is not supported and was left out", open = quote(open)),
					),
				}
				self.place = Place::inside(open);
				self.in_braces = open == "{";
				self.items(body, height + 1);
				if let Some(close) = close {
					match delimiter(close, "\\rvert") {
						Some(text) => self.put(text, node.id, Part::Close, "right delimiter"),
						None => self.problem(
							node,
							format!("the delimiter {close} is not supported and was left out", close = quote(close)),
						),
					}
				}
			}
			NodeKind::Fraction { numerator, denominator, closed } => {
				self.put("\\frac", node.id, Part::Open, "fraction command");
				let slots = [Slot::Numerator, Slot::Denominator];
				self.two_arguments(node.id, slots, numerator, denominator.as_deref(), *closed, height);
			}
			NodeKind::Stack { upper, lower, closed } => {
				let command = "\\genfrac{}{}{0pt}{}";
				self.put(command, node.id, Part::Open, "command for one over another");
				let slots = [Slot::Upper, Slot::Lower];
				self.two_arguments(node.id, slots, upper, lower.as_deref(), *closed, height);
			}
			NodeKind::Table { columns, .. } => self.table(node, node.id, environment_for(columns), height),
			NodeKind::Radical { index, radicand, closed } => {
				self.put("\\sqrt", node.id, Part::Open, "root command");
				// The same goes for an index with nothing after it.
				let mut now = true;
				if let Some(index) = index {
					now = *closed || !radicand.is_empty_row() || !index.ends_open();
					self.put("[", node.id, Part::Before(Slot::Index), "left bracket");
					self.items(index, height + 1);
					self.put_if(now, "]", node.id, Part::After(Slot::Index), "right bracket");
				}
				self.put_if(now, "{", node.id, Part::Before(Slot::Radicand), "left brace");
				self.items(radicand, height + 1);
				self.put_if(*closed, "}", node.id, Part::Close, "right brace");
			}
			NodeKind::Scripts { base, sub, sup, open } => {
				// A base that is several items, or is itself a scripted expression, needs braces to stay one base.
				let braces = matches!(base.kind, NodeKind::Row(_) | NodeKind::Scripts { .. }) || ends_in_limits(base);
				if braces {
					self.put("{", base.id, Part::Extra, "left brace");
				} else {
					self.place = place;
				}
				if is_bar(base) && place.fits_single_bar() {
					// "Evaluated at". `\mid` would be spaced as a relation.
					self.put("|", base.id, Part::Atom, "operator");
				} else {
					self.text_spaces = (text_spaces.0, false);
					self.node(base, height + 1);
				}
				if braces {
					self.put("}", base.id, Part::Extra, "right brace");
				} else if has_limits(base, sym::takes_limits)
					&& (sub.is_some() || !sup.as_deref().is_some_and(is_primes))
				{
					// TeX would put the scripts under and over it.
					self.put("\\nolimits", node.id, Part::Extra, "limits command");
				}
				// Primes that begin the superscript are written `'`, which TeX reads as `^\prime` and joins to a `^` that follows.
				let sup_items = sup.as_deref().and_then(Node::row_items).unwrap_or(&[]);
				// An open script is written with its brace even if there is nothing in it but primes.
				let open = open.filter(|_| !self.close_unclosed);
				let primes = match leading_primes(sup_items) {
					all if all == sup_items.len() && open == Some(Slot::Superscript) => 0,
					primes => primes,
				};
				for prime in &sup_items[..primes] {
					let count = match &prime.kind {
						NodeKind::Operator(op) => prime_count(op),
						_ => 0,
					};
					self.put(&"'".repeat(count), prime.id, Part::Atom, "prime");
				}
				let sub = sub.as_deref().and_then(Node::row_items).map(|items| (Slot::Subscript, items));
				let sup = sup.is_some().then_some((Slot::Superscript, &sup_items[primes..]));
				let sup = sup.filter(|(_, items)| primes == 0 || !items.is_empty());
				// What follows an open script is part of it, so it goes last.
				let order = if open == Some(Slot::Subscript) { [sup, sub] } else { [sub, sup] };
				for (slot, items) in order.into_iter().flatten() {
					self.script(slot, items, open != Some(slot), node.id, height);
				}
				// `\sin^2 x`, not `\sin^2x`.
				self.after_function = matches!(&base.kind, NodeKind::Identifier(t) if is_function_name(t));
			}
			NodeKind::Modified { base, under, over, open } => {
				self.modified(node, base, [under, over].map(|row| row.as_deref()), *open, height);
			}
			NodeKind::Unknown { notation: Notation::Latex, text } => {
				self.put(text, node.id, Part::Atom, "unrecognized")
			}
			NodeKind::Unknown { notation, text } => {
				self.problem(
					node,
					format!(
						"{text} was not understood as {notation} and was left out of the LaTeX",
						text = quote(text)
					),
				);
			}
		}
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
		fn row_items(row: Option<&Node>) -> Option<&[Node]> {
			row.and_then(Node::row_items)
		}
		// `\varlimsup` and `\varliminf` are the name and its bar.
		let bar = match &base.kind {
			NodeKind::Identifier(name) if name == sym::LIMIT => [over, under].map(|row| row.and_then(bars) == Some(1)),
			_ => [false, false],
		};
		let (named, rest) = match bar {
			[true, _] => (Some("\\varlimsup"), [under, None]),
			[_, true] if over.is_none() => (Some("\\varliminf"), [None, None]),
			_ => (None, [under, over]),
		};
		let plain = |row: &Node, slot| open == Some(slot) || !is_accent(row);
		let plain =
			rest[0].is_none_or(|row| plain(row, Slot::Under)) && rest[1].is_none_or(|row| plain(row, Slot::Over));
		let integral = matches!(&base.kind, NodeKind::Operator(op) if sym::is_integral(op));
		if (has_limits(base, sym::takes_limits) || integral || ends_in_brace(base)) && open != Some(Slot::Base) && plain
		{
			match named {
				Some(command) => self.put(command, base.id, Part::Atom, "function name"),
				None => self.node(base, height + 1),
			}
			if integral {
				self.put("\\limits", node.id, Part::Extra, "limits command");
			}
			let under = row_items(rest[0]).map(|items| (Slot::Under, items));
			let over = row_items(rest[1]).map(|items| (Slot::Over, items));
			let order = if open == Some(Slot::Under) { [over, under] } else { [under, over] };
			for (slot, items) in order.into_iter().flatten() {
				self.script(slot, items, open != Some(slot), node.id, height);
			}
			self.after_function = is_function_base(base);
			return;
		}
		// Otherwise each is a command around the rest, and one that is open has to be the innermost.
		let letter = is_single_token(base);
		let mut commands: Vec<(Slot, &Node)> = Vec::new();
		commands.extend(over.map(|row| (Slot::Over, row)));
		commands.extend(under.map(|row| (Slot::Under, row)));
		let mut closing = Vec::new();
		for (at, &(slot, row)) in commands.iter().enumerate() {
			let inner = at + 1 == commands.len();
			let closed = !(inner && open == Some(Slot::Base));
			let marks = row_items(Some(row)).unwrap_or_default();
			let accent = match (bars(row), only_sign(row)) {
				_ if open == Some(slot) => None,
				(Some(_), _) => command_for_accent(slot, sym::MACRON, letter && inner && marks.len() == 1),
				(None, Some(sign)) => command_for_accent(slot, sign, letter && inner),
				_ => None,
			};
			if let Some(name) = accent {
				for mark in marks {
					self.put(&format!("\\{name}"), mark.id, Part::Atom, "accent command");
					self.put("{", mark.id, Part::Extra, "left brace");
					closing.push((mark.id, Part::Extra, closed));
				}
				continue;
			}
			// The marks with no command of their own for going under.
			let over = only_sign(row).filter(|sign| matches!(*sign, sym::HAT | sym::CARON));
			if slot == Slot::Under
				&& open != Some(slot)
				&& let Some(name) = over.and_then(|sign| command_for_accent(Slot::Over, sign, true))
				&& let [mark] = marks
			{
				self.put(&format!("\\underaccent{{\\{name}}}"), mark.id, Part::Atom, "accent command");
				self.put("{", mark.id, Part::Extra, "left brace");
				closing.push((mark.id, Part::Extra, closed));
				continue;
			}
			let command = if slot == Slot::Over { "\\overset" } else { "\\underset" };
			self.put(command, node.id, Part::Open, "command");
			self.put("{", node.id, Part::Before(slot), "left brace");
			match marks {
				[Node { id, kind: NodeKind::Operator(op) }] if mark_command(op).is_some() => {
					self.put(mark_command(op).unwrap_or_default(), *id, Part::Atom, "operator command");
				}
				_ => self.row(marks, height + 2),
			}
			self.put_if(open != Some(slot), "}", node.id, Part::After(slot), "right brace");
			if open == Some(slot) && base.is_empty_row() {
				continue;
			}
			self.put("{", node.id, Part::Before(Slot::Base), "left brace");
			closing.push((node.id, Part::Close, closed));
		}
		self.items(base, height + 1);
		for (id, part, closed) in closing.into_iter().rev() {
			self.put_if(closed, "}", id, part, "right brace");
		}
	}

	fn script(&mut self, slot: Slot, items: &[Node], closed: bool, id: NodeId, height: usize) {
		let (mark, label) = match slot {
			Slot::Subscript | Slot::Under => ("_", "subscript mark"),
			_ => ("^", "superscript mark"),
		};
		self.put(mark, id, Part::Before(slot), label);
		if let [only] = items
			&& is_single_token(only)
			&& closed
		{
			self.node(only, height + 2);
			return;
		}
		self.put("{", id, Part::Extra, "left brace");
		self.row(items, height + 2);
		let now = closed && !items.last().is_some_and(Node::ends_open);
		self.put_if(now, "}", id, Part::After(slot), "right brace");
	}

	/// Text goes in `\text`, with the spaces that print needs around it.
	fn text(&mut self, node: &Node, text: &str, (before, after): (bool, bool), (goes_on, more): (bool, bool)) {
		if text.contains(['\\', '^', '~']) {
			self.problem(
				node,
				format!("the text {text} cannot be written in \\text and was left out", text = quote(text)),
			);
			return;
		}
		if !goes_on {
			self.put("\\text", node.id, Part::Extra, "text command");
			self.put("{", node.id, Part::Extra, "left brace");
		}
		if before {
			self.w.push(" ", node.id, Part::Extra, "space");
		}
		let mut chars = text.chars().enumerate().peekable();
		while let Some((i, c)) = chars.next() {
			let escape = if matches!(c, '{' | '}' | '$' | '%' | '#' | '&' | '_') { "\\" } else { "" };
			// TeX's fonts make `--` a dash and `''` a closing quotation mark: an empty group between keeps them apart.
			let apart =
				if matches!(c, '-' | '\'') && chars.peek().is_some_and(|&(_, next)| next == c) { "{}" } else { "" };
			self.w.push_text_char(i, c, &format!("{escape}{c}{apart}"), node.id);
		}
		if after {
			self.w.push(" ", node.id, Part::Extra, "space");
		}
		if !more {
			self.put("}", node.id, Part::Extra, "right brace");
		}
	}

	fn operator(&mut self, node: &Node, op: &str) {
		if op == sym::MINUS {
			self.put("-", node.id, Part::Atom, "operator");
		} else if let Some(text) = text_mark(op) {
			// Mathematics has no such marks of its own.
			self.put("\\text", node.id, Part::Extra, "text command");
			self.put("{", node.id, Part::Extra, "left brace");
			let label = match op {
				sym::HYPHEN => "hyphen",
				_ if sym::is_dash(op) => "dash",
				_ => "quotation mark",
			};
			self.put(text, node.id, Part::Atom, label);
			self.put("}", node.id, Part::Extra, "right brace");
		} else if op == sym::BAR {
			// A plain `|` could be read as one of a pair.
			self.put("\\mid", node.id, Part::Atom, "operator command");
		} else if op == sym::BLANK {
			if self.w.text.ends_with("\\_") {
				// Two blanks, and not a longer one.
				self.put(" ", node.id, Part::Extra, "space");
			}
			self.put("\\_\\_\\_", node.id, Part::Atom, "blank");
		} else if op == sym::DOUBLE_BAR {
			self.put("\\|", node.id, Part::Atom, "operator command");
		} else if op == sym::COLON && self.spelled_out.contains(&node.id) {
			self.put("\\colon", node.id, Part::Atom, "operator command");
		} else if op == sym::COLON || op == sym::RATIO || op == sym::PROPORTION {
			self.put(if op == sym::PROPORTION { "::" } else { ":" }, node.id, Part::Atom, "operator");
			self.after_mark = Some(':');
		} else if let Some(name) = without_negation(op)
			// Negated arrows and `∄` have commands of their own.
			.filter(|_| op != sym::NOT_EQUAL && op != sym::NOT_ELEMENT && op != sym::NOT_EXISTS && !sym::is_arrow(op))
			.and_then(command_for_operator)
		{
			let plain = matches!(op, sym::NOT_LESS | sym::NOT_GREATER).then(|| without_negation(op)).flatten();
			let text = plain.map_or_else(|| format!("\\not\\{name}"), |sign| format!("\\not{sign}"));
			self.put(&text, node.id, Part::Atom, "operator command");
		} else if let Some(name) = command_for_operator(op).filter(|_| op != "<" && op != ">") {
			self.put(&format!("\\{name}"), node.id, Part::Atom, "operator command");
		} else if let Some(text) = delimiter(op) {
			self.put(text, node.id, Part::Atom, "delimiter");
		} else if op == sym::PERIOD {
			// Straight after a numeral it would be a decimal point.
			let braces = self.after_digit;
			if braces {
				self.put("{", node.id, Part::Extra, "left brace");
			}
			self.put(op, node.id, Part::Atom, "operator");
			if braces {
				self.put("}", node.id, Part::Extra, "right brace");
			} else {
				self.after_mark = Some('.');
			}
		} else if matches!(op, "+" | "=" | "<" | ">" | "/" | "!" | "," | ";" | "?") {
			self.put(op, node.id, Part::Atom, "operator");
		} else if prime_count(op) > 1 {
			self.put(&"\\prime".repeat(prime_count(op)), node.id, Part::Atom, "operator command");
		} else if let Some((base, under, over)) = modified::decompose(op) {
			// LaTeX has no command for it, as for `≟`.
			let mut text = String::new();
			for (place, sign) in [("under", under), ("over", over)] {
				if let Some(sign) = sign {
					let sign = command_for_operator(sign).map_or_else(|| sign.to_string(), |name| format!("\\{name}"));
					text.push_str(&format!("\\{place}set{{{sign}}}{{"));
				}
			}
			text.push_str(base);
			text.push_str(&"}".repeat(usize::from(under.is_some()) + usize::from(over.is_some())));
			self.put(&text, node.id, Part::Atom, "operator");
		} else if operator_class(op) != OperatorClass::Invisible {
			self.problem(node, format!("the sign {op} is not supported and was left out", op = quote(op)));
		}
	}
}

/// How a quotation mark or a dash is written in text.
fn text_mark(op: &str) -> Option<&'static str> {
	match op {
		sym::OPEN_QUOTE => Some("``"),
		sym::CLOSE_QUOTE => Some("''"),
		sym::OPEN_SINGLE_QUOTE => Some("`"),
		sym::CLOSE_SINGLE_QUOTE => Some("'"),
		sym::OPEN_ANGLE_QUOTE => Some(sym::OPEN_ANGLE_QUOTE),
		sym::CLOSE_ANGLE_QUOTE => Some(sym::CLOSE_ANGLE_QUOTE),
		sym::HYPHEN => Some("-"),
		sym::DASH => Some("--"),
		sym::EM_DASH => Some("---"),
		_ => None,
	}
}

/// How a delimiter is written.
fn delimiter(print: &str) -> Option<&'static str> {
	match print {
		"(" => Some("("),
		")" => Some(")"),
		"[" => Some("["),
		"]" => Some("]"),
		"{" => Some("\\{"),
		"}" => Some("\\}"),
		sym::OPEN_ANGLE => Some("\\langle"),
		sym::CLOSE_ANGLE => Some("\\rangle"),
		sym::OPEN_FLOOR => Some("\\lfloor"),
		sym::CLOSE_FLOOR => Some("\\rfloor"),
		sym::OPEN_CEILING => Some("\\lceil"),
		sym::CLOSE_CEILING => Some("\\rceil"),
		_ => None,
	}
}
