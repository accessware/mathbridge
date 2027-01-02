//! The second step: the tokens written out, with the capitals and grade 1 indicators that GTM 1.7.3 chooses by counting, and what depends on neighbours.

use std::ops::Range;

use super::{
	Cell, Kind, Misreading, NodeId, Options, Part, Place, Token, Writer, cells, contractions, misreading, ueb, words,
};

/// What is needed to keep a token from being read as a contraction or a digit.
#[derive(Clone, Copy, Default)]
struct Need {
	/// How many symbols here need grade 1 mode (GTM 1.7.3). Two where only a word indicator will do.
	grade1: usize,
	/// A letter from a to j after a digit (RUEB 6.5.2). It takes its own indicator whatever mode is in effect, and is not counted.
	after_digit: bool,
}

/// What ends a grade 1 passage.
pub(super) const PASSAGE_END: ([Cell; 2], &str) = ([ueb::GRADE1, ueb::TERMINATOR], "grade 1 terminator");

/// Tokens with what has been found out about them.
pub(super) struct Counted {
	tokens: Vec<Token>,
	needs: Vec<Need>,
	capitals: Vec<usize>,
	sequences: Vec<Sequence>,
}

/// A symbols-sequence: what stands between two spaces. The spaces in a table end one too, and what comes after a table begins another.
struct Sequence {
	/// How many symbols in it need grade 1 mode.
	grade1: usize,
	/// It has contracted words, and a symbol indicator is enough for each sign in it that needs one.
	contracted: bool,
}

/// Finds out which of `tokens`, which are all that is on a line, or an entry of a table, need grade 1 mode.
pub(super) fn count(mut tokens: Vec<Token>, options: &Options) -> Counted {
	tidy(&mut tokens);
	spell_out(&mut tokens, options.ueb.grade1);
	lengthen_quotes(&mut tokens);
	terminate_shapes(&mut tokens);
	let needs = needs(&tokens);
	let capitals = capitals(&tokens);
	let mut sequences = Vec::new();
	let mut start = 0;
	let ends = |token: &Token| matches!(token.kind, Kind::Space | Kind::Table(_));
	for end in (0..=tokens.len()).filter(|&i| tokens.get(i).is_none_or(ends)) {
		let words = tokens[start..end].iter().any(|t| matches!(t.kind, Kind::Contracted(_)));
		let needs = &needs[start..end];
		sequences.push(Sequence {
			grade1: needs.iter().map(|n| n.grade1).sum(),
			// GTM 1.7.5 (a) keeps the contracted words of a symbols-sequence and puts a symbol indicator before each sign that needs one, where a word indicator would have them spelled out.
			contracted: words && needs.iter().all(|n| n.grade1 <= 1),
		});
		start = (end + 1).min(tokens.len());
	}
	Counted { tokens, needs, capitals, sequences }
}

/// GTM 1.7.3 (b): whether all that is in `parts` is to be in a grade 1 passage.
pub(super) fn takes_passage<'a>(parts: impl Iterator<Item = &'a Counted>, options: &Options) -> bool {
	let wanting = parts.flat_map(|part| &part.sequences).filter(|sequence| sequence.grade1 > 0);
	!options.ueb.grade1 && wanting.take(3).count() == 3
}

/// Writes what is in `part`, which is in a grade 1 passage if `passage` is true. The indicators that begin and end the passage are written if `begins` and `ends` are true. What is written for no one thing in it belongs to `root`. Returns where in the text each table goes, by its number.
pub(super) fn emit(
	part: &Counted,
	passage: bool,
	[begins, ends]: [bool; 2],
	root: NodeId,
	options: &Options,
	writer: &mut Writer,
) -> Vec<(usize, usize)> {
	let Counted { tokens, needs, capitals, sequences } = part;
	let encoding = options.ueb.output;
	let write = |writer: &mut Writer, cells: &[Cell], node: NodeId, part: Part, label: &'static str| {
		let text: String = cells.iter().map(|&cell| encoding.encode(cell)).collect();
		writer.push(&text, node, part, label);
	};
	let mut places = Vec::new();
	// RUEB 7.6.9: the opening quotation mark goes before a grade 1 indicator, and would be read as a question mark after it.
	let mut begins_passage = passage && begins;
	let mut sequence = 0;
	let mut begins = true;
	// Grade 1 mode is in effect for the rest of the symbols-sequence.
	let mut word = false;
	// Its indicator has still to be written.
	let mut begins_word = false;
	// The closing sign of a table comes first, and its rows have theirs under each other, with no indicator before one.
	let mut after_table = false;
	// After the last token that writes anything, an empty item needs no braille.
	let last_written = tokens.iter().rposition(|t| !t.cells.is_empty());
	for (i, token) in tokens.iter().enumerate() {
		if begins {
			let Sequence { grade1, contracted } = sequences[sequence];
			word = !passage && !options.ueb.grade1 && grade1 > 1 && !contracted;
			begins_word = word;
			begins = false;
		}
		if token.kind != Kind::OpenQuote || needs[i].grade1 > 0 {
			if std::mem::take(&mut begins_passage) {
				write(writer, &[ueb::GRADE1; 3], root, Part::Extra, "grade 1 passage indicator");
			}
			if begins_word && (!after_table || needs[i].grade1 > 0) {
				begins_word = false;
				write(writer, &[ueb::GRADE1; 2], root, Part::Extra, "grade 1 word indicator");
			}
		}
		let grade1 = passage || options.ueb.grade1 || word;
		if let Some(face) = token.face {
			let (braille, label) = ueb::typeform(face);
			write(writer, &cells(braille), token.node, Part::Extra, label);
		}
		if needs[i].after_digit || (needs[i].grade1 > 0 && !grade1) {
			write(writer, &[ueb::GRADE1], token.node, Part::Extra, "grade 1 symbol indicator");
		}
		if let (Kind::Contracted(letters), Part::Char(at), true) = (token.kind, token.part, grade1) {
			for (k, letter) in letters.bytes().enumerate() {
				write(writer, &[Cell::ascii(letter)], token.node, Part::Char(at + k as u32), token.label);
			}
			continue;
		}
		let mut cells = token.cells.clone();
		match token.kind {
			Kind::Table(index) => {
				places.push((index, writer.text.len()));
				(begins, after_table) = (true, true);
				sequence += 1;
			}
			Kind::Space => {
				after_table = false;
				begins = true;
				sequence += 1;
			}
			Kind::Letter { greek, .. } => {
				if greek {
					cells.insert(0, ueb::DOTS46);
				}
				cells.splice(0..0, std::iter::repeat_n(ueb::CAPITAL, capitals[i]));
			}
			Kind::EmptyItem if last_written.is_some_and(|last| last > i) => {
				cells = vec![ueb::GROUPING_OPEN, ueb::GROUPING_CLOSE];
			}
			_ => {}
		}
		write(writer, &cells, token.node, token.part, token.label);
	}
	if passage && ends {
		write(writer, &PASSAGE_END.0, root, Part::Extra, PASSAGE_END.1);
	}
	places
}

/// Spells out the contracted words that may not be contracted where they are: all of them in grade 1 mode, and elsewhere those whose contraction is used only where the word stands alone (RUEB 2.6) or a space comes after it, where that is not so. Those that have another form for there are written in it instead.
fn spell_out(tokens: &mut Vec<Token>, grade1: bool) {
	let contracted = |t: &Token| matches!(t.kind, Kind::Contracted(_));
	// What replaces each word that is spelled out, found first and put in after, in one pass: putting each in as it is found would move all that comes after it.
	let mut replaced: Vec<(Range<usize>, Vec<Token>)> = Vec::new();
	let mut i = 0;
	while i < tokens.len() {
		if !contracted(&tokens[i]) {
			i += 1;
			continue;
		}
		let end = i + tokens[i..].iter().take_while(|t| contracted(t)).count();
		let word: String = tokens[i..end]
			.iter()
			.filter_map(|t| if let Kind::Contracted(l) = t.kind { Some(l) } else { None })
			.collect();
		let before = tokens[..i].iter().rev().map(|t| t.kind).find(|&k| k != Kind::ItemEnd);
		let after = tokens[end..].iter().map(|t| t.kind).take_while(|&k| k != Kind::Space);
		let alone_after = after.clone().all(may_follow_alone);
		let alone_before = before.is_none_or(|k| matches!(k, Kind::Space | Kind::OpenBracket | Kind::OpenQuote));
		let fits = match contractions::place(&word) {
			Place::Anywhere => true,
			Place::Alone => alone_before && alone_after,
			Place::BeforeSpace => alone_after,
		};
		if !grade1 && fits {
			i = end;
			continue;
		}
		let (node, label, Part::Char(start)) = (tokens[i].node, tokens[i].label, tokens[i].part) else {
			unreachable!()
		};
		if !grade1 && let Some(form) = contractions::inside(&word) {
			let mut at = start;
			let pieces: Vec<Token> = contractions::pieces(form)
				.map(|piece| {
					let token = Token {
						kind: Kind::Contracted(piece.letters),
						cells: cells(piece.braille),
						node,
						part: Part::Char(at),
						label,
						face: None,
					};
					at += piece.letters.len() as u32;
					token
				})
				.collect();
			replaced.push((i..end, pieces));
			i = end;
			continue;
		}
		let letters: Vec<Token> = tokens[i..end]
			.iter()
			.flat_map(|t| {
				let (Kind::Contracted(letters), Part::Char(at)) = (t.kind, t.part) else { unreachable!() };
				letters.bytes().enumerate().map(move |(k, letter)| Token {
					kind: Kind::Letter { greek: false, capital: false },
					cells: vec![Cell::ascii(letter)],
					node: t.node,
					part: Part::Char(at + k as u32),
					label: t.label,
					face: None,
				})
			})
			.collect();
		replaced.push((i..end, letters));
		i = end;
	}
	if replaced.is_empty() {
		return;
	}
	let mut replaced = replaced.into_iter().peekable();
	let mut gone = 0..0;
	for (k, token) in std::mem::take(tokens).into_iter().enumerate() {
		if let Some((range, new)) = replaced.next_if(|(range, _)| range.start == k) {
			tokens.extend(new);
			gone = range;
		}
		if !gone.contains(&k) {
			tokens.push(token);
		}
	}
}

/// Takes out the spaces that separate nothing.
fn tidy(tokens: &mut Vec<Token>) {
	let mut kept: Vec<Token> = Vec::with_capacity(tokens.len());
	for token in tokens.drain(..) {
		let last = kept.iter().rev().map(|t| t.kind).find(|&k| k != Kind::ItemEnd);
		if token.kind == Kind::Space && last.is_none_or(|k| k == Kind::Space || k.opens()) {
			continue;
		}
		let spaced = kept.last().is_some_and(|t| t.kind == Kind::Space);
		// The space after a mark of punctuation comes after the last of several.
		let mark = |t: &Token| matches!(t.kind, Kind::Punctuation | Kind::Comma);
		// A time of day (GTM 2.4).
		let time = token.kind == Kind::NumericIndicator
			&& kept.len() > 2
			&& kept[kept.len() - 2].cells == [ueb::COLON]
			&& kept[kept.len() - 3].kind == Kind::Digit;
		let sequence = matches!(token.kind, Kind::Punctuation | Kind::Comma)
			&& kept.iter().rev().nth(1).is_some_and(mark)
			&& (token.kind == Kind::Punctuation
				|| kept.iter().rev().nth(1).is_some_and(|t| t.kind == Kind::Punctuation));
		// Print does not usually space a dash from a mark (RUEB 7.5.4).
		let dash = token.kind == Kind::Dash && kept.iter().rev().nth(1).is_some_and(mark);
		if spaced && (token.kind.closes() || sequence || time || dash) {
			kept.pop();
		}
		kept.push(token);
	}
	if kept.last().is_some_and(|t| t.kind == Kind::Space) {
		kept.pop();
	}
	*tokens = kept;
}

/// Ends each shape that has something other than a space after it (GTM 14.1.2), and each numeral in a typeface that has a word indicator (GTM 2.7).
fn terminate_shapes(tokens: &mut [Token]) {
	let mut followed = false;
	let mut last = true;
	for token in tokens.iter_mut().rev() {
		match token.kind {
			Kind::ItemEnd => continue,
			// It is written if anything comes after it at all.
			Kind::EmptyItem => {
				followed = !last;
				continue;
			}
			Kind::Shape if followed => token.cells.push(ueb::SHAPE_TERMINATOR),
			Kind::TypeformEnd if !followed => token.cells.clear(),
			_ => {}
		}
		followed = token.kind != Kind::Space;
		last = false;
	}
}

/// Writes quotation marks with two cells where one would be read as a question mark (RUEB 7.6.7) or as a word (7.6.8), and those that go with them.
fn lengthen_quotes(tokens: &mut [Token]) {
	let quote = |token: &Token| {
		matches!(token.kind, Kind::OpenQuote | Kind::CloseQuote)
			&& (token.cells == [ueb::QUOTE] || token.cells == cells("0"))
	};
	// For each token, whether nothing but closing signs comes between it and the next space.
	let mut ends = vec![true; tokens.len() + 1];
	for (i, token) in tokens.iter().enumerate().rev() {
		ends[i] = match token.kind {
			Kind::Space | Kind::Hyphen | Kind::Dash => true,
			kind => ends[i + 1] && may_follow_alone(kind),
		};
	}
	let mut open = Vec::new();
	let mut begins = true;
	for i in 0..tokens.len() {
		let kind = tokens[i].kind;
		if quote(&tokens[i]) {
			let alone = begins && ends[i + 1];
			if kind == Kind::OpenQuote {
				open.push(i);
				if alone || !begins {
					lengthen(&mut tokens[i]);
				}
			} else {
				let partner: Option<usize> = open.pop();
				if alone && let Some(at) = partner {
					lengthen(&mut tokens[at]);
				}
				if alone || partner.is_some_and(|at| tokens[at].cells.len() > 1) {
					lengthen(&mut tokens[i]);
				}
			}
		}
		begins = match kind {
			Kind::Space | Kind::Hyphen | Kind::Dash => true,
			Kind::OpenBracket | Kind::OpenQuote => begins,
			_ => false,
		};
	}
}

fn lengthen(token: &mut Token) {
	if token.cells.len() == 1 {
		token.cells.insert(0, ueb::TWO_CELL);
		token.label = if token.kind == Kind::OpenQuote {
			"two-cell opening quotation mark"
		} else {
			"two-cell closing quotation mark"
		};
	}
}

/// What can come between something that stands alone and the space after it (RUEB 2.6.3).
fn may_follow_alone(kind: Kind) -> bool {
	matches!(
		kind,
		Kind::Comma
			| Kind::Punctuation
			| Kind::CloseBracket
			| Kind::CloseQuote
			| Kind::Factorial
			| Kind::Ellipsis
			| Kind::ItemEnd
	)
}

/// How many capitals indicators go before each token.
fn capitals(tokens: &[Token]) -> Vec<usize> {
	let capital = |i: usize| matches!(tokens.get(i).map(|t| t.kind), Some(Kind::Letter { capital: true, .. }));
	let mut counts = vec![0; tokens.len()];
	let mut i = 0;
	while i < tokens.len() {
		let start = i;
		// Each letter in a typeface has its own indicators.
		while capital(i) && (i == start || (tokens[i].face.is_none() && tokens[start].face.is_none())) {
			counts[i] = 1;
			i += 1;
		}
		// RUEB 8.4: one capitalised word indicator for several capitals, unless lower-case letters come next, which it would also cover. With a script on the last of them, GTM 16.2 writes each with its own (`,c,h5#d`).
		let next = tokens.get(i).map(|t| t.kind);
		if i > start + 1
			&& !matches!(
				next,
				Some(Kind::Letter { .. } | Kind::Function(_) | Kind::Level | Kind::Place | Kind::Mark | Kind::Prime)
			) {
			counts[start..i].fill(0);
			counts[start] = 2;
		}
		i = i.max(start + 1);
	}
	counts
}

/// Finds what needs a grade 1 indicator when the text around it is contracted.
fn needs(tokens: &[Token]) -> Vec<Need> {
	let mut needs = vec![Need::default(); tokens.len()];
	// The last token that writes something, before the current one and in its symbols-sequence.
	let mut previous: Option<usize> = None;
	// The numeric indicator sets grade 1 mode for the rest of the symbols-sequence (RUEB 6.5.1).
	let mut numeric = false;
	// Nothing but opening brackets yet (RUEB 2.6.2).
	let mut only_brackets = true;
	// A letter here is part of a run already looked at.
	let mut in_run = 0;
	for (i, token) in tokens.iter().enumerate() {
		// The rows of a table come between, with spaces in them.
		numeric &= !matches!(token.kind, Kind::Table(_));
		let before = previous.map(|j| tokens[j].kind);
		let first_cell = match token.kind {
			Kind::Letter { greek: false, capital: false } | Kind::Function(_) => token.cells.first(),
			_ => None,
		};
		if first_cell.is_some_and(|&cell| ueb::cell_digit(cell).is_some()) {
			let after_comma = before == Some(Kind::Comma)
				&& previous
					.and_then(|j| tokens[..j].iter().rev().find(|t| !t.cells.is_empty()))
					.is_some_and(|t| t.kind == Kind::Digit);
			needs[i].after_digit = before == Some(Kind::Digit) || after_comma;
		}
		// RUEB 6.5.2 names the full stop too.
		let after_point =
			before == Some(Kind::Punctuation) && numeric && previous.is_some_and(|j| tokens[j].cells == [ueb::POINT]);
		if after_point && first_cell.is_some_and(|&cell| ueb::cell_digit(cell).is_some()) {
			needs[i].after_digit = true;
		}
		let after_letter = matches!(before, Some(k) if k.is_latin_letter() || matches!(k, Kind::Function(_)));
		// Between two letters these are the groupsigns `ff` and `ea`.
		let between_letters = || {
			after_letter
				&& matches!(
					tokens[i + 1..].iter().map(|t| t.kind).find(|&k| k != Kind::ItemEnd),
					Some(Kind::Letter { greek: false, capital: false } | Kind::Function(_))
				)
		};
		let grade1 = match token.kind {
			_ if numeric => 0,
			Kind::Open | Kind::Close | Kind::Level => 1,
			// GTM 11.3. The closed integral sign begins with a prefix, and is no contraction.
			Kind::Integral => token.cells.iter().take_while(|&&c| c == ueb::INTEGRAL).count(),
			Kind::Mark => usize::from(ueb::is_contraction(&token.cells)),
			// GTM 13.1.
			Kind::Comparison if token.cells.first() == Some(&ueb::ARROW) => 1,
			// GTM 11.3.
			Kind::Comparison if token.cells == cells(ueb::THEREFORE) => 1,
			// GTM 11.3. A double prime is one symbol (RUEB 3.15), and a triple prime is written as a double and a single one.
			Kind::Prime if before != Some(Kind::Prime) => {
				let run = tokens[i..].iter().take_while(|t| t.kind == Kind::Prime);
				run.map(|t| t.cells.len()).sum::<usize>().div_ceil(2)
			}
			Kind::Letter { greek: true, capital: false } => {
				usize::from(after_letter && token.cells.first().is_some_and(|&c| ueb::is_final_groupsign(c)))
			}
			Kind::Factorial | Kind::Comma => usize::from(between_letters()),
			// GTM 14.1. The indicator of a filled shape is no contraction.
			Kind::Shape => usize::from(token.cells.first() == Some(&ueb::SHAPE)),
			// RUEB 7.5.2 to 7.5.4: a question mark for something left out.
			Kind::Symbol if token.cells == cells("8") => usize::from(only_brackets),
			// RUEB 7.1.3 and 7.5.
			Kind::Punctuation => {
				let cell = token.cells.first().map(|c| c.to_ascii());
				let next = tokens[i + 1..].iter().map(|t| t.kind).find(|&k| k != Kind::ItemEnd);
				let alone = next.is_none_or(|k| k == Kind::Space);
				usize::from(if only_brackets {
					!alone || matches!(cell, Some('2' | '8'))
				} else {
					matches!(cell, Some('2' | '3')) && between_letters()
				})
			}
			Kind::Letter { greek: false, .. } if i >= in_run => {
				let run: Vec<&Token> = tokens[i..]
					.iter()
					.enumerate()
					.take_while(|&(k, t)| {
						t.kind.is_latin_letter() && (k == 0 || (t.face.is_none() && token.face.is_none()))
					})
					.map(|(_, t)| t)
					.collect();
				in_run = i + run.len();
				// RUEB 2.6.3.
				let alone = only_brackets
					&& tokens[in_run..]
						.iter()
						.map(|t| t.kind)
						.take_while(|&k| !matches!(k, Kind::Space | Kind::Hyphen | Kind::Dash))
						.all(may_follow_alone);
				let letters =
					|| run.iter().flat_map(|t| &t.cells).map(|c| c.to_ascii().to_ascii_lowercase()).collect::<String>();
				// In mathematics letters side by side are never contracted (GTM 1.6), but a word that is spelled out could have been. Letters that are pronounced one by one could not (RUEB 10.12.1).
				let initials =
					run.len() > 1 && run.iter().all(|t| matches!(t.kind, Kind::Letter { capital: true, .. }));
				if matches!(token.part, Part::Char(_)) && run.len() > 1 && !initials {
					let mark = tokens.get(in_run).is_some_and(|t| matches!(t.kind, Kind::Comma | Kind::Punctuation));
					if words::could_be_contracted(&letters(), mark) {
						needs[i].grade1 = 2;
					}
				}
				match alone.then(|| misreading(&letters())) {
					_ if needs[i].grade1 > 0 => 2,
					Some(Misreading::AtStart) => 1,
					Some(Misreading::Inside) => 2,
					_ => 0,
				}
			}
			// RUEB 7.6.10.
			Kind::OpenQuote | Kind::CloseQuote if only_brackets && token.cells.first() == Some(&ueb::CAPITAL) => {
				let after = tokens[i + 1..].iter().map(|t| t.kind);
				let alone =
					after.take_while(|&k| !matches!(k, Kind::Space | Kind::Hyphen | Kind::Dash)).all(may_follow_alone);
				usize::from(alone)
			}
			_ => 0,
		};
		needs[i].grade1 = grade1;
		match token.kind {
			Kind::Space => {
				previous = None;
				numeric = false;
				only_brackets = true;
				continue;
			}
			Kind::NumericIndicator => numeric = true,
			// RUEB 2.6.1 and 5.6.2.
			Kind::Hyphen | Kind::Dash => {
				previous = None;
				numeric = false;
				only_brackets = true;
				continue;
			}
			_ => {}
		}
		only_brackets &= matches!(token.kind, Kind::OpenBracket | Kind::OpenQuote);
		// The typeform terminator leaves numeric mode in effect, so a letter after it needs what it would after the digits.
		if !token.cells.is_empty() && token.kind != Kind::TypeformEnd {
			previous = Some(i);
		}
	}
	needs
}
