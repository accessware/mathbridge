//! Matrices and other tables, read from each print notation and written in the others.

#[path = "support/checks.rs"]
mod checks;

use Notation::{AsciiMath, Latex, MathMl, Nemeth, Omml, Ueb, UnicodeMath};
use checks::check_everything;
use mathbridge::{
	Affinity, DiagnosticClass, DiagnosticCode, NodeKind, Notation, Options, parse, translate,
	tree::{Align, Column, TreeBuilder},
};

const PRINT: [Notation; 5] = [Latex, MathMl, AsciiMath, Omml, UnicodeMath];

fn options() -> Options {
	let mut options = Options::default();
	options.mathml.xmlns = false;
	options.omml.xmlns = false;
	options
}

/// What `input` is in LaTeX. It must be read and written with nothing to report.
fn latex(input: &str, from: Notation) -> String {
	check_everything(input, from, &options());
	let t = translate(input, from, Latex, &options());
	assert!(t.is_clean(), "{input}: {:?}", t.diagnostics().collect::<Vec<_>>());
	t.text().to_string()
}

/// Each of these is written in every print notation, and comes back from it as it was, with nothing reported.
#[test]
fn matrices_go_through_every_print_notation() {
	for text in [
		r"\begin{pmatrix}a&b\\c&d\end{pmatrix}",
		r"\begin{bmatrix}x\\y\\z\end{bmatrix}",
		r"\begin{pmatrix}x\\y\end{pmatrix}",
		r"\begin{pmatrix}1&2&3\end{pmatrix}",
		r"\begin{Bmatrix}a\\b\end{Bmatrix}",
		r"\det\begin{vmatrix}a&b\\c&d\end{vmatrix}=ad-bc",
		r"\begin{Vmatrix}\frac{1}{2}&\sqrt{x}\\0&x_1^2\end{Vmatrix}",
		r"A=\begin{pmatrix}1&2\\3&4\end{pmatrix}^T",
		r"\begin{pmatrix}(1,2)&b\\c,e&-d\end{pmatrix}",
		r"f(x)=\begin{cases}x^2&\text{if }x>0\\-x&\text{otherwise}\end{cases}",
		r"\begin{bmatrix}\begin{pmatrix}a&b\end{pmatrix}&c\\d&\begin{vmatrix}e\\f\end{vmatrix}\end{bmatrix}",
		r"\frac{\begin{pmatrix}a&b\end{pmatrix}}{2}",
		r"\sqrt{\begin{pmatrix}a\\b\end{pmatrix}}x^{\begin{bmatrix}a\\b\end{bmatrix}}",
	] {
		for through in PRINT {
			if through == AsciiMath && text.contains("Vmatrix") {
				// Its `norm` is for what is not a matrix, and a table in that is set at the left.
				assert_eq!(translate(text, Latex, through, &options()).text(), "norm({:[1/2,sqrt(x)],[0,x_1^2]:})");
				continue;
			}
			let there = translate(text, Latex, through, &options());
			assert!(there.is_clean(), "{text} in {through}: {:?}", there.diagnostics().collect::<Vec<_>>());
			assert_eq!(latex(there.text(), through), text, "through {through}, as {}", there.text());
		}
	}
}

/// How each notation writes the same two.
#[test]
fn how_tables_are_written() {
	let matrix = r"\begin{bmatrix}a&b\\c&d\end{bmatrix}";
	let cases = r"\begin{cases}a&x\\b&y\end{cases}";
	for (to, text, expected) in [
		(AsciiMath, matrix, "[[a,b],[c,d]]"),
		(AsciiMath, cases, "{[a,x],[b,y]:}"),
		(AsciiMath, r"\begin{matrix}a&b\end{matrix}", "{:[a,b]:}"),
		(AsciiMath, r"\begin{matrix}a&b\\c\end{matrix}", "{:[a,b],[c,]:}"),
		(
			AsciiMath,
			r"\frac{\begin{matrix}a\\b\end{matrix}}{\sqrt{\begin{matrix}c\\d\end{matrix}}}",
			"({:[a],[b]:})/sqrt({:[c],[d]:})",
		),
		(UnicodeMath, matrix, "[■(a&b@c&d)]"),
		(UnicodeMath, cases, "Ⓒ(a&x@b&y)"),
		(UnicodeMath, r"\begin{aligned}a&=b\\c&=d\end{aligned}", "█(a&=b@c&=d)"),
		(UnicodeMath, r"x^2\begin{matrix}a\end{matrix}", "x^2 ■(a)"),
		(
			MathMl,
			r"\begin{aligned}a&=b\end{aligned}",
			"<math><mtable columnalign=\"right left\"><mtr><mtd><mi>a</mi></mtd><mtd><mo>=</mo><mi>b</mi></mtd></mtr></mtable></math>",
		),
		(
			MathMl,
			r"\begin{array}{c|c}a&b\end{array}",
			"<math><mtable columnlines=\"solid\"><mtr><mtd><mi>a</mi></mtd><mtd><mi>b</mi></mtd></mtr></mtable></math>",
		),
		(
			Omml,
			r"\begin{aligned}a&=b\end{aligned}",
			"<m:oMath><m:eqArr><m:e><m:r><m:t>a&amp;=b</m:t></m:r></m:e></m:eqArr></m:oMath>",
		),
		(
			Omml,
			r"\begin{array}{lcc}a&b&c\end{array}",
			"<m:oMath><m:m><m:mPr><m:mcs>\
			 <m:mc><m:mcPr><m:count m:val=\"1\"/><m:mcJc m:val=\"left\"/></m:mcPr></m:mc>\
			 <m:mc><m:mcPr><m:count m:val=\"2\"/><m:mcJc m:val=\"center\"/></m:mcPr></m:mc>\
			 </m:mcs></m:mPr><m:mr><m:e><m:r><m:t>a</m:t></m:r></m:e><m:e><m:r><m:t>b</m:t></m:r></m:e>\
			 <m:e><m:r><m:t>c</m:t></m:r></m:e></m:mr></m:m></m:oMath>",
		),
	] {
		let t = translate(text, Latex, to, &options());
		assert_eq!(t.text(), expected, "{text}");
		assert!(t.is_clean(), "{text}: {:?}", t.diagnostics().collect::<Vec<_>>());
	}
}

/// The environments of `amsmath` and LaTeX, and what in them is only about the page.
#[test]
fn latex_environments() {
	for (input, expected) in [
		(r"\begin{align*}a&=b\\[2pt]c&=d\\\end{align*}", r"\begin{aligned}a&=b\\c&=d\end{aligned}"),
		(r"\begin{align}a&=b\nonumber\\*c&=d\label{x}\end{align}", r"\begin{aligned}a&=b\\c&=d\end{aligned}"),
		(r"\begin{eqnarray}a&=&b\end{eqnarray}", r"\begin{array}{rcl}a&=&b\end{array}"),
		(r"\begin{gathered}a\\b\end{gathered}", r"\begin{matrix}a\\b\end{matrix}"),
		(r"\begin{smallmatrix}a&b\end{smallmatrix}", r"\begin{matrix}a&b\end{matrix}"),
		(r"\begin{array}{cc}a&b\end{array}", r"\begin{matrix}a&b\end{matrix}"),
		(r"\begin{array}[t]{*{2}{c}@{}r}1&2&3\end{array}", r"\begin{array}{ccr}1&2&3\end{array}"),
		(r"\begin{array}{c | l}1&2\end{array}", r"\begin{array}{c|l}1&2\end{array}"),
		(r"\left(\begin{matrix}a\\b\end{matrix}\right)", r"\begin{pmatrix}a\\b\end{pmatrix}"),
		(r"\left\{\begin{array}{ll}a&b\end{array}\right.", r"\begin{cases}a&b\end{cases}"),
		(
			r"\left[\begin{array}{cc|c}1&2&3\\4&5&6\end{array}\right]",
			r"\left[\begin{array}{cc|c}1&2&3\\4&5&6\end{array}\right]",
		),
		(r"\begin{matrix}a\\ [b]\end{matrix}", r"\begin{matrix}a\\{}[b]\end{matrix}"),
		(r"\begin{matrix}a\\\\\end{matrix}", r"\begin{matrix}a\\\\\end{matrix}"),
		(r"\begin{matrix}\{a&b\}\end{matrix}", r"\begin{matrix}\{a&b\}\end{matrix}"),
	] {
		if input.contains(r"\{a&") {
			// A bracket that a cell leaves open is closed by nothing in the next.
			assert!(!translate(input, Latex, Latex, &options()).is_clean(), "{input}");
			continue;
		}
		assert_eq!(latex(input, Latex), expected, "{input}");
	}
	// More columns than `matrix` has without being told.
	let wide = format!(r"\begin{{array}}{{{}}}{}\end{{array}}", "c".repeat(11), ["a"; 11].join("&"));
	assert_eq!(latex(&wide, Latex), wide);
}

/// What the tree has nothing for is reported, and the cells are read all the same.
#[test]
fn what_is_lost_from_a_table_is_reported() {
	for (input, from, expected) in [
		(r"\begin{array}{|c|c|}a&b\end{array}", Latex, r"\begin{array}{c|c}a&b\end{array}"),
		(r"\begin{matrix}\hline a\end{matrix}", Latex, r"\begin{matrix}\hline a\end{matrix}"),
		(
			"<math><mtable><mtr><mtd columnspan=\"2\"><mi>a</mi></mtd></mtr></mtable></math>",
			MathMl,
			r"\begin{matrix}a\end{matrix}",
		),
	] {
		let t = translate(input, from, Latex, &options());
		assert_eq!(t.text(), expected, "{input}");
		assert!(t.parsed().has(DiagnosticClass::Unsupported), "{input}");
		check_everything(input, from, &options());
	}
	// A line between columns, in the notations that have none.
	for to in [Omml, UnicodeMath] {
		let t = translate(r"\begin{array}{c|c}a&b\end{array}", Latex, to, &options());
		assert!(t.rendered().diagnostics.iter().any(|d| d.code == DiagnosticCode::NotRepresentable), "{to}");
	}
}

/// Braille has no layout for a table here yet. All of it is left out, delimiters too, and that is said once.
#[test]
fn a_table_is_left_out_of_braille() {
	for to in [Nemeth, Ueb] {
		let t = translate(r"x=\begin{pmatrix}a&b\\c&d\end{pmatrix}", Latex, to, &options());
		let without = translate("x=", Latex, to, &options());
		assert_eq!(t.text().trim_end(), without.text().trim_end());
		let codes: Vec<_> = t.rendered().diagnostics.iter().map(|d| d.code).collect();
		assert_eq!(codes, [DiagnosticCode::NotRepresentable]);
	}
}

/// What other programs write.
#[test]
fn tables_from_elsewhere() {
	let run = |text: &str| format!("<m:r><m:t>{text}</m:t></m:r>");
	let word = |inside: &str| format!("<m:oMath>{inside}</m:oMath>");
	let brace = r#"<m:d><m:dPr><m:begChr m:val="{"/><m:endChr m:val=""/></m:dPr><m:e>"#;
	for (input, from, expected) in [
		// Word's own cases.
		(
			word(&format!(
				"{brace}<m:eqArr><m:e>{}</m:e><m:e>{}</m:e></m:eqArr></m:e></m:d>",
				run("a,&amp;b"),
				run("c,&amp;d")
			)),
			Omml,
			r"\left\{\begin{aligned}a,&b\\c,&d\end{aligned}\right.",
		),
		// One with no properties, and a cell to be filled in.
		(
			word(&format!("<m:m><m:mr><m:e>{}</m:e><m:e/></m:mr></m:m>", run("1"))),
			Omml,
			r"\begin{matrix}1&\end{matrix}",
		),
		("{█(a&=b@c&=d)┤".to_string(), UnicodeMath, r"\left\{\begin{aligned}a&=b\\c&=d\end{aligned}\right."),
		(r"\pmatrix(a&b@c&d)".to_string(), UnicodeMath, r"\begin{pmatrix}a&b\\c&d\end{pmatrix}"),
		(r"\bmatrix(a&b)".to_string(), UnicodeMath, r"\begin{bmatrix}a&b\end{bmatrix}"),
		(r"\cases(a&b@c&d)+1".to_string(), UnicodeMath, r"\begin{cases}a&b\\c&d\end{cases}+1"),
		("⒱(a&b@c&d)".to_string(), UnicodeMath, r"\begin{vmatrix}a&b\\c&d\end{vmatrix}"),
		("√(3&x)+■(√(3&y)&b)".to_string(), UnicodeMath, r"\sqrt[3]{x}+\begin{matrix}\sqrt[3]{y}&b\end{matrix}"),
		// A brace with nothing to close it, as MathML has cases.
		(
			"<math><mrow><mo>{</mo><mtable columnalign=\"left\"><mtr><mtd><mi>a</mi></mtd></mtr>\
			 <mtr><mtd><mi>b</mi></mtd></mtr></mtable></mrow><mo>+</mo><mi>c</mi></math>"
				.to_string(),
			MathMl,
			r"\begin{cases}a\\b\end{cases}+c",
		),
		// The last value is for all the columns that follow, and a cell can have its own.
		(
			"<math><mtable columnalign=\"right left\"><mtr><mtd><mi>a</mi></mtd><mtd><mi>b</mi></mtd>\
			 <mtd columnalign=\"center\"><mi>c</mi></mtd></mtr></mtable></math>"
				.to_string(),
			MathMl,
			r"\begin{array}{rlc}a&b&c\end{array}",
		),
	] {
		assert_eq!(latex(&input, from), expected, "{input}");
	}
}

/// A table that is being typed has what there is of it so far, and says what is missing.
#[test]
fn unfinished_tables() {
	for (input, from) in [
		(r"\begin{pmatrix}a&b\\c", Latex),
		(r"\frac{\begin{matrix}a&b", Latex),
		("<math><mtable><mtr><mtd><mi>a</mi>", MathMl),
		("<m:oMath><m:m><m:mr><m:e><m:r><m:t>a", Omml),
		("⒨(a&b@c", UnicodeMath),
		("x+■(a", UnicodeMath),
	] {
		check_everything(input, from, &options());
		let parsed = parse(input, from, &options());
		assert!(parsed.has(DiagnosticClass::Incomplete), "{input}");
		assert!(parsed.tree().to_string().contains("(table "), "{input}: {}", parsed.tree());
	}
	// A cell ends where what is open in it cannot go on.
	let t = translate(r"\begin{matrix}(a&b\\c&d\end{matrix}", Latex, Latex, &options());
	assert!(t.parsed().has(DiagnosticClass::Incomplete) || t.parsed().has(DiagnosticClass::Malformed));
	let mut cells = 0;
	t.parsed().tree().walk(&mut |node| {
		if let NodeKind::Table { rows, .. } = &node.kind {
			cells = rows.iter().map(Vec::len).sum();
		}
	});
	assert_eq!(cells, 4);
}

/// A place in a cell is a place in the same cell of the translation, and a place at a separator is at the separator.
#[test]
fn places_in_a_table() {
	let input = r"\begin{pmatrix}a&b\\c&d\end{pmatrix}";
	for (to, sign) in [(AsciiMath, "d"), (UnicodeMath, "d"), (MathMl, "d</mi>")] {
		let t = translate(input, Latex, to, &options());
		let at = input.find(r"d\end").unwrap();
		let there = t.to_target(at, Affinity::After).unwrap().offset;
		assert!(t.text()[there..].starts_with(sign), "{to}: {} at {there}", t.text());
	}
	let t = translate(input, Latex, UnicodeMath, &options());
	let there = t.to_target(input.find(r"\\").unwrap(), Affinity::After).unwrap().offset;
	assert!(t.text()[there..].starts_with('@'), "{} at {there}", t.text());
}

/// Tables that are built and not read.
#[test]
fn built_tables() {
	let mut b = TreeBuilder::new();
	let rows = vec![vec![vec![b.number("1")], vec![b.number("2")]], vec![vec![b.number("3")]]];
	let table = b.table(rows, &[Column::new(Align::Right).with_rule(), Column::new(Align::Left)]);
	let tree = b.row(vec![table]);
	assert!(tree.check_invariants().is_ok());
	let written = mathbridge::render(&tree, Latex, &options());
	assert_eq!(written.text(), r"\begin{array}{r|l}1&2\\3\end{array}");
	assert!(written.diagnostics.is_empty());
}
