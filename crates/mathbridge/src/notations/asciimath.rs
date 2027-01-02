//! AsciiMath.
//!
//! The notation of <https://asciimath.org>, as its reference implementation, `ASCIIMathML.js`, reads it. The symbol table there says what each name is, the parser there says how far a fraction line or a radical reaches, and this module follows both. `docs/coverage.md` lists what is supported.
//!
//! * This file: the options and the symbol table, as data.
//! * `lexer`: cuts the text into symbols, the longest that fits first. The renderer uses it too, to see that what it writes is cut the same way.
//! * `parser`: recursive descent, after the grammar that the site publishes.
//! * `render`: a tree walk.

mod lexer;
mod parser;
mod render;

pub use super::options::AsciiMathOptions;
use crate::{
	Options, Parsed, Rendered, faces, symbols as sym,
	tree::{Node, Slot},
};

pub(crate) fn parse(input: &str, options: &Options) -> Parsed {
	parser::parse(input, options)
}

pub(crate) fn render(tree: &Node, options: &Options) -> Rendered {
	render::render(tree, options)
}

/// What comes after a symbol that the tree has nothing for, as far as its reach goes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Takes {
	/// Nothing: it is a sign.
	Nothing,
	/// One argument, without the brackets around it, like `bb`.
	Argument,
	/// What a function applies to, like `sin`.
	Function,
	/// An attribute in brackets, and then one argument, like `color`.
	Attribute,
}

/// What a symbol is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Symbol {
	/// A letter, given as the character the tree stores.
	Identifier(&'static str),
	/// An operator or relation.
	Operator(&'static str),
	/// A function name, or one of the letters `f` and `g`, which what comes after it belongs to: `sin x/2` is all one fraction.
	Function(&'static str),
	/// The name of a function that is not, which has its limits under it.
	LimitName(&'static str),
	/// `dx`, `dy`, `dz`, and `dt`: two letters that stay together.
	Differential(char),
	/// `(`, `[`, `{`, and `(:`.
	Open(&'static str),
	/// `)`, `]`, `}`, and `:)`.
	Close(&'static str),
	/// `{:`, which groups and prints nothing.
	OpenInvisible,
	/// `:}`.
	CloseInvisible,
	/// `|`, which may face either way or neither.
	Bar,
	/// `:|:`, which is never one of a pair.
	SingleBar,
	/// `|:`, and the left brackets of a floor and a ceiling. Unlike [`Symbol::Open`], they stay in the tree around an argument.
	LeftSign(&'static str),
	/// `:|`, and the right brackets of a floor and a ceiling.
	RightSign(&'static str),
	/// `/`.
	Over,
	/// `_`.
	Sub,
	/// `^`.
	Sup,
	/// `'`.
	Prime,
	/// `°`, which is a ring in a superscript in the tree.
	Degree,
	/// Characters that are a script, such as `²` and `₁₂`. True for a superscript.
	Script(bool),
	Sqrt,
	Root,
	Frac,
	/// `abs`, `norm`, `floor`, and `ceil`, whose argument goes between this sign and the one that closes it.
	Abs(&'static str),
	/// A symbol that puts a sign over or under its one argument.
	Accent(Slot, &'static str),
	/// `bb` and its like, which put the letters of their one argument in a typeface.
	Face(faces::Face),
	/// `mathit`, whose letters are the plain ones.
	Plain,
	/// `tt`, whose letters are read as plain, which is reported: neither braille code has a sign for this typeface.
	Monospace,
	/// `overset`, `underset`, and `stackrel`, whose first argument goes over or under their second.
	Place(Slot),
	/// A word that needs no quotation marks.
	Word(&'static str),
	/// `text`, whose argument is words and not mathematics.
	Text,
	/// Explicit spacing, which is not notation.
	Space,
	/// Explicit spacing with its width in brackets.
	WideSpace,
	/// A symbol that the tree has nothing for.
	Unsupported(Takes),
}

use Symbol::*;

/// The symbols of AsciiMath. Where several give the same character, the first is the one the renderer writes.
///
/// Source: `AMsymbols` in `ASCIIMathML.js` 2.5.2, with both the AsciiMath name and the TeX one where it has two. Three of its characters are given here as the ones the tree has for them: `frown` is U+2312, `**` is `*`, and `varepsilon` is the same letter as `epsilon`, which print draws alike.
#[rustfmt::skip]
static SYMBOLS: &[(&str, Symbol)] = &[
	("alpha", Identifier("α")),
	("beta", Identifier("β")),
	("chi", Identifier("χ")),
	("delta", Identifier("δ")),
	("Delta", Identifier("Δ")),
	("epsilon", Identifier("ε")), ("epsi", Identifier("ε")), ("varepsilon", Identifier("ε")),
	("eta", Identifier("η")),
	("gamma", Identifier("γ")),
	("Gamma", Identifier("Γ")),
	("iota", Identifier("ι")),
	("kappa", Identifier("κ")),
	("lambda", Identifier("λ")), ("lamda", Identifier("λ")),
	("Lambda", Identifier("Λ")), ("Lamda", Identifier("Λ")),
	("mu", Identifier("μ")),
	("nu", Identifier("ν")),
	("omega", Identifier("ω")),
	("Omega", Identifier("Ω")),
	("phi", Identifier("ϕ")),
	("varphi", Identifier("φ")),
	("Phi", Identifier("Φ")),
	("pi", Identifier("π")),
	("Pi", Identifier("Π")),
	("psi", Identifier("ψ")),
	("Psi", Identifier("Ψ")),
	("rho", Identifier("ρ")),
	("sigma", Identifier("σ")),
	("Sigma", Identifier("Σ")),
	("tau", Identifier("τ")),
	("theta", Identifier("θ")),
	("vartheta", Identifier("ϑ")),
	("Theta", Identifier("Θ")),
	("upsilon", Identifier("υ")),
	("xi", Identifier("ξ")),
	("Xi", Identifier("Ξ")),
	("zeta", Identifier("ζ")),
	("O/", Identifier(sym::EMPTY_SET)), ("emptyset", Identifier(sym::EMPTY_SET)),
	("oo", Identifier(sym::INFINITY)), ("infty", Identifier(sym::INFINITY)),
	// Operations.
	("*", Operator(sym::DOT)), ("cdot", Operator(sym::DOT)),
	("**", Operator(sym::ASTERISK)), ("ast", Operator(sym::ASTERISK)),
	("//", Operator(sym::SLASH)),
	("\\\\", Operator(sym::SET_MINUS)), ("setminus", Operator(sym::SET_MINUS)), ("backslash", Operator(sym::SET_MINUS)),
	("xx", Operator(sym::TIMES)), ("times", Operator(sym::TIMES)),
	("-:", Operator(sym::DIVIDE)), ("div", Operator(sym::DIVIDE)), ("divide", Operator(sym::DIVIDE)),
	("@", Operator(sym::RING)), ("circ", Operator(sym::RING)),
	("sum", Operator(sym::SUM)),
	("prod", Operator(sym::PRODUCT)),
	("^^", Operator(sym::AND)), ("wedge", Operator(sym::AND)),
	("^^^", Operator(sym::BIG_AND)), ("bigwedge", Operator(sym::BIG_AND)),
	("vv", Operator(sym::OR)), ("vee", Operator(sym::OR)),
	("vvv", Operator(sym::BIG_OR)), ("bigvee", Operator(sym::BIG_OR)),
	("nn", Operator(sym::INTERSECTION)), ("cap", Operator(sym::INTERSECTION)),
	("nnn", Operator(sym::BIG_INTERSECTION)), ("bigcap", Operator(sym::BIG_INTERSECTION)),
	("uu", Operator(sym::UNION)), ("cup", Operator(sym::UNION)),
	("uuu", Operator(sym::BIG_UNION)), ("bigcup", Operator(sym::BIG_UNION)),
	("+-", Operator(sym::PLUS_MINUS)), ("pm", Operator(sym::PLUS_MINUS)),
	("-+", Operator(sym::MINUS_PLUS)), ("mp", Operator(sym::MINUS_PLUS)),
	("int", Operator(sym::INTEGRAL)),
	("oint", Operator(sym::CONTOUR_INTEGRAL)),
	("o+", Operator(sym::CIRCLED_PLUS)), ("oplus", Operator(sym::CIRCLED_PLUS)),
	("o-", Operator(sym::CIRCLED_MINUS)), ("ominus", Operator(sym::CIRCLED_MINUS)),
	("ox", Operator(sym::CIRCLED_TIMES)), ("otimes", Operator(sym::CIRCLED_TIMES)),
	("o.", Operator(sym::CIRCLED_DOT)), ("odot", Operator(sym::CIRCLED_DOT)),
	// Relations.
	("<", Operator(sym::LESS)), ("lt", Operator(sym::LESS)),
	(">", Operator(sym::GREATER)), ("gt", Operator(sym::GREATER)),
	("!=", Operator(sym::NOT_EQUAL)), ("ne", Operator(sym::NOT_EQUAL)),
	("<=", Operator(sym::LESS_EQUAL)), ("le", Operator(sym::LESS_EQUAL)),
	("lt=", Operator(sym::LESS_EQUAL)), ("leq", Operator(sym::LESS_EQUAL)),
	(">=", Operator(sym::GREATER_EQUAL)), ("ge", Operator(sym::GREATER_EQUAL)),
	("gt=", Operator(sym::GREATER_EQUAL)), ("geq", Operator(sym::GREATER_EQUAL)),
	("in", Operator(sym::ELEMENT)),
	("!in", Operator(sym::NOT_ELEMENT)), ("notin", Operator(sym::NOT_ELEMENT)),
	("sub", Operator(sym::SUBSET)), ("subset", Operator(sym::SUBSET)),
	("!sub", Operator(sym::NOT_SUBSET)), ("not\\subset", Operator(sym::NOT_SUBSET)), ("notsubset", Operator(sym::NOT_SUBSET)),
	("sup", Operator(sym::SUPERSET)), ("supset", Operator(sym::SUPERSET)),
	("!sup", Operator(sym::NOT_SUPERSET)), ("not\\supset", Operator(sym::NOT_SUPERSET)), ("notsupset", Operator(sym::NOT_SUPERSET)),
	("sube", Operator(sym::SUBSET_EQUAL)), ("subseteq", Operator(sym::SUBSET_EQUAL)),
	("!sube", Operator(sym::NOT_SUBSET_EQUAL)), ("not\\subseteq", Operator(sym::NOT_SUBSET_EQUAL)), ("notsubseteq", Operator(sym::NOT_SUBSET_EQUAL)),
	("supe", Operator(sym::SUPERSET_EQUAL)), ("supseteq", Operator(sym::SUPERSET_EQUAL)),
	("!supe", Operator(sym::NOT_SUPERSET_EQUAL)), ("not\\supseteq", Operator(sym::NOT_SUPERSET_EQUAL)), ("notsupseteq", Operator(sym::NOT_SUPERSET_EQUAL)),
	("~", Operator(sym::TILDE)), ("sim", Operator(sym::TILDE)),
	// Logic.
	("and", Word("and")),
	("or", Word("or")),
	("if", Word("if")),
	("not", Operator(sym::NOT)), ("neg", Operator(sym::NOT)),
	("AA", Operator(sym::FOR_ALL)), ("forall", Operator(sym::FOR_ALL)),
	("EE", Operator(sym::EXISTS)), ("exists", Operator(sym::EXISTS)),
	// Arrows.
	("->", Operator(sym::RIGHT_ARROW)), ("rarr", Operator(sym::RIGHT_ARROW)), ("to", Operator(sym::RIGHT_ARROW)), ("rightarrow", Operator(sym::RIGHT_ARROW)),
	("larr", Operator(sym::LEFT_ARROW)), ("leftarrow", Operator(sym::LEFT_ARROW)),
	("harr", Operator(sym::TWO_WAY_ARROW)), ("leftrightarrow", Operator(sym::TWO_WAY_ARROW)),
	("uarr", Operator(sym::UP_ARROW)), ("uparrow", Operator(sym::UP_ARROW)),
	("darr", Operator(sym::DOWN_ARROW)), ("downarrow", Operator(sym::DOWN_ARROW)),
	("=>", Operator(sym::RIGHT_DOUBLE_ARROW)), ("implies", Operator(sym::RIGHT_DOUBLE_ARROW)), ("rArr", Operator(sym::RIGHT_DOUBLE_ARROW)), ("Rightarrow", Operator(sym::RIGHT_DOUBLE_ARROW)),
	("lArr", Operator(sym::LEFT_DOUBLE_ARROW)), ("Leftarrow", Operator(sym::LEFT_DOUBLE_ARROW)),
	("<=>", Operator(sym::TWO_WAY_DOUBLE_ARROW)), ("iff", Operator(sym::TWO_WAY_DOUBLE_ARROW)), ("hArr", Operator(sym::TWO_WAY_DOUBLE_ARROW)), ("Leftrightarrow", Operator(sym::TWO_WAY_DOUBLE_ARROW)),
	("|->", Operator(sym::MAPS_TO)), ("mapsto", Operator(sym::MAPS_TO)),
	// Brackets.
	("(", Open("(")), ("left(", Open("(")),
	(")", Close(")")), ("right)", Close(")")),
	("[", Open("[")), ("left[", Open("[")),
	("]", Close("]")), ("right]", Close("]")),
	("{", Open("{")),
	("}", Close("}")),
	("{:", OpenInvisible),
	(":}", CloseInvisible),
	("|", Bar),
	(":|:", SingleBar),
	("|:", LeftSign(sym::BAR)),
	(":|", RightSign(sym::BAR)),
	("(:", Open(sym::OPEN_ANGLE)), ("langle", Open(sym::OPEN_ANGLE)), ("<<", Open(sym::OPEN_ANGLE)),
	(":)", Close(sym::CLOSE_ANGLE)), ("rangle", Close(sym::CLOSE_ANGLE)), (">>", Close(sym::CLOSE_ANGLE)),
	// Other signs.
	("...", Operator(sym::ELLIPSIS)), ("ldots", Operator(sym::ELLIPSIS)),
	("cdots", Operator(sym::MIDLINE_ELLIPSIS)),
	("frown", Operator(sym::ARC)),
	("'", Prime), ("prime", Prime),
	("dx", Differential('x')),
	("dy", Differential('y')),
	("dz", Differential('z')),
	("dt", Differential('t')),
	("\\ ", Space), ("quad", Space), ("qquad", Space), ("enspace", Space), ("thinspace", Space),
	("mspace", WideSpace),
	// Function names.
	("f", Function("f")),
	("g", Function("g")),
	("sin", Function("sin")),
	("cos", Function("cos")),
	("tan", Function("tan")),
	("sinh", Function("sinh")),
	("cosh", Function("cosh")),
	("tanh", Function("tanh")),
	("cot", Function("cot")),
	("sec", Function("sec")),
	("csc", Function("csc")),
	("arcsin", Function("arcsin")),
	("arccos", Function("arccos")),
	("arctan", Function("arctan")),
	("coth", Function("coth")),
	("exp", Function("exp")),
	("log", Function("log")),
	("ln", Function("ln")),
	("det", Function("det")),
	("lim", LimitName("lim")),
	("min", LimitName("min")),
	("max", LimitName("max")),
	// What takes arguments.
	("sqrt", Sqrt),
	("root", Root),
	("frac", Frac),
	("/", Over),
	("_", Sub),
	("^", Sup),
	("abs", Abs(sym::BAR)), ("Abs", Abs(sym::BAR)), ("norm", Abs(sym::DOUBLE_BAR)),
	("floor", Abs(sym::OPEN_FLOOR)), ("ceil", Abs(sym::OPEN_CEILING)),
	("overset", Place(Slot::Over)), ("stackrel", Place(Slot::Over)),
	("underset", Place(Slot::Under)),
	("hat", Accent(Slot::Over, sym::HAT)),
	("bar", Accent(Slot::Over, sym::MACRON)), ("overline", Accent(Slot::Over, sym::MACRON)),
	("vec", Accent(Slot::Over, sym::RIGHT_ARROW)),
	("dot", Accent(Slot::Over, sym::ONE_DOT)),
	("ddot", Accent(Slot::Over, sym::TWO_DOTS)),
	("tilde", Accent(Slot::Over, sym::TILDE)),
	("overarc", Accent(Slot::Over, sym::ARC)), ("overparen", Accent(Slot::Over, sym::ARC)),
	("ul", Accent(Slot::Under, sym::MACRON)), ("underline", Accent(Slot::Under, sym::MACRON)),
	("ubrace", Accent(Slot::Under, sym::BRACE_UNDER)), ("underbrace", Accent(Slot::Under, sym::BRACE_UNDER)),
	("obrace", Accent(Slot::Over, sym::BRACE_OVER)), ("overbrace", Accent(Slot::Over, sym::BRACE_OVER)),
	("text", Text), ("mbox", Text),
	("CC", Identifier("ℂ")), ("NN", Identifier("ℕ")), ("QQ", Identifier("ℚ")), ("RR", Identifier("ℝ")), ("ZZ", Identifier("ℤ")),
	// The first name for each face is the one that is written.
	("bb", Face(faces::Face::Bold)), ("mathbf", Face(faces::Face::Bold)),
	("bbb", Face(faces::Face::DoubleStruck)), ("mathbb", Face(faces::Face::DoubleStruck)),
	("cc", Face(faces::Face::Script)), ("mathcal", Face(faces::Face::Script)),
	("fr", Face(faces::Face::Fraktur)), ("mathfrak", Face(faces::Face::Fraktur)),
	("sf", Face(faces::Face::SansSerif)), ("mathsf", Face(faces::Face::SansSerif)),
	("mathit", Plain), ("italic", Plain),
	("tt", Monospace), ("mathtt", Monospace),
	// What the tree has nothing for.
	("color", Unsupported(Takes::Attribute)), ("class", Unsupported(Takes::Attribute)), ("id", Unsupported(Takes::Attribute)),
	("cancel", Unsupported(Takes::Argument)),
	("sfit", Unsupported(Takes::Argument)), ("bbsf", Unsupported(Takes::Argument)),
	("bbcc", Unsupported(Takes::Argument)),
	("bbfr", Unsupported(Takes::Argument)), ("bbit", Unsupported(Takes::Argument)), ("bbsfit", Unsupported(Takes::Argument)),
	("bold", Unsupported(Takes::Argument)),
	("sech", Unsupported(Takes::Function)), ("csch", Unsupported(Takes::Function)),
	("arcsec", Unsupported(Takes::Function)), ("arccsc", Unsupported(Takes::Function)), ("arccot", Unsupported(Takes::Function)),
	("gcd", Unsupported(Takes::Function)), ("lcm", Unsupported(Takes::Function)),
	("Sin", Unsupported(Takes::Function)), ("Cos", Unsupported(Takes::Function)), ("Tan", Unsupported(Takes::Function)),
	("Arcsin", Unsupported(Takes::Function)), ("Arccos", Unsupported(Takes::Function)), ("Arctan", Unsupported(Takes::Function)),
	("Sinh", Unsupported(Takes::Function)), ("Cosh", Unsupported(Takes::Function)), ("Tanh", Unsupported(Takes::Function)),
	("Cot", Unsupported(Takes::Function)), ("Sec", Unsupported(Takes::Function)), ("Csc", Unsupported(Takes::Function)),
	("Log", Unsupported(Takes::Function)), ("Ln", Unsupported(Takes::Function)),
	("dim", Unsupported(Takes::Nothing)),
	// Unlike the function names, it does not take what comes after it.
	("mod", Identifier(sym::MODULO)),
	("lub", Unsupported(Takes::Nothing)), ("glb", Unsupported(Takes::Nothing)), ("Lim", Unsupported(Takes::Nothing)),
	("***", Unsupported(Takes::Nothing)), ("star", Unsupported(Takes::Nothing)),
	("|><", Unsupported(Takes::Nothing)), ("ltimes", Unsupported(Takes::Nothing)),
	("><|", Unsupported(Takes::Nothing)), ("rtimes", Unsupported(Takes::Nothing)),
	("|><|", Unsupported(Takes::Nothing)), ("bowtie", Unsupported(Takes::Nothing)),
	("dag", Unsupported(Takes::Nothing)), ("dagger", Unsupported(Takes::Nothing)),
	("ddag", Unsupported(Takes::Nothing)), ("ddagger", Unsupported(Takes::Nothing)),
	("mlt", Operator(sym::MUCH_LESS)), ("ll", Operator(sym::MUCH_LESS)),
	("mgt", Operator(sym::MUCH_GREATER)), ("gg", Operator(sym::MUCH_GREATER)),
	("-<", Unsupported(Takes::Nothing)), ("prec", Unsupported(Takes::Nothing)), ("-lt", Unsupported(Takes::Nothing)),
	(">-", Unsupported(Takes::Nothing)), ("succ", Unsupported(Takes::Nothing)),
	("-<=", Unsupported(Takes::Nothing)), ("preceq", Unsupported(Takes::Nothing)),
	(">-=", Unsupported(Takes::Nothing)), ("succeq", Unsupported(Takes::Nothing)),
	("-=", Operator(sym::IDENTICAL)), ("equiv", Operator(sym::IDENTICAL)),
	("!-=", Operator(sym::NOT_IDENTICAL)), ("not\\equiv", Operator(sym::NOT_IDENTICAL)), ("notequiv", Operator(sym::NOT_IDENTICAL)),
	("~=", Operator(sym::CONGRUENT)), ("cong", Operator(sym::CONGRUENT)),
	("~~", Operator(sym::APPROXIMATE)), ("approx", Operator(sym::APPROXIMATE)),
	("prop", Operator(sym::PROPORTIONAL)), ("propto", Operator(sym::PROPORTIONAL)),
	("_|_", Operator(sym::PERPENDICULAR)), ("bot", Operator(sym::PERPENDICULAR)),
	("TT", Unsupported(Takes::Nothing)), ("top", Unsupported(Takes::Nothing)),
	("|--", Unsupported(Takes::Nothing)), ("vdash", Unsupported(Takes::Nothing)),
	("|==", Unsupported(Takes::Nothing)), ("models", Unsupported(Takes::Nothing)),
	("del", Identifier(sym::PARTIAL)), ("partial", Identifier(sym::PARTIAL)),
	("grad", Identifier(sym::NABLA)), ("nabla", Identifier(sym::NABLA)),
	("aleph", Unsupported(Takes::Nothing)),
	(":.", Operator(sym::THEREFORE)), ("therefore", Operator(sym::THEREFORE)),
	(":'", Operator(sym::BECAUSE)), ("because", Operator(sym::BECAUSE)),
	("/_", Identifier(sym::ANGLE)), ("angle", Identifier(sym::ANGLE)),
	("/_\\", Identifier(sym::TRIANGLE)), ("triangle", Identifier(sym::TRIANGLE)),
	("vdots", Unsupported(Takes::Nothing)), ("ddots", Unsupported(Takes::Nothing)),
	("diamond", Unsupported(Takes::Nothing)), ("square", Identifier(sym::SQUARE)),
	("|__", LeftSign(sym::OPEN_FLOOR)), ("lfloor", LeftSign(sym::OPEN_FLOOR)),
	("__|", RightSign(sym::CLOSE_FLOOR)), ("rfloor", RightSign(sym::CLOSE_FLOOR)),
	("|~", LeftSign(sym::OPEN_CEILING)), ("lceiling", LeftSign(sym::OPEN_CEILING)),
	("~|", RightSign(sym::CLOSE_CEILING)), ("rceiling", RightSign(sym::CLOSE_CEILING)),
	("hbar", Unsupported(Takes::Nothing)),
	(">->", Unsupported(Takes::Nothing)), ("rightarrowtail", Unsupported(Takes::Nothing)),
	("->>", Unsupported(Takes::Nothing)), ("twoheadrightarrow", Unsupported(Takes::Nothing)),
	(">->>", Unsupported(Takes::Nothing)), ("twoheadrightarrowtail", Unsupported(Takes::Nothing)),
	("dArr", Operator(sym::DOWN_DOUBLE_ARROW)), ("Downarrow", Operator(sym::DOWN_DOUBLE_ARROW)),
	("rightleftharpoons", Operator(sym::HARPOONS)),
];

/// The symbol that writes the letter `text`, if there is one. The symbol that puts a letter in `face`.
fn name_for_face(face: faces::Face) -> &'static str {
	SYMBOLS.iter().find(|(_, symbol)| *symbol == Face(face)).map_or("bb", |&(name, _)| name)
}

fn name_for_identifier(text: &str) -> Option<&'static str> {
	SYMBOLS.iter().find(|(_, symbol)| matches!(symbol, Identifier(i) if *i == text)).map(|&(name, _)| name)
}

/// The symbol that writes the operator `text`, if there is one.
fn name_for_operator(text: &str) -> Option<&'static str> {
	SYMBOLS.iter().find(|(_, symbol)| matches!(symbol, Operator(o) if *o == text)).map(|&(name, _)| name)
}

/// The symbol that puts `sign` over or under its argument.
fn name_for_accent(place: Slot, sign: &str) -> Option<&'static str> {
	SYMBOLS
		.iter()
		.find(|(_, symbol)| matches!(symbol, Accent(slot, s) if *slot == place && *s == sign))
		.map(|&(name, _)| name)
}

/// The name in full that `letters` are the beginning of, if there is one.
fn name_begun_by(letters: &str) -> Option<&'static str> {
	SYMBOLS.iter().map(|&(name, _)| name).find(|name| name.len() > letters.len() && name.starts_with(letters))
}

/// What text in quotation marks is. A few things that the tree tells from text print as text does, and AsciiMath has no other way to write them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Quoted {
	Text,
	/// A function name that has no symbol: `sup` means "superset of". Or `mod`, which is never a word.
	Function,
	/// A numeral with commas in it. Without quotation marks, they would be commas between numbers.
	Number,
	/// A bracket that is not one of a pair, or a colon that is not a ratio sign.
	Sign,
}

fn quoted(text: &str) -> Quoted {
	match text {
		"(" | ")" | "[" | "]" | "{" | "}" | sym::COLON => Quoted::Sign,
		_ if text == sym::MODULO || (sym::is_function_name(text) && name_for_function(text).is_none()) => {
			Quoted::Function
		}
		_ if text.contains(',') && sym::is_numeral_start(text) => Quoted::Number,
		_ => Quoted::Text,
	}
}

/// True for a function name that AsciiMath puts scripts under and over: one that its table of symbols has as such.
fn is_limit_name(text: &str) -> bool {
	SYMBOLS.iter().any(|(_, symbol)| matches!(symbol, LimitName(name) if *name == text))
}

/// The symbol for a function name.
fn name_for_function(text: &str) -> Option<&'static str> {
	SYMBOLS
		.iter()
		.find(|(_, symbol)| matches!(symbol, Function(name) | LimitName(name) | Identifier(name) if *name == text))
		.map(|&(name, _)| name)
}

/// True if `items`, with brackets around them, are what AsciiMath takes for a matrix: rows in brackets, with commas between them, and equally many entries in each, with commas between them too. `is_matrix` says of a group among them whether it is already one, and `separates` of a node whether it is a comma that divides what it is in.
fn are_rows(items: &[Node], close: &str, is_matrix: &dyn Fn(&Node) -> bool, separates: &dyn Fn(&Node) -> bool) -> bool {
	use crate::NodeKind::Group;
	let mut first: Option<(&str, usize)> = None;
	if items.len().is_multiple_of(2) {
		return false;
	}
	for (i, item) in items.iter().enumerate() {
		if i % 2 == 1 {
			if !separates(item) {
				return false;
			}
			continue;
		}
		let Group { open, body, close: Some(end) } = &item.kind else { return false };
		let paired = matches!((open.as_str(), end.as_str()), ("(", ")") | ("[", "]"));
		// A set of ordered pairs is not a matrix.
		if !paired || (open == "(" && close == "}") {
			return false;
		}
		let entries = body.row_items().unwrap_or_default().iter().filter(|node| separates(node)).count() + 1;
		let entries = if is_matrix(item) { 1 } else { entries };
		if entries == 1 && (items.len() == 1 || is_matrix(item)) {
			return false;
		}
		if *first.get_or_insert((open, entries)) != (open, entries) {
			return false;
		}
	}
	true
}

fn is_comma(node: &Node) -> bool {
	matches!(&node.kind, crate::NodeKind::Operator(op) if op == sym::COMMA)
}

#[cfg(test)]
mod tests {
	use super::*;

	/// AsciiMath puts scripts under and over `lim`, `min`, and `max` alone of its function names; `det` is a function as `sin` is, and `sup` is the superset sign.
	#[test]
	fn names_with_limits_are_those_of_the_table() {
		for name in ["lim", "min", "max"] {
			assert!(is_limit_name(name), "{name}");
		}
		for name in ["det", "inf", "sup", "sin"] {
			assert!(!is_limit_name(name), "{name}");
		}
	}

	#[test]
	fn names_are_unique() {
		for (i, (a, _)) in SYMBOLS.iter().enumerate() {
			for (b, _) in &SYMBOLS[i + 1..] {
				assert_ne!(a, b);
			}
		}
	}

	#[test]
	fn every_function_name_can_be_written() {
		for name in sym::FUNCTION_NAMES {
			let symbol = name_for_function(name);
			assert!(symbol == Some(name) || quoted(name) == Quoted::Function, "{name}");
			assert!(name == &sym::MODULO || symbol.is_some() != (quoted(name) == Quoted::Function), "{name}");
		}
	}

	#[test]
	fn lookups() {
		assert_eq!(name_for_identifier("α"), Some("alpha"));
		assert_eq!(name_for_identifier("ε"), Some("epsilon"));
		assert_eq!(name_for_identifier("x"), None);
		assert_eq!(name_for_operator(sym::TIMES), Some("xx"));
		assert_eq!(name_for_accent(Slot::Under, sym::MACRON), Some("ul"));
		assert_eq!(name_begun_by("sqr"), Some("sqrt"));
		assert_eq!(name_begun_by("sqrt"), None);
	}
}
