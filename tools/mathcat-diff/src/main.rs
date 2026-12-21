//! Compares the braille written by mathbridge with the braille written by MathCAT for the same expression, in Nemeth and in UEB.
//!
//! Each expression starts as LaTeX. mathbridge reads it and writes it twice: as braille, and as Presentation MathML. MathCAT is given that MathML and asked for the same braille code. The two brailles are then compared, cell for cell, as ASCII braille.
//!
//! For the examples taken from the code books there is a third braille to compare with: the book's own. Where the two programs differ, the book decides which is right; this tool only reports.
//!
//! ```text
//! cargo run            the full report
//! cargo run -- brief   only the expressions where the two differ
//! cargo test           fails if the differences are not the recorded ones
//! ```

#[path = "../../../crates/mathbridge/tests/support/code_book.rs"]
#[allow(dead_code)]
mod code_book;
#[path = "../../../crates/mathbridge/tests/support/ueb_book.rs"]
#[allow(dead_code)]
mod ueb_book;

use mathbridge::{
	Diagnostic, DiagnosticClass, DiagnosticCode, Notation, Options, Translation,
	braille::{BrailleEncoding, ascii_to_unicode, unicode_to_ascii},
	translate,
};

/// Expressions with no code-book example behind them. These exercise nesting that the book's examples for a single rule do not.
const EXTRA: &[&str] = &[
	// Shapes that no example in the tests has.
	"▲+■+●",
	"⬠+▱",
	r"\lozenge+☆+▭",
	r"\angle A+\angle B",
	r"\nabla f",
	// Sets and single vertical bars.
	r"x\in A",
	r"x\notin A",
	r"A\ni x",
	r"A\cup B",
	r"A\cap B=\emptyset",
	r"A\setminus B",
	r"A\subset B",
	r"A\subseteq B",
	r"A\supset B",
	r"A\supseteq B",
	r"A\not\subset B",
	r"A\not\subseteq B",
	r"A\cup(B\cap C)=(A\cup B)\cap(A\cup C)",
	r"\{1, 2, 3\}",
	r"\{x\mid x>0\}",
	r"\{x\in A\mid x\notin B\}",
	r"a\mid b",
	r"P(A\mid B)",
	r"f(x)|_{x=0}",
	r"x^{a\mid b}",
	"1+2=3",
	r"\frac{a+b}{c}",
	r"\sqrt[3]{x}",
	"x_1+x_2",
	"x_i^2",
	"a_{n+1}",
	"(a+b)(a-b)",
	r"\frac{\frac{1}{2}}{3}",
	r"\frac{1}{1+\frac{1}{x}}",
	r"\sqrt{\sqrt{x}}",
	"x^{y^z}",
	"e^{x^2}+1",
	r"\frac{x^2}{\sqrt{y}}",
	r"x^{\frac{1}{2}}",
	r"\sqrt[n]{a^n}",
	"(x_1^2+1)^3",
	r"A=\pi r^2",
	r"x=\frac{-b\pm\sqrt{b^2-4ac}}{2a}",
	// Commas and function names where the code book leaves the spacing or an indicator to judgement (see docs/limitations.md).
	r"(\sin)",
	r"(a, \cos)",
	r"\sqrt{\sin}",
	r"\sqrt[\sin]{x}",
	r"\frac{\sin}{\cos}",
	r"x^{\sin}y",
	r"\sin(x)",
	r"\log\sin x",
	r"\sin^{-1} x",
	r"\sin x, \cos x",
	r"(\sin x, \cos x)",
	"A, B",
	"x, y",
	"(A, b=c)",
	"x=1, 2",
	"(x, y)=(1, 2)",
	"(a, (b=c))",
	"((a, b), c)",
	"e^{x, y}, z",
	// Function names that contracted UEB shortens.
	r"\sinh x",
	r"\cosh x",
	r"\coth x",
	r"\arg z",
	r"\arccos x",
	r"\arctan x",
	// Vertical bars beyond the few the code book shows.
	"|3|",
	"|-3|",
	"|x|+|y|",
	"||x|-|y||",
	"|x^2|",
	"|x|^2",
	"x^{|y|}",
	"|x^{|y|}|",
	"|a=b|",
	r"\sin|x|",
	r"\frac{|a|}{b}",
	// Quantifiers, the signs of logic, and arrows.
	r"\forall x\in A",
	r"\exists x\in A",
	r"\exists!x",
	r"p\land q",
	r"p\lor\sim q",
	r"n\to 0",
	r"A\leftarrow B",
	r"p\Rightarrow q",
	r"p\Leftarrow q",
	r"p\Leftrightarrow q",
	r"p\Longrightarrow q",
	r"x\mapsto x^2",
	r"x_{n\to 3}",
];

/// One expression, written three ways.
pub struct Row {
	/// The braille code, Nemeth or UEB.
	pub code: Notation,
	/// The code-book example number, or empty.
	pub id: &'static str,
	pub latex: &'static str,
	/// The MathML given to MathCAT.
	pub mathml: String,
	/// The book's braille, if this is a code-book example. ASCII braille has two characters for some cells (`^` and `~` are both dots 4-5); this is respelled the way mathbridge spells it.
	pub book: Option<String>,
	pub ours: String,
	/// MathCAT's braille, or its error message.
	pub mathcat: Result<String, String>,
}

impl Row {
	pub fn agree(&self) -> bool {
		self.mathcat.as_deref() == Ok(self.ours.as_str())
	}
}

fn mathcat_setup(code: Notation) -> Result<(), String> {
	use libmathcat::interface::{errors_to_string, set_preference, set_rules_dir};
	let text = |e| errors_to_string(&e);
	set_rules_dir(libmathcat::abs_rules_dir_path()).map_err(text)?;
	let name = if code == Notation::Ueb { "UEB" } else { "Nemeth" };
	set_preference("BrailleCode", name).map_err(text)?;
	set_preference("BrailleNavHighlight", "Off").map_err(text)?;
	Ok(())
}

fn mathcat_braille(mathml: &str) -> Result<String, String> {
	use libmathcat::interface::{errors_to_string, get_braille, set_mathml};
	set_mathml(mathml).map_err(|e| errors_to_string(&e))?;
	let braille = get_braille("").map_err(|e| errors_to_string(&e))?;
	Ok(unicode_to_ascii(&braille))
}

pub fn rows(code: Notation) -> Result<Vec<Row>, String> {
	mathcat_setup(code)?;
	let mut options = Options::default();
	options.nemeth.output = BrailleEncoding::Ascii;
	options.ueb.output = BrailleEncoding::Ascii;

	let nemeth_book = [
		code_book::EXAMPLES,
		code_book::DOUBTFUL_WORDS,
		code_book::DOUBTFUL_LEFT_SCRIPTS,
		code_book::DOUBTFUL_QUOTATIONS,
		code_book::DOUBTFUL_SHAPES,
	]
	.into_iter()
	.flatten()
	.map(|&(id, latex, braille)| (id, latex, braille));
	// For UEB the expressions of the Nemeth code book are there too, as expressions: more of them than the UEB documents have.
	let book: Vec<(&str, &str, Option<&str>)> = if code == Notation::Ueb {
		let own = ueb_book::EXAMPLES.iter().map(|&(id, latex, braille)| (id, latex, Some(braille)));
		own.chain(nemeth_book.map(|(_, latex, _)| ("", latex, None))).collect()
	} else {
		nemeth_book.map(|(id, latex, braille)| (id, latex, Some(braille))).collect()
	};
	let extra = EXTRA.iter().map(|&latex| ("", latex, None));
	let mut rows: Vec<Row> = Vec::new();
	for (id, latex, book) in book.into_iter().chain(extra) {
		if rows.iter().any(|row| row.latex == latex && id.is_empty()) {
			continue;
		}
		let ours = translate(latex, Notation::Latex, code, &options);
		let mathml = translate(latex, Notation::Latex, Notation::MathMl, &options);
		if code == Notation::Ueb && book.is_none() && !ours.rendered().diagnostics.is_empty() {
			// Borrowed from the Nemeth book, and ambiguous in UEB: the decimal point that ends `3.` may be a full stop.
			continue;
		}
		// That braille or print has another reading, or will be read otherwise, is no reason to leave an expression out.
		let doubtful =
			|d: &Diagnostic| d.class() == DiagnosticClass::Ambiguous || d.code == DiagnosticCode::ReadOtherwise;
		let fails = |t: &Translation| t.diagnostics().any(|d| !doubtful(d));
		if fails(&ours) || fails(&mathml) {
			return Err(format!("{latex} did not translate cleanly; it does not belong in this comparison"));
		}
		let mathcat = mathcat_braille(mathml.text());
		let book = book.map(|braille| unicode_to_ascii(&ascii_to_unicode(braille)));
		let (mathml, ours) = (mathml.text().to_string(), ours.text().to_string());
		rows.push(Row { code, id, latex, mathml, book, ours, mathcat });
	}
	Ok(rows)
}

fn label(row: &Row) -> String {
	if row.id.is_empty() { row.latex.to_string() } else { format!("Example {}: {}", row.id, row.latex) }
}

fn main() {
	// `mathml <math>...</math> ...`: what MathCAT writes for each in Nemeth, to look at something this crate does not support yet. `ueb-mathml` for UEB.
	let mut args = std::env::args().skip(1);
	let code = match args.next().as_deref() {
		Some("mathml") => Some(Notation::Nemeth),
		Some("ueb-mathml") => Some(Notation::Ueb),
		_ => None,
	};
	if let Some(code) = code {
		if let Err(problem) = mathcat_setup(code) {
			eprintln!("mathcat-diff: {problem}");
			std::process::exit(1);
		}
		args.for_each(|mathml| println!("{}", mathcat_braille(&mathml).unwrap_or_else(|problem| problem)));
		return;
	}
	let brief = std::env::args().any(|arg| arg == "brief");
	for code in [Notation::Nemeth, Notation::Ueb] {
		match rows(code) {
			Ok(rows) => report(code, &rows, brief),
			Err(problem) => {
				eprintln!("mathcat-diff: {problem}");
				std::process::exit(1);
			}
		}
	}
}

fn report(code: Notation, rows: &[Row], brief: bool) {
	let total = rows.len();
	let agreeing = rows.iter().filter(|r| r.agree()).count();
	let from_book = rows.iter().filter(|r| r.book.is_some()).count();
	println!("MathCAT {}", libmathcat::interface::get_version());
	println!("{code}: {total} expressions, {from_book} of them published examples");
	println!("the two programs wrote the same braille for {agreeing}, and different braille for {}", total - agreeing);
	println!();

	for row in rows {
		if row.agree() && brief {
			continue;
		}
		println!("{}", label(row));
		if let Some(book) = &row.book {
			println!("  published:   {book}");
		}
		println!("  mathbridge: {}", row.ours);
		match &row.mathcat {
			Ok(braille) if row.agree() => println!("  MathCAT:     {braille}  (the same)"),
			Ok(braille) => {
				println!("  MathCAT:     {braille}");
				println!("  MathML:      {}", row.mathml);
			}
			Err(message) => println!("  MathCAT:     error: {}", message.lines().next().unwrap_or_default()),
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	/// The expressions for which the two programs are known to differ, each with the reason. A change to this list, in either direction, is something to look into and then record here.
	const OMITTED_SIGN: &str = "A square that stands for a sign of operation that was left out. The book writes it without \
	                            spaces (Rule 17.10.2), and so does mathbridge, which reports that print does not show \
	                            what it stands for. MathCAT writes a space after it.";
	const PHRASE: &str = "A phrase in a subscript. The book states the level again before each part of it (Rule 14.8.3), \
	                      and so does mathbridge. MathCAT does not.";

	const NEMETH_DIFFERENCES: &[(&str, &str)] = &[
		(
			"7-3, fourth",
			"A Greek letter in boldface type. The book writes the boldface indicator, the Greek letter \
			 indicator, and the letter (`_.a`), and so does mathbridge. MathCAT writes dots 4-6 twice (`_..a`).",
		),
		("7-3, fifth", "The same, for two letters."),
		(
			"8-66",
			"An ellipsis at the end of a radicand. The book leaves no space between the ellipsis and the \
			 termination indicator (Rule 8.8.2), and neither does mathbridge. MathCAT leaves one.",
		),
		(
			"13-25",
			"A fraction whose numerator and denominator are themselves written with a slash. The book writes it \
			 with complex-fraction indicators (Rule 13.3), and so does mathbridge. MathCAT, given the slashes as \
			 <mo>/</mo> in an <mrow>, which is how mathbridge writes them, uses simple-fraction indicators.",
		),
		(
			"14-114",
			"An ellipsis in a first-order subscript after a second-order one. The book restates the subscript \
			 level after the space before the ellipsis, and so does mathbridge. MathCAT does not.",
		),
		(
			"14-115",
			"An ellipsis on the baseline after a second-order subscript. The book puts a space and then the \
			 baseline indicator before the ellipsis (Rule 14.8.6), and so does mathbridge. MathCAT writes the \
			 baseline indicator with no space.",
		),
		(
			"23-36",
			"A triple prime. The book writes three dot 3s (Rule 23.16), and so does mathbridge. MathCAT, given \
			 three <mo>′</mo> in the superscript, which is how mathbridge writes them, writes two dot 3s and a \
			 dot 4-6.",
		),
		(
			"24-22",
			"An absolute value and then the bar that means \"evaluated at\". The book puts a dot 5 between the two \
			 bars (Rule 24.1.i), and so does mathbridge. MathCAT does not.",
		),
		(
			"17-58",
			"A negated parallel sign. The book has a space on each side of it (Rule 21.13), and so does \
			 mathbridge. MathCAT has none.",
		),
		("21-19", SUCH_THAT),
		("21-20", EXACTLY_ONE),
		("21-38, the set", SUCH_THAT),
		("8-55", BLANK),
		("8-56", BLANK),
		("8-62", BLANK),
		(
			"11-8",
			"A question mark after an equals sign. The book writes the general omission symbol (Rule 11.1.1), and so \
			 does mathbridge. MathCAT does where something comes after the question mark, and here writes the mark \
			 of punctuation.",
		),
		("14-89", BLANK),
		("20-4", BLANK),
		("23-49", THEREFORE),
		("23-50", THEREFORE),
		("23-55", SUCH_THAT),
		("8-13", FULL_STOP),
		("8-31", PHRASE),
		(
			"10-20",
			"A letter that is a unit, after a square. The book and mathbridge write the English-letter indicator (Rule \
			 10.3). MathCAT writes none.",
		),
		("10-22", "The same, with an exponent on the unit."),
		("10-43", PHRASE),
		("14-75", PHRASE),
		("14-76", PHRASE),
		(
			"14-77",
			"The letters after a triangle in a subscript. The book and mathbridge write them side by side. MathCAT \
			 writes a comma after each, as it does for a list of subscripts.",
		),
		("14-107", PHRASE),
		(
			"17-17",
			"A capital letter in a circle. MathCAT writes the double capital indicator, `$c_$,,a]`; the book has one.",
		),
		("8-23", FULL_STOP),
		("8-59", "A percent sign after a long dash. MathCAT, given <mtext>___</mtext>, leaves out the dash."),
		("23-45", EXACTLY_ONE),
		("8-4", FULL_STOP),
		("3-28", QUOTATION),
		("6-41", QUOTATION),
		("8-5", QUOTATION),
		("8-20", QUOTATION),
		("8-25", QUOTATION),
		("8-26", QUOTATION),
		(
			"8-37",
			"A dash between numerals. The book writes a numeric indicator after it (Rule 3.3.2), and so does \
			 mathbridge. MathCAT, given <mtext>–</mtext>, does not.",
		),
		("8-11", FULL_STOP),
		("8-12", FULL_STOP),
		("8-65", FULL_STOP),
		("14-68", FULL_STOP),
		("3-102", FULL_STOP),
		("4-64", FULL_STOP),
		("6-9", FULL_STOP),
		("6-9", FULL_STOP),
		("9-7", FULL_STOP),
		("9-7", FULL_STOP),
		("25-72", FULL_STOP),
		("26-7", FULL_STOP),
		("26-7", FULL_STOP),
		("26-10", FULL_STOP),
		("26-10", FULL_STOP),
		("26-12", FULL_STOP),
		("26-12", FULL_STOP),
		("3-86", WORD_COMMA),
		("4-15", ONE_LETTER),
		("4-16", ONE_LETTER),
		("4-29", WORD_COMMA),
		("6-33", SUCH_THAT),
		("8-14", FULL_STOP),
		("8-28", ABBREVIATION_PERIOD),
		("8-30", WORD_COMMA),
		("10-9", ABBREVIATION_PERIOD),
		("10-18", UNIT_SPACE),
		("10-25", ABBREVIATION_PERIOD),
		("10-26", ABBREVIATION_PERIOD),
		("10-27", ONE_LETTER),
		("10-29", AFTER_ABBREVIATION),
		("10-31", WORD_COMMA),
		("10-32", ONE_LETTER),
		("10-34", WORD_COMMA),
		("10-37", ONE_LETTER),
		("10-42", AFTER_ABBREVIATION),
		("10-44", UNIT_SPACE),
		("10-45", ABBREVIATION_PERIOD),
		("10-46", UNIT_SPACE),
		("10-48", UNIT_SPACE),
		("10-54", ONE_LETTER),
		("10-55", ONE_LETTER),
		("10-57, the beginning", ONE_LETTER),
		("10-57, the end", ONE_LETTER),
		("19-3", WORD_COMMA),
		("20-5", UNIT_SPACE),
		("20-6", UNIT_SPACE),
		("21-37", SUCH_THAT),
		(
			"8-3",
			"A full stop after a modified expression. The book writes the punctuation indicator and dots 2-5-6, and so does mathbridge. MathCAT writes a decimal point.",
		),
		(
			"8-15",
			"A full stop after a modified expression. The book writes the punctuation indicator and dots 2-5-6, and so does mathbridge. MathCAT writes a decimal point.",
		),
		(
			"15-15",
			"A numeral as the subscript of a letter with a bar. The book writes the subscript indicator, and so does mathbridge. MathCAT leaves it out, as it would be without the bar.",
		),
		(
			"15-30",
			"A numeral as the subscript of a letter with a bar. The book writes the subscript indicator, and so does mathbridge. MathCAT leaves it out, as it would be without the bar.",
		),
		(
			"15-34",
			"Modifiers of a higher order. The book writes a directly-over or directly-under indicator more for each one farther out (Rule 15.3), and so does mathbridge. MathCAT writes the MathML as it is nested, as a modified expression in a modified expression.",
		),
		(
			"15-35",
			"Modifiers of a higher order. The book writes a directly-over or directly-under indicator more for each one farther out (Rule 15.3), and so does mathbridge. MathCAT writes the MathML as it is nested, as a modified expression in a modified expression.",
		),
		(
			"15-38",
			"Modifiers of a higher order. The book writes a directly-over or directly-under indicator more for each one farther out (Rule 15.3), and so does mathbridge. MathCAT writes the MathML as it is nested, as a modified expression in a modified expression.",
		),
		(
			"15-39",
			"More than one bar. The book writes them as one modifier (Rule 15.5), and so does mathbridge. MathCAT writes each as the MathML nests them.",
		),
		(
			"15-40",
			"More than one bar. The book writes them as one modifier (Rule 15.5), and so does mathbridge. MathCAT writes each as the MathML nests them.",
		),
		(
			"15-41",
			"More than one bar. The book writes them as one modifier (Rule 15.5), and so does mathbridge. MathCAT writes each as the MathML nests them.",
		),
		(
			"15-42",
			"More than one bar. The book writes them as one modifier (Rule 15.5), and so does mathbridge. MathCAT writes each as the MathML nests them.",
		),
		(
			"15-53",
			"A character that MathCAT has no braille for, at least in this version, and spells out by its code. mathbridge writes the sign the book has.",
		),
		(
			"15-54",
			"A character that MathCAT has no braille for, at least in this version, and spells out by its code. mathbridge writes the sign the book has.",
		),
		(
			"15-67",
			"A decimal whose first digit has a bar. The book writes the numeric indicator, and so does mathbridge. MathCAT, given the decimal point as an <mn> of its own, writes none.",
		),
		(
			"15-72",
			"A character that MathCAT has no braille for, at least in this version, and spells out by its code. mathbridge writes the sign the book has.",
		),
		(
			"15-80",
			"A character that MathCAT has no braille for, at least in this version, and spells out by its code. mathbridge writes the sign the book has.",
		),
		(
			"15-81",
			"A character that MathCAT has no braille for, at least in this version, and spells out by its code. mathbridge writes the sign the book has.",
		),
		(
			"18-4",
			"The upper and the lower limit. The book writes the bar before `lim` as part of the name (Rule 18.3), and so does mathbridge. MathCAT writes it as a modifier.",
		),
		(
			"18-5",
			"The upper and the lower limit. The book writes the bar before `lim` as part of the name (Rule 18.3), and so does mathbridge. MathCAT writes it as a modifier.",
		),
		(
			"23-18",
			"A bar over or under an integral sign. The book writes it before the sign, with no multipurpose indicator, and so does mathbridge. MathCAT writes an ordinary modifier.",
		),
		(
			"23-19",
			"A bar over or under an integral sign. The book writes it before the sign, with no multipurpose indicator, and so does mathbridge. MathCAT writes an ordinary modifier.",
		),
		(
			"14-27",
			"A left superscript that begins a superscript. The book states its level once, and so does mathbridge. \
			 MathCAT states the level of the superscript it is in first.",
		),
		("8-21", FULL_STOP),
		("8-35", WORD_COMMA),
		("10-23", ONE_LETTER),
		("10-56", ONE_LETTER),
		("8-19, the first two", QUOTATION),
		("8-22, the first", QUOTATION),
		("8-22, the second", QUOTATION),
		("17-52", OMITTED_SIGN),
		("17-60", OMITTED_SIGN),
		("20-13", OMITTED_SIGN),
		("24-23", OMITTED_SIGN),
		("24-24", OMITTED_SIGN),
		(r"\lozenge+☆+▭", "A sum that begins with a diamond. MathCAT writes a space after the diamond."),
		(r"\{x\mid x>0\}", SUCH_THAT),
		(r"\{x\in A\mid x\notin B\}", SUCH_THAT),
		(r"\exists!x", EXACTLY_ONE),
		(
			r"p\Longrightarrow q",
			"A long arrow. mathbridge writes the arrow of ordinary length: Rule 22.5.3 shows the length only \
			 where it means something. MathCAT writes a long shaft.",
		),
	];

	const WORD_COMMA: &str = "A comma after a word or an abbreviation. The book writes the literary comma (Rule 8.3.2), \
		 and so does mathbridge. MathCAT writes the comma of the Nemeth Code.";
	const ONE_LETTER: &str = "An abbreviation of one letter, or a letter after an abbreviation. The book writes the \
		 English-letter indicator (Rule 10.3), and so does mathbridge. MathCAT, given <mtext>, does not always.";
	const ABBREVIATION_PERIOD: &str = "The period of an abbreviation of one letter or of several with periods. The \
		 book has no punctuation indicator before it, and neither does mathbridge. MathCAT writes one.";
	const AFTER_ABBREVIATION: &str = "A numeral in the superscript of an abbreviation with a period, or at the start \
		 of a denominator. The book has no numeric indicator, and neither does mathbridge. MathCAT writes one.";
	const UNIT_SPACE: &str = "The space after an abbreviation and before a sign. The book has it (Rule 10.6.1), and no \
		 baseline indicator where there are scripts, and so does mathbridge. MathCAT leaves it out in some places.";
	const EXACTLY_ONE: &str = "\"There exists uniquely\". The book writes the exclamation point as a vertical bar \
	                           (Rule 23.17), and so does mathbridge. MathCAT writes a factorial sign.";

	const QUOTATION: &str = "Quotation marks, as <mo>“</mo> and <mo>”</mo>. mathbridge writes what the book does. \
	                        MathCAT differs in the indicators or the spaces beside them.";

	const FULL_STOP: &str = "A full stop, as <mo>.</mo>. mathbridge writes the punctuation indicator and the period, \
	                        as the book does. MathCAT writes a decimal point.";

	const BLANK: &str = "A blank to be filled in. The book writes the long dash for it (Rule 11.1.2), and so does \
	                     mathbridge. MathCAT, given <mtext>___</mtext>, which is how mathbridge writes it, leaves it \
	                     out.";

	const THEREFORE: &str = "A sign for \"since\" or \"therefore\". The book has a space after it (Rule 23.18), and so \
	                         does mathbridge. MathCAT has none.";

	const SUCH_THAT: &str = "A vertical bar that means \"such that\". The book puts a space on each side of it (Rules \
		 21.7 and 21.13), and so does mathbridge. MathCAT, given <mo>∣</mo>, writes none.";

	/// The same for UEB, with one reason for each group of expressions. One is a published example, the chemical equation. Most are judgements, which `docs/limitations.md` explains.
	const UEB_DIFFERENCES: &[(&str, &[&str])] = &[
		(
			"Binomial coefficients with more than one item in a part. mathbridge puts grouping indicators around the \
			 part, since the vertical juxtaposition indicator joins only the items beside it (GTM 14.3). MathCAT \
			 puts none.",
			&[r"\binom{n+k}{k}", r"\binom{g_j}{a_j}"],
		),
		(
			"A degree sign with nothing before it. mathbridge writes the degree sign, as RUEB 3.11.1 does for \
			 `°C`. The MathML has it as a script before the letter, and MathCAT writes a superscript ring.",
			&[r"{}^\circ C", r"{}^\circ F"],
		),
		(
			"Letters in a typeface. mathbridge writes a typeform symbol indicator before each letter; MathCAT \
			 writes one word indicator before both bold Greek letters (`^1.a.b`), which RUEB 9.3 allows too. \
			 For a script letter MathCAT writes `@22`, a cell more than the symbol indicator of RUEB 9.2. UEB \
			 has no indicator for double-struck or sans-serif letters: mathbridge writes the transcriber-defined \
			 ones of RUEB 9.5.1, and MathCAT writes the script indicator for the first and nothing for the second.",
			&[
				r"\boldsymbol{\alpha}\boldsymbol{\beta}",
				r"\mathcal{A}",
				r"\mathcal{a}",
				r"\mathbb{R}",
				r"\mathsf{H}",
				r"\mathsf{h}",
			],
		),
		(
			"The name `mod` before a numeral. mathbridge writes a space between them, as the example of GTM 3.1.1 has. \
			 MathCAT writes none, as after other function names.",
			&[r"1\equiv 5(\text{mod }4)"],
		),
		(
			"Quotation marks. mathbridge writes one cell, as RUEB 7.6.1 does, and two only where RUEB 7.6.7 and \
			 7.6.8 ask for them. MathCAT writes two. Some of these have an \
			 ellipsis or a full stop too.",
			&[
				r"“\square+\bigcirc=\triangle”",
				r"“.5\text{ oz.}”",
				"“-4”",
				"“x=y”",
				"“x”=“y”",
				r"“4.9”\ldots",
				"“+”",
				r"(“.8”).\ldots",
				r"3y,”\ldots",
				r"(\text{---}“.2”)\ldots",
				"“2.4”",
				r"“\sin”",
				r"“\cos”",
			],
		),
		(
			"An ellipsis. mathbridge spaces it, as RUEB 7.3.1 does where the spacing in print is unclear. MathCAT \
			 does not.",
			&[
				r"0.333\ldots 3\ldots",
				r"0.993939\ldots\times 10^{20-15}",
				r"s_1\ldots s_n",
				r"P_{s_1\ldots s_n}",
				r"P_1^{\alpha_1}\ldots P_r^{\alpha_r}",
			],
		),
		(
			"A comma in a script. mathbridge leaves out the space after it, as GTM 3.1.3 does with the spaces \
			 around signs of comparison there. MathCAT has the space.",
			&["x_{i,j,k}", "x_{(a,b)}", "x_{1,2}", "P_{n_{x,y}}", "x_{n-1,n-1}, x_{n-1,n}, x_{n,n-1}", "e^{x, y}, z"],
		),
		(
			"Primes with a script. mathbridge writes the prime straight after what it marks, as in GTM 11.5.1. \
			 MathCAT, given the prime in the superscript of the MathML, writes a superscript indicator before it.",
			&["x'_1", "{x'_a}^b", "x'_a", "x'^2", "x'_a^b", "x''_1^3", "x'_i"],
		),
		(
			"A triple prime. mathbridge counts two symbols that need grade 1 mode, a double prime and a prime. \
			 MathCAT counts one.",
			&["x'''"],
		),
		(
			"Scripts that are not simultaneous. mathbridge keeps the base together with grouping indicators. \
			 MathCAT writes them as if simultaneous.",
			&["{a_m}^n", "{x_1}^2"],
		),
		(
			"A left subscript that has a script of its own. mathbridge puts grouping indicators around it, as around \
			 one on the right. MathCAT puts none.",
			&["{}_{n^a}x", "{}_{x_y}n"],
		),
		(
			"An absolute value with a superscript. MathCAT puts grouping indicators around the base. mathbridge \
			 does not, since its two bars already enclose it.",
			&["|x|^2"],
		),
		(
			"The letters a and r side by side. MathCAT writes them as the contraction `ar`, which is also the \
			 closing grouping indicator.",
			&[r"a, ar, ar^2, \ldots"],
		),
		(
			"Capital letters side by side with a script on the last. mathbridge gives each its own capitals \
			 indicator, as in GTM 16.2. MathCAT writes a capitalised word indicator, and a \
			 passage indicator in the second of these, which GTM 1.7.9 prints the way mathbridge writes it.",
			&["Na_2CO_3", r"CH_4+4Cl_2\to CCl_4+4HCl"],
		),
		(
			"Function names in full. The 2025 revision of GTM 1.7 says that function names are not words, and \
			 mathbridge writes them without contractions: `sin`, `sinh`, `arctan`. MathCAT writes the \
			 contractions of GTM 9 (2014): `s9`, `s9h`, `>ctan`.",
			&[
				r"(\sin x, \cos x)",
				r"(\sin)",
				r"\arccos x",
				r"\arcsin x",
				r"\arctan x",
				r"\arg z",
				r"\cosh x",
				r"\coth x",
				r"\lim_{x\to0} \frac{\cos x}{\sin x-3}",
				r"\log\sin x",
				r"\sin 1",
				r"\sin \pi/3",
				r"\sin a\cos y",
				r"\sin x",
				r"\sin x+y",
				r"\sin x, \cos x",
				r"\sin(x)",
				r"\sin^2 2x",
				r"\sinh x",
				r"\sin|x|",
			],
		),
		(
			"A function name as a superscript. mathbridge writes it as several letters in grouping indicators. \
			 MathCAT writes the contraction for `sin` with none.",
			&[r"x^{\sin}y"],
		),
		(
			"A blank to be filled in. mathbridge writes one low line, whatever its length in print (RUEB 7.2.3). MathCAT, \
			 given <mtext>___</mtext>, writes three.",
			&[
				r"2\%+3\%=\_\_\_\%",
				r"3+7=\_\_\_",
				r"\_\_\_-5=3",
				r"(\_,4,6,8,\_)",
				r"12'=\_\_''",
				r"10^{3+\_}=10^5",
				r"10-\_\_=8",
			],
		),
		(
			"A question mark for something left out, at the beginning. mathbridge writes one grade 1 indicator, as RUEB \
			 7.5.3 does, and MathCAT two.",
			&["?+?=10"],
		),
		(
			"A negated parallel sign. mathbridge puts a space on each side of it, as of every sign of comparison (GTM \
			 3.1.3). MathCAT writes none.",
			&[r"AB\not\parallel CD"],
		),
		(
			"Double vertical bars. mathbridge writes both lines, as RUEB 15.1 does. MathCAT writes one.",
			&[r"\|x\|\|y\|"],
		),
		(
			"A shape at the end. mathbridge writes no terminator there, as before a space (GTM 14.1.1). MathCAT \
			 writes it. And MathCAT 0.7.8 has no braille for the filled circle.",
			&[r"\bigcirc", r"\square", "⬡", r"x^\square", r"\square+\triangle", "▲+■+●", "⬠+▱"],
		),
		(
			"A shape between two letters. mathbridge writes it unspaced, with its terminator, as GTM 3.6 does between \
			 two numerals. MathCAT writes a space after it.",
			&[r"x\square y", r"x\square y=y\square x", r"x\blacksquare y"],
		),
		(
			"A vertical bar that means \"such that\". mathbridge puts a space on each side of it, as GTM 11.5.6 does. \
			 MathCAT writes none.",
			&[
				r"\exists!_x\mid x=-x",
				r"\{x\mid |x|<10\}",
				r"\{x\mid 0\le x\le 1\}",
				r"\{x\mid x>0\}",
				r"\{x\in A\mid x\notin B\}",
			],
		),
		(
			"The negations of the subset signs. mathbridge writes the sign and then the indicator for a line through \
			 the item before it (GTM 12). MathCAT 0.7.8 has no braille for these characters, and writes their code \
			 points.",
			&[r"A\not\subset B", r"A\not\subseteq B"],
		),
		(
			"Capital letters in three sequences or more. MathCAT writes a capitals passage. mathbridge gives each \
			 letter its own indicator, as GTM 10 does in `A ∩ B ⊂ A ∪ B`.",
			&[r"A\cup(B\cap C)=(A\cup B)\cap(A\cup C)"],
		),
		(
			"Double arrows. mathbridge writes the double shaft with two cells, as the example in GTM 13.2 does. \
			 MathCAT writes one cell.",
			&[r"p\Rightarrow q", r"p\Leftarrow q", r"p\Leftrightarrow q"],
		),
		(
			"A long arrow. mathbridge writes the arrow of ordinary length. MathCAT 0.7.8 has no braille for this \
			 character, and writes its code point.",
			&[r"p\Longrightarrow q"],
		),
		(
			"A full stop. mathbridge leaves a space after it, as RUEB 7 does. MathCAT writes none.",
			&[
				r"\triangle ABC.\ldots",
				r"100\%.\ldots",
				r"a-b, c.\ldots",
				"27-3=y. y=24",
				r"x+y+\ldots.\ldots",
				r"\bar{x}.\ldots",
				r"i. \frac54",
				"a. 7.6",
				"b. .076",
				r"a. (3\times5)\times2=3\times(N\times2)",
				r"b. 3\times(5\times2)=(3\times5)\times N",
				"a. 5x-1=0",
				r"b. \frac5x-1=0",
			],
		),
		(
			"A colon. mathbridge leaves a space after it, as GTM 11.5.5 does, and takes a letter before it to be \
			 standing alone (RUEB 2.6.3). MathCAT does neither.",
			&[r"\{x: x>0\}", r"f\colon(x, y)"],
		),
		(
			"A ratio sign between letters. mathbridge writes a grade 1 indicator before it, as RUEB 2.6.3 asks. \
			 MathCAT writes none.",
			&["a+b:b::c+d:d"],
		),
		(
			"A bar under a letter. mathbridge writes no grade 1 indicator before it, as in GTM 15.6. MathCAT does.",
			&[
				r"\underline{p}",
				r"\underline{x}",
				r"\underline{x}+\underline{y}",
				r"\underline{x}y",
				r"x\underline{y}z",
			],
		),
		(
			"A prime after a bar. mathbridge takes the prime for a sign, which needs no grouping indicators before \
			 it. MathCAT, given it as a superscript, writes them.",
			&[r"\bar{x}'", r"\underline{x}'"],
		),
		(
			"Bars under and over one item. mathbridge puts grouping indicators around the item and the first (GTM \
			 12.2). MathCAT writes the indicators for directly below and directly above, each with a bar after it.",
			&[
				r"\overline{\underline{x+y}}",
				r"\overset{b=2}{\underset{a=3}{\overline{\underline{x+y}}}}",
				r"\overline{\overline{\underline{\underline{x}}}}",
				r"\overline{\underline{\underline{x}}}",
			],
		),
		(
			"The upper and the lower limit. mathbridge puts grouping indicators around the name for its bar, since a \
			 bar is over one symbol (GTM 12.1). MathCAT does not.",
			&[r"\varlimsup_{n\to\infty} f_n(x)", r"\varliminf_{n\to\infty} f_n(x)"],
		),
		(
			"Characters that MathCAT 0.7.8 has no braille for: three dots, a large union sign, the double and the \
			 triple integral sign, and a letter in a circle. It writes their code points.",
			&[r"\dddot{x}", r"\bigcup_{A\subset F}A", r"\iint\limits_Rf(x,y)dA", r"\iiint\limits_Rf(x,y,z)dV", "Ⓐ"],
		),
		(
			"Quantities with units. mathbridge spaces the signs of operation between them, as both examples in GTM 3.1.5 \
			 (2018) do. MathCAT does so with its UseSpacesAroundAllOperators option, which this comparison leaves off.",
			&[
				r"2\text{ ft}+4\text{ ft}=6\text{ ft}",
				r"57.2\text{ mm}\div10=.572\text{ cm}",
				r"10\text{ g}+10\text{ g}=20\text{ g}",
				r"1\text{ c.}+1\text{ c.}=2\text{ c.}",
				r"6\text{ yds}-2\text{ ft}",
				r"1\text{ yd}+2\text{ yd}=3\text{ yd}",
			],
		),
		(
			"An exponent on a unit. GTM 1.7.9 and 7.2 write it straight after the unit, and so does mathbridge. MathCAT \
			 puts grouping indicators around the unit, and the space inside them.",
			&[
				r"g=9.81\text{ ms}^{-2}",
				r"v_1=x\text{ ms}^{-1}",
				r"6\text{ m}^2",
				r"5\text{ ft}^2",
				r"(5\text{ m.})(5\text{ m.})=25\text{ m.}^2",
				r"9\text{ ft.}^2",
				r"(3\text{ yd})^2=9\text{ yd}^2",
				r"5\text{ ft}^2+4\text{ ft}^2+2\text{ ft}^2",
				r"3\text{ ft}^2+3\text{ ft}^2=6\text{ ft}^2",
			],
		),
		(
			"An ellipsis after a full stop, beside a word.",
			&[r"13_{\text{seven}}.\ldots", r"\overline{\text{velocity}}.\ldots"],
		),
		(
			"A word. mathbridge contracts only the words it has a form for, and spells the others out, with grade 1 \
			 indicators. MathCAT contracts more of them, as GTM 1.7.6 prefers.",
			&[
				r"\text{Sine }\theta=\frac{\text{opposite}}{\text{hypotenuse}}",
				r"\{x\mid x\text{ has the property }R\}",
				r"2\text{ mi.}/\text{min.}",
				r"6\text{ min.}/360\text{ sec.}",
				r"\frac{1\text{ hr}}{60\text{ min}}",
				r"\frac{1\text{ hr.}}{60\text{ min.}}",
				r"60\text{ s}/\text{min}",
				r"(\text{divisor})(\text{partial quotient})+(\text{remainder})=(\text{dividend})",
				r"e\times e=e\text{-squared}",
				r"\{\text{all }x\mid\text{each }x<6\}",
				r"\{\text{pennies}, \text{nickels}, \text{half-dollars}\}",
			],
		),
	];

	#[test]
	fn the_differences_are_the_recorded_ones() {
		let nemeth = rows(Notation::Nemeth);
		let ueb = rows(Notation::Ueb);
		// MathCAT installs a panic hook of its own that prints nothing. Put the default one back so that a failure here can be read.
		drop(std::panic::take_hook());
		let nemeth = nemeth.expect("MathCAT starts and every expression translates");
		let ueb = ueb.expect("MathCAT starts and every expression translates");
		let differing = |rows: &[Row]| -> Vec<&str> {
			// The sections of the UEB documents have several examples each.
			let name = |r: &Row| if r.id.is_empty() || r.code == Notation::Ueb { r.latex } else { r.id };
			rows.iter().filter(|r| !r.agree()).map(name).collect()
		};
		let known: Vec<&str> = NEMETH_DIFFERENCES.iter().map(|&(id, _)| id).collect();
		assert_eq!(differing(&nemeth), known);
		let mut known: Vec<&str> = UEB_DIFFERENCES.iter().flat_map(|&(_, latex)| latex).copied().collect();
		known.sort_unstable();
		let mut found = differing(&ueb);
		found.sort_unstable();
		assert_eq!(found, known);

		// The books outrank both programs. mathbridge's own tests hold it to them; this confirms the rows here are those same rows.
		for row in nemeth.iter().chain(&ueb) {
			if let Some(book) = &row.book {
				assert_eq!(&row.ours, book, "{} example {}", row.code, row.id);
			}
		}
	}
}
