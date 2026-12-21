//! Input that is unfinished, edited in the middle, or hostile.
//!
//! Nothing here checks that a translation is right. These tests check that every input, in every state an editor can leave it in, gets a parse that keeps all of the text, a well-formed tree, a rendering in every notation, and a source map that answers for every position.

#[path = "support/checks.rs"]
mod checks;

use std::time::{Duration, Instant};

use checks::{check_everything, checked_parse};
use mathbridge::{
	DiagnosticClass, DiagnosticCode, Edit, Node, NodeKind, Notation, Options, Session, braille::ascii_to_unicode,
	parse, translate,
};

/// Expressions that between them use every construct in the subset.
const LATEX: &[&str] = &[
	r"x=\frac{-b\pm\sqrt{b^2-4ac}}{2a}",
	r"\frac{\frac{1}{2}}{3\frac{2}{5}}+x_{i_1}^{2^n}",
	r"\sqrt[3]{x^2+\sqrt{y}}\le(a+b)[c-d]\{e\}",
	r"\alpha_1\times\Beta^{-2.5}\ne 3.\div.4",
	r"\left(\frac{a}{b}\right)^2 \geq {x_1}^2 / y",
	r"“x+\text{the `rate' is}--1”\text{---}\text{``a''}2",
	r"$$ a<b>c\cdot d\mp 12 $$",
];

/// The same kind of expressions in Nemeth, as ASCII braille.
const NEMETH: &[&str] = &[
	r#"x .k ?-b+->b^2"-4ac]/2a#"#,
	r#",??1/2#,/3_?2/5_#,#+x;i;;1^2^^n"#,
	r#"<3>x^2"+.>y.]] "k: (a+b)@(c-d@).(e.)"#,
	r#".a1@*.,b^-2.5 /.k #3."./.4"#,
	r#"(?a/b#)^2 .1: x1"^2"_/y"#,
	r#"a "k b .1 c*d-+12,x"5"#,
	"8;x_0--#3 the ,8rate1,0 8+_0, (_8\"k_0)",
	";n",
];

/// And in UEB.
const UEB: &[&str] = &[
	r#";x "7 ;;("-b_6%b9#b"-#d;ac+./#b;a)"#,
	r#";;((#a./#b)./#c#b/e)"6x5<i5#a>9<#b9n>"#,
	r#";;%9#cx9#b"6%y++ _@< "<a"6b">.<c"-d.>_<e_>"#,
	r##";;.a5#a"8,.b9<"-#b4e> "7@: #c1jjj4b"/#4d"##,
	r#";;"<(a./b)">9#b _@> ;;<x5#a>9#b_/y"#,
	r#"8;x0,-#c the ,8rate1,0 8"60 _8;a_0 "<^8"7^0">"#,
	r#";;;a @< b @> c"4d_-#ab1 sin x_\x7_\ 444 ,,ab;'"#,
	";n",
];

/// And in AsciiMath.
const ASCIIMATH: &[&str] = &[
	"x=(-b+-sqrt(b^2-4ac))/(2a)",
	"(1/2)/(3 2/5)+x_(i_1)^(2^n)",
	"root(3)(x^2+sqrt y)<=(a+b)[c-d]{e}",
	r#"lim_(x->oo) sin^2 x/3 "ft" |x|"#,
	"overset(a)(b) bar x ubrace(ab)_n {:x:}' dy/dx",
	"x",
];

/// And in UnicodeMath.
const UNICODEMATH: &[&str] = &[
	"x=(-b±√(b^2-4ac))/2a",
	"∑_(k=1)^n▒a_k^2 +∫_0^∞ e^-x ⅆx",
	"sin^2⁡x/2 +lim_(n→∞)⁡(1+1/n)^n",
	"√(n&x+1)+¯(AB)+x̂+⏞(a+b)^n +|x|_a^b",
	r#"\alpha <=\beta ┬a "if "x/=y \/ 〖a/b〗'"#,
	"■(a&b@c&d)+(_2^4)He",
	"x",
];

const MATHML: &[&str] = &[
	"<math xmlns=\"http://www.w3.org/1998/Math/MathML\"><mi>x</mi><mo>=</mo><mfrac><mrow><mo>&minus;</mo><mi>b</mi><mo>&pm;</mo><msqrt><msup><mi>b</mi><mn>2</mn></msup><mo>-</mo><mn>4</mn><mi>a</mi><mi>c</mi></msqrt></mrow><mrow><mn>2</mn><mi>a</mi></mrow></mfrac></math>",
	"<math><mroot><mrow><mi>x</mi><mo>+</mo><mn>1</mn></mrow><mn>3</mn></mroot><mo>&#x2264;</mo><msubsup><mi>a</mi><mi>n</mi><mn>2</mn></msubsup></math>",
	"<m:math><m:mrow><m:mo>(</m:mo><m:mi>&alpha;</m:mi><m:mo>+</m:mo><m:msub><m:mi>x</m:mi><m:mn>1</m:mn></m:msub><m:msup><m:mo>)</m:mo><m:mn>2</m:mn></m:msup></m:mrow></m:math>",
	"<math> <!-- c --> <mfrac linethickness='1'> <mn> 1 </mn> <mtext>two</mtext> </mfrac> <mo>[</mo><mi>x</mi> </math>",
];

/// And in Office Math.
const OMML: &[&str] = &[
	"<m:oMath xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\"><m:r><m:t>x=</m:t></m:r><m:f><m:fPr><m:ctrlPr/></m:fPr><m:num><m:r><m:t>-b±</m:t></m:r><m:rad><m:radPr><m:degHide m:val=\"1\"/></m:radPr><m:deg/><m:e><m:sSup><m:e><m:r><m:t>b</m:t></m:r></m:e><m:sup><m:r><m:t>2</m:t></m:r></m:sup></m:sSup></m:e></m:rad></m:num><m:den><m:r><m:t>2a</m:t></m:r></m:den></m:f></m:oMath>",
	"<m:oMath><m:nary><m:naryPr><m:chr m:val=\"∑\"/></m:naryPr><m:sub><m:r><m:t>k=1</m:t></m:r></m:sub><m:sup><m:r><m:t>n</m:t></m:r></m:sup><m:e><m:r><m:t>k</m:t></m:r></m:e></m:nary><m:d><m:dPr><m:begChr m:val=\"[\"/><m:endChr m:val=\"]\"/></m:dPr><m:e><m:r><m:t>x</m:t></m:r></m:e><m:e><m:r><m:t>y</m:t></m:r></m:e></m:d></m:oMath>",
	"<m:oMath><m:func><m:fName><m:limLow><m:e><m:r><m:t>lim</m:t></m:r></m:e><m:lim><m:r><m:t>x→0</m:t></m:r></m:lim></m:limLow></m:fName><m:e><m:acc><m:e><m:r><m:t>x</m:t></m:r></m:e></m:acc></m:e></m:func><m:r><m:rPr><m:nor/></m:rPr><m:t xml:space=\"preserve\"> ft</m:t></m:r></m:oMath>",
	"<m:oMath><m:sPre><m:sub><m:r><m:t>1</m:t></m:r></m:sub><m:sup><m:r><m:t>2</m:t></m:r></m:sup><m:e><m:r><m:t>A&lt;(3)|x|</m:t></m:r></m:e></m:sPre><!-- c --></m:oMath>",
];

fn all_inputs() -> Vec<(Notation, String)> {
	let mut inputs = Vec::new();
	inputs.extend(LATEX.iter().map(|s| (Notation::Latex, s.to_string())));
	inputs.extend(NEMETH.iter().map(|s| (Notation::Nemeth, s.to_string())));
	inputs.extend(NEMETH.iter().map(|s| (Notation::Nemeth, ascii_to_unicode(s))));
	inputs.extend(UEB.iter().map(|s| (Notation::Ueb, s.to_string())));
	inputs.extend(UEB.iter().map(|s| (Notation::Ueb, ascii_to_unicode(s))));
	inputs.extend(ASCIIMATH.iter().map(|s| (Notation::AsciiMath, s.to_string())));
	inputs.extend(MATHML.iter().map(|s| (Notation::MathMl, s.to_string())));
	inputs.extend(OMML.iter().map(|s| (Notation::Omml, s.to_string())));
	inputs.extend(UNICODEMATH.iter().map(|s| (Notation::UnicodeMath, s.to_string())));
	inputs
}

fn boundaries(text: &str) -> impl Iterator<Item = usize> + '_ {
	text.char_indices().map(|(i, _)| i).chain([text.len()])
}

#[test]
fn the_representative_expressions_are_complete() {
	let options = Options::default();
	for input in LATEX {
		let parsed = checked_parse(input, Notation::Latex, &options);
		assert!(parsed.is_complete(), "{input}: {:?}", parsed.diagnostics);
	}
	for input in NEMETH {
		let parsed = checked_parse(input, Notation::Nemeth, &options);
		assert!(parsed.diagnostics.is_empty(), "{input}: {:?}", parsed.diagnostics);
	}
	for input in UEB {
		let parsed = checked_parse(input, Notation::Ueb, &options);
		assert!(parsed.diagnostics.is_empty(), "{input}: {:?}", parsed.diagnostics);
	}
	for input in ASCIIMATH {
		let parsed = checked_parse(input, Notation::AsciiMath, &options);
		assert!(parsed.diagnostics.is_empty(), "{input}: {:?}", parsed.diagnostics);
	}
	// The last but one has a matrix, which is kept and reported.
	for input in UNICODEMATH.iter().filter(|input| !input.contains('■')) {
		let parsed = checked_parse(input, Notation::UnicodeMath, &options);
		assert!(parsed.diagnostics.is_empty(), "{input}: {:?}", parsed.diagnostics);
	}
}

#[test]
fn every_prefix() {
	let options = Options::default();
	for (notation, input) in all_inputs() {
		for end in boundaries(&input) {
			check_everything(&input[..end], notation, &options);
		}
	}
}

#[test]
fn every_suffix() {
	let options = Options::default();
	for (notation, input) in all_inputs() {
		for start in boundaries(&input) {
			check_everything(&input[start..], notation, &options);
		}
	}
}

#[test]
fn every_single_deletion() {
	let options = Options::default();
	for (notation, input) in all_inputs() {
		for (start, c) in input.char_indices() {
			let mut edited = input.clone();
			edited.replace_range(start..start + c.len_utf8(), "");
			check_everything(&edited, notation, &options);
		}
	}
}

#[test]
fn every_single_insertion() {
	let options = Options::default();
	let pieces: &[(Notation, &[&str])] = &[
		(
			Notation::Latex,
			&["{", "}", "^", "_", "\\", "(", ")", "[", "]", "1", "x", "+", " ", "\\frac", "\\sqrt", "é", "$"],
		),
		(
			Notation::Nemeth,
			&["⠹", "⠌", "⠼", "⠜", "⠻", "⠣", "⠘", "⠰", "⠐", "⠷", "⠾", "⠠", "⠨", "⠸", "⠈", "⠀", "⠂", "⠭", "x", "é"],
		),
		(
			Notation::Ueb,
			&["⠷", "⠨", "⠌", "⠾", "⠩", "⠬", "⠼", "⠰", "⠔", "⠢", "⠣", "⠜", "⠐", "⠸", "⠠", "⠀", "⠁", "⠶", "⠄", "x", "é"],
		),
		(
			Notation::AsciiMath,
			&["(", ")", "{:", ":}", "|", "/", "^", "_", "'", "\"", "\\", "sqrt", "sin", "n", "1", "+", " ", "é"],
		),
		(
			Notation::MathMl,
			&["<", ">", "</", "<mfrac>", "</mfrac>", "<mo>(</mo>", "<mo>)</mo>", "&", "&amp;", "x", "<!--", "é"],
		),
		(
			Notation::UnicodeMath,
			&["(", ")", "/", "^", "_", "√", "∑", "▒", "&", "|", "\\", "\"", "〖", "̂", "┬", "■", "sin", " ", "1", "é"],
		),
		(
			Notation::Omml,
			&["<", ">", "<m:f>", "</m:f>", "<m:e>", "</m:e>", "<m:r><m:t>(</m:t></m:r>", "</m:t>", "&", "x", "é"],
		),
	];
	for (notation, input) in all_inputs() {
		let Some((_, pieces)) = pieces.iter().find(|(n, _)| *n == notation) else { continue };
		for at in boundaries(&input) {
			for piece in *pieces {
				let mut edited = input.clone();
				edited.insert_str(at, piece);
				check_everything(&edited, notation, &options);
			}
		}
	}
}

#[test]
fn a_session_agrees_with_parsing_from_scratch() {
	let options = Options::default();
	for (notation, input) in all_inputs() {
		// Type the expression one character at a time, then delete it from the front.
		let mut session = Session::new(notation, options.clone());
		for (at, c) in input.char_indices() {
			session.apply(&Edit::insert(at, c.to_string())).expect("an insertion at the end is valid");
			let fresh = parse(session.text(), notation, &options);
			assert!(session.parsed().tree().same_structure(fresh.tree()));
			assert_eq!(session.parsed().diagnostics, fresh.diagnostics);
		}
		assert_eq!(session.text(), input);
		while let Some(c) = session.text().chars().next() {
			session.delete(0..c.len_utf8()).expect("deleting the first character is valid");
			let fresh = parse(session.text(), notation, &options);
			assert!(session.parsed().tree().same_structure(fresh.tree()));
		}
		assert_eq!(session.text(), "");
	}
}

#[test]
fn incomplete_structures_are_incomplete_not_malformed() {
	// Each of these is a correct beginning of something. None may be reported as a mistake, and each must be reported as unfinished.
	let cases: &[(Notation, &str)] = &[
		(Notation::Latex, r"\frac"),
		(Notation::Latex, r"\frac{"),
		(Notation::Latex, r"\frac{1"),
		(Notation::Latex, r"\frac{1}"),
		(Notation::Latex, r"\frac{1}{"),
		(Notation::Latex, r"\frac{1}{2"),
		(Notation::Latex, r"\sqrt"),
		(Notation::Latex, r"\sqrt["),
		(Notation::Latex, r"\sqrt[3"),
		(Notation::Latex, r"\sqrt[3]"),
		(Notation::Latex, r"\sqrt[3]{"),
		(Notation::Latex, r"\sqrt{x"),
		(Notation::Latex, "x^"),
		(Notation::Latex, "x_"),
		(Notation::Latex, "x^{"),
		(Notation::Latex, "x^{2"),
		(Notation::Latex, "(a+b"),
		(Notation::Latex, "[a"),
		(Notation::Latex, "a+"),
		(Notation::Latex, "a="),
		(Notation::Latex, r"\"),
		(Notation::Latex, r"\al"),
		(Notation::Latex, r"\sq"),
		(Notation::Nemeth, "?"),
		(Notation::Nemeth, "?1"),
		(Notation::Nemeth, "?1/"),
		(Notation::Nemeth, "?1/2"),
		(Notation::Nemeth, ",?"),
		(Notation::Nemeth, ",??1/2#"),
		(Notation::Nemeth, ",??1/2#,/"),
		(Notation::Nemeth, "#4_?"),
		(Notation::Nemeth, "#4_?3/8"),
		(Notation::Nemeth, "<"),
		(Notation::Nemeth, "<3"),
		(Notation::Nemeth, "<3>"),
		(Notation::Nemeth, "x^"),
		(Notation::Nemeth, "x;"),
		(Notation::Nemeth, "x^2^^"),
		(Notation::Nemeth, "(a+b"),
		(Notation::Nemeth, "@(a"),
		(Notation::Nemeth, "a+"),
		(Notation::Nemeth, "a .k"),
		(Notation::Nemeth, "#"),
		(Notation::Nemeth, "@"),
		(Notation::Nemeth, "_"),
		(Notation::Nemeth, ","),
		(Notation::Nemeth, "."),
		(Notation::Ueb, ";"),
		(Notation::Ueb, ";;"),
		(Notation::Ueb, ";;;x"),
		(Notation::Ueb, ";("),
		(Notation::Ueb, ";;(x"),
		(Notation::Ueb, ";;(x."),
		(Notation::Ueb, ";;(x./"),
		(Notation::Ueb, ";;(x./y"),
		(Notation::Ueb, "#"),
		(Notation::Ueb, "#a/"),
		(Notation::Ueb, ";%"),
		(Notation::Ueb, ";;%9"),
		(Notation::Ueb, ";;%9#c"),
		(Notation::Ueb, "x;9"),
		(Notation::Ueb, "x;5"),
		(Notation::Ueb, ";;x9<"),
		(Notation::Ueb, ";;x9<a"),
		(Notation::Ueb, r#""<a"6b"#),
		(Notation::Ueb, r#"x""#),
		(Notation::Ueb, r#"x"6"#),
		(Notation::Ueb, "_"),
		(Notation::Ueb, ","),
		(Notation::AsciiMath, "sqrt"),
		(Notation::AsciiMath, "sqrt("),
		(Notation::AsciiMath, "sqrt(x"),
		(Notation::AsciiMath, "root"),
		(Notation::AsciiMath, "root(3"),
		(Notation::AsciiMath, "root(3)"),
		(Notation::AsciiMath, "root(3)(x"),
		(Notation::AsciiMath, "x/"),
		(Notation::AsciiMath, "(a+b)/"),
		(Notation::AsciiMath, "(a+b)/("),
		(Notation::AsciiMath, "(a+b)/(c"),
		(Notation::AsciiMath, "frac"),
		(Notation::AsciiMath, "frac(a"),
		(Notation::AsciiMath, "frac(a)"),
		(Notation::AsciiMath, "frac(a)(b"),
		(Notation::AsciiMath, "x^"),
		(Notation::AsciiMath, "x^("),
		(Notation::AsciiMath, "x^(2"),
		(Notation::AsciiMath, "x_"),
		(Notation::AsciiMath, "sum_"),
		(Notation::AsciiMath, "sum_(i=1"),
		(Notation::AsciiMath, "(a+b"),
		(Notation::AsciiMath, "[a"),
		(Notation::AsciiMath, "{:a"),
		(Notation::AsciiMath, "|x"),
		(Notation::AsciiMath, "abs(x"),
		(Notation::AsciiMath, "a+"),
		(Notation::AsciiMath, "a="),
		(Notation::AsciiMath, "bar"),
		(Notation::AsciiMath, "hat("),
		(Notation::AsciiMath, "overset(a)"),
		(Notation::AsciiMath, "ubrace(x"),
		(Notation::AsciiMath, r#"""#),
		(Notation::AsciiMath, r#""ab"#),
		(Notation::AsciiMath, "text(ab"),
		(Notation::AsciiMath, "text"),
		(Notation::AsciiMath, r"x\"),
		(Notation::MathMl, "<math>"),
		(Notation::MathMl, "<math><mfrac>"),
		(Notation::MathMl, "<math><mfrac><mn>1</mn>"),
		(Notation::MathMl, "<math><mfrac><mn>1</mn><mn>"),
		(Notation::MathMl, "<math><msqrt>"),
		(Notation::MathMl, "<math><msup><mi>x</mi>"),
		(Notation::MathMl, "<math><mi>x</mi><mo>+</mo>"),
		(Notation::MathMl, "<math><mo>(</mo><mi>a</mi>"),
		(Notation::MathMl, "<math><mfr"),
		(Notation::MathMl, "<"),
		(Notation::UnicodeMath, "√("),
		(Notation::UnicodeMath, "√(n&"),
		(Notation::UnicodeMath, "x/"),
		(Notation::UnicodeMath, "(a+b)/("),
		(Notation::UnicodeMath, "x^("),
		(Notation::UnicodeMath, "∑_(k=1"),
		(Notation::UnicodeMath, "〖a"),
		(Notation::UnicodeMath, "|x"),
		(Notation::UnicodeMath, "¯("),
		(Notation::UnicodeMath, "⏞(a"),
		(Notation::UnicodeMath, "■(a&b"),
		(Notation::UnicodeMath, r#""ab"#),
		(Notation::UnicodeMath, r"\alp"),
		(Notation::UnicodeMath, r"x\"),
		(Notation::Omml, "<m:oMath>"),
		(Notation::Omml, "<m:oMath><m:f>"),
		(Notation::Omml, "<m:oMath><m:f><m:num><m:r><m:t>1</m:t></m:r></m:num>"),
		(Notation::Omml, "<m:oMath><m:r><m:t>x"),
		(Notation::Omml, "<m:oMath><m:nary><m:sub>"),
		(Notation::Omml, "<m:oMath><m:d><m:e>"),
		(Notation::Omml, "<m:oMath><m:r><m:t>(a</m:t></m:r></m:oMath>"),
		(Notation::Omml, "<m:oMath><m:sS"),
	];
	let options = Options::default();
	for &(notation, input) in cases {
		let parsed = checked_parse(input, notation, &options);
		assert!(parsed.has(DiagnosticClass::Incomplete), "{notation} {input:?} was not reported as unfinished");
		let mistakes: Vec<String> = parsed
			.diagnostics
			.iter()
			.filter(|d| matches!(d.class(), DiagnosticClass::Malformed))
			.map(|d| d.to_string())
			.collect();
		assert!(mistakes.is_empty(), "{notation} {input:?} was reported as a mistake: {}", mistakes.join("; "));
		check_everything(input, notation, &options);
	}
}

#[test]
fn nothing_is_dropped_without_a_diagnostic() {
	// Input the parser cannot place must still be in the tree, as an unknown node, and must be reported.
	let cases: &[(Notation, &str, &str)] = &[
		(Notation::Latex, r"x+\foo", r"\foo"),
		(Notation::Latex, "x#y", "#"),
		(Notation::Latex, "x}", "}"),
		(Notation::Nemeth, "x.=y", "."),
		(Notation::Nemeth, "⠭€", "€"),
		(Notation::AsciiMath, "x ltimes y", "ltimes"),
		(Notation::AsciiMath, "bbsf x", "bbsf"),
		(Notation::AsciiMath, "color(red)(x)", "color(red)"),
		(Notation::AsciiMath, "x:}", ":}"),
		(Notation::AsciiMath, "x#y", "#"),
		(Notation::MathMl, "<math><ms>hi</ms></math>", "<ms>hi</ms>"),
		(Notation::MathMl, "<math>loose</math>", "loose"),
		(Notation::MathMl, "<math><mi>x</mi><bogus/></math>", "<bogus/>"),
		(Notation::Omml, "<m:oMath>loose</m:oMath>", "loose"),
		(Notation::Omml, "<m:oMath><m:bogus/></m:oMath>", "<m:bogus/>"),
		(Notation::Omml, "<m:oMath><m:f><m:num/><m:den/><m:num/></m:f></m:oMath>", "<m:num/>"),
	];
	let options = Options::default();
	for &(notation, input, kept) in cases {
		let parsed = checked_parse(input, notation, &options);
		assert!(!parsed.diagnostics.is_empty(), "{notation} {input:?}: nothing was reported");
		let mut found = false;
		parsed.tree().walk(&mut |node| {
			if let mathbridge::NodeKind::Unknown { text, .. } = &node.kind {
				found |= text == kept;
			}
		});
		assert!(found, "{notation} {input:?}: {kept:?} is not in the tree {}", parsed.tree());
	}
}

/// Runs `work` and fails if it takes unreasonably long. The bound is loose on purpose: it is there to catch quadratic or worse behaviour on input of this size, not to measure speed.
fn within(seconds: u64, what: &str, work: impl FnOnce()) {
	let start = Instant::now();
	work();
	let taken = start.elapsed();
	assert!(taken < Duration::from_secs(seconds), "{what} took {taken:?}");
}

#[test]
fn deep_nesting_is_bounded() {
	let options = Options::default();
	let n = 20_000;
	let cases: Vec<(Notation, String)> = vec![
		(Notation::Latex, "{".repeat(n)),
		(Notation::Latex, "(".repeat(n)),
		(Notation::Latex, r"\frac{".repeat(n)),
		(Notation::Latex, r"\sqrt{".repeat(n)),
		(Notation::Latex, r"\sqrt[".repeat(n)),
		(Notation::Latex, "x^{".repeat(n)),
		(Notation::Latex, "x^".repeat(n)),
		(Notation::Latex, "{x}^2".repeat(n)),
		(Notation::Latex, format!("{}x{}", "{".repeat(n), "}^2".repeat(n))),
		(Notation::Latex, format!("{}{}", "(".repeat(n), ")".repeat(n))),
		(Notation::Latex, "}".repeat(n)),
		(Notation::Latex, "()".repeat(n)),
		(Notation::Latex, r"\".repeat(n)),
		(Notation::Latex, r"\mathbf ".repeat(n)),
		(Notation::Latex, r"\mathbf{".repeat(n)),
		(Notation::Nemeth, "?".repeat(n)),
		(Notation::Nemeth, ">".repeat(n)),
		(Notation::Nemeth, "<".repeat(n)),
		(Notation::Nemeth, "(".repeat(n)),
		(Notation::Nemeth, "^".repeat(n)),
		(Notation::Nemeth, "x^".repeat(n)),
		(Notation::Nemeth, r#"x^2""#.repeat(n)),
		(Notation::Nemeth, r#"^2""#.repeat(n)),
		(Notation::Nemeth, ",".repeat(n)),
		(Notation::Nemeth, format!("{}?", ",".repeat(n))),
		(Notation::Nemeth, format!("{}>", ".".repeat(n))),
		(Notation::Nemeth, "#".repeat(n)),
		(Notation::Nemeth, "]".repeat(n)),
		(Notation::Nemeth, "()".repeat(n)),
		(Notation::Nemeth, r#""k""#.repeat(n)),
		(Notation::Nemeth, "x .k ".repeat(n)),
		(Notation::Nemeth, "_;".repeat(n)),
		(Notation::Ueb, "^2".repeat(n)),
		// A question mark between two things is reported each time, and a diagnostic from reading back what was written is reported for each.
		(Notation::Ueb, "a8".repeat(n)),
		(Notation::Latex, "a?".repeat(n)),
		(Notation::Ueb, "^2;".repeat(n)),
		(Notation::Ueb, "@<".repeat(n)),
		(Notation::Ueb, format!("{}a{}", "@<".repeat(n), "@>".repeat(n))),
		(Notation::AsciiMath, "(".repeat(n)),
		(Notation::AsciiMath, "{:".repeat(n)),
		(Notation::AsciiMath, "(:".repeat(n)),
		(Notation::AsciiMath, "|".repeat(n)),
		(Notation::AsciiMath, "|(".repeat(n)),
		(Notation::AsciiMath, "|)".repeat(n)),
		(Notation::AsciiMath, "a|".repeat(n)),
		(Notation::AsciiMath, "sqrt ".repeat(n)),
		(Notation::AsciiMath, "sqrt(".repeat(n)),
		(Notation::AsciiMath, "root(".repeat(n)),
		(Notation::AsciiMath, "frac".repeat(n)),
		(Notation::AsciiMath, "x/".repeat(n)),
		(Notation::AsciiMath, "(x/".repeat(n)),
		(Notation::AsciiMath, "x^".repeat(n)),
		(Notation::AsciiMath, "x^(".repeat(n)),
		(Notation::AsciiMath, "x'".repeat(n)),
		(Notation::AsciiMath, "sin ".repeat(n)),
		(Notation::AsciiMath, "sin^2 ".repeat(n)),
		(Notation::AsciiMath, "bb ".repeat(n)),
		(Notation::AsciiMath, "bar ".repeat(n)),
		(Notation::AsciiMath, "bar(".repeat(n)),
		(Notation::AsciiMath, "sum_".repeat(n)),
		(Notation::AsciiMath, "\"".repeat(n)),
		(Notation::AsciiMath, "text(".repeat(n)),
		(Notation::AsciiMath, "color(".repeat(n)),
		(Notation::AsciiMath, ".bar".repeat(n)),
		(Notation::AsciiMath, ".bar(".repeat(n)),
		(Notation::AsciiMath, ":".repeat(n)),
		(Notation::AsciiMath, "\\".repeat(n)),
		(Notation::AsciiMath, ")".repeat(n)),
		(Notation::AsciiMath, "[1,2],".repeat(n)),
		(Notation::AsciiMath, "1".repeat(n)),
		(Notation::AsciiMath, "1,".repeat(n)),
		(Notation::AsciiMath, "alp".repeat(n)),
		(Notation::AsciiMath, format!("{}x{}", "(".repeat(n), ")/2".repeat(n))),
		(Notation::AsciiMath, format!("{}x{}", "(".repeat(n), ")^2".repeat(n))),
		(Notation::MathMl, "<mrow>".repeat(n)),
		(Notation::MathMl, "<mfrac>".repeat(n)),
		(Notation::MathMl, "<msup>".repeat(n)),
		(Notation::MathMl, "<msqrt>".repeat(n)),
		(Notation::MathMl, "<mo>(</mo>".repeat(n)),
		(Notation::MathMl, "<mo>)</mo>".repeat(n)),
		(Notation::MathMl, format!("{}<mi>x</mi>{}", "<msup>".repeat(n), "<mn>2</mn></msup>".repeat(n))),
		(Notation::MathMl, "<mo>(</mo><mo>)</mo>".repeat(n)),
		(Notation::MathMl, "<mn></mn>".repeat(n)),
		(Notation::MathMl, "<bogus>".repeat(n)),
		(Notation::MathMl, "</mrow>".repeat(n)),
		(Notation::MathMl, "<".repeat(n)),
		(Notation::MathMl, "&".repeat(n)),
		(Notation::Omml, "<m:f>".repeat(n)),
		(Notation::Omml, "<m:f><m:num>".repeat(n)),
		(Notation::Omml, "<m:box><m:e>".repeat(n)),
		(Notation::Omml, "<w:ins>".repeat(n)),
		(Notation::Omml, "<m:nary><m:e>".repeat(n)),
		(Notation::Omml, "<m:nary/>".repeat(n)),
		(Notation::Omml, "<m:d><m:e/><m:e/></m:d>".repeat(n)),
		(Notation::Omml, "<m:sPre><m:e>".repeat(n)),
		(Notation::Omml, format!("<m:r><m:t>{}", "(".repeat(n))),
		(Notation::Omml, format!("<m:r><m:t>{}", "1,".repeat(n))),
		(Notation::Omml, format!("<m:r><m:t>{}", "'".repeat(n))),
		(Notation::Omml, "<m:r><m:t>1</m:t></m:r>".repeat(n)),
		(Notation::Omml, "</m:f>".repeat(n)),
		(Notation::UnicodeMath, "(".repeat(n)),
		(Notation::UnicodeMath, ")".repeat(n)),
		(Notation::UnicodeMath, "〖".repeat(n)),
		(Notation::UnicodeMath, "├(".repeat(n)),
		(Notation::UnicodeMath, "√".repeat(n)),
		(Notation::UnicodeMath, "√(".repeat(n)),
		(Notation::UnicodeMath, "√(x&".repeat(n)),
		(Notation::UnicodeMath, "∛".repeat(n)),
		(Notation::UnicodeMath, "x/".repeat(n)),
		(Notation::UnicodeMath, "(x/".repeat(n)),
		(Notation::UnicodeMath, "x^".repeat(n)),
		(Notation::UnicodeMath, "a_".repeat(n)),
		(Notation::UnicodeMath, "x^(".repeat(n)),
		(Notation::UnicodeMath, "x'".repeat(n)),
		(Notation::UnicodeMath, format!("x{}", "\u{302}".repeat(n))),
		(Notation::UnicodeMath, format!("x{}", "'".repeat(n))),
		(Notation::UnicodeMath, "sin ".repeat(n)),
		(Notation::UnicodeMath, "sin^2⁡".repeat(n)),
		(Notation::UnicodeMath, "∑_".repeat(n)),
		(Notation::UnicodeMath, "∑▒".repeat(n)),
		(Notation::UnicodeMath, "¯".repeat(n)),
		(Notation::UnicodeMath, "¯(".repeat(n)),
		(Notation::UnicodeMath, "⏞".repeat(n)),
		(Notation::UnicodeMath, "⒜".repeat(n)),
		(Notation::UnicodeMath, "|".repeat(n)),
		(Notation::UnicodeMath, "a|".repeat(n)),
		(Notation::UnicodeMath, "|(".repeat(n)),
		(Notation::UnicodeMath, "x┬".repeat(n)),
		(Notation::UnicodeMath, "■(".repeat(n)),
		(Notation::UnicodeMath, "#".repeat(n)),
		(Notation::UnicodeMath, "\"".repeat(n)),
		(Notation::UnicodeMath, "\\".repeat(n)),
		(Notation::UnicodeMath, "\\alpha ".repeat(n)),
		(Notation::UnicodeMath, "\\root ".repeat(n)),
		(Notation::UnicodeMath, "⒭".repeat(n)),
		(Notation::UnicodeMath, "sinx".repeat(n)),
		(Notation::UnicodeMath, "a".repeat(n)),
		(Notation::UnicodeMath, "1,000".repeat(n)),
		(Notation::UnicodeMath, "_".repeat(n)),
		(Notation::UnicodeMath, format!("{}x{}", "(".repeat(n), ")/2".repeat(n))),
		(Notation::UnicodeMath, format!("{}x{}", "(".repeat(n), ")^2".repeat(n))),
	];
	for (notation, input) in cases {
		let label = format!("{notation} input beginning {:?}", input.chars().take(12).collect::<String>());
		// Each is written in all seven notations, which takes a debug build on a slow runner some twenty seconds. Quadratic work would take minutes.
		within(40, &label, || {
			let parsed = checked_parse(&input, notation, &options);
			assert!(parsed.diagnostics.len() <= 256, "{label}: {} diagnostics", parsed.diagnostics.len());
			for to in Notation::ALL {
				let rendered = parsed.render(to, &options);
				assert!(rendered.diagnostics.len() <= 256);
			}
		});
	}
}

#[test]
fn a_tree_built_by_hand_can_be_too_deep_to_write() {
	// Parsers never build a tree higher than `Limits::max_tree_height`, but a caller can. `render` refuses such a tree before anything recurses over it: 3,000 radicals overflowed the stack in five of the writers.
	let options = Options::default();
	for radicals in [options.limits.max_tree_height(), 3_000] {
		let mut tree = mathbridge::tree::TreeBuilder::new();
		let mut node = tree.identifier("x");
		for _ in 0..radicals {
			node = tree.sqrt(vec![node]);
		}
		let root = tree.row(vec![node]);
		for to in Notation::ALL {
			let rendered = mathbridge::render(&root, to, &options);
			assert_eq!(rendered.text(), "", "{to}, {radicals} radicals");
			assert!(
				rendered.diagnostics.iter().any(|d| d.code == DiagnosticCode::NestingTooDeep),
				"{to}, {radicals} radicals"
			);
		}
	}
	// A tree as tall as the limit is written.
	let mut tree = mathbridge::tree::TreeBuilder::new();
	let mut node = tree.identifier("x");
	for _ in 0..options.limits.max_depth {
		node = tree.sqrt(vec![node]);
	}
	let root = tree.row(vec![node]);
	assert!(root.depth() <= options.limits.max_tree_height());
	for to in Notation::ALL {
		let rendered = mathbridge::render(&root, to, &options);
		assert!(!rendered.text().is_empty(), "{to}");
		assert!(!rendered.diagnostics.iter().any(|d| d.code == DiagnosticCode::NestingTooDeep), "{to}");
	}
}

#[test]
fn a_text_built_by_hand_can_have_any_spaces() {
	// The parsers give a text single spaces between its words, but a caller building a tree can give it anything.
	let options = Options::default();
	for text in ["ab\u{00A0}cd", "ab\tcd", "ab  cd", " ab", "ab\u{3000}", "a\u{2028}b", "\u{00A0}"] {
		let mut tree = mathbridge::tree::TreeBuilder::new();
		let words = tree.text(text);
		let root = tree.row(vec![words]);
		for to in Notation::ALL {
			let rendered = mathbridge::render(&root, to, &options);
			mathbridge::map::check_coverage(rendered.segments(), rendered.text().len()).unwrap();
			if to == Notation::Nemeth && text.contains(|c: char| c.is_whitespace() && c != ' ') {
				assert!(
					!rendered.diagnostics.is_empty(),
					"{text:?} was written as {:?} with nothing said",
					rendered.text()
				);
			}
		}
	}
}

#[test]
fn long_input_is_refused_whole() {
	let mut options = Options::default();
	options.limits.max_input_bytes = 1000;
	let input = "x+".repeat(501);
	for notation in Notation::ALL {
		let parsed = checked_parse(&input, notation, &options);
		assert_eq!(parsed.diagnostics.len(), 1);
		assert_eq!(parsed.diagnostics[0].code, DiagnosticCode::InputTooLong);
		// Nothing is thrown away: the whole input is one unknown node.
		let items = parsed.tree().row_items().expect("the root is a row");
		assert!(
			matches!(items, [Node { kind: NodeKind::Unknown { text, .. }, .. }] if *text == input),
			"{notation}: {}",
			parsed.tree()
		);
	}
	// At the limit it is read normally.
	let parsed = parse(&input[..1000], Notation::Latex, &options);
	assert!(parsed.diagnostics.iter().all(|d| d.code != DiagnosticCode::InputTooLong));
}

#[test]
fn large_flat_input_is_linear_enough() {
	let options = Options::default();
	let latex = "x^2+".repeat(50_000);
	within(20, "200 kB of LaTeX", || {
		let t = translate(&latex, Notation::Latex, Notation::Nemeth, &options);
		assert!(t.text().len() > latex.len());
	});
	let nemeth = r#"x^2"+"#.repeat(50_000);
	within(20, "250 kB of Nemeth", || {
		let t = translate(&nemeth, Notation::Nemeth, Notation::MathMl, &options);
		assert!(t.text().len() > nemeth.len());
	});
	let asciimath = "x^2+alpha/b ".repeat(20_000);
	within(20, "240 kB of AsciiMath", || {
		let t = translate(&asciimath, Notation::AsciiMath, Notation::AsciiMath, &options);
		assert!(t.text().len() >= asciimath.len() - 1);
	});
	// Quotation marks that nothing closes, and ones that close nothing.
	for piece in ["8", "_0", "8;x_0 ", ",8", "--", "80"] {
		within(20, "100 kB of quotation marks in Nemeth", || {
			translate(&piece.repeat(100_000 / piece.len()), Notation::Nemeth, Notation::Latex, &options);
		});
	}
	for piece in ["8", "0", ",8", ",0", "8;x0 ", ",-", "^8"] {
		// About 10 seconds in a debug build on a desktop, and twice that on a macOS runner; it is linear in a release build. Quadratic work would take minutes.
		within(40, "100 kB of quotation marks in UEB", || {
			translate(&piece.repeat(100_000 / piece.len()), Notation::Ueb, Notation::Latex, &options);
		});
	}
	for piece in ["“", "”", "\"", "‘“", "\\text{“a}", "—"] {
		within(20, "100 kB of quotation marks in LaTeX", || {
			translate(&piece.repeat(100_000 / piece.len()), Notation::Latex, Notation::Nemeth, &options);
		});
	}
	let mathml = "<msup><mi>x</mi><mn>2</mn></msup><mo>+</mo>".repeat(20_000);
	within(20, "860 kB of MathML", || {
		let t = translate(&mathml, Notation::MathMl, Notation::Latex, &options);
		assert!(t.text().len() > 50_000);
	});
}

#[test]
fn characters_from_everywhere() {
	let options = Options::default();
	let inputs = ["\u{0}", "\u{feff}x", "x\u{301}", "𝑥+𝑦", "∑∫√", "\r\n\t", "\u{202e}x", "\u{10FFFF}", "⠁⠂⣿⠃", "ⅷ½²"];
	for input in inputs {
		for notation in Notation::ALL {
			check_everything(input, notation, &options);
		}
	}
}
