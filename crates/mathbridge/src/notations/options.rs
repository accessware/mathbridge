//! The settings of each notation. They are here, and not in each notation's own module, so that [`Options`](crate::Options) has the same fields in every build, whichever notations its features leave out.

use crate::{Tables, Unclosed, braille::BrailleEncoding};

/// Settings for reading and writing LaTeX.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct LatexOptions {
	/// What to do about braces the source left open. The default, [`Unclosed::Close`], writes them, because unbalanced braces make the output useless to anything that typesets LaTeX. A missing parenthesis is never supplied: it is part of the mathematics, not of the markup.
	pub unclosed: Unclosed,
}

impl Default for LatexOptions {
	fn default() -> Self {
		LatexOptions { unclosed: Unclosed::Close }
	}
}

/// Settings for reading and writing MathML.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct MathMlOptions {
	/// Whether the `<math>` element that is written declares the MathML namespace. True by default; turn it off for MathML embedded in HTML, where the declaration is unnecessary.
	pub xmlns: bool,
}

impl Default for MathMlOptions {
	fn default() -> Self {
		MathMlOptions { xmlns: true }
	}
}

/// Settings for reading and writing Nemeth.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct NemethOptions {
	/// How the braille being parsed is encoded. `None`, the default, reads each character as what it is: a braille pattern as Unicode braille and anything else as ASCII braille, and reports input that mixes the two.
	pub input: Option<BrailleEncoding>,
	/// How to encode the braille that is written. Unicode by default.
	pub output: BrailleEncoding,
	/// What to do about fractions and radicals the source left open. The default, [`Unclosed::AsTyped`], writes no closing indicator, so that a braille reader sees exactly how far the expression has got.
	pub unclosed: Unclosed,
	/// What to do with tables, such as matrices. The default, [`Tables::Lines`], writes each row on a line of its own.
	pub tables: Tables,
}

impl Default for NemethOptions {
	fn default() -> Self {
		NemethOptions {
			input: None,
			output: BrailleEncoding::Unicode,
			unclosed: Unclosed::AsTyped,
			tables: Tables::Lines,
		}
	}
}

/// Settings for reading and writing UEB.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct UebOptions {
	/// How the braille being parsed is encoded. `None`, the default, reads each character as what it is: a braille pattern as Unicode braille and anything else as ASCII braille, and reports input that mixes the two.
	pub input: Option<BrailleEncoding>,
	/// How to encode the braille that is written. Unicode by default.
	pub output: BrailleEncoding,
	/// What to do about fractions, radicals, and groups the source left open. The default, [`Unclosed::AsTyped`], writes no closing sign.
	pub unclosed: Unclosed,
	/// What to do with tables, such as matrices. The default, [`Tables::Lines`], writes each row on a line of its own.
	pub tables: Tables,
	/// True if grade 1 mode is already in effect around the mathematics, as in a work that uses no contractions (RUEB 5.11.1) or one that puts all technical expressions in grade 1 (GTM 1.7.7). The only grade 1 indicators then needed are those before the letters a to j after a digit. False by default.
	pub grade1: bool,
}

impl Default for UebOptions {
	fn default() -> Self {
		UebOptions {
			input: None,
			output: BrailleEncoding::Unicode,
			unclosed: Unclosed::AsTyped,
			tables: Tables::Lines,
			grade1: false,
		}
	}
}

/// Settings for reading and writing AsciiMath.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct AsciiMathOptions {
	/// What to do about the brackets around an argument, such as those of `sqrt(x)`, that the source left open. The default, [`Unclosed::Close`], writes them. A missing bracket that is part of the mathematics is never supplied.
	pub unclosed: Unclosed,
}

impl Default for AsciiMathOptions {
	fn default() -> Self {
		AsciiMathOptions { unclosed: Unclosed::Close }
	}
}

/// Settings for reading and writing UnicodeMath.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct UnicodeMathOptions {
	/// What to do about the brackets around an argument, such as those of `√(x`, that the source left open. The default, [`Unclosed::Close`], writes them. A missing bracket that is part of the mathematics is never supplied.
	pub unclosed: Unclosed,
}

impl Default for UnicodeMathOptions {
	fn default() -> Self {
		UnicodeMathOptions { unclosed: Unclosed::Close }
	}
}

/// Settings for reading and writing Office Math.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct OmmlOptions {
	/// Whether the `<m:oMath>` element that is written declares the namespace of its prefix. True by default; turn it off for an equation that goes into a document that declares it, as a Word document does.
	pub xmlns: bool,
}

impl Default for OmmlOptions {
	fn default() -> Self {
		OmmlOptions { xmlns: true }
	}
}
