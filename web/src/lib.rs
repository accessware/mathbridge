//! What the web page needs of `mathbridge`, in terms that JavaScript has.
//!
//! The page has two texts of one expression: the braille, in Nemeth or UEB, and the print, in LaTeX, AsciiMath, UnicodeMath, MathML, or Office Math. Positions in them are counted as JavaScript counts them, in UTF-16 units.
//!
//! The two texts are kept by the editor that the bindings share, `mathbridge_api::Editor`. What is here is the page's own: which notations go in which box, what can be undone, and what to say about a problem.

use std::collections::VecDeque;

use mathbridge_api::{DiagnosticClass, Notation, OffsetUnit, Settings, Side, notation, translate};
use wasm_bindgen::prelude::wasm_bindgen;

/// How many edits can be undone.
const MAX_HISTORY: usize = 500;

/// The two texts, and what they were before.
#[wasm_bindgen]
pub struct Editor {
	texts: mathbridge_api::Editor,
	past: VecDeque<mathbridge_api::Editor>,
	future: Vec<mathbridge_api::Editor>,
}

/// Something to tell the person who is typing.
#[wasm_bindgen(getter_with_clone)]
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Problem {
	/// `incomplete`, `ambiguous`, `unsupported`, or `malformed`.
	pub class: String,
	/// A sentence.
	pub message: String,
	/// Where it is in the text, if that is known.
	pub start: Option<usize>,
	/// Where it ends.
	pub end: Option<usize>,
}

fn side(braille: bool) -> Side {
	if braille { Side::First } else { Side::Second }
}

/// The braille code called `code`, `nemeth` or `ueb`. Anything else is an error, which JavaScript gets as a thrown string.
fn code_notation(code: &str) -> Result<Notation, String> {
	match notation(code) {
		Ok(notation @ (Notation::Nemeth | Notation::Ueb)) => Ok(notation),
		_ => Err(format!("no braille code is called {code:?}; the codes are nemeth and ueb")),
	}
}

/// The print notation called `print`: `latex`, `asciimath`, `unicodemath`, `mathml`, or `omml`. Anything else is an error, which JavaScript gets as a thrown string.
fn print_notation(print: &str) -> Result<Notation, String> {
	match notation(print) {
		Ok(
			notation @ (Notation::Latex
			| Notation::AsciiMath
			| Notation::UnicodeMath
			| Notation::MathMl
			| Notation::Omml),
		) => Ok(notation),
		_ => Err(format!(
			"no print notation is called {print:?}; they are latex, asciimath, unicodemath, mathml, and omml"
		)),
	}
}

fn texts(code: &str, print: &str) -> Result<mathbridge_api::Editor, String> {
	let (code, print) = (code_notation(code)?, print_notation(print)?);
	Ok(mathbridge_api::Editor::new(code, print, &Settings::default(), OffsetUnit::Utf16))
}

#[wasm_bindgen]
impl Editor {
	/// Two empty texts. `code` is `nemeth` or `ueb`, and `print` is `latex`, `asciimath`, `unicodemath`, `mathml`, or `omml`.
	#[wasm_bindgen(constructor)]
	pub fn new(code: &str, print: &str) -> Result<Editor, String> {
		Ok(Editor { texts: texts(code, print)?, past: VecDeque::new(), future: Vec::new() })
	}

	fn remember(&mut self) {
		self.future.clear();
		self.past.push_back(self.texts.clone());
		if self.past.len() > MAX_HISTORY {
			self.past.pop_front();
		}
	}

	fn set_notation(&mut self, side: Side, notation: Notation) {
		if notation != self.texts.notation(side) {
			self.remember();
			self.texts.set_notation(side, notation);
		}
	}

	/// The braille code, `nemeth` or `ueb`.
	pub fn code(&self) -> String {
		self.texts.notation(Side::First).name().to_string()
	}

	/// The print notation, `latex`, `asciimath`, `unicodemath`, `mathml`, or `omml`.
	pub fn print(&self) -> String {
		self.texts.notation(Side::Second).name().to_string()
	}

	/// Changes to another braille code, and writes the braille anew in it. The print stays as it is.
	pub fn set_code(&mut self, code: &str) -> Result<(), String> {
		self.set_notation(Side::First, code_notation(code)?);
		Ok(())
	}

	/// Changes to another print notation, and writes the print anew in it. The braille stays as it is.
	pub fn set_print(&mut self, print: &str) -> Result<(), String> {
		self.set_notation(Side::Second, print_notation(print)?);
		Ok(())
	}

	/// Puts an expression given in LaTeX, such as an example, in the print, in the print notation.
	pub fn set_latex(&mut self, latex: &str) -> String {
		// What is unfinished is left so, as it is when it is typed.
		let settings = Settings { close_unfinished: Some(false), ..Settings::default() };
		let print = self.texts.notation(Side::Second);
		let print = translate(latex, Notation::Latex, print, &settings, OffsetUnit::Utf16);
		self.set_text(false, print.text())
	}

	/// The braille, or the print.
	pub fn text(&self, braille: bool) -> String {
		self.texts.text(side(braille)).to_string()
	}

	/// Replaces one of the texts, and carries the change to the other. Says what became of that: `none`, `merged`, or `rewritten`.
	pub fn set_text(&mut self, braille: bool, text: &str) -> String {
		if self.texts.text(side(braille)) == text {
			return mathbridge_api::Change::None.name().to_string();
		}
		self.remember();
		self.texts.set_text(side(braille), text).name().to_string()
	}

	/// Puts back both texts, as a link to the page has them.
	pub fn restore(&mut self, code: &str, print_notation: &str, braille: &str, print: &str) -> Result<String, String> {
		let restored = texts(code, print_notation)?;
		self.remember();
		self.texts = restored;
		Ok(self.texts.restore(braille, print).name().to_string())
	}

	/// Takes back the last change. False if there is none.
	pub fn undo(&mut self) -> bool {
		let Some(before) = self.past.pop_back() else { return false };
		self.future.push(std::mem::replace(&mut self.texts, before));
		true
	}

	/// Makes the last change that was taken back again. False if there is none.
	pub fn redo(&mut self) -> bool {
		let Some(after) = self.future.pop() else { return false };
		self.past.push_back(std::mem::replace(&mut self.texts, after));
		true
	}

	/// Where a cursor in one text belongs in the other. For a place that is not in the text, that is the end: a cursor has to go somewhere, and an error would stop the page.
	pub fn locate(&self, braille: bool, offset: usize) -> usize {
		let end = || self.texts.text(side(!braille)).encode_utf16().count();
		self.texts.locate(side(braille), offset).unwrap_or_else(|_| end())
	}

	/// What there is to say about one of the texts, and about carrying it to the other. Each place is spoken of once for each kind of problem.
	pub fn problems(&self, braille: bool) -> Vec<Problem> {
		let mut problems: Vec<Problem> = Vec::new();
		for found in self.texts.problems(side(braille)) {
			let mut message = found.message;
			if found.class == DiagnosticClass::Ambiguous && !found.alternatives.is_empty() {
				message += &format!(" (or: {})", found.alternatives.join("; "));
			}
			let problem =
				Problem { class: found.class.name().to_string(), message, start: found.start, end: found.end };
			// What was not understood is also reported as left out of the other text. Two problems with no place are not known to be one.
			let same = |p: &Problem| {
				p.start.is_some() && (&p.class, p.start, p.end) == (&problem.class, problem.start, problem.end)
			};
			if !problems.iter().any(same) {
				problems.push(problem);
			}
		}
		problems
	}

	/// True if the braille is just what the print translates to, so that a link needs only the print.
	pub fn braille_follows(&self) -> bool {
		self.texts.follows(Side::First)
	}

	/// The expression in MathML, as one of the texts has it.
	pub fn mathml(&self, braille: bool) -> String {
		self.texts.render(side(braille), Notation::MathMl)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn both_texts_can_be_edited() {
		let mut editor = Editor::new("nemeth", "latex").unwrap();
		assert_eq!(editor.set_text(false, r"\dfrac{1}{2}"), "merged");
		assert_eq!(editor.text(true), "⠹⠂⠌⠆⠼");
		assert_eq!(editor.set_text(true, "⠹⠂⠌⠒⠼"), "merged");
		assert_eq!(editor.text(false), r"\dfrac{1}{3}");
		assert!(editor.mathml(true).contains("<mfrac>"));
		assert!(editor.braille_follows());
		editor.set_text(true, "⠹⠂⠌⠒⠼⠀");
		assert!(!editor.braille_follows(), "a space of its own");
	}

	/// A name that is not a notation of its kind is an error, and changes nothing. It was taken for Nemeth or LaTeX.
	#[test]
	fn unknown_names_are_errors() {
		assert!(Editor::new("klingon", "latex").is_err());
		assert!(Editor::new("nemeth", "ueb").is_err(), "braille is not print");
		assert!(Editor::new("latex", "latex").is_err(), "print is not braille");
		let mut editor = Editor::new("UEB", "MathML").unwrap();
		assert_eq!((editor.code(), editor.print()), ("ueb".to_string(), "mathml".to_string()));
		editor.set_text(false, "<math><mn>1</mn></math>");
		assert!(editor.set_print("tex").is_err());
		assert!(editor.set_code("braille").is_err());
		assert!(editor.restore("nemeth", "klingon", "⠼⠃", "2").is_err());
		assert_eq!((editor.code(), editor.print()), ("ueb".to_string(), "mathml".to_string()));
		assert_eq!(editor.text(false), "<math><mn>1</mn></math>");
		assert!(!editor.undo() || editor.text(false).is_empty(), "nothing was remembered for the errors");
	}

	#[test]
	fn positions_are_in_utf16() {
		let mut editor = Editor::new("nemeth", "latex").unwrap();
		editor.set_text(false, r"\frac{1}{2}");
		assert_eq!(editor.locate(true, 2), 7);
		assert_eq!(editor.locate(false, 7), 2);
		assert_eq!(editor.locate(false, 999), 5);
		editor.set_text(true, "⠹⠂⠌");
		let problems = editor.problems(true);
		assert!(problems.iter().all(|p| p.class == "incomplete" && p.end.is_some_and(|end| end <= 3)), "{problems:?}");
	}

	#[test]
	fn a_change_can_be_undone_and_made_again() {
		let mut editor = Editor::new("nemeth", "latex").unwrap();
		assert!(!editor.undo());
		editor.set_text(false, "x");
		editor.set_text(false, "x");
		editor.set_code("ueb").unwrap();
		editor.set_text(false, "x^2");
		assert!(editor.undo() && editor.undo());
		assert_eq!((editor.code().as_str(), editor.text(false).as_str()), ("nemeth", "x"));
		assert!(editor.redo() && editor.redo() && !editor.redo());
		assert_eq!((editor.code().as_str(), editor.text(false).as_str()), ("ueb", "x^2"));
	}

	#[test]
	fn one_fault_is_reported_once() {
		let mut editor = Editor::new("nemeth", "latex").unwrap();
		editor.set_text(false, r"\cancel{x}");
		assert_eq!(editor.problems(false).len(), 1);
	}

	#[test]
	fn the_print_can_be_in_another_notation() {
		let mut editor = Editor::new("nemeth", "asciimath").unwrap();
		assert_eq!(editor.print(), "asciimath");
		editor.set_text(false, "1/2");
		assert_eq!(editor.text(true), "⠹⠂⠌⠆⠼");
		// The braille stays, and the print is written anew.
		editor.set_text(true, "⠹⠂⠌⠆⠼⠀");
		editor.set_print("mathml").unwrap();
		assert_eq!(editor.text(true), "⠹⠂⠌⠆⠼⠀");
		assert_eq!(
			editor.text(false),
			r#"<math xmlns="http://www.w3.org/1998/Math/MathML"><mfrac><mn>1</mn><mn>2</mn></mfrac></math>"#
		);
		editor.set_print("latex").unwrap();
		assert_eq!(editor.text(false), r"\frac{1}{2}");
		assert!(editor.undo());
		assert_eq!(editor.print(), "mathml");
		// An example is given in LaTeX.
		editor.set_print("asciimath").unwrap();
		editor.set_latex(r"\sqrt{x}");
		assert_eq!(editor.text(false), "sqrt(x)");
		// The space typed at the end of the braille is its own, and stays.
		assert_eq!(editor.text(true), "⠜⠭⠻⠀");
		// And the linear format of Word.
		editor.set_print("unicodemath").unwrap();
		assert_eq!(editor.print(), "unicodemath");
		assert_eq!(editor.text(false), "√x");
		editor.set_text(false, "(a+b)/2");
		// The brackets around a numerator are not printed.
		assert_eq!(editor.text(true), "⠹⠁⠬⠃⠌⠆⠼⠀");
		// And Office Math, the XML in a Word document.
		editor.set_print("omml").unwrap();
		assert_eq!(editor.print(), "omml");
		assert!(editor.text(false).starts_with("<m:oMath "), "{}", editor.text(false));
		assert!(editor.text(false).contains("<m:f>"));
		editor.set_text(false, &editor.text(false).replace("<m:t>2</m:t>", "<m:t>3</m:t>"));
		assert_eq!(editor.text(true), "⠹⠁⠬⠃⠌⠒⠼⠀");
		// A link puts back both.
		editor.restore("ueb", "mathml", "⠭", "<math> <mi>x</mi> </math>").unwrap();
		assert_eq!((editor.code().as_str(), editor.print().as_str()), ("ueb", "mathml"));
		assert_eq!(editor.text(false), "<math> <mi>x</mi> </math>");
	}
}
