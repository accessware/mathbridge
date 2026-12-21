//! UnicodeMath text to tokens.
//!
//! Most of UnicodeMath is single characters, and the parser looks at them one at a time. What this does first is what Word does as it is typed: `\alpha` becomes `α`, `<=` becomes `≤`, and `/` before a sign puts a stroke through it. A space is a token, since it ends an operand.

use super::{DIFFERENTIALS, keyword};
use crate::{
	characters::script_char,
	faces::{self, Face},
	symbols as sym,
	text::Span,
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Kind {
	End,
	/// White space, which ends an operand.
	Space,
	/// A no-break space or a zero-width one, which does not.
	Glue,
	/// A letter, as written or as a keyword gave it.
	Letter(char),
	/// Digits, with a decimal point between them.
	Number,
	/// Any other character, as written or as a keyword gave it.
	Char(char),
	/// A sign that a shorthand such as `<=` or `/=` stands for.
	Sign(&'static str),
	/// A backslash and the character after it, which is that character as a sign and nothing else.
	Literal(char),
	/// Text in quotation marks: where the text is, and whether the quotation is closed.
	Text(Span, bool),
	/// A backslash and a name that is no keyword.
	UnknownKeyword,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Token {
	pub(super) kind: Kind,
	pub(super) span: Span,
}

/// True for white space that ends an operand.
pub(super) fn is_space(c: char) -> bool {
	matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{2000}'..='\u{200A}' | '\u{202F}' | '\u{205F}' | '\u{3000}')
		|| (c < ' ' && c != '\0')
}

/// True for the spaces that do not end an operand.
pub(super) fn is_glue(c: char) -> bool {
	matches!(c, '\u{00A0}' | '\u{200B}')
}

/// The two-character shorthands of section 3.11, and what each becomes.
const SHORTHANDS: &[(&str, &str)] = &[
	("+-", sym::PLUS_MINUS),
	("-+", sym::MINUS_PLUS),
	("<=", sym::LESS_EQUAL),
	(">=", sym::GREATER_EQUAL),
	("<<", sym::MUCH_LESS),
	(">>", sym::MUCH_GREATER),
	("~=", sym::CONGRUENT),
	("->", sym::RIGHT_ARROW),
	("::", sym::PROPORTION),
];

/// True if `before` and `after`, written one after the other, would be read as a shorthand.
pub(super) fn is_shorthand(before: char, after: char) -> bool {
	SHORTHANDS.iter().any(|(pair, _)| pair.starts_with(before) && pair.ends_with(after) && pair.len() == 2)
}

/// The token at `pos`.
pub(super) fn next(text: &str, pos: usize) -> Token {
	let rest = &text[pos..];
	let Some(c) = rest.chars().next() else { return Token { kind: Kind::End, span: Span::empty(pos) } };
	let span = |len: usize| Span::new(pos, pos + len);
	if is_space(c) {
		let len = rest.find(|c: char| !is_space(c)).unwrap_or(rest.len());
		return Token { kind: Kind::Space, span: span(len) };
	}
	if is_glue(c) {
		return Token { kind: Kind::Glue, span: span(c.len_utf8()) };
	}
	if c.is_ascii_digit() || (c == '.' && rest[1..].starts_with(|c: char| c.is_ascii_digit())) {
		return Token { kind: Kind::Number, span: span(numeral(rest)) };
	}
	if let Some((face, _)) = faces::split_digit(c) {
		return Token { kind: Kind::Number, span: span(styled_numeral(rest, face)) };
	}
	if c == '\\' {
		return backslash(rest, pos);
	}
	if c == '"' {
		return quoted(rest, pos);
	}
	if let Some((pair, sign)) = SHORTHANDS.iter().find(|(pair, _)| rest.starts_with(pair)) {
		return Token { kind: Kind::Sign(sign), span: span(pair.len()) };
	}
	// A stroke through the sign after it: `/=` is `≠`. Then U+0338 after a sign, which does the same.
	let after = rest[c.len_utf8()..].chars().next();
	if c == '/'
		&& let Some(after) = after
		&& let Some(negated) = sym::negated(sym::canonical_operator(&after.to_string()))
	{
		return Token { kind: Kind::Sign(negated), span: span(1 + after.len_utf8()) };
	}
	if after == Some('\u{0338}')
		&& let Some(negated) = sym::negated(sym::canonical_operator(&c.to_string()))
	{
		return Token { kind: Kind::Sign(negated), span: span(c.len_utf8() + 2) };
	}
	Token { kind: classify(c), span: span(c.len_utf8()) }
}

/// What a character is, as a token.
fn classify(c: char) -> Kind {
	if let Some(&(_, letter)) = DIFFERENTIALS.iter().find(|(other, _)| *other == c) {
		return Kind::Letter(letter);
	}
	// U+2132, a turned capital F, is a letter that UnicodeMath gives a use of its own, and `ⁿ` and the like are scripts.
	if c.is_alphabetic() && c != '\u{2132}' && script_char(c).is_none() {
		Kind::Letter(c)
	} else if is_space(c) {
		Kind::Space
	} else if is_glue(c) {
		Kind::Glue
	} else {
		Kind::Char(c)
	}
}

/// How long the numeral in `face` is that `text` begins with: its digits, with a decimal point only between two of them.
fn styled_numeral(text: &str, face: Face) -> usize {
	let digit = |c: Option<char>| c.and_then(faces::split_digit).is_some_and(|(f, _)| f == face);
	let mut chars = text.char_indices().peekable();
	let mut end = 0;
	while let Some((i, c)) = chars.next() {
		let next = chars.peek().map(|&(_, c)| c);
		if digit(Some(c)) || (c == '.' && end > 0 && digit(next)) {
			end = i + c.len_utf8();
		} else {
			break;
		}
	}
	end
}

/// How long the numeral is that `text` begins with: digits, with a decimal point between digits or before them, after them where something follows (see [`sym::point_is_decimal`]), or before an overbar, as in `0.¯3`, where the digits after it repeat. A comma before three digits is part of it too, as in `1,000`; in `[0,1]` it is not.
fn numeral(text: &str) -> usize {
	let bytes = text.as_bytes();
	let digits = |from: usize| bytes[from.min(bytes.len())..].iter().take_while(|b| b.is_ascii_digit()).count();
	let mut end = digits(0);
	while end > 0 && bytes.get(end) == Some(&b',') && digits(end + 1) == 3 {
		end += 4;
	}
	if bytes.get(end) == Some(&b'.') && bytes.get(end + 1).is_some_and(u8::is_ascii_digit) {
		end += 1;
		end += bytes[end..].iter().take_while(|b| b.is_ascii_digit()).count();
	} else if end > 0
		&& bytes.get(end) == Some(&b'.')
		&& !text[end..].starts_with("..")
		&& !text[end + 1..].starts_with('\u{AF}')
		&& sym::point_is_decimal(&text[end + 1..])
	{
		// A point after the digits is a decimal point, unless it ends the input.
		end += 1;
	}
	if end > 0 && bytes.get(end) == Some(&b'.') && text[end + 1..].starts_with('\u{AF}') {
		end += 1;
	}
	end
}

/// A keyword, an escaped character, or a backslash alone. A space after a keyword ends it and goes with it, as it does in Word.
fn backslash(rest: &str, pos: usize) -> Token {
	let name_len = rest[1..].find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(rest.len() - 1);
	if name_len == 0 {
		return match rest[1..].chars().next() {
			Some(c) => Token { kind: Kind::Literal(c), span: Span::new(pos, pos + 1 + c.len_utf8()) },
			None => Token { kind: Kind::UnknownKeyword, span: Span::new(pos, pos + 1) },
		};
	}
	let name = &rest[1..1 + name_len];
	let found = keyword(name).or_else(|| code_point(name));
	let mut len = 1 + name_len;
	if found.is_some() && rest[len..].starts_with(' ') {
		len += 1;
	}
	let span = Span::new(pos, pos + len);
	match found {
		Some(c) => Token { kind: classify(c), span },
		None => Token { kind: Kind::UnknownKeyword, span },
	}
}

/// The character of `√` and its like, as UnicodeMathML has them.
fn code_point(name: &str) -> Option<char> {
	let hex = name.strip_prefix('u').filter(|hex| (4..=6).contains(&hex.len()))?;
	u32::from_str_radix(hex, 16).ok().and_then(char::from_u32)
}

/// Text in quotation marks. `\"` is a quotation mark in it.
fn quoted(rest: &str, pos: usize) -> Token {
	let mut escaped = false;
	for (at, c) in rest.char_indices().skip(1) {
		match c {
			'"' if !escaped => {
				let inside = Span::new(pos + 1, pos + at);
				return Token { kind: Kind::Text(inside, true), span: Span::new(pos, pos + at + 1) };
			}
			'\\' => escaped = !escaped,
			_ => escaped = false,
		}
	}
	Token { kind: Kind::Text(Span::new(pos + 1, pos + rest.len()), false), span: Span::new(pos, pos + rest.len()) }
}

#[cfg(test)]
mod tests {
	use super::*;

	fn kinds(text: &str) -> Vec<Kind> {
		let mut pos = 0;
		let mut out = Vec::new();
		loop {
			let token = next(text, pos);
			if token.kind == Kind::End {
				return out;
			}
			out.push(token.kind);
			pos = token.span.end;
		}
	}

	#[test]
	fn keywords_and_shorthands_become_characters() {
		assert_eq!(kinds(r"\alpha x"), [Kind::Letter('α'), Kind::Letter('x')]);
		assert_eq!(kinds(r"\sum_"), [Kind::Char('∑'), Kind::Char('_')]);
		assert_eq!(kinds("a<=b"), [Kind::Letter('a'), Kind::Sign(sym::LESS_EQUAL), Kind::Letter('b')]);
		assert_eq!(kinds("a/=b"), [Kind::Letter('a'), Kind::Sign(sym::NOT_EQUAL), Kind::Letter('b')]);
		assert_eq!(kinds("a/b"), [Kind::Letter('a'), Kind::Char('/'), Kind::Letter('b')]);
		assert_eq!(kinds(r"\/"), [Kind::Literal('/')]);
		assert_eq!(kinds(r"\foo"), [Kind::UnknownKeyword]);
		assert_eq!(kinds("3.14."), [Kind::Number, Kind::Char('.')]);
		assert_eq!(kinds("\u{1D465}"), [Kind::Letter('\u{1D465}')]);
		assert_eq!(kinds("\u{2146}x"), [Kind::Letter('d'), Kind::Letter('x')]);
	}

	#[test]
	fn text_is_quoted() {
		assert_eq!(kinds(r#""a \"b\" c" x"#), [Kind::Text(Span::new(1, 10), true), Kind::Space, Kind::Letter('x')]);
		assert_eq!(kinds(r#""ab"#), [Kind::Text(Span::new(1, 3), false)]);
	}
}
