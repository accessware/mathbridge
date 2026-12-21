//! Function names (Rule 18), which are written as their letters, and the space after them.

use super::{
	Context, Diagnostic, DiagnosticCode, FUNCTION_NAMES, FrameKind, NodeKind, Owed, Parser, Part, Step, ends_in_text,
	letters, nem, sym,
};
use crate::diag::quote;

impl<'a> Parser<'a> {
	/// The longest function name spelled by the letters at `i`, if what follows it is something that can follow a function name.
	///
	/// A function name is written as its letters (Rule 18.1), which are the same cells as those letters side by side. Rule 18.4.1 puts a space after the name, or after what it carries, so the letters are a name only before a space, a script, or something that takes no space before it. Before a letter, a numeral, an opening sign, or a sign of operation they can only be letters.
	pub(super) fn function_name_at(&self, i: usize) -> Option<&'static str> {
		let spelled = |name: &str| {
			name.bytes().enumerate().all(|(k, b)| self.ascii(i + k) == Some(b.to_ascii_uppercase() as char))
		};
		FUNCTION_NAMES
			.iter()
			.copied()
			.filter(|name| spelled(name) && self.ends_function_name(i + name.len()))
			.max_by_key(|name| name.len())
	}

	/// True if the cell at `j` could come straight after a function name.
	fn ends_function_name(&self, j: usize) -> bool {
		if j >= self.cells.len() || self.is_blank(j) || self.close_sign_at(j) {
			return true;
		}
		if self.punctuation_at(j).is_some() {
			return true;
		}
		match self.ascii(j) {
			// A superscript or subscript of the name, or a prime.
			Some('^' | ';' | '\'') => true,
			// The baseline indicator, where the script the name is in ends. On the baseline dot 5 is the multipurpose indicator, which comes between a letter and a numeral (Rule 24.1.b).
			Some('"') => !self.at_baseline(),
			// A numeric subscript without an indicator (Rule 14.6).
			Some('0'..='9') => self.at_baseline(),
			// Signs that close what the name is inside. Example 18-21 has a closing fraction indicator straight after `cos`.
			Some('/' | '#' | ']' | '[') => true,
			Some('>') => self.stack.iter().any(|f| matches!(f.kind, FrameKind::RadicalIndex { .. })),
			Some('<' | '%') => self.modifier_indicator_at(j),
			Some(',') => {
				let mut k = j;
				while self.cell(k) == Some(nem::DOT6) {
					k += 1;
				}
				match self.ascii(k) {
					// The line or the end of a complex fraction.
					Some('/' | '#') => true,
					// The beginning of one.
					Some('?') => false,
					// A capital letter. Anything else is a comma.
					_ => !(k == j + 1 && self.cell(k).and_then(letters::cell_letter).is_some()),
				}
			}
			// A numeric subscript that begins with a decimal point.
			Some('.') if self.at_baseline() && self.is_digit(j + 1) => true,
			Some('.') => {
				// The termination indicator of a nested radical.
				let mut k = j;
				while self.cell(k) == Some(nem::DOTS46) {
					k += 1;
				}
				self.ascii(k) == Some(']')
			}
			_ => false,
		}
	}

	pub(super) fn function_name(&mut self, i: usize, name: &'static str) -> usize {
		let j = i + name.len();
		let span = self.span(i, j);
		let node = self.sink.node(NodeKind::Identifier(name.to_string()), span);
		let id = node.id;
		self.sink.seg(span, id, Part::Atom, "function name");
		self.push_item(node);
		// Rule 14.6: digits straight after the name are its subscript.
		self.top().after_letter = true;
		self.context = Context::Other;
		let depth = self.stack.len();
		let frame = self.top();
		let owed = Owed { name, node: id, span, depth, frame: frame.id, items: frame.items.len() };
		self.owed.push(owed);
		j
	}

	/// True while nothing has followed the function name but superscripts and subscripts of its own.
	fn function_name_is_open(&self, owed: &Owed) -> bool {
		let Some(frame) = self.stack.get(owed.depth - 1).filter(|frame| frame.id == owed.frame) else { return false };
		match self.stack.get(owed.depth) {
			None => frame.items.len() == owed.items,
			// The name, with its scripts so far, is the base of this one.
			Some(above) => {
				(above.is_script() || matches!(above.kind, FrameKind::Modifier(_)))
					&& frame.items.len() + 1 == owed.items
			}
		}
	}

	/// True if a space here is the one after the function name: the name is open, and nothing but its own scripts is open after it.
	pub(super) fn function_space_fits(&self, owed: &Owed) -> bool {
		self.function_name_is_open(owed)
			&& self.stack[owed.depth..].iter().all(|f| f.is_script() || f.may_be_single_bar())
	}

	/// True if the space is between the words of a phrase in the script of a shape, where the level is stated again after it (Example 14-76).
	pub(super) fn phrase_goes_on(&self, owed: &Owed, target: &[Step], k: usize) -> bool {
		sym::is_shape(owed.name)
			&& self.stack.len() > owed.depth
			&& !target.is_empty()
			&& self.level().eq(target.iter().copied())
			&& self.stack.last().and_then(|top| top.items.last()).is_some_and(ends_in_text)
			&& self.letters_end(k) > k
	}

	/// Called before each cell is read. If something other than a space has come after a function name, the name was read without the one thing that tells it from letters.
	pub(super) fn settle_function_name(&mut self) {
		while let Some(&owed) = self.owed.last()
			&& !self.function_name_is_open(&owed)
		{
			self.owed.pop();
			self.function_name_without_space(owed);
		}
	}

	pub(super) fn function_name_without_space(&mut self, owed: Owed) {
		// What can follow a shape with no space does not change it.
		if sym::is_shape(owed.name) {
			return;
		}
		self.sink.diag_full(
			Diagnostic::new(
				DiagnosticCode::AmbiguousSymbol,
				owed.span,
				format!("read as the function name {}", quote(owed.name)),
			)
			.with_node(owed.node)
			.with_alternatives(&["letters written side by side, which are the same braille"]),
		);
	}
}
