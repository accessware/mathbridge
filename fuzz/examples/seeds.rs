//! Writes the inputs that fuzzing starts from to the directories named: a few expressions in every notation.
//!
//! ```text
//! cargo run --example seeds corpus/text corpus/round_trip corpus/editing corpus/bindings
//! ```

use std::{fs, path::Path};

use mathbridge::{Notation, Options, translate};
use mathbridge_fuzz::letter;

const EXPRESSIONS: &[&str] = &[
	"1,000-3.5",
	r"x=\frac{-b\pm\sqrt{b^2-4ac}}{2a}",
	r"\frac{\frac{1}{2}}{3\frac{2}{5}}",
	r"\sqrt[3]{x^2+\sqrt{y}}",
	"x_{i_1}^{2^n}+f'(x)",
	r"{}_1^2A{}^{14}C",
	r"\sin^2x+\log_{10}x",
	r"\lim_{x\to0}\frac{\sin x}{x}",
	r"\sum_{k=1}^nk+1",
	r"\int_0^1xdx",
	r"\overline{x+y}\underline{z}\hat{x}\vec{v}",
	r"\overbrace{a+b}^n\underset{n}{=}",
	r"|x|+\|v\|=\{x\mid x>0\}",
	r"[a,b)\cup(c",
	r"5\text{ ft}--“a”",
	r"2+\_\_\_=?",
	r"\triangle ABC\not<\angle\%",
	r"\text{if }x=2\text{ (at }-5^\circ\text{)}",
	r"x_{\text{day }2}+\begin{matrix}a\\b\end{matrix}",
	r"\alpha\le\Beta\Rightarrow\forall\exists\in",
	r"\frac{1}{",
];

fn main() -> std::io::Result<()> {
	// XML without its namespace, which would be most of the text.
	let mut options = Options::default();
	options.mathml.xmlns = false;
	options.omml.xmlns = false;
	for directory in std::env::args().skip(1) {
		let directory = Path::new(&directory);
		fs::create_dir_all(directory)?;
		for (i, latex) in EXPRESSIONS.iter().enumerate() {
			for to in Notation::ALL {
				let text = translate(latex, Notation::Latex, to, &options).into_parts().1.into_text();
				// `@` is for the default options.
				fs::write(directory.join(format!("seed-{to}-{i:02}")), format!("{}@{text}", letter(to)))?;
			}
			// For the editing target: the braille typed into at its end and in the middle, and the print at its start.
			for code in ["n", "u"] {
				let edits = "\nb\u{ff}0+y\nb\u{80}1(\np\u{0}0-";
				fs::write(directory.join(format!("edit-{code}-{i:02}")), format!("{code}l@{latex}{edits}"))?;
			}
			// The same with Office Math and other options, and with an edit past the end.
			let word = translate(latex, Notation::Latex, Notation::Omml, &options).into_parts().1.into_text();
			fs::write(directory.join(format!("edit-word-{i:02}")), format!("uoM{word}\nb\u{ff}0+y\np\u{ff}9"))?;
		}
	}
	Ok(())
}
