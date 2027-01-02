//! The second step: the tokens written out as cells, with what depends on their neighbours.

use super::{
	BASELINE, BrailleEncoding, COMPARISON_SIGNS, Cell, Diagnostic, DiagnosticCode, Kind, LevelId, Levels, NodeId,
	OPERATION_SIGNS, PUNCTUATION, Part, Slot, Token, Writer, letters,
	linearize::cells,
	nem, sign_for,
	spacing::{
		ShapeSpacing, follows_word, function_space_wanted, is_polygon, is_single_letter, kappa_like_equals, next_sign,
		plain_before_dash, shape_spacing, space_after_word, space_before_quote, space_before_word,
	},
	sym,
};

/// What the last thing written was, as far as the numeric indicator cares (Rule 3.3.1).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Last {
	/// Nothing has been written.
	Start,
	Space,
	/// The space after a comma between the items of an enclosed list. A numeral that begins the next item takes no numeric indicator (Rule 3.5.2).
	ListSpace,
	/// A minus sign that began the expression or followed a space or a mark of punctuation.
	LeadingMinus,
	/// A mark of punctuation.
	Punctuation,
	Other,
}

struct Emitter<'a> {
	w: Writer,
	encoding: BrailleEncoding,
	levels: &'a Levels,
	/// The level in effect in the braille written so far.
	level: LevelId,
	last: Last,
	/// The kind of the last sign written, if nothing was written after it.
	adjacent: Option<Kind>,
	/// The last thing written was a numeral ending in a decimal point.
	after_point: bool,
	/// A script has begun whose indicator is not written yet.
	pending: Option<(LevelId, NodeId, Slot)>,
	/// What is pending is a script in a script whose indicator was just written, and goes on from it.
	continues: bool,
}

fn level_label(level: LevelId) -> &'static str {
	if level == BASELINE { "baseline indicator" } else { "level indicator" }
}

impl Emitter<'_> {
	fn write(&mut self, cells: &[Cell], node: NodeId, part: Part, label: &'static str) {
		let text: String = cells.iter().map(|&c| self.encoding.encode(c)).collect();
		self.w.push(&text, node, part, label);
	}

	/// Writes the multipurpose indicator to keep two signs apart. Dot 5 only has that meaning on the baseline; anywhere else it would be read as the baseline indicator, so there the problem is reported instead.
	fn separate(&mut self, node: NodeId, what: &str) {
		if self.level == BASELINE {
			self.write(&[nem::DOT5], node, Part::Extra, "multipurpose indicator");
			self.adjacent = None;
			self.last = Last::Other;
		} else {
			self.w.diag(
				DiagnosticCode::NotRepresentable,
				node,
				format!(
					"{what} needs the multipurpose indicator, which cannot be used inside a superscript or subscript; \
					 the braille may be misread here"
				),
			);
		}
	}

	/// Rule 24.1.g: after a decimal point, the multipurpose indicator shows that what follows is not part of the numeral.
	fn guard_point(&mut self, node: NodeId) {
		if std::mem::take(&mut self.after_point) {
			self.separate(node, "a decimal point followed by something that is not a digit");
		}
	}

	fn level_indicator(&mut self, level: LevelId, node: NodeId, part: Part, label: &'static str) {
		let cells = self.levels.indicator(level);
		self.level_cells(&cells, level, node, part, label);
	}

	fn level_cells(&mut self, cells: &[Cell], level: LevelId, node: NodeId, part: Part, label: &'static str) {
		if level == BASELINE {
			// The baseline indicator is itself a dot 5.
			self.after_point = false;
		} else {
			self.guard_point(node);
		}
		self.write(cells, node, part, label);
		self.level = level;
		self.last = Last::Other;
		self.adjacent = None;
	}

	/// Writes the indicator of a script that has begun.
	fn flush_pending(&mut self) {
		let Some((level, node, slot)) = self.pending.take() else { return };
		let continues = std::mem::take(&mut self.continues);
		if self.level == level {
			// Two scripts in a row at the same level, the second with nothing on the line before it. Without a break they would read as one script.
			let parent = self.levels.parent(level);
			self.level_indicator(parent, node, Part::Extra, level_label(parent));
		}
		let label = if slot == Slot::Subscript { "subscript indicator" } else { "superscript indicator" };
		let mut cells = self.levels.indicator(level);
		if continues {
			// A left script that begins a script (Examples 14-29, 14-31, and 14-33): one indicator states both levels.
			cells.drain(..cells.len() - 1);
		}
		self.level_cells(&cells, level, node, Part::Before(slot), label);
	}

	fn kappa_misread(&mut self, kappa: NodeId) {
		self.w.diag_full(
			Diagnostic::for_node(
				DiagnosticCode::AmbiguousSymbol,
				kappa,
				"kappa here has a space on each side, and will be read as an equals sign, which is the same braille",
			)
			.with_alternatives(&["the Greek letter kappa"]),
		);
	}

	/// The space on one side of a word. Rule 14.8.3: it returns to the baseline, so what comes next in a superscript or subscript has its level stated again.
	fn word_space(&mut self, node: NodeId) {
		self.space(node);
		self.level = BASELINE;
	}

	fn space(&mut self, node: NodeId) {
		self.after_point = false;
		self.write(&[Cell::BLANK], node, Part::Extra, "space");
		self.last = Last::Space;
		self.adjacent = None;
	}
}

/// What [`emit`] wrote.
pub(super) struct Emitted {
	pub(super) writer: Writer,
	/// Where in the text each table goes, by its number.
	pub(super) places: Vec<(usize, usize)>,
	/// It ends in a superscript or a subscript, so that something straight after it would be read as part of that.
	pub(super) raised: bool,
}

/// Writes the tokens. With `enclosed`, they come straight after an opening sign that is not among them. `whole` is false if something in the tree was left out of them, or if they are an entry of a table, where a single letter takes no English-letter indicator (Rule 6.4.4).
pub(super) fn emit(
	tokens: &[Token],
	levels: &Levels,
	encoding: BrailleEncoding,
	whole: bool,
	enclosed: bool,
) -> Emitted {
	let minus = cells(sign_for(OPERATION_SIGNS, sym::MINUS).map_or("", |s| s.braille));
	let mut e = Emitter {
		w: Writer::new(),
		encoding,
		levels,
		level: BASELINE,
		last: if enclosed { Last::Other } else { Last::Start },
		adjacent: enclosed.then_some(Kind::OpenGroup),
		after_point: false,
		pending: None,
		continues: false,
	};

	let mut places = Vec::new();
	for (i, t) in tokens.iter().enumerate() {
		match t.kind {
			Kind::Table(index) => {
				places.push((index, e.w.text.len()));
				e.last = Last::Other;
				e.adjacent = Some(t.kind);
				continue;
			}
			Kind::Enter(slot) => {
				let outer = e.pending.map(|(level, ..)| level);
				e.flush_pending();
				e.continues = outer.is_some_and(|outer| outer == e.levels.parent(t.level));
				e.pending = Some((t.level, t.node, slot));
				continue;
			}
			Kind::Restate if t.level == BASELINE => {
				e.flush_pending();
				e.level_indicator(t.level, t.node, Part::Extra, level_label(t.level));
				continue;
			}
			Kind::Restate => {
				// Rule 14.11.2 separates such scripts with the baseline indicator, and says nothing of a base that is itself in a script. Restating that level instead would be read as a deeper level: `^` followed by `^;` is `^^;`.
				e.w.diag(
					DiagnosticCode::NotRepresentable,
					t.node,
					"a script placed after the scripts before it, on a base that is itself in a script, has no \
					 Nemeth form of its own (Rule 14.11.2 covers only the baseline); it is written as if it were \
					 directly over or under them",
				);
				continue;
			}
			Kind::FunctionSpace => {
				// Rule 18.4.1: a space after a function name, or after what the name carries. Rule 18.4.3 leaves what comes next to the other rules: a comparison sign makes its own space, a comma takes none before it (Example 18-22), and neither does a closing fraction indicator (Example 18-21), which is taken here to hold for the other signs that close something. Nothing is written at the end of the expression, or where the script the name is in ends.
				e.flush_pending();
				let wanted = function_space_wanted(tokens, i);
				if let Some(ShapeSpacing::Between | ShapeSpacing::Unspaced { after_operand: true }) =
					shape_spacing(tokens, i)
				{
					e.w.diag_full(
						Diagnostic::for_node(
							DiagnosticCode::AmbiguousSymbol,
							t.node,
							"a shape that stands for something omitted is spaced as that would be (Nemeth Rule \
							 17.10.2), and print does not say what it is; it was written as a sign of operation or part \
							 of a numeral would be",
						)
						.with_alternatives(&[
							"something that has spaces around it, as a sign of comparison or a word has",
						]),
					);
				}
				// A function name that ends a script of another function name gets no space of its own, and the space after the script that comes next reads as its.
				let outer_space_follows = tokens[i + 1..]
					.iter()
					.find(|n| !matches!(n.kind, Kind::Enter(_) | Kind::Restate))
					.is_some_and(|n| n.kind == Kind::FunctionSpace && n.level != t.level);
				if !wanted && outer_space_follows {
					e.w.diag_full(
						Diagnostic::for_node(
							DiagnosticCode::AmbiguousSymbol,
							t.node,
							"this function name ends a superscript or subscript of another function name; the space \
							 after that script will be read as the space after this name, inside the script",
						)
						.with_alternatives(&["the space after the script, back at the level of the other name"]),
					);
				}
				if wanted {
					if let Some(kappa) = kappa_like_equals(&tokens[..i], true) {
						e.kappa_misread(kappa);
					}
					e.space(t.node);
					// Rule 14.8.4: this space keeps the level of the function name in effect, and brings it back if the name carried a superscript or a subscript.
					e.level = t.level;
				}
				continue;
			}
			Kind::BeforeWord { abbreviation } => {
				let opens_script = e.pending.is_some();
				let before = tokens[..i].iter().rev().find(|n| !n.kind.is_place());
				let spaced = matches!(e.last, Last::Start | Last::Space | Last::ListSpace);
				if !opens_script && !spaced && before.is_some_and(|before| space_before_word(before, abbreviation)) {
					e.word_space(t.node);
				}
				continue;
			}
			Kind::AfterWord { abbreviation, .. } => {
				e.flush_pending();
				if space_after_word(tokens, i, abbreviation) {
					e.word_space(t.node);
				}
				continue;
			}
			Kind::Ellipsis { in_function_script } => {
				// Rule 8.8.1: a space before the ellipsis, except where it begins the expression or a script, or where a sign that applies to it comes first: an opening grouping sign or indicator (Rule 8.8.2), or a contracted comma, which stands for a comma and its space (Rule 14.7). Rule 14.8.6: the space preserves the level in effect, so it goes before any level indicator.
				let applies = matches!(
					e.adjacent,
					Some(Kind::OpenGroup | Kind::Indicator | Kind::Comma { .. } | Kind::OpenQuote | Kind::Dash)
				);
				let mut spaced_before = false;
				if !matches!(e.last, Last::Start | Last::Space | Last::ListSpace) && !applies && e.pending.is_none() {
					e.space(t.node);
					spaced_before = true;
				}
				// Rule 20.1.1.c has that space after a sign of operation too.
				if spaced_before && let Some(not) = tokens[..i].last().filter(|before| before.kind == Kind::Not) {
					e.w.diag_full(
						Diagnostic::for_node(
							DiagnosticCode::AmbiguousSymbol,
							not.node,
							"with the space that an ellipsis needs after it, this tilde looks like one that relates two things",
						)
						.with_alternatives(&["a tilde that means \"not\""]),
					);
				}
				if spaced_before && let Some(kappa) = kappa_like_equals(&tokens[..i], false) {
					e.kappa_misread(kappa);
				}
				// The space after a function name's scripts, straight before the ellipsis.
				let after_function_space = e.last == Last::Space
					&& tokens[..i]
						.iter()
						.enumerate()
						.rev()
						.find(|(_, n)| !matches!(n.kind, Kind::Enter(_) | Kind::Restate))
						.is_some_and(|(k, n)| n.kind == Kind::FunctionSpace && shape_spacing(tokens, k).is_none());
				e.flush_pending();
				if t.level != e.level {
					e.level_indicator(t.level, t.node, Part::Extra, level_label(t.level));
				}
				e.after_point = false;
				e.write(&t.cells, t.node, t.part, t.label);
				e.last = Last::Other;
				e.adjacent = Some(t.kind);
				// And a space after it, preserving the level again (Rule 14.8.6), except before a comma or a closing sign or indicator (Rule 8.8.2), or a comparison sign, which makes its own. Where the script the ellipsis is in ends, the level indicator follows it directly: a space there would keep the script's level.
				let blank = t.cells == cells(nem::LONG_DASH.braille);
				let spaced = next_sign(tokens, i).is_some_and(|next| {
					next.level == t.level
						&& !next.kind.compares()
						// Examples 8-59 and 8-62.
						&& !(blank && matches!(next.kind, Kind::Prime | Kind::Factorial))
						&& !matches!(
							next.kind,
							Kind::Comma { .. }
								| Kind::Punctuation
								| Kind::CloseQuote
								| Kind::Dash
								| Kind::CloseGroup
								| Kind::CloseIndicator
								| Kind::EndComparison
						)
				});
				if spaced {
					e.space(t.node);
				}
				// In the scripts of a function name, a space after the ellipsis and the space after the name's scripts (Rule 18.4.1) are the same braille. The reader takes it for the name's.
				let function_space = tokens[i + 1..]
					.iter()
					.position(|n| !matches!(n.kind, Kind::Enter(_) | Kind::Restate))
					.map(|k| i + 1 + k)
					.filter(|&k| tokens[k].kind == Kind::FunctionSpace && tokens[k].level != t.level);
				let followed_by_space = spaced || function_space.is_some_and(|k| function_space_wanted(tokens, k));
				if (in_function_script && (spaced_before || followed_by_space)) || after_function_space {
					e.w.diag_full(
						Diagnostic::for_node(
							DiagnosticCode::AmbiguousSymbol,
							t.node,
							"this ellipsis is next to the scripts of a function name, and a space beside it will be \
							 read as the space after the function name's script",
						)
						.with_alternatives(&["a space beside the ellipsis that keeps the level (Nemeth Rule 14.8.6)"]),
					);
				}
				continue;
			}
			Kind::Dash => {
				// Rule 8.3.3 uses no punctuation indicator before a dash.
				e.flush_pending();
				if e.level != t.level {
					e.level_indicator(t.level, t.node, Part::Extra, level_label(t.level));
				}
				e.guard_point(t.node);
				e.write(&t.cells, t.node, t.part, t.label);
				e.last = Last::Punctuation;
				e.adjacent = Some(t.kind);
				continue;
			}
			Kind::Punctuation | Kind::OpenQuote | Kind::CloseQuote => {
				let opens = t.kind == Kind::OpenQuote;
				// An opening quotation mark straight after something would be read as a question mark.
				let before = tokens[..i].iter().rev().find(|n| !n.kind.is_place());
				if opens
					&& t.level == BASELINE
					&& e.pending.is_none()
					&& !matches!(e.last, Last::Start | Last::Space | Last::ListSpace)
					&& before.is_some_and(space_before_quote)
				{
					e.word_space(t.node);
				}
				let after_mark = matches!(e.adjacent, Some(Kind::Punctuation | Kind::OpenQuote | Kind::CloseQuote));
				let sequence = after_mark && e.level == t.level && e.pending.is_none();
				let begins = matches!(e.last, Last::Start | Last::Space | Last::ListSpace) && e.pending.is_none();
				let opens_script = e.pending.is_some();
				let literary = e.level == t.level
					&& (if opens { begins } else { follows_word(tokens, i) } || plain_before_dash(tokens, i));
				e.flush_pending();
				if literary {
					// Rule 8.3.2.
				} else if t.level != BASELINE && !sequence && !(opens_script && e.level == t.level) {
					// Rule 14.8.2: the punctuation indicator returns to the baseline, unless the level is stated just before it (Example 14-67).
					e.level_indicator(t.level, t.node, Part::Extra, level_label(t.level));
				} else if t.level == BASELINE && opens_script {
					// Straight after the indicator of an empty script it would be in the script.
					e.level_indicator(BASELINE, t.node, Part::Extra, level_label(BASELINE));
				}
				e.level = t.level;
				if begins && !opens {
					// Rule 8.3.1 uses no indicator here.
					e.w.diag_full(
						Diagnostic::for_node(
							DiagnosticCode::AmbiguousSymbol,
							t.node,
							"with nothing before it, a mark of punctuation is the same braille as a digit",
						)
						.with_alternatives(&["the mark of punctuation"]),
					);
				} else if !sequence && !literary {
					// Rule 8.2, and Rule 8.3.4 for a mark after another.
					e.write(&[nem::DOTS456], t.node, Part::Extra, "punctuation indicator");
				}
				// Rule 24.1.g excepts the punctuation indicator.
				e.after_point = false;
				e.write(&t.cells, t.node, t.part, t.label);
				e.last = Last::Punctuation;
				e.adjacent = Some(t.kind);
				if opens {
					continue;
				}
				// A space as print has it: the tree does not say, so one is left, except inside a time of day (Example 8-49). In a script a space would return to the baseline (Rule 14.8.3).
				let next = next_sign(tokens, i).filter(|next| next.level == t.level);
				let colon = t.cells == cells(sign_for(PUNCTUATION, sym::COLON).map_or("", |sign| sign.braille));
				let time = colon
					&& tokens[..i].last().is_some_and(|n| n.kind == Kind::Number)
					&& tokens.get(i + 1).is_some_and(|n| n.kind == Kind::Number);
				let spaced = next.is_some_and(|next| {
					!next.kind.compares()
						&& !matches!(
							next.kind,
							Kind::Comma { .. }
								| Kind::Punctuation
								| Kind::CloseQuote
								| Kind::Dash
								| Kind::CloseGroup
								| Kind::CloseIndicator
								| Kind::EndComparison
								| Kind::Ellipsis { .. }
						)
						// A quotation is spaced from what follows as any operand would be.
						&& !(t.kind == Kind::CloseQuote
							&& matches!(next.kind, Kind::Sign | Kind::Operation | Kind::Prime | Kind::Factorial))
				});
				// `f:(x, y)` (Example 8-47).
				let unspaced = colon && next.is_some_and(|next| next.kind == Kind::OpenGroup);
				if colon
					&& next.is_some_and(|n| {
						n.cells == cells(sign_for(COMPARISON_SIGNS, sym::EQUALS).map_or("", |s| s.braille))
					}) {
					e.w.diag_full(Diagnostic::for_node(
						DiagnosticCode::UnsupportedConstruct,
						t.node,
						"the code book has no example of \":=\"; it was written as a colon and an equals sign",
					));
				}
				if spaced && !time && !unspaced && t.level == BASELINE {
					e.space(t.node);
				}
				continue;
			}
			Kind::Comma { list } if t.level == BASELINE => {
				// Rule 14.8.2: a comma ends the effect of any level indicator, so no baseline indicator is written before it. Rule 24.1.g: nor is anything needed after a decimal point.
				e.flush_pending();
				e.level = BASELINE;
				e.after_point = false;
				// Rule 8.3.2: after a word, the comma is the literary one (Example 8-35). And so it is after the closing mark of a quotation that ends in one.
				let quoted = tokens[..i].iter().rev().take(16).take_while(|t| t.kind == Kind::CloseQuote).count();
				let literary = follows_word(tokens, i - quoted);
				let comma = if literary { &[nem::LITERARY_COMMA][..] } else { &t.cells };
				e.write(comma, t.node, t.part, t.label);
				e.last = Last::Other;
				e.adjacent = Some(t.kind);
				// Rule 8.6.2: a space after a comma that separates items. A comma with nothing after it, or only the end of what it is inside, separates nothing yet.
				let next = next_sign(tokens, i);
				let separates = next.is_some_and(|next| {
					!matches!(
						next.kind,
						Kind::CloseGroup
							| Kind::CloseIndicator
							| Kind::EndComparison
							| Kind::Punctuation
							| Kind::CloseQuote
							| Kind::Dash
					)
				});
				// Dot 6 before a fraction line or a closing fraction indicator is how a complex fraction's are written (Rule 13.6), so a comma there is read as part of one.
				if let Some(next) = next
					&& !literary
					&& next.kind == Kind::CloseIndicator
					&& next.cells.first().is_some_and(|&c| matches!(c, nem::FRACTION_LINE | nem::NUMERIC | nem::DOT6))
				{
					e.w.diag_full(
						Diagnostic::for_node(
							DiagnosticCode::AmbiguousSymbol,
							t.node,
							"a comma directly before a fraction line or a closing fraction indicator is the same braille \
							 as a complex-fraction indicator, which is how it will be read",
						)
						.with_alternatives(&["a comma at the end of the numerator or denominator"]),
					);
				}
				if separates {
					e.space(t.node);
					if list {
						e.last = Last::ListSpace;
					}
				}
				continue;
			}
			_ => {}
		}

		// A sign that is modified is all one sign with its indicators. And no space goes between a sign of comparison and an indicator that applies to it (Rule 21.13).
		let in_sign = matches!(e.adjacent, Some(Kind::Modifies { .. }))
			|| i.checked_sub(1)
				.is_some_and(|before| matches!(tokens[before].part, Part::Before(Slot::Under | Slot::Over)));
		if t.kind.compares() && !in_sign {
			let side_by_side = e.adjacent == Some(Kind::Comparison)
				&& e.pending.is_none()
				&& e.level == BASELINE
				&& t.level == BASELINE;
			if side_by_side {
				// Rule 24.1.f: two comparison signs printed side by side.
				e.write(&[nem::DOT5], t.node, Part::Extra, "multipurpose indicator");
				e.adjacent = None;
				e.last = Last::Other;
			} else if !matches!(e.last, Last::Start | Last::Space | Last::ListSpace)
				&& !matches!(e.adjacent, Some(Kind::OpenGroup | Kind::OpenQuote))
			{
				// Rule 21.13: a space before a comparison sign, except after a grouping sign. Rule 14.8.7: that space returns the braille to the baseline.
				e.space(t.node);
				e.level = BASELINE;
			}
		}

		// Rule 14.9: state the level of this sign if it is not the one in effect. This is also what puts a closing indicator back on the level of its opening one (Rule 14.9.1), and what restates the level of a comparison sign inside a script after its space.
		let stated = e.pending.is_some() || t.level != e.level;
		e.flush_pending();
		if t.level != e.level {
			e.level_indicator(t.level, t.node, Part::Extra, level_label(t.level));
		}

		match t.kind {
			Kind::Modifies { .. } => {
				// It keeps what follows it out of a numeral (Rule 24.1.g).
				e.after_point = false;
				if !stated && t.level != BASELINE {
					// Rule 15.7: the level is stated again before the multipurpose indicator, which would otherwise return to the baseline.
					e.level_indicator(t.level, t.node, Part::Extra, level_label(t.level));
				}
			}
			Kind::Number => {
				if t.cells.first().is_some_and(|&c| nem::cell_digit(c).is_some()) {
					e.after_point = false;
				} else {
					e.guard_point(t.node);
				}
				// Rule 7.2: a numeral in regular type after one in a typeface has the numeric indicator before it, which ends the typeform (Example 7-12).
				let after_typeform = e.adjacent == Some(Kind::Number)
					&& tokens[..i]
						.iter()
						.rev()
						.filter(|n| !n.kind.is_place())
						.nth(1)
						.is_some_and(|n| n.kind == Kind::Typeform);
				if after_typeform {
					e.write(&[nem::NUMERIC], t.node, Part::Extra, "numeric indicator");
				} else if matches!(e.last, Last::Start | Last::Space | Last::LeadingMinus | Last::Punctuation) {
					// Rule 3.3.1: at the start, after a space, and after a minus sign that is itself at the start or after a space. Rule 3.3.2: after a mark of punctuation, and a minus sign after one. Rule 3.4.1: nowhere else. Rule 3.5.2: and not at the beginning of an item in an enclosed list.
					e.write(&[nem::NUMERIC], t.node, Part::Extra, "numeric indicator");
				} else if e.adjacent.is_some_and(|kind| matches!(kind, Kind::Word { .. }))
					&& tokens[..i].iter().rev().find(|n| !n.kind.is_place()).is_some_and(ends_in_hyphen)
				{
					// Rule 3.3.9: after a hyphen that follows a word or an abbreviation. Rule 3.4.4: but not one that follows a letter.
					e.write(&[nem::NUMERIC], t.node, Part::Extra, "numeric indicator");
				} else if e.level == BASELINE
					&& matches!(e.adjacent, Some(Kind::Shape { .. }))
					&& tokens[..i].iter().rev().find(|n| !n.kind.is_place()).is_some_and(is_polygon)
				{
					e.write(&[nem::DOT5], t.node, Part::Extra, "multipurpose indicator");
				} else if e.level == BASELINE
					&& matches!(e.adjacent, Some(Kind::Letter { .. } | Kind::NumericSubscript | Kind::Prime))
					|| e.level == BASELINE
						&& e.adjacent.is_some_and(|kind| matches!(kind, Kind::Word { .. }))
						&& !after_hyphen(&tokens[..i])
				{
					// Rule 24.1.b: a numeral after a letter would otherwise read as its subscript. Rule 24.1.c: likewise after a numeric subscript. After a primed letter a numeral is also its subscript (Example 14-39); the book shows no numeral after a prime that is not, and this does the same as after a letter.
					e.write(&[nem::DOT5], t.node, Part::Extra, "multipurpose indicator");
				}
			}
			Kind::Sign => {
				e.guard_point(t.node);
				if e.adjacent == Some(Kind::Sign) {
					// Rule 20.6: plus and minus signs printed side by side.
					e.separate(t.node, "a plus or minus sign directly after another");
				}
			}
			Kind::Not => {
				e.guard_point(t.node);
				if e.adjacent == Some(Kind::Not) {
					// Rule 24.1.k. Without it this would be a double tilde.
					e.separate(t.node, "a tilde directly after another");
				}
			}
			Kind::Typeform => e.guard_point(t.node),
			// Rule 24.1.g: the contracted comma is a comma.
			Kind::Comma { .. } => e.after_point = false,
			Kind::Letter { .. } => {
				e.guard_point(t.node);
				// A letter is a "single letter" by what stands around it in print. If part of the expression could not be written, what remains says nothing about that, and no indicator is added on the strength of it.
				if whole && is_single_letter(tokens, i) {
					e.write(&[nem::SUBSCRIPT], t.node, Part::Extra, "English-letter indicator");
				}
			}
			Kind::Word { letter } => {
				e.guard_point(t.node);
				// Rule 10.3. In a superscript or subscript the indicator would be taken for part of a level indicator, and the code book has no example of one there, so it is left out.
				if letter && t.level == BASELINE {
					e.write(&[nem::SUBSCRIPT], t.node, Part::Extra, "English-letter indicator");
				}
			}
			_ => e.guard_point(t.node),
		}
		// A bar with scripts, "evaluated at", is taller than the bars of an absolute value before it, and is kept from them in the same way (Example 24-22).
		let bar = cells(nem::BAR.braille);
		let scripted = t.kind == Kind::Operation && tokens.get(i + 1).is_some_and(|n| matches!(n.kind, Kind::Enter(_)));
		if (t.kind == Kind::OpenGroup || scripted)
			&& t.cells == bar
			&& e.adjacent == Some(Kind::CloseGroup)
			&& tokens[..i].last().is_some_and(|before| before.cells == bar)
		{
			// Rule 24.1.i.
			e.separate(t.node, "a left vertical bar directly after a right one");
		}

		if matches!(t.kind, Kind::Number | Kind::NumericSubscript) {
			// The numerals in a text begin where they are in it.
			let start = if let Part::Char(at) = t.part { at as usize } else { 0 };
			for (k, cell) in t.cells.iter().enumerate() {
				let label = match *cell {
					nem::DOTS46 => "decimal point",
					nem::DOT6 => "comma",
					_ => t.label,
				};
				e.write(&[*cell], t.node, Part::Char((start + k) as u32), label);
			}
		} else if let (Kind::Word { .. }, Part::Char(mut at)) = (t.kind, t.part) {
			for cell in &t.cells {
				// A capitalization indicator goes with the letter after it.
				e.write(&[*cell], t.node, Part::Char(at), t.label);
				at += u32::from(*cell != nem::DOT6);
			}
		} else {
			e.write(&t.cells, t.node, t.part, t.label);
		}

		let leading_minus =
			matches!(e.last, Last::Start | Last::Space | Last::Punctuation) && t.kind == Kind::Sign && t.cells == minus;
		e.last = if leading_minus { Last::LeadingMinus } else { Last::Other };
		e.adjacent = Some(t.kind);
		e.after_point = matches!(t.kind, Kind::Number | Kind::NumericSubscript) && t.cells.last() == Some(&nem::DOTS46);

		let sign_goes_on = tokens.get(i + 1).is_some_and(|n| matches!(n.part, Part::Before(Slot::Under | Slot::Over)));
		if t.kind == Kind::EndComparison || (t.kind == Kind::Comparison && !sign_goes_on) {
			// Rule 21.13 again: a space after the sign, except before a grouping sign. Nothing is written at the very end, and a comparison sign that follows makes its own arrangements. This space leaves the level alone (Rule 14.8.7). Nor is a space written before a comma (Example 18-22).
			let next = next_sign(tokens, i).map(|n| n.kind);
			if !matches!(
				next,
				None | Some(Kind::CloseGroup | Kind::Comma { .. } | Kind::Punctuation | Kind::CloseQuote)
			) && !next.is_some_and(Kind::compares)
			{
				e.space(t.node);
			}
		}
	}
	e.flush_pending();
	Emitted { raised: e.level != BASELINE, writer: e.w, places }
}

/// Whether the last sign in `tokens` ends in a hyphen.
fn after_hyphen(tokens: &[Token]) -> bool {
	let last = tokens.iter().rev().find(|t| !t.kind.is_place());
	last.is_some_and(|last| last.cells.last() == Some(&Cell::ascii(b'-')))
}

/// True for a word of more than one letter with a hyphen at the end.
fn ends_in_hyphen(word: &Token) -> bool {
	word.cells.last() == Some(&Cell::ascii(b'-'))
		&& word.cells.iter().filter(|&&cell| letters::cell_letter(cell).is_some()).count() > 1
}
