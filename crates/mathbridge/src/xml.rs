//! A tolerant XML tokenizer, and the escaping of text in XML.
//!
//! It cuts text into tags and the text between them and never fails. Markup that the end of the input cuts short is a [`Token::Partial`]; a `<` that begins nothing is a [`Token::Stray`]. Every byte of the input belongs to exactly one token.
//!
//! It is not a conforming XML parser and does not try to be: no DTDs, no namespaces beyond ignoring prefixes, and no validation.
//!
//! All the delimiters it looks for are ASCII, so slicing at the positions it finds is always on a character boundary.

use crate::{diag::DiagnosticCode, map::Part, sink::Sink, text::Span, tree::NodeId};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Token<'a> {
	/// `<name ...>` or `<name .../>`.
	Start {
		/// The name as written, with any namespace prefix.
		name: &'a str,
		/// Everything between the name and the closing `>` or `/>`.
		attributes: &'a str,
		self_closing: bool,
	},
	/// `</name>`.
	End { name: &'a str },
	/// Text between tags, with character references not yet decoded.
	Text(&'a str),
	/// A comment, processing instruction, or declaration.
	Ignorable,
	/// A CDATA section. Unlike a comment it holds character data, so it cannot be passed over in silence.
	CData,
	/// Markup cut off by the end of the input.
	Partial,
	/// A `<` that does not begin a tag, or a tag broken off by another `<`.
	Stray,
}

fn is_name_start(b: u8) -> bool {
	b.is_ascii_alphabetic() || b == b'_' || b == b':' || b >= 0x80
}

fn is_name_byte(b: u8) -> bool {
	is_name_start(b) || b.is_ascii_digit() || b == b'-' || b == b'.'
}

/// How the children of an element ended, as the MathML and Office Math readers find it.
#[derive(Clone, Copy)]
pub(crate) enum End {
	/// With the element's own end tag.
	Tag(Span),
	/// With the end of the input.
	Input,
	/// With the end tag of an enclosing element.
	Implied,
}

impl End {
	/// Records how the element `name`, whose start tag is at `start`, ended, and returns whether it counts as closed. `report` is false for elements whose tree node has its own way of saying it was left open.
	pub(crate) fn record(self, sink: &mut Sink, id: NodeId, part: Part, start: Span, name: &str, report: bool) -> bool {
		match self {
			End::Tag(span) => {
				sink.seg(span, id, part, "end tag");
				true
			}
			End::Input => {
				if report {
					sink.diag(DiagnosticCode::UnclosedDelimiter, start, format!("<{name}> is not closed"));
				}
				false
			}
			End::Implied => {
				sink.diag(DiagnosticCode::Syntax, start, format!("<{name}> has no end tag of its own"));
				true
			}
		}
	}
}

/// Where the token at `pos` begins, or the end of the text if there is none.
pub(crate) fn offset(tokens: &[(Token<'_>, Span)], pos: usize, text: &str) -> usize {
	tokens.get(pos).map_or(text.len(), |t| t.1.start)
}

/// The position just past the element whose start tag is at `pos`.
///
/// It goes by name, so that an element left open inside does not take the end tag of one outside, and with it the rest of the input: an end tag closes its own element and what is still open in it, and one for an element outside ends this one, and is left for that.
pub(crate) fn past_element(tokens: &[(Token<'_>, Span)], mut pos: usize) -> usize {
	let mut open: Vec<&str> = Vec::new();
	while let Some(&(token, _)) = tokens.get(pos) {
		match token {
			Token::Start { name, self_closing: false, .. } => open.push(name),
			Token::End { name } => match open.iter().rposition(|n| *n == name) {
				Some(at) => open.truncate(at),
				None if !open.is_empty() => break,
				None => {}
			},
			_ => {}
		}
		pos += 1;
		if open.is_empty() {
			break;
		}
	}
	pos
}

pub(crate) fn tokenize(text: &str) -> Vec<(Token<'_>, Span)> {
	let bytes = text.as_bytes();
	let mut tokens = Vec::new();
	let mut i = 0;
	while i < bytes.len() {
		let rest = &text[i..];
		let (token, len) = if bytes[i] != b'<' {
			let len = rest.find('<').unwrap_or(rest.len());
			(Token::Text(&rest[..len]), len)
		} else if let Some(comment) = rest.strip_prefix("<!--") {
			match comment.find("-->") {
				Some(k) => (Token::Ignorable, 4 + k + 3),
				None => (Token::Partial, rest.len()),
			}
		} else if rest.starts_with("<?") {
			match rest.find("?>") {
				Some(k) => (Token::Ignorable, k + 2),
				None => (Token::Partial, rest.len()),
			}
		} else if rest.starts_with("<![CDATA[") {
			match rest.find("]]>") {
				Some(k) => (Token::CData, k + 3),
				None => (Token::Partial, rest.len()),
			}
		} else if rest.starts_with("<!") {
			match rest.find('>') {
				Some(k) => (Token::Ignorable, k + 1),
				None => (Token::Partial, rest.len()),
			}
		} else {
			tag(rest)
		};
		tokens.push((token, Span::new(i, i + len)));
		i += len;
	}
	tokens
}

/// The tag at the start of `rest`, which begins with `<`, and its length.
fn tag(rest: &str) -> (Token<'_>, usize) {
	let bytes = rest.as_bytes();
	let closing = bytes.get(1) == Some(&b'/');
	let name_start = if closing { 2 } else { 1 };
	match bytes.get(name_start) {
		None => return (Token::Partial, rest.len()),
		Some(&b) if !is_name_start(b) => return (Token::Stray, 1),
		Some(_) => {}
	}
	let name_len = bytes[name_start..].iter().take_while(|b| is_name_byte(**b)).count();
	let name_end = name_start + name_len;
	let name = &rest[name_start..name_end];

	// Find the closing `>`, which does not count inside a quoted attribute value.
	let mut quote = None;
	let mut k = name_end;
	loop {
		let Some(&b) = bytes.get(k) else { return (Token::Partial, rest.len()) };
		match quote {
			Some(q) if b == q => quote = None,
			Some(_) => {}
			None => match b {
				b'"' | b'\'' => quote = Some(b),
				b'>' => break,
				b'<' => return (Token::Stray, k),
				_ => {}
			},
		}
		k += 1;
	}
	if closing {
		return (Token::End { name }, k + 1);
	}
	let inner = rest[name_end..k].trim_end();
	match inner.strip_suffix('/') {
		Some(attributes) => (Token::Start { name, attributes, self_closing: true }, k + 1),
		None => (Token::Start { name, attributes: inner, self_closing: false }, k + 1),
	}
}

/// The name without its namespace prefix.
pub(crate) fn local_name(name: &str) -> &str {
	name.rsplit(':').next().unwrap_or(name)
}

/// One attribute of a start tag: its name as written, and its value as written, without quotation marks and with character references not decoded. `None` for one with no value, which HTML allows.
type Attribute<'a> = (&'a str, Option<&'a str>);

/// The attributes in the attribute text of a start tag, in order. A value may be in quotation marks or, as HTML allows, without them. `Err` holds those read before something that is no attribute.
fn attribute_list(attributes: &str) -> Result<Vec<Attribute<'_>>, Vec<Attribute<'_>>> {
	let mut found = Vec::new();
	let mut rest = attributes;
	loop {
		rest = rest.trim_start();
		if rest.is_empty() {
			return Ok(found);
		}
		if !is_name_start(rest.as_bytes()[0]) {
			return Err(found);
		}
		let name_len = rest.bytes().take_while(|b| is_name_byte(*b)).count();
		let name = &rest[..name_len];
		rest = &rest[name_len..];
		let Some(value) = rest.trim_start().strip_prefix('=') else {
			found.push((name, None));
			continue;
		};
		let value = value.trim_start();
		match value.chars().next() {
			Some(quote @ ('"' | '\'')) => {
				let Some(len) = value[1..].find(quote) else { return Err(found) };
				found.push((name, Some(&value[1..1 + len])));
				rest = &value[1 + len + 1..];
			}
			_ => {
				let len = value
					.find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '=' | '<' | '>' | '`'))
					.unwrap_or(value.len());
				if len == 0 {
					return Err(found);
				}
				found.push((name, Some(&value[..len])));
				rest = &value[len..];
			}
		}
	}
}

/// The value of attribute `wanted` in the attribute text of a start tag, with character references not decoded. The value may be unquoted, as HTML allows: `mathvariant=bold`.
pub(crate) fn attribute<'a>(attributes: &'a str, wanted: &str) -> Option<&'a str> {
	let (Ok(list) | Err(list)) = attribute_list(attributes);
	list.into_iter().find(|(name, _)| local_name(name) == wanted).and_then(|(_, value)| value)
}

/// True if a tag in `text`, or an attribute of one, has a name with the namespace prefix `prefix`.
pub(crate) fn uses_prefix(text: &str, prefix: &str) -> bool {
	let has = |name: &str| name.split_once(':').is_some_and(|(before, _)| before == prefix);
	tokenize(text).iter().any(|(token, _)| match *token {
		Token::Start { name, attributes, .. } => {
			let (Ok(list) | Err(list)) = attribute_list(attributes);
			has(name) || list.iter().any(|(name, _)| has(name))
		}
		_ => false,
	})
}

/// True if `text` is exactly one well-formed element: its tags balance by name and nothing is cut off or stray.
pub(crate) fn is_one_element(text: &str) -> bool {
	let tokens = tokenize(text);
	let mut open: Vec<&str> = Vec::new();
	for (i, (token, _)) in tokens.iter().enumerate() {
		match *token {
			Token::Start { name, self_closing, .. } => {
				if open.is_empty() && i != 0 {
					return false;
				}
				if !self_closing {
					open.push(name);
				} else if open.is_empty() && i + 1 != tokens.len() {
					return false;
				}
			}
			Token::End { name } => {
				if open.pop() != Some(name) {
					return false;
				}
				if open.is_empty() && i + 1 != tokens.len() {
					return false;
				}
			}
			Token::Text(_) | Token::Ignorable => {
				if open.is_empty() {
					return false;
				}
			}
			Token::Partial | Token::Stray | Token::CData => return false,
		}
	}
	open.is_empty() && !tokens.is_empty()
}

/// The named character references that XML itself has, in order of name.
pub(crate) const XML_ENTITIES: &[(&str, &str)] =
	&[("amp", "&"), ("apos", "'"), ("gt", ">"), ("lt", "<"), ("quot", "\"")];

/// Replaces character references in `raw` with the characters they stand for. `names` are those with names, in order of name, and what they stand for. A reference that is unknown, malformed, or cut off is left as written and listed in the second result.
pub(crate) fn decode<'a>(raw: &'a str, names: &[(&str, &str)]) -> (String, Vec<&'a str>) {
	let mut out = String::with_capacity(raw.len());
	let mut unknown = Vec::new();
	let mut rest = raw;
	while let Some(amp) = rest.find('&') {
		out.push_str(&rest[..amp]);
		let tail = &rest[amp..];
		// A reference is `&`, a short run of name characters, and `;`.
		let body_len = tail[1..].bytes().take(40).take_while(|b| b.is_ascii_alphanumeric() || *b == b'#').count();
		let body = &tail[1..1 + body_len];
		let terminated = tail[1 + body_len..].starts_with(';');
		let decoded = if !terminated {
			None
		} else if let Some(hex) = body.strip_prefix("#x").or_else(|| body.strip_prefix("#X")) {
			// A reference to a character that XML does not allow, as `&#x1;`, is not one.
			u32::from_str_radix(hex, 16).ok().and_then(char::from_u32).filter(|c| is_allowed(*c)).map(String::from)
		} else if let Some(decimal) = body.strip_prefix('#') {
			decimal.parse::<u32>().ok().and_then(char::from_u32).filter(|c| is_allowed(*c)).map(String::from)
		} else {
			names.binary_search_by_key(&body, |&(name, _)| name).ok().map(|at| names[at].1.to_string())
		};
		let len = 1 + body_len + usize::from(terminated);
		match decoded {
			Some(text) => out.push_str(&text),
			None => {
				out.push_str(&tail[..len]);
				unknown.push(&tail[..len]);
			}
		}
		rest = &tail[len..];
	}
	out.push_str(rest);
	(out, unknown)
}

/// True if XML 1.0 allows `c` in a document, as text or written as a reference: not the control characters other than tab and the two line ends, and not U+FFFE or U+FFFF.
pub(crate) fn is_allowed(c: char) -> bool {
	!matches!(c, '\0'..='\u{8}' | '\u{B}' | '\u{C}' | '\u{E}'..='\u{1F}' | '\u{FFFE}' | '\u{FFFF}')
}

/// Appends `text` to `out` with the characters XML reserves escaped, and U+FFFD for each one that XML does not allow. True if there was one.
pub(crate) fn escape(text: &str, out: &mut String) -> bool {
	let mut replaced = false;
	for c in text.chars() {
		match c {
			'&' => out.push_str("&amp;"),
			'<' => out.push_str("&lt;"),
			'>' => out.push_str("&gt;"),
			c if !is_allowed(c) => {
				out.push('\u{FFFD}');
				replaced = true;
			}
			c => out.push(c),
		}
	}
	replaced
}

/// `text`, which must be one element, written again so that it is well formed: every attribute with a value in quotation marks, and text and values escaped, with the references in them decoded by `names`. With no `prefixes`, each element is written by its local name, in the default namespace; otherwise each must have one of them, which the caller declares. Declarations of namespaces are left out, and an attribute may have no prefix but `xml` and those.
///
/// `None` if it is not one element, or if something in it cannot be written so: a name with another prefix, an attribute with no value or given twice, a reference that is not known, a character that XML does not allow, or a CDATA section, whose content is not looked at.
pub(crate) fn rewrite(text: &str, names: &[(&str, &str)], prefixes: &[&str]) -> Option<String> {
	if !is_one_element(text) {
		return None;
	}
	let element = |name: &str| -> Option<String> {
		match name.split_once(':') {
			_ if prefixes.is_empty() => Some(local_name(name).to_string()),
			Some((prefix, _)) if prefixes.contains(&prefix) => Some(name.to_string()),
			_ => None,
		}
	};
	let clean = |raw: &str, out: &mut String| -> Option<()> {
		let (decoded, unknown) = decode(raw, names);
		(unknown.is_empty() && !escape(&decoded, out)).then_some(())
	};
	let mut out = String::with_capacity(text.len());
	for (token, _) in tokenize(text) {
		match token {
			Token::Start { name, attributes, self_closing } => {
				out.push('<');
				out.push_str(&element(name)?);
				let mut seen = Vec::new();
				for (attribute, value) in attribute_list(attributes).ok()? {
					let own = match attribute.split_once(':') {
						None => true,
						Some(("xmlns", _)) => continue,
						Some((other, _)) => other == "xml" || prefixes.contains(&other),
					};
					if attribute == "xmlns" {
						continue;
					}
					if !own || seen.contains(&attribute) {
						return None;
					}
					seen.push(attribute);
					out.push(' ');
					out.push_str(attribute);
					let mut written = String::new();
					clean(value?, &mut written)?;
					out.push_str("=\"");
					out.push_str(&written.replace('"', "&quot;"));
					out.push('"');
				}
				out.push_str(if self_closing { "/>" } else { ">" });
			}
			Token::End { name } => {
				out.push_str("</");
				out.push_str(&element(name)?);
				out.push('>');
			}
			Token::Text(raw) => clean(raw, &mut out)?,
			Token::Ignorable => {}
			Token::CData | Token::Partial | Token::Stray => return None,
		}
	}
	Some(out)
}

#[cfg(test)]
mod tests {
	use super::*;

	fn kinds(text: &str) -> Vec<Token<'_>> {
		let tokens = tokenize(text);
		let mut at = 0;
		for (_, span) in &tokens {
			assert_eq!(span.start, at, "tokens must cover the text");
			assert!(span.end > span.start);
			at = span.end;
		}
		assert_eq!(at, text.len());
		tokens.into_iter().map(|(t, _)| t).collect()
	}

	#[test]
	fn well_formed() {
		assert_eq!(
			kinds(r#"<m:mi mathvariant="bold">x</m:mi><mrow/>"#),
			[
				Token::Start { name: "m:mi", attributes: r#" mathvariant="bold""#, self_closing: false },
				Token::Text("x"),
				Token::End { name: "m:mi" },
				Token::Start { name: "mrow", attributes: "", self_closing: true },
			]
		);
		assert_eq!(kinds("<!-- a > b --><?xml version='1.0'?><!DOCTYPE math>"), [Token::Ignorable; 3]);
		assert_eq!(
			kinds(r#"<mo fence=">">"#),
			[Token::Start { name: "mo", attributes: r#" fence=">""#, self_closing: false }]
		);
	}

	#[test]
	fn cut_off_and_broken() {
		assert_eq!(kinds("<"), [Token::Partial]);
		assert_eq!(kinds("</"), [Token::Partial]);
		assert_eq!(kinds("<mfr"), [Token::Partial]);
		assert_eq!(
			kinds("<mi>x</m"),
			[Token::Start { name: "mi", attributes: "", self_closing: false }, Token::Text("x"), Token::Partial]
		);
		assert_eq!(kinds("<!-- never ends"), [Token::Partial]);
		// A CDATA section may contain `>`, and is not a comment.
		assert_eq!(kinds("<![CDATA[a > b]]><mi/>").first(), Some(&Token::CData));
		assert_eq!(kinds("<![CDATA[never ends"), [Token::Partial]);
		assert_eq!(kinds(r#"<mi a="1"#), [Token::Partial]);
		assert_eq!(kinds("a < b"), [Token::Text("a "), Token::Stray, Token::Text(" b")]);
		assert_eq!(kinds("<3"), [Token::Stray, Token::Text("3")]);
		assert_eq!(kinds("<mi<mn>"), [Token::Stray, Token::Start { name: "mn", attributes: "", self_closing: false }]);
	}

	#[test]
	fn attributes() {
		let text = r#" linethickness = "0" m:bevelled='true' flag other="x""#;
		assert_eq!(attribute(text, "linethickness"), Some("0"));
		assert_eq!(attribute(text, "bevelled"), Some("true"));
		assert_eq!(attribute(text, "other"), Some("x"));
		assert_eq!(attribute(text, "missing"), None);
		assert_eq!(attribute(r#" a="unterminated"#, "a"), None);
	}

	#[test]
	fn one_element() {
		assert!(is_one_element("<mtext>hi</mtext>"));
		assert!(is_one_element("<mspace/>"));
		assert!(is_one_element("<a><b/><c>x</c></a>"));
		assert!(!is_one_element(""));
		assert!(!is_one_element("text"));
		assert!(!is_one_element("<a></b>"));
		assert!(!is_one_element("<a>"));
		assert!(!is_one_element("<a/><b/>"));
		assert!(!is_one_element("<a></a>x"));
		assert!(!is_one_element("<a"));
	}

	#[test]
	fn decoding() {
		let names = &[("InvisibleTimes", "\u{2062}"), ("amp", "&"), ("lt", "<"), ("minus", "\u{2212}")];
		let decode = |raw| decode(raw, names);
		assert_eq!(decode("a &lt; b"), ("a < b".to_string(), vec![]));
		assert_eq!(decode("&#x2212;&#8722;&minus;"), ("\u{2212}\u{2212}\u{2212}".to_string(), vec![]));
		assert_eq!(decode("&InvisibleTimes;"), ("\u{2062}".to_string(), vec![]));
		assert_eq!(decode("&nosuch;x"), ("&nosuch;x".to_string(), vec!["&nosuch;"]));
		assert_eq!(decode("&alph"), ("&alph".to_string(), vec!["&alph"]));
		assert_eq!(decode("&#xD800;"), ("&#xD800;".to_string(), vec!["&#xD800;"]), "a surrogate is not a character");
		assert_eq!(decode("&#0;"), ("&#0;".to_string(), vec!["&#0;"]));
		assert_eq!(decode("& &"), ("& &".to_string(), vec!["&", "&"]));
		assert_eq!(decode("é&"), ("é&".to_string(), vec!["&"]));
	}

	#[test]
	fn escaping() {
		let mut out = String::new();
		escape("a<b&c>d−", &mut out);
		assert_eq!(out, "a&lt;b&amp;c&gt;d−");
	}
}
