//! What decides the spaces between tokens, and which tokens will be read as something else beside their neighbours.

use super::{
	BASELINE, COMPARISON_SIGNS, Cell, Kind, NodeId, OPERATION_SIGNS, Part, Token, linearize::cells, nem, sign_for, sym,
};

/// How a shape stands to what is around it, where the space after it, if it has one, would go.
pub(super) enum ShapeSpacing {
	/// What comes next is its identification, with a space between (Rule 17.10.1).
	Identified,
	/// It comes between two things, where something was left out. Example 17-52 has no space if that is a sign of operation, and Examples 17-53 and 6-19 have one on each side if it is something else.
	Between,
	/// It ends an operand that has something else before it, as in Example 17-51, or nothing that its identification could be comes next.
	Unspaced { after_operand: bool },
}

/// The spacing of the shape that token `i`, its [`Kind::FunctionSpace`], belongs to. `None` for a function name.
pub(super) fn shape_spacing(tokens: &[Token], i: usize) -> Option<ShapeSpacing> {
	let shape = tokens[..i].iter().rev().find(|t| t.node == tokens[i].node)?;
	let Kind::Shape { after_operand } = shape.kind else { return None };
	let is = |print: &str| sign_for(nem::SHAPES, print).is_some_and(|sign| shape.cells == cells(sign.braille));
	// A letter or a numeral in a circle stands for nothing left out.
	let circled = nem::SHAPES.iter().any(|sign| sym::is_circled(sign.print) && shape.cells == cells(sign.braille));
	let after_operand = after_operand && !circled;
	let mut after = tokens[i + 1..].iter();
	let unspaced = Some(ShapeSpacing::Unspaced { after_operand: after_operand && !is(sym::ANGLE) });
	let next = after.find(|t| {
		!matches!(
			t.kind,
			Kind::Enter(_)
				| Kind::Restate
				| Kind::BeforeWord { .. }
				| Kind::AfterWord { .. }
				| Kind::Modifies { comparison: false }
		)
	});
	let Some(next) = next else { return unspaced };
	if next.level != tokens[i].level && !matches!(tokens[i + 1].kind, Kind::Enter(_)) {
		return unspaced;
	}
	let identifies = match next.kind {
		Kind::Letter { .. } | Kind::Number | Kind::Function | Kind::Word { .. } => true,
		Kind::Symbol => is(sym::ANGLE) || next.cells == cells(nem::OMISSION.braille),
		Kind::Shape { .. } => is(sym::ANGLE),
		_ => false,
	};
	if !identifies {
		return unspaced;
	}
	// The vertices of a triangle are capital letters.
	let vertices = is(sym::TRIANGLE)
		&& matches!(next.kind, Kind::Letter { english: true, .. })
		&& next.cells.first() == Some(&nem::DOT6);
	Some(if !after_operand || is(sym::ANGLE) || vertices || matches!(next.kind, Kind::Word { .. }) {
		ShapeSpacing::Identified
	} else {
		ShapeSpacing::Between
	})
}

/// True if a numeral straight after `shape` is kept from it with dot 5 (Rule 24.1.j): if it is a regular polygon, which is written with how many sides it has.
pub(super) fn is_polygon(shape: &Token) -> bool {
	matches!(shape.kind, Kind::Shape { .. }) && shape.cells.last().is_some_and(|&c| nem::cell_digit(c).is_some())
}

/// True if the space after a function name or a shape, at token `i`, is written.
pub(super) fn function_space_wanted(tokens: &[Token], i: usize) -> bool {
	match shape_spacing(tokens, i) {
		Some(ShapeSpacing::Identified) => return true,
		// In a script dot 5 would return to the baseline.
		Some(ShapeSpacing::Between) => {
			let number = next_sign(tokens, i).is_some_and(|next| next.kind == Kind::Number);
			return number && tokens[i].level != BASELINE;
		}
		Some(ShapeSpacing::Unspaced { .. }) => return false,
		None => {}
	}
	// What the name carries comes before its space, so this begins a left script of what comes next.
	if tokens.get(i + 1).is_some_and(|next| matches!(next.kind, Kind::Enter(_))) {
		return true;
	}
	next_sign(tokens, i).is_some_and(|next| {
		next.level == tokens[i].level
			&& !next.kind.compares()
			&& !matches!(
				next.kind,
				Kind::Comma { .. }
					| Kind::Punctuation
					| Kind::CloseQuote
					| Kind::Dash
					| Kind::CloseGroup
					| Kind::CloseIndicator
			)
	})
}

/// True if the sign before token `i` is a word at the same level with nothing attached to it, so that punctuation is literary (Rule 8.3.2).
pub(super) fn follows_word(tokens: &[Token], i: usize) -> bool {
	let before = tokens[..i].iter().rev().find(|n| !matches!(n.kind, Kind::AfterWord { .. }));
	before.is_some_and(|n| matches!(n.kind, Kind::Word { .. }) && n.level == tokens[i].level)
}

/// Rule 8.2.16: a mark after a comma or a dash has the punctuation indicator if it would have one with those taken out. This is true if it would not, because only a word, or nothing, comes before them.
pub(super) fn plain_before_dash(tokens: &[Token], i: usize) -> bool {
	// No print has more of them in a row than this.
	let passed =
		tokens[..i].iter().rev().take(16).take_while(|t| matches!(t.kind, Kind::Dash | Kind::Comma { .. })).count();
	let at = i - passed;
	passed > 0 && (follows_word(tokens, at) || tokens[..at].iter().all(|t| t.cells.is_empty()))
}

/// True if print has a space between `before` and an opening quotation mark after it: if something that a quotation is not joined to comes before it.
pub(super) fn space_before_quote(before: &Token) -> bool {
	match before.kind {
		Kind::OpenGroup
		| Kind::Indicator
		| Kind::OpenQuote
		| Kind::Dash
		| Kind::Sign
		| Kind::Operation
		| Kind::Quantifier
		| Kind::Not
		| Kind::Comma { .. }
		| Kind::Modifies { .. } => false,
		Kind::CloseIndicator => before.part == Part::Close,
		_ => true,
	}
}

fn is_sign(token: &Token, print: &str) -> bool {
	sign_for(OPERATION_SIGNS, print).is_some_and(|sign| token.cells == cells(sign.braille))
}

/// Whether a word has a space between it and `before`. Rule 10.6.1 puts one on either side of an abbreviation. Rule 10.6.2 excepts what applies to it, a slash, and a fraction line, and Rule 20.1.2 a word next to a sign of operation. A multiplication dot has no space after it: Rule 10.6.2 says so where the abbreviation "has no related value", and one after a dot never has.
pub(super) fn space_before_word(before: &Token, abbreviation: bool) -> bool {
	match before.kind {
		// A ring that is a superscript is a degree sign, not an operation (Example 10-47).
		Kind::Operation if before.level != BASELINE && is_sign(before, sym::RING) => true,
		Kind::Sign => abbreviation,
		Kind::Operation => {
			abbreviation
				&& !is_sign(before, sym::SLASH)
				&& !is_sign(before, sym::DOT)
				&& before.cells != cells(nem::BAR.braille)
		}
		Kind::OpenGroup
		| Kind::Indicator
		| Kind::Comma { .. }
		| Kind::Punctuation
		| Kind::OpenQuote
		| Kind::Dash
		| Kind::Quantifier
		| Kind::Not
		| Kind::Modifies { .. }
		| Kind::EndComparison
		| Kind::Comparison => false,
		Kind::CloseIndicator => before.part == Part::Close,
		_ => true,
	}
}

/// Whether the word and scripts that end before token `i` have a space after them. A multiplication dot takes one before it only if a value comes after it.
pub(super) fn space_after_word(tokens: &[Token], i: usize, abbreviation: bool) -> bool {
	let Some(k) = (i + 1..tokens.len()).find(|&k| !tokens[k].kind.is_place()) else { return false };
	let next = &tokens[k];
	if next.level != tokens[i].level {
		return false;
	}
	match next.kind {
		Kind::Sign => abbreviation,
		Kind::Operation => {
			let units = is_sign(next, sym::DOT)
				&& next_sign(tokens, k).is_some_and(|after| matches!(after.kind, Kind::Word { .. } | Kind::OpenGroup));
			abbreviation && !is_sign(next, sym::SLASH) && !units && next.cells != cells(nem::BAR.braille)
		}
		Kind::Comma { .. }
		| Kind::Punctuation
		| Kind::CloseQuote
		| Kind::Dash
		| Kind::CloseGroup
		| Kind::CloseIndicator
		| Kind::EndComparison
		| Kind::Modifies { comparison: true }
		| Kind::Comparison
		| Kind::Ellipsis { .. }
		| Kind::Prime
		| Kind::Factorial => false,
		// One that a hyphen begins is joined to this one.
		Kind::Word { .. } => next.cells.first() != Some(&Cell::ascii(b'-')),
		_ => true,
	}
}

/// The next sign after token `i`, passing over the tokens that are not signs themselves.
pub(super) fn next_sign(tokens: &[Token], i: usize) -> Option<&Token> {
	tokens[i + 1..].iter().find(|n| !n.kind.is_place())
}

/// For the tokens before a space that a kappa does not expect, before an ellipsis or after the scripts of a function name: the last of them, if it is a kappa that will be read as an equals sign. After a function name or an ellipsis either could come, and in a run of the two, the reader takes the last to be the sign. With `in_function_script` the kappa ends a script of a function name, where either could come after any space.
pub(super) fn kappa_like_equals(before: &[Token], in_function_script: bool) -> Option<NodeId> {
	let same_cells = cells(sign_for(COMPARISON_SIGNS, sym::EQUALS)?.braille);
	let mut signs = before.iter().rev().filter(|t| !matches!(t.kind, Kind::Enter(_) | Kind::Restate));
	let last = signs.next().filter(|t| matches!(t.kind, Kind::Letter { .. }) && t.cells == same_cells)?;
	let mut signs = signs.peekable();
	if in_function_script && signs.peek().is_some_and(|t| t.kind == Kind::Comparison) {
		return Some(last.node);
	}
	let first = signs.find(|t| t.cells != same_cells)?;
	// After a bar that may be a left one it is as at the beginning.
	let after_bar = in_function_script && first.kind == Kind::Operation && first.cells == cells(nem::BAR.braille);
	(after_bar || matches!(first.kind, Kind::FunctionSpace | Kind::Ellipsis { .. })).then_some(last.node)
}

/// The tokens that write something, and the places for the space after a function name.
fn signs_and_spaces(tokens: &[Token]) -> Vec<&Token> {
	tokens.iter().filter(|t| !t.cells.is_empty() || t.kind == Kind::FunctionSpace).collect()
}

/// The numerals `.1` that come between a single bar, which could be a left one, and the space after the scripts of a function name. With a space after them the same cells are a greater-than sign.
pub(super) fn numerals_like_greater(tokens: &[Token]) -> Vec<NodeId> {
	let greater = cells(sign_for(COMPARISON_SIGNS, sym::GREATER).map_or("", |sign| sign.braille));
	let bar = cells(nem::BAR.braille);
	let written = signs_and_spaces(tokens);
	let misread = |four: &&[&Token]| {
		four[0].cells == bar
			&& four[1].kind == Kind::Number
			&& four[1].cells == greater
			&& four[2].kind == Kind::FunctionSpace
	};
	written.windows(4).filter(misread).map(|four| four[1].node).collect()
}

/// The tildes that mean "not", stand before a kappa, and have nothing but a space, if anything, on either side of the two.
pub(super) fn tildes_like_compounds(tokens: &[Token]) -> Vec<NodeId> {
	let equals = cells(sign_for(COMPARISON_SIGNS, sym::EQUALS).map_or("", |sign| sign.braille));
	let written = signs_and_spaces(tokens);
	let begins = |before: Option<&&Token>| {
		before.is_none_or(|t| {
			// A single bar may be a left one. Another tilde has a dot 5 after it.
			matches!(
				t.kind,
				Kind::Comparison
					| Kind::Not
					| Kind::Comma { .. }
					| Kind::Punctuation
					| Kind::OpenGroup
					| Kind::OpenQuote
					| Kind::Dash
			) || t.cells == cells(nem::BAR.braille)
		})
	};
	let ends = |after: Option<&&Token>| {
		after.is_none_or(|t| {
			matches!(
				t.kind,
				Kind::Comparison | Kind::CloseGroup | Kind::CloseQuote | Kind::Ellipsis { .. } | Kind::FunctionSpace
			)
		})
	};
	written
		.windows(2)
		.enumerate()
		.filter(|(i, pair)| {
			pair[0].kind == Kind::Not
				&& pair[1].cells == equals
				&& begins(i.checked_sub(1).and_then(|i| written.get(i)))
				&& ends(written.get(i + 2))
		})
		.map(|(_, pair)| pair[0].node)
		.collect()
}

/// True if a letter next to this token has a mark of punctuation or the space of a word there.
fn stands_apart(token: &Token) -> bool {
	matches!(
		token.kind,
		Kind::Comma { .. }
			| Kind::Punctuation
			| Kind::OpenQuote
			| Kind::CloseQuote
			| Kind::Dash
			| Kind::BeforeWord { .. }
			| Kind::AfterWord { function: false, .. }
	) && token.level == BASELINE
}

/// Rule 6.3.1: a "single letter" takes the English-letter indicator: an English letter in regular type with a space or a mark of punctuation on each side. The spaces this crate writes are those around comparison signs and words, after function names, and after commas. Rule 6.4.7 excludes a letter next to a comparison sign and Rule 6.4.2 one that follows a function name, which leaves a letter that stands alone between marks of punctuation or words, or between one and the beginning or the end of the expression. A whole word that is a function name counts as one (Example 6-16).
///
/// Rule 6.4.5 excludes a letter that is an item of an enclosed list. Rule 6.4.8 excludes a letter touching grouping signs on both sides, and Rule 6.4.9 says a grouping sign on one side only is treated as absent. Example 6-30, `(;a, #2x, y .k z)`, shows all of these at once.
///
/// Nothing inside a superscript or subscript qualifies: the contracted comma used there has no space after it (Examples 14-58 to 14-61).
pub(super) fn is_single_letter(tokens: &[Token], i: usize) -> bool {
	let token = &tokens[i];
	if !matches!(token.kind, Kind::Letter { english: true, list_item: false }) || token.level != BASELINE {
		return false;
	}
	let opened = i > 0 && tokens[i - 1].kind == Kind::OpenGroup;
	let closed = tokens.get(i + 1).is_some_and(|t| t.kind == Kind::CloseGroup);
	if opened && closed {
		return false;
	}
	let before = tokens[..i].iter().rev().find(|t| t.kind != Kind::OpenGroup);
	let after = tokens[i + 1..].iter().find(|t| t.kind != Kind::CloseGroup);
	before.is_none_or(stands_apart) && after.is_none_or(stands_apart)
}

/// The lower-case English letter a token is, if it is one and nothing else.
fn plain_letter(token: &Token) -> Option<char> {
	match (token.kind, token.cells.as_slice()) {
		(Kind::Letter { english: true, .. }, [cell]) => Some(cell.to_ascii().to_ascii_lowercase()),
		_ => None,
	}
}

/// The longest function name that `letters` ends with and that is longer than `at_least`, as the number of letters it takes up.
fn function_name_at_end(letters: &str, at_least: usize) -> Option<&'static str> {
	sym::FUNCTION_NAMES
		.iter()
		.copied()
		.filter(|name| name.len() > at_least && letters.ends_with(name))
		.max_by_key(|name| name.len())
}

/// Letters written side by side are the same cells as a function name they spell (Rule 18.1 writes a function name as its letters), and print tells the two apart only by its typeface. Where such letters stand as a function name would, with a space, a script, a comma, a closing sign, or nothing after them, a reader takes them for the function name. The same happens to the letters a, r, c directly before `sin`, `cos`, or `tan`.
///
/// Returns the first of the letters and the name they are taken for.
pub(super) fn function_lookalikes(tokens: &[Token]) -> Vec<(NodeId, &'static str)> {
	let mut found = Vec::new();
	// The letters of the run being followed, and the token it began at.
	let mut run = String::new();
	let mut began = 0;
	for i in 0..=tokens.len() {
		let token = tokens.get(i);
		let level = tokens.get(began).map(|t| t.level);
		if let Some(letter) = token.and_then(plain_letter)
			&& (run.is_empty() || token.map(|t| t.level) == level)
		{
			if run.is_empty() {
				began = i;
			}
			run.push(letter);
			continue;
		}
		if !run.is_empty() {
			let name = match token {
				Some(t) if t.kind == Kind::Function && Some(t.level) == level => {
					let own: String = t.cells.iter().map(|c| c.to_ascii().to_ascii_lowercase()).collect();
					run.push_str(&own);
					function_name_at_end(&run, own.len()).map(|name| (name, name.len() - own.len()))
				}
				Some(t) if Some(t.level) == level => matches!(
					t.kind,
					Kind::Enter(_)
						| Kind::Restate
						| Kind::NumericSubscript
						| Kind::Prime
						| Kind::Comparison
						| Kind::Comma { .. }
						| Kind::Punctuation
						| Kind::CloseQuote
						| Kind::Dash
						| Kind::CloseGroup
						| Kind::CloseIndicator
				)
				.then(|| function_name_at_end(&run, 0).map(|name| (name, name.len())))
				.flatten(),
				// The end, or a sign at another level, which a level indicator comes before.
				_ => function_name_at_end(&run, 0).map(|name| (name, name.len())),
			};
			if let Some((name, letters)) = name {
				found.push((tokens[i - letters].node, name));
			}
			run.clear();
		}
		if let Some(letter) = token.and_then(plain_letter) {
			began = i;
			run.push(letter);
		}
	}
	found
}

/// True if enough letters stand side by side to be taken for a word.
pub(super) fn letters_like_word(tokens: &[Token]) -> bool {
	let mut run = 0;
	tokens.iter().filter(|t| !matches!(t.kind, Kind::FunctionSpace)).any(|t| {
		let letters = match t.kind {
			Kind::Letter { english: true, .. } => 1,
			Kind::Function => t.cells.len(),
			_ => 0,
		};
		run = if letters == 0 { 0 } else { run + letters };
		run >= 4
	})
}
