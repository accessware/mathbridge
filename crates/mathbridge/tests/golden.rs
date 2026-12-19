//! Golden translations: fixed inputs with the output expected of them.
//!
//! These are regression tests. The braille here was written by this crate and read over by hand; it is not taken from the code book. The tests that check braille against the code books' own examples are in `nemeth_spec.rs` and `ueb_spec.rs`, and every rule that the braille below relies on is tested there. What these tests add is every direction, expressions with several constructs nested in one another, and unfinished input.
//!
//! Braille is written here in ASCII braille, and MathML without its namespace attribute, to keep the tables readable.

use DiagnosticClass::{Ambiguous, Incomplete, Malformed, Unsupported};
use Notation::{AsciiMath, Latex, MathMl, Nemeth, Omml, Ueb};
use mathbridge::{DiagnosticClass, Notation, Options, Unclosed, braille::BrailleEncoding, translate};

fn options() -> Options {
	let mut options = Options::default();
	options.nemeth.output = BrailleEncoding::Ascii;
	options.ueb.output = BrailleEncoding::Ascii;
	options.mathml.xmlns = false;
	options
}

/// LaTeX, Nemeth, and MathML for the same expression. Each is what this crate writes for the other two, so every one of the six translations must give exactly the text in the other column, with no diagnostic.
const COMPLETE: &[(&str, &str, &str)] = &[
	// Numbers, letters, and signs.
	("1+2=3", "#1+2 .k #3", "<math><mn>1</mn><mo>+</mo><mn>2</mn><mo>=</mo><mn>3</mn></math>"),
	("3.14", "#3.14", "<math><mn>3.14</mn></math>"),
	("-5", "-#5", "<math><mo>−</mo><mn>5</mn></math>"),
	(r"2\times3\div4", "#2@*3./4", "<math><mn>2</mn><mo>×</mo><mn>3</mn><mo>÷</mo><mn>4</mn></math>"),
	(r"\alpha+\beta\le\gamma", r#".a+.b "k: .g"#, "<math><mi>α</mi><mo>+</mo><mi>β</mi><mo>≤</mo><mi>γ</mi></math>"),
	(r"x\ne y", "x /.k y", "<math><mi>x</mi><mo>≠</mo><mi>y</mi></math>"),
	("a<b", r#"a "k b"#, "<math><mi>a</mi><mo>&lt;</mo><mi>b</mi></math>"),
	(r"a\ge b", "a .1: b", "<math><mi>a</mi><mo>≥</mo><mi>b</mi></math>"),
	(r"A=\pi r^2", ",a .k .pr^2", "<math><mi>A</mi><mo>=</mo><mi>π</mi><msup><mi>r</mi><mn>2</mn></msup></math>"),
	// Grouping.
	(
		"(a+b)(a-b)",
		"(a+b)(a-b)",
		"<math><mrow><mo>(</mo><mi>a</mi><mo>+</mo><mi>b</mi><mo>)</mo></mrow>\
		 <mrow><mo>(</mo><mi>a</mi><mo>−</mo><mi>b</mi><mo>)</mo></mrow></math>",
	),
	(r"\{x\}", ".(x.)", "<math><mrow><mo>{</mo><mi>x</mi><mo>}</mo></mrow></math>"),
	// Fractions.
	(r"\frac{1}{2}", "?1/2#", "<math><mfrac><mn>1</mn><mn>2</mn></mfrac></math>"),
	(r"\frac{a+b}{c}", "?a+b/c#", "<math><mfrac><mrow><mi>a</mi><mo>+</mo><mi>b</mi></mrow><mi>c</mi></mfrac></math>"),
	// Radicals.
	(r"\sqrt{2}", ">2]", "<math><msqrt><mn>2</mn></msqrt></math>"),
	(r"\sqrt[3]{x}", "<3>x]", "<math><mroot><mi>x</mi><mn>3</mn></mroot></math>"),
	// Superscripts and subscripts.
	(
		"x^2+y^2=z^2",
		r#"x^2"+y^2 .k z^2"#,
		"<math><msup><mi>x</mi><mn>2</mn></msup><mo>+</mo><msup><mi>y</mi><mn>2</mn></msup>\
		 <mo>=</mo><msup><mi>z</mi><mn>2</mn></msup></math>",
	),
	("x_1+x_2", "x1+x2", "<math><msub><mi>x</mi><mn>1</mn></msub><mo>+</mo><msub><mi>x</mi><mn>2</mn></msub></math>"),
	("x_i^2", "x;i^2", "<math><msubsup><mi>x</mi><mi>i</mi><mn>2</mn></msubsup></math>"),
	("a_{n+1}", "a;n+1", "<math><msub><mi>a</mi><mrow><mi>n</mi><mo>+</mo><mn>1</mn></mrow></msub></math>"),
	// Function names and commas.
	(
		r"\sin^2 x+\cos^2 x=1",
		"sin^2 x+cos^2 x .k #1",
		"<math><msup><mi>sin</mi><mn>2</mn></msup><mi>x</mi><mo>+</mo><msup><mi>cos</mi><mn>2</mn></msup><mi>x</mi>\
		 <mo>=</mo><mn>1</mn></math>",
	),
	(
		r"\log_{10} 1{,}000=3",
		"log10 #1,000 .k #3",
		"<math><msub><mi>log</mi><mn>10</mn></msub><mn>1,000</mn><mo>=</mo><mn>3</mn></math>",
	),
	(
		"(x,y)=(1,2)",
		"(x, y) .k (1, 2)",
		"<math><mrow><mo>(</mo><mi>x</mi><mo>,</mo><mi>y</mi><mo>)</mo></mrow><mo>=</mo>\
		 <mrow><mo>(</mo><mn>1</mn><mo>,</mo><mn>2</mn><mo>)</mo></mrow></math>",
	),
	(
		"f(x_1,x_2)",
		"f(x1, x2)",
		"<math><mi>f</mi><mrow><mo>(</mo><msub><mi>x</mi><mn>1</mn></msub><mo>,</mo><msub><mi>x</mi><mn>2</mn></msub>\
		 <mo>)</mo></mrow></math>",
	),
	("a_{i,j}", "a;i[j", "<math><msub><mi>a</mi><mrow><mi>i</mi><mo>,</mo><mi>j</mi></mrow></msub></math>"),
	// One construct inside another.
	(
		r"\frac{\frac{1}{2}}{3}",
		",??1/2#,/3,#",
		"<math><mfrac><mfrac><mn>1</mn><mn>2</mn></mfrac><mn>3</mn></mfrac></math>",
	),
	(
		r"\frac{1}{1+\frac{1}{x}}",
		",?1,/1+?1/x#,#",
		"<math><mfrac><mn>1</mn><mrow><mn>1</mn><mo>+</mo><mfrac><mn>1</mn><mi>x</mi></mfrac></mrow></mfrac></math>",
	),
	(r"\sqrt{\sqrt{x}}", ">.>x.]]", "<math><msqrt><msqrt><mi>x</mi></msqrt></msqrt></math>"),
	("x^{y^z}", "x^y^^z", "<math><msup><mi>x</mi><msup><mi>y</mi><mi>z</mi></msup></msup></math>"),
	(
		"e^{x^2}+1",
		r#"e^x^^2"+1"#,
		"<math><msup><mi>e</mi><msup><mi>x</mi><mn>2</mn></msup></msup><mo>+</mo><mn>1</mn></math>",
	),
	(
		r"\frac{x^2}{\sqrt{y}}",
		r#"?x^2"/>y]#"#,
		"<math><mfrac><msup><mi>x</mi><mn>2</mn></msup><msqrt><mi>y</mi></msqrt></mfrac></math>",
	),
	(r"x^{\frac{1}{2}}", "x^?1/2#", "<math><msup><mi>x</mi><mfrac><mn>1</mn><mn>2</mn></mfrac></msup></math>"),
	(r"\sqrt[n]{a^n}", r#"<n>a^n"]"#, "<math><mroot><msup><mi>a</mi><mi>n</mi></msup><mi>n</mi></mroot></math>"),
	(
		"(x_1^2+1)^3",
		r#"(x1^2"+1)^3"#,
		"<math><msup><mrow><mo>(</mo><msubsup><mi>x</mi><mn>1</mn><mn>2</mn></msubsup><mo>+</mo><mn>1</mn>\
		 <mo>)</mo></mrow><mn>3</mn></msup></math>",
	),
	(
		r"x=\frac{-b\pm\sqrt{b^2-4ac}}{2a}",
		r#"x .k ?-b+->b^2"-4ac]/2a#"#,
		"<math><mi>x</mi><mo>=</mo><mfrac><mrow><mo>−</mo><mi>b</mi><mo>±</mo><msqrt><msup><mi>b</mi>\
		 <mn>2</mn></msup><mo>−</mo><mn>4</mn><mi>a</mi><mi>c</mi></msqrt></mrow><mrow><mn>2</mn><mi>a</mi>\
		 </mrow></mfrac></math>",
	),
	// Sets and single vertical bars.
	(r"x\in A\cup B", "x @e ,a.+,b", "<math><mi>x</mi><mo>∈</mo><mi>A</mi><mo>∪</mo><mi>B</mi></math>"),
	(r"A\cap B=\emptyset", ",a.%,b .k _0", "<math><mi>A</mi><mo>∩</mo><mi>B</mi><mo>=</mo><mi>∅</mi></math>"),
	(
		r"\{x\mid|x|<10\}",
		r#".(x \ \x\ "k #10.)"#,
		"<math><mrow><mo>{</mo><mi>x</mi><mo>∣</mo><mrow><mo>|</mo><mi>x</mi><mo>|</mo></mrow>\
		 <mo>&lt;</mo><mn>10</mn><mo>}</mo></mrow></math>",
	),
	(
		r"P(A\mid B)",
		r",p(,a\,b)",
		"<math><mi>P</mi><mrow><mo>(</mo><mi>A</mi><mo>∣</mo><mi>B</mi><mo>)</mo></mrow></math>",
	),
	(
		"f(x)|_{x=4}",
		r"f(x)\;x ;.k #4",
		"<math><mi>f</mi><mrow><mo>(</mo><mi>x</mi><mo>)</mo></mrow><msub><mo>|</mo>\
		 <mrow><mi>x</mi><mo>=</mo><mn>4</mn></mrow></msub></math>",
	),
	// Quantifiers, the signs of logic, and arrows.
	(r"\forall x\in A", "@&x @e ,a", "<math><mo>∀</mo><mi>x</mi><mo>∈</mo><mi>A</mi></math>"),
	(r"\exists!x", r"@=\x", "<math><mo>∃</mo><mo>!</mo><mi>x</mi></math>"),
	(
		r"p\land\sim q\Rightarrow r",
		"p@%@:q $77o r",
		"<math><mi>p</mi><mo>∧</mo><mo>∼</mo><mi>q</mi><mo>⇒</mo><mi>r</mi></math>",
	),
	(r"x\mapsto x^2", r"x $\33o x^2", "<math><mi>x</mi><mo>↦</mo><msup><mi>x</mi><mn>2</mn></msup></math>"),
	(r"p\Leftrightarrow q", "p $[77o q", "<math><mi>p</mi><mo>⇔</mo><mi>q</mi></math>"),
	// Punctuation, and ratio and proportion.
	("a;b?", ";a_2 ;b_8", "<math><mi>a</mi><mo>;</mo><mi>b</mi><mo>?</mo></math>"),
	(r"f:X\to Y", ";f_3 ,x $o ,y", "<math><mi>f</mi><mo>:</mo><mi>X</mi><mo>→</mo><mi>Y</mi></math>"),
	(
		"a:b::c:d",
		r#"a "1 b ;2 c "1 d"#,
		"<math><mi>a</mi><mo>∶</mo><mi>b</mi><mo>∷</mo><mi>c</mi><mo>∶</mo><mi>d</mi></math>",
	),
	// Scripts on the left.
	(
		r"{}_{92}^{238}U",
		r#";92^238",u"#,
		"<math><mmultiscripts><mi>U</mi><mprescripts/><mn>92</mn><mn>238</mn></mmultiscripts></math>",
	),
	(
		"x+{}_ny_1",
		r#"x+;n"y1"#,
		"<math><mi>x</mi><mo>+</mo><mmultiscripts><msub><mi>y</mi><mn>1</mn></msub><mprescripts/><mi>n</mi><none/></mmultiscripts></math>",
	),
	// Things over and under, limits, sums, and integrals.
	(
		r"\overline{x+y}",
		r#""x+y<:]"#,
		"<math><mover><mrow><mi>x</mi><mo>+</mo><mi>y</mi></mrow><mo>¯</mo></mover></math>",
	),
	(
		r"\vec{v}=\hat{x}",
		r#""v<$o] .k "x<_<]"#,
		"<math><mover><mi>v</mi><mo>→</mo></mover><mo>=</mo><mover><mi>x</mi><mo>^</mo></mover></math>",
	),
	(r"0.1\bar{6}", "#0.16:", "<math><mn>0.1</mn><mover><mn>6</mn><mo>¯</mo></mover></math>"),
	(
		r"f'(x)=\lim_{h\to0} \frac{f(x+h)-f(x)}{h}",
		r#"f'(x) .k "lim%h $o #0] ?f(x+h)-f(x)/h#"#,
		"<math><msup><mi>f</mi><mo>′</mo></msup><mrow><mo>(</mo><mi>x</mi><mo>)</mo></mrow><mo>=</mo>\
		 <munder><mi>lim</mi><mrow><mi>h</mi><mo>→</mo><mn>0</mn></mrow></munder><mfrac><mrow><mi>f</mi><mrow>\
		 <mo>(</mo><mi>x</mi><mo>+</mo><mi>h</mi><mo>)</mo></mrow><mo>−</mo><mi>f</mi><mrow><mo>(</mo><mi>x</mi>\
		 <mo>)</mo></mrow></mrow><mi>h</mi></mfrac></math>",
	),
	(
		r"\sum_{k=1}^nk=\frac{n(n+1)}{2}",
		r#"".,s%k .k #1<n]k .k ?n(n+1)/2#"#,
		"<math><munderover><mo>∑</mo><mrow><mi>k</mi><mo>=</mo><mn>1</mn></mrow><mi>n</mi></munderover><mi>k</mi>\
		 <mo>=</mo><mfrac><mrow><mi>n</mi><mrow><mo>(</mo><mi>n</mi><mo>+</mo><mn>1</mn><mo>)</mo></mrow></mrow>\
		 <mn>2</mn></mfrac></math>",
	),
	(
		r"\int_0^\infty e^{-x}dx=1",
		r#"!;0^,="e^-x"dx .k #1"#,
		"<math><msubsup><mo>∫</mo><mn>0</mn><mi>∞</mi></msubsup><msup><mi>e</mi><mrow><mo>−</mo><mi>x</mi></mrow></msup>\
		 <mi>d</mi><mi>x</mi><mo>=</mo><mn>1</mn></math>",
	),
	(
		r"\text{``}x\text{''}=6\text{--}7",
		"8;x_0 .k #6--#7",
		"<math><mo>“</mo><mi>x</mi><mo>”</mo><mo>=</mo><mn>6</mn><mtext>–</mtext><mn>7</mn></math>",
	),
];

/// The UEB for each row of [`COMPLETE`], in the same order.
const COMPLETE_UEB: &[&str] = &[
	r#"#a"6#b "7 #c"#,
	"#c4ad",
	r#""-#e"#,
	r#"#b"8#c"/#d"#,
	r#".a"6.b _@< .g"#,
	r#";x "7@: ;y"#,
	"a @< ;b",
	"a _@> ;b",
	r#",a "7 .pr;9#b"#,
	r#""<a"6b">"<a"-b">"#,
	"_<;x_>",
	"#a/b",
	r#";;(a"6b./c)"#,
	";%#b+",
	";;%9#cx+",
	r#"x;9#b"6y9#b "7 z;9#b"#,
	r#"x;5#a"6x5#b"#,
	";;x5i9#b",
	r#";;a5<n"6#a>"#,
	r#"sin;9#bx"6cos9#bx "7 #a"#,
	r#"log;5#aj#a1jjj "7 #c"#,
	r#""<;x1 ;y"> "7 "<#a1 #b">"#,
	r#"f"<x;5#a1 x;5#b">"#,
	";;a5<i1j>",
	";(#a/b./#c)",
	r#";(#a./#a"6(#a./x))"#,
	";;%%x++",
	";;x9<y9z>",
	r#";;e9<x9#b>"6#a"#,
	";;(x9#b./%y+)",
	"x;9#a/b",
	";;%9na9n+",
	r#""<x;5#a9#b"6#a">9#c"#,
	r#";x "7 ;;("-b_6%b9#b"-#d;ac+./#b;a)"#,
	";x ^e ,a.6,b",
	r#",a.8,b "7 @j"#,
	r"_<;x _\ _\x_\ @< #aj_>",
	r#",p"<,a_\,b">"#,
	r##";;f"<x">_\5<x"7#d>"##,
	"^ax ^e ,a",
	"^56x",
	r"p@8@9q ;\77o ;r",
	r";;;x \\ro x9#b;'",
	r";;;p \w77ro q;'",
	"a2 ;b8",
	";;;f3 ,x \\o ,y;'",
	"a;3b 33 c;3d",
	";5#ib9#bch,u",
	r#";;x"65ny5#a"#,
	r##";;<x"6y>:"##,
	r##"v;^: "7 x;":"##,
	r##"#j4a<#f>:"##,
	r##"f;7"<x"> "7 ;;lim.5<h\o#j>(f"<x"6h">"-f"<x">./h)"##,
	r##",.s.5;<k"7#a>.9nk "7 ;(n"<n"6#a">./#b)"##,
	r##";;!5#j9#=e9<"-x>dx "7 #a"##,
	r##"8;x0 "7 #f,-#g"##,
];

/// The AsciiMath for each row of [`COMPLETE`], in the same order.
const COMPLETE_ASCIIMATH: &[&str] = &[
	"1+2=3",
	"3.14",
	"-5",
	"2 xx 3 -: 4",
	"alpha+beta<=gamma",
	"x!=y",
	"a<b",
	"a>=b",
	"A=pi r^2",
	"(a+b)(a-b)",
	"{x}",
	"1/2",
	"(a+b)/c",
	"sqrt(2)",
	"root(3)(x)",
	"x^2+y^2=z^2",
	"x_1+x_2",
	"x_i^2",
	"a_(n+1)",
	"sin^2 x+cos^2 x=1",
	r#"log_10"1,000"=3"#,
	"(x,y)=(1,2)",
	"f(x_1,x_2)",
	"a_(i,j)",
	"(1/2)/3",
	"1/(1+1/x)",
	"sqrt(sqrt(x))",
	"x^(y^z)",
	"e^(x^2)+1",
	"x^2/sqrt(y)",
	"x^(1/2)",
	"root(n)(a^n)",
	"(x_1^2+1)^3",
	"x=(-b+-sqrt(b^2-4ac))/(2a)",
	"x in A uu B",
	"A nn B=O/",
	"{x :|: |x|<10}",
	"P(A | B)",
	"f(x)|_(x=4)",
	"AA x in A",
	"EE!x",
	"p ^^ ~q => r",
	"x |-> x^2",
	"p <=> q",
	"a;b?",
	"f:X -> Y",
	"a:b::c:d",
	"{::}_92^238 U",
	"x+{::}_n y_1",
	"bar(x+y)",
	"vec(v)=hat(x)",
	"0.1 bar(6)",
	"f'(x)=lim_(h -> 0) (f(x+h)-f(x))/h",
	"sum_(k=1)^n k=(n(n+1))/2",
	"int_0^oo e^(-x) dx=1",
	"“x”=6\"–\"7",
];

#[test]
fn complete_expressions_translate_in_all_six_directions() {
	let options = options();
	for &(latex, nemeth, mathml) in COMPLETE {
		let texts = [(Latex, latex), (Nemeth, nemeth), (MathMl, mathml)];
		for (from, input) in texts {
			for (to, expected) in texts {
				if from == to {
					continue;
				}
				let t = translate(input, from, to, &options);
				assert_eq!(t.text(), expected, "{from} to {to}: {input}");
				assert!(
					t.is_clean(),
					"{from} to {to}: {input} was not expected to give {:?}",
					t.diagnostics().collect::<Vec<_>>()
				);
			}
		}
	}
}

#[test]
fn complete_expressions_translate_to_and_from_ueb() {
	let options = options();
	assert_eq!(COMPLETE.len(), COMPLETE_UEB.len());
	for (&(latex, nemeth, mathml), &ueb) in COMPLETE.iter().zip(COMPLETE_UEB) {
		for (notation, text) in [(Latex, latex), (Nemeth, nemeth), (MathMl, mathml)] {
			let there = translate(text, notation, Ueb, &options);
			assert_eq!(there.text(), ueb, "{notation} to ueb: {text}");
			assert!(there.is_clean(), "{notation} to ueb: {text}");
			let back = translate(ueb, Ueb, notation, &options);
			assert_eq!(back.text(), text, "ueb to {notation}: {ueb}");
			assert!(back.is_clean(), "ueb to {notation}: {ueb}");
		}
	}
}

#[test]
fn complete_expressions_translate_to_and_from_asciimath() {
	let options = options();
	assert_eq!(COMPLETE.len(), COMPLETE_ASCIIMATH.len());
	for ((&(latex, nemeth, mathml), &ueb), &asciimath) in COMPLETE.iter().zip(COMPLETE_UEB).zip(COMPLETE_ASCIIMATH) {
		for (notation, text) in [(Latex, latex), (Nemeth, nemeth), (MathMl, mathml), (Ueb, ueb)] {
			let there = translate(text, notation, AsciiMath, &options);
			assert_eq!(there.text(), asciimath, "{notation} to asciimath: {text}");
			assert!(there.is_clean(), "{notation} to asciimath: {text}");
			let back = translate(asciimath, AsciiMath, notation, &options);
			assert_eq!(back.text(), text, "asciimath to {notation}: {asciimath}");
			assert!(back.is_clean(), "asciimath to {notation}: {asciimath}");
		}
	}
}

/// And through Office Math and back, which must change nothing. What is written there is in `omml_spec.rs`.
#[test]
fn complete_expressions_translate_to_and_from_office_math() {
	let options = options();
	for ((&(latex, nemeth, mathml), &ueb), &asciimath) in COMPLETE.iter().zip(COMPLETE_UEB).zip(COMPLETE_ASCIIMATH) {
		let written = translate(latex, Latex, Omml, &options);
		for (notation, text) in [(Latex, latex), (Nemeth, nemeth), (MathMl, mathml), (Ueb, ueb), (AsciiMath, asciimath)]
		{
			let there = translate(text, notation, Omml, &options);
			assert_eq!(there.text(), written.text(), "{notation} to omml: {text}");
			assert!(there.is_clean(), "{notation} to omml: {text}: {:?}", there.diagnostics().collect::<Vec<_>>());
			let back = translate(written.text(), Omml, notation, &options);
			assert_eq!(back.text(), text, "omml to {notation}: {}", written.text());
			assert!(back.is_clean(), "omml to {notation}: {text}");
		}
	}
}

/// The same, with the braille as Unicode braille patterns.
#[test]
fn complete_expressions_in_unicode_braille() {
	let options = Options::default();
	for (latex, braille) in
		[("1+2=3", "⠼⠂⠬⠆⠀⠨⠅⠀⠼⠒"), (r"\frac{1}{2}", "⠹⠂⠌⠆⠼"), (r"\sqrt{2}", "⠜⠆⠻"), ("x^2+y^2=z^2", "⠭⠘⠆⠐⠬⠽⠘⠆⠀⠨⠅⠀⠵⠘⠆")]
	{
		assert_eq!(translate(latex, Latex, Nemeth, &options).text(), braille, "{latex}");
		assert_eq!(translate(braille, Nemeth, Latex, &options).text(), latex, "{braille}");
	}
}

/// One unfinished or faulty input: where it comes from, the text, what each of the other two notations makes of it, and the classes of diagnostic it must give (each listed once; none other is allowed).
struct Partial {
	from: Notation,
	input: &'static str,
	outputs: [(Notation, &'static str); 2],
	classes: &'static [DiagnosticClass],
}

const fn latex(
	input: &'static str,
	nemeth: &'static str,
	mathml: &'static str,
	classes: &'static [DiagnosticClass],
) -> Partial {
	Partial { from: Latex, input, outputs: [(Nemeth, nemeth), (MathMl, mathml)], classes }
}

const fn nemeth(
	input: &'static str,
	latex: &'static str,
	mathml: &'static str,
	classes: &'static [DiagnosticClass],
) -> Partial {
	Partial { from: Nemeth, input, outputs: [(Latex, latex), (MathMl, mathml)], classes }
}

const fn mathml(
	input: &'static str,
	latex: &'static str,
	nemeth: &'static str,
	classes: &'static [DiagnosticClass],
) -> Partial {
	Partial { from: MathMl, input, outputs: [(Latex, latex), (Nemeth, nemeth)], classes }
}

const fn asciimath(
	input: &'static str,
	latex: &'static str,
	nemeth: &'static str,
	classes: &'static [DiagnosticClass],
) -> Partial {
	Partial { from: AsciiMath, input, outputs: [(Latex, latex), (Nemeth, nemeth)], classes }
}

/// With the default settings: braille is left as far as it was typed, LaTeX has its braces closed, and MathML is always well formed.
const PARTIAL: &[Partial] = &[
	// LaTeX being typed: a fraction, one keystroke group at a time.
	latex(
		r"\fra",
		"",
		r#"<math><merror data-notation="latex"><mtext>\fra</mtext></merror></math>"#,
		&[Incomplete, Unsupported],
	),
	latex(r"\frac", "?", "<math><mfrac><mrow></mrow><mrow></mrow></mfrac></math>", &[Incomplete]),
	latex(r"\frac{", "?", "<math><mfrac><mrow></mrow><mrow></mrow></mfrac></math>", &[Incomplete]),
	latex(r"\frac{1", "?1", "<math><mfrac><mn>1</mn><mrow></mrow></mfrac></math>", &[Incomplete]),
	latex(r"\frac{1}", "?1", "<math><mfrac><mn>1</mn><mrow></mrow></mfrac></math>", &[Incomplete]),
	latex(r"\frac{1}{", "?1/", "<math><mfrac><mn>1</mn><mrow></mrow></mfrac></math>", &[Incomplete]),
	latex(r"\frac{1}{2", "?1/2", "<math><mfrac><mn>1</mn><mn>2</mn></mfrac></math>", &[Incomplete]),
	// Radicals.
	latex(r"\sqrt{x", ">x", "<math><msqrt><mi>x</mi></msqrt></math>", &[Incomplete]),
	latex(r"\sqrt[3", "<3>", "<math><mroot><mrow></mrow><mn>3</mn></mroot></math>", &[Incomplete]),
	// Scripts.
	latex("x^", "x^", "<math><msup><mi>x</mi><mrow></mrow></msup></math>", &[Incomplete]),
	latex("x_", "x;", "<math><msub><mi>x</mi><mrow></mrow></msub></math>", &[Incomplete]),
	latex("x^{2", "x^2", "<math><msup><mi>x</mi><mn>2</mn></msup></math>", &[Incomplete]),
	latex("x^{y^", "x^y^^", "<math><msup><mi>x</mi><msup><mi>y</mi><mrow></mrow></msup></msup></math>", &[Incomplete]),
	// Groups and operands.
	latex("(a+b", "(a+b", "<math><mrow><mo>(</mo><mi>a</mi><mo>+</mo><mi>b</mi></mrow></math>", &[Incomplete]),
	latex("1+", "#1+", "<math><mn>1</mn><mo>+</mo></math>", &[Incomplete]),
	latex("2x+", "#2x+", "<math><mn>2</mn><mi>x</mi><mo>+</mo></math>", &[Incomplete]),
	latex("(1,", "(1,", "<math><mrow><mo>(</mo><mn>1</mn><mo>,</mo></mrow></math>", &[Incomplete]),
	latex(
		r"\si",
		"",
		r#"<math><merror data-notation="latex"><mtext>\si</mtext></merror></math>"#,
		&[Incomplete, Unsupported],
	),
	// One unfinished construct inside another.
	latex(
		r"\frac{1}{\sqrt{x",
		"?1/>x",
		"<math><mfrac><mn>1</mn><msqrt><mi>x</mi></msqrt></mfrac></math>",
		&[Incomplete],
	),
	// Not unfinished: wrong, or outside the subset.
	latex("a+b)", "a+b)", "<math><mi>a</mi><mo>+</mo><mi>b</mi><mo>)</mo></math>", &[Malformed]),
	latex(r"\foo", "", r#"<math><merror data-notation="latex"><mtext>\foo</mtext></merror></math>"#, &[Unsupported]),
	// Nemeth being typed.
	nemeth("#", "", "<math></math>", &[Incomplete]),
	nemeth("#1+", "1+", "<math><mn>1</mn><mo>+</mo></math>", &[Incomplete]),
	nemeth("?", r"\frac{}{}", "<math><mfrac><mrow></mrow><mrow></mrow></mfrac></math>", &[Incomplete]),
	nemeth("?1", r"\frac{1}{}", "<math><mfrac><mn>1</mn><mrow></mrow></mfrac></math>", &[Incomplete]),
	nemeth("?1/", r"\frac{1}{}", "<math><mfrac><mn>1</mn><mrow></mrow></mfrac></math>", &[Incomplete]),
	nemeth("?1/2", r"\frac{1}{2}", "<math><mfrac><mn>1</mn><mn>2</mn></mfrac></math>", &[Incomplete]),
	nemeth(
		",??1/2#,/",
		r"\frac{\frac{1}{2}}{}",
		"<math><mfrac><mfrac><mn>1</mn><mn>2</mn></mfrac><mrow></mrow></mfrac></math>",
		&[Incomplete],
	),
	nemeth("x^", "x^{}", "<math><msup><mi>x</mi><mrow></mrow></msup></math>", &[Incomplete]),
	nemeth("x;", "x_{}", "<math><msub><mi>x</mi><mrow></mrow></msub></math>", &[Incomplete]),
	nemeth(
		"x^y^^",
		"x^{y^{}}",
		"<math><msup><mi>x</mi><msup><mi>y</mi><mrow></mrow></msup></msup></math>",
		&[Incomplete],
	),
	nemeth("(a+b", "(a+b", "<math><mrow><mo>(</mo><mi>a</mi><mo>+</mo><mi>b</mi></mrow></math>", &[Incomplete]),
	// Letters that spell a function name are the name only once its space has come; until then, either reading is open.
	nemeth("sin", r"\sin", "<math><mi>sin</mi></math>", &[Ambiguous]),
	nemeth("sin x", r"\sin x", "<math><mi>sin</mi><mi>x</mi></math>", &[]),
	// A comma at the end may still become a capital letter.
	nemeth("(1,", "(1,", "<math><mrow><mo>(</mo><mn>1</mn><mo>,</mo></mrow></math>", &[Incomplete, Ambiguous]),
	nemeth("(1, 2", "(1,2", "<math><mrow><mo>(</mo><mn>1</mn><mo>,</mo><mn>2</mn></mrow></math>", &[Incomplete]),
	// A radical sign with nothing to end it yet may also be a radical sign printed without a vinculum (Rule 16.1.2), and the reading says so.
	nemeth(">x", r"\sqrt{x}", "<math><msqrt><mi>x</mi></msqrt></math>", &[Incomplete, Ambiguous]),
	nemeth("<3>x", r"\sqrt[3]{x}", "<math><mroot><mi>x</mi><mn>3</mn></mroot></math>", &[Incomplete, Ambiguous]),
	// MathML cut off, or with a part missing.
	mathml("<mi>x", "x", ";x", &[Incomplete]),
	mathml("<mi>x</mi><mo>+", "x+", "x+", &[Incomplete]),
	mathml("<mi>x</mi><mo>+</mo>", "x+", "x+", &[Incomplete]),
	mathml("<mfrac><mn>1</mn>", r"\frac{1}{}", "?1", &[Incomplete]),
	mathml("<msup><mi>x</mi>", "x^{}", "x^", &[Incomplete]),
	mathml("<math><msqrt><mi>x</mi>", r"\sqrt{x}", ">x", &[Incomplete]),
	mathml("<mrow><mo>(</mo><mi>a</mi><mo>+</mo><mi>b</mi>", "(a+b", "(a+b", &[Incomplete]),
	// A finished element with a child missing breaks MathML's rules, and is also something still to be filled in.
	mathml("<mfrac><mn>1</mn></mfrac>", r"\frac{1}{}", "?1", &[Malformed, Incomplete]),
	mathml("<mn>1</mn><mo>)</mo>", "1)", "#1)", &[Malformed]),
	mathml("<ms>if</ms>", "", "", &[Unsupported]),
	mathml("<mtext>marbles", r"\text{marbles}", "marbles", &[Incomplete]),
	// AsciiMath being typed.
	asciimath("x/", r"\frac{x}{}", "?x/", &[Incomplete]),
	asciimath("(a+b", "(a+b", "(a+b", &[Incomplete]),
	asciimath("(a+b)/(", r"\frac{a+b}{}", "?a+b/", &[Incomplete]),
	asciimath("(a+b)/(c", r"\frac{a+b}{c}", "?a+b/c", &[Incomplete]),
	asciimath("sqrt", r"\sqrt{}", ">", &[Incomplete]),
	asciimath("sqrt(x", r"\sqrt{x}", ">x", &[Incomplete]),
	asciimath("root(3)", r"\sqrt[3]{}", "<3>", &[Incomplete]),
	asciimath("x^", "x^{}", "x^", &[Incomplete]),
	asciimath("x^(2", "x^2", "x^2", &[Incomplete]),
	asciimath("x+", "x+", "x+", &[Incomplete]),
	asciimath("\"marbles", r"\text{marbles}", "marbles", &[Incomplete]),
	asciimath("sqr", "sqr", "sqr", &[Ambiguous]),
	asciimath("a+b)", "a+b)", "a+b)", &[Malformed]),
	asciimath("a ltimes b", "ab", "ab", &[Unsupported]),
];

#[test]
fn unfinished_and_faulty_input() {
	let options = options();
	for case in PARTIAL {
		for (to, expected) in case.outputs {
			let t = translate(case.input, case.from, to, &options);
			assert_eq!(t.text(), expected, "{} to {to}: {}", case.from, case.input);

			let mut classes: Vec<DiagnosticClass> = Vec::new();
			for diagnostic in t.diagnostics() {
				if !classes.contains(&diagnostic.class()) {
					classes.push(diagnostic.class());
				}
			}
			for class in case.classes {
				assert!(
					classes.contains(class),
					"{} to {to}: {} should be reported as {class}, and was reported as {classes:?}",
					case.from,
					case.input
				);
			}
			for class in &classes {
				assert!(
					case.classes.contains(class),
					"{} to {to}: {} should not be reported as {class}: {:?}",
					case.from,
					case.input,
					t.diagnostics().collect::<Vec<_>>()
				);
			}
		}
	}
}

/// An equals sign on its own has no spaces around it in Nemeth, and is then the same braille as a kappa.
#[test]
fn an_equals_sign_alone() {
	let options = options();
	let t = translate("=", Latex, Nemeth, &options);
	assert_eq!(t.text(), ".k");
	assert!(t.parsed().has(Incomplete));
	assert!(t.rendered().diagnostics.iter().any(|d| d.code == mathbridge::DiagnosticCode::ReadOtherwise));
	assert_eq!(translate(".k", Nemeth, Latex, &options).text(), r"\kappa");
	let t = translate("=", Latex, MathMl, &options);
	assert_eq!(t.text(), "<math><mo>=</mo></math>");
	assert!(t.rendered().diagnostics.is_empty());
}

/// What was typed is always kept, whatever became of it.
#[test]
fn the_input_is_kept() {
	let options = options();
	for case in PARTIAL {
		let t = translate(case.input, case.from, case.outputs[0].0, &options);
		assert_eq!(t.parsed().source(), case.input);
		let rebuilt: String = t.parsed().segments().iter().filter_map(|s| s.span.slice(case.input)).collect();
		assert_eq!(rebuilt, case.input, "the segments of {:?} do not spell it", case.input);
	}
}

/// The two ways of writing something unfinished: as far as it was typed, or closed so that it can be displayed.
#[test]
fn unclosed_constructs_as_typed_or_closed() {
	let mut as_typed = options();
	as_typed.latex.unclosed = Unclosed::AsTyped;
	as_typed.nemeth.unclosed = Unclosed::AsTyped;
	as_typed.asciimath.unclosed = Unclosed::AsTyped;
	let mut closed = options();
	closed.latex.unclosed = Unclosed::Close;
	closed.nemeth.unclosed = Unclosed::Close;
	closed.asciimath.unclosed = Unclosed::Close;

	// (from, input, to, as typed, closed)
	let cases = [
		(Nemeth, "?1/2", Latex, r"\frac{1}{2", r"\frac{1}{2}"),
		(Nemeth, "?1", Latex, r"\frac{1}", r"\frac{1}{}"),
		(Nemeth, ">x", Latex, r"\sqrt{x", r"\sqrt{x}"),
		// An empty script is empty, not unclosed: it is written the same way under both settings.
		(Nemeth, "x^", Latex, "x^{}", "x^{}"),
		(Latex, r"\frac{1}{2", Nemeth, "?1/2", "?1/2#"),
		(Latex, r"\sqrt{x", Nemeth, ">x", ">x]"),
		(Latex, r"\frac{1}{\sqrt{x", Nemeth, "?1/>x", "?1/>x]#"),
		(Nemeth, "?1", AsciiMath, "frac(1)", "1/()"),
		(Nemeth, "?1/", AsciiMath, "1/", "1/()"),
		(Latex, r"\frac{a+b}{c+d", AsciiMath, "(a+b)/(c+d", "(a+b)/(c+d)"),
		(Latex, r"\sqrt{x", AsciiMath, "sqrt(x", "sqrt(x)"),
		(Latex, r"\sqrt", AsciiMath, "sqrt", "sqrt()"),
	];
	for (from, input, to, typed, complete) in cases {
		assert_eq!(translate(input, from, to, &as_typed).text(), typed, "{from} to {to}, as typed: {input}");
		assert_eq!(translate(input, from, to, &closed).text(), complete, "{from} to {to}, closed: {input}");
	}

	// Either way the diagnostics say the source was unfinished, and a parenthesis the source did not have is never supplied.
	for options in [&as_typed, &closed] {
		let t = translate("(a+b", Latex, Nemeth, options);
		assert_eq!(t.text(), "(a+b");
		assert!(t.parsed().has(Incomplete));
		let t = translate(r"\frac{1}{2", Latex, Nemeth, options);
		assert!(t.parsed().has(Incomplete));
	}
}
