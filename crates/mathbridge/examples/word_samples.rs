//! Formulas in Office Math, each with its LaTeX and a tab before it, for `tools/omml-check`, which can make a Word document of them.
//!
//! ```text
//! cargo run -p mathbridge --example word_samples \
//!     | dotnet run --project tools/omml-check -- --docx samples.docx
//! ```

use mathbridge::{Notation, Options, translate};

const SAMPLES: &[&str] = &[
	"1+2=3",
	r"1,000-3.5\times2",
	r"\frac{1}{2}",
	r"x=\frac{-b\pm\sqrt{b^2-4ac}}{2a}",
	r"\sqrt[3]{x^2+1}",
	"x_i^2+y_{n+1}",
	"f'(x)",
	r"{}^{14}C",
	r"{}_1^2A",
	r"\sin^2x+\cos^2x=1",
	r"\log_{10}x",
	r"\lim_{x\to0}\frac{\sin x}{x}=1",
	r"\sum_{k=1}^nk+1",
	r"\sum_{k=1}^n",
	r"\int_0^1x+1dx=\frac{3}{2}",
	r"\int f(x)dx",
	r"\overline{x+y}",
	r"\overline{\overline{x}}",
	r"\underline{x}",
	r"\hat{x}+\tilde{y}+\vec{v}",
	r"\overbrace{a+b}^n",
	r"\underbrace{a+b}_n",
	r"a\overset{?}{=}b",
	r"|x|+\|v\|",
	r"\{x\mid x>0\}",
	"[a,b)",
	"(a+b",
	r"\begin{pmatrix}1&2\\3&4\end{pmatrix}^T",
	r"\begin{array}{lr}a&b\\c\end{array}",
	r"f(x)=\begin{cases}x^2&\text{if }x>0\\0&\text{otherwise}\end{cases}",
	r"\begin{aligned}a&=b+c\\&=d\end{aligned}",
	r"\frac{a}{}",
	r"x^{}",
	r"5\text{ ft}",
	r"\text{rate}=\frac{\text{distance}}{\text{time}}",
	r"2+\_\_\_=5",
	r"\triangle ABC",
	r"a\not<b",
	r"\left.x\right|_0^1",
	r"\alpha\le\beta\Rightarrow\gamma\in S",
];

fn main() {
	for latex in SAMPLES {
		let t = translate(latex, Notation::Latex, Notation::Omml, &Options::default());
		println!("{latex}\t{}", t.text());
	}
}
