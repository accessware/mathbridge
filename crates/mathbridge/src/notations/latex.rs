//! LaTeX mathematics.
//!
//! This reads and writes what goes between the `$` signs: a subset of plain LaTeX math with the `amsmath` spellings of fractions. It is not a TeX engine. There is no macro expansion, and a command this crate does not know is kept as written and reported. `docs/coverage.md` lists what is supported.
//!
//! * This file: the options and the command table, as data.
//! * `parser`: recursive descent. LaTeX nests with explicit braces, so the grammar is the program.
//! * `render`: a tree walk.

mod parser;
mod render;

pub use super::options::LatexOptions;
use crate::{
	Options, Parsed, Rendered,
	faces::Face,
	symbols as sym,
	tree::{Node, Slot},
};

pub(crate) fn parse(input: &str, options: &Options) -> Parsed {
	parser::parse(input, options)
}

pub(crate) fn render(tree: &Node, options: &Options) -> Rendered {
	render::render(tree, options)
}

/// Which way a vertical bar faces, as far as LaTeX says.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Side {
	Either,
	Left,
	Right,
}

/// What a command is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum CommandKind {
	/// A letter, given as the character the tree stores.
	Identifier(&'static str),
	/// An operator or relation.
	Operator(&'static str),
	/// A function name such as `\sin`, given as the name the tree stores.
	Function(&'static str),
	/// A left delimiter.
	Open(&'static str),
	/// A right delimiter.
	Close(&'static str),
	/// `\frac` and its size variants.
	Fraction,
	/// `\binom` and its size variants: its two arguments one over the other in parentheses.
	Binomial,
	/// `\genfrac`, whose first four arguments say what delimiters and what line a fraction has.
	GeneralFraction,
	/// `\vert`, `\lvert`, and `\rvert`.
	Bar(&'static str, Side),
	/// `\sqrt`.
	Root,
	/// A command that puts a sign over or under its one argument.
	Accent(Slot, &'static str),
	/// `\underaccent`, whose first argument is the command for an accent, which goes under the second.
	UnderAccent,
	/// `\overset`, `\underset`, and `\stackrel`, whose first argument goes over or under their second.
	Place(Slot),
	/// A function name with a bar over or under it: the bar of an upper or a lower limit.
	Limit(Slot),
	/// `\limits` and `\nolimits`, which say whether the scripts of the operator before them go over and under it.
	Limits(bool),
	/// `\text`, whose argument is words and not mathematics.
	Text,
	/// `\not`, which puts a stroke through the sign after it.
	Not,
	/// `\left` and `\right`, which size the delimiter after them, and say which way it faces if it is a bar.
	Sizing(Side),
	/// `\label`, whose argument is a name for the formula to be referred to by. It prints nothing.
	Label,
	/// `\tag`, whose argument is printed beside the formula in place of its number.
	Tag,
	/// `\nonumber` and `\notag`, which leave the number of a formula out, and print nothing.
	NoNumber,
	/// `\begin`, whose argument names an environment, which goes on to the `\end` with the same name. Those among the [`TABLES`] are read, and any other is kept as it is written.
	Begin,
	/// `\end`.
	End,
	/// A command that belongs in a table and is not read, with how many arguments in braces it takes: a line across the table, a cell as wide as several columns, or words between two rows.
	InTable(usize),
	/// Explicit spacing, which is not notation.
	Spacing,
	/// `\mathbf` and its like, which put the letters of their one argument in a typeface.
	Face(Face),
	/// `\operatorname`, whose one argument is a name of several letters, as in `\operatorname{Var}`.
	OperatorName,
	/// `\pmod`, which prints "(mod n)" with its one argument for the n.
	Modulus,
	/// `\mathrm` and `\mathit`: upright and italic letters, which are a word, a name, or a unit if there are several and nothing else, as in `\mathrm{cm}` and `\mathit{rate}`, and plain letters otherwise, as in `\mathrm{d}x` and `\mathrm{H_2O}`.
	Plain,
	/// `\mathtt`, which is read as [`CommandKind::Plain`] is, and reported: neither braille code has a sign for this typeface.
	Monospace,
}

/// The commands this crate knows, by name without the backslash. Where several commands give the same character, the first is the one the renderer writes.
///
/// Sources: the LaTeX2e kernel's math symbol declarations (`fontmath.ltx`) for the symbols and its "log-like" function names (`ltmath.dtx`), and `amsmath` for `\dfrac`, `\tfrac`, and `\text`, with the `\lt`-style aliases being MathJax and KaTeX extensions. The commands for what goes over and under are from the kernel and `amsmath`, apart from `\overbracket` and `\underbracket`, which are from `mathtools`. `\epsilon` is the lunate form U+03F5 and `\varepsilon` is U+03B5; `\phi` is U+03D5 and `\varphi` is U+03C6, following the `unicode-math` symbol table. `\varnothing`, `\smallsetminus`, `\nsubseteq`, and `\nsupseteq` are from `amssymb`, and `\implies` and `\impliedby` from `amsmath`. They are read, and what is written needs no package.
pub(crate) static COMMANDS: &[(&str, CommandKind)] = &[
	("alpha", CommandKind::Identifier("α")),
	("beta", CommandKind::Identifier("β")),
	("gamma", CommandKind::Identifier("γ")),
	("delta", CommandKind::Identifier("δ")),
	("epsilon", CommandKind::Identifier("ϵ")),
	("varepsilon", CommandKind::Identifier("ε")),
	("zeta", CommandKind::Identifier("ζ")),
	("eta", CommandKind::Identifier("η")),
	("theta", CommandKind::Identifier("θ")),
	("iota", CommandKind::Identifier("ι")),
	("kappa", CommandKind::Identifier("κ")),
	("lambda", CommandKind::Identifier("λ")),
	("mu", CommandKind::Identifier("μ")),
	("nu", CommandKind::Identifier("ν")),
	("xi", CommandKind::Identifier("ξ")),
	("omicron", CommandKind::Identifier("ο")),
	("pi", CommandKind::Identifier("π")),
	("rho", CommandKind::Identifier("ρ")),
	("sigma", CommandKind::Identifier("σ")),
	("tau", CommandKind::Identifier("τ")),
	("upsilon", CommandKind::Identifier("υ")),
	("phi", CommandKind::Identifier("ϕ")),
	("varphi", CommandKind::Identifier("φ")),
	("chi", CommandKind::Identifier("χ")),
	("psi", CommandKind::Identifier("ψ")),
	("omega", CommandKind::Identifier("ω")),
	("Gamma", CommandKind::Identifier("Γ")),
	("Delta", CommandKind::Identifier("Δ")),
	("Theta", CommandKind::Identifier("Θ")),
	("Lambda", CommandKind::Identifier("Λ")),
	("Xi", CommandKind::Identifier("Ξ")),
	("Pi", CommandKind::Identifier("Π")),
	("Sigma", CommandKind::Identifier("Σ")),
	("Upsilon", CommandKind::Identifier("Υ")),
	("Phi", CommandKind::Identifier("Φ")),
	("Psi", CommandKind::Identifier("Ψ")),
	("Omega", CommandKind::Identifier("Ω")),
	("pm", CommandKind::Operator("\u{00B1}")),
	("mp", CommandKind::Operator("\u{2213}")),
	("times", CommandKind::Operator("\u{00D7}")),
	("cdot", CommandKind::Operator("\u{22C5}")),
	("div", CommandKind::Operator("\u{00F7}")),
	("le", CommandKind::Operator("\u{2264}")),
	("leq", CommandKind::Operator("\u{2264}")),
	("ge", CommandKind::Operator("\u{2265}")),
	("geq", CommandKind::Operator("\u{2265}")),
	("ne", CommandKind::Operator("\u{2260}")),
	("neq", CommandKind::Operator("\u{2260}")),
	("prime", CommandKind::Operator("\u{2032}")),
	("ldots", CommandKind::Operator("\u{2026}")),
	("dots", CommandKind::Operator("\u{2026}")),
	("cdots", CommandKind::Operator("\u{22EF}")),
	("lt", CommandKind::Operator("<")),
	("gt", CommandKind::Operator(">")),
	("cup", CommandKind::Operator("\u{222A}")),
	("cap", CommandKind::Operator("\u{2229}")),
	("setminus", CommandKind::Operator("\u{2216}")),
	("smallsetminus", CommandKind::Operator("\u{2216}")),
	("oplus", CommandKind::Operator("\u{2295}")),
	("ominus", CommandKind::Operator("\u{2296}")),
	("otimes", CommandKind::Operator("\u{2297}")),
	("odot", CommandKind::Operator("\u{2299}")),
	("backslash", CommandKind::Operator("\u{2216}")),
	("in", CommandKind::Operator("\u{2208}")),
	("notin", CommandKind::Operator("\u{2209}")),
	("ni", CommandKind::Operator("\u{220B}")),
	("owns", CommandKind::Operator("\u{220B}")),
	("subset", CommandKind::Operator("\u{2282}")),
	("supset", CommandKind::Operator("\u{2283}")),
	("subseteq", CommandKind::Operator("\u{2286}")),
	("supseteq", CommandKind::Operator("\u{2287}")),
	("nsubseteq", CommandKind::Operator("\u{2288}")),
	("nsupseteq", CommandKind::Operator("\u{2289}")),
	("mid", CommandKind::Operator("\u{2223}")),
	("colon", CommandKind::Operator(":")),
	("forall", CommandKind::Operator("\u{2200}")),
	("exists", CommandKind::Operator("\u{2203}")),
	("nexists", CommandKind::Operator("\u{2204}")),
	("neg", CommandKind::Operator("\u{00AC}")),
	("lnot", CommandKind::Operator("\u{00AC}")),
	("land", CommandKind::Operator("\u{2227}")),
	("wedge", CommandKind::Operator("\u{2227}")),
	("lor", CommandKind::Operator("\u{2228}")),
	("vee", CommandKind::Operator("\u{2228}")),
	("sim", CommandKind::Operator("\u{223C}")),
	("to", CommandKind::Operator("\u{2192}")),
	("rightarrow", CommandKind::Operator("\u{2192}")),
	("leftarrow", CommandKind::Operator("\u{2190}")),
	("gets", CommandKind::Operator("\u{2190}")),
	("leftrightarrow", CommandKind::Operator("\u{2194}")),
	("uparrow", CommandKind::Operator("\u{2191}")),
	("downarrow", CommandKind::Operator("\u{2193}")),
	("updownarrow", CommandKind::Operator("\u{2195}")),
	("Rightarrow", CommandKind::Operator("\u{21D2}")),
	("Leftarrow", CommandKind::Operator("\u{21D0}")),
	("Leftrightarrow", CommandKind::Operator("\u{21D4}")),
	("mapsto", CommandKind::Operator("\u{21A6}")),
	("longrightarrow", CommandKind::Operator("\u{27F6}")),
	("longleftarrow", CommandKind::Operator("\u{27F5}")),
	("longleftrightarrow", CommandKind::Operator("\u{27F7}")),
	("Longrightarrow", CommandKind::Operator("\u{27F9}")),
	("implies", CommandKind::Operator("\u{27F9}")),
	("Longleftarrow", CommandKind::Operator("\u{27F8}")),
	("impliedby", CommandKind::Operator("\u{27F8}")),
	("iff", CommandKind::Operator("\u{27FA}")),
	("Longleftrightarrow", CommandKind::Operator("\u{27FA}")),
	("longmapsto", CommandKind::Operator("\u{27FC}")),
	("equiv", CommandKind::Operator("\u{2261}")),
	("approx", CommandKind::Operator("\u{2248}")),
	("cong", CommandKind::Operator("\u{2245}")),
	("ncong", CommandKind::Operator("\u{2247}")),
	("simeq", CommandKind::Operator("\u{2243}")),
	("nsim", CommandKind::Operator("\u{2241}")),
	("leqq", CommandKind::Operator("\u{2266}")),
	("geqq", CommandKind::Operator("\u{2267}")),
	("lesssim", CommandKind::Operator("\u{2272}")),
	("gtrsim", CommandKind::Operator("\u{2273}")),
	("subseteqq", CommandKind::Operator("\u{2AC5}")),
	("supseteqq", CommandKind::Operator("\u{2AC6}")),
	("doteq", CommandKind::Operator("\u{2250}")),
	("doteqdot", CommandKind::Operator("\u{2251}")),
	("Doteq", CommandKind::Operator("\u{2251}")),
	("circeq", CommandKind::Operator("\u{2257}")),
	("triangleq", CommandKind::Operator("\u{225C}")),
	("propto", CommandKind::Operator("\u{221D}")),
	("varpropto", CommandKind::Operator("\u{221D}")),
	("parallel", CommandKind::Operator("\u{2225}")),
	("nparallel", CommandKind::Operator("\u{2226}")),
	("perp", CommandKind::Operator("\u{27C2}")),
	("bot", CommandKind::Operator("\u{27C2}")),
	("nless", CommandKind::Operator("\u{226E}")),
	("ngtr", CommandKind::Operator("\u{226F}")),
	("nleq", CommandKind::Operator("\u{2270}")),
	("ngeq", CommandKind::Operator("\u{2271}")),
	("ll", CommandKind::Operator("\u{226A}")),
	("gg", CommandKind::Operator("\u{226B}")),
	("therefore", CommandKind::Operator("\u{2234}")),
	("because", CommandKind::Operator("\u{2235}")),
	("ast", CommandKind::Operator("\u{2217}")),
	("Uparrow", CommandKind::Operator("\u{21D1}")),
	("Downarrow", CommandKind::Operator("\u{21D3}")),
	("Updownarrow", CommandKind::Operator("\u{21D5}")),
	("nearrow", CommandKind::Operator("\u{2197}")),
	("searrow", CommandKind::Operator("\u{2198}")),
	("nwarrow", CommandKind::Operator("\u{2196}")),
	("swarrow", CommandKind::Operator("\u{2199}")),
	("rightleftarrows", CommandKind::Operator("\u{21C4}")),
	("rightleftharpoons", CommandKind::Operator("\u{21CC}")),
	("leftrightharpoons", CommandKind::Operator("\u{21CB}")),
	("leftrightarrows", CommandKind::Operator("\u{21C6}")),
	("rightrightarrows", CommandKind::Operator("\u{21C9}")),
	("leftleftarrows", CommandKind::Operator("\u{21C7}")),
	("rightharpoonup", CommandKind::Operator("\u{21C0}")),
	("rightharpoondown", CommandKind::Operator("\u{21C1}")),
	("leftharpoonup", CommandKind::Operator("\u{21BC}")),
	("leftharpoondown", CommandKind::Operator("\u{21BD}")),
	("mapsfrom", CommandKind::Operator("\u{21A4}")),
	("longmapsfrom", CommandKind::Operator("\u{27FB}")),
	("nrightarrow", CommandKind::Operator("\u{219B}")),
	("nleftarrow", CommandKind::Operator("\u{219A}")),
	("nleftrightarrow", CommandKind::Operator("\u{21AE}")),
	("nRightarrow", CommandKind::Operator("\u{21CF}")),
	("nLeftarrow", CommandKind::Operator("\u{21CD}")),
	("nLeftrightarrow", CommandKind::Operator("\u{21CE}")),
	("not", CommandKind::Not),
	("sum", CommandKind::Operator("\u{2211}")),
	("prod", CommandKind::Operator("\u{220F}")),
	("bigcap", CommandKind::Operator("\u{22C2}")),
	("bigcup", CommandKind::Operator("\u{22C3}")),
	("bigwedge", CommandKind::Operator("\u{22C0}")),
	("bigvee", CommandKind::Operator("\u{22C1}")),
	("int", CommandKind::Operator("\u{222B}")),
	("iint", CommandKind::Operator("\u{222C}")),
	("iiint", CommandKind::Operator("\u{222D}")),
	("oint", CommandKind::Operator("\u{222E}")),
	("circ", CommandKind::Operator("\u{2218}")),
	("frown", CommandKind::Operator("\u{2312}")),
	("smile", CommandKind::Operator("\u{2323}")),
	("infty", CommandKind::Identifier("\u{221E}")),
	("partial", CommandKind::Identifier("\u{2202}")),
	("nabla", CommandKind::Identifier("\u{2207}")),
	("%", CommandKind::Operator("%")),
	("&", CommandKind::Operator("&")),
	("$", CommandKind::Identifier("$")),
	("pounds", CommandKind::Identifier("\u{A3}")),
	("yen", CommandKind::Identifier("\u{A5}")),
	("angle", CommandKind::Identifier("\u{2220}")),
	("triangle", CommandKind::Identifier("\u{25B3}")),
	("square", CommandKind::Identifier("\u{25A1}")),
	("Box", CommandKind::Identifier("\u{25A1}")),
	("bigcirc", CommandKind::Identifier("\u{25CB}")),
	("lozenge", CommandKind::Identifier("\u{25CA}")),
	("Diamond", CommandKind::Identifier("\u{25CA}")),
	("blacktriangle", CommandKind::Identifier("\u{25B2}")),
	("blacksquare", CommandKind::Identifier("\u{25A0}")),
	// Where a command is for one letter and another is for something wider, the one for a letter comes first.
	("bar", CommandKind::Accent(Slot::Over, sym::MACRON)),
	("overline", CommandKind::Accent(Slot::Over, sym::MACRON)),
	("underline", CommandKind::Accent(Slot::Under, sym::MACRON)),
	("hat", CommandKind::Accent(Slot::Over, sym::HAT)),
	("widehat", CommandKind::Accent(Slot::Over, sym::HAT)),
	("check", CommandKind::Accent(Slot::Over, sym::CARON)),
	("tilde", CommandKind::Accent(Slot::Over, sym::TILDE)),
	("widetilde", CommandKind::Accent(Slot::Over, sym::TILDE)),
	("dot", CommandKind::Accent(Slot::Over, sym::ONE_DOT)),
	("ddot", CommandKind::Accent(Slot::Over, sym::TWO_DOTS)),
	("dddot", CommandKind::Accent(Slot::Over, sym::THREE_DOTS)),
	("mathring", CommandKind::Accent(Slot::Over, sym::RING)),
	("vec", CommandKind::Accent(Slot::Over, sym::RIGHT_ARROW)),
	("overrightarrow", CommandKind::Accent(Slot::Over, sym::RIGHT_ARROW)),
	("overleftarrow", CommandKind::Accent(Slot::Over, sym::LEFT_ARROW)),
	("overleftrightarrow", CommandKind::Accent(Slot::Over, sym::TWO_WAY_ARROW)),
	("underrightarrow", CommandKind::Accent(Slot::Under, sym::RIGHT_ARROW)),
	("underleftarrow", CommandKind::Accent(Slot::Under, sym::LEFT_ARROW)),
	("underleftrightarrow", CommandKind::Accent(Slot::Under, sym::TWO_WAY_ARROW)),
	("overbrace", CommandKind::Accent(Slot::Over, sym::BRACE_OVER)),
	("underbrace", CommandKind::Accent(Slot::Under, sym::BRACE_UNDER)),
	("overbracket", CommandKind::Accent(Slot::Over, sym::BRACKET_OVER)),
	("underbracket", CommandKind::Accent(Slot::Under, sym::BRACKET_UNDER)),
	("underaccent", CommandKind::UnderAccent),
	("overset", CommandKind::Place(Slot::Over)),
	("stackrel", CommandKind::Place(Slot::Over)),
	("underset", CommandKind::Place(Slot::Under)),
	("varlimsup", CommandKind::Limit(Slot::Over)),
	("varliminf", CommandKind::Limit(Slot::Under)),
	("limits", CommandKind::Limits(true)),
	("nolimits", CommandKind::Limits(false)),
	("emptyset", CommandKind::Identifier("\u{2205}")),
	("varnothing", CommandKind::Identifier("\u{2205}")),
	// The function names of `crate::symbols::FUNCTION_NAMES`. Each command has the name of its function, and `mod` has another.
	("arccos", CommandKind::Function("arccos")),
	("arcsin", CommandKind::Function("arcsin")),
	("arctan", CommandKind::Function("arctan")),
	("arg", CommandKind::Function("arg")),
	("cos", CommandKind::Function("cos")),
	("cosh", CommandKind::Function("cosh")),
	("cot", CommandKind::Function("cot")),
	("coth", CommandKind::Function("coth")),
	("csc", CommandKind::Function("csc")),
	("det", CommandKind::Function("det")),
	("exp", CommandKind::Function("exp")),
	("inf", CommandKind::Function("inf")),
	("lim", CommandKind::Function("lim")),
	("ln", CommandKind::Function("ln")),
	("log", CommandKind::Function("log")),
	("max", CommandKind::Function("max")),
	("min", CommandKind::Function("min")),
	// The first command for each is the one that is written; `\mod` is from `amsmath`.
	("bmod", CommandKind::Function("mod")),
	("mod", CommandKind::Function("mod")),
	("sec", CommandKind::Function("sec")),
	("sin", CommandKind::Function("sin")),
	("sinh", CommandKind::Function("sinh")),
	("sup", CommandKind::Function("sup")),
	("tan", CommandKind::Function("tan")),
	("tanh", CommandKind::Function("tanh")),
	("{", CommandKind::Open("{")),
	("lbrace", CommandKind::Open("{")),
	("}", CommandKind::Close("}")),
	("rbrace", CommandKind::Close("}")),
	("lbrack", CommandKind::Open("[")),
	("rbrack", CommandKind::Close("]")),
	("lparen", CommandKind::Open("(")),
	("rparen", CommandKind::Close(")")),
	("langle", CommandKind::Open(crate::symbols::OPEN_ANGLE)),
	("rangle", CommandKind::Close(crate::symbols::CLOSE_ANGLE)),
	("lfloor", CommandKind::Open(crate::symbols::OPEN_FLOOR)),
	("rfloor", CommandKind::Close(crate::symbols::CLOSE_FLOOR)),
	("lceil", CommandKind::Open(crate::symbols::OPEN_CEILING)),
	("rceil", CommandKind::Close(crate::symbols::CLOSE_CEILING)),
	("pmod", CommandKind::Modulus),
	// The first command for each face is the one that is written.
	("mathbf", CommandKind::Face(Face::Bold)),
	("boldsymbol", CommandKind::Face(Face::Bold)),
	("bm", CommandKind::Face(Face::Bold)),
	("mathbb", CommandKind::Face(Face::DoubleStruck)),
	("mathcal", CommandKind::Face(Face::Script)),
	("mathscr", CommandKind::Face(Face::Script)),
	("mathfrak", CommandKind::Face(Face::Fraktur)),
	("mathsf", CommandKind::Face(Face::SansSerif)),
	("operatorname", CommandKind::OperatorName),
	("mathrm", CommandKind::Plain),
	("mathup", CommandKind::Plain),
	("mathit", CommandKind::Plain),
	("mathtt", CommandKind::Monospace),
	("frac", CommandKind::Fraction),
	("dfrac", CommandKind::Fraction),
	("tfrac", CommandKind::Fraction),
	("binom", CommandKind::Binomial),
	("dbinom", CommandKind::Binomial),
	("tbinom", CommandKind::Binomial),
	("genfrac", CommandKind::GeneralFraction),
	("sqrt", CommandKind::Root),
	("text", CommandKind::Text),
	("textrm", CommandKind::Text),
	("mbox", CommandKind::Text),
	("left", CommandKind::Sizing(Side::Left)),
	("right", CommandKind::Sizing(Side::Right)),
	("label", CommandKind::Label),
	("tag", CommandKind::Tag),
	("nonumber", CommandKind::NoNumber),
	("notag", CommandKind::NoNumber),
	("begin", CommandKind::Begin),
	("end", CommandKind::End),
	("hline", CommandKind::InTable(0)),
	("cline", CommandKind::InTable(1)),
	("multicolumn", CommandKind::InTable(3)),
	("intertext", CommandKind::InTable(1)),
	("vert", CommandKind::Bar(crate::symbols::BAR, Side::Either)),
	("|", CommandKind::Bar(crate::symbols::DOUBLE_BAR, Side::Either)),
	("Vert", CommandKind::Bar(crate::symbols::DOUBLE_BAR, Side::Either)),
	("lVert", CommandKind::Bar(crate::symbols::DOUBLE_BAR, Side::Left)),
	("rVert", CommandKind::Bar(crate::symbols::DOUBLE_BAR, Side::Right)),
	("lvert", CommandKind::Bar(crate::symbols::BAR, Side::Left)),
	("rvert", CommandKind::Bar(crate::symbols::BAR, Side::Right)),
	(",", CommandKind::Spacing),
	(":", CommandKind::Spacing),
	(";", CommandKind::Spacing),
	("!", CommandKind::Spacing),
	(" ", CommandKind::Spacing),
	("quad", CommandKind::Spacing),
	("qquad", CommandKind::Spacing),
];

/// How the columns of an environment are set.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Columns {
	/// All in the middle.
	Centered,
	/// All at the left.
	Left,
	/// At the right and at the left by turns, with the signs of equations lined up between them.
	ByTurns,
	/// At the right, in the middle, and at the left: the two sides of an equation and its sign.
	Equation,
	/// As the argument after the name has them.
	Given,
}

/// The environments that are read as a table: the name of each, the delimiters it prints, and how its columns are set. They are those of `amsmath`, with `array` and `eqnarray` from the LaTeX2e kernel, and `dcases`, `rcases`, `drcases`, and the small matrices with delimiters from `mathtools`. `\\begin{align}` and the like are a formula of their own in LaTeX and cannot be in one, so they are read and never written.
pub(crate) static TABLES: &[(&str, &str, &str, Columns)] = &[
	("matrix", "", "", Columns::Centered),
	("pmatrix", "(", ")", Columns::Centered),
	("bmatrix", "[", "]", Columns::Centered),
	("Bmatrix", "{", "}", Columns::Centered),
	("vmatrix", crate::symbols::BAR, crate::symbols::BAR, Columns::Centered),
	("Vmatrix", crate::symbols::DOUBLE_BAR, crate::symbols::DOUBLE_BAR, Columns::Centered),
	("cases", "{", "", Columns::Left),
	("aligned", "", "", Columns::ByTurns),
	("array", "", "", Columns::Given),
	("smallmatrix", "", "", Columns::Centered),
	("psmallmatrix", "(", ")", Columns::Centered),
	("bsmallmatrix", "[", "]", Columns::Centered),
	("Bsmallmatrix", "{", "}", Columns::Centered),
	("vsmallmatrix", crate::symbols::BAR, crate::symbols::BAR, Columns::Centered),
	("Vsmallmatrix", crate::symbols::DOUBLE_BAR, crate::symbols::DOUBLE_BAR, Columns::Centered),
	("dcases", "{", "", Columns::Left),
	("rcases", "", "}", Columns::Left),
	("drcases", "", "}", Columns::Left),
	("split", "", "", Columns::ByTurns),
	("align", "", "", Columns::ByTurns),
	("align*", "", "", Columns::ByTurns),
	("flalign", "", "", Columns::ByTurns),
	("flalign*", "", "", Columns::ByTurns),
	("gathered", "", "", Columns::Centered),
	("gather", "", "", Columns::Centered),
	("gather*", "", "", Columns::Centered),
	("eqnarray", "", "", Columns::Equation),
	("eqnarray*", "", "", Columns::Equation),
];

/// The environments that are written, each with its `\begin` and its `\end`.
pub(crate) static WRITTEN_TABLES: &[(&str, &str, &str)] = &[
	("matrix", "\\begin{matrix}", "\\end{matrix}"),
	("pmatrix", "\\begin{pmatrix}", "\\end{pmatrix}"),
	("bmatrix", "\\begin{bmatrix}", "\\end{bmatrix}"),
	("Bmatrix", "\\begin{Bmatrix}", "\\end{Bmatrix}"),
	("vmatrix", "\\begin{vmatrix}", "\\end{vmatrix}"),
	("Vmatrix", "\\begin{Vmatrix}", "\\end{Vmatrix}"),
	("cases", "\\begin{cases}", "\\end{cases}"),
	("aligned", "\\begin{aligned}", "\\end{aligned}"),
	("array", "\\begin{array}", "\\end{array}"),
];

/// Looks a command up by name.
pub(crate) fn command(name: &str) -> Option<CommandKind> {
	COMMANDS.iter().find(|(n, _)| *n == name).map(|&(_, kind)| kind)
}

/// True if some command's name begins with `prefix` and is longer.
pub(crate) fn is_command_prefix(prefix: &str) -> bool {
	// `\degree` is no kind of command: the parser reads it as it does the character.
	let names = COMMANDS.iter().map(|&(name, _)| name).chain(["degree"]);
	names.into_iter().any(|name| name.len() > prefix.len() && name.starts_with(prefix))
}

/// The command that writes the letter `c`, if there is one.
pub(crate) fn command_for_identifier(c: &str) -> Option<&'static str> {
	COMMANDS.iter().find(|(_, kind)| matches!(kind, CommandKind::Identifier(i) if *i == c)).map(|&(n, _)| n)
}

/// The command that writes the function name `name`.
pub(crate) fn command_for_function(name: &str) -> Option<&'static str> {
	COMMANDS.iter().find(|(_, kind)| matches!(kind, CommandKind::Function(f) if *f == name)).map(|&(n, _)| n)
}

/// The command that puts a letter in `face`. `\mathbf` does nothing to a Greek letter, so a bold one is written with `\boldsymbol`.
pub(crate) fn command_for_face(face: Face, greek: bool) -> &'static str {
	if face == Face::Bold && greek {
		return "boldsymbol";
	}
	COMMANDS.iter().find(|(_, kind)| *kind == CommandKind::Face(face)).map_or("mathbf", |&(name, _)| name)
}

/// The command that writes the operator `c`, if there is one.
pub(crate) fn command_for_operator(c: &str) -> Option<&'static str> {
	COMMANDS.iter().find(|(_, kind)| matches!(kind, CommandKind::Operator(o) if *o == c)).map(|&(n, _)| n)
}

/// The command that puts `sign` over or under its argument. With `letter`, the argument is one letter or digit.
pub(crate) fn command_for_accent(place: Slot, sign: &str, letter: bool) -> Option<&'static str> {
	let mut names = COMMANDS
		.iter()
		.filter(|(_, kind)| matches!(kind, CommandKind::Accent(slot, s) if *slot == place && *s == sign))
		.map(|&(name, _)| name);
	let first = names.next();
	if letter { first } else { names.next().or(first) }
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn names_are_unique() {
		for (i, (a, _)) in COMMANDS.iter().enumerate() {
			for (b, _) in &COMMANDS[i + 1..] {
				assert_ne!(a, b);
			}
		}
	}

	#[test]
	fn every_function_name_has_its_command() {
		for &name in crate::symbols::FUNCTION_NAMES {
			assert_eq!(command(name), Some(CommandKind::Function(name)), "\\{name}");
		}
		let functions = COMMANDS.iter().filter(|(_, kind)| matches!(kind, CommandKind::Function(_))).count();
		// `mod` has two.
		assert_eq!(functions, crate::symbols::FUNCTION_NAMES.len() + 1);
		assert_eq!(command_for_function("mod"), Some("bmod"));
		assert_eq!(command_for_function("sin"), Some("sin"));
	}

	#[test]
	fn lookups() {
		assert_eq!(command("alpha"), Some(CommandKind::Identifier("α")));
		assert_eq!(command("nosuch"), None);
		assert_eq!(command_for_identifier("α"), Some("alpha"));
		assert_eq!(command_for_identifier("ε"), Some("varepsilon"));
		assert_eq!(command_for_identifier("ϵ"), Some("epsilon"));
		assert_eq!(command_for_identifier("x"), None);
		assert_eq!(command_for_operator("\u{2264}"), Some("le"));
		assert_eq!(command_for_operator("+"), None);
		assert!(is_command_prefix("fra"));
		assert!(is_command_prefix("degre") && !is_command_prefix("degree"));
		assert!(is_command_prefix("le"), "\\le is a prefix of \\left and \\leq");
		assert!(!is_command_prefix("frac"));
		assert!(!is_command_prefix("zzz"));
	}
}
