//! AsciiMath text to symbols.
//!
//! A symbol is the longest name in the table that the text goes on with, so `inf` is `in` and `f`, and `sinh` is not `sin` and `h`. What no name fits is a numeral or a single character.

use std::sync::OnceLock;

use super::{SYMBOLS, Symbol, Takes};
use crate::{
	characters::{script_char, script_run},
	text::Span,
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Kind {
	End,
	Symbol(Symbol),
	/// Digits with at most one decimal point.
	Number,
	/// `::`, for which there is no name.
	Proportion,
	/// `text(...)` or `"..."`, with where its words are and whether it is closed.
	Quoted(Span, bool),
	/// A backslash with nothing after it.
	Backslash,
	Char(char),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Token {
	pub(super) kind: Kind,
	/// Where it is. The white space before it is not part of it, and a backslash before its name is.
	pub(super) span: Span,
}

/// The longest name in the table.
pub(super) const LONGEST: usize = 21;

pub(super) fn is_blank(c: char) -> bool {
	c.is_whitespace() || c <= ' '
}

/// The symbol that `text` begins with, and the length of its name.
fn symbol(text: &str) -> Option<(Symbol, usize)> {
	// The symbols by the first byte of their names, the longest first.
	static BY_FIRST: OnceLock<Vec<Vec<(&str, Symbol)>>> = OnceLock::new();
	let by_first = BY_FIRST.get_or_init(|| {
		let mut lists = vec![Vec::new(); 128];
		for &(name, symbol) in SYMBOLS {
			lists[usize::from(name.as_bytes()[0])].push((name, symbol));
		}
		for list in &mut lists {
			list.sort_by_key(|(name, _)| std::cmp::Reverse(name.len()));
		}
		lists
	});
	let list = by_first.get(usize::from(*text.as_bytes().first()?))?;
	list.iter().find(|(name, _)| text.starts_with(name)).map(|&(name, symbol)| (symbol, name.len()))
}

/// How long the numeral is that `text` begins with. Zero if there is none.
fn numeral(text: &str) -> usize {
	let digits = |from: usize| text.as_bytes()[from..].iter().take_while(|b| b.is_ascii_digit()).count();
	let whole = digits(0);
	// `1...n` has an ellipsis in it and not a decimal point.
	if !text[whole..].starts_with('.') || text[whole..].starts_with("...") {
		return whole;
	}
	match digits(whole + 1) {
		0 if whole == 0 => 0,
		// A point after the digits that ends the input is a full stop.
		0 if !crate::symbols::point_is_decimal(&text[whole + 1..]) => whole,
		part => whole + 1 + part,
	}
}

/// What is in the brackets that `text` begins with, after any white space: where it begins, where it ends, and whether the bracket is closed. Other brackets in it do not count.
fn bracketed(text: &str) -> Option<(usize, usize, bool)> {
	let open = text.len() - text.trim_start_matches(is_blank).len();
	let close = match text[open..].chars().next()? {
		'(' => ')',
		'[' => ']',
		'{' => '}',
		_ => return None,
	};
	let inside = open + 1;
	Some(match text[inside..].find(close) {
		Some(end) => (inside, inside + end, true),
		None => (inside, text.len(), false),
	})
}

/// The symbol at `pos` or after the white space there.
pub(super) fn next(text: &str, pos: usize) -> Token {
	let rest = text[pos..].trim_start_matches(is_blank);
	let start = text.len() - rest.len();
	let token = |kind, len: usize| Token { kind, span: Span::new(start, start + len) };
	let Some(c) = rest.chars().next() else { return token(Kind::End, 0) };
	// A backslash before a name is allowed and means nothing.
	let after = rest.strip_prefix('\\').filter(|after| !after.starts_with(['\\', ' ']));
	if after == Some("") {
		return token(Kind::Backslash, 1);
	}
	let slash = usize::from(after.is_some());
	let rest = after.unwrap_or(rest);
	let c = if slash == 1 { rest.chars().next().unwrap_or(c) } else { c };
	if is_blank(c) && slash == 1 {
		return token(Kind::Backslash, 1);
	}
	if c == '"' {
		let (end, closed) = match rest[1..].find('"') {
			Some(end) => (end + 2, true),
			None => (rest.len(), false),
		};
		let from = start + slash;
		let inside = Span::new(from + 1, from + end - usize::from(closed));
		return token(Kind::Quoted(inside, closed), slash + end);
	}
	// The table has only the names that can be typed on any keyboard.
	if c == '′' {
		return token(Kind::Symbol(Symbol::Prime), slash + c.len_utf8());
	}
	if c == '°' {
		return token(Kind::Symbol(Symbol::Degree), slash + c.len_utf8());
	}
	if let Some((_, superscript)) = script_char(c) {
		let run: usize = rest.chars().take(script_run(rest.chars())).map(char::len_utf8).sum();
		return token(Kind::Symbol(Symbol::Script(superscript)), slash + run);
	}
	if let Some((symbol, len)) = symbol(rest) {
		let takes_brackets = matches!(symbol, Symbol::Text | Symbol::WideSpace | Symbol::Unsupported(Takes::Attribute));
		if takes_brackets && let Some((from, to, closed)) = bracketed(&rest[len..]) {
			let at = start + slash + len;
			let kind = match symbol {
				Symbol::Text => Kind::Quoted(Span::new(at + from, at + to), closed),
				other => Kind::Symbol(other),
			};
			return token(kind, slash + len + to + usize::from(closed));
		}
		return token(Kind::Symbol(symbol), slash + len);
	}
	let len = numeral(rest);
	if len > 0 {
		return token(Kind::Number, slash + len);
	}
	// `{::}` is empty, with `:}` closing it.
	if rest.starts_with("::") && symbol(&rest[1..]).is_none() {
		return token(Kind::Proportion, slash + 2);
	}
	token(Kind::Char(c), slash + c.len_utf8())
}

#[cfg(test)]
mod tests {
	use super::*;

	fn cut(text: &str) -> Vec<&str> {
		let mut pieces = Vec::new();
		let mut pos = 0;
		loop {
			let token = next(text, pos);
			if token.kind == Kind::End {
				return pieces;
			}
			pieces.push(&text[token.span.start..token.span.end]);
			pos = token.span.end;
		}
	}

	#[test]
	fn the_longest_name_is_the_one() {
		assert_eq!(LONGEST, SYMBOLS.iter().map(|(name, _)| name.len()).max().unwrap_or_default());
		assert_eq!(cut("sinhx"), ["sinh", "x"]);
		assert_eq!(cut("inf"), ["in", "f"]);
		assert_eq!(cut("a<=>b"), ["a", "<=>", "b"]);
		assert_eq!(cut("|><|"), ["|><|"]);
		assert_eq!(cut("x_|_y"), ["x", "_|_", "y"]);
		assert_eq!(cut("{::}"), ["{:", ":}"]);
		assert_eq!(cut("a::b"), ["a", "::", "b"]);
		assert_eq!(cut(r"\alpha\\ \x"), [r"\alpha", r"\\", r"\x"]);
		assert_eq!(cut(r"a\ b\"), ["a", r"\ ", "b", r"\"]);
	}

	#[test]
	fn numerals() {
		assert_eq!(cut("3.14x"), ["3.14", "x"]);
		assert_eq!(cut(".5.6"), [".5", ".6"]);
		assert_eq!(cut("3.x"), ["3.", "x"]);
		assert_eq!(cut("1...9"), ["1", "...", "9"]);
		assert_eq!(cut("x."), ["x", "."]);
	}

	#[test]
	fn text() {
		assert_eq!(cut(r#"x"a b"y"#), ["x", r#""a b""#, "y"]);
		assert_eq!(cut("text (a b)y"), ["text (a b)", "y"]);
		assert_eq!(cut("text{a)}y"), ["text{a)}", "y"]);
		assert_eq!(cut("text(ab"), ["text(ab"]);
		assert_eq!(cut("text x"), ["text", "x"]);
		assert_eq!(cut("color(red)(x)"), ["color(red)", "(", "x", ")"]);
	}
}
