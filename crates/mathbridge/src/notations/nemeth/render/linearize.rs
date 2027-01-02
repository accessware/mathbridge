//! The first step: the tree as a list of tokens, each at its level.

use std::collections::HashMap;

use super::{
	BASELINE, BrailleEncoding, COMPARISON_SIGNS, Cell, Diagnostic, DiagnosticCode, Face, GROUPING_SIGNS, Kind, Laid,
	LevelId, Levels, Node, NodeId, NodeKind, Notation, OPERATION_SIGNS, OperatorClass, PREFIX_SIGNS, PUNCTUATION, Part,
	Place, Sign, Slot, Step, Token, bars, compounds, core_sign, delimiter_for, ends_operand, faces, is_abbreviation,
	is_accent, is_bar_group, is_function_name, is_function_word, is_grouped_number, is_joined, is_modified_numeral,
	is_primes, is_text, is_text_sign, is_unit_of_numeral, layers, leading_primes, letters, nem, not_written,
	numeral_length, only_sign, operator_class, prime_count, sign_for, single_char, sym,
};
use crate::{
	diag::quote,
	spatial::{self, LeftOut, Plan},
	tree::are_aligned_equations,
};

/// The cells of a string of ASCII braille from the tables.
pub(super) fn cells(ascii: &str) -> Vec<Cell> {
	Cell::of_table(ascii)
}

fn is_whole_number(node: &Node) -> bool {
	matches!(&node.kind, NodeKind::Number(t) if !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit()))
}

/// True if a fraction part is a whole number, or has not been written yet.
fn whole_or_absent(part: Option<&Node>) -> bool {
	match part.map(|p| p.row_items()) {
		None => true,
		Some(Some([])) => true,
		Some(Some([only])) => is_whole_number(only),
		Some(_) => false,
	}
}

/// How complex a fraction is: 0 for a simple fraction, 1 for a complex one, 2 for a hypercomplex one, and so on.
///
/// Rule 13.1: a simple fraction has no fractions in its numerator or denominator "except possibly at the superscript or subscript level". Rule 13.5 and 13.7: a complex fraction contains a simple one, and a hypercomplex fraction contains a complex one, with the same exception. Example 13-25 shows that a fraction written with a slash counts too.
fn fraction_order(node: &Node, budget: usize) -> usize {
	let NodeKind::Fraction { numerator, denominator, .. } = &node.kind else { return 0 };
	[Some(numerator.as_ref()), denominator.as_deref()]
		.into_iter()
		.flatten()
		.filter_map(|part| contained_order(part, budget))
		.max()
		.map_or(0, |inner| inner + 1)
}

/// The highest order among the fractions written inside `node` and not at a script level, if there are any.
fn contained_order(node: &Node, budget: usize) -> Option<usize> {
	let budget = budget.checked_sub(1)?;
	match &node.kind {
		NodeKind::Fraction { .. } => Some(fraction_order(node, budget)),
		NodeKind::Operator(op) if op == sym::SLASH => Some(0),
		NodeKind::Row(items) => items.iter().filter_map(|n| contained_order(n, budget)).max(),
		NodeKind::Group { body, .. } => contained_order(body, budget),
		NodeKind::Stack { upper, lower, .. } => {
			[Some(upper), lower.as_ref()].into_iter().flatten().filter_map(|n| contained_order(n, budget)).max()
		}
		NodeKind::Radical { index, radicand, .. } => {
			index.iter().map(|i| i.as_ref()).chain([radicand.as_ref()]).filter_map(|n| contained_order(n, budget)).max()
		}
		// The scripts themselves are at another level and do not count.
		NodeKind::Scripts { base, .. } | NodeKind::Modified { base, .. } => contained_order(base, budget),
		_ => None,
	}
}

/// The cells of a numeral: digits, a decimal point (Rule 3.2), and commas that group the digits (Rule 8.6.2).
fn numeral_cells(text: &str) -> Vec<Cell> {
	text.bytes()
		.map(|b| match b {
			b'.' => nem::DOTS46,
			b',' => nem::DOT6,
			digit => nem::digit_cell(digit),
		})
		.collect()
}

/// True if the last thing written for `node` is a level indicator.
fn ends_in_empty_script(node: &Node, budget: usize) -> bool {
	let Some(budget) = budget.checked_sub(1) else { return false };
	let goes_on = match &node.kind {
		NodeKind::Row(_) | NodeKind::Group { close: None, .. } => true,
		NodeKind::Fraction { closed, .. } | NodeKind::Stack { closed, .. } | NodeKind::Radical { closed, .. } => {
			!closed
		}
		// Primes are written before a subscript.
		NodeKind::Scripts { sub, sup, .. }
			if [sup.as_ref().filter(|sup| !is_primes(sup)), sub.as_ref()]
				.into_iter()
				.flatten()
				.next()
				.is_some_and(|script| script.is_empty_row()) =>
		{
			return true;
		}
		NodeKind::Scripts { .. } | NodeKind::Modified { open: Some(_), .. } => true,
		_ => false,
	};
	// Past an empty radicand, to the index before it.
	let last = node.children().rev().map(|(_, child)| child).find(|child| !child.is_empty_row());
	goes_on && last.is_some_and(|last| ends_in_empty_script(last, budget))
}

fn is_comma(node: &Node) -> bool {
	matches!(&node.kind, NodeKind::Operator(op) if op == sym::COMMA)
}

/// True if a sign of comparison, or a mark of punctuation other than the comma, is written anywhere inside `node`.
fn rules_out_list(node: &Node, budget: usize) -> bool {
	let Some(budget) = budget.checked_sub(1) else { return false };
	match &node.kind {
		NodeKind::Operator(op) => operator_class(op) == OperatorClass::Comparison || sym::is_punctuation(op),
		// A question mark that stands for an operand is not punctuation.
		NodeKind::Row(items) => items.iter().enumerate().any(|(i, item)| {
			let omission = matches!(&item.kind, NodeKind::Operator(op) if op == sym::QUESTION);
			!(omission && !ends_operand(&items[..i])) && rules_out_list(item, budget)
		}),
		_ => node.children().any(|(_, child)| rules_out_list(child, budget)),
	}
}

fn holds_text(node: &Node, budget: usize) -> bool {
	let Some(budget) = budget.checked_sub(1) else { return false };
	is_text(node) || node.children().any(|(_, child)| holds_text(child, budget))
}

/// Rule 3.5.1: an enclosed list is a sequence of items inside grouping signs, separated by commas, with no sign of comparison in it, no other mark of punctuation, and no word or abbreviation. Rule 3.5.4 lets set notation, which is in braces, have words. `body` is what the grouping signs enclose, and `open` is the first of them.
///
/// A group that has not been closed yet is judged by what it holds so far, so that the braille does not change when its closing sign arrives.
fn is_enclosed_list(open: &str, body: &Node, budget: usize) -> bool {
	body.row_items().is_some_and(|items| items.iter().any(is_comma))
		&& !rules_out_list(body, budget)
		&& (open == "{" || !holds_text(body, budget))
}

pub(super) struct Linearizer {
	/// What is written next is all there is in parentheses, and is one thing over another: a binomial coefficient.
	pub(super) binomial: bool,
	/// The encoding braille input is read in, if one was given.
	pub(super) input: Option<BrailleEncoding>,
	pub(super) tokens: Vec<Token>,
	pub(super) levels: Levels,
	pub(super) problems: Vec<(DiagnosticCode, NodeId, String)>,
	/// Readings the braille will not keep apart.
	pub(super) ambiguities: Vec<Diagnostic>,
	/// The vertical bars with no partner yet, and how many tokens there were after what they hold.
	pub(super) unclosed_bars: Vec<(NodeId, usize)>,
	/// The bars that mean "such that" and would be read as left ones if nothing came after them, and how many tokens there were then.
	pub(super) late_bars: Vec<(NodeId, usize)>,
	/// The bars that mean "such that" while a single bar before them is still open, and how many tokens there were then. Only a space after them shows that they are not its partner.
	pub(super) inner_bars: Vec<(NodeId, usize)>,
	/// The unspaced single bars after an ellipsis, whose space comes before them, and how many tokens there were then. With a space after it too, such a bar would be read as "such that".
	pub(super) spaced_bars: Vec<(NodeId, usize)>,
	pub(super) close_unclosed: bool,
	pub(super) max_height: usize,
	/// The next row to be flattened is the body of an enclosed list.
	pub(super) list_row: bool,
	/// The item being flattened stands directly in an enclosed list.
	pub(super) in_list: bool,
	/// A function name has been written whose space is still to be placed: its level and node.
	pub(super) owed_space: Option<(LevelId, NodeId)>,
	/// The same for a word: its level and node, and the token that marks the place.
	pub(super) owed_word: Option<(LevelId, NodeId, Kind)>,
	/// What is being flattened is in the scripts of a function name, with only other scripts in between.
	pub(super) in_function_script: bool,
	/// Where the node flattened next stands, as far as vertical bars care.
	pub(super) place: Place,
	/// The numeral flattened next has digits after it that have something over or under them, so that it may be no more than a decimal point.
	pub(super) digits_follow: bool,
	/// The text flattened next is one word with the numeral before it.
	pub(super) joined: bool,
	/// The item before the one flattened next has scripts.
	pub(super) after_scripts: bool,
	/// The sign flattened next has something over or under it that is not a mark, such as a bar.
	pub(super) limited: bool,
	/// Something has been written that is best checked by reading it.
	pub(super) doubtful: bool,
	/// The tables that there is a line for, each with whether no grouping signs are around it but its own.
	pub(super) on_the_line: HashMap<NodeId, bool>,
	pub(super) plan: Plan,
	/// A matrix with one row has been written with grouping signs of ordinary size.
	pub(super) ordinary: bool,
	pub(super) tables: Vec<Laid>,
}

impl Linearizer {
	/// The tokens that `write` adds, which are a line or an entry of a table, and so end with nothing after them.
	pub(super) fn line(&mut self, write: impl FnOnce(&mut Self)) -> Vec<Token> {
		let outer = std::mem::take(&mut self.tokens);
		let unclosed_bars = std::mem::take(&mut self.unclosed_bars);
		let late_bars = std::mem::take(&mut self.late_bars);
		let inner_bars = std::mem::take(&mut self.inner_bars);
		let spaced_bars = std::mem::take(&mut self.spaced_bars);
		let (list_row, in_list) = (std::mem::take(&mut self.list_row), std::mem::take(&mut self.in_list));
		let place = std::mem::take(&mut self.place);
		let owed = (self.owed_space.take(), self.owed_word.take());
		write(self);
		self.settle_bars();
		self.unclosed_bars = unclosed_bars;
		self.late_bars = late_bars;
		self.inner_bars = inner_bars;
		self.spaced_bars = spaced_bars;
		(self.list_row, self.in_list, self.place) = (list_row, in_list, place);
		(self.owed_space, self.owed_word) = owed;
		std::mem::replace(&mut self.tokens, outer)
	}

	/// Reports the bars that will be read differently because of what comes after them, now that all of it is known.
	fn settle_bars(&mut self) {
		// A bar with no partner is read as still open only if nothing but the end comes after what it holds.
		for (node, end) in std::mem::take(&mut self.unclosed_bars) {
			if self.tokens[end..].iter().any(|t| !t.cells.is_empty()) {
				self.bars_misread(node);
			}
		}
		for (node, end) in std::mem::take(&mut self.late_bars) {
			if self.tokens[end..].iter().all(|t| t.cells.is_empty()) {
				self.bar_misread(node);
			}
		}
		for (node, end) in std::mem::take(&mut self.inner_bars) {
			let next = self.tokens[end..].iter().find(|t| !t.cells.is_empty());
			if next.is_some_and(|t| {
				t.kind.compares()
					|| matches!(
						t.kind,
						Kind::Comma { .. } | Kind::CloseGroup | Kind::CloseIndicator | Kind::EndComparison
					)
			}) {
				self.bar_misread(node);
			}
		}
		for (node, end) in std::mem::take(&mut self.spaced_bars) {
			let next = self.tokens[end..].iter().find(|t| !t.cells.is_empty());
			if next.is_some_and(|t| {
				t.kind.compares() || matches!(t.kind, Kind::Ellipsis { .. } | Kind::Comma { .. } | Kind::CloseGroup)
			}) {
				self.ambiguities.push(
					Diagnostic::for_node(
						DiagnosticCode::AmbiguousSymbol,
						node,
						"with a space before it and one due after it, this vertical bar will be read as \"such that\"",
					)
					.with_alternatives(&["the single bar that was meant"]),
				);
			}
		}
	}

	/// A matrix, a definition by cases, or the like, in its delimiters (Rules 19.6, 25.8, and 25.10).
	fn table(&mut self, node: &Node, table: &Node, open: &str, close: Option<&str>, height: usize) {
		if let Plan::LeaveOut(why) = &self.plan {
			return self.unsupported(node, why.message());
		}
		let Some(&outermost) = self.on_the_line.get(&table.id) else {
			return self.unsupported(node, LeftOut::NoLines.message());
		};
		let cases = operator_class(open) == OperatorClass::Open && close.is_some_and(str::is_empty);
		let (Some(open_sign), true) = (nem::enlarged(open), cases || close != Some("")) else {
			return self.unsupported(node, LeftOut::Delimiters.message());
		};
		let close_sign = match close {
			_ if cases => None,
			Some(close) => match nem::enlarged(close) {
				Some(sign) => Some(sign),
				None => return self.unsupported(node, LeftOut::Delimiters.message()),
			},
			None => nem::enlarged(nem::partner(open)),
		};
		let aligned = matches!(&table.kind, NodeKind::Table { columns, .. } if are_aligned_equations(columns));
		let table = spatial::run_together(table, cases);
		let NodeKind::Table { rows, columns, .. } = &table.kind else { return };
		let statements = cases || (aligned && columns.len() == 1) || spatial::are_statements(&table);
		// Rule 19.6 has enlarged signs for what is arranged on two or more lines, and a matrix with one row is not (Example 26-64).
		let ordinary = |print: Option<&str>| {
			let sign = print.and_then(nem::delimiter_for).filter(|sign| sign.print != sym::BAR)?;
			Some((cells(sign.braille), sign.name))
		};
		let (mut open_sign, mut close_sign) = (open_sign, close_sign);
		if let ([only], Some(open), Some(close)) = (rows.as_slice(), ordinary(Some(open)), ordinary(close))
			&& !columns.iter().any(|column| column.rule)
			&& spatial::stand_apart(&only.iter().filter_map(Node::row_items).collect::<Vec<_>>())
			&& only.iter().all(|cell| !cell.is_empty_row())
			&& outermost
			&& matches!(self.plan, Plan::Lines)
		{
			(open_sign, close_sign) = (open, Some(close));
			self.ordinary = true;
		}
		let closed = cases || close.is_some();
		let rows = rows
			.iter()
			.map(|cells| {
				let entry = |cell: &Node| {
					let items = cell.row_items().unwrap_or(std::slice::from_ref(cell));
					(cell.id, self.line(|lin| lin.row(items, BASELINE, 0, height + 3)))
				};
				cells.iter().map(entry).collect()
			})
			.collect();
		self.push(Kind::OpenGroup, open_sign.0.clone(), BASELINE, node.id, Part::Open, open_sign.1);
		self.push(Kind::Table(self.tables.len()), Vec::new(), BASELINE, table.id, Part::Extra, "");
		if let Some((cells, name)) = close_sign.clone().filter(|_| closed) {
			self.push(Kind::CloseGroup, cells, BASELINE, node.id, Part::Close, name);
		}
		self.tables.push(Laid {
			group: node.id,
			table: table.id,
			open: open_sign,
			close: close_sign,
			closed,
			rows,
			rules: columns.iter().map(|column| column.rule).collect(),
			statements,
		});
	}

	fn push(&mut self, kind: Kind, cells: Vec<Cell>, level: LevelId, node: NodeId, part: Part, label: &'static str) {
		self.tokens.push(Token { kind, cells, level, node, part, label });
	}

	fn sign(&mut self, kind: Kind, sign: &Sign, level: LevelId, node: NodeId, part: Part) {
		self.push(kind, cells(sign.braille), level, node, part, sign.name);
	}

	fn unsupported(&mut self, node: &Node, what: String) {
		self.problems.push((DiagnosticCode::NotRepresentable, node.id, what));
	}

	/// Rule 7.2.1: a letter in a typeface has its typeform indicator and then, always, its alphabetic indicator. A German letter (Rule 6.2) has only the German-letter indicator.
	fn styled_letter(&mut self, node: &Node, face: Face, plain: char, level: LevelId) {
		let Some(spelling) = letters::letter_spelling(plain) else {
			let message = format!(
				"{plain} in {} type is not a letter this crate writes; it was left out",
				face.name(),
				plain = quote(plain)
			);
			return self.unsupported(node, message);
		};
		let typeform = nem::TYPEFORMS.iter().find(|(f, _)| *f == face).map_or("", |(_, braille)| braille);
		let mut cells = cells(typeform);
		match (face, spelling.greek) {
			(Face::Fraktur, _) => {}
			(_, true) => cells.push(nem::DOTS46),
			(_, false) => cells.push(nem::SUBSCRIPT),
		}
		if spelling.capital {
			cells.push(nem::DOT6);
		}
		cells.push(spelling.cell);
		if face == Face::Fraktur && cells == self::cells("_L") {
			let message = "a German l is the same braille as the identity sign";
			self.problems.push((DiagnosticCode::AmbiguousSymbol, node.id, message.to_string()));
		}
		// The indicators are always there, so nothing around it calls for an English-letter indicator, as a plain letter's neighbours may.
		let kind = Kind::Letter { english: false, list_item: self.in_list };
		let label = match face {
			Face::Bold => "boldface letter",
			Face::DoubleStruck => "barred letter",
			Face::Script => "script letter",
			Face::SansSerif => "sans-serif letter",
			Face::Fraktur => "German letter",
		};
		self.push(kind, cells, level, node.id, Part::Atom, label);
	}

	/// A child slot, which should be a row.
	fn slot(&mut self, slot: &Node, level: LevelId, radicals: usize, height: usize) {
		match slot.row_items() {
			Some(items) => self.row(items, level, radicals, height + 1),
			None => {
				self.list_row = false;
				self.in_list = false;
				self.node(slot, None, level, radicals, height);
				self.settle_function_space();
			}
		}
	}

	pub(super) fn row(&mut self, items: &[Node], level: LevelId, radicals: usize, height: usize) {
		let list = std::mem::take(&mut self.list_row);
		let mut place = std::mem::take(&mut self.place);
		for (i, item) in items.iter().enumerate() {
			self.place = place;
			place.pass_in_braille(item);
			let previous = i.checked_sub(1).map(|j| &items[j]);
			self.in_list = list;
			self.digits_follow = items.get(i + 1).is_some_and(is_modified_numeral);
			self.joined = previous.is_some_and(|before| is_joined(before, item));
			self.after_scripts = previous.is_some_and(|before| matches!(before.kind, NodeKind::Scripts { .. }));
			self.node(item, previous, level, radicals, height);
			if items.get(i + 1).is_some_and(|next| is_joined(item, next)) {
				self.owed_word = None;
			}
			self.settle_function_space();
		}
		self.in_list = false;
	}

	/// Rule 18.4.1: the space after a function name follows whatever the name carries. This is called when an item is finished, which is after the scripts of a function name that is their base.
	pub(super) fn settle_function_space(&mut self) {
		if let Some((level, node)) = self.owed_space.take() {
			self.push(Kind::FunctionSpace, Vec::new(), level, node, Part::Extra, "");
		}
		if let Some((level, node, kind)) = self.owed_word.take() {
			self.push(kind, Vec::new(), level, node, Part::Extra, "");
		}
	}

	/// The words of a [`NodeKind::Text`]. Rule 4.6.8.b: no contractions are used in words that are part of the mathematics, and Rule 10.5 says the same of abbreviations.
	fn text(&mut self, node: &Node, text: &str, level: LevelId) {
		// Marks of punctuation go before all of it or after a word.
		const MARKS: [char; 4] = [',', ';', ':', '?'];
		const BRACKETS: [char; 4] = ['(', ')', '[', ']'];
		let words = text.trim_start_matches(MARKS);
		let leading = &text[..text.len() - words.len()];
		// Words are divided as they are written below, by single spaces, so that what is checked is what is written. A text is made with single spaces between its words, but a tree built by hand can have anything.
		let other = not_written(words, false).map(quote).or_else(|| {
			let written =
				|word: &str| word == "-" || word.contains(|c: char| c.is_ascii_alphanumeric() || is_text_sign(c));
			words.split(' ').find(|word| !word.is_empty() && !written(word)).map(quote)
		});
		if let Some(what) = other {
			self.unsupported(node, format!("the text {text} has {what} in it, and was left out", text = quote(text)));
			return;
		}
		self.marks(node, leading, 0, level);
		let mut at = leading.len();
		let in_phrase = words.trim().contains(' ');
		for word in words.split(' ') {
			let mut rest = word;
			let mut lettered = false;
			let mut after_numeral = false;
			while !rest.is_empty() {
				let from = at + word.len() - rest.len();
				let begins = rest.len() == word.len();
				if !begins {
					// No space comes before the bracket of `word(s)`, or after it.
					self.owed_word = None;
				}
				self.settle_function_space();
				if rest.starts_with(BRACKETS) {
					let (bracket, after) = rest.split_at(1);
					self.bracket(node, bracket, from, level, begins);
					rest = after;
				} else if rest.starts_with(|c| MARKS.contains(&c) || (!begins && c == '.')) {
					self.marks(node, &rest[..1], from, level);
					rest = &rest[1..];
				} else if let Some(sign) = rest.chars().next().filter(|&c| {
					// The hyphen of `-5` is a minus sign.
					let after_word = word[..word.len() - rest.len()].ends_with(|c: char| c.is_ascii_alphanumeric());
					is_text_sign(c) || (c == '-' && !after_word && rest[1..].starts_with(|c: char| c.is_ascii_digit()))
				}) {
					let after = &rest[sign.len_utf8()..];
					// Rule 20.1.2: no space comes before a sign between two things. The one of `at -5` is not.
					if begins && !after.is_empty() {
						self.push(
							Kind::BeforeWord { abbreviation: false },
							Vec::new(),
							level,
							node.id,
							Part::Extra,
							"",
						);
					}
					let first = self.tokens.len();
					let mut place = Place::default();
					place.after_operand = true;
					self.operator(node, sym::canonical_operator(sign.encode_utf8(&mut [0; 4])), level, place);
					for token in self.tokens[first..].iter_mut().filter(|token| token.part == Part::Atom) {
						token.part = Part::Char(from as u32);
					}
					(lettered, after_numeral) = (false, false);
					if !begins && after.is_empty() {
						// The sign of `18+ years` is not between two things.
						self.owed_word =
							Some((level, node.id, Kind::AfterWord { abbreviation: false, function: false }));
					}
					rest = after;
				} else if rest.starts_with(|c: char| c.is_ascii_digit()) {
					let bytes = rest.as_bytes();
					let (numeral, after) = rest.split_at(numeral_length(|k| bytes.get(k).map(|&b| char::from(b))));
					if begins {
						self.push(
							Kind::BeforeWord { abbreviation: false },
							Vec::new(),
							level,
							node.id,
							Part::Extra,
							"",
						);
					}
					let degree = after.strip_prefix(sym::DEGREE);
					if degree.is_some() {
						self.degrees(node, numeral, from, level);
					} else {
						self.push(
							Kind::Number,
							numeral_cells(numeral),
							level,
							node.id,
							Part::Char(from as u32),
							"digit",
						);
					}
					self.owed_word = Some((level, node.id, Kind::AfterWord { abbreviation: false, function: false }));
					after_numeral = !lettered && degree.is_none();
					lettered = true;
					rest = degree.unwrap_or(after);
				} else {
					let ends =
						|c: char| MARKS.contains(&c) || BRACKETS.contains(&c) || c.is_ascii_digit() || is_text_sign(c);
					let body = &rest[..rest.find(ends).unwrap_or(rest.len())];
					// `word(s)` is one word. But Rule 10.6.1 puts a space before the unit of `20yr` (Example 10-39).
					let unit = after_numeral && is_unit_of_numeral(body.trim_end_matches('.'));
					self.joined |= lettered && !unit;
					after_numeral = false;
					lettered = true;
					let before_numeral = rest[body.len()..].starts_with(|c: char| c.is_ascii_digit());
					self.word(node, body, from, level, !before_numeral, in_phrase);
					rest = &rest[body.len()..];
				}
			}
			at += word.len() + 1;
		}
	}

	/// A numeral at `at` in a text, with a degree sign after it: what the same thing outside of a text is.
	fn degrees(&mut self, node: &Node, numeral: &str, at: usize, level: LevelId) {
		let part = |kind| Node { id: node.id, kind };
		let ring = part(NodeKind::Row(vec![part(NodeKind::Operator(sym::RING.to_string()))]));
		let base = Box::new(part(NodeKind::Number(numeral.to_string())));
		let first = self.tokens.len();
		self.node(
			&part(NodeKind::Scripts { base, sub: None, sup: Some(Box::new(ring)), open: None }),
			None,
			level,
			0,
			1,
		);
		for token in &mut self.tokens[first..] {
			token.part = match token.part {
				Part::Char(k) => Part::Char(at as u32 + k),
				Part::Atom => Part::Char((at + numeral.len()) as u32),
				other => other,
			};
		}
	}

	/// A bracket at `at` in a text. With `begins` it is the first character of a word.
	fn bracket(&mut self, node: &Node, bracket: &str, at: usize, level: LevelId, begins: bool) {
		let Some(sign) = delimiter_for(bracket) else { return };
		let part = Part::Char(at as u32);
		if !matches!(bracket, "(" | "[") {
			self.sign(Kind::CloseGroup, sign, level, node.id, part);
			self.owed_word = Some((level, node.id, Kind::AfterWord { abbreviation: false, function: false }));
			return;
		}
		if begins {
			self.push(Kind::BeforeWord { abbreviation: false }, Vec::new(), level, node.id, Part::Extra, "");
		}
		self.sign(Kind::OpenGroup, sign, level, node.id, part);
	}

	/// Marks of punctuation that begin at `at` in a text.
	fn marks(&mut self, node: &Node, marks: &str, at: usize, level: LevelId) {
		for (i, mark) in marks.chars().enumerate() {
			self.settle_function_space();
			let part = Part::Char((at + i) as u32);
			if mark == ',' {
				let list = self.in_list;
				let cell = if level == BASELINE { nem::DOT6 } else { nem::CONTRACTED_COMMA };
				self.push(Kind::Comma { list }, vec![cell], level, node.id, part, "comma");
			} else if let Some(sign) = sign_for(PUNCTUATION, mark.encode_utf8(&mut [0; 4])) {
				self.sign(Kind::Punctuation, sign, level, node.id, part);
			}
		}
	}

	/// One word, which begins at `at` in the text it is in. If it is one letter, it is a single one if `may_be_single`, as that of `x2` is not.
	fn word(&mut self, node: &Node, word: &str, at: usize, level: LevelId, may_be_single: bool, in_phrase: bool) {
		let abbreviation = is_abbreviation(word);
		// A hyphen that begins it joins it to what it follows, as an ordinal ending is.
		let joined = std::mem::take(&mut self.joined);
		if !joined && (word == "-" || !word.starts_with('-')) {
			self.push(Kind::BeforeWord { abbreviation }, Vec::new(), level, node.id, Part::Extra, "");
		}
		let letter = may_be_single
			&& !joined
			&& word.trim_end_matches('.').len() == 1
			&& word != "-"
			&& !(word == "a" || (in_phrase && matches!(word, "A" | "I")));
		// Rule 5.3.2: in an abbreviation two capitalization indicators apply to all the letters after them, up to a sign that is not a letter.
		let mut cells = Vec::with_capacity(word.len() + 2);
		let mut rest = word;
		while let Some(c) = rest.chars().next() {
			let run = rest.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(rest.len());
			let (letters, after) = rest.split_at(run);
			if run == 0 {
				cells.push(match c {
					'-' => Cell::ascii(b'-'),
					'.' => nem::LITERARY_PERIOD,
					_ => nem::DOT3,
				});
				rest = &rest[c.len_utf8()..];
				continue;
			}
			let all_capital = letters.len() > 1 && letters.bytes().all(|b| b.is_ascii_uppercase());
			if all_capital {
				cells.extend([nem::DOT6, nem::DOT6]);
			}
			for b in letters.bytes() {
				if b.is_ascii_uppercase() && !all_capital {
					cells.push(nem::DOT6);
				}
				cells.push(Cell::ascii(b.to_ascii_uppercase()));
			}
			rest = after;
		}
		self.push(Kind::Word { letter }, cells, level, node.id, Part::Char(at as u32), "text");
		let function = is_function_word(word);
		self.owed_word = Some((level, node.id, Kind::AfterWord { abbreviation, function }));
	}

	/// `previous` is the item before `node` in its row, `radicals` the number of radicals `node` is inside, and `height` how deep in the tree it is.
	pub(super) fn node(
		&mut self,
		node: &Node,
		previous: Option<&Node>,
		level: LevelId,
		radicals: usize,
		height: usize,
	) {
		// What a group, fraction, or radical holds is no longer directly in the scripts of a function name.
		let in_function_script = self.in_function_script;
		// But a bar after an operand could be a single one, which holds nothing.
		let encloses = match &node.kind {
			NodeKind::Group { open, .. } => open != sym::BAR || !self.place.after_operand,
			kind => matches!(
				kind,
				NodeKind::Fraction { .. }
					| NodeKind::Stack { .. }
					| NodeKind::Radical { .. }
					| NodeKind::Modified { .. }
			),
		};
		if encloses {
			self.in_function_script = false;
		}
		self.flatten(node, previous, level, radicals, height);
		self.in_function_script = in_function_script;
	}

	fn flatten(&mut self, node: &Node, previous: Option<&Node>, level: LevelId, radicals: usize, height: usize) {
		if height > self.max_height {
			self.problems.push((
				DiagnosticCode::NestingTooDeep,
				node.id,
				"this part of the tree is nested too deeply and was left out".to_string(),
			));
			return;
		}
		let place = std::mem::take(&mut self.place);
		let digits_follow = std::mem::take(&mut self.digits_follow);
		let after_scripts = std::mem::take(&mut self.after_scripts);
		match &node.kind {
			NodeKind::Group { open, body, close } if let Some(table) = body.only_table() => {
				self.table(node, table, open, close.as_deref(), height);
			}
			NodeKind::Table { .. } => self.unsupported(node, LeftOut::Bare.message()),
			NodeKind::Row(items) => {
				self.place = place;
				self.row(items, level, radicals, height + 1);
			}
			NodeKind::Number(text) if let Some((face, plain)) = faces::split_number(text) => {
				if is_grouped_number(&plain) {
					// Rule 7.2: the typeform indicator, and always the numeric indicator after it.
					let typeform = nem::TYPEFORMS.iter().find(|(f, _)| *f == face).map_or("", |(_, braille)| braille);
					let mut indicators = cells(typeform);
					indicators.push(nem::NUMERIC);
					self.push(Kind::Typeform, indicators, level, node.id, Part::Extra, nem::typeform_label(face));
					self.push(Kind::Number, numeral_cells(&plain), level, node.id, Part::Char(0), "digit");
				} else {
					self.unsupported(
						node,
						format!("the numeral {text} is not plain digits and was left out", text = quote(text)),
					);
				}
			}
			NodeKind::Number(text) => {
				if is_grouped_number(text) || (digits_follow && sym::is_numeral_start(text)) {
					self.push(Kind::Number, numeral_cells(text), level, node.id, Part::Char(0), "digit");
				} else {
					self.unsupported(
						node,
						format!("the numeral {text} is not plain digits and was left out", text = quote(text)),
					);
				}
			}
			NodeKind::Identifier(text) if is_function_name(text) => {
				// Rule 18.1: a function name is written as its letters.
				let cells = text.bytes().map(|b| Cell::ascii(b.to_ascii_uppercase())).collect();
				self.push(Kind::Function, cells, level, node.id, Part::Atom, "function name");
				self.owed_space = Some((level, node.id));
			}
			NodeKind::Text(text) => self.text(node, text, level),
			NodeKind::Identifier(text) if text == sym::EMPTY_SET => {
				self.sign(Kind::Symbol, &nem::EMPTY_SET, level, node.id, Part::Atom);
				if place.after_operand && !place.after_function {
					self.ambiguities.push(
						Diagnostic::for_node(
							DiagnosticCode::AmbiguousSymbol,
							node.id,
							"directly after something, the empty set is the same braille as a closing quotation mark",
						)
						.with_alternatives(&["the empty set"]),
					);
				}
			}
			NodeKind::Identifier(text) if text == sym::INFINITY => {
				self.sign(Kind::Symbol, &nem::INFINITY, level, node.id, Part::Atom);
			}
			NodeKind::Identifier(text) if let Some(sign) = nem::CURRENCY.iter().find(|sign| sign.print == text) => {
				self.sign(Kind::Symbol, sign, level, node.id, Part::Atom);
			}
			NodeKind::Identifier(text) if text == sym::PARTIAL => {
				self.sign(Kind::Symbol, &nem::PARTIAL, level, node.id, Part::Atom);
			}
			NodeKind::Identifier(text) if text == sym::NABLA => {
				self.sign(Kind::Symbol, &nem::NABLA, level, node.id, Part::Atom);
			}
			NodeKind::Identifier(text) if sym::is_shape(text) => {
				// What comes after it decides whether it is read as one.
				self.doubtful = true;
				if let Some(sign) = sign_for(nem::SHAPES, text) {
					let after_operand = place.after_operand && !place.after_function;
					self.sign(Kind::Shape { after_operand }, sign, level, node.id, Part::Atom);
					self.owed_space = Some((level, node.id));
				}
			}
			NodeKind::Identifier(text) if let Some((face, plain)) = single_char(text).and_then(faces::split) => {
				self.styled_letter(node, face, plain, level);
			}
			NodeKind::Identifier(text) => match single_char(text).and_then(letters::letter_spelling) {
				Some(spelling) => {
					// Rule 6.2 (Greek-letter indicator) and Rule 5 (capitalization indicator), in that order.
					let mut cells = Vec::with_capacity(3);
					if spelling.greek {
						cells.push(nem::DOTS46);
					}
					if spelling.capital {
						cells.push(nem::DOT6);
					}
					cells.push(spelling.cell);
					let label = match (spelling.greek, spelling.capital) {
						(true, _) => "Greek letter",
						(false, true) => "capital letter",
						(false, false) => "letter",
					};
					let kind = Kind::Letter { english: !spelling.greek, list_item: self.in_list };
					self.push(kind, cells, level, node.id, Part::Atom, label);
				}
				None => self.unsupported(
					node,
					format!(
						"{text} is not a letter or a function name that is supported, and was left out",
						text = quote(text)
					),
				),
			},
			NodeKind::Operator(op) if op == sym::BAR => {
				// Both halves of a double bar have the same id. How those are read is found by reading them.
				let half = self.tokens.last().is_some_and(|before| before.node == node.id);
				self.sign(Kind::Operation, &nem::BAR, level, node.id, Part::Atom);
				// After a function name and its space a bar is a left one.
				if !half && (!place.fits_single_bar() || place.after_function) {
					self.bar_misread(node.id);
				} else if place.after_ellipsis {
					self.spaced_bars.push((node.id, self.tokens.len()));
				}
			}
			NodeKind::Operator(op) if op == sym::SUCH_THAT => {
				// Rule 21.7.
				self.sign(Kind::Comparison, &nem::SUCH_THAT, level, node.id, Part::Atom);
				match place.such_that_in_open_bar() {
					_ if !place.after_operand => self.bar_misread(node.id),
					Some(false) => self.bar_misread(node.id),
					Some(true) => self.inner_bars.push((node.id, self.tokens.len())),
					None if place.after_function || place.after_ellipsis => {
						self.late_bars.push((node.id, self.tokens.len()));
					}
					None => {}
				}
			}
			NodeKind::Operator(op) => self.operator(node, op, level, place),
			NodeKind::Group { open, body, close } => {
				let bars = [Some(open), close.as_ref()].into_iter().flatten().any(|d| d == sym::BAR);
				// A delimiter that prints nothing, as `\left.` makes, is written as nothing.
				match delimiter_for(open) {
					_ if open.is_empty() => {}
					Some(sign) => self.sign(Kind::OpenGroup, sign, level, node.id, Part::Open),
					None => self.unsupported(
						node,
						format!("the delimiter {open} is not supported and was left out", open = quote(open)),
					),
				}
				self.list_row = is_enclosed_list(open, body, self.max_height);
				self.place = Place::inside(open);
				let round = open == "(" && close.as_deref().is_none_or(|close| close == ")");
				self.binomial = round && body.only_stack().is_some();
				self.slot(body, level, radicals, height + 1);
				self.list_row = false;
				if let Some(close) = close.as_ref().filter(|close| !close.is_empty()) {
					match delimiter_for(close) {
						Some(sign) => self.sign(Kind::CloseGroup, sign, level, node.id, Part::Close),
						None => self.unsupported(
							node,
							format!("the delimiter {close} is not supported and was left out", close = quote(close)),
						),
					}
				}
				if bars {
					self.check_bars(node, body, close.is_some(), place, level);
				}
			}
			NodeKind::Fraction { numerator, denominator, closed } => {
				// Rule 13.4: a whole number followed by a fraction of whole numbers is a mixed number, and its fraction takes the mixed-number indicators. Parts not typed yet do not rule that out.
				let mixed = previous.is_some_and(is_whole_number)
					&& whole_or_absent(Some(numerator))
					&& whole_or_absent(denominator.as_deref());
				// Rule 13.6, 13.8: one dot 6 before each indicator and the fraction line for every order of complexity.
				let prefix =
					if mixed { vec![nem::DOTS456] } else { vec![nem::DOT6; fraction_order(node, self.max_height)] };
				let with = |cell: Cell| prefix.iter().copied().chain([cell]).collect::<Vec<_>>();
				self.push(
					Kind::Indicator,
					with(nem::FRACTION_OPEN),
					level,
					node.id,
					Part::Open,
					"opening fraction indicator",
				);
				self.slot(numerator, level, radicals, height + 1);
				if denominator.is_some() || self.close_unclosed {
					// The line inside mixed-number indicators is the plain one.
					let line = if mixed { vec![nem::FRACTION_LINE] } else { with(nem::FRACTION_LINE) };
					let part = Part::Before(Slot::Denominator);
					self.push(Kind::CloseIndicator, line, level, node.id, part, "fraction line");
				}
				if let Some(denominator) = denominator {
					self.slot(denominator, level, radicals, height + 1);
				}
				if *closed || self.close_unclosed {
					self.push(
						Kind::CloseIndicator,
						with(nem::NUMERIC),
						level,
						node.id,
						Part::Close,
						"closing fraction indicator",
					);
				}
			}
			NodeKind::Stack { upper, lower, .. } if std::mem::take(&mut self.binomial) => {
				// Rule 15.6.
				self.doubtful = true;
				self.place = Place::inside("(");
				self.slot(upper, level, radicals, height + 1);
				let part = Part::Before(Slot::Lower);
				self.push(Kind::CloseIndicator, vec![nem::UNDER], level, node.id, part, "directly-under indicator");
				if let Some(lower) = lower {
					self.slot(lower, level, radicals, height + 1);
				}
			}
			NodeKind::Stack { upper, lower, .. } => {
				let message = "Nemeth has a way to write one thing over another only in parentheses (Rule 15.6); it was \
				               written as the upper one with the lower one directly under it";
				self.problems.push((DiagnosticCode::NotRepresentable, node.id, message.to_string()));
				let base = match upper.row_items() {
					Some([only]) => only.clone(),
					_ => upper.as_ref().clone(),
				};
				let under = lower.clone().unwrap_or_else(|| Box::new(Node::new(node.id, NodeKind::Row(Vec::new()))));
				let kind = NodeKind::Modified { base: Box::new(base), under: Some(under), over: None, open: None };
				self.modified(&Node::new(node.id, kind), None, level, radicals, height, place);
			}
			NodeKind::Radical { index, radicand, closed } => {
				// Rule 16.3: a radical inside another takes one order-of-radical indicator per level of nesting, before the index-of-radical indicator if there is one, otherwise before the radical sign, and again before the termination indicator.
				let order = vec![nem::DOTS46; radicals];
				let with = |cell: Cell| order.iter().copied().chain([cell]).collect::<Vec<_>>();
				match index {
					Some(index) => {
						// Rule 16.2. The directly-over indicator is the same.
						self.doubtful |= *closed;
						let open = with(nem::RADICAL_INDEX);
						self.push(Kind::Indicator, open, level, node.id, Part::Open, "index-of-radical indicator");
						self.slot(index, level, radicals + 1, height + 1);
						// The radical sign would have to go back to the level of the radical first. After a level indicator with nothing after it, that would be read as one more level, so while the index is being typed the sign is left for later.
						let waits = !(*closed || self.close_unclosed)
							&& radicand.is_empty_row()
							&& ends_in_empty_script(index, self.max_height);
						if !waits {
							let part = Part::Before(Slot::Radicand);
							self.push(Kind::CloseIndicator, vec![nem::RADICAL], level, node.id, part, "radical sign");
						}
					}
					None => self.push(Kind::Indicator, with(nem::RADICAL), level, node.id, Part::Open, "radical sign"),
				}
				self.slot(radicand, level, radicals + 1, height + 1);
				if *closed || self.close_unclosed {
					// Rule 16.1.1.
					self.push(
						Kind::CloseIndicator,
						with(nem::TERMINATION),
						level,
						node.id,
						Part::Close,
						"termination indicator",
					);
				}
			}
			NodeKind::Scripts { base, sub, sup, .. } => {
				self.after_scripts = after_scripts;
				self.scripts(node, base, sub.as_deref(), sup.as_deref(), level, radicals, height, place)
			}
			NodeKind::Modified { open, .. } => self.modified(node, *open, level, radicals, height, place),
			NodeKind::Unknown { notation: Notation::Nemeth, text } => {
				// Read as the parser read it, so that what was not braille to it is not made into braille here.
				let cells: Vec<Cell> = text.chars().filter_map(|c| crate::braille::decode(c, self.input)).collect();
				if cells.len() < text.chars().count() {
					self.unsupported(
						node,
						format!(
							"{text} contains characters that are not braille cells; they were left out",
							text = quote(text)
						),
					);
				}
				if !cells.is_empty() {
					self.push(Kind::Raw, cells, level, node.id, Part::Atom, "unrecognized braille");
				}
			}
			NodeKind::Unknown { notation, text } => {
				self.unsupported(
					node,
					format!(
						"{text} was not understood as {notation} and was left out of the braille",
						text = quote(text)
					),
				);
			}
		}
	}

	/// Reports a pair of bars that will not be read as one. The left and the right bar are the same cell, and `bars` says how they are read.
	fn check_bars(&mut self, node: &Node, body: &Node, closed: bool, place: Place, level: LevelId) {
		// A space follows a function name, and between two pairs of bars is the multipurpose indicator (Rule 24.1.i): either shows that a left bar comes next.
		let marked = place.after_function || (place.after_bars() && level == BASELINE);
		let opens = !(place.in_bars && place.after_operand) || marked;
		if !closed {
			self.unclosed_bars.push((node.id, self.tokens.len()));
		}
		// A bar after an operand is a single one if no partner comes.
		let single = !closed && place.after_operand && !place.after_function;
		let closes = !closed || (is_bar_group(node) && body.row_items().is_some_and(ends_operand));
		// After `∃` the bar would be the one that means "exactly one".
		if single || !(opens && closes) || place.after_exists {
			self.bars_misread(node.id);
		}
	}

	/// Reports a single bar that will be read as a left or a right one.
	pub(super) fn bar_misread(&mut self, node: NodeId) {
		self.ambiguities.push(
			Diagnostic::for_node(
				DiagnosticCode::AmbiguousSymbol,
				node,
				"this single vertical bar is the same braille as one of a pair, which is how it will be read",
			)
			.with_alternatives(&["the single bar that was meant"]),
		);
	}

	pub(super) fn bars_misread(&mut self, node: NodeId) {
		self.ambiguities.push(
			Diagnostic::for_node(
				DiagnosticCode::AmbiguousSymbol,
				node,
				"left and right vertical bars are the same braille, and these will be read as paired differently",
			)
			.with_alternatives(&["the pair of bars that was meant"]),
		);
	}

	fn operator(&mut self, node: &Node, op: &str, level: LevelId, place: Place) {
		if let Some(sign) = sign_for(nem::INTEGRALS, op) {
			self.doubtful = true;
			self.sign(Kind::Symbol, sign, level, node.id, Part::Atom);
		} else if let Some((_, small)) = sym::LARGE.iter().find(|(large, _)| *large == op) {
			self.large(node, small, level);
		} else if prime_count(op) > 0 {
			// A prime that does not begin a superscript keeps its place.
			let cells = vec![nem::DOT3; prime_count(op)];
			self.push(Kind::Prime, cells, level, node.id, Part::Atom, "prime");
		} else if op == sym::FACTORIAL && place.after_exists {
			self.sign(Kind::Quantifier, &nem::EXACTLY_ONE, level, node.id, Part::Atom);
		} else if op == sym::FACTORIAL {
			self.push(Kind::Factorial, vec![nem::FACTORIAL], level, node.id, Part::Atom, "factorial sign");
		} else if op == sym::PERCENT {
			self.sign(Kind::Factorial, &nem::PERCENT, level, node.id, Part::Atom);
		} else if op == sym::ELLIPSIS || op == sym::MIDLINE_ELLIPSIS {
			// Rule 8.8: three dot 3s "regardless of the number of dots printed", and wherever they are printed.
			let kind = Kind::Ellipsis { in_function_script: self.in_function_script };
			self.push(kind, vec![nem::DOT3; 3], level, node.id, Part::Atom, "ellipsis");
		} else if op == sym::BLANK {
			// Rule 11.1.2. It is spaced as an ellipsis is.
			let kind = Kind::Ellipsis { in_function_script: self.in_function_script };
			self.sign(kind, &nem::LONG_DASH, level, node.id, Part::Atom);
		} else if op == sym::COMMA {
			let kind = Kind::Comma { list: self.in_list };
			if level == BASELINE {
				// Rule 8.6.
				self.push(kind, vec![nem::DOT6], level, node.id, Part::Atom, "comma");
			} else {
				// Rule 14.7.
				self.push(kind, vec![nem::CONTRACTED_COMMA], level, node.id, Part::Atom, "contracted comma");
			}
		} else if op == sym::QUESTION
			&& !place.after_operand
			&& self.tokens.last().is_none_or(|before| before.kind != Kind::OpenQuote)
		{
			// Rule 11.1.1: where an operand would be, it stands for one.
			self.doubtful = true;
			self.sign(Kind::Symbol, &nem::OMISSION, level, node.id, Part::Atom);
		} else if let Some(sign) = sign_for(PUNCTUATION, op) {
			self.sign(Kind::Punctuation, sign, level, node.id, Part::Atom);
		} else if op == sym::HYPHEN {
			// The hyphen, in the list at the head of Rule 8, is the same sign as the minus sign.
			self.push(Kind::Sign, vec![Cell::ascii(b'-')], level, node.id, Part::Atom, "hyphen");
		} else if sym::is_quote(op) || sym::is_dash(op) {
			self.quote_or_dash(node, op, level);
		} else if let Some(sign) = sign_for(OPERATION_SIGNS, op) {
			let kind = if operator_class(op) == OperatorClass::Sign { Kind::Sign } else { Kind::Operation };
			self.sign(kind, sign, level, node.id, Part::Atom);
		} else if let Some(sign) = sign_for(PREFIX_SIGNS, op).filter(|_| op != sym::TILDE || !place.after_operand) {
			// A tilde relates what is before it to what is after it (Rule 21.6), and with nothing before it, it means "not" (20.9).
			let kind = if op == sym::TILDE { Kind::Not } else { Kind::Quantifier };
			self.sign(kind, sign, level, node.id, Part::Atom);
		} else if let Some(sign) = sign_for(COMPARISON_SIGNS, sym::ordinary_length(op)) {
			self.sign(Kind::Comparison, sign, level, node.id, Part::Atom);
			if matches!(op, sym::RATIO | sym::PROPORTION) && !place.after_operand {
				self.ambiguities.push(
					Diagnostic::for_node(
						DiagnosticCode::AmbiguousSymbol,
						node.id,
						"with nothing before it, this sign is the same braille as an indicator and a numeral",
					)
					.with_alternatives(&["the sign that was meant"]),
				);
			}
		} else if let Some(sign) = sign_for(GROUPING_SIGNS, op) {
			// A delimiter that is not paired into a group (Rule 19.1.2 keeps unbalanced grouping signs as they are).
			let kind = if operator_class(op) == OperatorClass::Open { Kind::OpenGroup } else { Kind::CloseGroup };
			self.sign(kind, sign, level, node.id, Part::Atom);
		} else if op == sym::NOT {
			let message = "the Nemeth Code has no symbol for \"¬\", and it was left out; the sign the code has for \
			               \"not\" is the tilde, \"∼\" (Rule 20.9)";
			self.unsupported(node, message.to_string());
		} else if operator_class(op) != OperatorClass::Invisible {
			self.unsupported(node, format!("the sign {op} is not supported and was left out", op = quote(op)));
		}
	}

	/// The code has one sign for `“`, for `«`, and for a straight quotation mark that stands where they do, and one for dashes of any length that are not omissions.
	fn quote_or_dash(&mut self, node: &Node, op: &str, level: LevelId) {
		self.doubtful = true;
		let (kind, sign) = match op {
			sym::OPEN_SINGLE_QUOTE => (Kind::OpenQuote, &nem::OPEN_QUOTES[1]),
			sym::CLOSE_SINGLE_QUOTE => (Kind::CloseQuote, &nem::CLOSE_QUOTES[1]),
			sym::DASH | sym::EM_DASH => (Kind::Dash, &nem::DASH),
			_ if operator_class(op) == OperatorClass::OpenQuote => (Kind::OpenQuote, &nem::OPEN_QUOTES[0]),
			_ => (Kind::CloseQuote, &nem::CLOSE_QUOTES[0]),
		};
		self.sign(kind, sign, level, node.id, Part::Atom);
	}

	/// A large operator, which is written as the letter or the sign of ordinary size that it looks like (Rule 20.4 and Example 15-37). Limits over and under it show which it is.
	fn large(&mut self, node: &Node, small: &str, level: LevelId) {
		self.doubtful = true;
		if !std::mem::take(&mut self.limited) {
			let message = format!("with nothing over or under it, \"{small}\" is the same braille as this sign");
			self.problems.push((DiagnosticCode::AmbiguousSymbol, node.id, message));
		}
		if let Some(spelling) = single_char(small).and_then(letters::letter_spelling) {
			let cells = vec![nem::DOTS46, nem::DOT6, spelling.cell];
			let kind = Kind::Letter { english: false, list_item: self.in_list };
			self.push(kind, cells, level, node.id, Part::Atom, "Greek letter");
		} else if let Some(sign) = sign_for(OPERATION_SIGNS, small) {
			self.sign(Kind::Operation, sign, level, node.id, Part::Atom);
		}
	}

	/// Rule 15.2.1: an expression with something over or under it has five parts: the multipurpose indicator, the expression, the directly-over or directly-under indicator, the modifier, and the termination indicator.
	fn modified(
		&mut self,
		node: &Node,
		open: Option<Slot>,
		level: LevelId,
		radicals: usize,
		height: usize,
		place: Place,
	) {
		self.doubtful = true;
		let (base, mut unders, mut overs) = layers(node);
		let height = height + unders.len().max(overs.len());
		let mut sign = None;
		// Rules 18.3 and 23.12: a bar over or under `lim` or an integral sign is part of the sign.
		let takes_bar = match &base.kind {
			NodeKind::Identifier(name) => name == sym::LIMIT,
			NodeKind::Operator(op) => sym::is_integral(op),
			_ => false,
		};
		let one_bar = |rows: &[&Node]| rows.first().is_some_and(|row| bars(row) == Some(1));
		if takes_bar && open.is_none_or(|slot| slot != Slot::Base) {
			if one_bar(&unders) {
				sign = Some((nem::UNDER, unders.remove(0)));
			} else if one_bar(&overs) {
				sign = Some((nem::OVER, overs.remove(0)));
			}
		}
		let contracts = match &base.kind {
			NodeKind::Identifier(text) => single_char(text).and_then(letters::letter_spelling).is_some(),
			NodeKind::Number(text) => text.len() == 1 && is_grouped_number(text),
			_ => false,
		};
		let only = match (unders.as_slice(), overs.as_slice()) {
			([row], []) => Some((true, *row)),
			([], [row]) => Some((false, *row)),
			_ => None,
		};
		if let Some((under, row)) = only
			&& contracts
			&& bars(row) == Some(1)
			&& open.is_none()
		{
			// Rules 15.2.2 and 15.2.3.
			self.node(base, None, level, radicals, height + 1);
			if under {
				let part = Part::Before(Slot::Under);
				self.push(Kind::Bar, vec![nem::UNDER], level, node.id, part, "directly-under indicator");
			}
			let bar = row.row_items().and_then(<[Node]>::first).map_or(node.id, |bar| bar.id);
			self.push(Kind::Bar, vec![nem::HORIZONTAL_BAR], level, bar, Part::Atom, "horizontal bar");
			return;
		}
		if open == Some(Slot::Base) {
			self.problems.push((
				DiagnosticCode::NotRepresentable,
				node.id,
				"what this is over or under is not finished, which braille has no way to show".to_string(),
			));
		}
		if unders.iter().chain(&overs).any(|row| compounds(base, row)) {
			let message = "a bar, an arrow, or a tilde over or under this sign makes one sign of comparison with it \
			               (Nemeth Rule 21.9), which is not supported; it was written as a modifier";
			self.problems.push((DiagnosticCode::UnsupportedConstruct, node.id, message.to_string()));
		}
		let comparison = core_sign(base).is_some_and(|op| operator_class(op) == OperatorClass::Comparison);
		let steps = !unders.is_empty() || !overs.is_empty();
		if steps {
			let label = "multipurpose indicator";
			self.push(Kind::Modifies { comparison }, vec![nem::DOT5], level, node.id, Part::Open, label);
		}
		if let Some((cell, row)) = sign {
			let bar = row.row_items().and_then(<[Node]>::first).map_or(node.id, |bar| bar.id);
			let label = if cell == nem::UNDER { "bar under the sign" } else { "bar over the sign" };
			self.push(Kind::Indicator, vec![cell], level, bar, Part::Atom, label);
		} else if !steps {
			self.place = place;
		}
		self.limited = unders.iter().chain(&overs).any(|row| !is_accent(row));
		match &base.kind {
			NodeKind::Row(items) => self.row(items, level, radicals, height + 1),
			// Rule 22.1: an arrow that is modified is not contracted.
			NodeKind::Operator(op) if sym::ordinary_length(op) == sym::RIGHT_ARROW => {
				self.sign(Kind::Comparison, &nem::UNCONTRACTED_RIGHT_ARROW, level, base.id, Part::Atom);
			}
			_ => self.node(base, None, level, radicals, height),
		}
		self.limited = false;
		let owed_space = self.owed_space.take();
		self.settle_function_space();
		for (rows, cell, slot, label) in [
			(unders, nem::UNDER, Slot::Under, "directly-under indicator"),
			(overs, nem::OVER, Slot::Over, "directly-over indicator"),
		] {
			for (order, row) in rows.into_iter().enumerate() {
				let cells = vec![cell; order + 1];
				self.push(Kind::CloseIndicator, cells, level, node.id, Part::Before(slot), label);
				self.modifier(row, level, radicals, height);
			}
		}
		if steps && (!matches!(open, Some(Slot::Under | Slot::Over)) || self.close_unclosed) {
			let kind = if comparison { Kind::EndComparison } else { Kind::CloseIndicator };
			self.push(kind, vec![nem::TERMINATION], level, node.id, Part::Close, "termination indicator");
		}
		self.owed_space = owed_space;
	}

	/// What is over or under something.
	fn modifier(&mut self, row: &Node, level: LevelId, radicals: usize, height: usize) {
		if bars(row).is_some() {
			for bar in row.row_items().unwrap_or_default() {
				self.push(Kind::Symbol, vec![nem::HORIZONTAL_BAR], level, bar.id, Part::Atom, "horizontal bar");
			}
		} else if let (Some(sign), Some([mark])) =
			(only_sign(row).and_then(|op| sign_for(nem::MODIFIERS, op)), row.row_items())
		{
			self.sign(Kind::Symbol, sign, level, mark.id, Part::Atom);
		} else {
			self.slot(row, level, radicals, height + 1);
		}
	}

	#[allow(clippy::too_many_arguments)]
	fn scripts(
		&mut self,
		node: &Node,
		base: &Node,
		sub: Option<&Node>,
		sup: Option<&Node>,
		level: LevelId,
		radicals: usize,
		height: usize,
		place: Place,
	) {
		self.place = place;
		match &base.kind {
			NodeKind::Row(items) => self.row(items, level, radicals, height + 2),
			_ => self.node(base, None, level, radicals, height + 1),
		}
		// If the base is a function name, its space comes after these scripts (Rule 18.4.1), not inside them.
		let owed_space = self.owed_space.take();
		let owed_word = self.owed_word.take();
		let in_function_script = self.in_function_script;
		self.in_function_script |= owed_space.is_some();
		let left = base.is_empty_row();
		let after_scripts = std::mem::take(&mut self.after_scripts);
		// What has scripts on both sides of it can be read in more ways than one.
		self.doubtful |= left || matches!(base.kind, NodeKind::Scripts { .. });
		if matches!(base.kind, NodeKind::Scripts { .. }) || (left && after_scripts) {
			// Rule 14.11.2: scripts that are not simultaneous keep their printed order, with the level of the base stated in between. Rule 14.5.2: so do a right script and a left script after it.
			self.push(Kind::Restate, Vec::new(), level, node.id, Part::Extra, "");
		}

		// Rule 14.12.1: a prime never takes the superscript indicator. Rule 14.12.2: primes that begin the superscript come first, before any subscript; the rest of the superscript keeps its place.
		let sup_items = sup.and_then(Node::row_items).unwrap_or(&[]);
		let primes = leading_primes(sup_items);
		// Primes are read as primes only after an operand, and after a base that ends in primes they read as more of the same.
		let base_ends_in_primes = matches!(
			&base.kind,
			NodeKind::Scripts { sub: None, sup: Some(inner), .. }
				if inner.row_items().is_some_and(|items| leading_primes(items) == items.len())
		);
		let first_script = if primes > 0 { sup_items.first() } else { sub.or(sup) };
		if let Some(first) = first_script
			&& (base_ends_in_primes || (primes > 0 && matches!(&base.kind, NodeKind::Operator(op) if op != sym::BLANK)))
		{
			self.ambiguities.push(
				Diagnostic::for_node(
					DiagnosticCode::AmbiguousSymbol,
					first.id,
					"these scripts will be read as belonging to the base inside, not to the whole of it",
				)
				.with_alternatives(&["scripts on the whole of a base that ends in primes, or on a sign"]),
			);
		}
		for prime in &sup_items[..primes] {
			let count = match &prime.kind {
				NodeKind::Operator(op) => prime_count(op),
				_ => 0,
			};
			self.push(Kind::Prime, vec![nem::DOT3; count], level, prime.id, Part::Atom, "prime");
		}

		// Rule 14.6: a numeric subscript needs no indicator when it is a right subscript of first order (so the base is on the baseline), its base is a letter or an abbreviated function name, and it consists of a numeral only. A letter in a typeface is a letter (Example 14-38).
		let mut sub = sub;
		let base_is_letter = matches!(
			&base.kind,
			NodeKind::Identifier(t) if is_function_name(t) || single_char(t).and_then(letters::letter_spelling).is_some()
				|| single_char(t).and_then(faces::split).is_some()
		) || matches!(&base.kind, NodeKind::Operator(op) if op == sym::SUM || op == sym::PRODUCT);
		if level == BASELINE
			&& base_is_letter
			&& let Some([number @ Node { kind: NodeKind::Number(text), .. }]) = sub.and_then(|s| s.row_items())
			&& is_grouped_number(text)
		{
			self.push(
				Kind::NumericSubscript,
				numeral_cells(text),
				level,
				number.id,
				Part::Char(0),
				"numeric subscript",
			);
			sub = None;
		}

		// Rule 14.11.1: when both are present the subscript comes first.
		if let Some(sub) = sub {
			let inner = self.levels.child(level, Step::Sub);
			self.push(Kind::Enter(Slot::Subscript), Vec::new(), inner, node.id, Part::Before(Slot::Subscript), "");
			self.slot(sub, inner, radicals, height + 1);
		}
		if let Some(sup) = sup {
			let inner = self.levels.child(level, Step::Sup);
			let slot = Slot::Superscript;
			if primes == 0 {
				self.push(Kind::Enter(slot), Vec::new(), inner, node.id, Part::Before(slot), "");
				self.slot(sup, inner, radicals, height + 1);
			} else if primes < sup_items.len() {
				self.push(Kind::Enter(slot), Vec::new(), inner, node.id, Part::Before(slot), "");
				self.list_row = false;
				self.row(&sup_items[primes..], inner, radicals, height + 2);
			}
		}
		self.owed_space = owed_space;
		self.owed_word = owed_word;
		self.in_function_script = in_function_script;
	}
}
