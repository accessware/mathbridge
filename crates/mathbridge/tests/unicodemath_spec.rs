//! UnicodeMath against Unicode Technical Note 28, version 3.3.
//!
//! The expectations were worked out by reading the note, section by section, and UnicodeMathML, the reference implementation it links to, where the note leaves something open. Word's own behaviour, which is what people will use, has still to be compared.
//!
//! What UnicodeMath is read as is given in LaTeX, whose braces show what is in what.

use Notation::{Latex, UnicodeMath};
use mathbridge::{DiagnosticClass, Notation, Options, parse, translate};

/// Checks that each UnicodeMath is read as the LaTeX beside it, with nothing to report.
fn check(cases: &[(&str, &str)]) {
	let options = Options::default();
	for &(input, latex) in cases {
		let t = translate(input, UnicodeMath, Latex, &options);
		assert_eq!(t.text(), latex, "{input}");
		assert!(t.is_clean(), "{input}: {:?}", t.diagnostics().collect::<Vec<_>>());
	}
}

/// Section 2.1. An operand is letters and digits side by side, and brackets that are all there is of one are not printed, unless there are two pairs.
#[test]
fn fractions() {
	check(&[
		("abc/d", r"\frac{abc}{d}"),
		("(a+c)/d", r"\frac{a+c}{d}"),
		("((a+c))/d", r"\frac{(a+c)}{d}"),
		("a+b/c", r"a+\frac{b}{c}"),
		("1/2/3", r"\frac{\frac{1}{2}}{3}"),
		("2x/3", r"\frac{2x}{3}"),
		("1/2 x", r"\frac{1}{2}x"),
		("n!/k!", r"\frac{n!}{k!}"),
		(r"a\/b", "a/b"),
	]);
}

/// Section 2.2. A script is an operand, or what brackets hold; scripts go from right to left; and a comma or a full stop with a letter or a digit after it is part of a subscript.
#[test]
fn scripts() {
	check(&[
		("a^b", "a^b"),
		("δ_μν", r"\delta_{\mu\nu}"),
		("δ_(μ+ν)", r"\delta_{\mu+\nu}"),
		("x^2y", "x^{2y}"),
		("x^2 y", "x^2y"),
		("a_1 b_2", "a_1b_2"),
		("a^b^c", "a^{b^c}"),
		("a_b_c", "a_{b_c}"),
		("a^b_c", "a_c^b"),
		("x_(n+1)^2", "x_{n+1}^2"),
		("a_i,j", "a_{i,j}"),
		("e^-x", "e^{-x}"),
		("f'(x)", "f'(x)"),
		("x''", "x''"),
	]);
}

/// Section 3.12: the superscript and subscript characters of Unicode.
#[test]
fn unicode_scripts() {
	check(&[("x²+y²=z²", "x^2+y^2=z^2"), ("a₁₂", "a_{12}"), ("eⁿ", "e^n")]);
}

/// Section 3.14: a comma between digits has the spacing of text. Before three digits it groups those of one numeral.
#[test]
fn commas_between_digits() {
	check(&[("1,000,000", "1{,}000{,}000"), ("[0,1]", "[0,1]"), ("(1,234,5)", "(1{,}234,5)")]);
	let t = translate("(1,234)", Latex, UnicodeMath, &Options::default());
	assert_eq!(t.text(), "(1, 234)");
}

/// Section 2.3. A space ends an operand, and is not printed.
#[test]
fn spaces() {
	check(&[("\\alpha x", r"\alpha x"), ("a b", "ab"), ("x^2 y^2", "x^2y^2")]);
}

/// Section 3.1. Brackets need not match, and `├` and `┤` make what follows them a left or a right one, or none.
#[test]
fn delimiters() {
	check(&[
		("[0,1)", "[0,1)"),
		("(a+b)", "(a+b)"),
		("|x|+|y|", "|x|+|y|"),
		("||x|-|y||", "||x|-|y||"),
		("2|x|", "2|x|"),
		("〖a+b〗^2", "{a+b}^2"),
		("├(a┤]", "(a]"),
	]);
	let unclosed = parse("(a+b", UnicodeMath, &Options::default());
	assert!(unclosed.diagnostics.iter().any(|d| d.class() == DiagnosticClass::Incomplete));
}

/// Section 3.2: a backslash before a sign makes it only that sign.
#[test]
fn literal_signs() {
	check(&[(r"a\/b", "a/b"), (r"\_", r"\_\_\_")]);
}

/// Section 3.3: prescripts, and what goes under and over.
#[test]
fn prescripts_and_limits() {
	check(&[
		("(_2^4)He", "{}_2^4He"),
		("_2^4 He", "{}_2^4He"),
		("x┬a", r"\underset{a}{x}"),
		("x┴a", r"\overset{a}{x}"),
	]);
}

/// Section 3.4: n-ary operators, with `▒` or a space before what they apply to.
#[test]
fn nary_operators() {
	check(&[
		("∑_(k=1)^n▒a_k", r"\sum_{k=1}^na_k"),
		("∑_(k=1)^n a_k", r"\sum_{k=1}^na_k"),
		("∫_0^1 x dx", r"\int_0^1xdx"),
		("∏_i a_i", r"\prod_ia_i"),
	]);
}

/// Section 3.5: function names, with U+2061, a space, or brackets after them, and scripts on them.
#[test]
fn functions() {
	check(&[
		("sin⁡x", r"\sin x"),
		("sin x", r"\sin x"),
		("sin(x)", r"\sin(x)"),
		("sin^2⁡x+cos^2⁡x=1", r"\sin^2 x+\cos^2 x=1"),
		("lim_(n→∞) a_n", r"\lim_{n\to\infty} a_n"),
		("log_2 x", r"\log_2 x"),
	]);
}

/// Section 3.6: roots.
#[test]
fn roots() {
	check(&[
		("√(x+1)", r"\sqrt{x+1}"),
		("√x", r"\sqrt{x}"),
		("∛x", r"\sqrt[3]{x}"),
		("∜x", r"\sqrt[4]{x}"),
		("√(n&x)", r"\sqrt[n]{x}"),
		(r"\root n\of x", r"\sqrt[n]{x}"),
		(r"\sqrt (a+b)", r"\sqrt{a+b}"),
	]);
}

/// Sections 3.8 and 3.10: brackets over and under an expression, bars, and accents.
#[test]
fn marks() {
	check(&[
		("x̂", r"\hat{x}"),
		("x\u{0307}", r"\dot{x}"),
		("(a+b)̂", r"\widehat{a+b}"),
		("¯x", r"\bar{x}"),
		("¯(AB)", r"\overline{AB}"),
		("▁x", r"\underline{x}"),
		("⏞(a+b)^n", r"\overbrace{a+b}^n"),
		("⏟(a+b)_n", r"\underbrace{a+b}_n"),
	]);
}

/// Section 3.11: the double-struck italic letters of calculus are the letters.
#[test]
fn differentials() {
	check(&[("ⅆx", "dx"), ("ⅇ^x", "e^x")]);
}

/// Section 3.15: text in quotation marks.
#[test]
fn text() {
	check(&[(r#""if "x>0"#, r"\text{if }x>0"), (r#""an x" y"#, r"\text{an x }y")]);
}

/// Sections 3.11 and 4.1: shorthands for signs, and `/` before a sign, which puts a stroke through it.
#[test]
fn shorthands() {
	check(&[
		("a<=b", r"a\le b"),
		("a>=b", r"a\ge b"),
		("a/=b", r"a\ne b"),
		("a+-b", r"a\pm b"),
		("x->0", r"x\to0"),
		("a/<b", r"a\not<b"),
		("a/∈B", r"a\notin B"),
		(r"a+\-b", "a+-b"),
	]);
}

/// Appendix B: keywords, with the space after one taken with it.
#[test]
fn keywords() {
	check(&[
		(r"\alpha+\beta", r"\alpha+\beta"),
		(r"\infty", r"\infty"),
		(r"a\le b", r"a\le b"),
		(r"\sum_k a_k", r"\sum_ka_k"),
		(r"x\in A", r"x\in A"),
	]);
	let unknown = parse(r"\nosuchkeyword", UnicodeMath, &Options::default());
	assert!(unknown.diagnostics.iter().any(|d| d.class() == DiagnosticClass::Unsupported));
	let partial = parse(r"x+\alph", UnicodeMath, &Options::default());
	assert!(partial.diagnostics.iter().any(|d| d.class() == DiagnosticClass::Incomplete));
}

/// What Word writes when an equation is copied as text: letters in math italic, U+2212 for minus, U+2061 after a function name, and `▒`.
#[test]
fn as_word_writes_it() {
	check(&[
		("𝑥^2+𝑦^2=𝑧^2", "x^2+y^2=z^2"),
		("𝑎−𝑏", "a-b"),
		("∑_(𝑘=1)^𝑛▒𝑎_𝑘", r"\sum_{k=1}^na_k"),
		("sin⁡𝑥", r"\sin x"),
		("𝑓(𝑥)=√(𝑥^2+1)", r"f(x)=\sqrt{x^2+1}"),
		("ℎ𝜈", r"h\nu"),
		("𝐯", r"\mathbf{v}"),
	]);
}

/// What the tree has nothing for is kept as it is written and reported, and written back the same.
#[test]
fn unsupported_structures_are_kept() {
	let options = Options::default();
	for input in ["▭(x)", "✎(red&x)", "x#(1)"] {
		let parsed = parse(input, UnicodeMath, &options);
		assert!(parsed.diagnostics.iter().any(|d| d.class() == DiagnosticClass::Unsupported), "{input}");
		assert_eq!(translate(input, UnicodeMath, UnicodeMath, &options).text(), input, "{input}");
	}
}

/// What is written for each LaTeX, and that it is read back as the same.
#[test]
fn written_from_latex() {
	let options = Options::default();
	for (latex, unicodemath) in [
		(r"\frac{a+b}{2}", "(a+b)/2"),
		(r"\frac{(a+b)}{2}", "((a+b))/2"),
		(r"\frac{1}{\frac{a}{b}}", "1/(a/b)"),
		(r"\frac{\frac{a}{b}}{c}", "a/b/c"),
		("x^{2}y", "x^2 y"),
		("x_{n+1}^{2}", "x_(n+1)^2"),
		(r"\sqrt{x+1}+\sqrt[3]{x}+\sqrt[n]{y}", "√(x+1)+∛x+√(n&y)"),
		(r"\sum_{k=1}^{n} a_k", "∑_(k=1)^n a_k"),
		(r"\int_0^1 x\,dx", "∫_0^1 xdx"),
		(r"\lim_{n\to\infty} a_n", "lim_(n→∞) a_n"),
		(r"\sin^2 x+\cos^2 x=1", "sin^2 x+cos^2 x=1"),
		(r"\sin\frac{x}{2}", "sin 〖x/2〗"),
		(r"\sin(x)", "sin(x)"),
		(r"\hat{x}+\bar{y}+\vec{v}+\overline{AB}", "x̂+¯y+v⃗+¯(AB)"),
		(r"\overbrace{a+b}^{n}", "⏞(a+b)^n"),
		(r"a \le b \ne c", "a≤b≠c"),
		("f'(x)=2x", "f'(x)=2x"),
		(r"\text{if } x>0", r#""if "x>0"#),
		(r"\{x \mid x>0\}", "{x∣x>0}"),
		("e^{-x^2}", "e^(-x^2)"),
		("a-b", "a-b"),
		("x/y", r"x\/y"),
		(r"x^2 \frac{1}{2}", "x^2 1/2"),
		(r"\mathbb{R}^n", "ℝ^n"),
		("f(x)|_a^b", "f(x)|_a^b"),
		("a+{-b}", "a+\\-b"),
	] {
		let t = translate(latex, Latex, UnicodeMath, &options);
		assert_eq!(t.text(), unicodemath, "{latex}");
		assert!(t.is_clean(), "{latex}: {:?}", t.diagnostics().collect::<Vec<_>>());
		let back = translate(unicodemath, UnicodeMath, Latex, &options);
		assert_eq!(back.text(), translate(latex, Latex, Latex, &options).text(), "{unicodemath}");
	}
}

/// Letters side by side that spell a function name are kept apart by a space with no width, so that they are not read as the name.
#[test]
fn letters_that_spell_a_name() {
	let options = Options::default();
	let t = translate("s i n", Latex, UnicodeMath, &options);
	assert_eq!(t.text(), "s\u{200B}i\u{200B}n");
	assert_eq!(translate(t.text(), UnicodeMath, Latex, &options).text(), "sin");
}

/// Trees that the property tests found written wrong, each now read back as it was.
#[test]
fn found_by_the_property_tests() {
	let options = Options::default();
	for (latex, unicodemath) in [
		(r"\sqrt[\ldots_0]{0}", "√(…_0&0)"),
		(r"a={}_2^4He", "a= _2^4 He"),
		(r"a\overset{1{,}000}{=}0", "a=┴1,000 0"),
		(r"(\sqrt[\square']{0})", "(√(□'&0))"),
		(r"\square(x)", "□ (x)"),
		(r"{\sin^0}^0", "〖sin^0〗^0"),
		(r"\overline{\hat{x}}", "¯x̂"),
		("x_{n!}", "x_(n!)"),
		("x_n!", "x_n!"),
	] {
		let t = translate(latex, Latex, UnicodeMath, &options);
		assert_eq!(t.text(), unicodemath, "{latex}");
		assert!(t.is_clean(), "{latex}: {:?}", t.diagnostics().collect::<Vec<_>>());
		let back = translate(unicodemath, UnicodeMath, Latex, &options);
		assert_eq!(back.text(), translate(latex, Latex, Latex, &options).text(), "{unicodemath}");
	}
	// An escaped prime is a sign, and reading it takes it.
	let t = translate(r"a\'", UnicodeMath, Latex, &options);
	assert!(!t.text().is_empty());
}
