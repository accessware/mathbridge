//! AsciiMath against its own documentation.
//!
//! There are two sources, both published by the AsciiMath project:
//!
//! * the site, <https://asciimath.org>: its tables of symbols, its special cases, and its grammar; and
//! * the reference implementation, `ASCIIMathML.js` 2.5.2, which settles what the site leaves open. Functions are named after the ones there.
//!
//! The expectations were worked out by reading those. The output of the reference implementation was compared separately: see `docs/comparisons.md`.
//!
//! What AsciiMath is read as is given in LaTeX, whose braces show what is in what.

use Notation::{AsciiMath, Latex};
use mathbridge::{DiagnosticClass, DiagnosticCode, NodeKind, Notation, Options, parse, translate};

/// Checks that each AsciiMath is read as the LaTeX beside it, with nothing to report.
fn check(cases: &[(&str, &str)]) {
	let options = Options::default();
	for &(input, latex) in cases {
		let t = translate(input, AsciiMath, Latex, &options);
		assert_eq!(t.text(), latex, "{input}");
		assert!(t.is_clean(), "{input}: {:?}", t.diagnostics().collect::<Vec<_>>());
	}
}

/// The tables of the site: each symbol, the TeX name it gives for it if there is one, and the sign or letter. Both names are read alike, with or without a backslash.
const SYMBOLS: &[(&str, &str, &str)] = &[
	// Operation symbols.
	("+", "", "+"),
	("-", "", "−"),
	("*", "cdot", "⋅"),
	("**", "ast", "∗"),
	("//", "", "/"),
	(r"\\", "backslash", "∖"),
	(r"\\", "setminus", "∖"),
	("xx", "times", "×"),
	("-:", "div", "÷"),
	("@", "circ", "∘"),
	("sum", "", "∑"),
	("prod", "", "∏"),
	("^^", "wedge", "∧"),
	("^^^", "bigwedge", "⋀"),
	("vv", "vee", "∨"),
	("vvv", "bigvee", "⋁"),
	("nn", "cap", "∩"),
	("nnn", "bigcap", "⋂"),
	("uu", "cup", "∪"),
	("uuu", "bigcup", "⋃"),
	// Miscellaneous symbols.
	("int", "", "∫"),
	("+-", "pm", "±"),
	("O/", "emptyset", "∅"),
	("oo", "infty", "∞"),
	("del", "partial", "∂"),
	("grad", "nabla", "∇"),
	("/_", "angle", "∠"),
	("/_\\", "triangle", "△"),
	("square", "", "□"),
	("...", "ldots", "…"),
	("cdots", "", "⋯"),
	("frown", "", "⌒"),
	// Relation symbols.
	("=", "", "="),
	("!=", "ne", "≠"),
	("<", "lt", "<"),
	(">", "gt", ">"),
	("<=", "le", "≤"),
	(">=", "ge", "≥"),
	("in", "", "∈"),
	("!in", "notin", "∉"),
	("sub", "subset", "⊂"),
	("sup", "supset", "⊃"),
	("sube", "subseteq", "⊆"),
	("supe", "supseteq", "⊇"),
	("mlt", "ll", "≪"),
	("mgt", "gg", "≫"),
	("-=", "equiv", "≡"),
	("~=", "cong", "≅"),
	("~~", "approx", "≈"),
	("prop", "propto", "∝"),
	// Logical symbols.
	(":.", "therefore", "∴"),
	(":'", "because", "∵"),
	("_|_", "bot", "⟂"),
	("not", "neg", "¬"),
	("=>", "implies", "⇒"),
	("<=>", "iff", "⇔"),
	("AA", "forall", "∀"),
	("EE", "exists", "∃"),
	// Arrows.
	("uarr", "uparrow", "↑"),
	("darr", "downarrow", "↓"),
	("rarr", "rightarrow", "→"),
	("->", "to", "→"),
	("|->", "mapsto", "↦"),
	("larr", "leftarrow", "←"),
	("harr", "leftrightarrow", "↔"),
	("rArr", "Rightarrow", "⇒"),
	("lArr", "Leftarrow", "⇐"),
	("hArr", "Leftrightarrow", "⇔"),
	// Greek letters.
	("alpha", "", "α"),
	("beta", "", "β"),
	("gamma", "", "γ"),
	("Gamma", "", "Γ"),
	("delta", "", "δ"),
	("Delta", "", "Δ"),
	("epsilon", "", "ε"),
	("varepsilon", "", "ε"),
	("zeta", "", "ζ"),
	("eta", "", "η"),
	("theta", "", "θ"),
	("Theta", "", "Θ"),
	("vartheta", "", "ϑ"),
	("iota", "", "ι"),
	("kappa", "", "κ"),
	("lambda", "", "λ"),
	("Lambda", "", "Λ"),
	("mu", "", "μ"),
	("nu", "", "ν"),
	("xi", "", "ξ"),
	("Xi", "", "Ξ"),
	("pi", "", "π"),
	("Pi", "", "Π"),
	("rho", "", "ρ"),
	("sigma", "", "σ"),
	("Sigma", "", "Σ"),
	("tau", "", "τ"),
	("upsilon", "", "υ"),
	("phi", "", "ϕ"),
	("Phi", "", "Φ"),
	("varphi", "", "φ"),
	("chi", "", "χ"),
	("psi", "", "ψ"),
	("Psi", "", "Ψ"),
	("omega", "", "ω"),
	("Omega", "", "Ω"),
];

#[test]
fn the_symbols_of_the_site() {
	let options = Options::default();
	for &(name, tex, sign) in SYMBOLS {
		let backslash = format!("\\{tex}");
		for input in [name, tex, &backslash].into_iter().filter(|input| !matches!(*input, "" | "\\")) {
			let parsed = parse(input, AsciiMath, &options);
			let items = parsed.tree().row_items().unwrap_or_default();
			assert!(
				matches!(items, [only] if matches!(&only.kind,
					NodeKind::Operator(text) | NodeKind::Identifier(text) if text == sign)),
				"{input:?} is {}",
				parsed.tree()
			);
		}
	}
}

/// The symbols of the site that the tree has nothing for. They are kept, and reported as unsupported.
#[test]
fn the_symbols_that_are_not_supported() {
	let options = Options::default();
	let names = "*** star |>< ltimes ><| rtimes |><| bowtie \
	             aleph vdots ddots diamond -< prec -<= preceq >- succ >-= succeq TT top |-- \
	             vdash |== models >-> rightarrowtail ->> twoheadrightarrow >->> twoheadrightarrowtail \
	             sech csch dim gcd lcm lub glb";
	for name in names.split_whitespace() {
		let parsed = parse(name, AsciiMath, &options);
		let items = parsed.tree().row_items().unwrap_or_default();
		assert!(
			matches!(items, [only] if matches!(&only.kind, NodeKind::Unknown { text, .. } if text == name)),
			"{name:?} is {}",
			parsed.tree()
		);
		assert!(parsed.has(DiagnosticClass::Unsupported), "{name:?}");
	}
	// These apply to what comes after them, which is kept too.
	for name in ["cancel", "color(red)", "bbsf", "bbfr"] {
		let parsed = parse(&format!("{name}(x)"), AsciiMath, &options);
		let items = parsed.tree().row_items().unwrap_or_default();
		assert!(
			matches!(items, [sign, x] if matches!(&sign.kind, NodeKind::Unknown { text, .. } if text == name)
				&& matches!(&x.kind, NodeKind::Identifier(x) if x == "x")),
			"{name:?} is {}",
			parsed.tree()
		);
		assert!(parsed.has(DiagnosticClass::Unsupported), "{name:?}");
	}
}

/// The symbols that put letters in a typeface, and those for sets of numbers, which are letters in double-struck type.
#[test]
fn typefaces() {
	let options = Options::default();
	for (input, letters) in [
		("bb(v)", "𝐯"),
		("bb v", "𝐯"),
		("mathbf(v)", "𝐯"),
		("bbb(R)", "ℝ"),
		("mathbb R", "ℝ"),
		("cc(L)", "ℒ"),
		("mathcal(L)", "ℒ"),
		("fr(g)", "𝔤"),
		("mathfrak(g)", "𝔤"),
		("sf(h)", "𝗁"),
		("mathsf(h)", "𝗁"),
		("bb(alpha)", "𝛂"),
		("bb(AB)", "𝐀𝐁"),
		("CC", "ℂ"),
		("NN", "ℕ"),
		("QQ", "ℚ"),
		("RR", "ℝ"),
		("ZZ", "ℤ"),
	] {
		let parsed = parse(input, AsciiMath, &options);
		let items = parsed.tree().row_items().unwrap_or_default();
		let found: String = items
			.iter()
			.map(|item| match &item.kind {
				NodeKind::Identifier(text) => text.as_str(),
				_ => "?",
			})
			.collect();
		assert_eq!(found, letters, "{input:?} is {}", parsed.tree());
		assert_eq!(parsed.diagnostics.len(), 0, "{input:?}");
	}
	// Numerals are in the face too.
	let parsed = parse("bb(0)", AsciiMath, &options);
	assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
	assert!(matches!(parsed.tree().row_items(), Some([n]) if matches!(&n.kind, NodeKind::Number(t) if t == "𝟎")));
	// Anything but letters and numerals is read as it is, and that is reported.
	let parsed = parse("bb(+)", AsciiMath, &options);
	assert!(parsed.has(DiagnosticClass::Unsupported));
}

#[test]
fn the_examples_of_the_site() {
	check(&[
		// Miscellaneous symbols.
		("2/3", r"\frac{2}{3}"),
		("frac{2}{3}", r"\frac{2}{3}"),
		("2^3", "2^3"),
		("sqrt x", r"\sqrt{x}"),
		("root(3)(x)", r"\sqrt[3]{x}"),
		("|...|", r"|\ldots|"),
		("|ldots|", r"|\ldots|"),
		("|cdots|", r"|\cdots|"),
		("\"hi\"", r"\text{hi}"),
		("text(hi)", r"\text{hi}"),
		("abs(x)", "|x|"),
		// Accents.
		("hat x", r"\hat{x}"),
		("bar x", r"\bar{x}"),
		("overline x", r"\bar{x}"),
		("ul x", r"\underline{x}"),
		("underline x", r"\underline{x}"),
		("vec x", r"\vec{x}"),
		("tilde x", r"\tilde{x}"),
		("dot x", r"\dot{x}"),
		("ddot x", r"\ddot{x}"),
		("ubrace(1+2)", r"\underbrace{1+2}"),
		("underbrace(1+2)", r"\underbrace{1+2}"),
		("obrace(1+2)", r"\overbrace{1+2}"),
		("overbrace(1+2)", r"\overbrace{1+2}"),
		("overarc(AB)", r"\overset{\frown}{AB}"),
		("overparen(AB)", r"\overset{\frown}{AB}"),
		("a overset(x)(=) b", r"a\overset{x}{=}b"),
		("a underset(x)(=) b", r"a\underset{x}{=}b"),
		// Special cases.
		("int_0^1 f(x)dx", r"\int_0^1f(x)dx"),
		("f'(x) = dy/dx", r"f'(x)=\frac{dy}{dx}"),
		("(dq)/(dp)", r"\frac{dq}{dp}"),
		("lim_(N->oo) sum_(i=0)^N i", r"\lim_{N\to\infty} \sum_{i=0}^Ni"),
		("ubrace(1+2+3+4)_(\"4 terms\")", r"\underbrace{1+2+3+4}_{4\text{ terms}}"),
		("obrace(1+2+3+4)^(\"4 terms\")", r"\overbrace{1+2+3+4}^{4\text{ terms}}"),
	]);
}

/// The standard functions of the site that the tree knows.
#[test]
fn function_names() {
	for name in "sin cos tan sec csc cot arcsin arccos arctan sinh cosh tanh coth exp log ln det min max lim".split(' ')
	{
		check(&[(&format!("{name} x"), &format!("\\{name} x"))]);
	}
}

/// `S ::= v | lEr | uS | bSS`, `I ::= S_S | S^S | S_S^S | S`, and `E ::= IE | I/I`.
#[test]
fn the_grammar() {
	check(&[
		// What a symbol of one argument applies to is an `S`, so a script is not in it, and neither is what comes after.
		("sqrt x^2", r"\sqrt{x}^2"),
		("sqrt(x^2)", r"\sqrt{x^2}"),
		("sqrt sqrt x y", r"\sqrt{\sqrt{x}}y"),
		("sqrt ab", r"\sqrt{a}b"),
		("bar hat x", r"\overline{\hat{x}}"),
		("frac a b c", r"\frac{a}{b}c"),
		("root 3 sqrt x", r"\sqrt[3]{\sqrt{x}}"),
		// A numeral is one symbol.
		("sqrt 12", r"\sqrt{12}"),
		("x^12", "x^{12}"),
		// A script is an `S` too.
		("x^sqrt y", r"x^{\sqrt{y}}"),
		("x^ab", "x^ab"),
		("x_i^2", "x_i^2"),
		// What is over and under the line is an `I`.
		("a/b^c", r"\frac{a}{b^c}"),
		("a_1/b_2 c", r"\frac{a_1}{b_2}c"),
		("ab/cd", r"a\frac{b}{c}d"),
		("sqrt x/2", r"\frac{\sqrt{x}}{2}"),
		("1/sqrt 2", r"\frac{1}{\sqrt{2}}"),
		("(a)(b)/c", r"(a)\frac{b}{c}"),
		("2 1/2", r"2\frac{1}{2}"),
	]);
}

/// `AMremoveBrackets`: round, square, and curly brackets around an argument, a script, or a part of a fraction group it and are not printed.
#[test]
fn brackets_that_group() {
	check(&[
		("(a+b)/(c+d)", r"\frac{a+b}{c+d}"),
		("[a+b]/{c+d}", r"\frac{a+b}{c+d}"),
		("(a+b]/c", r"\frac{a+b}{c}"),
		("x^{n+1}", "x^{n+1}"),
		("x_[n+1]", "x_{n+1}"),
		("sqrt[x+1]", r"\sqrt{x+1}"),
		("bar{x+1}", r"\overline{x+1}"),
		("abs[x+1]", "|x+1|"),
		("((a))/b", r"\frac{(a)}{b}"),
		("sqrt((a))", r"\sqrt{(a)}"),
		// Only those around all of it.
		("(a)^2/b", r"\frac{(a)^2}{b}"),
		("1/(a)^2", r"\frac{1}{(a)^2}"),
		("f(a)/b", r"\frac{f(a)}{b}"),
		("|a|/b", r"\frac{|a|}{b}"),
		// Invisible brackets group, and leave those in them alone.
		("{:a+b:}/c", r"\frac{a+b}{c}"),
		("{:(a):}/b", r"\frac{(a)}{b}"),
		("{:a+b:}^2", "{a+b}^2"),
		("{::}_1 x", "{}_1x"),
		// Anywhere else brackets are printed, and any two make a pair.
		("(a)b", "(a)b"),
		("[a)b", "[a)b"),
	]);
	// An invisible right bracket closes a visible left one.
	let t = translate("(a:}+b", AsciiMath, AsciiMath, &Options::default());
	assert_eq!(t.parsed().tree().to_string(), r#"(row (group "(" (row (id "a")) unclosed) (op "+") (id "b"))"#);
	assert_eq!(t.text(), "(a:}+b");
}

/// `AMparseSexpr` and `AMparseIexpr`: a function name goes with what comes after it.
#[test]
fn functions_apply_to_what_comes_next() {
	check(&[
		("sin x/2", r"\frac{\sin x}{2}"),
		("sin(x)/2", r"\frac{\sin(x)}{2}"),
		("sin sqrt x/2", r"\frac{\sin \sqrt{x}}{2}"),
		("sin cos x/2", r"\frac{\sin \cos x}{2}"),
		("sqrt sin x", r"\sqrt{\sin x}"),
		// The script is printed after the argument.
		("sin x^2", r"\sin x^2"),
		("sin x^2/3", r"\frac{\sin x^2}{3}"),
		// With scripts of its own, it goes with the next `I`.
		("sin^2 x/3", r"\frac{\sin^2 x}{3}"),
		("log_2 x^2/3", r"\frac{\log_2 x^2}{3}"),
		// Nothing before one of `^_/|,` is an argument.
		("sin/2", r"\frac{\sin}{2}"),
		("sin|x|/2", r"\sin \frac{|x|}{2}"),
		// `f` and `g` go only with brackets.
		("f(x)/2", r"\frac{f(x)}{2}"),
		("g(x)/2", r"\frac{g(x)}{2}"),
		("f x/2", r"f\frac{x}{2}"),
		("f_1(x)/2", r"\frac{f_1(x)}{2}"),
		("f_1 x/2", r"f_1\frac{x}{2}"),
		// No other letter does. The brackets are then all that is over the line, and are not printed.
		("h(x)/2", r"h\frac{x}{2}"),
		// `lim`, `min`, and `max` are not functions here.
		("lim x/2", r"\lim \frac{x}{2}"),
		("min_x x/2", r"\min_x \frac{x}{2}"),
	]);
}

/// The site: "For variables other than x,y,z, or t you will need grouping symbols".
#[test]
fn differentials() {
	check(&[
		("dx/dt", r"\frac{dx}{dt}"),
		("dq/dp", r"d\frac{q}{d}p"),
		("d x/d t", r"d\frac{x}{d}t"),
		("dx^2", "dx^2"),
		("xdx", "xdx"),
	]);
}

/// `AMgetSymbol`: a minus sign straight after `^`, `_`, or `/` goes with what comes after it, if there is no space between them.
#[test]
fn negative_scripts() {
	check(&[
		("x^-1 y", "x^{-1}y"),
		("x^-1/2", r"\frac{x^{-1}}{2}"),
		("1/-2", r"\frac{1}{-2}"),
		("x_-n^2", "x_{-n}^2"),
		("x^(-1)", "x^{-1}"),
	]);
	let t = translate("10^- 3", AsciiMath, Latex, &Options::default());
	assert_eq!(t.text(), "10^{-}3");
	let t = translate("10^+3", AsciiMath, Latex, &Options::default());
	assert_eq!(t.text(), "10^{+}3");
}

/// `UNDEROVER` and `UNARYUNDEROVER`: what has its scripts over and under it.
#[test]
fn limits() {
	let options = Options::default();
	for (input, over_and_under) in [
		("sum_1 x", true),
		("prod_1 x", true),
		("nnn_1 x", true),
		("lim_1 x", true),
		("max_1 x", true),
		("ubrace(a)_1 x", true),
		("int_1 x", false),
		("det_1 x", false),
		("log_1 x", false),
		("uu_1 x", false),
		// In brackets it is like anything else.
		("{:sum:}_1 x", false),
	] {
		let parsed = parse(input, AsciiMath, &options);
		let first = &parsed.tree().row_items().unwrap_or_default()[0].kind;
		assert_eq!(matches!(first, NodeKind::Modified { .. }), over_and_under, "{input}: {}", parsed.tree());
		assert_eq!(matches!(first, NodeKind::Scripts { .. }), !over_and_under, "{input}: {}", parsed.tree());
	}
}

/// `LEFTRIGHT`: a bar with a partner is an absolute value, and one without is a single bar.
#[test]
fn bars() {
	check(&[
		("|x|", "|x|"),
		("|x||y|", "|x||y|"),
		("||x||", "||x||"),
		("sqrt|x|", r"\sqrt{|x|}"),
		("x^|y|", "x^{|y|}"),
		("{x | x > 2}", r"\{x\mid x>2\}"),
		("{x in A | |x| < 2}", r"\{x\in A\mid|x|<2\}"),
		("{x :|: x > 2}", r"\{x\mid x>2\}"),
		("f(x)|_0^1", "f(x)|_0^1"),
		("|:x:|", "|x|"),
	]);
}

/// `detectMatrix`: rows in brackets with commas between them are a matrix. No mere brackets are written as one.
#[test]
fn matrices() {
	let options = Options::default();
	check(&[
		("[[a,b],[c,d]]", r"\begin{bmatrix}a&b\\c&d\end{bmatrix}"),
		("[[a],[b]]", r"\begin{bmatrix}a\\b\end{bmatrix}"),
		("([a],[b])", r"\begin{pmatrix}a\\b\end{pmatrix}"),
		("((a),(b),(c))", r"\begin{pmatrix}a\\b\\c\end{pmatrix}"),
		("[(a,b),(c,d)]", r"\begin{bmatrix}a&b\\c&d\end{bmatrix}"),
		("[[a,],[,d]]", r"\begin{bmatrix}a&\\&d\end{bmatrix}"),
		("([1,2,3])", r"\begin{pmatrix}1&2&3\end{pmatrix}"),
		("|[a,b],[c,d]|", r"\begin{vmatrix}a&b\\c&d\end{vmatrix}"),
		("[[a,b,|,c],[d,e,|,f]]", r"\left[\begin{array}{cc|c}a&b&c\\d&e&f\end{array}\right]"),
		("{(x,if x>0),(-x,if x<0):}", r"\begin{cases}x&\text{if }x>0\\-x&\text{if }x<0\end{cases}"),
		("{(2x,+,17y,=,23),(x,-,y,=,5):}", r"\left\{\begin{array}{lllll}2x&+&17y&=&23\\x&-&y&=&5\end{array}\right."),
		("{:[a,=b],[c,=d]:}", r"\begin{array}{ll}a&=b\\c&=d\end{array}"),
		// The brackets of a matrix are printed where those around an argument or the part of a fraction are not.
		("([a],[b])/2", r"\frac{\begin{pmatrix}a\\b\end{pmatrix}}{2}"),
		("{:[a],[b]:}/2", r"\frac{\begin{array}{l}a\\b\end{array}}{2}"),
		("sqrt([a],[b])", r"\sqrt{\begin{pmatrix}a\\b\end{pmatrix}}"),
		("x^([a],[b])", r"x^{\begin{pmatrix}a\\b\end{pmatrix}}"),
		("sqrt({:[a],[b]:})", r"\sqrt{\begin{array}{l}a\\b\end{array}}"),
		("[[{:a,b:},c]]", r"\begin{bmatrix}a,b&c\end{bmatrix}"),
		("{(a,b),(c,d)}", r"\{(a,b),(c,d)\}"),
		("((a))", "((a))"),
		("((a,b),(c,d,e))", "((a,b),(c,d,e))"),
		("((a,b),[c,d])", "((a,b),[c,d])"),
		("((a,b)+(c,d))", "((a,b)+(c,d))"),
		("(a,b),(c,d)", "(a,b),(c,d)"),
		("{|a,b|}", r"\{|a,b|\}"),
		("({::}(a,b))", "((a,b))"),
		("[{:[a]:},[b]]", "[[a],[b]]"),
	]);
	// One row in parentheses may be no more than that.
	for input in ["((a,b))", "f((a,b))", "sqrt((a,b))", "{:(a,b):}", "({:(a,b):})"] {
		let parsed = parse(input, AsciiMath, &options);
		assert!(parsed.has(DiagnosticClass::Ambiguous), "{input}: {:?}", parsed.diagnostics);
		assert!(parsed.tree().to_string().contains("(table "), "{input}: {}", parsed.tree());
	}
	for latex in
		["((a,b))", "[[a,b],[c,d]]", "[(a,b),(c,d)]", "f((a,b))", r"\sqrt{(a,b)}", "x^{(a,b)}", "|(a,b),(c,d)|"]
	{
		let there = translate(latex, Latex, AsciiMath, &options);
		assert!(there.is_clean(), "{latex}");
		check(&[(there.text(), latex)]);
	}
}

/// Where the reference implementation would print something that cannot be meant, what is read is what must be meant, and it is reported.
#[test]
fn what_is_not_read_as_it_would_be_printed() {
	let options = Options::default();
	for (input, latex, code) in [
		// It would have only the prime over the line.
		("y'/2", r"\frac{y'}{2}", DiagnosticCode::AmbiguousSymbol),
		("1/y'", r"\frac{1}{y'}", DiagnosticCode::AmbiguousSymbol),
		// It would print the `_`.
		("x^2_1", "x_1^2", DiagnosticCode::UnexpectedToken),
		("sum^n_1 x", r"\sum_1^nx", DiagnosticCode::UnexpectedToken),
		// It would print the second `^`.
		("x^2^3", "x^2{}^3", DiagnosticCode::DoubleScript),
		// It would print the `^`.
		("^2 x", "{}^2x", DiagnosticCode::AmbiguousSymbol),
	] {
		let t = translate(input, AsciiMath, Latex, &options);
		assert_eq!(t.text(), latex, "{input}");
		assert!(t.diagnostics().any(|d| d.code == code), "{input}: {:?}", t.diagnostics().collect::<Vec<_>>());
	}
	// These are read as they are printed, which may not be what was meant.
	for (input, latex) in
		[("f'(x)/2", r"f'\frac{x}{2}"), ("a/b/c", r"\frac{a}{b}/c"), ("1,000", "1,000"), ("3.", "3{.}"), ("sqr", "sqr")]
	{
		let t = translate(input, AsciiMath, Latex, &options);
		assert_eq!(t.text(), latex, "{input}");
		assert!(t.parsed().has(DiagnosticClass::Ambiguous), "{input}");
	}
}

/// What AsciiMath can write only in quotation marks, because it prints the same: a function name with no symbol, a numeral with commas in it, and a bracket on its own.
#[test]
fn quotation_marks() {
	check(&[
		("\"sup\" x", r"\sup x"),
		("underset(x)(\"sup\")", r"\sup_x"),
		("\"1,000\"+1", "1{,}000+1"),
		("x\" if \"y", r"x\text{ if }y"),
		("x if y", r"x\text{ if }y"),
		("a and b or c", r"a\text{ and }b\text{ or }c"),
		("text{a)b}", r"\text{a)b}"),
		("\"\"^14 C", "{}^{14}C"),
	]);
}

/// Letters and signs that would be read as something else side by side are written apart.
#[test]
fn what_is_written_is_cut_as_it_was_meant() {
	let options = Options::default();
	for (latex, asciimath) in [
		("in", "i n"),
		("xx", "x x"),
		("sum", "su m"),
		("pi", "p i"),
		(r"\pi", "pi"),
		("dx", "dx"),
		("dq", "dq"),
		("if", "i f"),
		("a+-b", "a+ -b"),
		("n!=1", "n! =1"),
		("a<-b", "a<-b"),
		("x-<y", "x- <y"),
		(r"\alpha\beta", "alpha beta"),
		(r"2\pi r", "2 pi r"),
		(r"1\,2", "1 2"),
		("x{.}5", "x. 5"),
		(r"\sup x", "\"sup\"x"),
		(r"A\supset B", "A sup B"),
		// Parentheses would be printed; these are not.
		(r"\sin\frac{x}{2}", "sin{:x/2:}"),
		(r"\sin^2\frac{x}{2}", "sin^2{:x/2:}"),
		(r"f\frac{(x)}{2}", "f{:((x))/2:}"),
		(r"f\frac{x}{2}", "f x/2"),
		(r"{\frac{1}{2}}^2", "{:1/2:}^2"),
		(r"{x^2}^3", "{:x^2:}^3"),
		(r"\sum\nolimits_1 x", "{:sum:}_1 x"),
		(r"1/d\,x", "1//dx"),
		(r"\frac{1}{d}x", "1/d x"),
		(r"\frac{y'}{2}", "(y')/2"),
		(r"\frac{P(x)}{2}", "(P(x))/2"),
	] {
		let t = translate(latex, Latex, AsciiMath, &options);
		assert_eq!(t.text(), asciimath, "{latex}");
		let back = translate(asciimath, AsciiMath, Latex, &options);
		assert!(
			back.parsed().tree().same_structure(t.parsed().tree()),
			"{asciimath}: {} {}",
			back.parsed().tree(),
			t.parsed().tree()
		);
	}
}

/// The signs in a circle, and the closed integral.
#[test]
fn signs_in_a_circle() {
	let options = Options::default();
	for (input, latex) in [
		("a o+ b", r"a\oplus b"),
		("a oplus b", r"a\oplus b"),
		("a o- b", r"a\ominus b"),
		("a ox b", r"a\otimes b"),
		("a o. b", r"a\odot b"),
		("oint_C f", r"\oint_Cf"),
	] {
		let t = translate(input, AsciiMath, Latex, &options);
		assert_eq!(t.text(), latex, "{input}");
		assert!(t.is_clean(), "{input}: {:?}", t.diagnostics().collect::<Vec<_>>());
	}
	let t = translate(r"a\otimes b", Latex, AsciiMath, &options);
	assert_eq!(t.text(), "a ox b");
}
