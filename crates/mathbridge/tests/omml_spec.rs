//! Office Math against its specification.
//!
//! The numbers are those of the sections of ECMA-376, *Office Open XML File Formats*, 5th edition, Part 1 (ISO/IEC 29500-1). An expression marked "example" is one that the section gives. What Word does with anything that the standard leaves open is not tested here, because it has not been observed: see `docs/limitations.md`.
//!
//! What the XML is read as is given in LaTeX, whose braces show what is in what.

use Notation::{Latex, Omml};
use mathbridge::{DiagnosticClass, DiagnosticCode, Notation, Options, parse, translate};

fn options() -> Options {
	let mut options = Options::default();
	options.omml.xmlns = false;
	options
}

/// Checks that each is read as the LaTeX beside it, with nothing to report. `«x»` stands for a run with the text `x`.
fn check(cases: &[(&str, &str)]) {
	for &(input, latex) in cases {
		let t = translate(&runs(input), Omml, Latex, &options());
		assert_eq!(t.text(), latex, "{input}");
		assert!(t.is_clean(), "{input}: {:?}", t.diagnostics().collect::<Vec<_>>());
	}
}

fn runs(input: &str) -> String {
	input.replace('«', "<m:r><m:t>").replace('»', "</m:t></m:r>")
}

/// Runs the way Word writes them: digits are upright.
const THREE: &str = "<m:r><m:rPr><m:scr m:val=\"roman\"/><m:sty m:val=\"p\"/></m:rPr><m:t>3</m:t></m:r>";

#[test]
fn formulas_and_runs() {
	check(&[
		// 22.1.2.77, example.
		("<m:oMath>«1+1=2»</m:oMath>", "1+1=2"),
		// 22.1.2.87: how a formula is divided into runs means nothing.
		("«x+1»«2»", "x+12"),
		("«x»«+»«1»«2»", "x+12"),
		("«1»<w:proofErr w:type=\"spellStart\"/>«2»", "12"),
		// 22.1.2.74: text in a formula.
		("<m:r><m:rPr><m:nor/></m:rPr><m:t>rate</m:t></m:r>«=x»", r"\text{rate}=x"),
		// 22.1.2.111: upright letters.
		("<m:r><m:rPr><m:sty m:val=\"p\"/></m:rPr><m:t>sin</m:t></m:r>«x»", r"\sin x"),
		// Without that they are variables.
		("«sin»", "sin"),
		// 22.1.2.58, after the example: a sign that does not combine.
		("«a»<m:r><m:rPr><m:lit/></m:rPr><m:t>/</m:t></m:r>«b»", "a/b"),
		// 22.1.2.13, example: a box is an operator, and prints nothing.
		("«a»<m:box><m:boxPr><m:opEmu m:val=\"1\"/></m:boxPr><m:e>«==»</m:e></m:box>«b»", "a==b"),
	]);
}

#[test]
fn structures() {
	let cube = format!("<m:rad><m:deg>{THREE}</m:deg><m:e>«x»</m:e></m:rad>");
	check(&[
		// 22.1.2.88, example.
		(&cube, r"\sqrt[3]{x}"),
		// 22.1.2.27, example.
		("<m:rad><m:radPr><m:degHide m:val=\"1\"/></m:radPr><m:deg></m:deg><m:e>«x»</m:e></m:rad>", r"\sqrt{x}"),
		// 22.1.2.26: with no degree it is a square root.
		("<m:rad><m:e>«x»</m:e></m:rad>", r"\sqrt{x}"),
		// 22.1.2.118: a fraction has a line if nothing is said.
		("<m:f><m:num>«a»</m:num><m:den>«b»</m:den></m:f>", r"\frac{a}{b}"),
		("<m:f><m:fPr><m:type m:val=\"bar\"/></m:fPr><m:num>«a»</m:num><m:den>«b»</m:den></m:f>", r"\frac{a}{b}"),
		("<m:f><m:fPr><m:type m:val=\"lin\"/></m:fPr><m:num>«a»</m:num><m:den>«b»</m:den></m:f>", "a/b"),
		// 22.1.2.105 and 22.1.2.101, the examples without their misprint.
		("<m:sSup><m:e>«x»</m:e><m:sup>«n»</m:sup></m:sSup>", "x^n"),
		("<m:sSub><m:e>«x»</m:e><m:sub>«n»</m:sub></m:sSub>", "x_n"),
		("<m:sSubSup><m:e>«x»</m:e><m:sub>«m»</m:sub><m:sup>«n»</m:sup></m:sSubSup>", "x_m^n"),
		// 22.1.2.99, example.
		("<m:sPre><m:sub>«1»</m:sub><m:sup>«2»</m:sup><m:e>«A»</m:e></m:sPre>", "{}_1^2A"),
		// 22.1.2.39, example.
		("<m:func><m:fName>«sin»</m:fName><m:e>«x»</m:e></m:func>", r"\sin x"),
	]);
}

#[test]
fn delimiters() {
	check(&[
		// 22.1.2.31: parentheses, and a bar between the parts.
		("<m:d><m:e>«x»</m:e></m:d>", "(x)"),
		("<m:d><m:e>«x»</m:e><m:e>«y»</m:e></m:d>", r"(x\mid y)"),
		("<m:d><m:dPr><m:sepChr m:val=\",\"/></m:dPr><m:e>«x»</m:e><m:e>«y»</m:e></m:d>", "(x,y)"),
		// 22.1.2.10, example.
		("<m:d><m:dPr><m:begChr m:val=\"{\"/><m:endChr m:val=\"}\"/></m:dPr><m:e>«a»</m:e></m:d>", r"\{a\}"),
		// Delimiters can be in a run as well.
		("«(a+b)»", "(a+b)"),
		("«|x|»", "|x|"),
	]);
	// 22.1.2.33: no character, as after a brace that begins several cases. The group is closed, by a delimiter that prints nothing.
	let input = runs("<m:d><m:dPr><m:endChr m:val=\"\"/></m:dPr><m:e>«x»</m:e></m:d>");
	let t = translate(&input, Omml, Latex, &options());
	assert_eq!(t.text(), r"\left(x\right.");
	assert!(!t.parsed().has(DiagnosticClass::Incomplete));
}

#[test]
fn things_over_and_under() {
	check(&[
		// 22.1.2.1, example.
		("<m:acc><m:accPr><m:chr m:val=\"&#771;\"/><m:ctrlPr/></m:accPr><m:e>«a»</m:e></m:acc>", r"\tilde{a}"),
		// 22.1.2.20: a circumflex if nothing is said.
		("<m:acc><m:e>«a»</m:e></m:acc>", r"\hat{a}"),
		// 22.1.2.7, example, and 22.1.2.84.
		("<m:bar><m:barPr><m:pos m:val=\"top\"/></m:barPr><m:e>«a»</m:e></m:bar>", r"\bar{a}"),
		("<m:bar><m:barPr><m:pos m:val=\"bot\"/></m:barPr><m:e>«a»</m:e></m:bar>", r"\underline{a}"),
		// 22.1.2.41, example, and 22.1.2.119, example: a brace below if nothing is said.
		(
			"<m:groupChr><m:groupChrPr><m:chr m:val=\"&#9182;\"/><m:pos m:val=\"top\"/></m:groupChrPr>\
			 <m:e>«x+x»</m:e></m:groupChr>",
			r"\overbrace{x+x}",
		),
		(
			"«a+»<m:groupChr><m:groupChrPr><m:vertJc m:val=\"bot\"/></m:groupChrPr><m:e>«b+c»</m:e></m:groupChr>«+d»",
			r"a+\underbrace{b+c}+d",
		),
		// 22.1.2.54, example.
		(
			"<m:limLow><m:e><m:r><m:rPr><m:sty m:val=\"p\"/></m:rPr><m:t>lim</m:t></m:r></m:e>\
			 <m:lim>«n&#8594;&#8734;»</m:lim></m:limLow>«x»",
			r"\lim_{n\to\infty} x",
		),
		// 22.1.2.56, example, with something on each side.
		(
			"«a»<m:limUpp><m:e>«=»</m:e><m:lim><m:r><m:rPr><m:nor/></m:rPr><m:t>def</m:t></m:r></m:lim></m:limUpp>«b»",
			r"a\overset{\text{def}}{=}b",
		),
	]);
}

#[test]
fn large_operators() {
	check(&[
		// 22.1.2.70, example: an integral from 0 to 1 of x dx, with the differential in a box.
		(
			"<m:nary><m:naryPr><m:chr m:val=\"&#8747;\"/></m:naryPr><m:sub>«0»</m:sub><m:sup>«1»</m:sup>\
			 <m:e>«x»<m:box><m:boxPr><m:diff m:val=\"1\"/></m:boxPr><m:e>«dx»</m:e></m:box></m:e></m:nary>",
			r"\int_0^1xdx",
		),
		// 22.1.2.20: an integral if nothing is said.
		("<m:nary><m:sub>«0»</m:sub><m:sup>«1»</m:sup><m:e>«x»</m:e></m:nary>", r"\int_0^1x"),
		// 22.1.2.53: where the limits are.
		(
			"<m:nary><m:naryPr><m:chr m:val=\"∑\"/><m:limLoc m:val=\"undOvr\"/></m:naryPr>\
			 <m:sub>«1»</m:sub><m:sup>«n»</m:sup><m:e>«x»</m:e></m:nary>",
			r"\sum_1^nx",
		),
		(
			"<m:nary><m:naryPr><m:chr m:val=\"∑\"/><m:limLoc m:val=\"subSup\"/></m:naryPr>\
			 <m:sub>«1»</m:sub><m:sup>«20»</m:sup><m:e>«x»</m:e></m:nary>",
			r"\sum\nolimits_1^{20}x",
		),
		// 22.1.2.113 and 22.1.2.115: limits that are not there.
		(
			"<m:nary><m:naryPr><m:subHide m:val=\"1\"/><m:supHide m:val=\"1\"/></m:naryPr>\
			 <m:sub/><m:sup/><m:e>«x»</m:e></m:nary>",
			r"\int x",
		),
	]);
}

/// What the library does not support is kept as it was written, and reported.
#[test]
fn what_is_not_supported() {
	for (input, what) in [
		// 22.1.2.28, 22.1.2.34, 22.1.2.11, 22.1.2.81, and 22.1.2.60.
		("<m:f><m:fPr><m:type m:val=\"skw\"/></m:fPr><m:num>«a»</m:num><m:den>«b»</m:den></m:f>", "slanted"),
		("<m:eqArr><m:e>«a=b+c»</m:e><m:e>«d+e=f»</m:e></m:eqArr>", "array of equations"),
		("<m:borderBox><m:e>«abc»</m:e></m:borderBox>", "lines around it"),
		("<m:phant><m:e>«y»</m:e></m:phant>", "phantom"),
		("<m:m><m:mr><m:e>«1»</m:e><m:e>«2»</m:e></m:mr></m:m>", "matrix"),
		("<w:r><w:t>x</w:t></w:r>", "<w:r>"),
	] {
		let input = runs(&format!("<m:oMath>{input}</m:oMath>"));
		let t = translate(&input, Omml, Omml, &options());
		let found = t.parsed().diagnostics.iter().find(|d| d.message.contains(what));
		let found = found.unwrap_or_else(|| panic!("{input}: {:?}", t.parsed().diagnostics));
		assert_eq!(found.class(), DiagnosticClass::Unsupported, "{input}");
		assert_eq!(t.text(), input, "it can be written back as it was");
	}
	// 22.1.2.94: a typeface braille has nothing for. The letters are still there.
	let t = translate("<m:r><m:rPr><m:scr m:val=\"monospace\"/></m:rPr><m:t>a</m:t></m:r>", Omml, Latex, &options());
	assert_eq!(t.text(), "a");
	assert!(t.parsed().has(DiagnosticClass::Unsupported));
	// 22.1.2.78, example: two formulas in a paragraph.
	let two = runs("<m:oMathPara><m:oMath>«1+1=2»</m:oMath><m:oMath>«2+2=4»</m:oMath></m:oMathPara>");
	let t = translate(&two, Omml, Latex, &options());
	assert_eq!(t.text(), "1+1=2");
	assert!(t.parsed().has(DiagnosticClass::Unsupported));
}

/// 22.1.2.94 and 22.1.2.111: the typeface of a run, from `<m:scr>`, or bold from `<m:sty>`.
#[test]
fn typefaces() {
	let run = |properties: &str, text: &str| format!("<m:r><m:rPr>{properties}</m:rPr><m:t>{text}</m:t></m:r>");
	for (input, latex) in [
		(run("<m:sty m:val=\"b\"/>", "v"), r"\mathbf{v}"),
		(run("<m:sty m:val=\"bi\"/>", "v"), r"\mathbf{v}"),
		(run("<m:scr m:val=\"double-struck\"/><m:sty m:val=\"p\"/>", "R"), r"\mathbb{R}"),
		(run("<m:scr m:val=\"script\"/>", "L"), r"\mathcal{L}"),
		(run("<m:scr m:val=\"fraktur\"/>", "g"), r"\mathfrak{g}"),
		(run("<m:scr m:val=\"sans-serif\"/>", "h"), r"\mathsf{h}"),
		(run("<m:sty m:val=\"b\"/>", "αx"), r"\boldsymbol{\alpha}\mathbf{x}"),
		(run("", "𝐯"), r"\mathbf{v}"),
		(run("", "𝑥"), "x"),
	] {
		let t = translate(&input, Omml, Latex, &options());
		assert_eq!(t.text(), latex, "{input}");
		assert!(t.parsed().diagnostics.is_empty(), "{input}: {:?}", t.parsed().diagnostics);
	}
	// Bold and another face: the other face is kept.
	let input = run("<m:scr m:val=\"fraktur\"/><m:sty m:val=\"b\"/>", "g");
	let t = translate(&input, Omml, Latex, &options());
	assert_eq!(t.text(), r"\mathfrak{g}");
	assert!(t.parsed().has(DiagnosticClass::Unsupported));
}

/// An empty part is where Word shows a dotted box. 22.1.2.32.
#[test]
fn empty_parts() {
	for (input, latex, code) in [
		("<m:f><m:num>«2»</m:num><m:den/></m:f>", r"\frac{2}{}", DiagnosticCode::MissingDenominator),
		("<m:sSup><m:e>«x»</m:e><m:sup/></m:sSup>", "x^{}", DiagnosticCode::MissingScript),
		("<m:rad><m:deg/><m:e>«x»</m:e></m:rad>", r"\sqrt[]{x}", DiagnosticCode::MissingIndex),
		("<m:nary><m:sub>«0»</m:sub><m:sup/><m:e>«x»</m:e></m:nary>", r"\int_0^{}x", DiagnosticCode::MissingScript),
		("<m:func><m:fName>«sin»</m:fName><m:e/></m:func>", r"\sin", DiagnosticCode::MissingOperand),
	] {
		let t = translate(&runs(input), Omml, Latex, &options());
		assert_eq!(t.text(), latex, "{input}");
		assert!(t.parsed().diagnostics.iter().any(|d| d.code == code), "{input}: {:?}", t.parsed().diagnostics);
		assert!(t.parsed().has(DiagnosticClass::Incomplete), "{input}");
	}
}

/// What is written for each structure.
#[test]
fn written() {
	for (latex, omml) in [
		(r"\frac{a}{b}", "<m:f><m:num>«a»</m:num><m:den>«b»</m:den></m:f>"),
		(r"\sqrt{x}", "<m:rad><m:radPr><m:degHide m:val=\"1\"/></m:radPr><m:deg></m:deg><m:e>«x»</m:e></m:rad>"),
		(r"\sqrt[3]{x}", "<m:rad><m:deg>«3»</m:deg><m:e>«x»</m:e></m:rad>"),
		("x_m^n", "<m:sSubSup><m:e>«x»</m:e><m:sub>«m»</m:sub><m:sup>«n»</m:sup></m:sSubSup>"),
		("(x)", "<m:d><m:e>«x»</m:e></m:d>"),
		("[x)", "<m:d><m:dPr><m:begChr m:val=\"[\"/><m:endChr m:val=\")\"/></m:dPr><m:e>«x»</m:e></m:d>"),
		(r"\hat{a}", "<m:acc><m:accPr><m:chr m:val=\"\u{302}\"/></m:accPr><m:e>«a»</m:e></m:acc>"),
		("a-b", "«a−b»"),
		// A sum holds what follows it up to the next sign, and an integral goes on past that.
		(
			r"\sum_{k=1}^nk+1",
			"<m:nary><m:naryPr><m:chr m:val=\"∑\"/><m:limLoc m:val=\"undOvr\"/></m:naryPr><m:sub>«k=1»</m:sub>\
			 <m:sup>«n»</m:sup><m:e>«k»</m:e></m:nary>«+1»",
		),
		(
			r"\int_0^1x+1dx=2",
			"<m:nary><m:naryPr><m:chr m:val=\"∫\"/><m:limLoc m:val=\"subSup\"/></m:naryPr><m:sub>«0»</m:sub>\
			 <m:sup>«1»</m:sup><m:e>«x+1dx»</m:e></m:nary>«=2»",
		),
		// Nothing follows, so there is nothing to ask for.
		(r"\sum_1", "<m:limLow><m:e>«∑»</m:e><m:lim>«1»</m:lim></m:limLow>"),
		(
			r"\sin x",
			"<m:func><m:fName><m:r><m:rPr><m:sty m:val=\"p\"/></m:rPr><m:t>sin</m:t></m:r></m:fName>\
			 <m:e>«x»</m:e></m:func>",
		),
	] {
		let t = translate(latex, Latex, Omml, &options());
		assert_eq!(t.text(), format!("<m:oMath>{}</m:oMath>", runs(omml)), "{latex}");
	}
}

/// Character references, and characters that XML cannot have at all: one of those would keep Word from opening the document.
#[test]
fn characters() {
	check(&[("«a&lt;b»", "a<b"), ("«a&#60;b»", "a<b")]);
	assert!(parse(&runs("«a&nbsp;b»"), Omml, &options()).has(DiagnosticClass::Unsupported));
	let t = translate("a\u{1}<b", Latex, Omml, &options());
	assert!(!t.text().contains('\u{1}'), "{}", t.text());
	assert!(t.text().contains('\u{FFFD}') && t.text().contains("&lt;"), "{}", t.text());
	assert!(t.rendered().diagnostics.iter().any(|d| d.code == DiagnosticCode::NotRepresentable));
}
