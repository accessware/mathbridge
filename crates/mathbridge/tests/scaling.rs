//! Work that grows faster than its input.
//!
//! A time limit at one size cannot tell linear work from quadratic: it is loose enough for a slow runner, and quadratic work at that size still keeps within it. So each case here is timed twice, at a size large enough to measure and at four times that, and the second must take less than six times as long. Linear work takes about four; quadratic work takes about sixteen. A case that takes longer is timed again, at the same sizes and at twice them, and fails only if both take longer too.

use std::time::{Duration, Instant};

use Notation::{AsciiMath, Latex, MathMl, Nemeth, Omml, Ueb, UnicodeMath};
use mathbridge::{Linked, Notation, Options, Side, parse, translate};

/// The shortest time a case must take at its smaller size, for the ratio to say more than the noise in it.
const ENOUGH: Duration = Duration::from_millis(40);

/// The most input a case is given at its smaller size. Four times this is still within the default limit of 1 MiB.
const MOST: usize = 200_000;

/// How much longer the larger size may take.
const RATIO: f64 = 6.0;

/// The shorter of two timings of `work`, which is less disturbed by whatever else the machine is doing.
fn time(work: &dyn Fn()) -> Duration {
	(0..2)
		.map(|_| {
			let start = Instant::now();
			work();
			start.elapsed()
		})
		.min()
		.expect("timed twice")
}

/// Checks that `run` on `make(n)` takes not much more than linear time in `n`: `n` is doubled until a run takes [`ENOUGH`], or the input is [`MOST`] bytes long, and then a run at four times `n` is compared with it.
fn scales(label: &str, make: &dyn Fn(usize) -> String, run: &dyn Fn(&str)) -> Option<String> {
	let mut n = 16;
	let (small, at) = loop {
		let input = make(n);
		let taken = time(&|| run(&input));
		if taken >= ENOUGH || input.len() * 2 > MOST {
			break (taken, input.len());
		}
		n *= 2;
	};
	let input = make(4 * n);
	let large = time(&|| run(&input));
	let ratio = large.as_secs_f64() / small.as_secs_f64().max(1e-6);
	// Shown with `--nocapture`.
	println!("{label}: {small:?} at {at} bytes, {large:?} at {} bytes, {ratio:.1}", input.len());
	if ratio <= RATIO || large <= ENOUGH {
		return None;
	}
	// Once more, in case something else on the machine took the time, and once at twice the sizes, in case the smaller input fitted in a cache that the larger did not. That slows work once, where quadratic work is slower at every size.
	let ratio_at = |m: usize| {
		let (smaller, larger) = (make(m), make(4 * m));
		(larger.len() <= Options::default().limits.max_input_bytes)
			.then(|| time(&|| run(&larger)).as_secs_f64() / time(&|| run(&smaller)).as_secs_f64().max(1e-6))
	};
	let again = [ratio_at(n), ratio_at(2 * n)];
	again.iter().all(|ratio| ratio.is_none_or(|ratio| ratio > RATIO)).then(|| {
		let again: Vec<String> = again.iter().flatten().map(|ratio| format!("{ratio:.1}")).collect();
		format!(
			"{label}: {small:?} at {at} bytes, {large:?} at {} bytes, {ratio:.1} times as long, and then {}",
			input.len(),
			again.join(" and ")
		)
	})
}

/// A case: a piece of input that is repeated, and what is done with it.
struct Case {
	label: &'static str,
	make: Box<dyn Fn(usize) -> String>,
	run: Box<dyn Fn(&str)>,
}

fn repeated(before: &'static str, piece: &'static str, after: &'static str) -> Box<dyn Fn(usize) -> String> {
	Box::new(move |n| format!("{before}{}{after}", piece.repeat(n)))
}

/// Parsing from `from` and writing in `to`.
fn translating(from: Notation, to: Notation, options: Options) -> Box<dyn Fn(&str)> {
	Box::new(move |input| {
		translate(input, from, to, &options);
	})
}

/// Parsing from `from` and writing in every notation.
fn everywhere(from: Notation) -> Box<dyn Fn(&str)> {
	Box::new(move |input| {
		let options = Options::default();
		let parsed = parse(input, from, &options);
		for to in Notation::ALL {
			parsed.render(to, &options);
		}
	})
}

fn case(label: &'static str, make: Box<dyn Fn(usize) -> String>, run: Box<dyn Fn(&str)>) -> Case {
	Case { label, make, run }
}

fn cases() -> Vec<Case> {
	let grade1 = {
		let mut options = Options::default();
		options.ueb.grade1 = true;
		options
	};
	vec![
		case("UEB words in grade 1", repeated(r"\text{", "the ", "}"), translating(Latex, Ueb, grade1)),
		case("UEB words", repeated(r"\text{", "the ", "}"), translating(Latex, Ueb, Options::default())),
		case("invisible times", repeated("a", "\u{2062}", "b"), everywhere(UnicodeMath)),
		case(
			"an upright run in Office Math",
			repeated(r#"<m:oMath><m:r><m:rPr><m:sty m:val="p"/></m:rPr><m:t>"#, "qz", "</m:t></m:r></m:oMath>"),
			everywhere(Omml),
		),
		case("labels", repeated("5.", r"\label{a}", ""), everywhere(Latex)),
		case("labels after points", repeated("", r"5.\label{a}", ""), everywhere(Latex)),
		case("labels not closed", repeated("", r"5.\label{", ""), everywhere(Latex)),
		case("environments not ended", repeated("", r"\begin{a}", ""), everywhere(Latex)),
		case("environments that a brace ends", repeated("", r"\begin{a}}", ""), everywhere(Latex)),
		case("environments with no name", repeated("", r"\begin{a\end{", ""), everywhere(Latex)),
		case("rows", repeated(r"\begin{pmatrix}", r"a&b\\", r"\end{pmatrix}"), everywhere(Latex)),
		case("cells", repeated(r"\begin{pmatrix}", "a&", r"\end{pmatrix}"), everywhere(Latex)),
		case("cells with nothing in them", repeated(r"\begin{aligned}", "&", ""), everywhere(Latex)),
		case("rows with nothing in them", repeated(r"\begin{aligned}", r"\\", r"\end{aligned}"), everywhere(Latex)),
		case("tables", repeated("", r"\begin{cases}a&b\\c\end{cases}+", ""), everywhere(Latex)),
		case("tables not ended", repeated("", r"\begin{matrix}a&", ""), everywhere(Latex)),
		case("tables that a brace ends", repeated("", r"{\begin{matrix}a&}", ""), everywhere(Latex)),
		case("tables ended as others", repeated(r"\begin{matrix}", r"a\end{cases}", ""), everywhere(Latex)),
		case("spaces between rows", repeated(r"\begin{matrix}", r"a\\[", ""), everywhere(Latex)),
		case("columns", repeated(r"\begin{array}{", "c|", r"}a&b\end{array}"), everywhere(Latex)),
		case("columns many times over", repeated(r"\begin{array}{", "*{9}{c", r"}a&b\end{array}"), everywhere(Latex)),
		case("braces before tables", repeated("", r"\{\begin{matrix}a\end{matrix}", ""), everywhere(Latex)),
		case(
			"rows after a long one",
			Box::new(|n| format!(r"\begin{{matrix}}{}{}\end{{matrix}}", "a&".repeat(n), r"\\b".repeat(n))),
			everywhere(Latex),
		),
		case("AsciiMath rows", repeated("[[a,b]", ",[c,d]", "]"), everywhere(AsciiMath)),
		case("AsciiMath cells", repeated("[[a", ",|,b", "]]"), everywhere(AsciiMath)),
		case("AsciiMath tables", repeated("", "{[a,b],[c,d]:}", ""), everywhere(AsciiMath)),
		case("AsciiMath brackets", repeated("", "[[a,b],", ""), everywhere(AsciiMath)),
		case("UnicodeMath rows", repeated("■(", "a&b@", ")"), everywhere(UnicodeMath)),
		case("UnicodeMath tables not ended", repeated("", "■(a&", ""), everywhere(UnicodeMath)),
		case("UnicodeMath cells", repeated("Ⓒ(", "&", ")"), everywhere(UnicodeMath)),
		case(
			"MathML rows",
			repeated("<math><mtable>", "<mtr><mtd><mi>a</mi></mtd><mtd/></mtr>", "</mtable></math>"),
			everywhere(MathMl),
		),
		case("MathML tables not ended", repeated("<math>", "<mtable><mtr><mtd>", ""), everywhere(MathMl)),
		case(
			"Office Math rows",
			repeated("<m:oMath><m:m>", "<m:mr><m:e/><m:e/></m:mr>", "</m:m></m:oMath>"),
			everywhere(Omml),
		),
		case(
			"Office Math equations",
			repeated("<m:oMath><m:eqArr>", "<m:e><m:r><m:t>a&amp;b</m:t></m:r></m:e>", "</m:eqArr></m:oMath>"),
			everywhere(Omml),
		),
		case(
			"Office Math columns",
			repeated(
				"<m:oMath><m:m><m:mPr><m:mcs>",
				"<m:mc><m:mcPr><m:count m:val=\"9999999\"/></m:mcPr></m:mc>",
				"</m:mcs></m:mPr><m:mr><m:e/></m:mr></m:m></m:oMath>",
			),
			everywhere(Omml),
		),
		case("slashes in text", repeated("", r"\text{a/b}+", ""), everywhere(Latex)),
		case("units in one text", repeated(r"\text{a", "²·b", "}"), everywhere(Latex)),
		case("numerals in one text", repeated(r"\text{", "a 1, ", "}"), everywhere(Latex)),
		case("words with numerals in them", repeated(r"\text{", "1st 2-to-1 a ", "}"), everywhere(Latex)),
		case("long word with numerals", repeated(r"\text{", "a-1-", "a}"), everywhere(Latex)),
		case("signs in a text", repeated(r"\text{", "x = ", "2}"), everywhere(Latex)),
		case("signs with no spaces in a text", repeated(r"\text{", "x=", "2}"), everywhere(Latex)),
		case("signs that stay in a text", repeated(r"\text{", "at -5° ", "}"), everywhere(Latex)),
		case("a run of signs in a text", repeated(r"\text{", "+", "}"), everywhere(Latex)),
		case("times in a text", repeated(r"\text{", "3:", "4}"), everywhere(Latex)),
		case("letters and digits in a text", repeated(r"\text{", "x2", "}"), everywhere(Latex)),
		case("a long word with digits", repeated(r"\text{", "word2", "}"), everywhere(Latex)),
		case("numerals that stay in a text", repeated(r"\text{", "1,234 5a ", "}"), everywhere(Latex)),
		case("a long numeral in a text", repeated(r"\text{", "123,", "4 5}"), everywhere(Latex)),
		case("texts with brackets", repeated(r"\text{", "(a) ", "b}"), everywhere(Latex)),
		case("texts with nested brackets", repeated(r"\text{", "(", "a}"), everywhere(Latex)),
		case("texts that open a bracket", repeated("", r"\text{(a }", "x"), everywhere(Latex)),
		case("words with brackets", repeated(r"\text{", "(a,)", "b}"), everywhere(Latex)),
		case("numerals with hyphens", repeated(r"\text{", "1-", "2 a}"), everywhere(Latex)),
		case("UEB numerals with hyphens", repeated("", "#a-", "#b"), everywhere(Ueb)),
		case("texts with a numeral", repeated("", r"\text{a 1 b}+", ""), everywhere(Latex)),
		case("formula in one text", repeated(r"\text{", "H₂", "}"), everywhere(Latex)),
		case("LaTeX primes", repeated("x", "'", ""), everywhere(Latex)),
		case("LaTeX dollar signs", repeated("", "$", ""), everywhere(Latex)),
		case("AsciiMath backticks", repeated("", "`", ""), everywhere(AsciiMath)),
		case("AsciiMath primes with scripts", repeated("x", "'^a", ""), everywhere(AsciiMath)),
		case("UEB primes", repeated("x", "7", ""), everywhere(Ueb)),
		case("Nemeth twos after words in subscripts", repeated("x", ";day ;2 ", "a"), everywhere(Nemeth)),
		case("Nemeth twos after a long word", repeated("x;", "d", " ;2"), everywhere(Nemeth)),
		case("Nemeth words at a restated level", repeated("x;y", ";^2 ;day ", "a"), everywhere(Nemeth)),
		case("Nemeth words that end in a function name", repeated("", "cousin ", ""), everywhere(Nemeth)),
		case("Nemeth words before ellipses", repeated("", "cousin ''' ", ""), everywhere(Nemeth)),
		case("Nemeth full stops", repeated("", ".", ""), everywhere(Nemeth)),
		case("Nemeth commas before a letter", repeated("", ",", "a"), everywhere(Nemeth)),
		case("Nemeth percent signs", repeated("", "%", ""), everywhere(Nemeth)),
		case("Nemeth numeral with commas", repeated("#1", ",1", ""), everywhere(Nemeth)),
		case("Nemeth rows", repeated("", ",(#1 x,)\n", ""), everywhere(Nemeth)),
		case("Nemeth entries", repeated(",(", "#1 ", ",)\n,(#1,)"), everywhere(Nemeth)),
		case(
			"Nemeth matrices side by side",
			Box::new(|n| format!("{}\n{}", ",(#1 x,)".repeat(n), ",(a b ,)".repeat(n))),
			everywhere(Nemeth),
		),
		case(
			"Nemeth rows after a long one",
			Box::new(|n| format!(",({},)\n{}", "x ".repeat(n), ",(x,)\n".repeat(n))),
			everywhere(Nemeth),
		),
		case("Nemeth left signs", repeated("", "a,(", ""), everywhere(Nemeth)),
		case("Nemeth left signs on lines", repeated("", "a,(\n", ""), everywhere(Nemeth)),
		case("Nemeth enlarged bars", repeated("", ",\\x", ""), everywhere(Nemeth)),
		case("Nemeth rows set askew", repeated("x+,(a,)\n", " ,(a,)\n", ""), everywhere(Nemeth)),
		case("Nemeth entries with spaces", repeated(",(", "x .k #1 ", ",)\n,(a,)"), everywhere(Nemeth)),
		case("UEB rows", repeated("", ",\"<#a x,\">\n", ""), everywhere(Ueb)),
		case("UEB entries", repeated(",\"<", "#a ", ",\">\n,\"<#a,\">"), everywhere(Ueb)),
		case(
			"UEB matrices side by side",
			Box::new(|n| format!("{}\n{}", ",\"<#a x,\">".repeat(n), ",\"<a b ,\">".repeat(n))),
			everywhere(Ueb),
		),
		case(
			"UEB rows after a long one",
			Box::new(|n| format!(",\"<{},\">\n{}", "x ".repeat(n), ",\"<x,\">\n".repeat(n))),
			everywhere(Ueb),
		),
		case("UEB left signs", repeated("", "a,\"<", ""), everywhere(Ueb)),
		case("UEB left signs on lines", repeated("", "a,\"<\n", ""), everywhere(Ueb)),
		case("UEB enlarged bars", repeated("", ",_\\x", ""), everywhere(Ueb)),
		case("UEB bars that close rows", repeated("", ",_\\x_\\\n", ""), everywhere(Ueb)),
		case("UEB rows set askew", repeated("x\"6,\"<a,\">\n", " ,\"<a,\">\n", ""), everywhere(Ueb)),
		case("UEB entries with spaces", repeated(",\"<", "x \"7 #a ", ",\">\n,\"<a,\">"), everywhere(Ueb)),
		case("UEB entries with minus signs", repeated(",\"<", "\"-a ", ",\">\n,\"<a,\">"), everywhere(Ueb)),
		case("Nemeth modifiers", repeated("", r#"(<"""")"#, ""), everywhere(Nemeth)),
		case("UEB letters after digits", repeated("", "a8", ""), everywhere(Ueb)),
		case("LaTeX question marks", repeated("", "a?", ""), everywhere(Latex)),
		case(
			"Office Math ampersands",
			repeated("<m:oMath><m:r><m:t>", "&", "</m:t></m:r></m:oMath>"),
			everywhere(Omml),
		),
		case(
			"MathML",
			repeated("<math>", "<msup><mi>x</mi><mn>2</mn></msup><mo>+</mo>", "</math>"),
			everywhere(MathMl),
		),
		case("LaTeX", repeated("", r"x^2+\frac{a}{b}-", ""), everywhere(Latex)),
		case("UnicodeMath", repeated("", "x^2+a/b-", ""), everywhere(UnicodeMath)),
		case(
			"an edit to linked texts",
			repeated("", r"\frac12+", "x"),
			Box::new(|print| {
				let mut linked = Linked::new(Nemeth, Latex, Options::default());
				linked.set_text(Side::Second, print);
				let braille = linked.text(Side::First).to_string();
				let at = braille.len() - braille.chars().next_back().map_or(0, char::len_utf8);
				let edit = mathbridge::Edit::replace(at..braille.len(), "⠽".to_string());
				linked.apply(Side::First, &edit).expect("the edit applies");
			}),
		),
		case(
			"finding a place in linked texts",
			repeated("", r"\frac12+", "x"),
			Box::new(|print| {
				let mut linked = Linked::new(Nemeth, Latex, Options::default());
				linked.set_text(Side::Second, print);
				for offset in (0..print.len()).step_by(print.len() / 100 + 1) {
					linked.locate(Side::Second, offset).expect("in range");
				}
			}),
		),
	]
}

#[test]
fn work_grows_with_the_input_and_no_faster() {
	let only = std::env::var("MATHBRIDGE_SCALING_ONLY").ok();
	let failures: Vec<String> = cases()
		.into_iter()
		.filter(|case| only.as_deref().is_none_or(|only| case.label.contains(only)))
		.filter_map(|case| scales(case.label, &case.make, &case.run))
		.collect();
	assert!(failures.is_empty(), "work that grows faster than its input:\n{}", failures.join("\n"));
}
