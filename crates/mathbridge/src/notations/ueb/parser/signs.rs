//! Signs, shapes, punctuation, and quotation marks.

use super::{
	Cell, Diagnostic, DiagnosticCode, Node, NodeKind, OperatorClass, PUNCTUATION, Parser, Part, QUOTES, Sign,
	ends_operand, is_prefix, operator_class, sym, ueb,
};

impl Parser<'_> {
	/// A sign that stands for a thing, as `∞` does, in `count` cells.
	pub(super) fn sign_identifier(&mut self, sign: &'static Sign, count: usize) -> Node {
		let id = self.sink.fresh();
		let span = self.take(count, id, Part::Atom, sign.name);
		self.sink.node_with(id, NodeKind::Identifier(sign.print.to_string()), span)
	}

	/// True if the shape at `pos` is all of its symbol: a polygon may have more digits, and GTM 14.3 puts one symbol together from several.
	pub(super) fn shape_ends(&self) -> bool {
		let Some(sign) = self.sign_at(self.pos, ueb::SHAPES) else { return false };
		let end = self.pos + sign.braille.len();
		let digits = self.cell(end - 1).and_then(ueb::cell_digit).is_some();
		!(digits && self.cell(end).and_then(ueb::cell_digit).is_some())
			&& !self.cell(end).is_some_and(|c| matches!(c.to_ascii(), '[' | '=' | ']' | '&'))
	}

	/// Reads a shape and its terminator (GTM 14.1), or a sign of operation in a circle, which ends as a shape does (GTM 14.3.1).
	pub(super) fn shape(&mut self, sign: &'static Sign) -> Node {
		let grade1 = self.begin_symbol();
		let count = sign.braille.len();
		let terminated = self.at(self.pos + count, ueb::SHAPE_TERMINATOR);
		let node = if operator_class(sign.print) == OperatorClass::Operation {
			self.operator(count + usize::from(terminated), sign.print, sign.name)
		} else {
			self.sign_identifier(sign, count + usize::from(terminated))
		};
		let span = self.sink.span(node.id);
		if sign.braille.starts_with('$') {
			self.needs_grade1(grade1, span, "a shape", "ed");
		}
		if !terminated && !self.ends_at(self.pos) && !self.at(self.pos, Cell::BLANK) {
			self.sink.diag(
				DiagnosticCode::MissingIndicator,
				span,
				"a shape with anything but a space after it takes the shape terminator (GTM 14.1.2)",
			);
		}
		node
	}

	/// The closing quotation mark at `i`, if there is one.
	pub(super) fn closing_quote_at(&self, i: usize) -> Option<&'static Sign> {
		self.sign_at(i, QUOTES).filter(|sign| operator_class(sign.print) == OperatorClass::CloseQuote)
	}

	/// [`Parser::alone_after`] for a quotation mark. Several in a row are in front of the same thing, which is looked at once.
	pub(super) fn alone(&mut self, i: usize) -> bool {
		if let Some((end, alone)) = self.alone_until
			&& i <= end
		{
			return alone;
		}
		let end = (i..self.cells.len()).find(|&j| !self.at(j, ueb::QUOTE)).unwrap_or(self.cells.len());
		let alone = self.alone_after(end);
		self.alone_until = Some((end, alone));
		alone
	}

	/// Reads the quotation mark at `pos`, if there is one.
	pub(super) fn quotation_mark(&mut self) -> Option<Node> {
		let sign = self.sign_at(self.pos, QUOTES)?;
		let end = self.pos + sign.braille.len();
		let opens = operator_class(sign.print) == OperatorClass::OpenQuote;
		let only_brackets = self.only_brackets;
		if sign.braille.len() == 1 {
			// RUEB 7.6.7 and 7.6.9: the opening mark is at the beginning of a word, with no grade 1 indicator straight before it. Anywhere else the cell is a question mark.
			let indicator = self.pos > 0 && self.at(self.pos - 1, ueb::GRADE1);
			if opens && (!only_brackets || indicator) {
				return None;
			}
			// RUEB 7.6.8: standing alone they are the words "his" and "was".
			if only_brackets && self.alone(end) {
				return None;
			}
		}
		// A single one that stands alone is a word too (RUEB 7.6.10).
		let word = sign.braille.starts_with(',') && only_brackets && self.alone(end);
		let grade1 = self.begin_symbol() || !word;
		let node = self.operator(sign.braille.len(), sign.print, sign.name);
		self.needs_grade1(grade1, self.sink.span(node.id), "a quotation mark", if opens { "His" } else { "Was" });
		// RUEB 2.6.2.
		self.only_brackets = only_brackets && opens;
		Some(node)
	}

	/// Reads a mark of punctuation or a ratio sign.
	pub(super) fn punctuation(&mut self, sign: &'static Sign, items: &[Node]) -> Node {
		let starts = self.only_brackets;
		let after_digit = self.numeric && self.pos > 0 && self.cell(self.pos - 1).and_then(ueb::cell_digit).is_some();
		let between = self.between_letters();
		let grade1 = self.begin_symbol();
		let node = self.operator(1, sign.print, sign.name);
		let span = self.sink.span(node.id);
		let indicators = (self.pos..self.cells.len()).take_while(|&i| self.at(i, ueb::GRADE1)).count();
		let spaced_after = self.ends_at(self.pos) || self.at(self.pos, Cell::BLANK);
		let next = self.pos + indicators;
		let contraction = match sign.print {
			sym::SEMICOLON if starts => Some("be"),
			sym::SEMICOLON if between => Some("bb"),
			sym::COLON if starts && !spaced_after => Some("con"),
			sym::COLON if between => Some("cc"),
			sym::PERIOD if starts && !spaced_after => Some("dis"),
			_ => None,
		};
		if let Some(contraction) = contraction {
			self.needs_grade1(grade1, span, "a mark of punctuation", contraction);
		}
		if sign.print == sym::PERIOD && after_digit {
			let diagnostic = Diagnostic::new(DiagnosticCode::AmbiguousSymbol, span, sym::FULL_STOP_AFTER_NUMERAL)
				.with_alternatives(&["a decimal point at the end of the numeral"])
				.with_node(node.id);
			self.sink.diag_full(diagnostic);
		}
		// The ratio sign is the same cell. Print has no space after it (GTM 3.1.1), and one after a colon (GTM 11.5.5).
		let mark = self.at(next, ueb::COMMA) || self.sign_at(next, PUNCTUATION).is_some();
		let between_operands = ends_operand(items) && !spaced_after && !mark && self.close_at(next).is_none();
		if sign.print != sym::COLON || !between_operands {
			return node;
		}
		let diagnostic = Diagnostic::new(DiagnosticCode::AmbiguousSymbol, span, "read as a ratio sign")
			.with_alternatives(&["a colon that is punctuation"])
			.with_node(node.id);
		self.ratios.push(diagnostic);
		self.sink.node_with(node.id, NodeKind::Operator(sym::RATIO.to_string()), span)
	}

	/// Keeps a symbol this crate does not know: any prefixes and the cell after them (RUEB 2.1).
	pub(super) fn unsupported(&mut self) -> Node {
		let grade1 = self.begin_symbol();
		let prefixes = (self.pos..self.cells.len()).take_while(|&i| self.cell(i).is_some_and(is_prefix)).count();
		let end = self.pos + prefixes;
		if self.at(end, ueb::ARROW) && (grade1 || prefixes > 0) {
			return self.other_arrow(end + 1);
		}
		let filled = prefixes == 0
			|| (self.pos..end).all(|i| self.cell(i).is_some_and(|c| matches!(c.to_ascii(), '_' | '.' | '@')));
		if self.at(end, ueb::SHAPE) && filled && (grade1 || prefixes > 0) {
			return self.other_shape(end + 1);
		}
		if end >= self.cells.len() && prefixes > 0 {
			let message = "the input ends in the middle of a symbol".to_string();
			return self.unknown(prefixes, DiagnosticCode::PartialToken, message);
		}
		// A space, an indicator, or a character that is not braille does not end a symbol.
		let complete = self.cell(end).is_some_and(|c| c != Cell::BLANK && c != ueb::GRADE1);
		let count = (prefixes + usize::from(complete)).max(1);
		let message = if prefixes == 0 && !grade1 {
			"this is a contraction or a mark of punctuation, which are not supported; only mathematics is read"
		} else {
			"this symbol is not supported; it was kept as it is"
		};
		self.unknown(count, DiagnosticCode::UnsupportedConstruct, message.to_string())
	}

	/// Keeps a shape this crate does not know, whose indicator ends before `i`, up to its terminator or the space after it (GTM 14).
	pub(super) fn other_shape(&mut self, mut i: usize) -> Node {
		let begun = (i..self.cells.len()).all(|k| self.cell(k).is_some_and(|c| c == ueb::NUMERIC || is_prefix(c)));
		if begun {
			let message = "the input ends in the middle of a shape".to_string();
			return self.unknown(self.cells.len() - self.pos, DiagnosticCode::PartialToken, message);
		}
		while self.cell(i).is_some_and(|c| c != Cell::BLANK && c != ueb::SHAPE_TERMINATOR && c != ueb::GRADE1) {
			i += 1;
		}
		i += usize::from(self.at(i, ueb::SHAPE_TERMINATOR));
		let message = "this shape is not supported; it was kept as it is".to_string();
		self.unknown(i - self.pos, DiagnosticCode::UnsupportedConstruct, message)
	}

	/// Keeps an arrow this crate does not know, whose indicator ends before `i`: its shaft and tips, up to the cell for its direction (GTM 13).
	pub(super) fn other_arrow(&mut self, mut i: usize) -> Node {
		let component = |c: Cell| {
			matches!(c.to_ascii(), '3' | '7' | '1' | '9' | '5' | '4' | '0' | 'R' | 'W' | '&' | 'Y' | '\\' | '@' | ',')
		};
		while self.cell(i).is_some_and(component) {
			i += 1;
		}
		if i >= self.cells.len() {
			let message = "the input ends in the middle of an arrow".to_string();
			return self.unknown(i - self.pos, DiagnosticCode::PartialToken, message);
		}
		let directed =
			self.cell(i).is_some_and(|c| matches!(c.to_ascii(), 'O' | '[' | '+' | '%' | 'S' | '<' | ':' | '>'));
		let message = "this arrow is not supported; it was kept as it is".to_string();
		self.unknown(i + usize::from(directed) - self.pos, DiagnosticCode::UnsupportedConstruct, message)
	}

	pub(super) fn sign(&mut self, sign: &'static Sign) -> Node {
		let starts = self.pos == 0 || self.at(self.pos - 1, Cell::BLANK) || self.only_brackets;
		let grade1 = self.begin_symbol();
		let node = self.operator(sign.braille.len(), sign.print, sign.name);
		if ueb::cells(sign.braille).first() == Some(&ueb::ARROW) {
			self.needs_grade1(grade1, self.sink.span(node.id), "an arrow", "ou");
		} else if sign.print == sym::THEREFORE {
			self.needs_grade1(grade1, self.sink.span(node.id), "a therefore sign", "Child");
		}
		// A sign with something under or over it is not a bracket.
		let spaced_after = self.pos >= self.cells.len() || self.at(self.pos, Cell::BLANK) || self.modifies_at(self.pos);
		if sign.print == sym::LESS && starts && !spaced_after {
			// GTM 5: the angle brackets are the same cells, and unspaced from what they enclose.
			let diagnostic =
				Diagnostic::new(DiagnosticCode::AmbiguousSymbol, self.sink.span(node.id), "read as a less-than sign")
					.with_alternatives(&["an opening angle bracket, which is not supported"])
					.with_node(node.id);
			self.sink.diag_full(diagnostic);
		}
		node
	}
}
