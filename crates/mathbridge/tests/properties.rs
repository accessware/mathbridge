//! Property-based tests.
//!
//! Two kinds of input are generated. Arbitrary text, built from the pieces each notation is made of so that it reaches deep into the parsers, must satisfy the invariants in `support/checks.rs`. Well-formed expressions, generated as trees, must also survive being written in a notation and read back.
//!
//! "Survive" is stated precisely for each property, because the notations do not all keep the same things; `docs/architecture.md` ("Equivalence") has the definitions.

#[path = "support/checks.rs"]
mod checks;
#[path = "support/editing.rs"]
mod editing;
#[path = "support/equivalence.rs"]
mod equivalence;
#[path = "support/pieces.rs"]
mod pieces;

use checks::check_everything;
use editing::{TypedEdit, check_edits};
use equivalence::{check_read_back, check_through_others, read_otherwise, same_but_for_dashes};
use mathbridge::{
	Affinity, Diagnostic, DiagnosticClass, DiagnosticCode, Edit, Linked, Node, NodeId, NodeKind, Notation, Options,
	Part, Session, Side, Span, Tables, Unclosed,
	braille::{BrailleEncoding, ascii_to_unicode},
	map::check_coverage,
	parse, render,
	text::{OffsetUnit, convert_offset, floor_char_boundary},
	translate,
	tree::{Align, Column, SubSup, TreeBuilder, UnderOver},
};
use pieces::{
	ASCIIMATH_PIECES, LATEX_PIECES, MATHML_PIECES, NEMETH_PIECES, OMML_PIECES, STRAY, UEB_PIECES, UNICODEMATH_PIECES,
	pieces_of,
};
use proptest::{collection::vec, option, prelude::*, sample::select, test_runner::Config};

fn config(cases: u32) -> Config {
	// `MATHBRIDGE_PROPTEST_SCALE=20 cargo test --test properties` runs twenty times as many cases, for a longer look.
	let scale = std::env::var("MATHBRIDGE_PROPTEST_SCALE").ok().and_then(|v| v.parse::<u32>().ok()).unwrap_or(1);
	// Failures found here are turned into ordinary tests by hand; no regression files are written.
	Config { cases: cases * scale, failure_persistence: None, ..Config::default() }
}

// ----- arbitrary text -----

/// Up to 24 of these pieces, with now and then something stray between them.
fn pieces(of: &'static [&'static str]) -> impl Strategy<Value = String> {
	vec(prop_oneof![20 => select(of), 1 => select(STRAY)], 0..24).prop_map(|parts| parts.concat())
}

/// Options that change how something finished is written, and not what it says.
fn writing_options() -> impl Strategy<Value = Options> {
	let encoding = || select(&[BrailleEncoding::Unicode, BrailleEncoding::Ascii][..]);
	(encoding(), encoding(), any::<bool>(), any::<bool>(), any::<bool>()).prop_map(
		|(nemeth, ueb, stated, grade1, bare)| {
			let mut options = Options::default();
			(options.nemeth.output, options.ueb.output) = (nemeth, ueb);
			if stated {
				(options.nemeth.input, options.ueb.input) = (Some(nemeth), Some(ueb));
			}
			options.ueb.grade1 = grade1;
			(options.mathml.xmlns, options.omml.xmlns) = (!bare, !bare);
			options
		},
	)
}

/// Any options at all. Braille can be said to be in the encoding that it is not in, and the limits can be reached.
fn any_options() -> impl Strategy<Value = Options> {
	let unclosed = || option::of(select(&[Unclosed::Close, Unclosed::AsTyped][..]));
	let input = option::of(select(&[BrailleEncoding::Unicode, BrailleEncoding::Ascii][..]));
	let limits = (option::weighted(0.1, 0usize..6), option::weighted(0.05, 0usize..12));
	(writing_options(), unclosed(), unclosed(), input, limits, proptest::bool::weighted(0.1)).prop_map(
		|(mut options, print, braille, input, (depth, bytes), one_line)| {
			if one_line {
				(options.nemeth.tables, options.ueb.tables) = (Tables::LeaveOut, Tables::LeaveOut);
			}
			if let Some(unclosed) = print {
				options.latex.unclosed = unclosed;
				options.asciimath.unclosed = unclosed;
				options.unicodemath.unclosed = unclosed;
			}
			if let Some(unclosed) = braille {
				(options.nemeth.unclosed, options.ueb.unclosed) = (unclosed, unclosed);
			}
			if input.is_some() {
				(options.nemeth.input, options.ueb.input) = (input, input);
			}
			options.limits.max_depth = depth.unwrap_or(options.limits.max_depth);
			options.limits.max_input_bytes = bytes.unwrap_or(options.limits.max_input_bytes);
			options
		},
	)
}

proptest! {
	#![proptest_config(config(400))]

	#[test]
	fn latex_made_of_latex_pieces(input in pieces(LATEX_PIECES), options in any_options()) {
		check_everything(&input, Notation::Latex, &options);
	}

	#[test]
	fn nemeth_made_of_nemeth_pieces(input in pieces(NEMETH_PIECES), options in any_options()) {
		check_everything(&input, Notation::Nemeth, &options);
		check_everything(&ascii_to_unicode(&input), Notation::Nemeth, &options);
	}

	#[test]
	fn ueb_made_of_ueb_pieces(input in pieces(UEB_PIECES), options in any_options()) {
		check_everything(&input, Notation::Ueb, &options);
		check_everything(&ascii_to_unicode(&input), Notation::Ueb, &options);
	}

	#[test]
	fn asciimath_made_of_asciimath_pieces(input in pieces(ASCIIMATH_PIECES), options in any_options()) {
		check_everything(&input, Notation::AsciiMath, &options);
	}

	#[test]
	fn mathml_made_of_mathml_pieces(input in pieces(MATHML_PIECES), options in any_options()) {
		check_everything(&input, Notation::MathMl, &options);
	}

	#[test]
	fn omml_made_of_omml_pieces(input in pieces(OMML_PIECES), options in any_options()) {
		check_everything(&input, Notation::Omml, &options);
	}

	#[test]
	fn unicodemath_made_of_unicodemath_pieces(input in pieces(UNICODEMATH_PIECES), options in any_options()) {
		check_everything(&input, Notation::UnicodeMath, &options);
	}

	#[test]
	fn any_text_in_any_notation(input in any::<String>(), options in any_options()) {
		for notation in Notation::ALL {
			check_everything(&input, notation, &options);
		}
	}

	#[test]
	fn a_small_depth_limit_is_respected(
		(notation, input) in select(&Notation::ALL[..]).prop_flat_map(|n| (Just(n), pieces(pieces_of(n)))),
		depth in 1usize..4,
	) {
		let mut options = Options::default();
		options.limits.max_depth = depth;
		check_everything(&input, notation, &options);
	}
}

// ----- well-formed expressions -----

/// An expression as the generator thinks of it. `into_node` turns it into a notation tree.
#[derive(Clone, Debug)]
enum Expr {
	Number(String),
	Letter(&'static str),
	Text(&'static str),
	Group(&'static str, Row, &'static str),
	Fraction(Row, Row),
	Sqrt(Row),
	Root(Row, Row),
	/// A base, a subscript, a superscript, and how many primes begin the superscript (with no superscript, the primes are all of it).
	Scripts(Box<Expr>, Option<Row>, Option<Row>, usize),
	/// A degree sign on something: a ring in a superscript.
	Degree(Box<Expr>),
	/// An ellipsis, standing for terms left out.
	Ellipsis,
	Blank,
	/// An operand followed by the factorial sign, or a percent sign after a numeral, in a row. As the base of scripts, the sign is left off.
	Factorial(Box<Expr>),
	/// Signs that stand before an operand, in a row. As the base of scripts, they are left off.
	Prefixed(&'static [&'static str], Box<Expr>),
	/// Something with modifiers: those under it and those over it, from the nearest out.
	Modified(Row, Vec<Modifier>, Vec<Modifier>),
	/// A large operator or the name of one, with limits under it and over it.
	Limits(&'static str, Row, Option<Row>),
	/// An integral sign.
	Integral(&'static str),
	/// A sign of comparison with something over it, and what follows it. As the base of scripts, the sign is left off.
	Compared(&'static str, Modifier, Box<Expr>),
	/// Scripts to the left of an operand. As the base of scripts, they are left off.
	Left(Option<Row>, Row, Box<Expr>),
	/// Something in quotation marks, in a row. As the base of scripts, it is in parentheses.
	Quoted(&'static str, Row, &'static str),
	/// The cells of a table, row by row, its columns, and the delimiters around it, if there are any.
	Table(Vec<Vec<Option<Row>>>, Vec<(Align, bool)>, Option<(&'static str, &'static str)>),
}

/// What is printed over or under something.
#[derive(Clone, Debug)]
enum Modifier {
	Sign(&'static str),
	Bars(usize),
	Row(Row),
}

/// Operands, each with the operator written before it, if any.
type Row = Vec<(Option<&'static str>, Expr)>;

const LETTERS: &[&str] = &[
	"a", "b", "k", "n", "x", "y", "z", "A", "X", "α", "β", "π", "θ", "κ", "ϵ", "ϕ", "Σ", "Γ", "∅", "∞", "∂", "∇", "∠",
	"△", "□", "●", "$", "¢", "€", "£", "Ⓐ", "ⓑ", "①", "⑩",
];
const MARKS: &[&str] = &["^", "ˇ", "∼", "˙", "¨", "⃛", "∘", "⌒", "⌣", "→", "←", "↔"];
/// Signs of comparison with marks over them that are one sign.
const COMPOUNDS: &[(&str, &str, &str)] = &[("=", "∼", "≅"), ("=", "˙", "≐"), ("=", "∘", "≗"), ("=", "△", "≜")];
const LIMIT_TAKERS: &[&str] = &["lim", "max", "sup", "∑", "∏", "⋂", "⋁", "∫", "∬"];
const OPERATORS: &[&str] = &[
	"+", "−", "×", "⋅", "÷", "/", "±", "∓", "=", "<", ">", "≤", "≥", "≠", ",", "∪", "∩", "∖", "∈", "∉", "⊂", "⊇", "|",
	"‖", "∣", "∧", "∨", "→", "⇔", "↦", "↑", "∼", ":", ";", ".", "?", "∶", "∷", "–", "—", "≡", "≢", "≈", "≅", "≃", "≁",
	"≦", "≧", "≲", "≳", "⫅", "⫆", "≐", "≑", "≗", "≜", "≟", "↛", "⇏", "↚", "⇎", "⇀", "↽", "⇋", "⇆", "⇉", "⇇", "↤", "∝",
	"∥", "∦", "⟂", "≮", "≯", "≰", "≪", "≫", "∴", "∵", "∗", "⇑", "⇓", "⇕", "↗", "↘", "↖", "↙", "⇄", "⇌", "⊕", "⊖", "⊗",
	"⊙",
];
const QUOTES: &[(&str, &str)] = &[("“", "”"), ("“", "”"), ("‘", "’"), ("«", "»")];
/// Signs that come before an operand. `¬` has no Nemeth symbol, so it only takes part in the other notations.
const PREFIXES: &[&[&str]] = &[&["∀"], &["∃"], &["∃", "!"], &["∼"], &["∼", "∼"], &["¬"]];
/// Words, whole and abbreviated, some that look like letters side by side.
const TEXTS: &[&str] = &[
	"ft",
	"ft.",
	"in",
	"g",
	"m.",
	"W",
	"sec",
	"min",
	"kWh",
	"SD",
	"XII",
	"if",
	"and",
	"a",
	"rate",
	"seven",
	"marbles",
	"sine",
	"sq. ft.",
	"p.e.",
	"bags of red marbles",
	"has a b",
	"half-dollars",
	"-plane",
	"Minnesota",
	"cat",
	"xyz",
];
/// None of the letters above spells part of one of these.
const FUNCTIONS: &[&str] = &["sin", "cos", "log", "ln", "arctan"];
const DELIMITERS: &[(&str, &str)] = &[("(", ")"), ("[", "]"), ("{", "}"), ("[", ")"), ("|", "|"), ("‖", "‖")];

fn number() -> impl Strategy<Value = Expr> {
	prop_oneof![
		4 => (0u32..1000).prop_map(|n| n.to_string()),
		1 => (0u32..100, 0u32..100).prop_map(|(a, b)| format!("{a}.{b}")),
		1 => (0u32..100).prop_map(|b| format!(".{b}")),
		1 => (1u32..100, 0u32..1000).prop_map(|(a, b)| format!("{a},{b:03}")),
	]
	.prop_map(Expr::Number)
}

fn row(operand: BoxedStrategy<Expr>) -> BoxedStrategy<Row> {
	vec((option::weighted(0.7, select(OPERATORS)), operand), 1..4).boxed()
}

fn modifier(row: BoxedStrategy<Row>) -> BoxedStrategy<Modifier> {
	prop_oneof![
		3 => (1usize..3).prop_map(Modifier::Bars),
		2 => select(MARKS).prop_map(Modifier::Sign),
		2 => row.prop_map(Modifier::Row),
	]
	.boxed()
}

/// A table whose cells have `row` in them, or nothing. Its rows need not be equally long.
fn table(row: BoxedStrategy<Row>) -> BoxedStrategy<Expr> {
	let cells = vec(option::weighted(0.85, row), 1..4);
	let align = select(&[Align::Left, Align::Center, Align::Center, Align::Center, Align::Right][..]);
	let around = option::weighted(0.6, prop_oneof![4 => select(DELIMITERS), 1 => Just(("{", ""))]);
	let given = vec((align, prop::bool::weighted(0.1)), 3);
	let columns = prop_oneof![
		2 => Just(vec![(Align::Center, false); 3]),
		1 => Just(vec![(Align::Left, false); 3]),
		1 => Just(vec![(Align::Right, false), (Align::Left, false), (Align::Right, false)]),
		1 => given,
	];
	(vec(cells, 1..4), columns, around).prop_map(|(rows, columns, around)| Expr::Table(rows, columns, around)).boxed()
}

fn expr() -> BoxedStrategy<Expr> {
	expr_with(false)
}

/// Expressions, with tables among them if that is asked for.
fn expr_with(tables: bool) -> BoxedStrategy<Expr> {
	let leaf = prop_oneof![
		3 => number(),
		3 => select(LETTERS).prop_map(Expr::Letter),
		1 => select(FUNCTIONS).prop_map(Expr::Letter),
		1 => Just(Expr::Ellipsis),
		1 => Just(Expr::Blank),
		1 => select(&["∫", "∬", "∭", "∮"][..]).prop_map(Expr::Integral),
		2 => select(TEXTS).prop_map(Expr::Text),
	];
	leaf.prop_recursive(4, 32, 3, move |inner| {
		let row = row(inner.clone());
		let table = tables.then(|| table(row.clone()));
		let others = prop_oneof![
			(select(DELIMITERS), row.clone()).prop_map(|((open, close), body)| Expr::Group(open, body, close)),
			(row.clone(), row.clone()).prop_map(|(n, d)| Expr::Fraction(n, d)),
			(select(QUOTES), row.clone()).prop_map(|((open, close), body)| Expr::Quoted(open, body, close)),
			row.clone().prop_map(Expr::Sqrt),
			(row.clone(), row.clone()).prop_map(|(i, r)| Expr::Root(i, r)),
			(row.clone(), vec(modifier(row.clone()), 0..3), vec(modifier(row.clone()), 0..3)).prop_map(
				|(base, unders, mut overs)| {
					if unders.is_empty() && overs.is_empty() {
						overs.push(Modifier::Bars(1));
					}
					Expr::Modified(base, unders, overs)
				}
			),
			(select(LIMIT_TAKERS), row.clone(), option::of(row.clone()))
				.prop_map(|(name, under, over)| Expr::Limits(name, under, over)),
			(select(&["=", "≤", "→"][..]), modifier(row.clone()), inner.clone())
				.prop_map(|(sign, modifier, operand)| Expr::Compared(sign, modifier, Box::new(operand))),
			(inner.clone(), option::of(row.clone()), row.clone(), primes())
				.prop_map(|(b, sub, sup, primes)| { Expr::Scripts(Box::new(b), sub, Some(sup), primes) }),
			(inner.clone(), row.clone(), primes()).prop_map(|(b, sub, primes)| Expr::Scripts(
				Box::new(b),
				Some(sub),
				None,
				primes
			)),
			(inner.clone(), 1usize..4).prop_map(|(b, primes)| Expr::Scripts(Box::new(b), None, None, primes)),
			inner.clone().prop_map(|e| Expr::Factorial(Box::new(e))),
			inner.clone().prop_map(|e| Expr::Degree(Box::new(e))),
			(option::of(row.clone()), row, inner.clone()).prop_map(|(sub, sup, e)| Expr::Left(sub, sup, Box::new(e))),
			(select(PREFIXES), inner).prop_map(|(signs, e)| Expr::Prefixed(signs, Box::new(e))),
		];
		match table {
			Some(table) => prop_oneof![2 => others, 1 => table].boxed(),
			None => others.boxed(),
		}
	})
	.boxed()
}

/// Mostly none.
fn primes() -> impl Strategy<Value = usize> {
	prop_oneof![3 => Just(0usize), 1 => 1usize..3]
}

/// The expression without the signs that `into_node` leaves off.
fn bare(mut e: &Expr) -> &Expr {
	while let Expr::Prefixed(_, inner)
	| Expr::Factorial(inner)
	| Expr::Compared(_, _, inner)
	| Expr::Left(_, _, inner) = e
	{
		e = inner;
	}
	e
}

/// True if the expression's first printed thing is a digit or decimal point.
fn starts_with_digit(e: &Expr) -> bool {
	match e {
		Expr::Number(_) => true,
		Expr::Scripts(base, ..) | Expr::Factorial(base) | Expr::Degree(base) => starts_with_digit(bare(base)),
		_ => false,
	}
}

/// True if the expression's last printed thing is a numeral on the line.
fn ends_with_number(e: &Expr) -> bool {
	match e {
		Expr::Prefixed(_, inner) | Expr::Compared(_, _, inner) | Expr::Left(_, _, inner) => {
			matches!(bare(inner), Expr::Number(_))
		}
		_ => matches!(e, Expr::Number(_)),
	}
}

fn into_row(b: &mut TreeBuilder, row: &Row) -> Vec<Node> {
	let mut items: Vec<Node> = Vec::new();
	for (i, (operator, operand)) in row.iter().enumerate() {
		match operator {
			// A full stop after a word is part of the text.
			Some(".") if i > 0 && matches!(bare(&row[i - 1].1), Expr::Text(_)) => items.push(b.operator("+")),
			// Only a sign can begin a row.
			Some(op) if i > 0 || matches!(*op, "+" | "−") => items.push(b.operator(op)),
			// Two numerals side by side print as one numeral, so no notation can keep them apart. Put a sign between them.
			_ if i > 0 && starts_with_digit(operand) && ends_with_number(&row[i - 1].1) => {
				items.push(b.operator("+"));
			}
			_ => {}
		}
		match operand {
			Expr::Factorial(inner) => {
				let percent = matches!(bare(inner), Expr::Number(_));
				items.push(into_node(b, inner));
				items.push(b.operator(if percent { "%" } else { "!" }));
			}
			Expr::Prefixed(signs, inner) => {
				items.extend(signs.iter().map(|sign| b.operator(sign)));
				items.push(into_node(b, inner));
			}
			Expr::Quoted(open, body, close) => {
				items.push(b.operator(open));
				items.extend(into_row(b, body));
				items.push(b.operator(close));
			}
			Expr::Compared(sign, modifier, inner) => {
				// What is over an equals sign may make one sign with it.
				let over = modifier_row(b, modifier);
				let mark = match over.as_slice() {
					[Node { kind: NodeKind::Operator(text) | NodeKind::Identifier(text), .. }] => Some(text.as_str()),
					_ => None,
				};
				let one = COMPOUNDS.iter().find(|&&(s, m, _)| s == *sign && Some(m) == mark);
				if let Some(&(_, _, compound)) = one {
					items.push(b.operator(compound));
				} else {
					let sign = b.operator(sign);
					items.push(b.modified(sign, UnderOver::Over(over)));
				}
				items.push(into_node(b, inner));
			}
			Expr::Left(sub, sup, inner) => {
				let sub = sub.as_ref().map(|row| into_row(b, row));
				let sup = into_row(b, sup);
				let base = b.row(Vec::new());
				let scripts = match sub {
					Some(sub) => SubSup::Both(sub, sup),
					None => SubSup::Sup(sup),
				};
				items.push(b.scripts(base, scripts));
				items.push(into_node(b, inner));
			}
			_ => items.push(into_node(b, operand)),
		}
	}
	items
}

fn modifier_row(b: &mut TreeBuilder, modifier: &Modifier) -> Vec<Node> {
	match modifier {
		Modifier::Sign(sign) => vec![b.operator(sign)],
		Modifier::Bars(count) => (0..*count).map(|_| b.operator("¯")).collect(),
		Modifier::Row(row) => into_row(b, row),
	}
}

fn into_node(b: &mut TreeBuilder, e: &Expr) -> Node {
	match e {
		Expr::Number(text) => b.number(text),
		Expr::Letter(text) => b.identifier(text),
		Expr::Text(text) => b.text(text),
		Expr::Ellipsis => b.operator("\u{2026}"),
		Expr::Blank => b.operator("_"),
		Expr::Factorial(inner) | Expr::Prefixed(_, inner) | Expr::Compared(_, _, inner) | Expr::Left(_, _, inner) => {
			into_node(b, inner)
		}
		Expr::Integral(sign) => b.operator(sign),
		Expr::Limits(name, under, over) => {
			let base = if name.is_ascii() { b.identifier(name) } else { b.operator(name) };
			let under = into_row(b, under);
			let over = over.as_ref().map(|row| into_row(b, row));
			let marks = match over {
				Some(over) => UnderOver::Both(under, over),
				None => UnderOver::Under(under),
			};
			b.modified(base, marks)
		}
		Expr::Modified(base, unders, overs) => {
			let mut items = into_row(b, base);
			// The tree has one way to say what is over what: modifiers of a modified expression are more of the same ones, and a letter with limits that looks like a large operator is one.
			if matches!(items.as_slice(), [Node { kind: NodeKind::Modified { .. }, .. }])
				|| matches!(items.as_slice(), [Node { kind: NodeKind::Identifier(t), .. }] if t == "Σ")
			{
				items.extend([b.operator("+"), b.identifier("z")]);
			}
			let mut node = b.row(items);
			let mut bars = [false; 2];
			for i in 0..unders.len().max(overs.len()) {
				let mut side = |b: &mut TreeBuilder, side: usize, rows: &[Modifier]| {
					let modifier = rows.get(i)?;
					// A bar next to a bar is a double bar.
					let bar = matches!(modifier, Modifier::Bars(_));
					let joins = bar && std::mem::replace(&mut bars[side], bar);
					bars[side] = bar && !joins;
					Some(if joins { vec![b.operator("^")] } else { modifier_row(b, modifier) })
				};
				let (under, over) = (side(b, 0, unders), side(b, 1, overs));
				let marks = UnderOver::new(under, over).expect("one side has a modifier at this index");
				node = b.modified(node, marks);
			}
			node
		}
		Expr::Group(open, body, close) => {
			let body = into_row(b, body);
			b.group(open, body, close)
		}
		Expr::Quoted(_, body, _) => {
			let body = into_row(b, body);
			b.group("(", body, ")")
		}
		Expr::Table(rows, columns, around) => {
			let rows: Vec<Vec<Vec<Node>>> = rows
				.iter()
				.map(|cells| {
					cells.iter().map(|cell| cell.as_ref().map_or_else(Vec::new, |row| into_row(b, row))).collect()
				})
				.collect();
			let column = |&(align, rule): &(Align, bool)| {
				if rule { Column::new(align).with_rule() } else { Column::new(align) }
			};
			let columns: Vec<Column> = columns.iter().map(column).collect();
			let table = b.table(rows, &columns);
			match around {
				Some((open, close)) => b.group(open, vec![table], close),
				None => table,
			}
		}
		Expr::Fraction(n, d) => {
			let (n, d) = (into_row(b, n), into_row(b, d));
			b.fraction(n, d)
		}
		Expr::Sqrt(r) => {
			let r = into_row(b, r);
			b.sqrt(r)
		}
		Expr::Root(i, r) => {
			let (i, r) = (into_row(b, i), into_row(b, r));
			b.root(i, r)
		}
		Expr::Scripts(base, sub, sup, primes) => {
			let base = into_node(b, base);
			let sub = sub.as_ref().map(|r| into_row(b, r));
			let mut items: Vec<Node> = (0..*primes).map(|_| b.operator("\u{2032}")).collect();
			if let Some(r) = sup {
				items.extend(into_row(b, r));
			}
			let sup = (!items.is_empty()).then_some(items);
			match SubSup::new(sub, sup) {
				Some(scripts) => b.scripts(base, scripts),
				None => base,
			}
		}
		Expr::Degree(base) => {
			let base = into_node(b, base);
			let ring = b.operator("\u{2218}");
			b.scripts(base, SubSup::Sup(vec![ring]))
		}
	}
}

fn tree() -> impl Strategy<Value = Node> {
	tree_of(expr())
}

/// Trees with tables in most of them.
fn tree_with_tables() -> impl Strategy<Value = Node> {
	tree_of(prop_oneof![1 => expr_with(true), 1 => table(row(expr_with(true)))].boxed())
}

fn tree_of(expr: BoxedStrategy<Expr>) -> impl Strategy<Value = Node> {
	row(expr).prop_map(|row| {
		let mut b = TreeBuilder::new();
		let items = into_row(&mut b, &row);
		b.row(items)
	})
}

/// The node ids in the subtree at `node`.
fn subtree(node: &Node) -> std::collections::HashSet<NodeId> {
	let mut ids = std::collections::HashSet::new();
	node.walk(&mut |n| {
		ids.insert(n.id);
	});
	ids
}

proptest! {
	#![proptest_config(config(300))]

	/// Structural round trip: a tree that a notation can write without any complaint is read back from that notation as the same tree, and writing it again gives the same text.
	#[test]
	fn written_and_read_back_is_the_same_tree(tree in tree(), options in writing_options()) {
		check_read_back(&tree, &options);
	}

	/// The same with one thing over another in the tree, in parentheses, other brackets, or none, whatever the two are.
	#[test]
	fn one_thing_over_another_is_read_back(
		upper in row(expr()),
		lower in row(expr()),
		around in select(&[Some(("(", ")")), Some(("(", ")")), Some(("[", "]")), None][..]),
		script in any::<bool>(),
	) {
		let mut b = TreeBuilder::new();
		let (upper, lower) = (into_row(&mut b, &upper), into_row(&mut b, &lower));
		// AsciiMath has this as a matrix, where a comma begins another column.
		let comma = |node: &Node| matches!(&node.kind, NodeKind::Operator(op) if op == ",");
		let columns = upper.iter().chain(&lower).any(comma);
		let mut node = b.stack(upper, lower);
		if let Some((open, close)) = around {
			node = b.group(open, vec![node], close);
		}
		if script {
			let sup = vec![b.number("2")];
			node = b.scripts(node, SubSup::Sup(sup));
		}
		let (before, plus) = (b.identifier("x"), b.operator("+"));
		let tree = b.row(vec![before, plus, node]);
		check_read_back(&tree, &Options::default());
		check_through_others(&tree, &Options::default());
		let mut found = read_otherwise(&tree, &Options::default());
		found.retain(|(notation, _)| !matches!(notation, Notation::Nemeth | Notation::Ueb | Notation::UnicodeMath));
		found.retain(|(notation, _)| !(columns && *notation == Notation::AsciiMath));
		prop_assert!(found.is_empty(), "{found:?}\n  from {tree}");
	}

	/// Every writer reads back what it wrote, and reports it if it would be read as something else. That must not hide a mistake in one: it is for trees that only odd input gives, and these are ordinary ones. Each braille code has a test of its own, and so does UnicodeMath, which still reports too many of these.
	#[test]
	fn ordinary_trees_are_written_as_they_are(tree in tree()) {
		let mut found = read_otherwise(&tree, &Options::default());
		found.retain(|(notation, _)| !matches!(notation, Notation::Nemeth | Notation::Ueb | Notation::UnicodeMath));
		prop_assert!(found.is_empty(), "{found:?}\n  from {tree}");
	}

	/// The UEB writer reads back what it wrote and reports it if it would be read differently. That must not hide a mistake in it: there are few things UEB really cannot tell apart, and only they may be reported.
	#[test]
	fn ueb_is_unambiguous(tree in tree()) {
		let written = render(&tree, Notation::Ueb, &Options::default());
		let mut doubtful = false;
		// The two bars of a pair are the same sign, and so are single bars. So are a colon and a ratio sign, and a full stop and a decimal point. A left script after something that can have scripts on its right reads as one of those, and a left superscript after a radical sign as an index (GTM 8.2).
		let left = |node: &Node| matches!(&node.kind, NodeKind::Scripts { base, .. } if base.is_empty_row());
		let carries = |node: &Node| match &node.kind {
			NodeKind::Operator(op) => ["!", "%", "?", "…", "_", "∀", "∃", "∼", "¬", "∫", "∬", "∭", "∮", "”", "’", "»"].contains(&op.as_str()),
			_ => true,
		};
		// Integral signs side by side read as a double or a triple one.
		let integral = |mut node: &Node| {
			while let NodeKind::Scripts { base, .. } | NodeKind::Modified { base, .. } = &node.kind {
				node = base;
			}
			matches!(&node.kind, NodeKind::Operator(op) if ["∫", "∬", "∭", "∮"].contains(&op.as_str()))
		};
		tree.walk(&mut |node| doubtful |= match &node.kind {
			NodeKind::Row(items) => items.windows(2).any(|pair| {
				(left(&pair[1]) && carries(&pair[0]))
					|| (matches!(pair[0].kind, NodeKind::Operator(_)) && integral(&pair[0]) && integral(&pair[1]))
			}),
			NodeKind::Group { open, .. } => open == "|" || open == "‖",
			NodeKind::Radical { radicand, index: None, .. } => {
				radicand.row_items().is_some_and(|items| items.first().is_some_and(left))
			}
			// A word is letters that are read as one where that is likely. Without a space on each side it can read as letters side by side, or run on into the letter after it.
			NodeKind::Text(_) => true,
			// UEB has no sign for a hat upside down, or for an arc under something. An ellipsis over something is three dots.
			NodeKind::Modified { under, over, .. } => {
				let only = |row: &Option<Box<Node>>, signs: &[&str]| {
					row.as_deref().and_then(Node::row_items).is_some_and(|items| {
						matches!(items, [Node { kind: NodeKind::Operator(op), .. }] if signs.contains(&op.as_str()))
					})
				};
				only(under, &["ˇ", "⌒", "⌣", "…"]) || only(over, &["ˇ", "⌣", "…"])
			}
			NodeKind::Operator(op) => ["?", "|", "‖", "∣", ":", "∶", "∷", "."].contains(&op.as_str()),
			_ => false,
		});
		// Less-than and greater-than are the angle brackets, and where they have no spaces, in a script, a pair of them reads as one.
		let (mut less, mut greater) = (false, false);
		tree.walk(&mut |node| {
			less |= matches!(&node.kind, NodeKind::Operator(op) if op == "<");
			greater |= matches!(&node.kind, NodeKind::Operator(op) if op == ">");
		});
		doubtful |= less && greater;
		if !doubtful {
			prop_assert!(written.diagnostics.is_empty(), "{:?}: {:?} from {tree}", written.text(), written.diagnostics);
		}
	}

	/// Going through a second notation changes nothing either: A to B to A is A, when A and B can both write the tree without complaint.
	#[test]
	fn through_another_notation_and_back(tree in tree(), options in writing_options()) {
		check_through_others(&tree, &options);
	}

	/// The same two for tables.
	#[test]
	fn tables_are_read_back(tree in tree_with_tables(), options in writing_options()) {
		check_read_back(&tree, &options);
		check_through_others(&tree, &options);
	}

	/// The UEB writer puts a grade 1 indicator wherever its reader needs one, in and after the rows of a table too.
	#[test]
	fn ueb_has_the_indicators_it_needs(tree in tree(), table in tree_with_tables()) {
		for tree in [tree, table] {
			let written = render(&tree, Notation::Ueb, &Options::default());
			// What is left out or taken for something else is reported as that, and what is read there may lack an indicator.
			if written.diagnostics.iter().any(|d| d.code != DiagnosticCode::AmbiguousSymbol) {
				continue;
			}
			let read = parse(written.text(), Notation::Ueb, &Options::default());
			let missing = read.diagnostics.iter().find(|d| d.message.contains("without a grade 1 indicator"));
			prop_assert!(missing.is_none(), "{:?}: {missing:?}", mathbridge::braille::unicode_to_ascii(written.text()));
		}
	}

	/// What is written is what was meant far more often than not, so that the property above has something to say; and where it is not, a writer says so.
	#[test]
	fn simple_tables_are_written_as_they_are(
		cells in vec(vec(select(&["a", "b", "x", "1", "23", "0"][..]), 1..5), 1..5),
		around in option::of(select(DELIMITERS)),
	) {
		let mut b = TreeBuilder::new();
		let wide = cells.iter().map(Vec::len).max().unwrap_or(0);
		let single = cells.len() == 1 && wide == 1;
		let item = |b: &mut TreeBuilder, text: &str| match text.parse::<u32>() {
			Ok(_) => b.number(text),
			Err(_) => b.identifier(text),
		};
		let rows = cells.iter().map(|row| row.iter().map(|text| vec![item(&mut b, text)]).collect()).collect();
		let table = b.table(rows, &[]);
		let node = match around {
			Some((open, close)) => b.group(open, vec![table], close),
			None => table,
		};
		let tree = b.row(vec![node]);
		let print = [Notation::Latex, Notation::MathMl, Notation::AsciiMath, Notation::Omml, Notation::UnicodeMath];
		// Braille has no layout for a table with nothing around it here.
		let braille = around.into_iter().flat_map(|_| [Notation::Nemeth, Notation::Ueb]);
		for notation in print.into_iter().chain(braille) {
			if single && notation == Notation::AsciiMath {
				continue;
			}
			let written = render(&tree, notation, &Options::default());
			prop_assert!(written.diagnostics.is_empty(), "{notation}: {:?} {:?}", written.text(), written.diagnostics);
		}
		check_read_back(&tree, &Options::default());
	}

}

proptest! {
	#![proptest_config(config(60))]

	/// What is left open is left open in the output, if the option asks for that: a prefix of an expression, written again in its own notation, is read as the same tree. These are the notations that enclose what they have to. MathML is always well formed, and what Nemeth means can depend on cells still to come (see `docs/limitations.md`).
	#[test]
	fn unfinished_input_stays_unfinished(tree in tree()) {
		let mut options = Options::default();
		options.latex.unclosed = Unclosed::AsTyped;
		options.asciimath.unclosed = Unclosed::AsTyped;
		for notation in [Notation::Latex, Notation::Ueb, Notation::AsciiMath] {
			let whole = render(&tree, notation, &options);
			if !whole.diagnostics.is_empty() {
				continue;
			}
			for (end, _) in whole.text().char_indices() {
				let prefix = &whole.text()[..end];
				let read = parse(prefix, notation, &options);
				// A prefix can be something a notation has no unambiguous way to write, or have a reading that depends on what comes next. Half a symbol joins with whatever is written after it.
				let unsettled =
					|d: &Diagnostic| d.class() != DiagnosticClass::Incomplete || d.code == DiagnosticCode::PartialToken;
				if read.diagnostics.iter().any(unsettled) {
					continue;
				}
				// The tree does not record a base in grouping indicators that are not closed, and those can be all that keeps a word from what is next to it (see `docs/limitations.md`).
				let grouping = |d: &Diagnostic| d.message.contains("braille grouping indicator has not been closed");
				let mut words = false;
				read.tree().walk(&mut |node| words |= matches!(node.kind, NodeKind::Text(_)));
				if words && read.diagnostics.iter().any(grouping) {
					continue;
				}
				let written = read.render(notation, &options);
				if !written.diagnostics.is_empty() {
					continue;
				}
				let again = parse(written.text(), notation, &options);
				prop_assert!(
					again.tree().same_structure(read.tree())
						|| (notation == Notation::Ueb && same_but_for_dashes(again.tree(), read.tree())),
					"{notation}: {prefix:?} is {}\n  written {:?}\n  which is {}",
					read.tree(), written.text(), again.tree()
				);
			}
		}
	}

	/// Every prefix of a well-formed expression, in every notation, is handled like any other input.
	#[test]
	fn prefixes_of_generated_expressions(tree in tree(), options in any_options()) {
		for notation in Notation::ALL {
			let written = render(&tree, notation, &options);
			let text = &written.text();
			// MathML is long. Take a spread of prefixes, not every one.
			let ends: Vec<usize> = text.char_indices().map(|(i, _)| i).chain([text.len()]).collect();
			let step = ends.len().div_ceil(40);
			for &end in ends.iter().step_by(step).chain(ends.iter().rev().take(6)) {
				check_everything(&text[..end], notation, &options);
			}
		}
	}

}

proptest! {
	#![proptest_config(config(300))]

	/// A cursor inside a structure maps to a position inside, or at the edge of, the same structure in the translation.
	#[test]
	fn a_cursor_stays_inside_its_structure(tree in tree()) {
		let options = Options::default();
		for a in Notation::ALL {
			let first = render(&tree, a, &options);
			if !first.diagnostics.is_empty() {
				continue;
			}
			for b in Notation::ALL {
				let t = translate(first.text(), a, b, &options);
				if !t.is_clean() {
					continue;
				}
				let mut structures: Vec<&Node> = Vec::new();
				t.parsed().tree().walk(&mut |n| {
					if matches!(n.kind, NodeKind::Fraction { .. } | NodeKind::Radical { .. } | NodeKind::Group { .. }) {
						structures.push(n);
					}
				});
				for node in structures {
					let ids = subtree(node);
					let extent = |segments: &[mathbridge::Segment]| {
						segments.iter().filter(|s| ids.contains(&s.node)).map(|s| s.span).reduce(Span::cover)
					};
					let (Some(source), Some(target)) = (extent(t.parsed().segments()), extent(t.rendered().segments())) else {
						continue;
					};
					for offset in (source.start + 1..source.end).filter(|&o| first.text().is_char_boundary(o)) {
						for affinity in [Affinity::Before, Affinity::After] {
							let mapped = t.to_target(offset, affinity).expect("in range").offset;
							prop_assert!(
								target.start <= mapped && mapped <= target.end,
								"{a} {:?} to {b} {:?}: offset {offset} ({affinity:?}) inside node {} at {source} mapped to {mapped}, outside {target}",
								first.text(), t.text(), node.id.index()
							);
						}
					}
				}
			}
		}
	}

	/// The parts that correspond are the same parts: an opening maps to an opening, a digit to the same digit.
	#[test]
	fn corresponding_segments_write_the_same_part(tree in tree()) {
		let options = Options::default();
		for a in Notation::ALL {
			let first = render(&tree, a, &options);
			for b in Notation::ALL {
				let t = translate(first.text(), a, b, &options);
				for (source, target) in t.map().source_segments() {
					let Some(target) = target else { continue };
					prop_assert_eq!(source.node, target.node);
					prop_assert_eq!(source.part, target.part);
					prop_assert!(source.part != Part::Extra, "text with no counterpart was given one");
				}
			}
		}
	}
}

/// Nemeth has second readings that no writer can avoid: two integral signs are also a double one, bars within bars are also double bars, and whether letters are a word depends on context. Without those there are few, and the writer reports them. Many more would mean that it, or the reader, has a fault that is being reported and not noticed.
#[test]
fn nemeth_is_seldom_read_as_something_else() {
	use proptest::{strategy::ValueTree, test_runner::TestRunner};
	let mut runner = TestRunner::deterministic();
	let trees = tree();
	let mut found: Vec<(Notation, String)> = Vec::new();
	let mut plain = 0;
	while plain < 10_000 {
		let tree = trees.new_tree(&mut runner).expect("a tree").current();
		let mut doubtful = false;
		tree.walk(&mut |node| {
			doubtful |= match &node.kind {
				NodeKind::Text(_) => true,
				NodeKind::Operator(op) => ["–", "—", "_", "∫", "∬", "∭", "|", "‖"].contains(&op.as_str()),
				NodeKind::Group { open, .. } => open == "|" || open == "‖",
				_ => false,
			}
		});
		// What could not be written is left out, and what was on each side of it can then run together and be read otherwise. That is reported, and is no fault of the writer.
		let left_out = render(&tree, Notation::Nemeth, &Options::default())
			.diagnostics
			.iter()
			.any(|d| d.class() == DiagnosticClass::Unsupported && d.code != DiagnosticCode::ReadOtherwise);
		if doubtful || left_out {
			continue;
		}
		plain += 1;
		let otherwise = read_otherwise(&tree, &Options::default());
		found.extend(otherwise.into_iter().filter(|(notation, _)| *notation == Notation::Nemeth));
	}
	// The trees are the same on every run. It was 445 when trees with something left out were set aside, nearly all of them odd: a quotation that begins with a script, or a script that holds only `≈`. Each one fixed lowers this, and none may come back.
	assert!(found.len() <= 445, "{} of {plain}: {:?}", found.len(), &found[..10.min(found.len())]);
}

/// UnicodeMath is the newest writer, and still writes some ordinary trees so that they are read as something else: scripts before a function name, a mark over a sign or over another mark, marks both under and over. It reports them. Each one fixed lowers this, and none may come back.
#[test]
fn unicodemath_is_read_otherwise_less_and_less() {
	use proptest::{strategy::ValueTree, test_runner::TestRunner};
	let mut runner = TestRunner::deterministic();
	let trees = tree();
	let mut found = Vec::new();
	for _ in 0..3_000 {
		let tree = trees.new_tree(&mut runner).expect("a tree").current();
		let written = render(&tree, Notation::UnicodeMath, &Options::default());
		if written.diagnostics.iter().any(|d| d.code == mathbridge::DiagnosticCode::ReadOtherwise) {
			found.push(format!("{tree}"));
		}
	}
	// It was 617 before a factorial after a fraction, a degree on a sign, and scripts on a sign in a fraction were written so as to be read back as they were meant.
	assert!(found.len() <= 426, "{} of 3000: {:?}", found.len(), &found[..found.len().min(5)]);
}

proptest! {
	#![proptest_config(config(40))]

	/// A table that is being typed is handled like any other input. Checking that takes long for a long text, so those are left to the fixed cases.
	#[test]
	fn prefixes_of_tables(tree in tree_with_tables(), options in any_options()) {
		for notation in Notation::ALL {
			let written = render(&tree, notation, &options);
			let text = written.text();
			if text.len() > 2_000 {
				continue;
			}
			let ends: Vec<usize> = text.char_indices().map(|(i, _)| i).chain([text.len()]).collect();
			let step = ends.len().div_ceil(20);
			for &end in ends.iter().step_by(step).chain(ends.iter().rev().take(4)) {
				check_everything(&text[..end], notation, &options);
			}
		}
	}
}

/// Writes formulas for `tools/omml-check` to the file that `MATHBRIDGE_OMML_OUT` names, one on each line.
#[test]
#[ignore = "writes a file for another tool"]
fn formulas_for_the_office_math_checker() {
	use proptest::{strategy::ValueTree, test_runner::TestRunner};
	let path = std::env::var("MATHBRIDGE_OMML_OUT").expect("MATHBRIDGE_OMML_OUT names the file to write");
	let mut runner = TestRunner::deterministic();
	let (trees, tables, text) = (tree(), tree_with_tables(), pieces(LATEX_PIECES));
	let options = Options::default();
	let mut lines = String::new();
	for _ in 0..2000 {
		let tree = trees.new_tree(&mut runner).expect("a tree").current();
		let table = tables.new_tree(&mut runner).expect("a tree").current();
		let text = text.new_tree(&mut runner).expect("text").current();
		for written in [
			render(&tree, Notation::Omml, &options),
			render(&table, Notation::Omml, &options),
			translate(&text, Notation::Latex, Notation::Omml, &options).rendered().clone(),
		] {
			// What comes before the first tab is a formula's name. There is none, but a tab in the formula would be taken for the end of one.
			lines.push('\t');
			lines.push_str(&written.text().replace(['\n', '\r'], " "));
			lines.push('\n');
		}
	}
	std::fs::write(path, lines).expect("the file can be written");
}

// ----- editing -----

fn random_edits() -> impl Strategy<Value = Vec<(bool, f64, usize, usize)>> {
	vec((any::<bool>(), 0.0..=1.0f64, 0usize..4, any::<usize>()), 1..12)
}

/// The pieces that are typed into a text, as it has them.
fn typed_pieces(notation: Notation) -> Vec<String> {
	let pieces = pieces_of(notation).iter();
	match notation {
		Notation::Nemeth | Notation::Ueb => pieces.map(|p| ascii_to_unicode(p)).collect(),
		_ => pieces.map(|p| p.to_string()).collect(),
	}
}

/// An offset in a short text, past its end, or as far past it as there is.
fn any_offset() -> impl Strategy<Value = usize> {
	prop_oneof![12 => 0usize..60, 1 => 60usize..2000, 1 => usize::MAX - 2..=usize::MAX]
}

/// A span between any two offsets, which can end before it begins.
fn any_span() -> impl Strategy<Value = Span> {
	(any_offset(), any_offset(), any::<bool>()).prop_map(|(a, b, ordered)| {
		let mut span = Span::empty(a);
		span.end = b;
		if ordered && b < a { Span::new(b, a) } else { span }
	})
}

/// An input in some notation.
fn any_input() -> impl Strategy<Value = (Notation, String)> {
	select(&Notation::ALL[..]).prop_flat_map(|n| (Just(n), pieces(pieces_of(n))))
}

/// Whether `text`, written in `notation`, is XML that a conforming parser takes: well formed, with every prefix declared. Office Math without its declarations is for a Word document, which has them, and is checked in an element that does.
fn well_formed(text: &str, notation: Notation, options: &Options) -> Result<(), String> {
	let text = match notation {
		Notation::Omml if !options.omml.xmlns => {
			let m = "http://schemas.openxmlformats.org/officeDocument/2006/math";
			let w = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
			format!("<w:p xmlns:m=\"{m}\" xmlns:w=\"{w}\">{text}</w:p>")
		}
		_ => text.to_string(),
	};
	roxmltree::Document::parse(&text).map(|_| ()).map_err(|fault| fault.to_string())
}

proptest! {
	#![proptest_config(config(400))]

	/// What the MathML and Office Math writers make of anything, in any notation, is XML that a conforming parser takes, unknown elements and control characters and all.
	#[test]
	fn xml_that_is_written_is_well_formed(
		(notation, text) in any_input(),
		to in select(&[Notation::MathMl, Notation::Omml][..]),
		options in any_options(),
	) {
		let written = translate(&text, notation, to, &options);
		let checked = well_formed(written.text(), to, &options);
		prop_assert!(checked.is_ok(), "{notation} {text:?} gave {}: {}", written.text(), checked.unwrap_err());
	}

	/// The same for generated trees.
	#[test]
	fn xml_of_generated_trees_is_well_formed(tree in tree(), options in writing_options()) {
		for to in [Notation::MathMl, Notation::Omml] {
			let written = render(&tree, to, &options);
			let checked = well_formed(written.text(), to, &options);
			prop_assert!(checked.is_ok(), "{} gave {}", tree, checked.unwrap_err());
		}
	}
}

proptest! {
	#![proptest_config(config(400))]

	/// Everything that takes an offset, a span, or an edit answers or gives an error, wherever they are: past the end, inside a character, or the wrong way round.
	#[test]
	fn any_offsets_and_edits_are_taken(
		(notation, text) in any_input(),
		to in select(&Notation::ALL[..]),
		options in any_options(),
		offset in any_offset(),
		span in any_span(),
		insert in select(&["", "x", "⠼", "😀", "\\frac{", "\n"][..]),
	) {
		let whole = |text: &str, at: usize| at <= text.len() && text.is_char_boundary(at);

		// An edit is made if both of its ends are in the text, and otherwise changes nothing.
		let edit = Edit::replace(span, insert);
		let good = span.start <= span.end && whole(&text, span.start) && whole(&text, span.end);
		let mut session = Session::with_text(notation, options.clone(), &text);
		prop_assert_eq!(session.apply(&edit).is_ok(), good, "{:?} in {:?}", &edit, &text);
		let mut linked = Linked::new(notation, to, options.clone());
		linked.set_text(Side::First, &text);
		let second = linked.text(Side::Second).to_string();
		prop_assert_eq!(linked.apply(Side::First, &edit).is_ok(), good);
		if good {
			let edited = format!("{}{insert}{}", &text[..span.start], &text[span.end..]);
			prop_assert_eq!(session.text(), &edited);
			prop_assert_eq!(linked.text(Side::First), &edited);
			prop_assert_eq!(session.revision(), 1);
			prop_assert!(session.parsed().tree().same_structure(parse(&edited, notation, &options).tree()));
			// A cursor outside of what was replaced is next to what it was next to.
			for at in (0..=text.len()).filter(|&at| text.is_char_boundary(at)) {
				for affinity in [Affinity::Before, Affinity::After] {
					let moved = edit.transform_offset(at, affinity);
					prop_assert!(whole(&edited, moved), "{at} went to {moved} in {edited:?}");
					prop_assert!(at >= span.start || moved == at);
					prop_assert!(at <= span.end || edited[moved..] == text[at..]);
				}
			}
		} else {
			prop_assert_eq!(session.text(), &text);
			prop_assert_eq!(linked.text(Side::First), &text);
			prop_assert_eq!(linked.text(Side::Second), &second);
			prop_assert_eq!(session.revision(), 0);
		}
		for affinity in [Affinity::Before, Affinity::After] {
			edit.transform_offset(offset, affinity);
		}

		let t = translate(&text, notation, to, &options);
		for affinity in [Affinity::Before, Affinity::After] {
			let there = t.to_target(offset, affinity);
			prop_assert_eq!(there.is_ok(), offset <= text.len());
			prop_assert!(there.is_ok_and(|there| whole(t.text(), there.offset)) || offset > text.len());
			let back = t.to_source(offset, affinity);
			prop_assert_eq!(back.is_ok(), offset <= t.text().len());
			prop_assert!(back.is_ok_and(|back| whole(&text, back.offset)) || offset > t.text().len());
		}
		for (spans, text) in [(t.map().target_spans(span), t.text()), (t.map().source_spans(span), &text)] {
			prop_assert!(spans.iter().all(|s| s.start < s.end && s.slice(text).is_some()), "{spans:?} in {text:?}");
			prop_assert!(spans.windows(2).all(|pair| pair[0].end < pair[1].start), "{spans:?}");
		}
		for side in [Side::First, Side::Second] {
			let there = linked.locate(side, offset);
			prop_assert_eq!(there.is_ok(), offset <= linked.text(side).len());
			prop_assert!(there.is_ok_and(|there| whole(linked.text(side.other()), there.offset)) || offset > linked.text(side).len());
		}

		// Each unit counts to the same place.
		let units = [OffsetUnit::Utf8, OffsetUnit::Utf16, OffsetUnit::Scalar];
		for from in units {
			for to in units {
				let there = convert_offset(&text, offset, from, to);
				prop_assert_eq!(there.and_then(|there| convert_offset(&text, there, to, from)), there.map(|_| offset));
			}
		}
		prop_assert_eq!(convert_offset(&text, offset, OffsetUnit::Utf8, OffsetUnit::Utf8).is_some(), whole(&text, offset));
		let floor = floor_char_boundary(&text, offset);
		prop_assert!(whole(&text, floor) && floor <= offset && (floor == offset || floor + 4 > offset.min(text.len())));

		let other = Span::new(offset, offset.saturating_add(3));
		prop_assert_eq!(span.is_empty(), span.start >= span.end);
		prop_assert_eq!(span.len(), span.end.saturating_sub(span.start));
		prop_assert_eq!(span.slice(&text).is_some(), good);
		prop_assert!(span.cover(other).contains_span(other));
		prop_assert_eq!(span.intersects(other), other.intersects(span));
		prop_assert_eq!(check_coverage(t.parsed().segments(), offset).is_ok(), offset == text.len());
	}
}

proptest! {
	#![proptest_config(config(60))]

	/// Edits to either text of a [`mathbridge::Linked`], typed anywhere, pass [`check_edits`].
	#[test]
	fn linked_texts_stay_linked_through_any_edits(
		tree in tree(),
		edits in random_edits(),
		braille in select(&[Notation::Nemeth, Notation::Ueb][..]),
		print in select(&[Notation::Latex, Notation::AsciiMath, Notation::UnicodeMath, Notation::MathMl, Notation::Omml][..]),
		options in writing_options(),
	) {
		let (braille_pieces, print_pieces) = (typed_pieces(braille), typed_pieces(print));
		let edits: Vec<TypedEdit> = edits
			.into_iter()
			.map(|(on_braille, at, delete, piece)| {
				let pieces = if on_braille { &braille_pieces } else { &print_pieces };
				TypedEdit { braille: on_braille, at, delete, insert: pieces[piece % pieces.len()].clone() }
			})
			.collect();
		check_edits(braille, print, render(&tree, print, &options).text(), &edits, &options);
	}
}

/// An edit that rewrote the other text: whether a text was out of order, how long the two are, and what they are.
type Rewrite = (bool, usize, String);

/// How often a random edit is carried over by rewriting the other text: how many there were of each kind, and those that rewrote.
///
/// The kinds are the change, whether the two texts were in order before the edit and the edited one is after it, and the notations.
fn rewrites(cases: usize) -> (std::collections::BTreeMap<String, usize>, Vec<Rewrite>) {
	use mathbridge::{Change, diag::DiagnosticClass};
	use proptest::{strategy::ValueTree, test_runner::TestRunner};
	let in_order = |parsed: &mathbridge::Parsed| {
		parsed
			.diagnostics
			.iter()
			.all(|d| !matches!(d.class(), DiagnosticClass::Malformed | DiagnosticClass::Incomplete))
	};
	let options = Options::default();
	let share = &|worker: usize, workers: usize| {
		let mut runner = TestRunner::deterministic();
		let (trees, all_edits) = (tree(), random_edits());
		let (mut counts, mut samples) = (std::collections::BTreeMap::<String, usize>::new(), Vec::new());
		for case in 0..cases {
			// Each worker makes them all, so that they are the same however many workers there are.
			let tree = trees.new_tree(&mut runner).expect("a tree").current();
			let edits = all_edits.new_tree(&mut runner).expect("edits").current();
			if case % workers != worker {
				continue;
			}
			let braille = [Notation::Nemeth, Notation::Ueb][case % 2];
			let print = [Notation::Latex, Notation::AsciiMath, Notation::UnicodeMath, Notation::MathMl][case / 2 % 4];
			let (braille_pieces, print_pieces) = (typed_pieces(braille), typed_pieces(print));
			let mut linked = Linked::new(braille, print, options.clone());
			linked.set_text(Side::Second, render(&tree, print, &options).text());
			for (on_braille, at, delete, piece) in edits {
				let pieces = if on_braille { &braille_pieces } else { &print_pieces };
				let edit = TypedEdit { braille: on_braille, at, delete, insert: pieces[piece % pieces.len()].clone() };
				let side = if on_braille { Side::First } else { Side::Second };
				let was_in_order = in_order(linked.parsed(side)) && in_order(linked.parsed(side.other()));
				let (old, other) = (linked.text(side).to_string(), linked.text(side.other()).to_string());
				let text = editing::edited_text(&old, &edit);
				let change = linked.set_text(side, &text);
				let good = was_in_order && in_order(linked.parsed(side));
				let state = if good { "in order" } else { "not in order" };
				let edited = if on_braille { "braille" } else { "print" };
				*counts.entry(format!("{change:?}, {state}")).or_default() += 1;
				*counts.entry(format!("{change:?}, {state}, {braille} and {print}, {edited} edited")).or_default() += 1;
				if change == Change::Rewritten {
					let now = linked.text(side.other());
					samples.push((
						!good,
						other.len() + text.len(),
						format!(
							"{braille}/{print}, {edited} edited\n  edited: {old:?} -> {text:?}\n  other:  {other:?} -> {now:?}"
						),
					));
				}
			}
		}
		(counts, samples)
	};
	let workers = std::thread::available_parallelism().map_or(4, |n| n.get().min(8));
	let (mut counts, mut samples) = (std::collections::BTreeMap::<String, usize>::new(), Vec::new());
	std::thread::scope(|scope| {
		let running: Vec<_> = (0..workers).map(|worker| scope.spawn(move || share(worker, workers))).collect();
		for one in running {
			let (some, more) = one.join().expect("a worker that ends");
			for (what, count) in some {
				*counts.entry(what).or_default() += count;
			}
			samples.extend(more);
		}
	});
	samples.sort();
	(counts, samples)
}

/// Prints how often a random edit is carried over by rewriting the other text. `MATHBRIDGE_SHOW_REWRITES=n` prints the n shortest that were, those with both texts in order first.
#[test]
#[ignore = "a measurement"]
fn how_often_edits_rewrite() {
	let show = std::env::var("MATHBRIDGE_SHOW_REWRITES").ok().and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
	let (counts, samples) = rewrites(3000);
	for (_, _, sample) in samples.iter().take(show) {
		println!("--- {sample}");
	}
	for (what, count) in counts {
		println!("{what}: {count}");
	}
}
