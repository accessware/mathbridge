//! Matrices and other tables, read from each print notation and written in the others.

#[path = "support/checks.rs"]
mod checks;

use Notation::{AsciiMath, Latex, MathMl, Nemeth, Omml, Ueb, UnicodeMath};
use checks::check_everything;
use mathbridge::{
	Affinity, DiagnosticClass, DiagnosticCode, NodeKind, Notation, Options, Span, Tables,
	braille::BrailleEncoding,
	parse, translate,
	tree::{Align, Column, TreeBuilder},
};

const PRINT: [Notation; 5] = [Latex, MathMl, AsciiMath, Omml, UnicodeMath];

fn options() -> Options {
	let mut options = Options::default();
	options.mathml.xmlns = false;
	options.omml.xmlns = false;
	(options.nemeth.output, options.ueb.output) = (BrailleEncoding::Ascii, BrailleEncoding::Ascii);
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

/// All of a table is left out of braille if that is asked for, delimiters too, and that is said once.
#[test]
fn a_table_is_left_out_of_braille() {
	let mut options = options();
	(options.nemeth.tables, options.ueb.tables) = (Tables::LeaveOut, Tables::LeaveOut);
	for to in [Nemeth, Ueb] {
		let t = translate(r"x=\begin{pmatrix}a&b\\c&d\end{pmatrix}", Latex, to, &options);
		let without = translate("x=", Latex, to, &options);
		assert_eq!(t.text().trim_end(), without.text().trim_end());
		let codes: Vec<_> = t.rendered().diagnostics.iter().map(|d| d.code).collect();
		assert_eq!(codes, [DiagnosticCode::NotRepresentable]);
	}
}

/// Nemeth in ASCII braille, as lines.
fn nemeth(latex: &str) -> String {
	let t = translate(latex, Latex, Nemeth, &options());
	assert!(t.is_clean(), "{latex}: {:?} {:?}", t.text(), t.diagnostics().collect::<Vec<_>>());
	t.text().to_string()
}

/// Rules 19.6, 25.8, and 25.10, with examples of the project's own. Each is read back as what it was written from, unless another is given.
#[test]
fn how_nemeth_lays_tables_out() {
	let cases: &[(&str, &[&str], Option<&str>)] = &[
		// What is beside a matrix goes on its first line, and every row has the enlarged signs.
		(r"A=\begin{pmatrix}1&-2\\30&4\end{pmatrix}", &[",a .k ,(#1  -#2,)", "      ,(#30 #4 ,)"], None),
		(
			r"\begin{bmatrix}a&b\\c&d\end{bmatrix}\begin{bmatrix}x\\y\end{bmatrix}=\begin{bmatrix}ax+by\\cx+dy\end{bmatrix}.",
			&["@,(a b@,)@,(x@,) .k @,(ax+by@,)_4", "@,(c d@,)@,(y@,)    @,(cx+dy@,)"],
			None,
		),
		// Matrices of unlike heights.
		(
			r"\begin{pmatrix}a\\b\end{pmatrix}\cdot\begin{pmatrix}a&b\\c&d\\e&f\end{pmatrix}x",
			&[",(a,)*,(a b,)x", ",(b,) ,(c d,)", "      ,(e f,)"],
			None,
		),
		// The bar that closes one determinant and the one that opens the next are not a double bar.
		(
			r"\begin{vmatrix}a&b\\c&d\end{vmatrix}\begin{vmatrix}1&2\\3&4\end{vmatrix}",
			&[r",\a b,\,\#1 #2,\", r",\c d,\,\#3 #4,\"],
			None,
		),
		(r"\begin{Vmatrix}1&0\\0&1\end{Vmatrix}=I", &[r",\,\#1 #0,\,\ .k ,i", r",\,\#0 #1,\,\"], None),
		// The level indicator of the exponent is on the first line.
		(r"\begin{pmatrix}1&2\\3&4\end{pmatrix}^{-1}+1", &[",(#1 #2,)^-1\"+1", ",(#3 #4,)"], None),
		// A space that belongs to a function name or a sign of comparison does not divide two columns, though there is one under it.
		(r"\begin{pmatrix}\sin x\\\sin y\end{pmatrix}", &[",(sin x,)", ",(sin y,)"], None),
		(r"\begin{pmatrix}\sin x&0\\-1&0\end{pmatrix}", &[",(sin x #0,)", ",(-#1   #0,)"], None),
		(r"\begin{pmatrix}x=1&2\\a&b\end{pmatrix}", &[",(x .k #1 #2,)", ",(a       b ,)"], None),
		// Rule 25.8.4.
		(
			r"\left[\begin{array}{cc|c}2&-3&10\\2&2&5\end{array}\right]",
			&[r"@,(#2 -#3 \ #10@,)", r"@,(#2 #2  \ #5 @,)"],
			None,
		),
		// Rule 25.8.3.d.
		(r"\begin{pmatrix}a&\\&d\end{pmatrix}", &[",(a  --,)", ",(-- d ,)"], None),
		// One row, and one entry.
		(r"\begin{pmatrix}-1&x^2&a_1\end{pmatrix}", &["(-#1 x^2 a1)"], None),
		(r"\begin{bmatrix}1&2\end{bmatrix}^T", &["@(#1 #2@)^,t"], None),
		// The same between signs of ordinary size would be one entry, or the spaces in it would say something else.
		(r"\begin{pmatrix}x\end{pmatrix}", &[",(x,)"], None),
		(r"\begin{pmatrix}a&&b\end{pmatrix}", &[",(a -- b,)"], None),
		(r"\begin{pmatrix}a&b=c\end{pmatrix}", &[",(a b .k c,)"], None),
		// A letter with a subscript is not a word with a comma after it.
		(r"\begin{pmatrix}a_1&b_1\\a_2&b_2\end{pmatrix}", &[",(a1 b1,)", ",(a2 b2,)"], None),
		// An entry that ends in a superscript or a subscript has the baseline indicator before the closing sign.
		(r"\begin{pmatrix}1&x^2\\0&a_n\end{pmatrix}", &[",(#1 x^2\",)", ",(#0 a;n\",)"], None),
		(r"\begin{pmatrix}x^2\\1+x\\y^2\end{pmatrix}", &[",(x^2 ,)", ",(#1+x,)", ",(y^2 ,)"], None),
		// The lines of a definition by cases are written as they are read, unless nothing would show where the condition begins.
		(
			r"f(x)=\begin{cases}x^2&\text{if }x>0\\0&\text{otherwise}\end{cases}",
			&["f(x) .k .,(x^2 if x .1 #0", "        .,(0 otherwise"],
			Some(r"f(x)=\begin{cases}x^2\text{ if }x>0\\0\text{ otherwise}\end{cases}"),
		),
		(r"|x|=\begin{cases}-x&x<0\\x&x\ge0\end{cases}", &[r#"\x\ .k .,(-x x "k #0"#, r"       .,(x  x .1: #0"], None),
		// Equations with their signs lined up.
		(
			r"\left\{\begin{aligned}x+y&=2\\x-y&=0\end{aligned}\right.",
			&[".,(x+y .k #2", ".,(x-y .k #0"],
			Some(r"\begin{cases}x+y=2\\x-y=0\end{cases}"),
		),
		// A system of equations is not a matrix, and the numeral after its opening sign has no numeric indicator (Rule 25.10).
		(r"\begin{Bmatrix}2x+y=5\\x-3y=-1\end{Bmatrix}", &[".,(2x+y .k #5 .,)", ".,(x-3y .k -#1.,)"], None),
		// Cases beside another sign than a brace.
		(
			r"y=\left[\begin{array}{l}0\\x,\text{ if }x>1\end{array}\right.",
			&["y .k @,(0", "     @,(x, if x .1 #1"],
			None,
		),
	];
	for (latex, lines, back) in cases {
		let braille = nemeth(latex);
		assert_eq!(braille.lines().collect::<Vec<_>>(), *lines, "{latex}");
		for ending in ["\n", "\r\n"] {
			let read = translate(&braille.replace('\n', ending), Nemeth, Latex, &options());
			assert_eq!(read.text(), back.unwrap_or(latex), "{braille}");
			assert!(read.is_clean(), "{braille}: {:?}", read.diagnostics().collect::<Vec<_>>());
		}
	}
}

/// Braille that people write otherwise than this crate does.
#[test]
fn nemeth_tables_from_elsewhere() {
	let read = |lines: &[&str]| {
		let t = translate(&lines.join("\n"), Nemeth, Latex, &options());
		(t.text().to_string(), t.parsed().diagnostics.iter().map(|d| d.code).collect::<Vec<_>>())
	};
	let matrix = r"\begin{pmatrix}1&2\\3&4\end{pmatrix}";
	assert_eq!(read(&[",(#1 #2,)", ",(#3 #4,)"]), (matrix.to_string(), vec![]));
	// Blank cells at the ends of the lines, and more of them between the columns.
	assert_eq!(read(&["  ,(#1   #2 ,)  ", "  ,(#3   #4 ,)   "]), (matrix.to_string(), vec![]));
	// The second row not under the first.
	let askew = read(&["x+,(#1 #2,)", ",(#3 #4,)"]);
	assert_eq!(askew, (format!("x+{matrix}"), vec![DiagnosticCode::UnexpectedToken]));
	// What is beside the matrix, in the middle of it, as print has it.
	let beside = read(&["    ,(#1 #2,)", "x + ,(#3 #4,)"]);
	assert!(beside.0.starts_with(matrix) && beside.0.contains('x'), "{}", beside.0);
	assert!(beside.1.contains(&DiagnosticCode::UnexpectedToken), "{:?}", beside.1);
	// A long expression that goes on below the matrix.
	assert_eq!(read(&["x .k ,(#1 #2,)", "     ,(#3 #4,)", "+y"]).0, format!("x={matrix}+y"));
	// Blank cells that line up the signs, and a 8 after them.
	let system = (r"\begin{cases}3x-8y=1\\x+12y=-7\end{cases}".to_string(), vec![]);
	assert_eq!(read(&[".,(3x- 8y .k #1", ".,( x+12y .k -#7"]), system);
	assert_eq!(read(&[".,(#3x- 8y .k #1", ".,( x+12y .k -#7"]), system);
	// A row of dots in place of rows, and a line that carries on the entries above it.
	let dots = read(&[",(a11 b ,)", ",(''''''',)", ",(c   d ,)"]);
	assert_eq!(
		dots,
		(r"\begin{pmatrix}a_{11}&b\\\ldots\\c&d\end{pmatrix}".to_string(), vec![DiagnosticCode::UnsupportedConstruct])
	);
	let carried = read(&[",(a x+y,)", ",(    +z,)"]);
	assert_eq!(carried.1, [DiagnosticCode::UnsupportedConstruct]);
	// A space that is between two entries in one row, and belongs to a function name in another.
	assert!(read(&[",(sin x,)", ",(a   b,)"]).1.contains(&DiagnosticCode::AmbiguousSymbol));
	// Spaces around signs, as print may have them, do not make a matrix.
	assert_eq!(read(&["(x + y)"]).0, "(x+y)");
	assert_eq!(read(&["(x y"]).0, "(xy");
	// A comma straight before a bracket, which is not an enlarged one.
	assert_eq!(read(&["f(x,(y))"]).0, "f(x,(y))");
}

/// GTM 15, with examples of the project's own.
#[test]
fn how_ueb_lays_tables_out() {
	let cases: &[(&str, &[&str], Option<&str>)] = &[
		// GTM 15.2: minus signs stand out at the left of a column.
		(r"A=\begin{pmatrix}1&-2\\30&4\end{pmatrix}", &[r#",a "7 ,"<#a  "-#b,">"#, r#"      ,"<#cj   #d,">"#], None),
		(r"\begin{bmatrix}-1\\20\end{bmatrix}", &[r#",.<"-#a ,.>"#, ",.<  #bj,.>"], None),
		// A passage ends after the last of what is in it: on the first line if anything follows the last table there, and otherwise on the last line.
		(r"\begin{vmatrix}a&b\\c&d\end{vmatrix}=ad-bc", &[r#";;;,_\a b,_\ "7 ad"-bc;'"#, r"   ,_\c d,_\"], None),
		(
			r"\begin{vmatrix}a&b\\c&d\end{vmatrix}\begin{vmatrix}1&2\\3&4\end{vmatrix}",
			&[r";;;,_\a b,_\,_\#a #b,_\", r"   ,_\c d,_\,_\#c #d,_\;'"],
			None,
		),
		(
			r"\begin{pmatrix}a\\b\\c\end{pmatrix}\begin{pmatrix}x&y\end{pmatrix}",
			&[r#";;;,"<a,">"<x y">;'"#, r#"   ,"<b,">"#, r#"   ,"<c,">"#],
			None,
		),
		(r"\begin{Vmatrix}1&0\\0&1\end{Vmatrix}=I", &[r#",_\,_\#a #j,_\,_\ "7 ,i"#, r",_\,_\#j #a,_\,_\"], None),
		// The spaces in a row end grade 1 mode, which begins again at what needs it.
		(r"\begin{pmatrix}1&2\\3&4\end{pmatrix}^{-1}", &[r#","<#a #b,">;;9<"-#a>"#, r#","<#c #d,">"#], None),
		// So do those in a matrix, for what a numeral before it began.
		(r"2\begin{pmatrix}1\\3\end{pmatrix}x^4", &[r#"#b,"<#a,">x;9#d"#, r#"  ,"<#c,">"#], None),
		// GTM 15.4: nothing is written for an empty entry.
		(
			r"\begin{pmatrix}1&\\&2\end{pmatrix}",
			&[r#","<#a   ,">"#, r#","<   #b,">"#],
			Some(r"\begin{pmatrix}1\\&2\end{pmatrix}"),
		),
		// The space between a letter and a function name can as well be between two entries.
		(
			r"\begin{pmatrix}\cos x&-\sin x\\\sin x&\cos x\end{pmatrix}",
			&[r#";;;,"<cos x "-sin x,">"#, r#"   ,"<sin x   cos x,">;'"#],
			None,
		),
		(r"\begin{pmatrix}x=1&2\\5&6\end{pmatrix}", &[r#","<;x "7 #a #b,">"#, r#","<#e       #f,">"#], None),
		// One row, and one entry.
		(r"\begin{pmatrix}1&-2&3\end{pmatrix}", &[r#""<#a "-#b #c">"#], None),
		(r"\begin{pmatrix}1\end{pmatrix}", &[r#","<#a,">"#], None),
		// A numeral and a letter that could be a word, or a unit.
		(r"\begin{pmatrix}1&a\end{pmatrix}", &[r#","<#a a,">"#], None),
		// GTM 15.7.
		(
			r"f(x)=\begin{cases}x^2&\text{if }x>0\\0&\text{otherwise}\end{cases}",
			&[r#"f"<x"> "7 ,_<x;9#b if ;x @> #j"#, "          ,_<#j o!rwise"],
			Some(r"f(x)=\begin{cases}x^2\text{ if }x>0\\0\text{ otherwise}\end{cases}"),
		),
		(
			r"\left\{\begin{aligned}x+y&=2\\x-y&=0\end{aligned}\right.",
			&[r#",_<x"6y "7 #b"#, r#",_<x"-y "7 #j"#],
			Some(r"\begin{cases}x+y=2\\x-y=0\end{cases}"),
		),
	];
	for (latex, lines, back) in cases {
		let t = translate(latex, Latex, Ueb, &options());
		assert!(t.is_clean(), "{latex}: {:?} {:?}", t.text(), t.diagnostics().collect::<Vec<_>>());
		assert_eq!(t.text().lines().collect::<Vec<_>>(), *lines, "{latex}");
		for ending in ["\n", "\r\n"] {
			let read = translate(&t.text().replace('\n', ending), Ueb, Latex, &options());
			assert_eq!(read.text(), back.unwrap_or(latex), "{}", t.text());
			assert!(read.is_clean(), "{}: {:?}", t.text(), read.diagnostics().collect::<Vec<_>>());
		}
	}
	// The rules do not say how the line of an augmented matrix is written.
	let t = translate(r"\left[\begin{array}{c|c}1&2\\3&4\end{array}\right]", Latex, Ueb, &options());
	assert_eq!(t.text(), ",.<#a #b,.>\n,.<#c #d,.>");
	assert_eq!(t.rendered().diagnostics.iter().map(|d| d.code).collect::<Vec<_>>(), [DiagnosticCode::NotRepresentable]);
}

/// Braille that people write otherwise than this crate does.
#[test]
fn ueb_tables_from_elsewhere() {
	let read = |lines: &[&str]| {
		let t = translate(&lines.join("\n"), Ueb, Latex, &options());
		(t.text().to_string(), t.parsed().diagnostics.iter().map(|d| d.code).collect::<Vec<_>>())
	};
	// Closing bars of ordinary size, as in GTM 15.3.
	let bars = (r"\begin{vmatrix}1&2\\3&4\end{vmatrix}=-2".to_string(), vec![]);
	assert_eq!(read(&[r#",_\#a #b_\ "7 "-#b"#, r",_\#c #d_\"]), bars);
	// A full stop after a definition by cases stands in its first row, and a passage goes on to the end of the last.
	let latex = r"f(x)=\begin{cases}x\text{ if }x>0\\-x\text{ if }x<0\end{cases}.";
	let t = translate(latex, Latex, Ueb, &options());
	let lines = [r#";;;f"<x"> "7 ,_<x if x @> #j4"#, r#"             ,_<"-x if x @< #j;'"#];
	assert_eq!(t.text().lines().collect::<Vec<_>>(), lines);
	assert_eq!(read(&lines), (latex.to_string(), vec![DiagnosticCode::AmbiguousSymbol]));
	let t = translate(latex, Latex, Nemeth, &options());
	let lines = ["f(x) .k .,(x if x .1 #0_4", r#"        .,(-x if x "k #0"#];
	assert_eq!(t.text().lines().collect::<Vec<_>>(), lines);
	assert_eq!(translate(t.text(), Nemeth, Latex, &options()).text(), latex);
	assert!(t.is_clean(), "{:?}", t.diagnostics().collect::<Vec<_>>());
	// Blank cells that line up the signs of a system, as in GTM 15.7.
	let system = (r"\begin{cases}5x+6y=7\\x+8y=-9\end{cases}".to_string(), vec![]);
	assert_eq!(read(&[r#",_<#ex"6#fy "7   #g"#, r#",_<  x"6#hy "7 "-#i"#]), system);
	// The passage ended after the matrix though more comes on its first line, and the other way about.
	let first = read(&[r#";;;,"<a b,"> "7 ,m;'"#, r#"   ,"<c d,">"#]);
	assert_eq!(first, (r"\begin{pmatrix}a&b\\c&d\end{pmatrix}=M".to_string(), vec![]));
	assert_eq!(read(&[r#";;;,"<a b,"> "7 ,m"#, r#"   ,"<c d,">;'"#]), first);
	// Something else beside the last row.
	let beside = read(&[r#","<#a,">"#, r#","<#b,"> "7 ,m"#]);
	assert!(beside.1.contains(&DiagnosticCode::UnexpectedToken), "{beside:?}");
	// Spaces around a sign do not make a matrix.
	assert_eq!(read(&[r#""<x "6 #a">"#]).0, "(x+1)");
	// Nor do those around dots, whatever is on them.
	assert_eq!(read(&[r#""<#a 4447 #c">"#]).0, r"(1\ldots'3)");
}

/// A table goes where its lines have somewhere to be. Elsewhere it is left out, and that is said.
#[test]
fn where_braille_has_no_lines() {
	for (latex, to) in [
		r"\frac{\begin{pmatrix}1\\2\end{pmatrix}}{2}",
		r"x^{\begin{pmatrix}1\\2\end{pmatrix}}",
		r"\sqrt{\begin{pmatrix}1\\2\end{pmatrix}}",
		r"\begin{pmatrix}\begin{pmatrix}1\\2\end{pmatrix}&3\end{pmatrix}",
		r"\begin{matrix}1\\2\end{matrix}",
	]
	.into_iter()
	.flat_map(|latex| [(latex, Nemeth), (latex, Ueb)])
	{
		let t = translate(latex, Latex, to, &options());
		let codes: Vec<_> = t.rendered().diagnostics.iter().map(|d| d.code).collect();
		assert_eq!(codes, [DiagnosticCode::NotRepresentable], "{latex}: {}", t.text());
		assert!(!t.text().contains('\n'));
	}
	// Nor is braille made that is almost all blank cells.
	let long = format!(r"{}\begin{{pmatrix}}{}\end{{pmatrix}}", "x+".repeat(20_000), r"a\\".repeat(2_000));
	for to in [Nemeth, Ueb] {
		let t = translate(&long, Latex, to, &options());
		assert!(t.text().len() < 4 * long.len());
		assert!(t.rendered().diagnostics.iter().any(|d| d.code == DiagnosticCode::NotRepresentable));
	}
}

/// Two matrices side by side take turns on the lines. What is selected in print is found in all of its pieces.
#[test]
fn places_in_nemeth_tables() {
	let source = r"\begin{pmatrix}a\\b\end{pmatrix}\begin{pmatrix}c\\d\end{pmatrix}";
	let t = translate(source, Latex, Nemeth, &options());
	assert_eq!(t.text(), ",(a,),(c,)\n,(b,),(d,)");
	for letter in ["a", "b", "c", "d"] {
		let at = |text: &str| {
			let start = (0..text.len()).find(|&i| {
				let alone =
					|i: Option<usize>| !i.and_then(|i| text.as_bytes().get(i)).is_some_and(u8::is_ascii_alphabetic);
				text[i..].starts_with(letter) && alone(i.checked_sub(1)) && alone(Some(i + 1))
			});
			let start = start.expect("there is one");
			Span::new(start, start + 1)
		};
		assert_eq!(t.map().target_spans(at(source)), [at(t.text())], "{letter}");
		assert_eq!(t.map().source_spans(at(t.text())), [at(source)], "{letter}");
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
