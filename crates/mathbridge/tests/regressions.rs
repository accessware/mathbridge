//! Faults found by the property tests and by reading the code book, each kept here as a fixed case.

#[path = "support/checks.rs"]
mod checks;

use Notation::{AsciiMath, Latex, MathMl, Nemeth, Omml, Ueb};
use checks::check_everything;
use mathbridge::{
	Affinity, DiagnosticClass, DiagnosticCode, NodeKind, Notation, Options, Unclosed,
	braille::{BrailleEncoding, ascii_to_unicode},
	parse, render, translate,
	tree::TreeBuilder,
};

/// ASCII braille as the library writes it.
fn canonical(braille: &str) -> String {
	mathbridge::braille::unicode_to_ascii(&mathbridge::braille::ascii_to_unicode(braille))
}

fn ascii() -> Options {
	let mut options = Options::default();
	options.nemeth.output = mathbridge::braille::BrailleEncoding::Ascii;
	options.ueb.output = mathbridge::braille::BrailleEncoding::Ascii;
	options.mathml.xmlns = false;
	options
}

/// Rule 14.11.2 separates scripts that are not simultaneous with the baseline indicator. It has no form for a base that is itself in a script, and restating that level would be read as a deeper one. The renderer has to say that the distinction was lost.
#[test]
fn a_displaced_script_above_the_baseline_is_reported() {
	let t = translate("0^{{0^0}_0}", Latex, Nemeth, &ascii());
	assert!(
		t.rendered().diagnostics.iter().any(|d| d.code == DiagnosticCode::NotRepresentable),
		"{:?}",
		t.rendered().diagnostics
	);
	// On the baseline the rule applies, and nothing is lost.
	let t = translate("{a^n}_m", Latex, Nemeth, &ascii());
	assert_eq!(t.text(), r#"a^n";m"#);
	assert!(t.is_clean());
	let back = translate(t.text(), Nemeth, Latex, &ascii());
	assert_eq!(back.text(), "{a^n}_m");
}

/// A numeral after a left grouping sign takes no numeric indicator, so dots 4-6, 2 there is both the numeral `.1` and the sign "greater than".
#[test]
fn point_one_after_a_grouping_sign() {
	let t = translate("(.1)", Nemeth, Latex, &ascii());
	assert_eq!(t.text(), "(.1)");
	assert!(t.parsed().has(DiagnosticClass::Ambiguous));
	// Written out and read back, it is the same expression.
	let there = translate("0^{(.1)}", Latex, Nemeth, &ascii());
	assert_eq!(translate(there.text(), Nemeth, Latex, &ascii()).text(), "0^{(.1)}");

	// More digits, or the spacing of a comparison sign, settle it.
	let t = translate("(.15)", Nemeth, Latex, &ascii());
	assert_eq!(t.text(), "(.15)");
	assert!(t.is_clean());
	let t = translate("(.1 .k x)", Nemeth, Latex, &ascii());
	assert_eq!(t.text(), "(.1=x)");
	assert!(!t.parsed().has(DiagnosticClass::Ambiguous));
	let t = translate("(x .1 #5)", Nemeth, Latex, &ascii());
	assert_eq!(t.text(), "(x>5)");
	assert!(t.is_clean());
}

/// A right delimiter with no partner in its own `<mrow>` may find one in the row around it. It must not be reported before that is known.
#[test]
fn a_delimiter_paired_across_an_mrow() {
	let input = "<mrow><mo>(</mo><mrow><mi>x</mi><mo>)</mo></mrow></mrow>";
	let t = translate(input, MathMl, Latex, &ascii());
	assert_eq!(t.text(), "(x)");
	assert!(t.is_clean(), "{:?}", t.diagnostics().collect::<Vec<_>>());

	// With a depth limit too small to pair every delimiter, the ones left over are reported, and they are still there.
	let mut shallow = ascii();
	shallow.limits.max_depth = 2;
	let input = "<mo>(</mo><mo>(</mo><mo>(</mo><mi>x</mi><mo>)</mo><mo>)</mo><mo>)</mo>";
	check_everything(input, MathMl, &shallow);
	let t = translate(input, MathMl, Latex, &shallow);
	assert_eq!(t.text(), "(((x)))");
	let codes: Vec<DiagnosticCode> = t.parsed().diagnostics.iter().map(|d| d.code).collect();
	assert_eq!(codes, [DiagnosticCode::NestingTooDeep, DiagnosticCode::UnmatchedClose]);
	// And what was not paired here would be when it is read again.
	assert!(t.rendered().diagnostics.iter().all(|d| d.code == DiagnosticCode::AmbiguousSymbol));
}

/// An empty token element, and a right delimiter taken into a group, leave no segment that names a node missing from the tree.
#[test]
fn segments_always_name_nodes_of_the_tree() {
	for input in [
		"<mi></mi>",
		"<mn/>",
		"<msup><mi></mi><mn>2</mn></msup>",
		"<mo>(</mo><mi>x</mi><mo>)</mo>",
		"<mo>(</mo><msup><mo>)</mo><mn>2</mn></msup>",
	] {
		check_everything(input, MathMl, &ascii());
	}
}

/// The tags around a token have no counterpart, but a cursor in them stays with the token: here, inside the group and not before the script.
#[test]
fn a_cursor_in_markup_stays_with_its_node() {
	let input = "<msup><mn>0</mn><mrow><mo>(</mo><mn>0</mn><mo>)</mo></mrow></msup>";
	let t = translate(input, MathMl, Latex, &ascii());
	assert_eq!(t.text(), "0^{(0)}");
	let group = Span { start: 3, end: 6 };
	let from = input.find("<mo>(").unwrap();
	let to = input.find("</mrow>").unwrap();
	for offset in from + 1..=to {
		for affinity in [Affinity::Before, Affinity::After] {
			let mapped = t.to_target(offset, affinity).unwrap().offset;
			assert!((group.start..=group.end).contains(&mapped), "offset {offset} went to {mapped}");
		}
	}
}

struct Span {
	start: usize,
	end: usize,
}

/// A CDATA section holds character data. It is not read, and it must not be passed over like a comment.
#[test]
fn a_cdata_section_is_reported() {
	for input in ["<mi>x</mi><![CDATA[y]]>", "<mi><![CDATA[y > z]]></mi>"] {
		check_everything(input, MathMl, &ascii());
		let t = translate(input, MathMl, Latex, &ascii());
		assert!(t.parsed().has(DiagnosticClass::Unsupported), "{input}");
	}
	// A comment, a processing instruction, and a document type declaration carry no notation and are passed over.
	let t =
		translate("<?xml version=\"1.0\"?><!DOCTYPE math><!-- c --><math><mi>x</mi></math>", MathMl, Latex, &ascii());
	assert_eq!(t.text(), "x");
	assert!(t.is_clean());
}

fn codes(t: &mathbridge::Translation) -> Vec<DiagnosticCode> {
	t.diagnostics().map(|d| d.code).collect()
}

/// True if something is reported to have another reading: the same characters as something else, or written so that it will be read as something else.
/// True if something is reported as having another reading: in the input, or in what was written, which will be read otherwise.
fn is_doubtful(t: &mathbridge::Translation) -> bool {
	t.diagnostics()
		.any(|d| d.class() == mathbridge::DiagnosticClass::Ambiguous || d.code == DiagnosticCode::ReadOtherwise)
}

/// A function name that ends a subscript of another function name gets no space of its own (Rule 18.4.1 puts the space after the script), and the space after that script then reads as the inner name's. Both sides say so. Found by the property tests.
#[test]
fn a_function_name_ending_a_script_of_another() {
	let t = translate(r"0_{\sin_{\sin} 0}", Latex, Nemeth, &ascii());
	assert!(t.rendered().diagnostics.iter().any(|d| d.code == DiagnosticCode::AmbiguousSymbol));
	let read = translate(t.text(), Nemeth, Latex, &ascii());
	assert!(read.parsed().has(DiagnosticClass::Ambiguous));

	// With something after the inner name there is no doubt, and both spaces are read (Example 14-80 has the same shape).
	let t = translate(r"0_{\sin_{\sin 0} 0}", Latex, Nemeth, &ascii());
	assert!(t.is_clean());
	let back = translate(t.text(), Nemeth, Latex, &ascii());
	assert_eq!(back.text(), r"0_{\sin_{\sin 0} 0}");
}

/// A numeric subscript of a function name may begin with a decimal point. Found by the property tests.
#[test]
fn a_function_name_before_a_decimal_subscript() {
	let t = translate(r"\sin_{.0}", Latex, Nemeth, &ascii());
	assert_eq!(t.text(), "sin.0");
	assert_eq!(translate(t.text(), Nemeth, Latex, &ascii()).text(), r"\sin_{.0}");
}

/// Dot 6 before a fraction line is a complex-fraction line (Rule 13.6), so a comma there cannot be written plainly.
#[test]
fn a_comma_before_a_fraction_line_is_reported() {
	let t = translate(r"\frac{a,}{b}", Latex, Nemeth, &ascii());
	assert_eq!(t.text(), "?a,/b#");
	assert_eq!(codes(&t), [DiagnosticCode::AmbiguousSymbol]);
	// Before a closing grouping sign or a termination indicator there is no such clash, and no space either.
	for (latex, braille) in [("(a,)", "(a,)"), (r"\sqrt{a,}", ">a,]")] {
		let t = translate(latex, Latex, Nemeth, &ascii());
		assert_eq!(t.text(), braille);
		assert!(t.is_clean(), "{latex}: {:?}", codes(&t));
		let back = translate(braille, Nemeth, Latex, &ascii());
		assert_eq!(back.text(), latex);
		assert!(back.is_clean(), "{braille}: {:?}", codes(&back));
	}
}

/// Rule 3.5.2 against Rule 3.3.1: whether a numeral that begins an item takes the numeric indicator depends on whether the grouping signs turn out to enclose a list, which is known only when they close.
#[test]
fn numeric_indicators_in_lists_are_checked_at_the_closing_sign() {
	let mistake = |braille: &str| translate(braille, Nemeth, Latex, &ascii());
	assert_eq!(codes(&mistake("(1, #2)")), [DiagnosticCode::MisplacedIndicator]);
	assert_eq!(codes(&mistake("(x .k #1, 2)")), [DiagnosticCode::MissingIndicator]);
	assert!(mistake("(x .k #1, #2)").is_clean());
	assert!(mistake("(1, 2)").is_clean());
	// Outside grouping signs there is no list, and Rule 3.3.1 applies.
	assert_eq!(codes(&mistake("x, 2")), [DiagnosticCode::MissingIndicator]);
	// While the group is open, nothing is said either way.
	assert_eq!(codes(&mistake("(1, #2")), [DiagnosticCode::UnclosedGroup]);
}

/// Commas written wrongly are read as commas and reported.
#[test]
fn misplaced_commas_are_reported() {
	let read = |braille: &str| translate(braille, Nemeth, Latex, &ascii());
	// Rule 14.7: the contracted comma belongs in scripts.
	let t = read("x[y");
	assert_eq!(t.text(), "x,y");
	assert_eq!(codes(&t), [DiagnosticCode::UnexpectedToken]);
	// And a comma in a script is the contracted one.
	let t = read("x^(a, b)");
	assert_eq!(t.text(), "x^{(a,b)}");
	assert_eq!(codes(&t), [DiagnosticCode::UnexpectedToken]);
	// Rule 8.6.2: a space after a comma between items.
	let t = read("x,(y)");
	assert_eq!(t.text(), "x,(y)");
	assert!(codes(&t).contains(&DiagnosticCode::MissingSpace));
	// Rule 6.4.2: no English-letter indicator after a function name.
	let t = read("sin ;x");
	assert_eq!(t.text(), r"\sin x");
	assert_eq!(codes(&t), [DiagnosticCode::MisplacedIndicator]);
	// A comma at the very end may be the start of something else.
	let t = read("x,");
	assert_eq!(t.text(), "x,");
	assert_eq!(codes(&t), [DiagnosticCode::AmbiguousSymbol]);
}

/// Letters that spell a function name are the same braille as the name.
#[test]
fn letters_that_spell_a_function_name() {
	// The writer says so where they will be taken for the name...
	let t = translate("x=sin", Latex, Nemeth, &ascii());
	assert_eq!(t.text(), "x .k sin");
	assert_eq!(codes(&t), [DiagnosticCode::AmbiguousSymbol]);
	let t = translate(r"arc\sin x", Latex, Nemeth, &ascii());
	assert_eq!(codes(&t), [DiagnosticCode::AmbiguousSymbol]);
	// ...and not where they cannot be.
	let t = translate("sinx", Latex, Nemeth, &ascii());
	assert_eq!(t.text(), "sinx");
	assert!(t.is_clean());
	assert_eq!(translate("sinx", Nemeth, Latex, &ascii()).text(), "sinx");
}

/// TeX sets `1,000` as two numbers and a comma; `1{,}000` is one numeral.
#[test]
fn commas_in_latex_numerals() {
	let t = translate("1,000", Latex, Nemeth, &ascii());
	assert_eq!(t.text(), "#1, #000");
	assert_eq!(codes(&t), [DiagnosticCode::AmbiguousSymbol]);
	let t = translate("1{,}000", Latex, Nemeth, &ascii());
	assert_eq!(t.text(), "#1,000");
	assert!(t.is_clean());
	// Not where the digits could not be grouped.
	assert!(translate("1,2", Latex, Nemeth, &ascii()).is_clean());
	assert!(translate("1.5,000", Latex, Nemeth, &ascii()).is_clean());
}

/// Next to an ellipsis in the scripts of a function name, a space may keep the level (Rule 14.8.6) or end the scripts (Rule 18.4.1). Found by the property tests, in three arrangements.
#[test]
fn an_ellipsis_beside_a_function_names_scripts() {
	for latex in [r"\sin^{\ldots} 0", r"\sin^{\ldots 0}", r"\sin^{0} \ldots"] {
		let t = translate(latex, Latex, Nemeth, &ascii());
		assert!(is_doubtful(&t), "{latex}: {:?}", codes(&t));
		let back = translate(t.text(), Nemeth, Latex, &ascii());
		assert!(back.parsed().has(DiagnosticClass::Ambiguous), "{latex}");
	}
}

/// Rule 8.8: the ellipsis is spaced, and where the script it ends is over, the level indicator follows it directly.
#[test]
fn ellipsis_spacing() {
	let t = translate(r"x^{a+\ldots}+b", Latex, Nemeth, &ascii());
	assert_eq!(t.text(), r#"x^a+ '''"+b"#);
	assert!(t.is_clean());
	assert_eq!(translate(t.text(), Nemeth, Latex, &ascii()).text(), r"x^{a+\ldots}+b");
	// The midline ellipsis is written the same way, and read back as the other.
	let t = translate(r"1+\cdots+n", Latex, Nemeth, &ascii());
	assert_eq!(t.text(), "#1+ ''' +n");
	assert_eq!(translate(t.text(), Nemeth, Latex, &ascii()).text(), r"1+\ldots+n");
	// Unspaced, it is still an ellipsis, and the missing space is reported.
	let t = translate("#1+'''", Nemeth, Latex, &ascii());
	assert_eq!(t.text(), r"1+\ldots");
	assert_eq!(codes(&t), [DiagnosticCode::MissingSpace]);
	// After a space and a level indicator, dot 3s are an ellipsis, not primes (Example 14-115).
	let t = translate(r#"x^2 "'''"#, Nemeth, Latex, &ascii());
	assert_eq!(t.text(), r"x^2\ldots");
	assert!(t.is_clean());
}

/// The factorial sign needs something before it.
#[test]
fn factorial() {
	let t = translate("+!", Latex, Nemeth, &ascii());
	assert!(t.parsed().has(DiagnosticClass::Incomplete));
	let t = translate("3!+x!", Latex, Nemeth, &ascii());
	assert_eq!(t.text(), "#3&+x&");
	assert!(t.is_clean());
}

/// When a node would be too tall, the sink keeps its text as unparsed, and the text of the nodes it leaves out has to go with it. Found by the property tests, through the MathML reader pairing `<mo>(</mo>` into a group.
#[test]
fn text_left_unparsed_for_depth_keeps_its_segments() {
	let mut options = Options::default();
	options.limits.max_depth = 2;
	let input = "<math><mo>(</mo><mo>(</mo><mfrac><mrow></mrow><mrow></mrow></mfrac></math>";
	check_everything(input, MathMl, &options);
}

/// Primes come straight after what they mark, before any subscript, and without the superscript indicator (Rules 14.12.1 and 14.12.2).
#[test]
fn primes() {
	for (latex, braille) in [
		("x'", "x'"),
		("x'_a^b", "x';a^b"),
		("x''_1^3", "x''1^3"),
		("{x'_a}^b", r#"x';a"^b"#),
		("x_{2'}", "x;2'"),
		("{x_a}'", r#"x;a"'"#),
		("f'(x)", "f'(x)"),
	] {
		let t = translate(latex, Latex, Nemeth, &ascii());
		assert_eq!(t.text(), braille, "{latex}");
		assert!(t.is_clean(), "{latex}: {:?}", codes(&t));
		let back = translate(braille, Nemeth, Latex, &ascii());
		assert_eq!(back.text(), latex, "{braille}");
		assert!(back.is_clean(), "{braille}: {:?}", codes(&back));
	}
	// A numeral after a primed letter would be its subscript (Example 14-39), so one that is not is put back on the baseline, as after a letter (Rule 24.1.b).
	let t = translate("x' 2", Latex, Nemeth, &ascii());
	assert_eq!(t.text(), r#"x'"2"#);
	assert_eq!(translate(t.text(), Nemeth, Latex, &ascii()).text(), "x'2");
	// Primes on an ellipsis, or scripts on a base that ends in primes, cannot be told apart in braille.
	for latex in [r"\ldots'", "{x'}'", "{x'}^2"] {
		let t = translate(latex, Latex, Nemeth, &ascii());
		assert!(is_doubtful(&t), "{latex}: {:?}", codes(&t));
	}
	// `\prime` in a superscript is a prime there.
	assert_eq!(translate(r"x^{\prime}", Latex, Latex, &ascii()).text(), "x'");
	// MathML's double prime is two primes.
	let t = translate("<math><msup><mi>f</mi><mo>&Prime;</mo></msup></math>", MathMl, Nemeth, &ascii());
	assert_eq!(t.text(), "f''");
}

/// Two ways primes lost what was around them, found by the property tests.
#[test]
fn primes_lose_nothing() {
	// A base too deep to take primes stays in the row.
	let mut options = Options::default();
	options.limits.max_depth = 1;
	check_everything("x0'", Nemeth, &options);
	// After a second subscript the primes are behind, and a superscript is a new one.
	check_everything("a'_0_{}^0", Latex, &Options::default());
	assert_eq!(translate("a'_0_{}^0", Latex, Latex, &ascii()).text(), "a'_0{}_{}^0");
}

/// A comparison sign in a script has its level restated after the space, so what comes after the space here is not an operand, and dots 4-6, 2 is the numeral `.1`.
#[test]
fn point_one_before_a_comparison_in_a_script() {
	let t = translate("0_{(.1=0)}", Latex, Nemeth, &ascii());
	assert_eq!(t.text(), "#0;(.1 ;.k #0)");
	let back = translate(t.text(), Nemeth, Latex, &ascii());
	assert_eq!(back.text(), "0_{(.1=0)}");
	assert!(back.is_clean());
}

/// Vertical bars that can be read one way only (Rules 19.5.2 and 24.1.i).
#[test]
fn absolute_values() {
	for (latex, braille) in [
		("|x|", r"\x\"),
		("|x||y|", r#"\x\"\y\"#),
		("||x|-|y||", r"\\x\-\y\\"),
		("|x^2|", r#"\x^2"\"#),
		("|x|^2", r"\x\^2"),
		("2|x|+3|y|", r"#2\x\+3\y\"),
		("|-3|", r"\-3\"),
		(r"\sin|x|", r"sin \x\"),
		("x^{|y|}", r"x^\y\"),
		("|x^{|y|}|", r#"\x^\y\"\"#),
		("|a=b|", r"\a .k b\"),
		(r"\frac{|a|}{b}", r"?\a\/b#"),
	] {
		let t = translate(latex, Latex, Nemeth, &ascii());
		assert_eq!(t.text(), braille, "{latex}");
		assert!(t.is_clean(), "{latex}: {:?}", codes(&t));
		let back = translate(braille, Nemeth, Latex, &ascii());
		assert_eq!(back.text(), latex, "{braille}");
		assert!(back.is_clean(), "{braille}: {:?}", codes(&back));
		let mathml = translate(latex, Latex, MathMl, &ascii());
		let back = translate(mathml.text(), MathMl, Latex, &ascii());
		assert_eq!(back.text(), latex, "{}", mathml.text());
		assert!(back.is_clean());
	}
	for latex in [r"\left|x\right|", r"\lvert x\rvert", r"\vert x\vert"] {
		assert_eq!(translate(latex, Latex, Nemeth, &ascii()).text(), r"\x\", "{latex}");
	}
}

/// Bars that can be paired in two ways are reported, and where the source says which way they face, LaTeX and MathML keep it.
#[test]
fn bars_with_two_readings() {
	let t = translate("|a|b|c|", Latex, Nemeth, &ascii());
	assert_eq!(codes(&t), [DiagnosticCode::AmbiguousSymbol]);
	let nested = r"\left|a\left|b\right|c\right|";
	let t = translate(nested, Latex, Latex, &ascii());
	assert_eq!(t.text(), r"|a\lvert b\rvert c|");
	assert!(t.is_clean());
	let mathml = translate(nested, Latex, MathMl, &ascii());
	assert_eq!(translate(mathml.text(), MathMl, Latex, &ascii()).text(), r"|a\lvert b\rvert c|");
	// Braille cannot keep it.
	let t = translate(nested, Latex, Nemeth, &ascii());
	assert!(t.rendered().diagnostics.iter().any(|d| d.code == DiagnosticCode::AmbiguousSymbol));
}

/// Single bars in print: "such that" in braces, where a condition follows, and otherwise the unspaced bar. Where that is a guess it is reported.
#[test]
fn single_bars_in_print() {
	let mathml_bar = |latex: &str| translate(latex, Latex, MathMl, &ascii());
	for (latex, nemeth, ueb) in [
		(r"\{x|x<3\}", r#".(x \ x "k #3.)"#, r##"_<;x _\ ;x @< #c_>"##),
		(r"\{x||x|<3\}", r#".(x \ \x\ "k #3.)"#, r##"_<;x _\ _\x_\ @< #c_>"##),
		(r"\{n\mid2\mid n\}", r".(n \ #2\n.)", r"_<;n _\ #b_\n_>"),
		(r"(a|b)", r"(a\b)", r#""<a_\b">"#),
		(r"\frac{a|b}{c}", r"?a\b/c#", r";;(a_\b./c)"),
		(r"2\mid|x|", r"#2\\x\", r"#b_\_\x_\"),
	] {
		let braille = translate(latex, Latex, Nemeth, &ascii());
		assert_eq!(braille.text(), nemeth, "{latex}");
		assert!(braille.is_clean(), "{latex}: {:?}", codes(&braille));
		let t = translate(latex, Latex, Ueb, &ascii());
		assert_eq!(t.text(), ueb, "{latex}");
		assert!(t.is_clean(), "{latex}: {:?}", codes(&t));
		for (text, notation) in [(nemeth, Nemeth), (ueb, Ueb), (mathml_bar(latex).text(), MathMl)] {
			let back = mathbridge::parse(text, notation, &ascii());
			assert!(back.tree().same_structure(braille.parsed().tree()), "{latex} in {notation}: {}", back.tree());
		}
	}
	for (latex, read) in
		[("P(X|Y=1)", r"P(X\mid Y=1)"), (r"\{A|B\}", r"\{A\mid B\}"), (r"\{(a,b)|a|b\}", r"\{(a,b)|a|b\}")]
	{
		let t = translate(latex, Latex, Latex, &ascii());
		assert_eq!(t.text(), read);
		assert_eq!(codes(&t), [DiagnosticCode::AmbiguousSymbol], "{latex}");
	}
}

/// With nothing to show that the partner will not come, a bar may also be the first of a pair.
#[test]
fn a_bar_whose_partner_may_come() {
	for (input, notation) in
		[("a|b", Latex), (r"a\b", Nemeth), (r"a_\b", Ueb), ("<mi>a</mi><mo>|</mo><mi>b</mi>", MathMl)]
	{
		let t = translate(input, notation, Latex, &ascii());
		assert_eq!(t.text(), r"a\mid b", "{input}");
		assert_eq!(codes(&t), [DiagnosticCode::BarMayOpen], "{input}");
	}
	// Nothing comes before this one, so it can only open.
	for (input, notation) in [("|b", Latex), (r"\b", Nemeth), (r"_\b", Ueb)] {
		let t = translate(input, notation, Latex, &ascii());
		assert_eq!(t.text(), r"\lvert b", "{input}");
		assert!(t.parsed().has(DiagnosticClass::Incomplete), "{input}");
	}
	// With a space before it, it is "such that" already.
	for (input, notation) in [(r".(x \", Nemeth), (r"_<;x _\", Ueb)] {
		assert_eq!(translate(input, notation, Latex, &ascii()).text(), r"\{x\mid", "{input}");
	}
}

/// Bars that braille would pair are reported.
#[test]
fn single_bars_that_braille_would_pair() {
	for latex in [r"a\mid b\mid c", r"a\mid b|c|", r"|a\mid b|"] {
		let print = translate(latex, Latex, Latex, &ascii());
		assert_eq!(print.text(), latex);
		assert!(print.is_clean(), "{latex}");
		for to in [Nemeth, Ueb] {
			let t = translate(latex, Latex, to, &ascii());
			assert!(is_doubtful(&t), "{latex} to {to}");
		}
	}
}

/// The signs of set notation that no published example shows on their own: the negations follow Rule 21.1 of the Nemeth Code and section 12 of the UEB guidelines.
#[test]
fn set_signs() {
	for (latex, nemeth, ueb) in [
		(r"x\notin A", "x /@e ,a", ";x ^e@: ,a"),
		(r"A\not\ni x", ",a /@5 x", ",a @^e@: ;x"),
		(r"A\supset B", ",a _.1 ,b", ",a ^> ;,b"),
		(r"A\subseteq B", r#",a _"k: ,b"#, ",a _^< ;,b"),
		(r"A\supseteq B", ",a _.1: ,b", ",a _^> ;,b"),
		(r"A\not\subset B", r#",a /_"k ,b"#, ",a ^<@: ;,b"),
		(r"A\not\supset B", ",a /_.1 ,b", ",a ^>@: ;,b"),
		(r"A\not\subseteq B", r#",a /_"k: ,b"#, ",a _^<@: ;,b"),
		(r"A\not\supseteq B", ",a /_.1: ,b", ",a _^>@: ;,b"),
		(r"A\cap\emptyset", ",a.%_0", ",a.8@j"),
		(r"5\cup3", "#5.+3", "#e.6#c"),
	] {
		for (text, notation) in [(latex, Latex), (nemeth, Nemeth), (ueb, Ueb)] {
			for (wanted, to) in [(latex, Latex), (nemeth, Nemeth), (ueb, Ueb)] {
				let t = translate(text, notation, to, &ascii());
				assert_eq!(t.text(), wanted, "{text} to {to}");
				assert!(t.is_clean(), "{text} to {to}: {:?}", codes(&t));
			}
		}
	}
	for (latex, same) in [(r"A\nsubseteq B", r"A\not\subseteq B"), (r"\not=", r"\ne"), (r"\not \in", r"\notin")] {
		assert_eq!(translate(latex, Latex, Latex, &ascii()).text(), same);
	}
	let t = translate(r"x\not", Latex, Latex, &ascii());
	assert!(t.parsed().diagnostics.iter().any(|d| d.code == DiagnosticCode::PartialToken));
	assert!(translate(r"\not x", Latex, Latex, &ascii()).parsed().has(DiagnosticClass::Unsupported));
	for mathml in ["<mi>∅</mi>", "<mo>∅</mo>", "<mi>&#x2205;</mi>"] {
		assert_eq!(translate(mathml, MathMl, Latex, &ascii()).text(), r"\emptyset");
	}
	assert_eq!(translate("<mo>∈&#x338;</mo>", MathMl, Latex, &ascii()).text(), r"\notin");
}

/// Signs of comparison, negations, and arrows. The Nemeth signs are in the list at the head of Rule 21, or put together as Rules 21 and 22 say, and the UEB ones in sections 3, 11, 13, and 16 of the guidelines.
#[test]
fn comparison_signs_and_arrows() {
	for (latex, nemeth, ueb) in [
		(r"f(x)\equiv0", r"f(x) _l #0", r#"f"<x"> _= #j"#),
		(r"x\not\equiv y", r"x /_l y", r";x _=@: ;y"),
		(r"\pi\approx3.14", r".p @:@: #3.14", r".p ^9 #c4ad"),
		(r"x\not\approx y", r"x /@:@: y", r";x ^9@: ;y"),
		(r"AB\cong CD", r",a,b @:.k ,c,d", r#";,,ab "_9 ;,,cd"#),
		(r"AB\not\cong CD", r",a,b /@:.k ,c,d", r#";,,ab "_9@: ;,,cd"#),
		(r"f\simeq g", r"f @:: g", r";f _9 ;g"),
		(r"f\not\simeq g", r"f /@:: g", r";f _9@: ;g"),
		(r"x\not\sim y", r"x /@: y", r";x @9@: ;y"),
		(r"x\propto y", r"x _= y", r#";x _"7 ;y"#),
		(r"l\parallel m", r"l $l m", r";l #l ;m"),
		(r"l\not\parallel m", r"l /$l m", r";l #l@: ;m"),
		(r"l\perp m", r"l $p m", r";l #- ;m"),
		(r"x\not<3", r#"x /"k #3"#, r";x @<@: #c"),
		(r"x\not>3", r"x /.1 #3", r";x @>@: #c"),
		(r"x\not\le3", r#"x /"k: #3"#, r";x _@<@: #c"),
		(r"x\not\ge3", r"x /.1: #3", r";x _@>@: #c"),
		(r"1\ll5", r#"#1 "k@"k] #5"#, r"#a .@< #e"),
		(r"5\gg1", r"#5 .1@.1] #1", r"#e .@> #a"),
		(r"5\ast3", r"#5@#3", r#"#e"9#c"#),
		(r"A\Uparrow B", r",a $<77o ,b", r",a ;\77+ ;,b"),
		(r"A\Downarrow B", r",a $%77o ,b", r",a ;\77% ;,b"),
		(r"A\Updownarrow B", r",a $<[77o ,b", r",a ;\w77r+ ;,b"),
		(r"A\nearrow B", r",a $^33o ,b", r",a ;\s ;,b"),
		(r"A\searrow B", r",a $;33o ,b", r",a ;\< ;,b"),
		(r"A\nwarrow B", r",a $^[33 ,b", r",a ;\: ;,b"),
		(r"A\swarrow B", r",a $;[33 ,b", r",a ;\> ;,b"),
		(r"A\rightleftarrows B", r",a $33o$[33 ,b", r",a ;\o]\[ ;,b"),
		(r"A\rightleftharpoons B", r",a $33@o$,[33 ,b", r",a ^_7 ;,b"),
	] {
		for (text, notation) in [(latex, Latex), (nemeth, Nemeth), (ueb, Ueb)] {
			for (wanted, to) in [(latex, Latex), (nemeth, Nemeth), (ueb, Ueb)] {
				let t = translate(text, notation, to, &ascii());
				assert_eq!(t.text(), wanted, "{text} to {to}");
				assert!(t.is_clean(), "{text} to {to}: {:?}", codes(&t));
			}
			for between in [MathMl, AsciiMath] {
				let there = translate(text, notation, between, &ascii());
				let back = translate(there.text(), between, Latex, &ascii());
				assert_eq!(back.text(), latex, "{text} through {between}");
				assert!(there.is_clean() && back.is_clean(), "{text} through {between}");
			}
		}
	}
	// `∴` and `∵` need nothing before them.
	for latex in [r"\therefore AB=AC", r"\because AB=AC", r"a=b\therefore b=a"] {
		for to in [Nemeth, Ueb, MathMl, AsciiMath] {
			let there = translate(latex, Latex, to, &ascii());
			let back = translate(there.text(), to, Latex, &ascii());
			assert_eq!(back.text(), latex, "{latex} through {to}");
			assert!(
				there.is_clean() && back.is_clean(),
				"{latex} through {to}: {:?} {:?}",
				codes(&there),
				codes(&back)
			);
		}
	}
	assert!(!translate(r"a\therefore", Latex, Latex, &ascii()).is_clean());
	for (latex, same) in
		[(r"a*b", r"a\ast b"), (r"a\bot b", r"a\perp b"), (r"a\nleq b", r"a\not\le b"), (r"a\not< b", r"a\not<b")]
	{
		assert_eq!(translate(latex, Latex, Latex, &ascii()).text(), same);
	}
}

/// Double vertical bars. Nemeth Example 24-20 has them as two single bars on each side, and section 15.1 of the UEB rules has the sign the same way.
#[test]
fn double_bars() {
	for (latex, nemeth, ueb) in [
		(r"\|x\|=3", r"\\x\\ .k #3", r#"_\_\x_\_\ "7 #c"#),
		(r"\|x\|_2", r"\\x\\;2", r"_\_\x_\_\;5#b"),
		(r"\|x+\|y\|\|", r"\\x+\\y\\\\", r#"_\_\x"6_\_\y_\_\_\_\"#),
		(r"||x|-|y||", r"\\x\-\y\\", r#"_\_\x_\"-_\y_\_\"#),
		(r"D(P\|Q)", r",d(,p\\,q)", r#",d"<,p_\_\,q">"#),
	] {
		for (text, notation) in [(latex, Latex), (nemeth, Nemeth), (ueb, Ueb)] {
			for (wanted, to) in [(latex, Latex), (nemeth, Nemeth), (ueb, Ueb)] {
				let t = translate(text, notation, to, &ascii());
				assert_eq!(t.text(), wanted, "{text} to {to}");
				assert!(t.is_clean(), "{text} to {to}: {:?}", codes(&t));
			}
			for between in [MathMl, AsciiMath] {
				let there = translate(text, notation, between, &ascii());
				let back = translate(there.text(), between, Latex, &ascii());
				assert_eq!(back.text(), latex, "{text} through {between}");
			}
		}
	}
	// The same cells could be a pair of bars in another pair.
	for latex in ["||x||", r"|\|x\||", r"\||x|\|"] {
		for to in [Nemeth, Ueb] {
			let t = translate(latex, Latex, to, &ascii());
			assert!(is_doubtful(&t), "{latex} to {to}");
			assert!(translate(latex, Latex, AsciiMath, &ascii()).is_clean());
		}
	}
	for (braille, notation) in [(r"\\x", Nemeth), (r"_\_\x", Ueb)] {
		let t = translate(braille, notation, Latex, &ascii());
		assert_eq!(t.text(), r"\lVert x");
		assert!(is_doubtful(&t), "{notation}");
		assert!(t.parsed().has(DiagnosticClass::Incomplete), "{notation}");
	}
	for (text, notation) in [
		(r"\lVert x\rVert", Latex),
		(r"\left\Vert x\right\Vert", Latex),
		("‖x‖", Latex),
		("<mo>‖</mo><mi>x</mi><mo>‖</mo>", MathMl),
		// Converters from TeX write the sign for "parallel to".
		("<mo>∥</mo><mi>x</mi><mo>∥</mo>", MathMl),
		("norm(x)", AsciiMath),
	] {
		let t = translate(text, notation, Latex, &ascii());
		assert_eq!(t.text(), r"\|x\|", "{text}");
		assert!(t.is_clean(), "{text}: {:?}", codes(&t));
	}
	assert_eq!(translate("<mi>l</mi><mo>∥</mo><mi>m</mi>", MathMl, Latex, &ascii()).text(), r"l\parallel m");
}

/// A bar after an operand that has scripts is "evaluated at". It keeps them, and nothing about it is unfinished.
#[test]
fn evaluated_at() {
	for (input, notation, latex) in [
		("f(x)|_a^b", Latex, "f(x)|_a^b"),
		(r"\left. f\right|_a^b", Latex, "f|_a^b"),
		(r"f(x)\;b^a", Nemeth, "f(x)|_b^a"),
		("f(x)|;x ;.k #4", Nemeth, "f(x)|_{x=4}"),
		(r#";;f"<x">_\5a9b"#, Ueb, "f(x)|_a^b"),
		("<mi>f</mi><msub><mo>|</mo><mi>a</mi></msub>", MathMl, "f|_a"),
	] {
		for to in Notation::ALL {
			let t = translate(input, notation, to, &ascii());
			assert!(t.is_clean(), "{input} to {to}: {:?}", codes(&t));
			assert_eq!(translate(t.text(), to, Latex, &ascii()).text(), latex, "{input} through {to}");
		}
	}
	// Example 24-21: bars of different lengths.
	let t = translate(r#"\\"\x\"\\"#, Nemeth, Latex, &ascii());
	assert!(t.parsed().has(DiagnosticClass::Unsupported));
}

/// MathJax puts each bar that TeX's `|` makes in an `<mrow>` of its own.
#[test]
fn mathml_bars_in_their_own_rows() {
	let bar = "<mrow><mo>|</mo></mrow>";
	let t = translate(&format!("<math>{bar}<mi>x</mi>{bar}</math>"), MathMl, Nemeth, &ascii());
	assert_eq!(t.text(), r"\x\");
	assert!(t.is_clean());
	let t = translate("<mo>|</mo><mi>x</mi><msup><mo>|</mo><mn>2</mn></msup>", MathMl, Nemeth, &ascii());
	assert_eq!(t.text(), r"\x\^2");
	assert!(t.is_clean());
}

/// The MathML reader pairs delimiters after it has read what is between them, so a group can make a finished subtree too tall, up to the root. Found by the property tests.
#[test]
fn mathml_groups_keep_to_the_depth_limit() {
	for input in [
		"<math><mrow><mo>|</mo><mo>}</mo><mo>|</mo></mrow><msqrt><mo>|</mo></msqrt><mo>=</mo></math>",
		"<math><mrow><mo>|</mo><mi>a</mi><mrow><mo>|</mo><merror><mtext>b</mtext></merror></mrow></mrow></math>",
	] {
		for depth in 1..5 {
			let mut options = Options::default();
			options.limits.max_depth = depth;
			check_everything(input, MathMl, &options);
		}
	}
	// A group one deep is still read with a limit of one.
	let mut options = ascii();
	options.limits.max_depth = 1;
	let t = translate("<mo>(</mo><mi>x</mi><mo>)</mo>", MathMl, Latex, &options);
	assert_eq!(t.text(), "(x)");
	assert!(t.is_clean());
}

/// What begins an item after a comma is an operand: `.1` and not "greater than", kappa and not an equals sign.
#[test]
fn point_one_and_kappa_after_a_comma() {
	let t = translate("(0, .1)", Nemeth, Latex, &ascii());
	assert_eq!(t.text(), "(0,.1)");
	assert_eq!(codes(&t), [DiagnosticCode::AmbiguousSymbol]);
	for latex in [r"(0,\kappa)", r"a,\kappa", r"(\kappa,.1)"] {
		let t = translate(latex, Latex, Nemeth, &ascii());
		assert_eq!(translate(t.text(), Nemeth, Latex, &ascii()).text(), latex, "{}", t.text());
	}
	// Outside a list a numeral has its indicator, and this is a sign.
	assert_eq!(translate("a, .1", Nemeth, Latex, &ascii()).text(), "a,>");
}

/// The same after an ellipsis, and where the two meet.
#[test]
fn kappa_beside_an_equals_sign() {
	for latex in [
		r"(\ldots\kappa)",
		r"\ldots=\kappa",
		r"\sin \kappa=x",
		r"(\sin=\kappa)",
		r"\ldots=x",
		r"(\kappa<0)",
		r"(\kappa\ldots)",
		r"\sin \kappa<0",
		r"(0_{\sin \kappa}\kappa)",
	] {
		let t = translate(latex, Latex, Nemeth, &ascii());
		assert_eq!(translate(t.text(), Nemeth, Latex, &ascii()).text(), latex, "{}", t.text());
	}
}

/// The space before an ellipsis leaves nothing to tell the two apart.
#[test]
fn kappa_before_an_ellipsis() {
	let t = translate(r"\sin\kappa\ldots", Latex, Nemeth, &ascii());
	assert_eq!(codes(&t), [DiagnosticCode::AmbiguousSymbol]);
	let back = translate(t.text(), Nemeth, Latex, &ascii());
	assert!(back.parsed().has(DiagnosticClass::Ambiguous));
}

/// After a function name its argument is due, so kappa there is not an equals sign unless an operand follows it.
#[test]
fn kappa_after_a_function_name() {
	let t = translate("sin .k", Nemeth, Latex, &ascii());
	assert_eq!(t.text(), r"\sin \kappa");
	assert_eq!(codes(&t), [DiagnosticCode::AmbiguousSymbol]);
	let t = translate("sin .k x", Nemeth, Latex, &ascii());
	assert_eq!(t.text(), r"\sin=x");
	// The one thing in doubt is that `sin` is a name at all.
	assert!(t.diagnostics().all(|d| d.message.contains("function name")), "{:?}", codes(&t));
	let t = translate(r"\sin^2 \kappa x", Latex, Nemeth, &ascii());
	assert_eq!(translate(t.text(), Nemeth, Latex, &ascii()).text(), r"\sin^2 \kappa x");
}

/// A script that is still being typed is as open as a fraction or a radical is. The tree had no place for that until UEB, whose scripts have a closing sign that could be wrongly supplied.
#[test]
fn an_open_script_stays_open() {
	let mut options = ascii();
	options.latex.unclosed = Unclosed::AsTyped;
	for (from, input, to, expected) in [
		(Latex, "x^{a+b", Latex, "x^{a+b"),
		(Latex, "x^{a+b", Ueb, r#";;x9<a"6b"#),
		(Latex, "x^{a+b", Nemeth, "x^a+b"),
		(Ueb, r#";;x9<a"6b"#, Latex, "x^{a+b"),
		(Ueb, r#";;x9<a"6b"#, Ueb, r#";;x9<a"6b"#),
		// A `}` closes the innermost brace, so the one that would end the numerator is left out with the one that would end the subscript.
		(Latex, r"\frac{16_{", Latex, r"\frac{16_{"),
		(Latex, r"\sqrt[(", Latex, r"\sqrt[("),
		// What is written after an open brace would be inside it. Nemeth can say that a closed fraction holds an open radical.
		(Nemeth, "?>x/2#", Latex, r"\frac{\sqrt{x}}{2}"),
	] {
		let t = translate(input, from, to, &options);
		assert_eq!(t.text(), expected, "{input} to {to}");
		assert!(t.diagnostics().any(|d| d.class() == DiagnosticClass::Incomplete), "{input} to {to}");
	}
	let t = translate("x^{a+b", Latex, Latex, &options);
	assert!(t.diagnostics().any(|d| d.code == DiagnosticCode::UnclosedScript));
}

/// A brace left out at first is written once something follows it, and a numeral is something too.
#[test]
fn an_open_radical_before_a_numeral() {
	let mut b = TreeBuilder::new();
	let x = b.identifier("x");
	let mut root = b.sqrt(vec![x]);
	if let NodeKind::Radical { closed, .. } = &mut root.kind {
		*closed = false;
	}
	let two = b.number("2");
	let tree = b.row(vec![root, two]);
	let mut options = ascii();
	options.latex.unclosed = Unclosed::AsTyped;
	assert_eq!(render(&tree, Latex, &options).text(), r"\sqrt{x}2");
}

/// No radical sign is written that was not typed: after a level indicator with nothing after it, it would be read as part of a deeper level.
#[test]
fn a_nemeth_index_that_ends_in_a_level_indicator() {
	assert_eq!(translate("x;<n;^", Nemeth, Nemeth, &ascii()).text(), "x;<n;^");
}

/// The braille for `x′²` with the prime inside the grouping indicators, as MathCAT writes it.
#[test]
fn ueb_primes_that_begin_a_grouped_superscript() {
	let t = translate(";;x9<7#b>", Ueb, Latex, &ascii());
	assert_eq!(t.text(), "x'^2");
	assert!(t.is_clean());
}

/// What the UEB writer has to do beyond the published examples.
#[test]
fn ueb_writing() {
	for (latex, expected) in [
		// The groupsign `ar` is the closing grouping indicator too, so `arctan` is spelled out where one is to come.
		(r"x^{0\arctan}", ";;x9<#j;arctan>"),
		// A letter from a to j after a digit, with a script's end or a comma between (RUEB 6.5.2).
		("x^2a", "x;9#b;a"),
		("x^{0^0,a}", ";;x9<#j9#j1;a>"),
		// A capitalised word indicator would reach the function name.
		(r"A\Sigma\sin", ",a,.ssin"),
		// A letter that stands alone inside a script's brackets.
		(r"x^{(\sin b)}", r#"x;9"<sin ;b">"#),
		// One double prime is one symbol, and a triple prime is two.
		("x''", "x;77"),
		("x'''", ";;x777"),
	] {
		let t = translate(latex, Latex, Ueb, &ascii());
		assert_eq!(t.text(), expected, "{latex}");
		assert!(t.is_clean(), "{latex}: {:?}", t.diagnostics().collect::<Vec<_>>());
	}
}

/// What UEB readers would take for something else is reported on both sides.
#[test]
fn ueb_reading() {
	let codes = |braille: &str| {
		translate(braille, Ueb, Latex, &ascii()).parsed().diagnostics.iter().map(|d| d.code).collect::<Vec<_>>()
	};
	// Without grade 1 mode, a fraction is `of` and `with`, and the letter b standing alone is `but`.
	assert!(codes("(a./b)").contains(&DiagnosticCode::MissingIndicator));
	assert_eq!(codes("b"), [DiagnosticCode::MissingIndicator]);
	assert_eq!(codes(";b"), []);
	// `a`, `i`, and `o` are themselves.
	assert_eq!(codes("a"), []);
	// `gg` needs a letter on both sides (RUEB 10.6.5).
	assert_eq!(codes("x7"), []);
	assert_eq!(codes("x7b"), [DiagnosticCode::MissingIndicator]);
	assert!(codes("xy zw").contains(&DiagnosticCode::SignificantSpace));
	assert_eq!(codes(";;;x9a"), [DiagnosticCode::UnclosedDelimiter]);
	assert!(codes("#").contains(&DiagnosticCode::PartialToken));
}

/// A bar that may yet open a pair does not hold in what is around it.
#[test]
fn a_single_bar_in_a_script() {
	for (latex, braille) in [
		(r"x^{a\mid b}+c", r#"x^a\b"+c"#),
		(r"x_{a\mid b}^c", r"x;a\b^c"),
		(r"x^{a\mid b},c", r"x^a\b, ;c"),
		(r"x^{a\mid b}=c", r"x^a\b .k c"),
		(r"\sin^{a\mid b} x", r"sin^a\b x"),
		(r"\frac{x^{a\mid b}}{c}", r#"?x^a\b"/c#"#),
		(r"a\mid b^2+1", r#"a\b^2"+1"#),
	] {
		let t = translate(latex, Latex, Nemeth, &ascii());
		assert_eq!(t.text(), braille, "{latex}");
		assert!(t.is_clean(), "{latex}: {:?}", codes(&t));
		let back = translate(braille, Nemeth, Latex, &ascii());
		assert_eq!(back.text(), latex, "{braille}");
		let other: Vec<_> = codes(&back)
			.into_iter()
			.filter(|c| !matches!(c, DiagnosticCode::AmbiguousSymbol | DiagnosticCode::BarMayOpen))
			.collect();
		assert!(other.is_empty(), "{braille}: {other:?}");
	}
}

/// An ellipsis has a space on each side (Nemeth Rule 8.8.1), and between two spaces a bar means "such that" (Rule 21.13).
#[test]
fn a_single_bar_between_ellipses() {
	let print = translate(r"(\ldots|\ldots)", Latex, Nemeth, &ascii());
	assert_eq!(print.text(), r"(''' \ ''')");
	assert!(print.rendered().diagnostics.iter().any(|d| d.class() == DiagnosticClass::Ambiguous));
	let print = translate(r"(\ldots|x)", Latex, Nemeth, &ascii());
	assert_eq!(print.text(), r"(''' \x)");
	assert!(print.is_clean(), "{:?}", codes(&print));
}

/// With a space on each side a bar is "such that", even while a bar before it has no partner yet.
#[test]
fn such_that_after_a_single_bar() {
	for (latex, braille) in [
		(r"\{x^{a\mid b}\mid c=1\}", r".(x^a\b \ c .k #1.)"),
		(r"\{\sin^{a\mid b} \mid c=1\}", r".(sin^a\b \ c .k #1.)"),
		(r"\{a^{b_{c\mid d}}\mid e=1\}", r".(a^b^;c\d \ e .k #1.)"),
	] {
		let t = translate(latex, Latex, Nemeth, &ascii());
		assert_eq!(t.text(), braille, "{latex}");
		assert!(t.is_clean(), "{latex}: {:?}", codes(&t));
		let back = translate(braille, Nemeth, Latex, &ascii());
		assert_eq!(back.text(), latex, "{braille}");
		assert!(!back.parsed().has(DiagnosticClass::Unsupported), "{braille}: {:?}", codes(&back));
	}
}

#[test]
fn such_that_after_divides() {
	let (latex, ueb, nemeth) = (r"\{2\mid n\mid n<10\}", r##"_<#b_\n _\ ;n @< #aj_>"##, r#".(2\n \ n "k #10.)"#);
	for (text, notation) in [(r"_<#b_\n _\", Ueb), (r".(2\n \", Nemeth)] {
		assert_eq!(translate(text, notation, Latex, &ascii()).text(), r"\{2\mid n\mid", "{notation}");
	}
	// Print takes the first bar in braces for "such that", and it is not.
	for (text, notation) in [(ueb, Ueb), (nemeth, Nemeth)] {
		let read = mathbridge::parse(text, notation, &ascii());
		assert!(read.diagnostics.is_empty(), "{notation}: {:?}", read.diagnostics);
		assert_eq!(read.render(Ueb, &ascii()).text(), ueb, "{notation}");
		assert_eq!(read.render(Nemeth, &ascii()).text(), nemeth, "{notation}");
		let print = read.render(Latex, &ascii());
		assert_eq!(print.text(), latex);
		assert!(print.diagnostics.iter().any(|d| d.class() == DiagnosticClass::Ambiguous));
	}
}

/// Dots 4-6, 1-3 after a tilde is an equals sign under it if it ends there, and kappa if it does not.
#[test]
fn a_tilde_before_kappa() {
	for (latex, braille) in [(r"\sim\kappa", "@:.k"), (r"(0\mid\sim\kappa)", r"(0\@:.k)")] {
		let t = translate(latex, Latex, Nemeth, &ascii());
		assert_eq!(t.text(), braille, "{latex}");
		assert!(is_doubtful(&t), "{latex}: {:?}", codes(&t));
	}
	let t = translate(r"\sim\kappa x", Latex, Nemeth, &ascii());
	assert!(t.is_clean(), "{:?}", codes(&t));
	assert_eq!(translate(t.text(), Nemeth, Latex, &ascii()).text(), r"\sim\kappa x");
}

/// The space before an ellipsis makes a tilde look like a sign of comparison.
#[test]
fn a_tilde_before_an_ellipsis() {
	let t = translate(r"x=\sim\ldots", Latex, Nemeth, &ascii());
	assert!(is_doubtful(&t), "{:?}", codes(&t));
}

/// A tilde is spaced after an operand and unspaced anywhere else.
#[test]
fn the_two_tildes() {
	for (latex, nemeth, ueb) in [
		(r"x\sim y", "x @: y", ";x @9 ;y"),
		(r"\sim p", "@:p", "@9p"),
		(r"p\to\sim q", "p $o @:q", r";p ;\o @9q"),
		(r"p\lor\sim q", "p@+@:q", "p@6@9q"),
	] {
		for (notation, braille) in [(Nemeth, nemeth), (Ueb, ueb)] {
			let t = translate(latex, Latex, notation, &ascii());
			assert_eq!(t.text(), braille, "{latex}");
			assert_eq!(translate(braille, notation, Latex, &ascii()).text(), latex, "{braille}");
		}
	}
	let t = translate("p@:q", Nemeth, Latex, &ascii());
	assert_eq!(t.text(), r"p\sim q");
	assert!(codes(&t).contains(&DiagnosticCode::MissingSpace), "{:?}", codes(&t));
}

/// The Nemeth Code has no symbol for this sign. It is reported, and the tilde is not put in its place.
#[test]
fn the_not_sign_in_nemeth() {
	let t = translate(r"\neg p", Latex, Nemeth, &ascii());
	assert_eq!(t.text(), "p");
	assert!(t.diagnostics().any(|d| d.class() == DiagnosticClass::Unsupported));
}

/// Straight after `∃`, a bar is an exclamation point in Nemeth.
#[test]
fn a_bar_after_exists() {
	let t = translate(r"\exists|x|", Latex, Nemeth, &ascii());
	assert_eq!(t.text(), r"@=\x\");
	assert!(is_doubtful(&t), "{:?}", codes(&t));
}

/// Long arrows keep their length in print and lose it in braille.
#[test]
fn long_arrows() {
	for (latex, nemeth, ueb, short) in [
		(r"p\implies q", "p $77o q", r";;;p \77o q;'", r"p\Rightarrow q"),
		(r"p\iff q", "p $[77o q", r";;;p \w77ro q;'", r"p\Leftrightarrow q"),
	] {
		let mathml = translate(latex, Latex, MathMl, &ascii());
		assert!(mathml.text().contains(['⟹', '⟺']), "{}", mathml.text());
		for (notation, braille) in [(Nemeth, nemeth), (Ueb, ueb)] {
			assert_eq!(translate(latex, Latex, notation, &ascii()).text(), braille, "{latex}");
			assert_eq!(translate(braille, notation, Latex, &ascii()).text(), short, "{braille}");
		}
	}
}

/// `3:15` may be a ratio or a time of day, and print does not say. `\colon` is always a colon.
#[test]
fn colons_and_ratio_signs() {
	for (latex, nemeth, doubtful) in [
		("3:15", r##"#3 "1 #15"##, true),
		(r"3\colon 15", "#3_3#15", false),
		("a:b", ";a_3 ;b", true),
		("a:b::c:d", r#"a "1 b ;2 c "1 d"#, false),
		(r"f:X\to Y", ";f_3 ,x $o ,y", false),
		(r"\{x: x>0\}", ".(;x_3 x .1 #0.)", false),
	] {
		let t = translate(latex, Latex, Nemeth, &ascii());
		assert_eq!(t.text(), nemeth, "{latex}");
		assert_eq!(is_doubtful(&t), doubtful, "{latex}: {:?}", codes(&t));
		let back = translate(nemeth, Nemeth, Nemeth, &ascii());
		assert_eq!(back.text(), nemeth);
		assert!(back.is_clean(), "{nemeth}: {:?}", codes(&back));
	}
}

/// The punctuation indicator returns to the baseline (Nemeth Rule 14.8.2), so a mark inside a script has the level stated before it.
#[test]
fn punctuation_and_levels() {
	for (latex, nemeth) in [("x^2; y", "x^2_2 ;y"), ("x_{a;b}", "x;a;_2b"), ("x_{a_b;c}", "x;a;;b;_2c")] {
		assert_eq!(translate(latex, Latex, Nemeth, &ascii()).text(), nemeth, "{latex}");
		let back = translate(nemeth, Nemeth, Nemeth, &ascii());
		assert_eq!(back.text(), nemeth);
		assert!(back.is_clean(), "{nemeth}: {:?}", codes(&back));
	}
}

/// A colon is the same cell as a ratio sign in UEB. The space after it is what shows which it is.
#[test]
fn a_colon_in_ueb() {
	let spaced = translate(";f3 ;x", Ueb, Latex, &ascii());
	assert_eq!(spaced.text(), r"f\colon x");
	assert!(spaced.is_clean(), "{:?}", codes(&spaced));
	let unspaced = translate("x;3y", Ueb, Latex, &ascii());
	assert!(is_doubtful(&unspaced), "{:?}", codes(&unspaced));
}

/// A full stop after a numeral is braille of its own in Nemeth. In UEB it is a decimal point too, and LaTeX input that ends in one may be either: it is read as a full stop, and `3.{}` is a decimal point.
#[test]
fn a_full_stop_after_a_numeral() {
	assert_eq!(translate("3{.}", Latex, Nemeth, &ascii()).text(), "#3_4");
	assert_eq!(translate("3.", Latex, Nemeth, &ascii()).text(), "#3_4");
	assert_eq!(translate("3.{}", Latex, Nemeth, &ascii()).text(), "#3.");
	for t in [translate("3.", Latex, Nemeth, &ascii()), translate("#c4", Ueb, Latex, &ascii())] {
		assert!(is_doubtful(&t), "{}: {:?}", t.text(), codes(&t));
	}
}

/// Where an operand would be, a question mark is the general omission symbol in Nemeth (Rule 11.1.1). After an operand it is punctuation, and between two it could be either. The UEB is from section 3.6 of the guidelines.
#[test]
fn a_question_mark_for_an_operand() {
	for (latex, nemeth, ueb) in [
		("3+7=?", "#3+7 .k =", r#"#c"6#g "7 ;8"#),
		("7-?=5", "#7-= .k #5", r##"#g"-8 "7 #e"##),
		("x^{?}=8", "x^= .k #8", r##";;x9<8> "7 #h"##),
		("?+?=10", "=+= .k #10", r##";8"68 "7 #aj"##),
		("(5,?)", "(5, =)", r##""<#e1 ;8">"##),
		("(?,5)", "(=, 5)", r##""<;81 #e">"##),
		("3+7=10?", "#3+7 .k #10_8", r##"#c"6#g "7 #aj8"##),
	] {
		for (text, notation) in [(latex, Latex), (nemeth, Nemeth), (ueb, Ueb)] {
			for (wanted, to) in [(latex, Latex), (nemeth, Nemeth), (ueb, Ueb)] {
				let t = translate(text, notation, to, &ascii());
				assert_eq!(t.text(), wanted, "{text} to {to}");
				assert!(t.is_clean(), "{text} to {to}: {:?}", codes(&t));
			}
			for between in [MathMl, AsciiMath] {
				let there = translate(text, notation, between, &ascii());
				assert_eq!(translate(there.text(), between, Latex, &ascii()).text(), latex, "{text} through {between}");
			}
		}
	}
	for (text, notation) in [
		(r"7\times2?14", Latex),
		("<mn>7</mn><mo>?</mo><mn>14</mn>", MathMl),
		("7?14", AsciiMath),
		// Example 11-16, and part of Example 11-25.
		("#16./4 = #4", Nemeth),
		("#7+1==", Nemeth),
	] {
		let read = mathbridge::parse(text, notation, &ascii());
		assert!(read.has(DiagnosticClass::Ambiguous) || read.has(DiagnosticClass::Unsupported), "{text}");
	}
	assert_eq!(translate("<mn>3</mn><mo>=</mo><mi>?</mi>", MathMl, Nemeth, &ascii()).text(), "#3 .k =");
}

/// Blanks: the long dash of Nemeth Rule 11.1.2, and the low line of section 3.6 of the UEB guidelines.
#[test]
fn blanks() {
	for (latex, nemeth, ueb) in [
		(r"3+7=\_\_\_", "#3+7 .k ----", r#"#c"6#g "7 .-"#),
		(r"3+\_\_\_=7", "#3+ ---- .k #7", r##"#c"6.- "7 #g"##),
		(r"\_\_\_-5=3", "---- -#5 .k #3", r#".-"-#e "7 #c"#),
		(r"\frac{\_\_\_}{4}=3", "?----/4# .k #3", r##";(.-./#d) "7 #c"##),
		(r"10^{3+\_\_\_}=10^5", "#10^3+ ---- .k #10^5", r##"#aj9<#c"6.-> "7 #aj9#e"##),
	] {
		for (text, notation) in [(latex, Latex), (nemeth, Nemeth), (ueb, Ueb)] {
			for (wanted, to) in [(latex, Latex), (nemeth, Nemeth), (ueb, Ueb)] {
				let t = translate(text, notation, to, &ascii());
				assert_eq!(t.text(), wanted, "{text} to {to}");
				assert!(t.is_clean(), "{text} to {to}: {:?}", codes(&t));
			}
			for between in [MathMl, AsciiMath] {
				let there = translate(text, notation, between, &ascii());
				let back = translate(there.text(), between, Latex, &ascii());
				assert_eq!(back.text(), latex, "{text} through {between}");
				assert!(there.is_clean() && back.is_clean(), "{text} through {between}");
			}
		}
	}
	for (text, notation) in [
		(r"3+\_", Latex),
		(r"3+\underline{\quad}", Latex),
		(r"3+\underline{\hspace{1.5cm}}", Latex),
		(r"3+\underline{~~ \,}", Latex),
		(r"3+\text{\_\_\_\_}", Latex),
		("<mn>3</mn><mo>+</mo><mi>_</mi>", MathMl),
		("<mn>3</mn><mo>+</mo><mo>__</mo>", MathMl),
		("<mn>3</mn><mo>+</mo><mtext>____</mtext>", MathMl),
		(r#"3+"__""#, AsciiMath),
	] {
		let t = translate(text, notation, Nemeth, &ascii());
		assert_eq!(t.text(), "#3+ ----", "{text}");
		assert!(t.is_clean(), "{text}: {:?}", codes(&t));
	}
	// Over or under something, a line is not a blank.
	assert_eq!(translate("<munder><mi>x</mi><mo>_</mo></munder>", MathMl, Latex, &ascii()).text(), r"\underline{x}");
	for between in [MathMl, AsciiMath, Nemeth, Ueb] {
		let there = translate(r"\sum_{n=1}^{\_\_\_}n", Latex, between, &ascii());
		let back = translate(there.text(), between, Latex, &ascii());
		assert_eq!(back.text(), r"\sum_{n=1}^{\_\_\_}n", "{between}");
	}
	// These have something in them.
	for latex in [r"\underline{x}", r"\underline{\quad x}", r"\underline{}", r"\underline{\quadx}", r"\underline{\quad"]
	{
		let tree = mathbridge::parse(latex, Latex, &ascii()).tree().to_string();
		assert!(!tree.contains(r#"(op "_")"#), "{latex} is {tree}");
	}
	assert_eq!(translate(r"\text{a\_b}", Latex, Latex, &ascii()).text(), r"\text{a\_b}");
	// Without its space.
	let t = translate("#7+----", Nemeth, Latex, &ascii());
	assert_eq!(t.text(), r"7+\_\_\_");
	assert!(codes(&t).contains(&DiagnosticCode::MissingSpace));
}

/// Text in the three notations that have it. What Nemeth needs around it, the writer supplies, and print spacing around it is not kept.
#[test]
fn words_in_print_and_braille() {
	let options = ascii();
	for (latex, braille, back) in [
		(r"x=2\text{ or }3", "x .k #2 or #3", r"x=2\text{ or }3"),
		(r"20\mbox{ft}", "#20 ft", r"20\text{ ft}"),
		(r"a\text{ is prime}", ";a is prime", r"a\text{ is prime}"),
		(r"x\text{, where }y=2", ";x, where y .k #2", r"x,\text{ where }y=2"),
	] {
		let t = translate(latex, Notation::Latex, Notation::Nemeth, &options);
		assert_eq!(t.text(), canonical(braille), "{latex}");
		let read = translate(braille, Notation::Nemeth, Notation::Latex, &options);
		assert_eq!(read.text(), back, "{braille}");
	}
	let t =
		translate("<math><mn>3</mn><mtext>&#xA0;sq.  ft.</mtext></math>", Notation::MathMl, Notation::Latex, &options);
	assert!(t.is_clean());
	assert_eq!(t.text(), r"3\text{ sq. ft.}");
}

/// What cannot be written is reported, and never left out in silence.
#[test]
fn words_that_cannot_be_written() {
	let options = ascii();
	for (latex, to) in [(r"\text{x@y}", Notation::Nemeth), (r"\text{x@y}", Notation::Ueb)] {
		let t = translate(latex, Notation::Latex, to, &options);
		assert!(t.rendered().diagnostics.iter().any(|d| d.class() == DiagnosticClass::Unsupported), "{latex}");
	}
	let parsed = mathbridge::parse(r"\text{if $x$}", Notation::Latex, &options);
	assert!(parsed.has(DiagnosticClass::Unsupported));
}

/// Letters that spell a word may still be a product.
#[test]
fn a_word_or_a_product() {
	let options = ascii();
	let read = mathbridge::parse("rate", Notation::Nemeth, &options);
	assert!(read.has(DiagnosticClass::Ambiguous));
	for product in ["abcde", "xy", "ma", "a4b4c4"] {
		let read = mathbridge::parse(product, Notation::Nemeth, &options);
		assert!(read.diagnostics.is_empty(), "{product}: {:?}", read.diagnostics);
		read.tree().walk(&mut |node| assert!(!matches!(node.kind, mathbridge::NodeKind::Text(_)), "{product}"));
	}
}

/// Each kind of mistake and gap in an expression with something over or under it: the LaTeX for what is there, and what must be said of it.
#[test]
fn mistakes_in_modified_expressions() {
	use DiagnosticClass::{Incomplete, Malformed};
	let options = ascii();
	for (braille, latex, class) in [
		// Typed from left to right.
		(r#"""#, "", Incomplete),
		(r#""x+y"#, "x+y", Incomplete),
		(r#""x+y<"#, r"\overset{}{x+y}", Incomplete),
		(r#""x+y<:"#, r"\overline{x+y}", Incomplete),
		(r#""lim%x $o #0"#, r"\lim_{x\to0}", Incomplete),
		// Rule 15.2.1: the multipurpose indicator is missing, or is only the baseline indicator.
		("x+y<:]", "x+y", Malformed),
		(r#"x^2"y+z<:]"#, r"x^2\overline{y+z}", Malformed),
		// Rules 15.3 and 15.4.
		(r#""x+y<<:]"#, r"\overline{x+y}", Malformed),
		(r#""x+y<:%a]"#, r"\overline{\underset{a}{x+y}}", Malformed),
		// One termination indicator too many.
		(r#""x+y<:]]"#, r"\overline{x+y}", Malformed),
	] {
		let t = translate(braille, Nemeth, Latex, &options);
		assert_eq!(t.text(), latex, "{braille}");
		assert!(t.parsed().has(class), "{braille}: {:?}", t.parsed().diagnostics);
	}
}

/// The directly-over indicator is the index-of-radical indicator too, and both end with the termination indicator.
#[test]
fn over_or_the_index_of_a_radical() {
	for (braille, latex) in [
		(r#""x<a>2]]"#, r"\overset{a\sqrt{2}}{x}"),
		(r#""a<3>x]<:]"#, r"\overline{a\sqrt[3]{x}}"),
		(r#""<3>x]<:]"#, r"\overline{\sqrt[3]{x}}"),
		(r#">"x+y<:]]"#, r"\sqrt{\overline{x+y}}"),
		(r#"<"x+y<:]>z]"#, r"\sqrt[\overline{x+y}]{z}"),
		(r#"@:"@:<0>0]"#, r"\sim\sim\sqrt[0]{0}"),
	] {
		let t = translate(braille, Nemeth, Latex, &ascii());
		assert_eq!(t.text(), latex, "{braille}");
		assert!(t.parsed().diagnostics.is_empty(), "{braille}: {:?}", t.parsed().diagnostics);
		assert_eq!(t.parsed().render(Nemeth, &ascii()).text(), canonical(braille));
	}
}

/// Braille writes a large operator as the letter or the sign that it looks like. Limits show which it is, and without any the writer has to say that the reader cannot know.
#[test]
fn a_sum_or_a_sigma() {
	let t = translate(r"\sum_nx", Latex, Nemeth, &ascii());
	assert!(t.is_clean());
	for latex in [r"\sum x", r"\sum\nolimits_nx", r"\bigcup A"] {
		let t = translate(latex, Latex, Nemeth, &ascii());
		assert!(t.rendered().diagnostics.iter().any(|d| d.class() == DiagnosticClass::Ambiguous), "{latex}");
	}
	assert!(translate(r"\Sigma x", Latex, Nemeth, &ascii()).is_clean());
	assert_eq!(translate(r"\bar{\Sigma}", Latex, Nemeth, &ascii()).text(), ".,s:");
	assert_eq!(translate(".,s:", Nemeth, Latex, &ascii()).text(), r"\bar{\Sigma}");
}

/// Rule 21.9: a bar over or under a sign of comparison is a part of the sign, which is not supported.
#[test]
fn a_sign_compounded_vertically_is_reported() {
	for latex in [r"a\overline{=}b", r"a\underset{\sim}{=}b", r"a\overrightarrow{=}b", r"A\underline{\cup}B"] {
		let t = translate(latex, Latex, Nemeth, &ascii());
		assert!(t.rendered().diagnostics.iter().any(|d| d.class() == DiagnosticClass::Unsupported), "{latex}");
	}
}

/// Examples 20-32 and 20-44, whose capital alpha LaTeX has no command for.
#[test]
fn modified_signs_of_operation() {
	let set = "<mrow><mi>α</mi><mo>∈</mo><mi>Α</mi></mrow>";
	let x = "<msub><mi>x</mi><mi>α</mi></msub>";
	for (mathml, braille, incomplete) in [
		(format!("<math><munder><mo>⋂</mo>{set}</munder>{x}</math>"), r#"".%%.a `e .,a]x;.a"#, false),
		(format!("<math><munder><mo>×</mo>{set}</munder>{x}</math>"), r#""`*%.a `e .,a]x;.a"#, true),
	] {
		let t = translate(&mathml, MathMl, Nemeth, &ascii());
		assert_eq!(t.text(), canonical(braille));
		// A cross has an operand before it, other than in an example.
		assert_eq!(!t.is_clean(), incomplete, "{:?}", t.diagnostics().collect::<Vec<_>>());
		assert_eq!(translate(braille, Nemeth, MathMl, &ascii()).text(), mathml);
	}
}

/// LaTeX has several ways to say what is over or under something.
#[test]
fn limits_and_accents_in_latex() {
	for (latex, same) in [
		(r"\lim\limits_{x\to0} f", r"\lim_{x\to0} f"),
		(r"\int\nolimits_0^1x", r"\int_0^1x"),
		(r"\stackrel{a}{\to}", r"\overset{a}{\to}"),
		(r"\overline{\underline{x}}", r"\underline{\overline{x}}"),
		(r"\widehat{x}", r"\hat{x}"),
		(r"\underset{n}{\overset{m}{\sum}}a", r"\sum_n^ma"),
		(r"\underbrace{a+b}_2", r"\underset{2}{\underbrace{a+b}}"),
		(r"\underset{\hat{}}{x}", r"\underset{\hat{}}{x}"),
	] {
		let read = |latex| mathbridge::parse(latex, Latex, &ascii()).tree().clone();
		assert!(read(latex).same_structure(&read(same)), "{latex}: {} and {}", read(latex), read(same));
	}
	assert!(!translate(r"\limits x", Latex, Nemeth, &ascii()).is_clean());
	assert!(!translate(r"\underaccent{x}{y}", Latex, Nemeth, &ascii()).is_clean());
}

/// A numeral goes on through a digit with a bar (Rule 15.13.1), and a full stop before one is not a decimal point.
#[test]
fn barred_digits_in_a_numeral() {
	let options = ascii();
	for latex in [r".\bar{3}", r"12{,}\underline{7}52", r".\underset{a}{3}", r"a.\ldots", r".\overline{\overline{3}}"] {
		let t = translate(latex, Latex, Latex, &options);
		assert_eq!(t.text(), latex);
	}
	let mut b = TreeBuilder::new();
	let (a, stop, three, bar) = (b.identifier("a"), b.operator("."), b.number("3"), b.operator("¯"));
	let three = b.modified(three, mathbridge::tree::UnderOver::Over(vec![bar]));
	let tree = b.row(vec![a, stop, three]);
	let written = render(&tree, Latex, &options);
	assert!(mathbridge::parse(written.text(), Latex, &options).tree().same_structure(&tree), "{}", written.text());
}

/// Found by the property tests: a modifier of a high order makes the tree as deep as its order, whatever the limit on nesting is.
#[test]
fn modifiers_of_high_order_are_bounded() {
	let mut options = Options::default();
	for depth in [1, 2, 3, 64] {
		options.limits.max_depth = depth;
		let mut braille = String::from(r#""x"#);
		for order in 1..100 {
			braille += &"%".repeat(order);
			braille += "n";
		}
		check_everything(&(braille + "]"), Nemeth, &options);
		check_everything(&(r"\overset{a}{".repeat(100) + "x"), Latex, &options);
		check_everything(&(r"\bar".repeat(200) + "x"), Latex, &options);
		check_everything(&(r#"""#.repeat(200) + "x" + &"<a]".repeat(200)), Nemeth, &options);
	}
}

/// Found by the property tests: what is over all of an expression that begins with a barred digit is not over a numeral, so a full stop before it is not a decimal point.
#[test]
fn a_full_stop_before_an_expression_that_begins_with_a_barred_digit() {
	for latex in [r"a.\overline{\bar{0}+z}", r"a.\overline{\bar{0}^2}", r"a.\overline{0{.}0}"] {
		let t = translate(latex, Latex, Latex, &ascii());
		assert_eq!(t.text(), latex);
		assert!(matches!(&t.parsed().tree().row_items().unwrap()[1].kind, NodeKind::Operator(op) if op == "."));
	}
}

/// What `<mmultiscripts>` can hold, and what it is in LaTeX and in Nemeth.
#[test]
fn scripts_on_both_sides_in_mathml() {
	for (children, latex, braille) in [
		("<mi>x</mi><mprescripts/><mi>n</mi><none/>", "{}_nx", r#";n"x"#),
		("<mi>x</mi><mi>a</mi><mi>b</mi>", "x_a^b", "x;a^b"),
		("<mi>x</mi><none/><mi>b</mi><mprescripts/><mi>a</mi><none/>", "{}_ax^b", r#";a"x^b"#),
		("<mi>x</mi><mi>a</mi><none/><none/><mi>b</mi>", "{x_a}^b", r#"x;a"^b"#),
		("<mi>x</mi><mprescripts/><mi>a</mi><none/><none/><mi>b</mi>", "{}_a{}^bx", r#";a"^b"x"#),
		// A script that is not there can be an empty row, too.
		("<mi>x</mi><mprescripts/><mrow></mrow><mi>b</mi>", "{}^bx", r#"^b"x"#),
	] {
		let mathml = format!("<math><mmultiscripts>{children}</mmultiscripts></math>");
		let t = translate(&mathml, MathMl, Latex, &ascii());
		assert_eq!(t.text(), latex);
		assert!(t.is_clean(), "{mathml}: {:?}", codes(&t));
		let t = translate(&mathml, MathMl, Nemeth, &ascii());
		assert_eq!(t.text(), braille);
		check_everything(&mathml, MathMl, &ascii());
	}
	// Half a pair, and no base. What is there is kept, and it is said.
	for (children, latex) in [("<mi>x</mi><mi>a</mi>", "x_a"), ("<mprescripts/><mi>a</mi><none/>", "{}_a")] {
		let mathml = format!("<math><mmultiscripts>{children}</mmultiscripts></math>");
		let t = translate(&mathml, MathMl, Latex, &ascii());
		assert_eq!(t.text(), latex);
		assert!(codes(&t).contains(&DiagnosticCode::WrongArity), "{mathml}: {:?}", codes(&t));
	}
}

/// A left script needs something to belong to.
#[test]
fn a_left_script_with_nothing_after_it() {
	for latex in ["{}_a", "x+{}_a", "{}_a+b", "({}_a)"] {
		let t = translate(latex, Latex, MathMl, &ascii());
		assert!(codes(&t).contains(&DiagnosticCode::MissingBase), "{latex}: {:?}", codes(&t));
	}
	for latex in ["x+{}_ay", "x={}_ay", "{}_a(b)", "{}_a{}^bx", r"{}_a\sqrt{x}", "{}_a|x|"] {
		let t = translate(latex, Latex, Nemeth, &ascii());
		assert!(t.is_clean(), "{latex}: {:?}", codes(&t));
		assert_eq!(translate(t.text(), Nemeth, Latex, &ascii()).text(), latex);
	}
}

/// A left script after an operand has the braille of a right script on it. The writer says so.
#[test]
fn a_left_script_after_an_operand_is_reported() {
	for (latex, notation) in [("2{}^3y", Nemeth), ("2{}^3y", Ueb), ("p_b{}^cx", Ueb), (r"\sqrt{{}^3x}", Ueb)] {
		let t = translate(latex, Latex, notation, &ascii());
		assert!(is_doubtful(&t), "{latex}: {:?}", codes(&t));
	}
	// So does what is not finished.
	let t = translate(";<#j<9", Ueb, Ueb, &ascii());
	assert!(is_doubtful(&t), "{:?}", codes(&t));
	// The space after a function name keeps the two apart.
	let t = translate(r"\sin{}^ax", Latex, Nemeth, &ascii());
	assert_eq!(t.text(), r#"sin ^a"x"#);
	assert!(t.is_clean());
	assert_eq!(translate(t.text(), Nemeth, Latex, &ascii()).text(), r"\sin{}^ax");
}

/// GTM 12.2: two indicators on one item need grouping indicators, but for what is under and over a sum (GTM 7.9).
#[test]
fn more_than_one_thing_on_an_item_in_ueb() {
	for (latex, braille) in [
		(r"\bar{x}_1", ";;<x:>5#a"),
		(r"\hat{\overline{x}}", r#";;<x:>":"#),
		(r"\underline{\overline{x}}", ";;<x,:>:"),
		(r"\underset{a}{\overset{b}{x}}", "x.5a.9b"),
		(r"\underset{b}{\underset{a}{x}}", ";;<x.5a>.5b"),
		(r"\varlimsup_{n} x", ";;<<lim>:>.5nx"),
		(r"\overline{x_1}", ";;<x5#a>:"),
		(r"\bar{x}'", ";;x:7"),
		(r"a\overset{b}{=}c", "a \"7.9b ;c"),
	] {
		let t = translate(latex, Latex, Ueb, &ascii());
		assert_eq!(t.text(), braille);
		assert!(t.is_clean(), "{latex}: {:?}", codes(&t));
		let back = translate(braille, Ueb, Ueb, &ascii());
		assert!(back.parsed().tree().same_structure(t.parsed().tree()), "{braille}: {}", back.parsed().tree());
		assert!(back.is_clean(), "{braille}: {:?}", codes(&back));
	}
	// Without them, the braille can be read in two ways, or is not correct.
	for (braille, code) in [
		(";;x9y:", DiagnosticCode::AmbiguousSymbol),
		(";;x.9a5b", DiagnosticCode::AmbiguousSymbol),
		(";;x.5a.5b", DiagnosticCode::AmbiguousSymbol),
		(";;lim:", DiagnosticCode::AmbiguousSymbol),
		(";;x:^4", DiagnosticCode::MissingIndicator),
		(";;x:5#a", DiagnosticCode::MissingIndicator),
		// And these lack a grade 1 indicator, or an item.
		("x:", DiagnosticCode::MissingIndicator),
		("!x", DiagnosticCode::MissingIndicator),
		(";:", DiagnosticCode::UnexpectedToken),
		("x.9", DiagnosticCode::MissingModifier),
		(".9a", DiagnosticCode::MissingBase),
	] {
		let t = translate(braille, Ueb, Latex, &ascii());
		assert!(codes(&t).contains(&code), "{braille}: {:?}", codes(&t));
		check_everything(braille, Ueb, &ascii());
	}
}

/// Signs that UEB has no braille for are left out, and that is reported. What they are over is kept.
#[test]
fn marks_that_ueb_does_not_have() {
	for (latex, braille) in [(r"\check{x}", ";x"), (r"\overbrace{x+y}", r#"x"6y"#), (r"\underset{\smile}{x}", ";x")] {
		let t = translate(latex, Latex, Ueb, &ascii());
		assert_eq!(t.text(), braille);
		assert!(codes(&t).contains(&DiagnosticCode::NotRepresentable), "{latex}: {:?}", codes(&t));
	}
}

/// Digits with a dot or a bar are in grouping indicators when the numeral begins before them (GTM 12.1), and the point before them is a decimal point.
#[test]
fn recurring_decimals_in_ueb() {
	for (latex, braille) in
		[(r"0.\dot{3}", "#j4<#c>^4"), (r".\bar{3}", "#4<#c>:"), (r"12{,}\underline{7}52", "#ab1<#g>,:#eb")]
	{
		let t = translate(latex, Latex, Ueb, &ascii());
		assert_eq!(t.text(), braille);
		let back = translate(braille, Ueb, Latex, &ascii());
		assert_eq!(back.text(), latex);
		assert!(t.is_clean() && back.is_clean(), "{latex}: {:?} {:?}", codes(&t), codes(&back));
	}
}

/// A sum without limits is the letter sigma in braille, a double integral is two integral signs, and a lone bar in what is not finished may be the first of a pair.
#[test]
fn signs_ueb_cannot_tell_apart_are_reported() {
	for latex in [r"\sum x", r"\int\int x", r"\overset{\ldots}{x}"] {
		let t = translate(latex, Latex, Ueb, &ascii());
		assert!(is_doubtful(&t), "{latex}: {:?}", codes(&t));
	}
	let t = translate(r#";;x9<<"6_\#j>"#, Ueb, Ueb, &ascii());
	assert!(is_doubtful(&t), "{:?}", codes(&t));
}

/// Words in UEB are contracted where the crate has a form for them, and otherwise spelled out, with grade 1 indicators where they could have been contracted (GTM 1.7.5). Units are spaced (GTM 3.1.5).
#[test]
fn words_in_ueb() {
	for (latex, braille) in [
		(r"x=2\text{ or }3", r#";x "7 #b or #c"#),
		(r"x=2\text{ and }x=3", r#";x "7 #b & ;x "7 #c"#),
		(r"x\text{ if }x>0", ";x if ;x @> #j"),
		(r"P(A\text{ or }B)", r#",p"<,a or ;,b">"#),
		(r"x,\text{where }y=2", r#";x1 ": ;y "7 #b"#),
		(r"60\text{ mi.}/\text{hr.}", "#fj mi4_/hr4"),
		(r"10.5\text{ m.p.h.}", "#aj4e m4p4h4"),
		(r"5\text{ min}", "#e ;;min"),
		(r"3\text{ ft}-2\text{ in.}+x", r#"#c ft "- #b in4 "6 ;x"#),
		(r"-3\text{ ft}", r#""-#c ft"#),
		(r"6.7\times10^8\text{ mph}", r##"#f4g"8#aj9#h mph"##),
		(r"\frac{1\text{ hr}}{60\text{ s}}", ";(#a hr./#fj s;)"),
		(r"(3\text{ yd})^2", r#""<#c yd">;9#b"#),
		(r"xy\text{-plane}", "xy-plane"),
		(r"v_{\text{initial}}", ";;v5<initial>"),
	] {
		let t = translate(latex, Latex, Ueb, &ascii());
		assert_eq!(t.text(), braille);
		assert!(t.is_clean(), "{latex}: {:?}", codes(&t));
		let back = translate(braille, Ueb, Ueb, &ascii());
		assert!(back.parsed().tree().same_structure(t.parsed().tree()), "{braille}: {}", back.parsed().tree());
		assert!(back.is_clean(), "{braille}: {:?}", codes(&back));
	}
}

/// Words are contracted where the crate has a form for them (GTM 1.7.6), but not in a grade 1 passage, in a script, beside a hyphen, or where a shortform or a strong wordsign does not stand alone (RUEB 2.6). The strong contractions for `and`, `for`, and `the` need only a space after them, and `greater` has another form where it does not stand alone (RUEB 10.9.2).
#[test]
fn contracted_words_in_ueb() {
	for (latex, braille) in [
		(r"\text{the sum of }x\text{ and }y", "! sum ( ;x & ;y"),
		(r"x_a=x_b=x_c\text{ and }y", r#";;;x5a "7 x5b "7 x5c and y;'"#),
		(r"x_{\text{time}}", ";;x5<time>"),
		(r"\frac{\text{time}}{2}", r#";("t./#b)"#),
		(r"\frac{\text{greater}}{2}", ";(gr1t]./#b)"),
		(r"\frac{\text{the sum}}{n}", ";(! sum./n;)"),
		(r"(\text{for }x>0)", r#""<= ;x @> #j">"#),
		(r"5\text{ pounds}", "#e p.ds"),
		(r"\text{the year}", "! ye>"),
		(r"\text{The year}", ";;,the ye>"),
	] {
		let t = translate(latex, Latex, Ueb, &ascii());
		assert_eq!(t.text(), braille);
		assert!(t.is_clean(), "{latex}: {:?}", codes(&t));
		let back = translate(braille, Ueb, Ueb, &ascii());
		assert!(back.parsed().tree().same_structure(t.parsed().tree()), "{braille}: {}", back.parsed().tree());
		assert!(back.is_clean(), "{braille}: {:?}", codes(&back));
	}
	assert_eq!(translate(r"\text{one-to-one}", Latex, Ueb, &ascii()).text(), ";;one-to-one");
	let mut options = ascii();
	options.ueb.grade1 = true;
	assert_eq!(translate(r"\text{the sum of }x", Latex, Ueb, &options).text(), "the sum of x");
}

/// What UEB writes the same is reported: a short word or a product, a label or a function name, and initials or points.
#[test]
fn words_ueb_cannot_tell_apart_are_reported() {
	for latex in [r"\text{rate}=5", r"S_{\text{max}}", r"\text{SD}=1.9", r"\text{m}=5"] {
		let t = translate(latex, Latex, Ueb, &ascii());
		assert!(is_doubtful(&t), "{latex}: {:?}", codes(&t));
	}
	// And letters that spell nothing are a product.
	for braille in ["xyz", "abcd", ",,xy", "mx"] {
		let read = mathbridge::parse(braille, Ueb, &ascii());
		assert!(read.diagnostics.is_empty(), "{braille}: {:?}", read.diagnostics);
		read.tree().walk(&mut |node| assert!(!matches!(node.kind, mathbridge::NodeKind::Text(_)), "{braille}"));
	}
	// Contracted words the crate has no form for are not read, and not passed over.
	for braille in [r#"*air "7 #e"#, "#e h\\rly", r#""k "7 #e"#] {
		assert!(!codes(&translate(braille, Ueb, Latex, &ascii())).is_empty(), "{braille}");
	}
}

/// The space after a function name and its subscript does not make a word of the subscript.
#[test]
fn letters_in_the_subscript_of_a_function_name() {
	for latex in [r"\sin_{aa}!", r"\log_{ab} \frac{1}{2}"] {
		let t = translate(latex, Latex, Nemeth, &ascii());
		let back = translate(t.text(), Nemeth, Latex, &ascii());
		assert!(back.parsed().tree().same_structure(t.parsed().tree()), "{}: {}", t.text(), back.parsed().tree());
	}
}

/// What the property tests found in the AsciiMath reader and writer.
#[test]
fn asciimath_as_it_was_typed() {
	let mut options = ascii();
	options.asciimath.unclosed = Unclosed::AsTyped;
	for input in [
		"0/sqrt",
		"{:0'^(",
		"{::}_(sqrt(sin{:0/",
		"sqrt(sin_0{:0/sqrt(0",
		"root(0/sqrt(0",
		"0 .bar((0))",
		"0 .bar(6)",
		"lim_(N -> oo)sum",
		"frac(a)",
		"(a:}+b",
	] {
		check_everything(input, AsciiMath, &options);
		let t = translate(input, AsciiMath, AsciiMath, &options);
		let back = mathbridge::parse(t.text(), AsciiMath, &options);
		assert!(back.tree().same_structure(t.parsed().tree()), "{input}: {} is {}", t.text(), back.tree());
	}
	// A script with nothing before it, where nothing more can be nested.
	options.limits.max_depth = 1;
	check_everything("(0{:':}^2)/()", AsciiMath, &options);
}

/// The end of a script inside a fraction stays inside the fraction, though its markup has no counterpart.
#[test]
fn a_cursor_between_closing_tags() {
	let input = "<math><mfrac><mi>b</mi><msup><mi>a</mi><mn>2</mn></msup></mfrac><mi>c</mi></math>";
	let t = translate(input, MathMl, AsciiMath, &ascii());
	assert_eq!(t.text(), "b/a^2 c");
	for at in input.find("</mn>").unwrap()..input.find("</mfrac>").unwrap() {
		assert!(t.to_target(at, Affinity::After).unwrap().offset <= 5, "{at}");
	}
}

/// AsciiMath looks for a matrix in invisible brackets as well, so they do not keep one from being seen. An empty pair before the first row does.
#[test]
fn a_pair_in_brackets_is_not_written_as_a_matrix() {
	let t = translate("((a,b))", Latex, AsciiMath, &ascii());
	assert_eq!(t.text(), "({::}(a,b))");
	assert!(mathbridge::parse(t.text(), AsciiMath, &ascii()).diagnostics.is_empty());
	assert!(mathbridge::parse("({:(a,b):})", AsciiMath, &ascii()).has(DiagnosticClass::Unsupported));
}

/// Whatever ends with something unfinished is unfinished itself, so no closing indicator is written for it.
#[test]
fn asciimath_that_ends_in_something_unfinished() {
	for (input, braille) in [("1/sqrt(2", "?1/>2"), ("sqrt sqrt(2", ">.>2"), ("1/x^(2", "?1/x^2"), ("1/|a", "?1/\\a")] {
		assert_eq!(translate(input, AsciiMath, Nemeth, &ascii()).text(), canonical(braille), "{input}");
	}
}

/// A grade 1 indicator before the sign that closes a fraction is in the fraction, though it belongs to neither the sign nor the letter before it.
#[test]
fn a_cursor_before_a_closing_indicator() {
	let t = translate("⠰⠷⠼⠚⠀⠲⠲⠲⠨⠌⠁⠰⠾⠸⠱", Ueb, AsciiMath, &Options::default());
	assert_eq!(t.text(), "tilde((0 ...)/a)");
	assert_eq!(t.to_target(33, Affinity::After).unwrap().offset, 15);
}

/// Unfinished UEB that would be read as something else when it is written again is reported. What is merely unfinished is not.
#[test]
fn unfinished_ueb_that_changes_is_reported() {
	for braille in ["⠸⠳⠰⠣⠼⠚⠸⠳⠼⠚⠜", "⠰⠰⠩⠣⠔", "⠐⠶⠰⠱⠀⠰⠰⠤⠏⠇⠁⠝⠑⠢"]
	{
		assert!(is_doubtful(&translate(braille, Ueb, Ueb, &ascii())), "{braille}");
	}
	for latex in [r"\frac{1}{", r"\sqrt{x", "x^", "(a+b", r"\overline{x+y"] {
		assert!(!is_doubtful(&translate(latex, Latex, Ueb, &ascii())), "{latex}");
	}
}

/// Parentheses that are printed under a bar are no part of a numeral, so a full stop before them is not a decimal point.
#[test]
fn a_full_stop_before_a_bar_over_parentheses() {
	for latex in [r"0{.}\overline{(0)}", r"0{.}\overline{\hat{(0)}}"] {
		let t = translate(latex, Latex, AsciiMath, &ascii());
		let back = mathbridge::parse(t.text(), AsciiMath, &ascii());
		assert!(back.tree().same_structure(t.parsed().tree()), "{}: {}", t.text(), back.tree());
	}
}

/// Quotation marks in text are the same as those around it, whatever characters they are typed with, and an apostrophe is not one of them.
#[test]
fn quotation_marks_in_print() {
	for (latex, same) in [
		("\"x\"", "“x”"),
		("\\text{``}x\\text{''}", "“x”"),
		("\\text{the “rate” is}", "\\text{the }“\\text{rate}”\\text{ is}"),
		("\\text{the \"rate\" is}", "\\text{the }“\\text{rate}”\\text{ is}"),
		("\\text{the `rate' is}", "\\text{the }‘\\text{rate}’\\text{ is}"),
		("\\text{now--then}", "\\text{now}\\text{–}\\text{then}"),
		("\\text{now---then}", "\\text{now}\\text{—}\\text{then}"),
	] {
		let read = mathbridge::parse(latex, Latex, &ascii());
		let other = mathbridge::parse(same, Latex, &ascii());
		assert!(read.tree().same_structure(other.tree()), "{latex}: {} and {}", read.tree(), other.tree());
		assert!(read.diagnostics.is_empty(), "{latex}: {:?}", read.diagnostics);
	}
	let apostrophe = mathbridge::parse("\\text{it's}", Latex, &ascii());
	assert_eq!(apostrophe.tree().to_string(), "(row (text \"it's\"))");
	// Two hyphens in mathematics are two minus signs.
	assert_eq!(translate("a--b", Latex, Nemeth, &ascii()).text(), "a-\"-b");
}

/// A vertical bar after an opening quotation mark or a dash opens a pair, whether the mark is in text or not.
#[test]
fn bars_beside_quotation_marks_in_print() {
	for (latex, same) in
		[("|\\text{``}|0|\\text{''}|", "|“|0|”|"), ("|0\\text{--}|1||", "\\lvert 0\\text{--}\\lvert 1\\rvert\\rvert")]
	{
		let read = mathbridge::parse(latex, Latex, &ascii());
		let other = mathbridge::parse(same, Latex, &ascii());
		assert!(read.tree().same_structure(other.tree()), "{latex}: {} and {}", read.tree(), other.tree());
	}
}

/// A character that print also uses for something else is reported.
#[test]
fn doubtful_marks_in_print() {
	for latex in ["3–2", "f’", "f\\text{'}"] {
		let t = translate(latex, Latex, Nemeth, &ascii());
		assert!(t.parsed().has(DiagnosticClass::Ambiguous), "{latex}");
	}
	assert!(!mathbridge::parse("‘x’", Latex, &ascii()).has(DiagnosticClass::Ambiguous));
}

/// What the cells of a quotation mark or a dash are when they are not that.
#[test]
fn quotation_marks_and_dashes_in_nemeth() {
	for (braille, tree) in [
		("8", "(row (num \"8\"))"),
		("8.5", "(row (num \"8.5\"))"),
		("(0, 8, 2)", "(row (group \"(\" (row (num \"0\") (op \",\") (num \"8\") (op \",\") (num \"2\")) \")\"))"),
		("x_8", "(row (id \"x\") (op \"?\"))"),
		("x-\"-y", "(row (id \"x\") (op \"−\") (op \"−\") (id \"y\"))"),
	] {
		let read = mathbridge::parse(braille, Nemeth, &ascii());
		assert_eq!(read.tree().to_string(), tree, "{braille}");
		assert!(!read.has(DiagnosticClass::Unsupported), "{braille}");
	}
	// After a quotation as after a letter, the equals sign does not wait for what it is equal to. After a mark of punctuation it is still kappa.
	for (braille, tree) in [
		("8;x_0 .k", "(row (op \"“\") (id \"x\") (op \"”\") (op \"=\"))"),
		("8;x_0 .k ", "(row (op \"“\") (id \"x\") (op \"”\") (op \"=\"))"),
		("8;x_0.k", "(row (op \"“\") (id \"x\") (op \"”\") (id \"κ\"))"),
	] {
		assert_eq!(mathbridge::parse(braille, Nemeth, &ascii()).tree().to_string(), tree, "{braille}");
	}
	// A quotation that has only begun is not a mistake.
	let begun = mathbridge::parse("8", Nemeth, &ascii());
	assert!(begun.has(DiagnosticClass::Ambiguous) && !begun.has(DiagnosticClass::Malformed));
	// Nothing closes it, so it may be something else.
	assert!(mathbridge::parse("8x+3", Nemeth, &ascii()).has(DiagnosticClass::Ambiguous));
	assert!(mathbridge::parse("#5---#3", Nemeth, &ascii()).has(DiagnosticClass::Ambiguous));
	// Four cells stand for something left out (Rule 11.1.2), which is not a dash.
	assert_eq!(translate("x+ ---- .k y", Nemeth, Latex, &ascii()).text(), r"x+\_\_\_=y");
	assert!(mathbridge::parse("x ----- y", Nemeth, &ascii()).has(DiagnosticClass::Unsupported));
}

/// Rule 8.3.2: with no punctuation indicator after a word, whatever comes after the quotation mark.
#[test]
fn quoted_words_in_nemeth() {
	for (latex, braille) in [
		("\\text{the “rate” is}", "the 8rate0 is"),
		("“\\text{rate}”+a", "8rate0+a"),
		("“\\text{rate}”/2", "8rate0_/2"),
		("“\\text{rate},”", "8rate10"),
		("‘\\text{rate}’", ",8rate,0"),
	] {
		let t = translate(latex, Latex, Nemeth, &ascii());
		assert_eq!(t.text(), canonical(braille), "{latex}");
		assert!(t.is_clean(), "{latex}: {:?}", t.diagnostics().collect::<Vec<_>>());
		let read = mathbridge::parse(braille, Nemeth, &ascii());
		assert!(read.tree().same_structure(t.parsed().tree()), "{braille}: {}", read.tree());
	}
}

/// RUEB 7.6.7, 7.6.8, and 7.6.10: where one cell would be a question mark or a word, there are two, or a grade 1 indicator. And RUEB 7.2.4.
#[test]
fn quotation_marks_and_dashes_in_ueb() {
	for (latex, braille) in [
		("1+“x”", "#a\"6^8x^0"),
		("“\\ldots”", "^8444^0"),
		("‘\\ldots’", ";,8444,0"),
		("a\\text{–}b\\text{—}c", ";;a,-b\",-c"),
		("a\\text{—}b", "a,-;b"),
		("«x»", "_8;x_0"),
	] {
		let t = translate(latex, Latex, Ueb, &ascii());
		assert_eq!(t.text(), canonical(braille), "{latex}");
		assert!(t.is_clean(), "{latex}: {:?}", t.diagnostics().collect::<Vec<_>>());
	}
}

/// Whatever character and element print has them in, the shapes and the signs like them are one thing in the tree, and a percent sign follows an operand.
#[test]
fn shapes_in_print() {
	for (mathml, tree) in [
		("<mi>□</mi>", "(row (id \"□\"))"),
		("<mo>◻</mo>", "(row (id \"□\"))"),
		("<mo>◯</mo>", "(row (id \"○\"))"),
		("<mi>◼</mi>", "(row (id \"■\"))"),
		("<mo>∠</mo>", "(row (id \"∠\"))"),
		("<mo>∂</mo>", "(row (id \"∂\"))"),
		("<mn>5</mn><mi>%</mi>", "(row (num \"5\") (op \"%\"))"),
	] {
		let read = mathbridge::parse(mathml, MathMl, &ascii());
		assert_eq!(read.tree().to_string(), tree, "{mathml}");
		assert!(read.diagnostics.is_empty(), "{mathml}: {:?}", read.diagnostics);
	}
	// An inverted triangle is the same braille as del, and is not taken for it.
	assert!(mathbridge::parse("▽", Latex, &ascii()).has(DiagnosticClass::Unsupported));
	assert!(mathbridge::parse("%", Latex, &ascii()).has(DiagnosticClass::Unsupported));
}

/// Rules 17.10 and 24.1.j, where the book has no example.
#[test]
fn shapes_in_nemeth() {
	// What is left of a shape or names nothing has no space after it.
	for (latex, braille) in [
		("(\\square)+1", "($4)+1"),
		("\\square, \\triangle, \\ldots", "$4, $t, '''"),
		("\\square\\ldots", "$4 '''"),
		("\\triangle_1ABC", "$t;1 ,a,b,c"),
		("x^{\\angle A}+1", "x^$[ ,a\"+1"),
		("5.\\nabla u", r#"#5.".$u"#),
	] {
		let t = translate(latex, Latex, Nemeth, &ascii());
		assert_eq!(t.text(), canonical(braille), "{latex}");
		assert!(t.is_clean(), "{latex}: {:?}", t.diagnostics().collect::<Vec<_>>());
		let read = mathbridge::parse(t.text(), Nemeth, &ascii());
		assert!(read.tree().same_structure(t.parsed().tree()), "{braille}: {}", read.tree());
	}
	// Example 17-54 has an inverted triangle here.
	assert!(mathbridge::parse("#2+3 .k .$", Nemeth, &ascii()).has(DiagnosticClass::Ambiguous));
	// No space before the letters that name it.
	assert!(mathbridge::parse("$t,a,b,c", Nemeth, &ascii()).has(DiagnosticClass::Malformed));
	// One that has only begun, and one with more sides than this crate knows.
	assert!(mathbridge::parse("$_", Nemeth, &ascii()).has(DiagnosticClass::Incomplete));
	assert_eq!(mathbridge::parse("$12", Nemeth, &ascii()).tree().to_string(), "(row (unknown nemeth \"$12\"))");
}

/// GTM 14. A shape this crate does not know must not come apart into digits and letters.
#[test]
fn shapes_in_ueb() {
	for (latex, braille) in [
		("\\{\\square,\\blacktriangle,\\blacksquare\\ldots\\}", "_<;$#d:1 _$#c:1 _$#d 444_>"),
		("x^\\square+1", ";;x9$#d:\"6#a"),
		("\\angle A", "_[,a"),
		("\\nabla f", "^df"),
	] {
		let t = translate(latex, Latex, Ueb, &ascii());
		assert_eq!(t.text(), canonical(braille), "{latex}");
		assert!(t.is_clean(), "{latex}: {:?}", t.diagnostics().collect::<Vec<_>>());
	}
	for (braille, class) in [
		(";$#ab", DiagnosticClass::Unsupported),
		(".$#d", DiagnosticClass::Unsupported),
		(";$#", DiagnosticClass::Incomplete),
		("_$", DiagnosticClass::Incomplete),
	] {
		let read = mathbridge::parse(braille, Ueb, &ascii());
		assert!(read.has(class), "{braille}: {:?}", read.diagnostics);
		assert!(!read.tree().to_string().contains("num"), "{braille}: {}", read.tree());
	}
	assert!(mathbridge::parse("$#d", Ueb, &ascii()).has(DiagnosticClass::Malformed));
	// UEB has no diamond.
	let t = translate("2+\\lozenge", Latex, Ueb, &ascii());
	assert!(t.rendered().diagnostics.iter().any(|d| d.class() == DiagnosticClass::Unsupported));
}

/// What the property tests found in the Office Math reader and writer.
#[test]
fn office_math_and_back() {
	for latex in [
		// One mark inside another: each is on an element of its own.
		r"\overline{\overline{x}}",
		r"\overline{\underline{0}}",
		// Two blanks side by side are not one long one, and one after words is not among them.
		r"\_\_\_\,\_\_\_",
		r"\text{ft }\_\_\_",
		// Nor is a dash part of the words around it.
		r"\overline{\text{ft}\text{--}\text{ft}}",
		// Unicode has the caron among the letters.
		r"\underaccent{\check}{0}+z",
	] {
		let first = translate(latex, Latex, Latex, &ascii());
		let there = translate(latex, Latex, Omml, &ascii());
		assert!(there.rendered().diagnostics.is_empty(), "{latex}: {:?}", there.rendered().diagnostics);
		let back = translate(there.text(), Omml, Latex, &ascii());
		assert_eq!(back.text(), first.text(), "{latex} through {}", there.text());
		assert!(back.parsed().tree().same_structure(first.parsed().tree()), "{latex}: {}", back.parsed().tree());
	}
	// A double bar that is not one of a pair looks like the first of one.
	let mut b = TreeBuilder::new();
	let items = vec![b.operator("∫"), b.operator("‖"), b.number("0")];
	let tree = b.row(items);
	let written = render(&tree, Omml, &ascii());
	assert!(written.diagnostics.iter().any(|d| d.class() == DiagnosticClass::Ambiguous), "{}", written.text());
}

/// What fuzzing found: things that were written as something else, with nothing said.
#[test]
fn written_as_something_else() {
	// `<` and the signs that contain it have a dot 5 of their own.
	for (latex, braille) in [
		(r"a\hat{<}b", "a \"\"k<_<] b"),
		(r"a\hat{\le}b", "a \"\"k:<_<] b"),
		(r"a\overset{n}{\subset}b", "a \"_\"k<n] b"),
		// An angle before a factorial sign or a closing bar.
		(r"\angle!", "$[&"),
		(r"|\angle|", "\\$[\\"),
		// The end of a theta is no beginning of a fraction.
		(r"\text{``}\theta\text{''}", "8.?_0"),
	] {
		let t = translate(latex, Latex, Nemeth, &ascii());
		assert_eq!(t.text(), canonical(braille), "{latex}");
		assert!(t.is_clean(), "{latex}: {:?}", t.diagnostics().collect::<Vec<_>>());
		let back = translate(braille, Nemeth, Nemeth, &ascii());
		assert!(back.parsed().tree().same_structure(t.parsed().tree()), "{braille}: {}", back.parsed().tree());
	}
	// Where there is no way to write it, that has to be said.
	for (input, from, to) in [
		// The script would belong to what follows it.
		("t-^x y", AsciiMath, Nemeth),
		// LaTeX makes a quotation mark of this, and has no plain way to write it in text.
		("\"a`b\"", AsciiMath, Latex),
		// A brace that is not one of a pair looks like the first of one.
		("a+\"{\"b", AsciiMath, Latex),
	] {
		let t = translate(input, from, to, &ascii());
		let reported = t
			.rendered()
			.diagnostics
			.iter()
			.any(|d| d.class() == DiagnosticClass::Ambiguous || d.code == DiagnosticCode::ReadOtherwise);
		assert!(reported, "{input} in {to}: {}", t.text());
	}
	// These print the same as what will be read, so there is nothing to say.
	for (latex, braille) in [("{ab}^2", "ab^2"), ("{x+1}^2", "x+1^2"), ("12{3}", "#123"), ("1{2}^2", "#12^2")] {
		let t = translate(latex, Latex, Nemeth, &ascii());
		assert_eq!(t.text(), braille, "{latex}");
		assert!(t.is_clean(), "{latex}: {:?}", t.diagnostics().collect::<Vec<_>>());
	}
	// A quotation mark with a script is still one.
	let t = translate(r"\text{``}^2", Latex, Latex, &ascii());
	assert!(t.parsed().tree().to_string().contains("(op \"“\")"), "{}", t.parsed().tree());
	// Typed or pasted, a prime is a prime.
	let (typed, pasted) = (translate("A'", AsciiMath, Latex, &ascii()), translate("A′", AsciiMath, Latex, &ascii()));
	assert!(typed.parsed().tree().same_structure(pasted.parsed().tree()));
	// Digits that are text in Word are a numeral, as they are in every text.
	let run = "<m:r><m:rPr><m:nor/></m:rPr><m:t>4.5</m:t></m:r>";
	assert_eq!(translate(run, Omml, Latex, &ascii()).parsed().tree().to_string(), "(row (num \"4.5\"))");
}

/// A sign of several characters that Word's runs, or markup that does not belong there, divide.
#[test]
fn a_sign_in_several_runs() {
	for input in [
		"<m:oMath><m:r><m:t>_</m:t></m:r><m:r><m:t>__</m:t></m:r></m:oMath>",
		"<m:oMath><m:r><m:t>_</m:num>__</m:t></m:r></m:oMath>",
		"<m:oMath><m:r><m:t>=</m:t></m:r><m:r><m:t>\u{338}</m:t></m:r></m:oMath>",
	] {
		check_everything(input, Omml, &ascii());
	}
	let t = translate("<m:r><m:t>_</m:t></m:r><m:r><m:t>__</m:t></m:r>", Omml, Latex, &ascii());
	assert_eq!(t.text(), r"\_\_\_");
}

/// `<mprescripts>` is always empty. What is in one that was left open, or that has something in it, is kept, and that is reported.
#[test]
fn something_in_mprescripts() {
	let right = "<math><mmultiscripts><mi>A</mi><mprescripts/><mn>1</mn><mn>2</mn></mmultiscripts></math>";
	let right = translate(right, MathMl, Latex, &ascii());
	for inside in [
		"<mprescripts><mn>1</mn><mn>2</mn>",
		"<mprescripts/2><mn>1</mn><mn>2</mn>",
		"<mprescripts><mn>1</mn><mn>2</mn></mprescripts>",
		"<mprescripts><mn>1</mn></mprescripts><mn>2</mn>",
	] {
		let input = format!("<math><mmultiscripts><mi>A</mi>{inside}</mmultiscripts></math>");
		check_everything(&input, MathMl, &ascii());
		let t = translate(&input, MathMl, Latex, &ascii());
		assert!(t.parsed().tree().same_structure(right.parsed().tree()), "{input}: {}", t.parsed().tree());
		assert!(t.parsed().has(DiagnosticClass::Malformed), "{input}");
	}
	let input = "<math><mmultiscripts><mi>A</mi><mprescripts/2><mn>0</mn>\u{2}\0\0<mn>2</mn></mmultiwcripts>\
		<mmultiscrmpts><mi>C</mi><mprescripts/><none/><mn>56</mn></mmultiscriptsgt/math>";
	check_everything(input, MathMl, &ascii());
}

/// A space before a mark of punctuation in a text does not come back from UEB. Everything else does.
#[test]
fn a_space_before_a_full_stop_in_text() {
	let there = translate("p text(if .)", AsciiMath, Ueb, &ascii());
	let back = translate(there.text(), Ueb, Latex, &ascii());
	assert!(there.parsed().tree().to_string().contains("(text \"if .\")"), "{}", there.parsed().tree());
	assert!(back.parsed().tree().to_string().contains("(text \"if.\")"), "{}", back.parsed().tree());
}

/// A sign of comparison with another sign, a tilde, a dot, or the like directly under or over it is one sign, however print gives it: the character, or the other sign with its marks. Nemeth writes those compounded vertically from the top down (Rule 21.9) and the modified ones as Rule 15 has it (Rule 21.8); UEB has signs for two of them, and writes the others as what they are made of.
#[test]
fn signs_compounded_from_comparison_signs() {
	let signs = [
		("≦", r"\leqq", r"\underset{=}{<}", r#""k.k"#, r#"@<.5"7"#),
		("≧", r"\geqq", r"\underset{=}{>}", ".1.k", r#"@>.5"7"#),
		("≲", r"\lesssim", r"\underset{\sim}{<}", r#""k@:"#, "@<,_:"),
		("≳", r"\gtrsim", r"\underset{\sim}{>}", ".1@:", "@>,_:"),
		("⫅", r"\subseteqq", r"\underset{=}{\subset}", r#"_"k.k"#, r#"^<.5"7"#),
		("⫆", r"\supseteqq", r"\underset{=}{\supset}", "_.1.k", r#"^>.5"7"#),
		("≐", r"\doteq", r"\dot{=}", r#"".k<*]"#, r#""7^4"#),
		("≑", r"\doteqdot", r"\underset{.}{\dot{=}}", r#"".k%*<*]"#, r#"."7"#),
		("≗", r"\circeq", r"\mathring{=}", r#"".k<.*]"#, r#""7.9"0"#),
		("≜", r"\triangleq", r"\overset{\triangle}{=}", r#"".k<$t]"#, r#""7.9$#c"#),
		("≟", r"\overset{?}{=}", r"\stackrel{?}{=}", r#"".k<_8]"#, r#""7.9<8>"#),
		("≅", r"\cong", r"\overset{\sim}{=}", "@:.k", r#""_9"#),
		("≤", r"\le", r"\underline{<}", r#""k:"#, "_@<"),
	];
	for (sign, latex, marked, nemeth, ueb) in signs {
		let one = translate(&format!("x{sign}y"), Notation::UnicodeMath, Latex, &ascii());
		assert_eq!(one.text(), format!("x{latex}{}y", if latex.ends_with('}') { "" } else { " " }), "{sign}");
		for (notation, braille) in [(Nemeth, nemeth), (Ueb, ueb)] {
			for input in [latex, marked] {
				let t = translate(&format!("x{input} y"), Latex, notation, &ascii());
				assert!(t.parsed().tree().same_structure(one.parsed().tree()), "{input}: {}", t.parsed().tree());
				assert!(t.text().contains(&canonical(braille)), "{input} in {notation:?}: {}", t.text());
				let back = translate(t.text(), notation, Latex, &ascii());
				assert!(
					back.parsed().tree().same_structure(one.parsed().tree()),
					"{}: {}",
					t.text(),
					back.parsed().tree()
				);
				assert!(back.parsed().diagnostics.is_empty(), "{}: {:?}", t.text(), back.parsed().diagnostics);
			}
		}
		for notation in [MathMl, Omml, AsciiMath, Notation::UnicodeMath] {
			let there = translate(&format!("x{marked} y"), Latex, notation, &ascii());
			let back = translate(there.text(), notation, Latex, &ascii());
			assert!(
				back.parsed().tree().same_structure(one.parsed().tree()),
				"{}: {}",
				there.text(),
				back.parsed().tree()
			);
		}
	}
	// A marked sign that is no one sign is left as it is.
	let t = translate(r"x\overline{=}y", Latex, Latex, &ascii());
	assert_eq!(t.text(), r"x\overline{=}y");
}

/// Arrows put together from the components of Nemeth Rule 22 and GTM 13, negated arrows and `∄` (Nemeth Rule 21.1; GTM 3), and circles with a letter or a numeral in them (Nemeth Rule 17.6.1; GTM 14.3.1). Each is written as given and read back as the same sign.
#[test]
fn arrows_negations_and_circled_letters() {
	let signs = [
		(r"x\rightharpoonup y", "x $33@o y", ";;;x \\@ro y;'"),
		(r"x\rightharpoondown y", "x $33,o y", ";;;x \\,ro y;'"),
		(r"x\leftharpoonup y", "x $@[33 y", ";;;x \\@r[ y;'"),
		(r"x\leftharpoondown y", "x $,[33 y", ";;;x \\,r[ y;'"),
		(r"x\leftrightharpoons y", "x $@[33$33,o y", ";;;x \\@r[]\\,ro y;'"),
		(r"x\leftrightarrows y", "x $[33$33o y", ";;;x \\[]\\o y;'"),
		(r"x\rightrightarrows y", "x $33o$33o y", ";;;x \\o]\\o y;'"),
		(r"x\leftleftarrows y", "x $[33$[33 y", ";;;x \\[]\\[ y;'"),
		(r"x\mapsfrom y", "x $[33\\ y", ";;;x \\\\r[ y;'"),
		(r"x\nrightarrow y", "x /$o y", ";;;x \\o@: y;'"),
		(r"x\nleftarrow y", "x /$[33 y", ";;;x \\[@: y;'"),
		(r"x\nleftrightarrow y", "x /$[33o y", ";;;x \\wro@: y;'"),
		(r"x\nRightarrow y", "x /$77o y", ";;;x \\77o@: y;'"),
		(r"x\nLeftarrow y", "x /$[77 y", ";;;x \\77[@: y;'"),
		(r"x\nLeftrightarrow y", "x /$[77o y", ";;;x \\w77ro@: y;'"),
		(r"\nexists x", "/@=x", "^5@:x"),
		("Ⓐ+Ⓑ=Ⓒ", "$c_$,a]+$c_$,b] .k $c_$,c]", ";;$=[,a:\"6$=[,b \"7 ;$=[,c"),
		("ⓐ", "$c_$a]", ";$=[a"),
		("①+⑩", "$c_$#1]+$c_$#10]", ";;$=[#a:\"6$=[#aj"),
	];
	for (latex, nemeth, ueb) in signs {
		let print = translate(latex, Latex, Latex, &ascii());
		for (notation, braille) in [(Nemeth, nemeth), (Ueb, ueb)] {
			let t = translate(latex, Latex, notation, &ascii());
			assert_eq!(t.text(), canonical(braille), "{latex} in {notation:?}");
			assert!(t.rendered().diagnostics.is_empty(), "{latex}: {:?}", t.rendered().diagnostics);
			let back = translate(t.text(), notation, Latex, &ascii());
			assert!(
				back.parsed().tree().same_structure(print.parsed().tree()),
				"{}: {}",
				t.text(),
				back.parsed().tree()
			);
			assert!(back.parsed().diagnostics.is_empty(), "{}: {:?}", t.text(), back.parsed().diagnostics);
		}
	}
	// `\not` before an arrow or `∃` makes the negated sign, and Nemeth reads the negated arrow with its uncontracted form too.
	assert_eq!(translate(r"x\not\to y", Latex, Latex, &ascii()).text(), r"x\nrightarrow y");
	assert_eq!(translate(r"\not\exists x", Latex, Latex, &ascii()).text(), r"\nexists x");
	assert_eq!(translate("x /$33o y", Nemeth, Latex, &ascii()).text(), r"x\nrightarrow y");
}

/// What converters such as the one that made the OpenStax books' MathML put in their tokens is read for what it is: signs and punctuation in numbers and names, numbers and signs in the wrong element, and elements that only lay out or space what is in them.
#[test]
fn mathml_as_converters_write_it() {
	let cases = [
		("<mn>−2</mn>", "-2"),
		("<mn>&#8722;15</mn>", "-15"),
		("<mn>–2</mn>", "-2"),
		("<mn>±1</mn>", r"\pm1"),
		("<mn>$</mn><mn>1,947</mn>", r"\$1{,}947"),
		("<mi>x</mi><mo>,</mo><mn>2,</mn>", "x,2,"),
		("<mi>P.</mi>", "P."),
		("<mn>4:</mn>", "4:"),
		("<mn>1.15%</mn>", r"1.15\%"),
		("<mn>45°</mn>", r"45^\circ"),
		("<mn>45</mn><mo>º</mo>", r"45^\circ"),
		("<mn>45º</mn>", r"45^\circ"),
		("<mi>cos</mi><mo>(</mo><mn>90°</mn><mo>)</mo>", r"\cos(90^\circ)"),
		("<mi>cos</mi><mo>(</mo><mn>90</mn><mo>°</mo><mo>)</mo>", r"\cos(90^\circ)"),
		("<mn>3.</mn><mo>+</mo><mn>4</mn>", "3.+4"),
		("<mn>π</mn>", r"\pi"),
		("<mo>0</mo><mo>,</mo><mi>b</mi>", "0,b"),
		("<mtext>2</mtext>", "2"),
		("<mtext>Δ</mtext><mi>x</mi>", r"\Delta x"),
		("<mi>y</mi><mi>−</mi><mn>1</mn>", "y-1"),
		("<mi>−∞</mi>", r"-\infty"),
		("<mn>.</mn>", "."),
		("<mi>x</mi><mspace width=\"0.5em\"/><mi>y</mi>", "xy"),
		("<mstyle displaystyle=\"true\"><mfrac><mn>1</mn><mn>2</mn></mfrac></mstyle>", r"\frac12"),
		("<mpadded width=\"1em\"><mi>x</mi></mpadded>", "x"),
		("<mi>x</mi><mphantom><mn>0</mn></mphantom>", "x"),
		("<semantics><mi>x</mi><annotation encoding=\"application/x-tex\">x</annotation></semantics>", "x"),
		("<mi>y</mi><mo>′</mo><mo>=</mo><mi>y</mi>", "y'=y"),
		("<msup><mi>f</mi><mo>″</mo></msup><mo>(</mo><mi>x</mi><mo>)</mo>", "f''(x)"),
		("<mi>f</mi><mo>″</mo><mo>(</mo><mi>x</mi><mo>)</mo>", "f''(x)"),
		("<msub><mi>y</mi><mi>p</mi></msub><mo>′</mo>", "y_p'"),
		("<mtext>sin</mtext><mi>x</mi>", r"\sin x"),
		("<mtext> ln </mtext><mi>x</mi>", r"\ln x"),
		("<msup><mtext>ln</mtext><mn>2</mn></msup><mi>x</mi>", r"\ln^2x"),
		("<mn>5</mn><mtext>min</mtext>", r"5\text{min}"),
		("<mn>2</mn><mtext>sec</mtext><mi>x</mi>", r"2\sec x"),
		("<mn>2</mn><msup><mtext>sin</mtext><mn>2</mn></msup><mi>x</mi>", r"2\sin^2x"),
		("<mtext mathvariant=\"normal\">sec</mtext>", r"\text{sec}"),
		(
			"<mstyle mathvariant=\"bold\"><mtext>F</mtext></mstyle><mo>=</mo><mn>2</mn><mstyle mathvariant=\"bold\"><mtext>i</mtext></mstyle>",
			r"\mathbf{F}=2\mathbf{i}",
		),
		("<mstyle mathvariant=\"bold\"><mi>sin</mi><mn>2</mn></mstyle>", r"\sin2"),
		("<mi>x</mi><mo>∈</mo><mo>ℝ</mo>", r"x\in\mathbb{R}"),
		("<mi>x</mi><mo>\u{200B}</mo><mo>+</mo><mi>y</mi>", "x+y"),
	];
	for (mathml, latex) in cases {
		let mathml = format!("<math>{mathml}</math>");
		check_everything(&mathml, MathMl, &Options::default());
		let read = mathbridge::parse(&mathml, MathMl, &Options::default());
		let expected = mathbridge::parse(latex, Latex, &Options::default());
		assert!(read.tree().same_structure(expected.tree()), "{mathml}: {} against {}", read.tree(), expected.tree());
		let notes: Vec<_> = read.diagnostics.iter().map(|d| d.code).collect();
		let expected_notes: Vec<_> = expected.diagnostics.iter().map(|d| d.code).collect();
		assert_eq!(notes, expected_notes, "{mathml}: {:?}", read.diagnostics);
	}

	// A point at the end of a number that ends the expression is the full stop of a sentence, as it is in UEB and UnicodeMath, and says so.
	let read = mathbridge::parse("<math><mi>x</mi><mo>=</mo><mn>3.</mn></math>", MathMl, &Options::default());
	let expected = mathbridge::parse("x=3{.}", Latex, &Options::default());
	assert!(read.tree().same_structure(expected.tree()), "{}", read.tree());
	assert_eq!(codes_of(&read.diagnostics), [DiagnosticCode::AmbiguousSymbol]);
	assert!(read.diagnostics[0].alternatives.iter().any(|a| a.contains("decimal point")));
}

/// UnicodeMath reads a comma or a full stop after a script, with a letter or a digit after it, as part of the script (`a_i,j`), so one that is not is written with a space before it.
#[test]
fn a_comma_after_a_script_in_unicodemath() {
	for latex in ["I_x,I_y", r"y=\sin x^2,x=0", r"a_1,a_2,\ldots,a_n", "x^2.y"] {
		let print = translate(latex, Latex, Latex, &Options::default());
		let t = translate(latex, Latex, Notation::UnicodeMath, &Options::default());
		assert!(t.rendered().diagnostics.is_empty(), "{latex}: {:?}", t.rendered().diagnostics);
		let back = mathbridge::parse(t.text(), Notation::UnicodeMath, &Options::default());
		assert!(back.tree().same_structure(print.parsed().tree()), "{latex} as {}: {}", t.text(), back.tree());
	}
	assert_eq!(translate("I_x,I_y", Latex, Notation::UnicodeMath, &Options::default()).text(), "I_x ,I_y");
}

/// Angle brackets, as for a vector or an inner product: Nemeth Rule 19 and Example 19-11, and GTM 5, where they are the signs of less-than and greater-than, which spaces tell apart.
#[test]
fn angle_brackets() {
	let latex = r"v=\langle 3,-1,2\rangle";
	let written = [
		(Nemeth, canonical("v .k ..(3, -1, 2..)")),
		(Ueb, canonical(";v \"7 @<#c1 \"-#a1 #b@>")),
		(Latex, r"v=\langle3,-1,2\rangle".to_string()),
		(MathMl, "<math><mi>v</mi><mo>=</mo><mrow><mo>⟨</mo><mn>3</mn><mo>,</mo><mo>−</mo><mn>1</mn><mo>,</mo><mn>2</mn><mo>⟩</mo></mrow></math>".to_string()),
		(AsciiMath, "v=(:3,-1,2:)".to_string()),
		(Notation::UnicodeMath, "v=⟨3,-1,2⟩".to_string()),
	];
	let print = translate(latex, Latex, Latex, &ascii());
	for (notation, text) in written {
		let t = translate(latex, Latex, notation, &ascii());
		assert_eq!(t.text(), text, "{notation:?}");
		assert!(t.rendered().diagnostics.is_empty(), "{notation:?}: {:?}", t.rendered().diagnostics);
		let back = translate(&text, notation, Latex, &ascii());
		assert!(back.parsed().tree().same_structure(print.parsed().tree()), "{text}: {}", back.parsed().tree());
		assert!(back.parsed().diagnostics.is_empty(), "{text}: {:?}", back.parsed().diagnostics);
	}
	check_everything(latex, Latex, &Options::default());
	// The other spellings, and the angle brackets that converters write.
	for (text, notation) in [
		(r"\left\langle a,b\right\rangle", Latex),
		("<<a,b>>", AsciiMath),
		("langle a,b rangle", AsciiMath),
		("<math><mo>〈</mo><mi>a</mi><mo>,</mo><mi>b</mi><mo>〉</mo></math>", MathMl),
		("<math><mo>\u{3008}</mo><mi>a</mi><mo>,</mo><mi>b</mi><mo>\u{3009}</mo></math>", MathMl),
	] {
		assert_eq!(translate(text, notation, Latex, &ascii()).text(), r"\langle a,b\rangle", "{text}");
	}
	// RUEB 2.6.2 and 2.6.3 do not list angle brackets, so a letter next to one does not stand alone, and needs no grade 1 indicator.
	assert_eq!(translate(r"\langle a,b\rangle", Latex, Ueb, &ascii()).text(), canonical("@<a1 b@>"));
	// In UEB the same signs are less-than and greater-than, which have spaces around them, and inside a script, where they do not, they close no bracket that is not open.
	for (latex, ueb) in [
		(r"\langle a,b\rangle<3", "@<a1 b@> @< #c"),
		("a<b>c", "a @< ;b @> ;c"),
		(r"x^{a<b},\langle a\rangle", ";;x9<a@<b>1 @<a@>"),
		(r"\langle\langle u\rangle,v\rangle", "@<@<u@>1 v@>"),
	] {
		let t = translate(latex, Latex, Ueb, &ascii());
		assert_eq!(t.text(), canonical(ueb), "{latex}");
		let back = translate(t.text(), Ueb, Latex, &ascii());
		assert!(
			back.parsed().tree().same_structure(translate(latex, Latex, Latex, &ascii()).parsed().tree()),
			"{latex}: {}",
			back.parsed().tree()
		);
	}
	// Longer signs that begin with the same cells, and signs with a mark under them, are not brackets: the property tests found these.
	for latex in [
		r"x^{a<b\ngtr c}",
		r"0_{0\nless 0}\gg 0",
		r"x_{\sqrt{0\leqq 0}>0}",
		r"x_{a\lesssim b>c}",
		r"\langle a\ngtr b\rangle",
	] {
		let t = translate(latex, Latex, Ueb, &ascii());
		assert!(t.rendered().diagnostics.is_empty(), "{latex}: {:?}", t.rendered().diagnostics);
		let back = translate(t.text(), Ueb, Latex, &ascii());
		let print = translate(latex, Latex, Latex, &ascii());
		assert!(back.parsed().tree().same_structure(print.parsed().tree()), "{latex}: {}", back.parsed().tree());
	}
}

/// A combining mark too deep to put over what is before it, when that is several items, left them in a row of their own that nothing kept. The property tests found it, on macOS, with a depth limit of 2.
#[test]
fn a_mark_too_deep_keeps_what_is_before_it() {
	let mut options = Options::default();
	options.limits.max_depth = 2;
	for input in ["α┴(()├| °({)\u{302}┤|", "┴(()├ °(x)\u{302}"] {
		check_everything(input, Notation::UnicodeMath, &options);
	}
}

/// Braille that will be read as something other than what was meant says what it will be read as, where both can be named. It said only "something else", which is no help to a transcriber.
#[test]
fn what_will_be_read_otherwise_is_named() {
	let options = Options::default();
	for (latex, expected) in [
		(r"\sum a_n", "will be read as the capital letter sigma \"Σ\", where a summation sign \"∑\" was meant"),
		(r"3\colon30", "will be read as a ratio sign \"∶\", where a colon \":\" was meant"),
	] {
		let t = translate(latex, Latex, Ueb, &options);
		assert!(
			t.rendered().diagnostics.iter().any(|d| d.message.ends_with(expected)),
			"{latex}: {:?}",
			t.rendered().diagnostics
		);
	}
}

/// What will be read otherwise is reported with a code of its own, and is still found where something else in the expression was reported already: one report does not stand for the rest of it.
#[test]
fn what_will_be_read_otherwise_is_found_beside_other_reports() {
	let options = Options::default();
	let sigma = "will be read as the capital letter sigma";
	for (latex, other) in [
		(r"\sum a_n", None),
		(r"\sum a_n+\int\int x", Some("integral signs side by side")),
		(r"\sum a_n+\text{rate}=5", Some("read as a word or an abbreviation")),
	] {
		let t = translate(latex, Latex, Ueb, &options);
		let found = |text: &str| t.rendered().diagnostics.iter().find(|d| d.message.contains(text));
		let read_otherwise = found(sigma).unwrap_or_else(|| panic!("{latex}: {:?}", t.rendered().diagnostics));
		assert_eq!(read_otherwise.code, DiagnosticCode::ReadOtherwise);
		assert_eq!(read_otherwise.class(), mathbridge::DiagnosticClass::Unsupported);
		if let Some(other) = other {
			assert!(found(other).is_some(), "{latex}: {:?}", t.rendered().diagnostics);
		}
	}
}

/// UnicodeMath that was written so that it read back as something else, with nothing said: a backslash in a text, which then escaped its closing quotation mark, and a fraction with a factorial after it, which went on the denominator. And what was said but could be written right: scripts on a sign in a fraction, and a degree on a sign.
#[test]
fn unicodemath_is_read_back_as_it_was_written() {
	let options = Options::default();
	let unicodemath = Notation::UnicodeMath;
	for (latex, from, expected) in [
		(r"text(a\)+x", AsciiMath, r#""a\\"+x"#),
		(r#""b\\c\\""#, Notation::UnicodeMath, r#""b\\c\\""#),
		(r"\frac{1}{2}!", Latex, "〖1/2〗!"),
		(r"\frac{1}{2}!!", Latex, "〖1/2〗!!"),
		(r"\frac{\ldots^0}{0}", Latex, "(…^0)/0"),
		(r"\frac{+^2}{0}", Latex, "(+^2)/0"),
		(r"\ldots^\circ", Latex, "…^(∘)"),
		(r"x^\circ", Latex, "x°"),
	] {
		let parsed = parse(latex, from, &options);
		let t = parsed.render(unicodemath, &options);
		assert_eq!(t.text(), expected, "{latex}");
		assert!(t.diagnostics.is_empty(), "{latex}: {:?}", t.diagnostics);
		let back = parse(t.text(), unicodemath, &options);
		assert!(back.tree().same_structure(parsed.tree()), "{latex}: {} and {}", back.tree(), parsed.tree());
	}
	// A backslash before anything else is itself.
	let back = parse(r#""a\b""#, unicodemath, &options);
	assert!(matches!(&back.tree().row_items().unwrap()[0].kind, NodeKind::Text(t) if t == r"a\b"), "{}", back.tree());
	// A digit in a face is one character, though four bytes.
	let t = translate(r"\mathbf{12}", Latex, unicodemath, &options);
	assert_eq!(t.text(), "𝟏𝟐");
	for (source, target) in t.map().source_segments() {
		assert!(
			target.is_some()
				|| source.part == mathbridge::map::Part::Open
				|| source.part == mathbridge::map::Part::Close
				|| source.part == mathbridge::map::Part::Extra,
			"{source:?} has no counterpart"
		);
	}
	assert!(
		t.map().target_segments().all(|(_, source)| source.is_some()),
		"{:?}",
		t.map().target_segments().collect::<Vec<_>>()
	);
	// A fraction with no denominator yet is closed with an empty one, if closing is asked for.
	let mut close = ascii();
	close.unicodemath.unclosed = Unclosed::Close;
	assert_eq!(translate("?1", Nemeth, unicodemath, &close).text(), "1/()");
	close.unicodemath.unclosed = Unclosed::AsTyped;
	assert_eq!(translate("?1", Nemeth, unicodemath, &close).text(), "1/");
}

/// What MathML and Office Math write is well formed, even where they write again what they did not read: a prefix that nothing declares is left off, values go in quotation marks, and text is escaped. A character XML does not allow is not written, or read from a reference.
#[test]
fn xml_is_written_well_formed() {
	let options = Options::default();
	let mathml = |input: &str| translate(input, MathMl, MathMl, &options);
	let math = r#"<math xmlns="http://www.w3.org/1998/Math/MathML">"#;
	for (input, expected) in [
		(
			r#"<mml:math xmlns:mml="http://www.w3.org/1998/Math/MathML"><mml:mtable><mml:mtr/></mml:mtable></mml:math>"#,
			format!("{math}<mtable><mtr/></mtable></math>"),
		),
		(
			"<math><mtable columnalign=left><mtr><mtd><mtext>a &amp; b</mtext></mtd></mtr></mtable></math>",
			format!(
				r#"{math}<mtable columnalign="left"><mtr><mtd><mtext>a &amp; b</mtext></mtd></mtr></mtable></math>"#
			),
		),
		(
			"<math><mtable><mtr><mtd><mi>&infin;</mi></mtd></mtr></mtable></math>",
			format!("{math}<mtable><mtr><mtd><mi>∞</mi></mtd></mtr></mtable></math>"),
		),
	] {
		assert_eq!(mathml(input).text(), expected, "{input}");
	}
	// What cannot be written again well formed is shown as an error.
	let t = mathml("<math><mtable><mtr><mtd><mi>&unknownname;</mi></mtd></mtr></mtable></math>");
	assert!(t.text().contains("<merror>"), "{}", t.text());
	// A control character is not written, and is reported.
	let t = translate("x\u{1}y", Latex, MathMl, &options);
	assert!(!t.text().contains('\u{1}'), "{}", t.text());
	assert!(t.rendered().diagnostics.iter().any(|d| d.message.contains("control character")));
	assert!(!mathml("<math><mi>&#x1;</mi></math>").text().contains('\u{1}'));
}

/// What a MathML or Office Math reader does not support is passed over up to its own end tag, and no further, though something in it is left open. A value need not be in quotation marks, as HTML allows. The names of more characters are known. And a left delimiter that is an argument alone begins a group, as it does in a row.
#[test]
fn mathml_is_read_past_what_is_not_supported() {
	let options = Options::default();
	let tree = |input: &str, notation| parse(input, notation, &options).tree().to_string();
	assert_eq!(
		tree("<math><mtable><mtr><mtd><mi>x</mi></mtd></mtable><mi>y</mi></math>", MathMl),
		r#"(row (unknown mathml "<mtable><mtr><mtd><mi>x</mi></mtd></mtable>") (id "y"))"#
	);
	let word = r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:eqArr><m:e><m:r><m:t>x</m:t></m:r></m:eqArr><m:r><m:t>y</m:t></m:r></m:oMath>"#;
	assert!(tree(word, Omml).ends_with(r#"(id "y"))"#), "{}", tree(word, Omml));
	assert_eq!(translate("<math><mi mathvariant=bold>x</mi></math>", MathMl, Latex, &options).text(), r"\mathbf{x}");
	let t = translate("<math><mfrac linethickness=0><mn>1</mn><mn>2</mn></mfrac></math>", MathMl, Latex, &options);
	assert_eq!(t.text(), r"\genfrac{}{}{0pt}{}{1}{2}", "a fraction with no line was read as one with a line");
	let t = translate("<math><mfrac bevelled=true><mn>1</mn><mn>2</mn></mfrac></math>", MathMl, Latex, &options);
	assert!(t.parsed().has(DiagnosticClass::Unsupported), "a fraction with a slanted line was read as an ordinary one");
	let t = translate(
		"<math><mi>&infin;</mi><mo>&sum;</mo><mi>x</mi><mo>&int;</mo><mo>&part;</mo><mo>&nabla;</mo></math>",
		MathMl,
		Latex,
		&options,
	);
	assert_eq!(t.text(), r"\infty\sum x\int\partial\nabla");
	assert!(t.is_clean(), "{:?}", codes(&t));
	for (mathml, latex) in
		[("<mfrac><mo>(</mo><mn>2</mn></mfrac>", r"\frac{(}{2}"), ("<msup><mi>x</mi><mo>(</mo></msup>", "x^{(}")]
	{
		let input = format!("<math>{mathml}</math>");
		assert!(
			parse(&input, MathMl, &options).tree().same_structure(parse(latex, Latex, &options).tree()),
			"{mathml}"
		);
		assert!(
			!codes(&translate(&input, MathMl, Latex, &options)).contains(&DiagnosticCode::NestingTooDeep),
			"{mathml}"
		);
	}
}

/// A prime after something in a group that is already as deep as the limit allows stays a sign, and does not make the tree too tall.
#[test]
fn a_prime_keeps_to_the_depth_limit() {
	let mut options = Options::default();
	options.limits.max_depth = 1;
	let parsed = parse("<math><mo>(</mo><merror><mtext>^</mtext></merror><mo>′</mo></math>", MathMl, &options);
	assert!(parsed.tree().depth() <= options.limits.max_tree_height(), "{}", parsed.tree());
}

/// A script on a script in UnicodeMath, `W′_m` as a subscript, keeps to the depth limit, and the root stays a row.
#[test]
fn a_script_on_a_script_keeps_to_the_depth_limit() {
	for max_depth in 1..6 {
		let mut options = Options::default();
		options.limits.max_depth = max_depth;
		for input in ["√()_W′_m)", "a_b_c_d_e_f", "x^y^z^w"] {
			let parsed = parse(input, Notation::UnicodeMath, &options);
			assert!(parsed.tree().row_items().is_some(), "{input} at depth {max_depth}: {}", parsed.tree());
			assert!(
				parsed.tree().depth() <= options.limits.max_tree_height(),
				"{input} at depth {max_depth}: {}",
				parsed.tree()
			);
		}
	}
}

/// A space before a degree sign in AsciiMath belongs to the row, as one before a prime does, and is not left out of the segments.
#[test]
fn a_space_before_a_degree_sign_is_kept() {
	for input in ["a °", "\u{1c3b} °", "°C", "1+ °C", "x' °"] {
		check_everything(input, AsciiMath, &Options::default());
	}
}

/// Quotation marks and dashes among words in UEB are read as the tree they stand for, without a report of anything missing: around a word with letters after it (RUEB 7.6.1), single ones (7.6.2), around a letter inside a word (7.6.7), around a word spelled out (7.6.9), opening before an ellipsis (7.6.8, 7.6.10, and 7.6.11), and a dash after a letter (7.2.4). The examples are this project's own, not the book's.
#[test]
fn quotation_marks_and_dashes_among_words_in_ueb() {
	for (braille, tree) in [
		("8bag0s", r#"(row (op "“") (text "bag") (op "”") (id "s"))"#),
		("8base0es", r#"(row (op "“") (text "base") (op "”") (id "e") (id "s"))"#),
		(",8,paris,0", r#"(row (op "‘") (text "Paris") (op "’"))"#),
		(",london^8o^0s", r#"(row (text "London") (op "“") (id "o") (op "”") (id "s"))"#),
		("8;;,f-r-e-d0", r#"(row (op "“") (id "F") (op "−") (id "r") (op "−") (id "e") (op "−") (id "d") (op "”"))"#),
		(".<^8 444", r#"(row (group "[" (row (op "“") (op "…")) unclosed))"#),
		(".<;,8 444", r#"(row (group "[" (row (op "‘") (op "…")) unclosed))"#),
		("a_8444", r#"(row (id "a") (op "«") (op "…"))"#),
		(";,p\",-", r#"(row (id "P") (op "—"))"#),
	] {
		let read = parse(braille, Ueb, &Options::default());
		assert_eq!(read.tree().to_string(), tree, "{braille}");
		let missing =
			|d: &mathbridge::Diagnostic| matches!(d.class(), DiagnosticClass::Malformed | DiagnosticClass::Unsupported);
		assert!(!read.diagnostics.iter().any(missing), "{braille}: {:?}", read.diagnostics);
	}
}

/// A slash in a text of several words is prose, and stays in the text: only a unit, one word, is split at its slash.
#[test]
fn a_slash_in_prose_stays_in_the_text() {
	let options = Options::default();
	for (input, notation) in [
		(r"\text{if a/b then}", Latex),
		("<math><mtext>either/or, as you like</mtext></math>", MathMl),
		(r#""if a/b then""#, AsciiMath),
	] {
		let parsed = parse(input, notation, &options);
		let items = parsed.tree().row_items().unwrap();
		assert!(
			matches!(items, [mathbridge::Node { kind: NodeKind::Text(text), .. }] if text.contains('/')),
			"{input}: {}",
			parsed.tree()
		);
	}
	assert_eq!(translate(r"\text{if a/b then}", Latex, Latex, &options).text(), r"\text{if a/b then}");
}

/// `\left` and `\right` pair with each other, and with nothing else: a bracket inside them pairs with another or with none, and `.` is a delimiter that prints nothing, which the tree keeps as `""`. They were paired as plain brackets, so `\right.` was dropped and the group took in what came after it.
#[test]
fn left_and_right_pair_with_each_other() {
	let options = Options::default();
	for (latex, tree, written) in [
		(r"\left( x \right. + 1", r#"(row (group "(" (row (id "x")) "") (op "+") (num "1"))"#, r"\left(x\right.+1"),
		(r"\left.x\right)", r#"(row (group "" (row (id "x")) ")"))"#, r"\left.x\right)"),
		(r"\left\{ x \right.=y", r#"(row (group "{" (row (id "x")) "") (op "=") (id "y"))"#, r"\left\{x\right.=y"),
		(
			r"\left( (a \right) + b",
			r#"(row (group "(" (row (group "(" (row (id "a")) unclosed)) ")") (op "+") (id "b"))"#,
			r"\left((a\right)+b",
		),
		(r"\left[ 0, 1 \right)", r#"(row (group "[" (row (num "0") (op ",") (num "1")) ")"))"#, "[0,1)"),
		(r"\left| x \right|", r#"(row (group "|" (row (id "x")) "|"))"#, "|x|"),
		(r"\left. x \right.", r#"(row (id "x"))"#, "x"),
		// Evaluated at: the bar carries the scripts, as without `\left.`.
		(
			r"\left. x^2 \right|_0^1",
			r#"(row (scripts (id "x") (sup (row (num "2")))) (scripts (op "|") (sub (row (num "0"))) (sup (row (num "1")))))"#,
			"x^2|_0^1",
		),
		// With no delimiter after it, `\left` is passed over, as it was.
		(r"\left x", "(row (id \"x\"))", "x"),
	] {
		let parsed = parse(latex, Latex, &options);
		assert_eq!(parsed.tree().to_string(), tree, "{latex}");
		mathbridge::map::check_coverage(parsed.segments(), latex.len()).unwrap();
		let t = translate(latex, Latex, Latex, &options);
		assert_eq!(t.text(), written, "{latex}");
		assert!(parse(written, Latex, &options).tree().same_structure(parsed.tree()), "{written}");
	}
	assert!(translate(r"\left\{ x \right.=y", Latex, Latex, &options).is_clean());
	// Word writes a brace on the left of cases with an empty `endChr`, which is closed all the same.
	let word = r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:d><m:dPr><m:begChr m:val="{"/><m:endChr m:val=""/></m:dPr><m:e><m:r><m:t>x</m:t></m:r></m:e></m:d><m:r><m:t>=y</m:t></m:r></m:oMath>"#;
	let t = translate(word, Omml, Latex, &options);
	assert_eq!(t.text(), r"\left\{x\right.=y");
	assert!(t.is_clean(), "{:?}", codes(&t));
	assert_eq!(translate(t.text(), Latex, Omml, &options).text(), word);
}

/// A slash between letters in a text is a unit over a unit, as `\text{ mi}/\text{h}` is (Nemeth Examples 4-15 and 20-48, GTM 2.10), whichever notation the text is in. Braille writes no slash inside a word, so the text was left out.
#[test]
fn a_slash_in_a_text_is_a_unit_over_a_unit() {
	let options = ascii();
	for (latex, split, nemeth, ueb) in [
		(r"15\text{ mi/h}", r"15\text{ mi}/\text{h}", "#15 mi_/;h", "#ae mi_/h"),
		(r"60\text{ mi/hr}", r"60\text{ mi}/\text{hr}", "#60 mi_/hr", "#fj mi_/hr"),
		(r"50\text{ km/h}", r"50\text{ km}/\text{h}", "#50 km_/;h", "#ej km_/h"),
		// The square is on the seconds.
		(r"9.8\text{ m/s}^2", r"9.8\text{ m}/\text{s}^2", "#9.8 ;m_/;s^2", "#i4h m_/s;9#b"),
	] {
		check_everything(latex, Latex, &options);
		let parsed = parse(latex, Latex, &options);
		assert!(parsed.tree().same_structure(parse(split, Latex, &options).tree()), "{latex}: {}", parsed.tree());
		assert_eq!(translate(latex, Latex, Nemeth, &options).text(), nemeth, "{latex}");
		assert_eq!(translate(latex, Latex, Ueb, &options).text(), ueb, "{latex}");
		assert!(translate(latex, Latex, Ueb, &options).is_clean(), "{latex}");
	}
	// The same text in the other notations reads the same.
	let split = parse(r"\text{km}/\text{h}", Latex, &options).tree().clone();
	for (text, notation) in [
		("<math><mtext>km/h</mtext></math>", MathMl),
		("\"km/h\"", AsciiMath),
		("\"km/h\"", Notation::UnicodeMath),
		("<m:oMath><m:r><m:rPr><m:nor/></m:rPr><m:t>km/h</m:t></m:r></m:oMath>", Omml),
	] {
		check_everything(text, notation, &options);
		let read = parse(text, notation, &options);
		assert!(read.tree().same_structure(&split), "{notation}: {text} gave {}", read.tree());
	}
}

/// Numerals in a typeface, such as a bold zero vector. Nemeth Rule 7.2 puts the typeform indicator and the numeric indicator before one (Examples 7-7, 7-9, and 7-12), and Rule 3.5.3 keeps them in an enclosed list (Example 3-71). In UEB a symbol indicator covers one digit (RUEB 9.2.1), and a word indicator more, with a terminator if something follows (GTM 2.7). Each comes back the same from every notation.
#[test]
fn numerals_in_a_typeface() {
	let options = ascii();
	for (latex, nemeth, ueb) in [
		(r"\mathbf{0}", "_#0", "^2#j"),
		(r"\mathbf{345}", "_#345", "^1#cde"),
		(r"\mathbf{4}35", "_#4#35", "^2#d#ce"),
		(r"(x,7,\mathbf{8},y)", "(x, 7, _#8, y)", "\"<;x1 #g1 ^2#h1 ;y\">"),
		(r"\mathbf{12}+x", "_#12+x", "^1#ab^'\"6x"),
		(r"\mathbf{3.5}", "_#3.5", "^1#c4e"),
		(r"\mathbb{1}", ",_#1", "@#2#a"),
		(r"x^{\mathbf{2}}", "x^_#2", "x;9^2#b"),
	] {
		check_everything(latex, Latex, &options);
		let print = parse(latex, Latex, &options);
		assert!(print.diagnostics.is_empty(), "{latex}: {:?}", print.diagnostics);
		assert_eq!(translate(latex, Latex, Nemeth, &options).text(), nemeth, "{latex}");
		assert_eq!(translate(latex, Latex, Ueb, &options).text(), ueb, "{latex}");
		for notation in [Nemeth, Ueb, MathMl, AsciiMath, Omml, Notation::UnicodeMath] {
			let t = translate(latex, Latex, notation, &options);
			assert!(t.is_clean(), "{latex} in {notation}: {:?}", t.rendered().diagnostics);
			let back = parse(t.text(), notation, &options);
			assert!(
				back.tree().same_structure(print.tree()),
				"{latex} in {notation} is {} and came back as {}",
				t.text(),
				back.tree()
			);
		}
	}
	// A bar over the last digit of a numeral in a typeface splits it at a character, which is four bytes, and keeps the last digit's segment (found by the property tests).
	for braille in ["_#8%:", "_#18%:", ">%%<33o @: _#8%:"] {
		check_everything(braille, Nemeth, &options);
	}
	assert_eq!(translate("_#18%:", Nemeth, Latex, &options).text(), r"\mathbf{1}\underline{\mathbf{8}}");
	// A bold `<mstyle>` around a whole formula, as converters write one for a bold heading, leaves its numerals alone.
	let read = parse(
		r#"<math><mn mathvariant="bold">2</mn><mstyle mathvariant="bold"><mn>3</mn></mstyle></math>"#,
		MathMl,
		&options,
	);
	assert_eq!(read.tree().to_string(), r#"(row (num "𝟐") (num "3"))"#);
}

fn codes_of(diagnostics: &[mathbridge::Diagnostic]) -> Vec<DiagnosticCode> {
	diagnostics.iter().map(|d| d.code).collect()
}

/// A pair of double bars after a single one is written in LaTeX with `\lVert` and `\rVert`, since `\|` would be read as the partner of the single one: `0\|a\|b\|` is `‖a‖`, then `b` and a single bar. Found by the property tests.
#[test]
fn double_bars_after_a_single_one_are_written_as_a_pair() {
	let mathml = "<math><mn>0</mn><mo>‖</mo><mi>a</mi><mrow><mo>‖</mo><mi>b</mi><mo>‖</mo></mrow></math>";
	let t = translate(mathml, MathMl, Latex, &Options::default());
	assert_eq!(t.parsed().tree().to_string(), r#"(row (num "0") (op "‖") (id "a") (group "‖" (row (id "b")) "‖"))"#);
	assert_eq!(t.text(), r"0\|a\lVert b\rVert");
	assert!(
		t.rendered().diagnostics.iter().all(|d| d.code != DiagnosticCode::ReadOtherwise),
		"{:?}",
		t.rendered().diagnostics
	);
	// Without the single bar, the pair needs nothing more than `\|`.
	assert_eq!(translate(r"\lVert b\rVert", Latex, Latex, &Options::default()).text(), r"\|b\|");
	check_everything(r"0\|a\lVert b\rVert", Latex, &Options::default());
}

/// A multipurpose indicator that announces an expression with something over or under it is incomplete only while that can still come. Once the group it is in has closed, nothing typed later can complete it.
#[test]
fn a_multipurpose_indicator_in_a_closed_group_is_not_waiting() {
	let options = Options::default();
	for braille in ["(\"x)", "(\"x) .k y"] {
		let read = parse(braille, Nemeth, &options);
		assert_eq!(codes_of(&read.diagnostics), [DiagnosticCode::MisplacedIndicator], "{braille}");
	}
	for braille in ["\"x", "(\"x", "\"x .k y"] {
		let read = parse(braille, Nemeth, &options);
		assert!(codes_of(&read.diagnostics).contains(&DiagnosticCode::PartialToken), "{braille}");
		assert!(!codes_of(&read.diagnostics).contains(&DiagnosticCode::MisplacedIndicator), "{braille}");
	}
}

/// An empty `begChr` in Office Math is a left delimiter that prints nothing, as `\left.` is in LaTeX. With a bar on the right and scripts on the group, it is how Word writes "evaluated at", which the tree has as what is evaluated and then the bar with the scripts.
#[test]
fn an_empty_left_delimiter_in_office_math() {
	let options = Options::default();
	let math = |inner: &str| {
		format!(r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math">{inner}</m:oMath>"#)
	};
	let group = |close: &str| {
		format!(
			r#"<m:d><m:dPr><m:begChr m:val=""/><m:endChr m:val="{close}"/></m:dPr><m:e><m:r><m:t>x</m:t></m:r></m:e></m:d>"#
		)
	};
	let evaluated = format!(
		"<m:sSubSup><m:e>{}</m:e><m:sub><m:r><m:t>0</m:t></m:r></m:sub><m:sup><m:r><m:t>1</m:t></m:r></m:sup></m:sSubSup>",
		group("|")
	);
	for (word, latex) in [
		(math(&group(")")), r"\left.x\right)"),
		(math(&group("|")), r"\left.x\right|"),
		(math(&evaluated), r"\left.x\right|_0^1"),
	] {
		let t = translate(&word, Omml, Latex, &options);
		assert!(t.is_clean(), "{latex}: {:?}", codes_of(&t.parsed().diagnostics));
		assert!(
			t.parsed().tree().same_structure(parse(latex, Latex, &options).tree()),
			"{latex}: {}",
			t.parsed().tree()
		);
		check_everything(&word, Omml, &options);
	}
	// What the writer makes of `\left.` reads back as it was.
	for latex in [r"\left.x\right)", r"\left.x\right|"] {
		let t = translate(latex, Latex, Omml, &options);
		assert!(t.is_clean(), "{latex}: {:?}", codes_of(&t.rendered().diagnostics));
		assert_eq!(translate(t.text(), Omml, Latex, &options).text(), latex);
	}
}

/// Invisible operators, which MathJax, Pandoc, and Word put between a function and its argument and between factors, are not written in the other notations, and what is written reads back as what was meant: nothing is reported.
#[test]
fn invisible_operators_are_not_a_misreading() {
	let options = Options::default();
	for mathml in [
		"<math><mi>sin</mi><mo>&#x2061;</mo><mi>x</mi></math>",
		"<math><mn>2</mn><mo>&#x2062;</mo><mi>x</mi></math>",
		"<math><mi>f</mi><mo>&#x2061;</mo><mo>(</mo><mi>x</mi><mo>)</mo></math>",
		"<math><mi>a</mi><mo>&#x2063;</mo><mi>b</mi></math>",
	] {
		for to in Notation::ALL {
			let t = translate(mathml, MathMl, to, &options);
			let read_otherwise = t.diagnostics().filter(|d| d.code == DiagnosticCode::ReadOtherwise).count();
			assert_eq!(read_otherwise, 0, "{mathml} to {to}: {}: {:?}", t.text(), codes(&t));
		}
	}
}

/// Unfinished print that is written as it was typed reads back as it was, so it is read back and compared like finished print. Closed for display, it would not, and is not compared. A backtick in a LaTeX text is an opening quotation mark to TeX, which is a misreading the writer has yet to avoid; when it does, take another.
#[test]
fn unfinished_print_written_as_typed_is_read_back() {
	let mut options = Options::default();
	let input = "(text(a`b)";
	let t = translate(input, AsciiMath, Latex, &options);
	assert!(!codes(&t).contains(&DiagnosticCode::ReadOtherwise), "{:?}", codes(&t));
	options.latex.unclosed = Unclosed::AsTyped;
	let t = translate(input, AsciiMath, Latex, &options);
	assert!(codes(&t).contains(&DiagnosticCode::ReadOtherwise), "{:?}", codes(&t));
	assert!(translate("(x+1", AsciiMath, Latex, &options).rendered().diagnostics.is_empty());
}

/// Nemeth reads back what it wrote even where it left something out. What was on each side can then run together, and the braille says something that was not meant: `1¬2`, with no symbol for `¬`, is written as the numeral 12. That is reported beside what was left out.
#[test]
fn nemeth_reads_back_around_what_it_left_out() {
	let options = Options::default();
	for latex in [r"1\neg 2", r"\sum + \text{ab cd}"] {
		let t = translate(latex, Latex, Nemeth, &options);
		assert!(codes(&t).contains(&DiagnosticCode::ReadOtherwise), "{latex}: {} {:?}", t.text(), codes(&t));
	}
	// Where nothing runs together, nothing more is said.
	let t = translate(r"x\neg y", Latex, Nemeth, &options);
	assert!(!codes(&t).contains(&DiagnosticCode::ReadOtherwise), "{:?}", codes(&t));
}

/// A word written so that it reads as letters is reported with what it reads as, all of it, and not only the first letter. This test is of the message itself.
#[test]
fn a_word_read_as_letters_is_named_whole() {
	let options = Options::default();
	for (latex, to, read) in [
		(r"\text{ab}", Nemeth, r#"the letters "ab""#),
		(r"\text{ab}", Ueb, r#"the letters "ab""#),
		(r"\sum + \text{ab cd}", Nemeth, r#"the letters "ab" and the word "cd""#),
	] {
		let t = translate(latex, Latex, to, &options);
		let report = t.diagnostics().find(|d| d.code == DiagnosticCode::ReadOtherwise);
		let report = report.unwrap_or_else(|| panic!("{latex} in {to}: {:?}", codes(&t)));
		assert!(report.message.contains(&format!("read as {read},")), "{latex} in {to}: {}", report.message);
	}
}

/// Braille input is read a character at a time, so that a Unicode blank in ASCII braille, or ASCII braille in Unicode braille, spoils nothing. Where the two encodings are mixed, that is said, since print may have been meant; the blank pattern belongs to neither.
#[test]
fn braille_input_is_read_a_character_at_a_time() {
	let options = Options::default();
	for from in [Nemeth, Ueb] {
		let alone = translate("x9#b", from, Latex, &options);
		let with_blank = translate("x9#b⠀", from, Latex, &options);
		assert_eq!(with_blank.text(), alone.text(), "{from}");
		assert_eq!(codes(&with_blank), codes(&alone), "{from}");
	}
	let mixed = translate("⠭⠀⠨⠅⠀x+1", Nemeth, Latex, &options);
	assert_eq!(mixed.text(), translate("⠭⠀⠨⠅⠀⠭⠬⠂", Nemeth, Latex, &options).text());
	assert_eq!(codes(&mixed), [DiagnosticCode::MixedBraille]);
}

/// With the input encoding given, what is not braille in it is reported and left out, and the braille writers do not make it into cells of the other encoding: `x+1` in Unicode braille is not `⠭⠬⠂`.
#[test]
fn text_that_is_not_braille_is_not_written_as_braille() {
	let mut options = Options::default();
	options.nemeth.input = Some(BrailleEncoding::Unicode);
	options.ueb.input = Some(BrailleEncoding::Unicode);
	for notation in [Nemeth, Ueb] {
		let t = translate("⠭⠀⠨⠅⠀x+1", notation, notation, &options);
		assert!(!t.text().contains('⠬'), "{notation}: {}", t.text());
		assert!(codes(&t).contains(&DiagnosticCode::InvalidCharacter), "{notation}: {:?}", codes(&t));
	}
}

/// A line break is where a long expression was run over onto the next line. Where no space belongs it is passed over without a report, and a carriage return before it is not a second blank cell.
#[test]
fn a_line_break_is_a_run_over() {
	let options = Options::default();
	for (input, latex) in [("x+\ny", "x+y"), ("x .k y\r\n+z", "x=y+z"), ("(x+\r\ny)", "(x+y)")] {
		let t = translate(input, Nemeth, Latex, &options);
		assert_eq!((t.text(), codes(&t)), (latex, vec![]), "{input:?}");
	}
	let spaced = translate(";x 9#b", Ueb, Latex, &options);
	assert!(codes(&spaced).contains(&DiagnosticCode::SignificantSpace));
	let broken = translate(";x\n9#b", Ueb, Latex, &options);
	assert!(!codes(&broken).contains(&DiagnosticCode::SignificantSpace), "{:?}", codes(&broken));
}

/// TeX's fonts make `--` an en dash, `---` an em dash, and `''` a closing quotation mark, in text too. Hyphens and apostrophes side by side are kept apart with an empty group, which the reader takes as nothing, so they come back as they were.
#[test]
fn tex_ligatures_are_kept_apart_in_text() {
	let options = Options::default();
	for (input, latex) in
		[("text(a--b)", r"\text{a-{}-b}"), ("text(a---b)", r"\text{a-{}-{}-b}"), ("text(a''b)", r"\text{a'{}'b}")]
	{
		let t = translate(input, AsciiMath, Latex, &options);
		assert_eq!((t.text(), codes(&t)), (latex, vec![]), "{input}");
		let back = parse(latex, Latex, &options);
		assert!(back.tree().same_structure(parse(input, AsciiMath, &options).tree()), "{latex}");
		assert!(back.diagnostics.is_empty(), "{latex}: {:?}", back.diagnostics);
	}
}

/// What the MathML writer could not read, it shows in `<merror>` and says what notation it is in, and the MathML reader reads it as that notation's again: LaTeX's `\cancel`, through MathML and back, is still there. An `<merror>` from elsewhere is reported and kept as it was.
#[test]
fn an_error_in_mathml_comes_back() {
	let options = Options::default();
	let mathml = translate(r"\cancel{n}+1", Latex, MathMl, &options);
	assert!(
		mathml.text().contains(r#"<merror data-notation="latex"><mtext>\cancel</mtext></merror>"#),
		"{}",
		mathml.text()
	);
	let back = translate(mathml.text(), MathMl, Latex, &options);
	assert!(back.text().starts_with(r"\cancel"), "{}", back.text());
	assert_eq!(translate(mathml.text(), MathMl, MathMl, &options).text(), mathml.text());
	let other = "<math><merror><mtext>oops</mtext></merror><mi>x</mi></math>";
	let t = translate(other, MathMl, MathMl, &options);
	assert!(t.text().contains("<merror><mtext>oops</mtext></merror>"), "{}", t.text());
	assert!(codes(&t).contains(&DiagnosticCode::UnsupportedConstruct));
}

/// A hidden part of Office Math that has text in it is reported, whatever prefix the document gives the namespace, and one that is empty is not.
#[test]
fn hidden_text_in_office_math_is_reported_under_any_prefix() {
	let options = Options::default();
	for prefix in ["m", "mml", "o"] {
		let omml = |degree: &str| {
			format!(
				r#"<{prefix}:oMath xmlns:{prefix}="http://schemas.openxmlformats.org/officeDocument/2006/math"><{prefix}:rad><{prefix}:radPr><{prefix}:degHide {prefix}:val="1"/></{prefix}:radPr><{prefix}:deg>{degree}</{prefix}:deg><{prefix}:e><{prefix}:r><{prefix}:t>x</{prefix}:t></{prefix}:r></{prefix}:e></{prefix}:rad></{prefix}:oMath>"#
			)
		};
		let t =
			translate(&omml(&format!("<{prefix}:r><{prefix}:t>3</{prefix}:t></{prefix}:r>")), Omml, Latex, &options);
		assert_eq!((t.text(), codes(&t)), (r"\sqrt{x}", vec![DiagnosticCode::UnsupportedConstruct]), "{prefix}");
		let t = translate(&omml(""), Omml, Latex, &options);
		assert_eq!((t.text(), codes(&t)), (r"\sqrt{x}", vec![]), "{prefix}");
	}
}

/// A name of several letters, as in `<mi>Var</mi>`, is written `\operatorname{Var}` in LaTeX, and that is read as the same name again.
#[test]
fn a_name_of_several_letters_in_latex() {
	let options = Options::default();
	let t = translate("<math><mi>Var</mi><mo>(</mo><mi>X</mi><mo>)</mo></math>", MathMl, Latex, &options);
	assert_eq!((t.text(), codes(&t)), (r"\operatorname{Var}(X)", vec![]));
	let back = translate(r"\operatorname{Var}(X)", Latex, MathMl, &options);
	assert!(back.text().contains("<mi>Var</mi>"), "{}", back.text());
	assert!(back.parsed().diagnostics.is_empty(), "{:?}", back.parsed().diagnostics);
	// Unfinished, it is waiting for the rest.
	let t = translate(r"\operatorname{Va", Latex, MathMl, &options);
	assert_eq!(codes(&t)[0], DiagnosticCode::PartialToken);
}

/// Dots 5-6 before a letter that has scripts of its own is the English-letter indicator, as in `⠰⠠⠓⠰⠆` for H₂, and not a left subscript with nothing after it. It is a left subscript when the level comes back to the baseline for a base after it.
#[test]
fn a_letter_with_its_own_scripts_takes_the_english_letter_indicator() {
	let options = Options::default();
	let read = |braille: &str| parse(braille, Notation::Nemeth, &options).tree().to_string();
	assert_eq!(read("⠰⠠⠓⠰⠆"), r#"(row (scripts (id "H") (sub (row (num "2")))))"#);
	assert_eq!(read("⠰⠍⠘⠆"), r#"(row (scripts (id "m") (sup (row (num "2")))))"#);
	assert_eq!(read("⠰⠠⠓⠰⠝⠐⠬⠭"), r#"(row (scripts (id "H") (sub (row (id "n")))) (op "+") (id "x"))"#);
	assert_eq!(
		read("⠰⠭⠰⠰⠽⠐⠝"),
		r#"(row (scripts (row) (sub (row (scripts (id "x") (sub (row (id "y"))))))) (id "n"))"#
	);
	assert_eq!(read("⠰⠝⠘⠗⠐⠠⠉"), r#"(row (scripts (row) (sub (row (id "n"))) (sup (row (id "r")))) (id "C"))"#);
	// Spaces around a comparison or an ellipsis inside the scripts keep their level, and the base comes after them.
	assert_eq!(
		read("⠰⠭⠰⠰⠽⠀⠰⠰⠨⠅⠀⠵⠐⠝"),
		r#"(row (scripts (row) (sub (row (scripts (id "x") (sub (row (id "y") (op "=") (id "z"))))))) (id "n"))"#
	);
}

/// The brackets of a floor and a ceiling are delimiters, as parentheses are, and are in every notation but UEB, which has no sign for them.
#[test]
fn floors_and_ceilings_go_through_every_notation() {
	let options = Options::default();
	for (latex, nemeth, asciimath) in [
		(r"\lfloor x\rfloor", "⠈⠰⠷⠭⠈⠰⠾", "floor(x)"),
		(r"\lceil x\rceil^2", "⠈⠘⠷⠭⠈⠘⠾⠘⠆", "ceil(x)^2"),
		(r"\frac{1}{\lfloor x\rfloor}", "⠹⠂⠌⠈⠰⠷⠭⠈⠰⠾⠼", "1/(floor(x))"),
		(r"\lceil-\lfloor x\rfloor\rceil", "⠈⠘⠷⠤⠈⠰⠷⠭⠈⠰⠾⠈⠘⠾", "ceil(-floor(x))"),
		(r"a_{\lfloor n\rfloor}+2", "⠁⠰⠈⠰⠷⠝⠈⠰⠾⠐⠬⠆", "a_(floor(n))+2"),
	] {
		let tree = parse(latex, Latex, &options);
		assert!(tree.diagnostics.is_empty(), "{latex}: {:?}", tree.diagnostics);
		assert_eq!(translate(latex, Latex, Nemeth, &options).text(), nemeth, "{latex}");
		assert_eq!(translate(latex, Latex, AsciiMath, &options).text(), asciimath, "{latex}");
		for notation in [Nemeth, Latex, AsciiMath, MathMl, Omml, Notation::UnicodeMath] {
			let written = translate(latex, Latex, notation, &options);
			assert!(written.rendered().diagnostics.is_empty(), "{latex} in {notation:?}");
			let back = parse(written.text(), notation, &options);
			assert!(back.diagnostics.is_empty(), "{latex} in {notation:?}: {:?}", back.diagnostics);
			assert!(back.tree().same_structure(tree.tree()), "{latex} in {notation:?} is {}", back.tree());
		}
		let ueb = translate(latex, Latex, Ueb, &options);
		assert!(!ueb.rendered().diagnostics.is_empty(), "{latex} in UEB says that the brackets were left out");
	}
	assert_eq!(translate(r"\left\lfloor x\right\rfloor", Latex, Latex, &options).text(), r"\lfloor x\rfloor");
}

/// Unlike AsciiMath's other brackets, those of a floor and a ceiling are not taken away around an argument.
#[test]
fn asciimath_floor_brackets_stay_around_an_argument() {
	let options = Options::default();
	let latex = |text: &str| translate(text, AsciiMath, Latex, &options).text().to_string();
	assert_eq!(latex("floor x"), r"\lfloor x\rfloor");
	assert_eq!(latex("|__x__|"), r"\lfloor x\rfloor");
	assert_eq!(latex("lceiling x rceiling"), r"\lceil x\rceil");
	assert_eq!(latex("sqrt|__x__|"), r"\sqrt{\lfloor x\rfloor}");
	assert_eq!(latex("1/|~x~|"), r"\frac{1}{\lceil x\rceil}");
	assert_eq!(latex("floor(x)/(2)"), r"\frac{\lfloor x\rfloor}{2}");
	let stray = parse("sqrt(x__|", AsciiMath, &options);
	assert!(stray.diagnostics.iter().any(|d| d.code == DiagnosticCode::UnmatchedClose), "{:?}", stray.diagnostics);
}

/// `mod` is a function name (Nemeth Rule 18 list), however print has it: a command, upright letters, or text that says only that. So the letter after it takes no English-letter indicator (18.1). UEB has print's spaces on both sides.
#[test]
fn mod_is_a_function_name() {
	let options = Options::default();
	let tree = |text: &str| parse(text, Latex, &options).tree().to_string();
	assert_eq!(tree(r"b\pmod{n+1}"), r#"(row (id "b") (group "(" (row (id "mod") (id "n") (op "+") (num "1")) ")"))"#);
	assert_eq!(tree(r"\pmod 5"), tree(r"(\text{mod }5)"));
	assert_eq!(tree(r"7\bmod 5"), tree(r"7\ \mathrm{mod}\ 5"));
	assert_eq!(tree(r"7\bmod 5"), tree(r"7\operatorname{mod}5"));
	for (latex, nemeth, ueb) in [
		(r"a\equiv b\pmod{n}", "⠁⠀⠸⠇⠀⠃⠷⠍⠕⠙⠀⠝⠾", "⠁⠀⠸⠿⠀⠃⠐⠣⠍⠕⠙⠀⠰⠝⠐⠜"),
		(r"19\equiv 7\pmod{6}", "⠼⠂⠔⠀⠸⠇⠀⠼⠶⠷⠍⠕⠙⠀⠼⠖⠾", "⠼⠁⠊⠀⠸⠿⠀⠼⠛⠐⠣⠍⠕⠙⠀⠼⠋⠐⠜"),
		(r"19\bmod 6", "⠼⠂⠔⠍⠕⠙⠀⠼⠖", "⠼⠁⠊⠀⠍⠕⠙⠀⠼⠋"),
		(r"x^{k\bmod 3}", "⠭⠘⠅⠍⠕⠙⠀⠼⠒", "⠰⠰⠭⠔⠣⠅⠀⠍⠕⠙⠀⠼⠉⠜"),
		(r"\frac{k\bmod n}{2}", "⠹⠅⠍⠕⠙⠀⠝⠌⠆⠼", "⠰⠷⠅⠀⠍⠕⠙⠀⠝⠨⠌⠼⠃⠾"),
	] {
		let print = parse(latex, Latex, &options);
		assert_eq!(translate(latex, Latex, Nemeth, &options).text(), nemeth, "{latex}");
		assert_eq!(translate(latex, Latex, Ueb, &options).text(), ueb, "{latex}");
		for notation in Notation::ALL {
			let written = translate(latex, Latex, notation, &options);
			assert!(written.rendered().diagnostics.is_empty(), "{latex} in {notation:?}");
			let back = parse(written.text(), notation, &options);
			assert!(back.diagnostics.is_empty(), "{latex} in {notation:?}: {:?}", back.diagnostics);
			assert!(back.tree().same_structure(print.tree()), "{latex} in {notation:?} is {}", back.tree());
		}
	}
	// `\pmod` is the shortest way to write the group, and `\bmod` stands everywhere else.
	assert_eq!(translate(r"b\ (\text{mod}\ n)", Latex, Latex, &options).text(), r"b\pmod{n}");
	assert_eq!(translate(r"\operatorname{mod}5", Latex, Latex, &options).text(), r"\bmod 5");
	for unfinished in [r"a\pmod", r"a\pmod{", r"a\pmod{n", r"a\pmod^2", r"{a\pmod}"] {
		assert!(!parse(unfinished, Latex, &options).diagnostics.is_empty(), "{unfinished}");
	}
}

/// However a converter or an author has it, `mod` is not left out.
#[test]
fn mod_from_a_converter_is_kept() {
	let options = Options::default();
	let mathml = |name: &str| format!("<math><mi>b</mi><mo>(</mo>{name}<mi>n</mi><mo>)</mo></math>");
	let word = r#"<m:oMath xmlns:m="x"><m:r><m:t>b(</m:t></m:r><m:r><m:rPr><m:nor/></m:rPr><m:t>mod </m:t></m:r><m:r><m:t>n)</m:t></m:r></m:oMath>"#;
	for (text, notation) in [
		(mathml("<mi>mod</mi><mspace width=\"0.33em\"/>"), MathMl),
		(mathml("<mo>mod</mo>"), MathMl),
		(mathml("<mtext>mod </mtext>"), MathMl),
		(word.to_string(), Omml),
		("b(mod n)".to_string(), AsciiMath),
		(r#"b("mod "n)"#.to_string(), AsciiMath),
		("b(mod n)".to_string(), Notation::UnicodeMath),
		(r#"b("mod "n)"#.to_string(), Notation::UnicodeMath),
	] {
		let nemeth = translate(&text, notation, Nemeth, &options);
		assert_eq!(nemeth.text(), "⠃⠷⠍⠕⠙⠀⠝⠾", "{text}");
		assert!(nemeth.is_clean(), "{text}: {:?}", nemeth.rendered().diagnostics);
		assert_eq!(translate(&text, notation, Latex, &options).text(), r"b\pmod{n}", "{text}");
	}
}

/// Words that begin or end with a function name are words still, and come back from both kinds of braille. Letters beside a name with the space left out are not a word.
#[test]
fn words_that_hold_a_function_name_are_words() {
	let options = Options::default();
	for latex in [
		r"\text{model}=3",
		r"\text{modern}",
		r"x\text{ if the model fits}",
		r"\text{single}=3",
		r"\text{limit}=3",
		r"\text{explain}",
		r"\text{logic}=1",
		r"\text{tangle}",
		r"\frac{\text{maximal}}{\text{minimal}}",
		r"\text{cousin}",
		r"\text{cousin}=2",
		r"\text{Raisin}+1",
		r"\text{catalog }x",
		r"x_{\text{catalog}}",
		r"\frac{\text{raisin}}{\text{cousin}}",
	] {
		let print = parse(latex, Latex, &options);
		for code in [Nemeth, Ueb] {
			let written = translate(latex, Latex, code, &options);
			let back = parse(written.text(), code, &options);
			assert!(back.tree().same_structure(print.tree()), "{latex} in {code:?}: {}", back.tree());
		}
	}
	assert_eq!(parse("⠉⠕⠥⠎⠊⠝ ⠐⠶ ⠼⠃", Ueb, &options).tree().to_string(), r#"(row (text "cousin") (op "=") (num "2"))"#);
	for braille in ["⠎⠊⠝⠁⠃", "⠇⠕⠛⠁⠃⠉", "⠁⠃⠎⠊⠝", "⠎⠊⠝⠓⠭"] {
		let parsed = parse(braille, Ueb, &options);
		assert!(!parsed.tree().to_string().contains("text"), "{}", parsed.tree());
		assert!(parsed.has(DiagnosticClass::Ambiguous), "{braille}");
	}
}

/// The ampersand is a sign of operation.
#[test]
fn an_ampersand_goes_through_every_notation() {
	let options = Options::default();
	let tree = parse(r"P\&Q", Latex, &options);
	assert_eq!(translate(r"P\&Q", Latex, Nemeth, &options).text(), "⠠⠏⠸⠯⠠⠟");
	assert_eq!(translate(r"P\&Q", Latex, Ueb, &options).text(), "⠠⠏⠈⠯⠠⠟");
	for notation in [Nemeth, Ueb, Latex, AsciiMath, MathMl, Omml, Notation::UnicodeMath] {
		let written = translate(r"P\&Q", Latex, notation, &options);
		let back = parse(written.text(), notation, &options);
		assert!(
			back.diagnostics.is_empty() && back.tree().same_structure(tree.tree()),
			"{notation:?}: {}",
			back.tree()
		);
	}
}

/// What is checked of every translation holds for these, finished and at every point while they are typed.
#[test]
fn floors_ceilings_pmod_and_ampersands_keep_the_invariants() {
	let options = Options::default();
	for (text, notation) in [
		(r"\left\lceil\frac{x}{2}\right\rceil^2-\lfloor y\rfloor", Latex),
		(r"P\&Q_{\lfloor n\rfloor}", Latex),
		(r"a\equiv b\pmod{n^2}+\pmod 5", Latex),
		(r"a\bmod n+(\text{ mod }n)", Latex),
		(r#"a mod n+("mod "n)"#, AsciiMath),
		(r#"a mod n+(" mod "n)"#, Notation::UnicodeMath),
		("⠁⠍⠕⠙⠀⠝⠷⠍⠕⠙⠀⠼⠢⠾", Nemeth),
		("⠁⠀⠍⠕⠙⠀⠰⠝⠐⠣⠍⠕⠙⠀⠼⠑⠐⠜", Ueb),
		("sqrt|__x__|+floor(y)&ceil z~|", AsciiMath),
		("⠈⠰⠷⠭⠈⠰⠾⠸⠯⠈⠘⠷⠽⠈⠘⠾⠘⠆", Nemeth),
		("⠠⠏⠈⠯⠠⠟", Ueb),
		("⌊x⌋+⌈y⌉^2", Notation::UnicodeMath),
		("<math><mo>⌊</mo><mi>x</mi><msup><mo>⌋</mo><mn>2</mn></msup></math>", MathMl),
	] {
		for (end, _) in text.char_indices().skip(1) {
			check_everything(&text[..end], notation, &options);
		}
		check_everything(text, notation, &options);
	}
}

/// One thing over another in parentheses is a binomial coefficient. Nemeth has the directly-under indicator between the two (Rule 15.6), and UEB the vertical juxtaposition indicator, which joins the item before it to the item after it (GTM 11.5.3 and 14.3.3), so that more than one item on a side takes grouping indicators.
#[test]
fn binomial_coefficients() {
	let options = Options::default();
	for (latex, nemeth, ueb) in [
		(r"\binom{m}{r}", "(m%r)", r#""<m;]r">"#),
		(r"\binom{7}{3}=35", "(7%3) .k #35", r##""<#g]#c"> "7 #ce"##),
		(r"\binom{m+2}{r}", "(m+2%r)", r##""<;<m"6#b>]r">"##),
		(r"\binom{m}{r-1}", "(m%r-1)", r##";;"<m]<r"-#a>">"##),
		(r"\binom{m_i}{r^2}", r#"(m;i"%r^2")"#, r##";;"<<m5i>]<r9#b>">"##),
		(r"y^{\binom{m}{2}}", "y^(m%2)", r##";;y9"<m]#b">"##),
		(r"\frac{\binom{m}{2}}{5}", "?(m%2)/5#", r##";;("<m]#b">./#e)"##),
		(r"\binom{\binom{p}{q}}{r}", "((p%q)%r)", r#";;"<"<p]q">]r">"#),
	] {
		let print = parse(latex, Latex, &options);
		assert!(print.diagnostics.is_empty(), "{latex}: {:?}", print.diagnostics);
		assert_eq!(translate(latex, Latex, Nemeth, &options).text(), ascii_to_unicode(nemeth), "{latex}");
		assert_eq!(translate(latex, Latex, Ueb, &options).text(), ascii_to_unicode(ueb), "{latex}");
		for notation in Notation::ALL {
			let written = translate(latex, Latex, notation, &options);
			assert!(written.rendered().diagnostics.is_empty(), "{latex} in {notation:?}");
			let back = parse(written.text(), notation, &options);
			assert!(back.tree().same_structure(print.tree()), "{latex} in {notation:?} is {}", back.tree());
			// AsciiMath prints a column vector the same way.
			assert!(back.diagnostics.is_empty() || notation == AsciiMath, "{notation:?}: {:?}", back.diagnostics);
			// Every beginning of it, as someone types it.
			for (end, _) in written.text().char_indices() {
				check_everything(&written.text()[..end], notation, &options);
			}
		}
	}
}

/// The ways to write one in print, and one thing over another with nothing around it or with other brackets, which Nemeth has no way to write: it says so, and keeps both.
#[test]
fn one_thing_over_another() {
	let options = Options::default();
	let tree = |text: &str, notation| parse(text, notation, &options).tree().to_string();
	let binomial = tree(r"\binom{m}{r}", Latex);
	let math = |inside: &str| format!("<math><mo>(</mo>{inside}<mo>)</mo></math>");
	let word = r#"<m:oMath xmlns:m="x"><m:d><m:e><m:f><m:fPr><m:type m:val="noBar"/></m:fPr><m:num><m:r><m:t>m</m:t></m:r></m:num><m:den><m:r><m:t>r</m:t></m:r></m:den></m:f></m:e></m:d></m:oMath>"#;
	for (text, notation) in [
		(r"\dbinom mr".to_string(), Latex),
		(r"\tbinom{m}{r}".to_string(), Latex),
		(r"\genfrac{(}{)}{0pt}{1}{m}{r}".to_string(), Latex),
		(r"\left(\genfrac{}{}{0pt}{}{m}{r}\right)".to_string(), Latex),
		(math("<mfrac linethickness=\"0\"><mi>m</mi><mi>r</mi></mfrac>"), MathMl),
		(math("<mfrac linethickness=\"0pt\"><mi>m</mi><mi>r</mi></mfrac>"), MathMl),
		(word.to_string(), Omml),
		("(m¦r)".to_string(), Notation::UnicodeMath),
		(r"(m\atop r)".to_string(), Notation::UnicodeMath),
		("((m),(r))".to_string(), AsciiMath),
		("([m],[r])".to_string(), AsciiMath),
	] {
		assert_eq!(tree(&text, notation), binomial, "{text}");
		assert_eq!(translate(&text, notation, Latex, &options).text(), r"\binom{m}{r}", "{text}");
	}
	assert_eq!(tree(r"\genfrac{}{}{}{}{m}{r}", Latex), tree(r"\frac{m}{r}", Latex));
	for unsupported in [r"\genfrac{}{}{1pt}{}{m}{r}", r"\genfrac{<}{>}{0pt}{}{m}{r}", r"\genfrac(){0pt}{}{m}{r}"] {
		assert!(parse(unsupported, Latex, &options).has(DiagnosticClass::Unsupported), "{unsupported}");
	}
	for latex in
		[r"\genfrac{}{}{0pt}{}{m+1}{r}", r"[\genfrac{}{}{0pt}{}{m}{r}]", r"\sum_{\genfrac{}{}{0pt}{}{i<m}{j<r}}x"]
	{
		let print = parse(latex, Latex, &options);
		for notation in Notation::ALL {
			let written = translate(latex, Latex, notation, &options);
			let back = parse(written.text(), notation, &options);
			let same = back.tree().same_structure(print.tree());
			assert_eq!(same, notation != Nemeth, "{latex} in {notation:?} is {}", back.tree());
			assert_eq!(written.rendered().diagnostics.is_empty(), same, "{latex} in {notation:?}");
		}
	}
}

/// In Nemeth the parts of one are not the items of a list, a dot 5 that only ends a script is not the beginning of a modified expression, and a modified expression can be in either part. In UEB the indicator is a contraction outside grade 1 mode.
#[test]
fn binomial_coefficients_in_braille() {
	let options = Options::default();
	for (braille, latex) in [
		(r#"(m;i"+1%r)"#, r"\binom{m_i+1}{r}"),
		(r#"("m%n]%r)"#, r"\binom{\underset{n}{m}}{r}"),
		(r#"(m%"r%n])"#, r"\binom{m}{\underset{n}{r}}"),
		("(m, #2%r, #3)", r"\binom{m,2}{r,3}"),
		("(|m|%r)", r"\binom{|m|}{r}"),
		("(%r)", r"\binom{}{r}"),
	] {
		let read = parse(&ascii_to_unicode(braille), Nemeth, &options);
		let print = parse(latex, Latex, &options);
		assert!(read.tree().same_structure(print.tree()), "{braille}: {}", read.tree());
		let problems = read.diagnostics.iter().filter(|d| d.class() != DiagnosticClass::Incomplete).count();
		assert_eq!(problems, 0, "{braille}: {:?}", read.diagnostics);
	}
	let missing = parse(&ascii_to_unicode("(m^2%r)"), Nemeth, &options);
	assert!(missing.tree().same_structure(parse(r"\binom{m^2}{r}", Latex, &options).tree()), "{}", missing.tree());
	assert!(missing.has(DiagnosticClass::Malformed));
	let contraction = parse(&ascii_to_unicode(r#""<m]r">"#), Ueb, &options);
	assert!(
		contraction.tree().same_structure(parse(r"\binom{m}{r}", Latex, &options).tree()),
		"{}",
		contraction.tree()
	);
	assert!(contraction.has(DiagnosticClass::Malformed));
}

/// Italic letters are the plain ones, since both braille codes leave the italics of mathematics out (Nemeth Rule 7.4.3, RUEB 9.1.1), and letters in a typewriter face are read as plain, which is reported, as in MathML and Office Math. Around two letters or more and nothing else, the commands have a word in them, as `\mathrm` does.
#[test]
fn italic_and_monospace_letters_are_plain() {
	let options = Options::default();
	let tree = |text: &str, notation| parse(text, notation, &options).tree().to_string();
	for (argument, plain) in [
		("{v}+1", "v+1"),
		(" v+1", "v+1"),
		("{v_1}", "v_1"),
		(r"{\Gamma}", r"\Gamma"),
		("{12}", "12"),
		("{rate}=2", r"\text{rate}=2"),
		("{AB}", r"\text{AB}"),
		("{v}^2", "v^2"),
	] {
		let italic = format!(r"\mathit{argument}");
		assert_eq!(tree(&italic, Latex), tree(plain, Latex), "{italic}");
		assert!(!parse(&italic, Latex, &options).has(DiagnosticClass::Unsupported), "{italic}");
		assert_eq!(translate(&italic, Latex, Latex, &options).text(), plain, "{italic}");
		let monospace = format!(r"\mathtt{argument}");
		assert_eq!(tree(&monospace, Latex), tree(plain, Latex), "{monospace}");
		assert!(parse(&monospace, Latex, &options).has(DiagnosticClass::Unsupported), "{monospace}");
		for text in [&italic, &monospace] {
			for (end, _) in text.char_indices().chain([(text.len(), ' ')]) {
				check_everything(&text[..end], Latex, &options);
			}
		}
	}
	for (name, reported) in [("mathit", false), ("italic", false), ("tt", true), ("mathtt", true)] {
		for (argument, plain) in [("(v)+1", "v+1"), (" v", "v"), ("(v_1)", "v_1"), ("(ab)", "ab"), ("(12)", "12")] {
			let text = format!("{name}{argument}");
			assert_eq!(tree(&text, AsciiMath), tree(plain, AsciiMath), "{text}");
			assert_eq!(parse(&text, AsciiMath, &options).has(DiagnosticClass::Unsupported), reported, "{text}");
			for (end, _) in text.char_indices().chain([(text.len(), ' ')]) {
				check_everything(&text[..end], AsciiMath, &options);
			}
		}
	}
}

/// The MathML reader puts primes and degree signs in superscripts after it has paired the delimiters, so a group can grow after it was made. What comes after the group is then on it only if the tree has room, and is otherwise kept as a sign.
#[test]
fn a_prime_after_a_group_keeps_to_the_depth_limit() {
	for depth in 1..5 {
		let mut options = Options::default();
		options.limits.max_depth = depth;
		for inner in ["<mi>v</mi>", "<msub><mi>v</mi><mn>0</mn></msub>", "<mo>[</mo><mi>v</mi><mo>′</mo><mo>]</mo>"] {
			for (first, second) in [("′", "′"), ("°", "′"), ("′", "°"), ("°", "°")] {
				let text = format!(
					"<math><mo>(</mo><mi>u</mi>{inner}<mo>{first}</mo><mo>)</mo><mo>{second}</mo><mi>w</mi></math>"
				);
				check_everything(&text, MathMl, &options);
			}
		}
	}
	// A subscript with nothing in it, which the prime makes taller, and a degree sign on nothing, which takes a level of its own.
	let run = |text: &str| format!("<m:r><m:t>{text}</m:t></m:r>");
	let word = |inside: &str| {
		format!(r#"<m:oMath xmlns:m="x"><m:d><m:e>{}</m:e></m:d>{}</m:oMath>"#, run(&format!("u{inside}")), run("′+1"))
	};
	for depth in 1..5 {
		let mut options = Options::default();
		options.limits.max_depth = depth;
		for (text, notation) in [
			("<math><mo>(</mo><msub><mi>v</mi><mrow/></msub><mo>′</mo><mo>)</mo><mo>′</mo></math>", MathMl),
			("<math><msub><mi>v</mi><mrow/></msub><mo>′</mo><mo>′</mo></math>", MathMl),
			("<math><mo>(</mo><mi>u</mi><mo>+</mo><mo>°</mo><mi>C</mi><mo>)</mo></math>", MathMl),
			// What is under a radical sign is a level down from it.
			("<math><msqrt><mo>|</mo><mi>v</mi><mo>|</mo></msqrt></math>", MathMl),
			("<math><msqrt><mo>(</mo><mi>v</mi><mo>′</mo><mo>)</mo><mo>′</mo></msqrt></math>", MathMl),
			("<math><msup><mi>u</mi><msqrt><mo>+</mo><mo>°</mo><mi>C</mi></msqrt></msup></math>", MathMl),
			// Marks on both sides of what has a mark.
			(
				"<math><munderover><mover><mi>v</mi><mo>¯</mo></mover><mfrac><mi>a</mi><mi>b</mi></mfrac><mi>n</mi></munderover></math>",
				MathMl,
			),
			(word("+°C").as_str(), Omml),
			(word("°").as_str(), Omml),
			(word("′").as_str(), Omml),
			("((u+°C)')'", Latex),
			("((u+°C)')'", AsciiMath),
			("((u+°C)')'", Notation::UnicodeMath),
			("((v_{}')')'", Latex),
		] {
			check_everything(text, notation, &options);
		}
	}
	let text = "<math><mo>(</mo><mi>v</mi><mo>′</mo><mo>)</mo><mo>′</mo></math>";
	assert_eq!(translate(text, MathMl, Latex, &Options::default()).text(), "(v')'");
}

/// An Office Math group whose left delimiter is a right one, as in `]0, 1[`, is signs in the row, and the first of them can close a bracket that is open before it. Its text is then the bracket's, and not that of a sign that is gone.
#[test]
fn an_office_math_delimiter_can_close_a_bracket_before_it() {
	let options = Options::default();
	let run = |text: &str| format!("<m:r><m:t>{text}</m:t></m:r>");
	for (open, close) in [(")", ""), ("]", ""), (")", "("), ("]", "["), (")", ")")] {
		let word = format!(
			r#"<m:oMath xmlns:m="x">{}<m:d><m:dPr><m:begChr m:val="{open}"/><m:endChr m:val="{close}"/></m:dPr><m:e>{}</m:e></m:d></m:oMath>"#,
			run("[v"),
			run("+1")
		);
		check_everything(&word, Omml, &options);
		let latex = translate(&word, Omml, Latex, &options);
		assert!(latex.text().starts_with(&format!("[v{open}+1")), "{open} {close}: {}", latex.text());
	}
}

/// MathML on the web names its characters as HTML does. Every name for a character this library has is known, whichever of its names is used.
#[test]
fn html_names_for_characters() {
	let options = Options::default();
	for (names, latex) in [
		("oplus CirclePlus", r"a\oplus b"),
		("otimes CircleTimes", r"a\otimes b"),
		("not", r"a\neg b"),
		("geqslant GreaterSlantEqual ges", r"a\geq b"),
		("ne NotEqual", r"a\neq b"),
		("in isin Element isinv", r"a\in b"),
		("notin NotElement", r"a\notin b"),
		("rarr rightarrow ShortRightArrow", r"a\to b"),
		("Colon Proportion", "a::b"),
		("comma", "a,b"),
		("triangle utri", r"a\triangle b"),
		("Ropf reals", r"a\mathbb{R}b"),
		("Lscr Laplacetrf", r"a\mathcal{L}b"),
		("gfr", r"a\mathfrak{g}b"),
		("bigcup xcup Union", r"a\bigcup b"),
		("mdash", "a—b"),
		("ThinSpace thinsp emsp", "ab"),
	] {
		for name in names.split(' ') {
			let text = format!("<math><mi>a</mi><mo>&{name};</mo><mi>b</mi></math>");
			let t = translate(&text, MathMl, Latex, &options);
			let print = parse(latex, Latex, &options);
			assert!(t.parsed().tree().same_structure(print.tree()), "{name}: {}", t.parsed().tree());
			assert!(!codes(&t).contains(&DiagnosticCode::UnknownName), "{name}: {:?}", codes(&t));
			check_everything(&text, MathMl, &options);
		}
	}
	let pair = "<math><mo>&Vert;</mo><mi>v</mi><mo>&Verbar;</mo></math>";
	assert_eq!(translate(pair, MathMl, Latex, &options).text(), r"\|v\|");
	// A name for a character the library does not have, and one that is no name.
	for name in ["Bumpeq", "nosuchname"] {
		let t = translate(&format!("<math><mi>a</mi><mo>&{name};</mo></math>"), MathMl, Latex, &options);
		assert!(codes(&t).contains(&DiagnosticCode::UnknownName), "{name}");
	}
}

/// Scripts and fractions that are one character, as they are pasted or typed, are what they stand for, in every notation: `x²` is `x^2`, and `½` is a fraction.
#[test]
fn script_and_fraction_characters() {
	let options = Options::default();
	for (typed, latex) in [
		("x²", "x^2"),
		("x²³", "x^{23}"),
		("7y⁻⁴", "7y^{-4}"),
		("a₁+b₂", "a_1+b_2"),
		("a₁²", "a_1^2"),
		("a²₁", "a_1^2"),
		("(p+q)²", "(p+q)^2"),
		("eˣ", "e^x"),
		("Mᵀ", "M^T"),
		("y′²", "y'^2"),
		("½", r"\frac{1}{2}"),
		("5¾", r"5\frac{3}{4}"),
		("⅔k", r"\frac{2}{3}k"),
		("x+⅒", r"x+\frac{1}{10}"),
		("∇²f", r"\nabla^2f"),
	] {
		let print = parse(latex, Latex, &options);
		let word = format!("<m:oMath xmlns:m=\"m\"><m:r><m:t>{typed}</m:t></m:r></m:oMath>");
		let signs: String = typed.chars().map(|c| format!("<mo>{c}</mo>")).collect();
		let mathml = format!("<math>{signs}</math>");
		for (text, notation) in [
			(typed, Latex),
			(typed, Notation::AsciiMath),
			(typed, Notation::UnicodeMath),
			(word.as_str(), Notation::Omml),
			(mathml.as_str(), MathMl),
		] {
			// Digits in elements of their own are numbers of their own.
			if notation == MathMl && typed == "x²³" {
				continue;
			}
			let parsed = parse(text, notation, &options);
			assert!(parsed.tree().same_structure(print.tree()), "{notation} {typed}: {}", parsed.tree());
			assert_eq!(parsed.diagnostics, [], "{notation} {typed}");
			for braille in [Nemeth, Ueb] {
				let expected = translate(latex, Latex, braille, &options);
				assert_eq!(translate(text, notation, braille, &options).text(), expected.text(), "{notation} {typed}");
			}
			check_everything(text, notation, &options);
		}
	}
	// What a line or a function applies to.
	for (typed, plain) in [("1/x²", "1/x^2"), ("½/n", "(1/2)/n"), ("sin²x", "sin^2x"), ("sumᵢ₌₁ⁿi", "sum_(i=1)^n i")]
	{
		let parsed = parse(typed, Notation::AsciiMath, &options);
		let print = parse(plain, Notation::AsciiMath, &options);
		assert!(parsed.tree().same_structure(print.tree()), "{typed}: {}", parsed.tree());
	}
	// In a word they are characters like others.
	assert_eq!(translate(r"\text{a½ of it}", Latex, Notation::AsciiMath, &options).text(), "\"a½ of it\"");
}

/// Converters to MathML put a script character in the element of what it is on, in one of its own, or in a script.
#[test]
fn script_characters_in_mathml() {
	let options = Options::default();
	for (mathml, latex) in [
		("<mi>x²</mi>", "x^2"),
		("<mi>x</mi><mi>&sup2;</mi>", "x^2"),
		("<mn>10³</mn>", "10^3"),
		("<mn>−4²,</mn>", "-4^2,"),
		("<mn>2½</mn>", r"2\frac{1}{2}"),
		("<mn>2</mn><mn>&frac12;</mn>", r"2\frac{1}{2}"),
		("<mtext>¼</mtext>", r"\frac{1}{4}"),
		("<mi>N₂O</mi>", "N_2O"),
		("<mi mathvariant=\"bold\"> u² </mi>", r"\mathbf{u}^2"),
		("<msup><mi>x</mi><mo>²</mo></msup>", "x^2"),
		("<msup><mi>x</mi><mrow><mo>⁻</mo><mn>1</mn></mrow></msup>", "x^{-1}"),
		("<msub><mi>x</mi><mn>1</mn></msub><mo>²</mo>", "x_1^2"),
		("<mi>x</mi><mo>⁻</mo><mo>ⁿ</mo><mo>₀</mo><mo>₊</mo><mo>ₖ</mo>", "x_{0+k}^{-n}"),
		("<msup><mi>x</mi><mrow><mo>⁻</mo><mo>¹</mo></mrow></msup>", "x^{-1}"),
		("<mfrac><mn>1</mn><mi>r²</mi></mfrac>", r"\frac{1}{r^2}"),
		("<mo>(</mo><mi>x</mi><mo>)</mo><mo>²</mo>", "(x)^2"),
	] {
		let text = format!("<math>{mathml}</math>");
		let parsed = parse(&text, MathMl, &options);
		assert!(parsed.tree().same_structure(parse(latex, Latex, &options).tree()), "{mathml}: {}", parsed.tree());
		assert_eq!(parsed.diagnostics, [], "{mathml}");
		check_everything(&text, MathMl, &options);
	}
}

/// A large sign that is pasted has its limits where the one with a name has them: over and under all but the integrals.
#[test]
fn limits_of_pasted_large_operators() {
	let options = Options::default();
	for (sign, latex, asciimath) in [
		("∑", r"\sum", "sum"),
		("∏", r"\prod", "prod"),
		("⋃", r"\bigcup", "uuu"),
		("⋂", r"\bigcap", "nnn"),
		("⋁", r"\bigvee", "vvv"),
		("⋀", r"\bigwedge", "^^^"),
		("∫", r"\int", "int"),
		("∮", r"\oint", "oint"),
	] {
		for rest in ["_{j=0}^m c_j", "_j c_j", "^m c", "₀ᵐ c", " c", r"\limits_0^m c", r"\nolimits_0^m c"] {
			let (pasted, named) = (format!("{sign}{rest}"), format!("{latex}{rest}"));
			let (parsed, print) = (parse(&pasted, Latex, &options), parse(&named, Latex, &options));
			assert!(parsed.tree().same_structure(print.tree()), "{pasted}: {}", parsed.tree());
			for braille in [Nemeth, Ueb] {
				let expected = translate(&named, Latex, braille, &options);
				assert_eq!(translate(&pasted, Latex, braille, &options).text(), expected.text(), "{pasted}");
			}
			check_everything(&pasted, Latex, &options);
		}
		for rest in ["_(j=0)^m c_j", "_j c_j", "^m c", "₀ᵐ c", " c", "_0^m c/2"] {
			let (pasted, named) = (format!("{sign}{rest}"), format!("{asciimath}{rest}"));
			let parsed = parse(&pasted, Notation::AsciiMath, &options);
			let print = parse(&named, Notation::AsciiMath, &options);
			assert!(parsed.tree().same_structure(print.tree()), "{pasted}: {}", parsed.tree());
			check_everything(&pasted, Notation::AsciiMath, &options);
		}
	}
}

/// A unit in a text with an exponent that is a character, as `\text{m²}` is, was left out of the braille whole. It is the unit with a superscript, and a dot between units is a sign of its own. A chemical formula in a text is letters, as in `\mathrm`. This is so in every notation with text.
#[test]
fn units_and_formulas_in_a_text() {
	let options = Options::default();
	for (text, latex) in [
		("m²", r"\text{m}^2"),
		("cm³", r"\text{cm}^3"),
		("s⁻¹", r"\text{s}^{-1}"),
		("m²/s", r"\text{m}^2/\text{s}"),
		("W/m²", r"\text{W}/\text{m}^2"),
		("N·m", r"\text{N}\cdot\text{m}"),
		("mol·L⁻¹·s⁻¹", r"\text{mol}\cdot\text{L}^{-1}\cdot\text{s}^{-1}"),
		("Pa²", r"\text{Pa}^2"),
		("H₂O", r"\mathrm{H_2O}"),
		("NH₄⁺", r"\mathrm{NH_4^+}"),
		("Mg²⁺", r"\mathrm{Mg^{2+}}"),
		("C₂H₅OH", r"\mathrm{C_2H_5OH}"),
	] {
		let print = parse(latex, Latex, &options);
		for (input, notation) in [
			(format!(r"\text{{{text}}}"), Latex),
			(format!("\"{text}\""), AsciiMath),
			(format!("\"{text}\""), Notation::UnicodeMath),
			(format!("<math><mtext>{text}</mtext></math>"), MathMl),
			(format!("<math><mtext> {} </mtext></math>", text.replace('²', "&sup2;")), MathMl),
			(format!("<m:oMath><m:r><m:rPr><m:nor/></m:rPr><m:t>{text}</m:t></m:r></m:oMath>"), Omml),
		] {
			let parsed = parse(&input, notation, &options);
			assert!(parsed.tree().same_structure(print.tree()), "{notation}: {input} gave {}", parsed.tree());
			for braille in [Nemeth, Ueb] {
				let expected = translate(latex, Latex, braille, &options);
				assert_eq!(translate(&input, notation, braille, &options).text(), expected.text(), "{input}");
			}
			check_everything(&input, notation, &options);
		}
	}
	// Scripts after the text go with those in it, if there is room.
	for (input, latex) in [
		(r"\text{x₁}^2", r"\text{x}_1^2"),
		(r"\text{m/s²}_0", r"\text{m}/\text{s}_0^2"),
		(r"\text{m²}^3", r"{\text{m}^2}^3"),
		(r"\text{m²}'", r"{\text{m}^2}'"),
	] {
		let parsed = parse(input, Latex, &options);
		assert!(parsed.tree().same_structure(parse(latex, Latex, &options).tree()), "{input}: {}", parsed.tree());
		check_everything(input, Latex, &options);
	}
	// What is not a unit or a formula keeps its characters.
	for text in ["a½ cup", "²H", "m²!", "m²s", "x²²₁³"] {
		let input = format!(r"\text{{{text}}}");
		let parsed = parse(&input, Latex, &options);
		let kept = matches!(parsed.tree().row_items().unwrap(), [mathbridge::Node { kind: NodeKind::Text(kept), .. }] if kept == text);
		assert!(kept, "{text}: {}", parsed.tree());
		check_everything(&input, Latex, &options);
	}
}

/// A numeral among the words of a text was left out of the braille, with all of the text. It is a numeral, as it is outside of the text, with the spaces that print has. This is so in every notation with text.
#[test]
fn numerals_in_a_text() {
	let options = Options::default();
	for (text, latex) in [
		("for 6 weeks", r"\text{for }6\text{ weeks}"),
		("Part 7: measure", r"\text{Part }7:\text{ measure}"),
		("rows 4, 6, and 9", r"\text{rows }4,6,\text{ and }9"),
		("see page 38.", r"\text{see page }38{.}"),
		("about 2,750.5 tons", r"\text{about }2{,}750.5\text{ tons}"),
		("½ spoon", r"\frac{1}{2}\text{ spoon}"),
		("3½ spoons", r"3\frac{1}{2}\text{ spoons}"),
		("3 ½ spoons", r"3\frac{1}{2}\text{ spoons}"),
		("3/8 spoon", r"3/8\text{ spoon}"),
		("over 10⁷ stars", r"\text{over }10^7\text{ stars}"),
		("lawn of 85 m² of it", r"\text{lawn of }85\text{ m}^2\text{ of it}"),
		("at 70 km/h there", r"\text{at }70\text{ km}/\text{h there}"),
		("boil 3 H₂O now", r"\text{boil }3\mathrm{H_2O}\text{ now}"),
		("47", "47"),
	] {
		let print = parse(latex, Latex, &options);
		for (input, notation) in [
			(format!(r"\text{{{text}}}"), Latex),
			(format!("\"{text}\""), AsciiMath),
			(format!("\"{text}\""), Notation::UnicodeMath),
			(format!("<math><mtext>{text}</mtext></math>"), MathMl),
			(format!("<math><mtext>&#xA0;{}&nbsp;</mtext></math>", text.replace(' ', "&nbsp; ")), MathMl),
			(format!("<m:oMath><m:r><m:rPr><m:nor/></m:rPr><m:t>{text}</m:t></m:r></m:oMath>"), Omml),
		] {
			let parsed = parse(&input, notation, &options);
			assert!(parsed.tree().same_structure(print.tree()), "{notation}: {input} gave {}", parsed.tree());
			for braille in [Nemeth, Ueb] {
				let translated = translate(&input, notation, braille, &options);
				assert_eq!(translated.text(), translate(latex, Latex, braille, &options).text(), "{input}");
				assert!(
					translated.rendered().diagnostics.iter().all(|d| d.class() != DiagnosticClass::Unsupported),
					"{braille}: {input}"
				);
			}
			check_everything(&input, notation, &options);
		}
	}
	for (text, nemeth, ueb) in
		[("for 6 weeks", "for #6 weeks", "= #f weeks"), ("Part 7: measure", ",part #7_3 measure", ";;,part #g3 m1sure")]
	{
		let input = format!(r"\text{{{text}}}");
		assert_eq!(translate(&input, Latex, Nemeth, &ascii()).text(), nemeth);
		assert_eq!(translate(&input, Latex, Ueb, &ascii()).text(), ueb);
	}
	// Print keeps the space after the mark.
	assert_eq!(translate(r"\text{Part 7: measure}", Latex, AsciiMath, &options).text(), "\"Part \"7\":\"\" measure\"");
	// What would run together with a numeral beside it, and digits in a word, are kept as they are.
	for text in [
		"4rd",
		"version5",
		"A4 B5",
		"log2",
		"5-",
		"2nd-hand",
		"2 3",
		"6: 7",
		"5 - 9 weeks",
		"2 (3)",
		"(4 of 6",
		"the °C",
	] {
		let input = format!(r"\text{{{text}}}");
		let parsed = parse(&input, Latex, &options);
		let kept = matches!(parsed.tree().row_items().unwrap(), [mathbridge::Node { kind: NodeKind::Text(kept), .. }] if kept == text);
		assert!(kept, "{text}: {}", parsed.tree());
		check_everything(&input, Latex, &options);
	}
	for input in [r"\text{Part 7 }x", r"4\text{ 6 weeks}", r".\text{ 6 weeks}", r"\text{Part 7 }(x)"] {
		let parsed = parse(input, Latex, &options);
		assert_eq!(translate(input, Latex, Latex, &options).text(), input);
		assert!(!parsed.tree().to_string().contains(r#"(text "Part")"#), "{input}: {}", parsed.tree());
		check_everything(input, Latex, &options);
	}
}

/// A numeral that is one word with letters, as in `\text{6th}`, `\text{5-week}`, and `\text{level-4}`, was left out of the braille with all of the text, and a space came between the two in `6\text{th}`. UEB has no contractions between a digit and the next space or hyphen (RUEB 6.5.3, 6.5.4). Nemeth has the numeric indicator after the hyphen that follows a word (Rule 3.3.9).
#[test]
fn numerals_joined_to_letters() {
	for (text, latex, nemeth, ueb) in [
		("6th", r"6\text{th}", "#6th", "#fth"),
		("31st", r"31\text{st}", "#31st", "#cast"),
		("112th", r"112\text{th}", "#112th", "#aabth"),
		("the 2nd of 5", r"\text{the }2\text{nd of }5", "the #2nd of #5", "! #bnd ( #e"),
		("5-day", r"5\text{-day}", "#5-day", "#e-\"d"),
		("6-foot wall", r"6\text{-foot wall}", "#6-foot wall", "#f-foot wall"),
		("level-4 lab", r"\text{level-}4\text{ lab}", "level-#4 lab", "level-#d lab"),
		("2-to-1", r"2\text{-to-}1", "#2-to-#1", "#b-to-#a"),
	] {
		let print = parse(latex, Latex, &ascii());
		for (input, notation) in [
			(format!(r"\text{{{text}}}"), Latex),
			(format!("\"{text}\""), AsciiMath),
			(format!("\"{text}\""), Notation::UnicodeMath),
			(format!("<math><mtext>{text}</mtext></math>"), MathMl),
			(format!("<m:oMath><m:r><m:rPr><m:nor/></m:rPr><m:t>{text}</m:t></m:r></m:oMath>"), Omml),
		] {
			let parsed = parse(&input, notation, &ascii());
			assert!(parsed.tree().same_structure(print.tree()), "{notation}: {input} gave {}", parsed.tree());
			check_everything(&input, notation, &ascii());
		}
		assert_eq!(translate(latex, Latex, Latex, &ascii()).text(), latex);
		for (notation, braille) in [(Nemeth, nemeth), (Ueb, ueb)] {
			assert_eq!(translate(latex, Latex, notation, &ascii()).text(), braille, "{notation}: {latex}");
			let read = parse(braille, notation, &ascii());
			assert!(read.tree().same_structure(print.tree()), "{notation}: {braille} gave {}", read.tree());
		}
	}
	// The hyphen of a word in a fraction does not make the indicator after it close the fraction.
	let fraction = translate(r"\frac{\text{level-4}}{x}", Latex, Nemeth, &ascii());
	assert_eq!(fraction.text(), "?level-#4/x#");
	check_everything(r"\frac{\text{level-4}}{x}", Latex, &ascii());
	// Without the indicator it is a minus sign, and so is the sign that UEB has for one.
	for (braille, notation) in [("level-4", Nemeth), ("level\"-#d", Ueb)] {
		let tree = parse(braille, notation, &ascii()).tree().to_string();
		assert_eq!(tree, "(row (text \"level\") (op \"−\") (num \"4\"))", "{notation}: {braille}");
	}
	// An ending that is not that of the numeral is letters, and so is one after a letter's numeral.
	for (braille, notation) in [("#6nd", Nemeth), ("#fnd", Ueb), ("x\"6th", Nemeth), ("x#fth", Ueb)] {
		let tree = parse(braille, notation, &ascii()).tree().to_string();
		assert!(!tree.contains("text"), "{notation}: {braille} gave {tree}");
	}
	// The product 6th is the same braille as the ordinal, and that is said.
	for notation in [Nemeth, Ueb] {
		assert!(!translate("6th", Latex, notation, &ascii()).is_clean());
	}
}

/// Two numerals with a hyphen between them, as in `\text{pages 14-26}`, were left out of the braille with all of the text. The hyphen is a sign of its own, as a dash is. In UEB it is not the minus sign, and in Nemeth it is the same (Example 3-63 has no numeric indicator after it).
#[test]
fn numerals_with_a_hyphen_between_them() {
	for (text, latex, nemeth, ueb) in [
		("rows 14-26", r"\text{rows }14\text{-}26", "rows #14-26", ";;rows #ad-#bf"),
		("3-7 days", r"3\text{-}7\text{ days}", "#3-7 days", "#c-#g \"ds"),
		("rate 40%-60%", r"\text{rate }40\%\text{-}60\%", "rate #40@0-60@0", "rate #dj.0-#fj.0"),
		("rate $4-$6", r"\text{rate }\$4\text{-}\$6", "rate @s4-@s6", "rate @s#d-@s#f"),
		("4-5-6 rule", r"4\text{-}5\text{-}6\text{ rule}", "#4-5-6 rule", "#d-#e-#f rule"),
	] {
		let print = parse(latex, Latex, &ascii());
		let escaped = text.replace('%', r"\%").replace('$', r"\$");
		for (input, notation) in [
			(format!(r"\text{{{escaped}}}"), Latex),
			(format!("\"{text}\""), AsciiMath),
			(format!("\"{text}\""), Notation::UnicodeMath),
			(format!("<math><mtext>{text}</mtext></math>"), MathMl),
			(format!("<m:oMath><m:r><m:rPr><m:nor/></m:rPr><m:t>{text}</m:t></m:r></m:oMath>"), Omml),
		] {
			let parsed = parse(&input, notation, &ascii());
			assert!(parsed.tree().same_structure(print.tree()), "{notation}: {input} gave {}", parsed.tree());
			check_everything(&input, notation, &ascii());
		}
		// Every print notation keeps it apart from a minus sign.
		for notation in [Latex, AsciiMath, MathMl, Omml, Notation::UnicodeMath] {
			let written = translate(latex, Latex, notation, &ascii());
			let read = parse(written.text(), notation, &ascii());
			assert!(read.tree().same_structure(print.tree()), "{notation}: {} gave {}", written.text(), read.tree());
		}
		assert_eq!(translate(latex, Latex, Nemeth, &ascii()).text(), nemeth, "{latex}");
		let written = translate(latex, Latex, Ueb, &ascii());
		assert_eq!(written.text(), ueb, "{latex}");
		let read = parse(ueb, Ueb, &ascii());
		assert!(read.tree().same_structure(print.tree()), "{ueb} gave {}", read.tree());
	}
	// With no words, a hyphen may be a minus sign (GTM 3.3), and with a sign after it, it is no range.
	for ueb in ["#g-#c", "#g-#c \"7 #d"] {
		let read = parse(ueb, Ueb, &ascii());
		assert!(read.tree().to_string().contains("(op \"−\")"), "{ueb}: {}", read.tree());
		assert!(read.has(DiagnosticClass::Ambiguous));
	}
	// The minus sign of UEB is one next to words too.
	let read = parse("rows #ad\"-#bf", Ueb, &ascii());
	assert!(read.tree().to_string().contains("(op \"−\")"), "{}", read.tree());
	// It is not lost between letters either.
	assert_eq!(translate(r"a\text{-}b", Latex, Nemeth, &ascii()).text(), "a-b");
	check_everything(r"a\text{-}b", Latex, &ascii());
}

/// Brackets and a degree sign in a text, as in `\text{(4 of 6)}` and `\text{15° north}`, were left out of the braille with all of the text. They are the same as outside of it.
#[test]
fn brackets_and_degrees_in_a_text() {
	for (text, latex, nemeth, ueb) in [
		("(4 of 6)", r"(4\text{ of }6)", "(4 of #6)", "\"<#d ( #f\">"),
		("rate (per hour).", r"\text{rate }(\text{per hour}).", "rate (per hour)_4", "rate \"<p] h\\r\">4"),
		("level [4]", r"\text{level }[4]", "level @(4@)", "level .<#d.>"),
		("15° left", r"15^{\circ}\text{ left}", "#15^.* left", "#ae^j left"),
		("at 15°C.", r"\text{at }15^{\circ}C.", "at #15^.*\",c_4", "at #ae^j,c4"),
		("(15 °F)", r"(15^{\circ}F)", "(15^.*\",f)", "\"<#ae^j,f\">"),
		("turn 15°-25°", r"\text{turn }15^{\circ}\text{-}25^{\circ}", "turn #15^.*\"-25^.*", "turn #ae^j-#be^j"),
	] {
		let print = parse(latex, Latex, &ascii());
		for (input, notation) in [
			(format!(r"\text{{{text}}}"), Latex),
			(format!("\"{text}\""), AsciiMath),
			(format!("\"{text}\""), Notation::UnicodeMath),
			(format!("<math><mtext>{text}</mtext></math>"), MathMl),
			(format!("<m:oMath><m:r><m:rPr><m:nor/></m:rPr><m:t>{text}</m:t></m:r></m:oMath>"), Omml),
		] {
			let parsed = parse(&input, notation, &ascii());
			assert!(parsed.tree().same_structure(print.tree()), "{notation}: {input} gave {}", parsed.tree());
			check_everything(&input, notation, &ascii());
		}
		assert_eq!(translate(latex, Latex, Nemeth, &ascii()).text(), nemeth, "{latex}");
		assert_eq!(translate(latex, Latex, Ueb, &ascii()).text(), ueb, "{latex}");
	}
	// The two brackets can be in different texts, and one with no other leaves its own text whole.
	for (latex, tree) in [
		(r"\text{(so }x\text{)}", r#"(row (group "(" (row (text "so") (id "x")) ")"))"#),
		(
			r"\text{[(so }x\text{)] or}",
			r#"(row (group "[" (row (group "(" (row (text "so") (id "x")) ")")) "]") (text "or"))"#,
		),
		(r"\text{(so }x\text{] (4)}", r#"(row (text "(so") (id "x") (text "] (4)"))"#),
		(r"\text{(so }x,\text{(4)}", r#"(row (text "(so") (id "x") (op ",") (group "(" (row (num "4")) ")"))"#),
		(r"\text{(4 m)}^2", r#"(row (scripts (text "(4 m)") (sup (row (num "2")))))"#),
	] {
		assert_eq!(parse(latex, Latex, &ascii()).tree().to_string(), tree, "{latex}");
		check_everything(latex, Latex, &ascii());
	}
	// `(mod 7)` is what `\pmod` gives, also after a letter.
	for (text, latex) in
		[(r"a\equiv b\text{ (mod 7)}", r"a\equiv b\pmod{7}"), (r"a\equiv b\text{ (mod n)}", r"a\equiv b\pmod{n}")]
	{
		assert_eq!(translate(text, Latex, Latex, &ascii()).text(), latex);
		check_everything(text, Latex, &ascii());
	}
}

/// Words in brackets after an operand stay in the text, since `x(\text{if so})` would be a product, and the braille has the brackets and the spaces around them. So do brackets inside a word.
#[test]
fn brackets_that_stay_in_a_text() {
	for (latex, nemeth, ueb) in [
		(r"x\text{ (if larger)}", ";x (if larger)", ";x \"<if ;;larger\">"),
		(r"x\text{ (if larger) and }y", ";x (if larger) and ;y", ";;;x \"<if larger\"> and y;'"),
		(r"\text{result(s)}", "result(s)", "result\"<s\">"),
		(r"\text{a) result}", "a) result", "a\"> result"),
	] {
		let parsed = parse(latex, Latex, &ascii());
		assert_eq!(translate(latex, Latex, Latex, &ascii()).text(), latex);
		assert!(!parsed.tree().to_string().contains("(group"), "{latex}: {}", parsed.tree());
		assert_eq!(translate(latex, Latex, Nemeth, &ascii()).text(), nemeth, "{latex}");
		assert_eq!(translate(latex, Latex, Ueb, &ascii()).text(), ueb, "{latex}");
		check_everything(latex, Latex, &ascii());
	}
	// A mark before a bracket, wherever it is in the text.
	for latex in [r"\text{so ,(a}", r"\text{so .(a}", r"\text{,(so,;)., -(b)' ?[}", r"\text{(.a) ((}"] {
		check_everything(latex, Latex, &ascii());
	}
}

/// Letters and digits side by side, as in `\text{x7}` and `\text{35yr}`, were left out of the braille with all of the text. A short name is letters and numerals (Nemeth Rule 24.1.b), and letters after a numeral are its unit, which has a space before it in Nemeth (Example 10-39).
#[test]
fn letters_and_digits_side_by_side() {
	for (text, latex, nemeth, ueb) in [
		("key x7", r"\text{key }x7", "key x\"7", "key x#g"),
		("N2O and B6.", r"N2O\text{ and }B6{.}", ",n\"2,o and ,b\"6_4", ",n#b,o & ,b#f4"),
		("7x9 grid", r"7x9\text{ grid}", "#7x\"9 grid", "#gx#i grid"),
		("the 1870s", r"\text{the }1870s", "the #1870s", "! #ahgjs"),
		("35yr", r"35\text{ yr}", "#35 yr", "#ce ;yr"),
		("at 45km/h", r"\text{at }45\text{ km}/\text{h}", "at #45 km_/;h", "at #de km_/h"),
		("7m²", r"7\text{ m}^2", "#7 ;m^2", "#g m;9#b"),
	] {
		let print = parse(latex, Latex, &ascii());
		for (input, notation) in [
			(format!(r"\text{{{text}}}"), Latex),
			(format!("\"{text}\""), AsciiMath),
			(format!("\"{text}\""), Notation::UnicodeMath),
			(format!("<math><mtext>{text}</mtext></math>"), MathMl),
			(format!("<m:oMath><m:r><m:rPr><m:nor/></m:rPr><m:t>{text}</m:t></m:r></m:oMath>"), Omml),
		] {
			let parsed = parse(&input, notation, &ascii());
			assert!(parsed.tree().same_structure(print.tree()), "{notation}: {input} gave {}", parsed.tree());
			check_everything(&input, notation, &ascii());
		}
		assert_eq!(translate(latex, Latex, Nemeth, &ascii()).text(), nemeth, "{latex}");
		assert_eq!(translate(latex, Latex, Ueb, &ascii()).text(), ueb, "{latex}");
	}
}

/// A text with a numeral in it that would run into something, or be something else, outside of the text is kept as it is, and is written in braille all the same, with its spaces.
#[test]
fn numerals_that_stay_in_a_text() {
	for (latex, nemeth, ueb) in [
		(r"\text{version5}", "version\"5", ";;version#e"),
		(r"\text{A4 B5}", ",a\"4 ,b\"5", ",a#d ,b#e"),
		(r"\text{Part 7 }x", ",part #7 ;x", ";;,part #g ;x"),
		(r"x\text{ (6 cm)}", ";x (6 cm)", ";x \"<#f cm\">"),
		(r"x\text{ (6cm)}", ";x (6 cm)", ";x \"<#f;cm\">"),
		(r"\text{7 (8)}", "#7 (8)", "#g \"<#h\">"),
		(r"\text{7 8}", "#7 #8", "#g #h"),
		(r"\text{pages 1,400-}", "pages #1,400-", "pages #a1djj-"),
	] {
		assert_eq!(translate(latex, Latex, Latex, &ascii()).text(), latex);
		assert_eq!(translate(latex, Latex, Nemeth, &ascii()).text(), nemeth, "{latex}");
		assert_eq!(translate(latex, Latex, Ueb, &ascii()).text(), ueb, "{latex}");
		check_everything(latex, Latex, &ascii());
	}
}

/// Signs in a text, as in `\text{if x = 7}` and `\text{-7 degrees}`, were left out of the braille with all of the text. They are the signs they are outside of it, and a letter next to one is a letter.
#[test]
fn signs_in_a_text() {
	for (text, latex, nemeth, ueb) in [
		("if x = 7", r"\text{if }x=7", "if x .k #7", "if ;x \"7 #g"),
		("-7 degrees", r"-7\text{ degrees}", "-#7 degrees", "\"-#g degrees"),
		("n=7, m=-8.", r"n=7,m=-8{.}", "n .k #7, m .k -#8_4", ";n \"7 #g1 ;m \"7 \"-#h4"),
		(
			"Gain = Sales - Costs",
			r"\text{Gain}=\text{Sales}-\text{Costs}",
			",gain .k ,sales-,costs",
			";;,gain \"7 ;;,sales\"-,costs",
		),
		("pay = tips / hours", r"\text{pay}=\text{tips}/\text{hours}", "pay .k tips_/hours", "pay \"7 tips_/h\\rs"),
		("7 × 8 cm", r"7\times8\text{ cm}", "#7@*8 cm", "#g\"8#h cm"),
		("y² ≥ 7", r"y^2\ge7", "y^2 .1: #7", "y;9#b _@> #g"),
	] {
		let print = parse(latex, Latex, &ascii());
		for (input, notation) in [
			(format!(r"\text{{{text}}}"), Latex),
			(format!("\"{text}\""), AsciiMath),
			(format!("\"{text}\""), Notation::UnicodeMath),
			(format!("<math><mtext>{text}</mtext></math>"), MathMl),
			(format!("<m:oMath><m:r><m:rPr><m:nor/></m:rPr><m:t>{text}</m:t></m:r></m:oMath>"), Omml),
		] {
			let parsed = parse(&input, notation, &ascii());
			assert!(parsed.tree().same_structure(print.tree()), "{notation}: {input} gave {}", parsed.tree());
			check_everything(&input, notation, &ascii());
		}
		assert_eq!(translate(latex, Latex, Nemeth, &ascii()).text(), nemeth, "{latex}");
		assert_eq!(translate(latex, Latex, Ueb, &ascii()).text(), ueb, "{latex}");
	}
}

/// Braille has no space before a sign of operation, so a text such as `at -7 cm` is kept whole, and is written with the spaces it has.
#[test]
fn signs_that_stay_in_a_text() {
	for (latex, nemeth, ueb) in [
		(r"\text{at -7 cm}", "at -#7 cm", "at \"-#g cm"),
		(r"\text{at -7°C}", "at -#7^.*\",c", "at \"-#g^j,c"),
		(r"x\text{ -7 of them}", ";x -#7 of them", ";x \"-#g ( ;;them"),
		(r"\text{7 - 8 cm}", "#7 - #8 cm", "#g - #h cm"),
		(r"\text{16+ cm}", "#16+ cm", "#af\"6 cm"),
		// Example 4-24 writes a time of day so.
		(r"\text{at 7:45}", "at #7_3#45", "at #g3#de"),
	] {
		assert_eq!(translate(latex, Latex, Latex, &ascii()).text(), latex);
		assert_eq!(translate(latex, Latex, Nemeth, &ascii()).text(), nemeth, "{latex}");
		assert_eq!(translate(latex, Latex, Ueb, &ascii()).text(), ueb, "{latex}");
		check_everything(latex, Latex, &ascii());
	}
	// A degree sign was taken for the ring of an operation, which has no space after it.
	assert_eq!(translate(r"75^\circ\text{ angle}", Latex, Nemeth, &ascii()).text(), "#75^.* angle");
}

/// The subscript indicator and a numeral that begins with 2, after a word in the subscript, were read as a proportion sign, which is the same cells. That has a space after it, and then what it relates.
#[test]
fn a_two_after_a_word_in_a_subscript() {
	for (latex, nemeth) in [
		(r"x_{\text{week }2}", "x;week ;2"),
		(r"x_{\text{week }2}+1", "x;week ;2\"+1"),
		(r"x_{\text{week }2}=7", "x;week ;2 .k #7"),
		(r"x_{\text{week }2}\text{ was}", "x;week ;2 was"),
		(r"\frac{x_{\text{week }2}}{7}", "?x;week ;2\"/7#"),
		(r"x_{y_{\text{week }2}}", "x;y;;week ;;2"),
		(r"x_{y^2\text{ week }2}", "x;y;^2 ;week ;2"),
		(r"x_{y^2\text{ week }7}", "x;y;^2 ;week ;7"),
		// These are proportion signs.
		(r"x_{\text{week}}::2", "x;week ;2 #2"),
		(r"x_{\text{week}}::b", "x;week ;2 b"),
		(r"a:x_{\text{week}}::2:7", "a \"1 x;week ;2 #2 \"1 #7"),
		(r"a:x_{\text{week }2}::2:7", "a \"1 x;week ;2 ;2 #2 \"1 #7"),
	] {
		let print = parse(latex, Latex, &ascii());
		assert_eq!(translate(latex, Latex, Nemeth, &ascii()).text(), nemeth, "{latex}");
		let back = parse(nemeth, Nemeth, &ascii());
		assert!(back.tree().same_structure(print.tree()), "{nemeth} gave {}", back.tree());
		check_everything(latex, Latex, &ascii());
		check_everything(nemeth, Nemeth, &ascii());
	}
	// Either could be meant here.
	let back = parse("x;week ;2 was", Nemeth, &ascii());
	assert!(
		back.diagnostics.iter().any(|d| d.alternatives.contains(&"a proportion sign".into())),
		"{:?}",
		back.diagnostics
	);
}

/// Letters that end in a function name are letters and the name where there is something for it to apply to, and where what is left does not look like part of a word.
#[test]
fn letters_before_a_function_name_are_not_a_word() {
	for (nemeth, latex) in [
		("cousin x", r"cou\sin x"),
		("cousin #2", r"cou\sin2"),
		("cousin^2 x", r"cou\sin^2x"),
		("cousin (x)", r"cou\sin(x)"),
		("cousin ?x/7#", r"cou\sin\frac{x}{7}"),
		("cousin ab", r"cou\sin ab"),
		("absin", r"ab\sin"),
		("resin", r"re\sin"),
	] {
		let print = parse(latex, Latex, &ascii());
		let back = parse(nemeth, Nemeth, &ascii());
		assert!(back.tree().same_structure(print.tree()), "{nemeth} gave {}", back.tree());
		check_everything(nemeth, Nemeth, &ascii());
	}
	// Rule 6.4.2: a letter that a function name applies to has no indicator, so this is a word.
	let back = parse("cousin ;x", Nemeth, &ascii());
	assert_eq!(back.tree().to_string(), r#"(row (text "cousin") (id "x"))"#);
	assert!(back.diagnostics.is_empty(), "{:?}", back.diagnostics);
}

/// Brackets in two texts became one group in a row of its own, where what a script or a bar is on is never a row of one thing. Found by the property tests.
#[test]
fn brackets_in_two_texts_under_a_bar() {
	let text = |s: &str| format!(r#"<m:r><m:rPr><m:nor/></m:rPr><m:t xml:space="preserve">{s}</m:t></m:r>"#);
	let word = format!(
		r#"<m:oMath><m:bar><m:barPr><m:pos m:val="bot"/></m:barPr><m:e>{}<m:r><m:t>x</m:t></m:r>{}</m:e></m:bar></m:oMath>"#,
		text("("),
		text(")"),
	);
	for (input, notation, same) in [
		(r"\underline{\text{(}x\text{)}}", Latex, r"\underline{(x)}"),
		(r"{\text{(}x\text{)}}^2", Latex, r"{(x)}^2"),
		(r"\overline{\text{ (}x\text{) }}+1", Latex, r"\overline{(x)}+1"),
		(&word, Omml, r"\underline{(x)}"),
	] {
		let parsed = parse(input, notation, &ascii());
		assert!(parsed.tree().same_structure(parse(same, Latex, &ascii()).tree()), "{input} gave {}", parsed.tree());
		check_everything(input, notation, &ascii());
	}
}

/// A script on a text that ends in an opening bracket, which is a text of its own then, was a panic. Found by the property tests.
#[test]
fn scripts_on_texts_that_end_in_brackets() {
	for first in ["(", "a (", "(a", "(a)", "((", "[", ")", "7 (", "= ("] {
		for script in ["", r"^\circ", "^2", "_2", "_a^2"] {
			for last in [")", "a)", ") a", "))", "]", "(", ""] {
				let latex = format!(r"\text{{{first}}}{script}\text{{{last}}}{script}");
				check_everything(&latex, Latex, &ascii());
				check_everything(&format!(r"\underline{{{latex}}}"), Latex, &ascii());
			}
		}
	}
	check_everything("(<mo>°</mo>)", MathMl, &ascii());
}

/// A dot under an equals sign and then one over it are one sign, `≑`, and the first of them was left on a node that was gone. Found by the property tests.
#[test]
fn marks_that_make_one_sign_in_either_order() {
	for (input, notation) in [
		("\"7,^4^4", Ueb),
		("\"7^4,^4", Ueb),
		("x \"7,^4^4 #7", Ueb),
		(r"\overset{\cdot}{\underset{\cdot}{=}}", Latex),
		(r"\underset{\cdot}{\overset{\cdot}{=}}", Latex),
		("underset(.)(overset(.)(=))", AsciiMath),
		("=\u{323}\u{307}", Notation::UnicodeMath),
		("=┬˙┴˙", Notation::UnicodeMath),
	] {
		check_everything(input, notation, &ascii());
	}
	assert_eq!(parse("\"7,^4^4", Ueb, &ascii()).tree().to_string(), r#"(row (op "≑"))"#);
}

/// A span that ends before it begins covers nothing, and said that it was not empty.
#[test]
fn a_span_the_wrong_way_round_is_empty() {
	let mut span = mathbridge::Span::empty(5);
	span.end = 3;
	assert!(span.is_empty());
	assert_eq!(span.len(), 0);
}

/// A message names what was written as it was written: a backslash is not doubled, and what cannot be seen is named.
#[test]
fn messages_show_what_was_written() {
	let messages = |text: &str, from, to| -> Vec<String> {
		translate(text, from, to, &Options::default()).diagnostics().map(|d| d.message.clone()).collect()
	};
	let found = messages(r"\oiint", Notation::Latex, Notation::Nemeth);
	assert!(found.iter().any(|m| m.starts_with(r#""\oiint" was not understood"#)), "{found:?}");
	let found = messages("\u{200B}", Notation::Latex, Notation::Nemeth);
	assert!(found.iter().any(|m| m.contains(r#""\u{200b}""#)), "{found:?}");
}

/// The index of a radical in UnicodeMath is found however long it is. It was looked for in the first 4,096 characters only.
#[test]
fn a_long_index_of_a_radical() {
	for terms in [2, 3000] {
		let index = vec!["n"; terms].join("+");
		let read = parse(&format!("\u{221A}({index}&x)"), Notation::UnicodeMath, &Options::default());
		let NodeKind::Row(items) = &read.tree().kind else { panic!("the root is a row") };
		assert!(
			matches!(&items[..], [mathbridge::Node { kind: NodeKind::Radical { index: Some(_), .. }, .. }]),
			"{terms} terms"
		);
	}
	// Brackets that have an `&` in others inside them have none of their own.
	let read = parse("\u{221A}(a+(b&c))", Notation::UnicodeMath, &Options::default());
	let NodeKind::Row(items) = &read.tree().kind else { panic!("the root is a row") };
	assert!(matches!(&items[0].kind, NodeKind::Radical { index: None, .. }));
}

/// Word's own namespace is declared where an element or an attribute of it is kept, not where a text says `w:`.
#[test]
fn words_namespace_is_declared_where_it_is_used() {
	let written = |text: &str| translate(text, Notation::Omml, Notation::Omml, &Options::default()).text().to_string();
	let kept = written("<m:oMath><m:borderBox><m:e><m:r><m:t>w:x</m:t></m:r></m:e></m:borderBox></m:oMath>");
	assert!(kept.contains("borderBox") && !kept.contains("xmlns:w"), "{kept}");
	let kept = written("<m:oMath><m:borderBox><m:e><m:r><w:rPr/><m:t>x</m:t></m:r></m:e></m:borderBox></m:oMath>");
	assert!(kept.contains("<w:rPr") && kept.contains("xmlns:w"), "{kept}");
}

/// Units with a slash between them are one text in print, as they were typed. Braille writes the slash as a sign between two units, and the tree has it so. Print was once written in three pieces: `\text{km}/\text{h}`.
#[test]
fn units_with_a_slash_are_one_text_in_print() {
	let options = Options::default();
	let bare = |xml: &str| xml.replace(" xmlns=\"http://www.w3.org/1998/Math/MathML\"", "");
	for latex in [
		r"\text{km/h}",
		r"60\text{ km/h}",
		r"9.8\text{ joule/sec}",
		r"\text{km/h/s}+x",
		r"\text{and/or}",
		r"x\text{ km/h }y",
		r"\frac{\text{km/h}}{\text{sec/m}}",
	] {
		for notation in [Notation::MathMl, Notation::AsciiMath, Notation::Omml, Notation::UnicodeMath] {
			let there = translate(latex, Latex, notation, &options);
			assert!(there.is_clean(), "{latex} in {notation}: {}", there.text());
			let back = translate(there.text(), notation, Latex, &options);
			assert_eq!(back.text(), latex, "through {notation}: {}", there.text());
		}
		assert_eq!(translate(latex, Latex, Latex, &options).text(), latex);
		check_everything(latex, Latex, &ascii());
	}
	let written = |notation| bare(translate(r"5\text{ km/h}", Latex, notation, &options).text());
	assert_eq!(written(MathMl), "<math><mn>5</mn><mtext>\u{A0}km/h</mtext></math>");
	assert_eq!(written(AsciiMath), "5\" km/h\"");
	assert_eq!(written(Notation::UnicodeMath), "5\" km/h\"");
	assert_eq!(translate("#5 km_/;h", Nemeth, Latex, &options).text(), r"5\text{ km/h}");
	// A script on one of them is on that alone, so it is no longer all one text.
	assert_eq!(translate(r"\text{km/h}^2", Latex, Latex, &options).text(), r"\text{km}/\text{h}^2");
	// What has left scripts is an element of its own.
	let left = translate(r"{}_2\text{km/h}", Latex, MathMl, &options);
	assert!(left.text().ends_with("</mmultiscripts><mo>/</mo><mtext>h</mtext></math>"), "{}", left.text());
}

/// Each letter of such a text, and the slash, still has its own place in the braille.
#[test]
fn positions_in_units_with_a_slash() {
	let t = translate(r"\text{km/h}", Latex, Nemeth, &ascii());
	assert_eq!(t.text(), "km_/;h");
	let back = translate("km_/;h", Nemeth, Latex, &ascii());
	assert_eq!(back.text(), r"\text{km/h}");
	for (braille, latex) in [(1, 7), (4, 9)] {
		assert_eq!(back.to_target(braille, Affinity::Before).unwrap().offset, latex, "{braille}");
		assert_eq!(t.to_target(latex, Affinity::Before).unwrap().offset, braille, "{latex}");
	}
}

/// Input that once gave XML that was not well formed, as a conforming parser says: an element of another namespace, attributes without quotation marks or twice over, control characters, and `&` and `<` in text.
#[test]
fn written_xml_is_well_formed() {
	let options = Options::default();
	let cases: &[(&str, Notation)] = &[
		(
			r#"<mml:math xmlns:mml="http://www.w3.org/1998/Math/MathML"><mml:mtable><mml:mtr/></mml:mtable></mml:math>"#,
			MathMl,
		),
		("<math><mtable columnalign=left><mtr/></mtable></math>", MathMl),
		(r#"<math><mtable columnalign="left" columnalign="right"><mtr/></mtable></math>"#, MathMl),
		("<math><mtable><mtr><mtd><mtext>a &amp; b &lt; c</mtext></mtd></mtr></mtable></math>", MathMl),
		("<math><mtext>&#x1;</mtext></math>", MathMl),
		("x\u{1}y", Latex),
		(r"\text{a & b < c}", Latex),
		("<math><mi>x</mi><foo:bar/></math>", MathMl),
		("<math><semantics><mi>x</mi><annotation encoding=\"TeX\">x &lt; 1</annotation></semantics></math>", MathMl),
		("<m:oMath><m:m><m:mr><m:e><m:r><m:t>a&amp;b</m:t></m:r></m:e></m:mr></m:m></m:oMath>", Omml),
		("<m:oMath><w:r><w:t>x</w:t></w:r></m:oMath>", Omml),
	];
	for &(input, from) in cases {
		for to in [MathMl, Omml] {
			let written = translate(input, from, to, &options);
			if let Err(fault) = roxmltree::Document::parse(written.text()) {
				panic!("{input:?} in {to}: {fault}\n{}", written.text());
			}
		}
	}
}

/// A text with a bar over it is divided as one in a row is. Braille once left `km/h` out under a bar, and print wrote `\text{W}/\text{in}` there as one text, which is read as another thing.
#[test]
fn units_under_a_bar() {
	let options = Options::default();
	let nemeth = translate(r"\overline{\text{km/h}}", Latex, Nemeth, &options);
	assert!(nemeth.is_clean(), "{}", nemeth.text());
	assert_eq!(translate(nemeth.text(), Nemeth, Latex, &options).text(), r"\overline{\text{km/h}}");
	for latex in [r"\overline{\text{km/h}}", r"\overline{\text{W}/\text{in}}+z", r"\hat{\text{5 km}}"] {
		check_everything(latex, Latex, &ascii());
		for notation in [MathMl, Omml, AsciiMath, Notation::UnicodeMath] {
			let there = translate(latex, Latex, notation, &options);
			let back = parse(there.text(), notation, &options);
			assert!(back.tree().same_structure(there.parsed().tree()), "{latex} through {notation}: {}", there.text());
		}
	}
}

/// A misreading of something with parts is said of all of it, and of all that is read in its place. It was said of the first thing that differed: `\text{of}^2` "will be read as "o", where a superscript was meant".
#[test]
fn a_misreading_is_said_of_the_whole() {
	for (latex, said) in [
		(
			r"\text{of}^2",
			"will be read as the letters \"of\", with a superscript on \"f\", where the word \"of\" with a superscript was meant",
		),
		(
			r"\text{in}_3",
			"will be read as the letters \"in\", with a subscript on \"n\", where the word \"in\" with a subscript was meant",
		),
		(r"\hat{\text{ab}}", "will be read as the letters \"ab\", where the word \"ab\" was meant"),
	] {
		for code in [Nemeth, Ueb] {
			let t = translate(latex, Latex, code, &Options::default());
			let found: Vec<&str> = t.diagnostics().map(|d| d.message.as_str()).collect();
			assert!(found.iter().any(|m| m.ends_with(said)), "{latex} in {code}: {found:?}");
		}
	}
}

/// Bold and another typeface together are read as the other one, with a word that the bold was left out, in MathML as in Office Math. MathML read `bold-fraktur` as a plain letter, and said it was not supported.
#[test]
fn bold_and_another_face_are_read_alike() {
	const M: &str = "http://schemas.openxmlformats.org/officeDocument/2006/math";
	let omml = |face: &str, text: &str| {
		format!(
			r#"<m:oMath xmlns:m="{M}"><m:r><m:rPr><m:scr m:val="{face}"/><m:sty m:val="b"/></m:rPr><m:t>{text}</m:t></m:r></m:oMath>"#
		)
	};
	for (variant, face, text, alone) in [
		("bold-fraktur", "fraktur", "g", r#"<math><mi mathvariant="fraktur">g</mi></math>"#),
		("bold-script", "script", "L", r#"<math><mi mathvariant="script">L</mi></math>"#),
		("bold-sans-serif", "sans-serif", "7", r#"<math><mn mathvariant="sans-serif">7</mn></math>"#),
	] {
		let element = if text == "7" { "mn" } else { "mi" };
		let mathml = format!(r#"<math><{element} mathvariant="{variant}">{text}</{element}></math>"#);
		let from_mathml = translate(&mathml, MathMl, Nemeth, &Options::default());
		let from_omml = translate(&omml(face, text), Omml, Nemeth, &Options::default());
		let without_bold = translate(alone, MathMl, Nemeth, &Options::default());
		assert_eq!(from_mathml.text(), without_bold.text(), "{variant}");
		assert_eq!(from_omml.text(), without_bold.text(), "{variant}");
		for t in [&from_mathml, &from_omml] {
			let said: Vec<&str> = t.diagnostics().map(|d| d.message.as_str()).collect();
			assert_eq!(
				said,
				["bold and another typeface together are not supported; the bold was left out"],
				"{variant}"
			);
		}
	}
}

/// Every notation in print reads a point after a numeral alike: a decimal point where something follows it, and at the very end a full stop, which it reports. Where it can, it writes a decimal point at the end so that it is read as one. LaTeX and AsciiMath read `x=5.` with a decimal point, MathML and UEB with a full stop, and Notation::UnicodeMath had a full stop even in `3.+1`, so `x=5.` in LaTeX was said to be misread when written in MathML.
#[test]
fn a_point_after_a_numeral_is_read_alike() {
	let read_as = |text: &str, from: Notation| {
		let t = translate(text, from, Nemeth, &ascii());
		(t.text().to_string(), t.diagnostics().any(|d| d.message == "read as a full stop after a numeral"))
	};
	for (from, end, middle) in [
		(Latex, "y=8.", "8.+y"),
		(AsciiMath, "y=8.", "8.+y"),
		(Notation::UnicodeMath, "y=8.", "8.+y"),
		(MathMl, "<math><mi>y</mi><mo>=</mo><mn>8.</mn></math>", "<math><mn>8.</mn><mo>+</mo><mi>y</mi></math>"),
	] {
		assert_eq!(read_as(end, from), ("y .k #8_4".to_string(), true), "{from}");
		assert_eq!(read_as(middle, from), ("#8.\"+y".to_string(), false), "{from}");
	}
	// Both ways of ending, from Nemeth and back, with nothing said to be misread.
	for braille in ["y .k #8.", "y .k #8_4", "#8.\"+y"] {
		for to in [Latex, AsciiMath, Notation::UnicodeMath] {
			let there = translate(braille, Nemeth, to, &ascii());
			assert!(
				!there.diagnostics().any(|d| d.code == DiagnosticCode::ReadOtherwise),
				"{braille} in {to}: {}",
				there.text()
			);
			assert_eq!(translate(there.text(), to, Nemeth, &ascii()).text(), braille, "{to}: {}", there.text());
		}
		for to in [MathMl, Omml] {
			let there = translate(braille, Nemeth, to, &ascii());
			let misread = there.diagnostics().any(|d| d.code == DiagnosticCode::ReadOtherwise);
			// Neither has a way to write a decimal point at the very end.
			assert_eq!(misread, braille == "y .k #8.", "{braille} in {to}: {}", there.text());
		}
	}
	// LaTeX that ends a sentence with a numeral is written in the others with nothing misread.
	for to in [MathMl, Notation::UnicodeMath, AsciiMath, Omml, Ueb] {
		let t = translate("y=8.", Latex, to, &ascii());
		assert!(!t.diagnostics().any(|d| d.code == DiagnosticCode::ReadOtherwise), "{to}: {}", t.text());
	}
}

/// A numeral that was not understood is written in MathML as XML allows, with U+FFFD for a character that it does not. A NUL in one was written as it was.
#[test]
fn a_numeral_with_a_control_character_is_well_formed_mathml() {
	let t = translate("<mn>\u{0}1</mn>", MathMl, MathMl, &Options::default());
	assert!(!t.text().contains('\u{0}'), "{:?}", t.text());
	assert!(t.text().contains("<mn>\u{FFFD}1</mn>"), "{:?}", t.text());
}

/// MathML and Office Math read primes and degree signs after what they are on by one pass, and so alike. They had a pass each, with other rules for what takes a prime and for a degree sign on its own: MathML put the degree of `x′°` on the prime, and Office Math kept `″` as one sign and put a prime after a subscript in a second superscript.
#[test]
fn primes_and_degrees_are_read_alike_in_mathml_and_office_math() {
	const W: &str = r#"xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math""#;
	let cases = [
		(
			"<mtext>ft</mtext><mo>′</mo>",
			r#"<m:r><m:rPr><m:nor/></m:rPr><m:t>ft</m:t></m:r><m:r><m:t>′</m:t></m:r>"#,
			None,
		),
		("<mo>″</mo>", "<m:r><m:t>″</m:t></m:r>", Some(r#"(row (op "′") (op "′"))"#)),
		("<mi>x</mi><mo>+</mo><mo>′</mo>", "<m:r><m:t>x+′</m:t></m:r>", None),
		("<mo>…</mo><mo>′</mo>", "<m:r><m:t>…′</m:t></m:r>", None),
		(
			"<mo>°</mo><mi>C</mi>",
			r#"<m:r><m:t>°</m:t></m:r><m:r><m:rPr><m:sty m:val="p"/></m:rPr><m:t>C</m:t></m:r>"#,
			Some(r#"(row (scripts (row) (sup (row (op "∘")))) (id "C"))"#),
		),
		(
			"<msub><mi>x</mi><mn>1</mn></msub><mo>′</mo>",
			"<m:sSub><m:e><m:r><m:t>x</m:t></m:r></m:e><m:sub><m:r><m:t>1</m:t></m:r></m:sub></m:sSub><m:r><m:t>′</m:t></m:r>",
			Some(r#"(row (scripts (id "x") (sub (row (num "1"))) (sup (row (op "′")))))"#),
		),
		(
			"<mi>x</mi><mo>′</mo><mo>°</mo>",
			"<m:r><m:t>x′°</m:t></m:r>",
			Some(r#"(row (scripts (scripts (id "x") (sup (row (op "′")))) (sup (row (op "∘")))))"#),
		),
	];
	for (mathml, omml, tree) in cases {
		let from_mathml = parse(&format!("<math>{mathml}</math>"), MathMl, &Options::default()).tree().to_string();
		let from_omml = parse(&format!("<m:oMath {W}>{omml}</m:oMath>"), Omml, &Options::default()).tree().to_string();
		assert_eq!(from_mathml, from_omml, "{mathml}");
		if let Some(tree) = tree {
			assert_eq!(from_mathml, tree, "{mathml}");
		}
	}
}

/// Two capital signs before letters make them a word in capitals in Nemeth and UEB alike, which read them by one function. Before one letter, Nemeth reads a comma and a capital, as its comma is the capital sign (Rule 5.3.2); UEB, whose comma is another cell, reads the capital.
#[test]
fn two_capital_signs_in_nemeth_and_ueb() {
	assert_eq!(translate(",,ab+c", Nemeth, Latex, &ascii()).text(), r"\text{AB}+c");
	assert!(translate(",,a+b", Nemeth, Latex, &ascii()).text().starts_with(",A"));
	assert_eq!(translate(",,a\"6b", Ueb, Latex, &ascii()).text(), "A+b");
}

/// An environment is not read, and is one thing that was not understood, from its `\begin` to its `\end`. The letters of its name and of its cells were read as letters of the expression: a matrix came out in braille as `pmatrixabcdpmatrix`.
#[test]
fn an_environment_is_kept_as_one_thing() {
	use DiagnosticCode::{PartialToken, UnclosedDelimiter, UnexpectedToken, UnmatchedClose, UnsupportedConstruct};
	let cases: &[(&str, &str, &[DiagnosticCode])] = &[
		(r"\begin{pmatrix}a&b\\c&d\end{pmatrix}", "", &[UnsupportedConstruct]),
		(r"x+\begin{array}{cc}a&b\end{array}", "x+", &[UnsupportedConstruct]),
		(r"\begin {align*}x&=1\end {align*}", "", &[UnsupportedConstruct]),
		// One in another, of the same name or not, and an `\end` of another.
		(r"\begin{cases}\begin{cases}a\end{cases}b\end{cases}+x", "+x", &[UnsupportedConstruct]),
		(r"\begin{cases}\begin{matrix}a\end{cases}+x", "+x", &[UnsupportedConstruct]),
		// Braces, and characters that are escaped, are the environment's.
		(r"\begin{cases}\frac{a}{b}\}\\{c}\end{cases}+x", "+x", &[UnsupportedConstruct]),
		(r"\sqrt{\begin{matrix}a\end{matrix}}", ">]", &[UnsupportedConstruct]),
		(r"\left(\begin{matrix}a\end{matrix}\right)", "()", &[UnsupportedConstruct]),
		// Not ended yet: to the end of the braces it is in, of the input, or of the math.
		(r"\begin{pmatrix}a&b", "", &[UnclosedDelimiter, UnsupportedConstruct]),
		(r"\sqrt{\begin{matrix}a}+x", ">]+x", &[UnclosedDelimiter, UnsupportedConstruct]),
		(r"$\begin{matrix}a$", "", &[UnclosedDelimiter, UnsupportedConstruct]),
		(r"$\begin{matrix}a\end{matrix}+x$", "+x", &[UnsupportedConstruct]),
		// The name is not there yet, or not at all.
		(r"\begi", "", &[PartialToken]),
		(r"\begin", "", &[PartialToken]),
		(r"\begin{pma", "", &[PartialToken]),
		(r"\end{pma", "", &[PartialToken]),
		(r"\begin x", "x", &[UnexpectedToken]),
		(r"\end{cases}+x", "+x", &[UnmatchedClose]),
	];
	for &(latex, nemeth, codes) in cases {
		check_everything(latex, Latex, &Options::default());
		let t = translate(latex, Latex, Nemeth, &ascii());
		assert_eq!(t.text(), nemeth, "{latex}");
		let mut found: Vec<DiagnosticCode> = t.parsed().diagnostics.iter().map(|d| d.code).collect();
		found.retain(|code| *code != DiagnosticCode::MissingOperand);
		found.sort_by_key(|code| code.name());
		assert_eq!(found, codes, "{latex}: {:?}", t.parsed().diagnostics);
		// Written in LaTeX, it is as it was, but for what the writer leaves out.
		let bare = |text: &str| {
			[" ", "$", r"\left", r"\right"].iter().fold(text.to_string(), |text, gone| text.replace(gone, ""))
		};
		assert_eq!(bare(translate(latex, Latex, Latex, &ascii()).text()), bare(latex), "{latex}");
	}
}

/// An environment that only sets off a formula is passed over around the whole input, as `$` is. What is in it is read as it would be alone.
#[test]
fn a_formula_can_be_set_off_by_an_environment() {
	for name in ["equation", "equation*", "displaymath", "math"] {
		for inside in
			["x=1", r"\frac{1}{2}", "x=5.", "(x", r"\sqrt{x", r"\alph", "", r"\begin{cases}a\end{cases}", "a|"]
		{
			let spaced = format!("\n{inside}\n");
			let cases = [
				(format!("\\begin{{{name}}}{inside}\\end{{{name}}}"), inside),
				(format!(" \\begin {{{name}}}{spaced}\\end{{{name}}} "), &spaced),
			];
			for (latex, inside) in &cases {
				check_everything(latex, Latex, &Options::default());
				let (whole, alone) = (parse(latex, Latex, &ascii()), parse(inside, Latex, &ascii()));
				assert_eq!(whole.tree().to_string(), alone.tree().to_string(), "{latex}");
				let codes = |p: &mathbridge::Parsed| p.diagnostics.iter().map(|d| d.code).collect::<Vec<_>>();
				assert_eq!(codes(&whole), codes(&alone), "{latex}");
			}
		}
	}
	// Its end is still to come.
	for latex in [r"\begin{equation}x=1", r"\begin{equation}x=1\en", r"\begin{equation}x=1\end{equ"] {
		check_everything(latex, Latex, &Options::default());
		let t = translate(latex, Latex, Nemeth, &ascii());
		assert_eq!(t.text(), "x .k #1", "{latex}");
		assert!(t.parsed().diagnostics.iter().any(|d| d.code == DiagnosticCode::UnclosedDelimiter), "{latex}");
		assert!(t.parsed().has(DiagnosticClass::Incomplete) && !t.parsed().has(DiagnosticClass::Malformed), "{latex}");
	}
	// Two formulas would run together, and so would one and what is around it.
	for latex in
		[r"\begin{math}a\end{math}\begin{math}b\end{math}", r"\begin{math}a\end{math}"].map(|m| format!("{m}+x"))
	{
		let t = translate(&latex, Latex, Nemeth, &ascii());
		assert_eq!(t.text(), "+x", "{latex}");
		assert!(t.parsed().has(DiagnosticClass::Unsupported), "{latex}");
	}
	// The author's environment stays when the braille is edited.
	let mut linked = mathbridge::Linked::new(Nemeth, Latex, ascii());
	linked.set_text(mathbridge::Side::Second, "\\begin{equation}\n  x=1\n\\end{equation}");
	assert_eq!(linked.text(mathbridge::Side::First), "x .k #1");
	assert_eq!(linked.set_text(mathbridge::Side::First, "x .k #1+y"), mathbridge::Change::Merged);
	assert_eq!(linked.text(mathbridge::Side::Second), "\\begin{equation}\n  x=1+y\n\\end{equation}");
}

/// The label of a formula prints nothing, and is passed over. Its tag is printed beside the formula, and is one thing that was not understood. The letters of both were read as letters of the formula: `x=1\tag{2a}` was "x = 12a".
#[test]
fn labels_and_tags_are_not_of_the_formula() {
	use DiagnosticCode::{AmbiguousSymbol, PartialToken, UnexpectedToken, UnsupportedConstruct};
	let cases: &[(&str, &str, &[DiagnosticCode])] = &[
		(r"\begin{equation}\label{eq:a_1}x=1\end{equation}", "x .k #1", &[]),
		(r"x=1\label{$a}", "x .k #1", &[]),
		(r"x=1 \label {a{b}c} \nonumber", "x .k #1", &[]),
		(r"\frac{1\label{a}}{2}\notag", "?1/2#", &[]),
		(r"x=1\tag{2a}", "x .k #1", &[UnsupportedConstruct]),
		(r"x=1\tag*{$2$}", "x .k #1", &[UnsupportedConstruct]),
		// A point before them is at the end of the formula, and one before anything else is not.
		("x=5.", "x .k #5_4", &[AmbiguousSymbol]),
		(r"x=5.\label{a}", "x .k #5_4", &[AmbiguousSymbol]),
		(r"x=5. \notag \label{a}\tag{2}", "x .k #5_4", &[AmbiguousSymbol, UnsupportedConstruct]),
		(r"5.\label{a}+x", "#5.\"+x", &[]),
		// Not finished, or with nothing that could be a label.
		(r"x=1\lab", "x .k #1", &[PartialToken]),
		(r"x=1\label", "x .k #1", &[PartialToken]),
		(r"x=1\label{eq:a", "x .k #1", &[PartialToken]),
		(r"x=1\tag*{2a", "x .k #1", &[PartialToken]),
		(r"\label x", "x", &[UnexpectedToken]),
	];
	for &(latex, nemeth, codes) in cases {
		check_everything(latex, Latex, &Options::default());
		let t = translate(latex, Latex, Nemeth, &ascii());
		assert_eq!(t.text(), nemeth, "{latex}");
		let mut found: Vec<DiagnosticCode> = t.parsed().diagnostics.iter().map(|d| d.code).collect();
		found.sort_by_key(|code| code.name());
		assert_eq!(found, codes, "{latex}: {:?}", t.parsed().diagnostics);
	}
	// The author's label stays when the braille is edited.
	let mut linked = mathbridge::Linked::new(Nemeth, Latex, ascii());
	linked.set_text(mathbridge::Side::Second, r"\begin{equation}\label{eq:a}x=1\end{equation}");
	assert_eq!(linked.set_text(mathbridge::Side::First, "x .k #1+y"), mathbridge::Change::Merged);
	assert_eq!(linked.text(mathbridge::Side::Second), r"\begin{equation}\label{eq:a}x=1+y\end{equation}");
}
