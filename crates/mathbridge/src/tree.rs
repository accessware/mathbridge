//! The shared notation tree.
//!
//! Every parser produces this tree and every renderer consumes it. It models mathematical **notation**: what is written and how it is laid out, not what it means. `1/2` written with a slash and `½` written as a stacked fraction are different trees; `a+b*c` is a flat row of five items because nothing on the page groups `b*c`; an explicit pair of parentheses is a node.
//!
//! The tree is also where incompleteness lives. A fraction whose line has not been typed yet has no denominator (`None`), a group that was never closed has no closing delimiter, and input no parser understood is kept verbatim in an [`NodeKind::Unknown`] node. Nothing is invented to fill a gap.
//!
//! # Shape
//!
//! * The root is always a [`NodeKind::Row`].
//! * Every child slot that can hold a sequence (numerator, denominator, the two parts of a stack, radicand, index, group body, subscript, superscript, cell of a table) holds a `Row`, even when it has one item or none.
//! * A `Row` never directly contains another `Row`. Invisible grouping (`{...}` in LaTeX, `<mrow>` in MathML) is flattened, because it has no printed form.
//! * The base of a [`NodeKind::Scripts`] is the single item the scripts attach to. It is a `Row` only when that row is empty (nothing to attach to) or has several items (an invisible group such as `{ab}^2`). The base of a [`NodeKind::Modified`] is the same.
//! * A [`NodeKind::Table`] has at least one row, and each of its rows at least one cell. Rows need not have equally many: a cell missing at the end of one is a cell not written, and prints as an empty one does. There is a [`Column`] for each cell of the longest row, and the last has no rule after it, since a rule is between two columns.
//! * Things printed one farther out than another, over or under the same expression, are nested [`NodeKind::Modified`] nodes, the nearest innermost, with what is over and what is under at the same remove in the same node. So unless something in it is unclosed, the base of such a node is another one only if that has something on each side that the outer one does.
//!
//! [`Node::check_invariants`] verifies these rules.
//!
//! # Identity and equality
//!
//! Each node carries a [`NodeId`] that is unique within its tree. Ids connect a node to the source text it was parsed from and to the text a renderer produced for it; they say nothing about structure. Two trees are compared with [`Node::same_structure`], which ignores ids, or by comparing their [`Display`](std::fmt::Display) output.
//!
//! # Height
//!
//! The methods of [`Node`], and cloning, comparing, printing, and dropping a tree, recurse over it. Every tree a parser returns is at most [`Limits::max_tree_height`](crate::Limits::max_tree_height) high, so for those the recursion is bounded. A tree built by hand with [`TreeBuilder`] has whatever height it is given. [`render`](crate::render) refuses a tree taller than that limit, without recursing, and reports it, but nothing else in this module guards against a tree tall enough to exhaust the stack; keeping hand-built trees to a sensible height is the caller's part.

use std::fmt;

use crate::Notation;

/// Identifies a node within one tree.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct NodeId(pub(crate) u32);

impl NodeId {
	/// The number of the node: the parser numbers the nodes of a tree from 0.
	pub fn index(self) -> u32 {
		self.0
	}
}

/// Hands out fresh [`NodeId`]s for one tree.
#[derive(Debug, Default, Clone)]
pub(crate) struct NodeIds {
	next: u32,
}

impl NodeIds {
	/// A generator starting at id 0.
	pub fn new() -> Self {
		Self::default()
	}

	/// The next unused id.
	pub fn fresh(&mut self) -> NodeId {
		let id = NodeId(self.next);
		self.next += 1;
		id
	}
}

/// One node of the notation tree. See the [module docs](self).
#[derive(Clone, Debug)]
pub struct Node {
	/// Identity within the tree.
	pub id: NodeId,
	/// What the node is.
	pub kind: NodeKind,
}

/// The kinds of notation the tree can express.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum NodeKind {
	/// A horizontal sequence of items, in reading order.
	Row(Vec<Node>),
	/// A numeral, as written: digits with at most one decimal point, which may be first (`.5`) or last (`3.`), and with commas between digits where the numeral is grouped (`1,000`). Other spellings that MathML allows in `<mn>` are kept verbatim and reported by renderers that cannot express them.
	Number(String),
	/// A letter used as a symbol: one Unicode letter such as `x`, `A`, or `α`. A letter in bold, double-struck, script, Fraktur, or sans-serif type is its character among Unicode's mathematical letters, such as `𝐯` or `ℝ`. An italic one is the plain letter, since letters in mathematics are italic anyway. Or a function name, in lower case: one of [`FUNCTION_NAMES`](crate::symbols::FUNCTION_NAMES), such as `sin`. Other multi-letter names from MathML (`<mi>max</mi>`) are kept verbatim and reported by renderers that cannot express them.
	Identifier(String),
	/// Words or abbreviations, as printed, with one space between words and none around them: `ft.`, `sq. ft.`, `bags of red marbles`. The marks of punctuation that may be in it are the full stop, the hyphen, and the apostrophe; the parsers of LaTeX and MathML also keep anything else they find, and renderers report what they cannot express.
	Text(String),
	/// An operator, relation, mark of punctuation, or stray delimiter, as its Unicode character (`+`, `−` U+2212, `×`, `≤`, `,`, ...). See [`crate::symbols`]. A single vertical bar is `∣` U+2223 where it means "such that", though Unicode names that character DIVIDES, and `|` where it means "divides" or "given": see [`SUCH_THAT`](crate::symbols::SUCH_THAT) and [`BAR`](crate::symbols::BAR).
	Operator(String),
	/// Explicit grouping with printed delimiters.
	Group {
		/// The opening delimiter: `(`, `[`, or `{`. Empty for one that prints nothing, as LaTeX's `\left.` is.
		open: String,
		/// What the delimiters enclose. Always a `Row`.
		body: Box<Node>,
		/// The closing delimiter, or `None` if the group was never closed. `Some("")` for one that prints nothing, as LaTeX's `\right.` and Office Math's empty `endChr` are: the brace that begins several cases is closed by that.
		close: Option<String>,
	},
	/// A fraction with a horizontal line.
	Fraction {
		/// Above the line. Always a `Row`.
		numerator: Box<Node>,
		/// Below the line. `None` if the input ended before the fraction line (or its equivalent) was written. Always a `Row` when present.
		denominator: Option<Box<Node>>,
		/// False if the input ended inside the fraction.
		closed: bool,
	},
	/// One thing printed over another with no line between them. In parentheses it is a binomial coefficient, which is a [`NodeKind::Group`] that holds this and nothing else: the parentheses are printed, and so they are in the tree.
	Stack {
		/// What is above. Always a `Row`.
		upper: Box<Node>,
		/// What is below. `None` if the input ended before it began. Always a `Row` when present.
		lower: Option<Box<Node>>,
		/// False if the input ended inside the stack.
		closed: bool,
	},
	/// Things laid out in rows and columns: a matrix, the lines of a definition by cases, or equations one under another with their signs lined up. What is printed around it is not part of it: a matrix in brackets is a [`NodeKind::Group`] that holds this and nothing else, and so is a list of cases, whose group has a brace to open it and `Some("")` to close it.
	Table {
		/// The rows from the top, each with its cells from the left. Every cell is a `Row`.
		rows: Vec<Vec<Node>>,
		/// How the columns are set, one for each cell of the longest row.
		columns: Vec<Column>,
		/// False if the input ended inside the table.
		closed: bool,
	},
	/// A radical with a vinculum.
	Radical {
		/// The index (the `3` of a cube root), if one is written. Always a `Row` when present.
		index: Option<Box<Node>>,
		/// Under the vinculum. Always a `Row`.
		radicand: Box<Node>,
		/// False if the input ended inside the radical.
		closed: bool,
	},
	/// A base carrying a subscript, a superscript, or both at once (one directly above the other). Scripts that are *not* simultaneous, as in `{x^2}_1`, are two nested `Scripts` nodes.
	///
	/// Scripts on the left of what they belong to have an empty base, and come before it in the row: `{}^{14}C` is `Scripts` and then `C`.
	Scripts {
		/// What the scripts attach to.
		base: Box<Node>,
		/// The subscript. Always a `Row` when present.
		sub: Option<Box<Node>>,
		/// The superscript. Always a `Row` when present.
		sup: Option<Box<Node>>,
		/// The script that the input ended inside of, or that was cut off by the end of something further out. There is at most one, since what follows an open script is part of it. Always `None` from a notation that does not enclose its scripts, such as Nemeth.
		open: Option<Slot>,
	},
	/// An expression with something printed directly under it, directly over it, or both: a bar, a hat, an arrow, or a brace, or the limits of a sum. A script, by contrast, is beside its base.
	Modified {
		/// What the modifiers are over or under.
		base: Box<Node>,
		/// What is under the base. Always a `Row` when present.
		///
		/// A bar, a dot, and the like are operators: [`MACRON`](crate::symbols::MACRON) is a bar, whether it is over the base or under it, and two of them are a double bar.
		under: Option<Box<Node>>,
		/// What is over the base. Always a `Row` when present.
		over: Option<Box<Node>>,
		/// The part that the input ended inside of, or that was cut off by the end of something further out: the base, or what is under or over it.
		open: Option<Slot>,
	},
	/// Input that was not understood, kept exactly as written.
	Unknown {
		/// The notation the text is in.
		notation: Notation,
		/// The text.
		text: String,
	},
}

/// How a column of a [`NodeKind::Table`] is set. Centred with no rule after it, unless it says otherwise.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
#[non_exhaustive]
pub struct Column {
	/// Where in the column its cells are.
	pub align: Align,
	/// True if a vertical line is between this column and the next, as in an augmented matrix.
	pub rule: bool,
}

impl Column {
	/// A column with its cells at `align` and no rule after it.
	pub fn new(align: Align) -> Column {
		Column { align, rule: false }
	}

	/// The same column with a vertical line between it and the next.
	pub fn with_rule(self) -> Column {
		Column { rule: true, ..self }
	}
}

/// Where in a column of a table its cells are.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Align {
	/// At the left.
	Left,
	/// In the middle.
	#[default]
	Center,
	/// At the right.
	Right,
}

/// `columns` as LaTeX's `array` has them: `l`, `c`, and `r`, with `|` for a rule.
pub(crate) fn column_letters(columns: &[Column]) -> String {
	let mut out = String::with_capacity(columns.len());
	for column in columns {
		out.push(match column.align {
			Align::Left => 'l',
			Align::Center => 'c',
			Align::Right => 'r',
		});
		if column.rule {
			out.push('|');
		}
	}
	out
}

/// `columns` made to fit `rows`: one for each cell of the longest, with no rule after the last. Those that are not there are centred.
pub(crate) fn fit_columns(rows: &[Vec<Node>], mut columns: Vec<Column>) -> Vec<Column> {
	columns.resize(rows.iter().map(Vec::len).max().unwrap_or(0), Column::default());
	if let Some(last) = columns.last_mut() {
		last.rule = false;
	}
	columns
}

/// True if the rows of a table that is `width` cells wide can be filled up with empty cells where a notation wants them all as long. In a table with very many rows and one that is very long, that would be out of proportion to what is in it.
#[cfg(any(feature = "asciimath", feature = "omml"))]
pub(crate) fn can_be_padded(rows: &[Vec<Node>], width: usize) -> bool {
	/// The most cells that are added.
	const MOST: usize = 1000;
	rows.iter().map(|cells| width - cells.len()).sum::<usize>() <= MOST
}

/// True if `columns` are at the right and at the left by turns, as equations with their signs lined up are set.
pub(crate) fn are_aligned_equations(columns: &[Column]) -> bool {
	let turns = [Align::Right, Align::Left].into_iter().cycle();
	columns.len() > 1 && columns.iter().zip(turns).all(|(column, align)| *column == Column::new(align))
}

/// Names a child position of a node.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[non_exhaustive]
pub enum Slot {
	/// The body of a [`NodeKind::Group`].
	Body,
	/// The numerator of a [`NodeKind::Fraction`].
	Numerator,
	/// The denominator of a [`NodeKind::Fraction`].
	Denominator,
	/// What is above in a [`NodeKind::Stack`].
	Upper,
	/// What is below in a [`NodeKind::Stack`].
	Lower,
	/// The index of a [`NodeKind::Radical`].
	Index,
	/// The radicand of a [`NodeKind::Radical`].
	Radicand,
	/// The base of a [`NodeKind::Scripts`] or a [`NodeKind::Modified`].
	Base,
	/// The subscript of a [`NodeKind::Scripts`].
	Subscript,
	/// The superscript of a [`NodeKind::Scripts`].
	Superscript,
	/// What is under the base of a [`NodeKind::Modified`].
	Under,
	/// What is over the base of a [`NodeKind::Modified`].
	Over,
	/// A cell of a [`NodeKind::Table`].
	Cell,
}

impl Node {
	/// A node with the given id and kind.
	pub fn new(id: NodeId, kind: NodeKind) -> Self {
		Node { id, kind }
	}

	/// The items of a row, or `None` if this is not a row.
	pub fn row_items(&self) -> Option<&[Node]> {
		match &self.kind {
			NodeKind::Row(items) => Some(items),
			_ => None,
		}
	}

	/// The stack that is all of this row, if one is. In parentheses that is a binomial coefficient.
	pub(crate) fn only_stack(&self) -> Option<&Node> {
		match self.row_items() {
			Some([only @ Node { kind: NodeKind::Stack { .. }, .. }]) => Some(only),
			_ => None,
		}
	}

	/// Says whether the stack that is all of this row, if one is, is finished. Braille has no closing sign for one, so in a group that is for the group's closing sign to say.
	pub(crate) fn close_only_stack(&mut self, now: bool) {
		if let NodeKind::Row(items) = &mut self.kind
			&& let [Node { kind: NodeKind::Stack { lower: Some(_), closed, .. }, .. }] = items.as_mut_slice()
		{
			*closed = now;
		}
	}

	/// The table that is all of this row, if one is. In brackets that is a matrix.
	pub(crate) fn only_table(&self) -> Option<&Node> {
		match self.row_items() {
			Some([only @ Node { kind: NodeKind::Table { .. }, .. }]) => Some(only),
			_ => None,
		}
	}

	/// True if this is a row with no items.
	pub fn is_empty_row(&self) -> bool {
		matches!(&self.kind, NodeKind::Row(items) if items.is_empty())
	}

	/// The direct children, each with the slot it occupies. Row items come back with `None`. The order is the canonical one used throughout the crate: index before radicand, base before subscript before superscript, and what is under before what is over. The cells of a table come row by row.
	pub fn children(&self) -> impl DoubleEndedIterator<Item = (Option<Slot>, &Node)> {
		/// The parts of a construct, each with its place, of which there are at most three.
		type Parts<'a> = [Option<(Slot, &'a Node)>; 3];
		/// A part that may be missing.
		fn part(slot: Slot, node: &Option<Box<Node>>) -> Option<(Slot, &Node)> {
			node.as_deref().map(|node| (slot, node))
		}
		let rows: &[Vec<Node>] = match &self.kind {
			NodeKind::Table { rows, .. } => rows,
			_ => &[],
		};
		let (items, parts): (&[Node], Parts<'_>) = match &self.kind {
			NodeKind::Row(items) => (items, [None; 3]),
			NodeKind::Number(_)
			| NodeKind::Identifier(_)
			| NodeKind::Text(_)
			| NodeKind::Operator(_)
			| NodeKind::Table { .. }
			| NodeKind::Unknown { .. } => (&[], [None; 3]),
			NodeKind::Group { body, .. } => (&[], [Some((Slot::Body, body)), None, None]),
			NodeKind::Fraction { numerator, denominator, .. } => {
				(&[], [Some((Slot::Numerator, numerator)), part(Slot::Denominator, denominator), None])
			}
			NodeKind::Stack { upper, lower, .. } => (&[], [Some((Slot::Upper, upper)), part(Slot::Lower, lower), None]),
			NodeKind::Radical { index, radicand, .. } => {
				(&[], [part(Slot::Index, index), Some((Slot::Radicand, radicand)), None])
			}
			NodeKind::Scripts { base, sub, sup, .. } => {
				(&[], [Some((Slot::Base, base)), part(Slot::Subscript, sub), part(Slot::Superscript, sup)])
			}
			NodeKind::Modified { base, under, over, .. } => {
				(&[], [Some((Slot::Base, base)), part(Slot::Under, under), part(Slot::Over, over)])
			}
		};
		let parts = parts.into_iter().flatten().map(|(slot, node)| (Some(slot), node));
		let cells = rows.iter().flatten().map(|cell| (Some(Slot::Cell), cell));
		items.iter().map(|node| (None, node)).chain(parts).chain(cells)
	}

	/// The nodes directly inside this one, in reading order.
	pub(crate) fn children_mut(&mut self) -> Vec<&mut Node> {
		match &mut self.kind {
			NodeKind::Row(items) => items.iter_mut().collect(),
			NodeKind::Number(_)
			| NodeKind::Identifier(_)
			| NodeKind::Text(_)
			| NodeKind::Operator(_)
			| NodeKind::Unknown { .. } => Vec::new(),
			NodeKind::Table { rows, .. } => rows.iter_mut().flatten().collect(),
			NodeKind::Group { body, .. } => vec![body],
			NodeKind::Fraction { numerator, denominator, .. }
			| NodeKind::Stack { upper: numerator, lower: denominator, .. } => {
				[Some(numerator), denominator.as_mut()].into_iter().flatten().map(Box::as_mut).collect()
			}
			NodeKind::Radical { index, radicand, .. } => {
				[index.as_mut(), Some(radicand)].into_iter().flatten().map(Box::as_mut).collect()
			}
			NodeKind::Scripts { base, sub, sup, .. } => {
				[Some(base), sub.as_mut(), sup.as_mut()].into_iter().flatten().map(Box::as_mut).collect()
			}
			NodeKind::Modified { base, under, over, .. } => {
				[Some(base), under.as_mut(), over.as_mut()].into_iter().flatten().map(Box::as_mut).collect()
			}
		}
	}

	/// Calls `f` on this node and then on every descendant, parents first.
	pub fn walk<'a>(&'a self, f: &mut dyn FnMut(&'a Node)) {
		f(self);
		for (_, child) in self.children() {
			child.walk(f);
		}
	}

	/// The number of nodes in this subtree, including this one.
	pub fn node_count(&self) -> usize {
		let mut n = 0;
		self.walk(&mut |_| n += 1);
		n
	}

	/// True if this subtree has more than `height` levels of nodes. Unlike [`Node::depth`] this does not recurse, so it is safe on a tree of any height.
	pub(crate) fn is_taller_than(&self, height: usize) -> bool {
		let mut stack = vec![(self, 1usize)];
		while let Some((node, level)) = stack.pop() {
			if level > height {
				return true;
			}
			stack.extend(node.children().map(|(_, child)| (child, level + 1)));
		}
		false
	}

	/// How many levels of nodes this subtree has. A leaf has depth 1.
	pub fn depth(&self) -> usize {
		1 + self.children().map(|(_, c)| c.depth()).max().unwrap_or(0)
	}

	/// True if the last thing in this node is open, so that a delimiter written after it might close that.
	pub(crate) fn ends_open(&self) -> bool {
		match &self.kind {
			NodeKind::Row(items) => items.last().is_some_and(Node::ends_open),
			NodeKind::Group { close, .. } => close.is_none(),
			NodeKind::Fraction { closed, .. }
			| NodeKind::Stack { closed, .. }
			| NodeKind::Table { closed, .. }
			| NodeKind::Radical { closed, .. } => !closed,
			NodeKind::Scripts { sub, sup, open, .. } => {
				open.is_some() || sup.as_ref().or(sub.as_ref()).is_some_and(|last| last.ends_open())
			}
			NodeKind::Modified { open, .. } => open.is_some(),
			NodeKind::Unknown { text, .. } => text.ends_with('\\'),
			NodeKind::Number(_) | NodeKind::Identifier(_) | NodeKind::Text(_) | NodeKind::Operator(_) => false,
		}
	}

	/// True if the two subtrees denote the same notation: same kinds, same text, same completeness, in the same arrangement. Node ids are ignored.
	pub fn same_structure(&self, other: &Node) -> bool {
		fn opt(a: &Option<Box<Node>>, b: &Option<Box<Node>>) -> bool {
			match (a, b) {
				(None, None) => true,
				(Some(a), Some(b)) => a.same_structure(b),
				_ => false,
			}
		}
		match (&self.kind, &other.kind) {
			(NodeKind::Row(a), NodeKind::Row(b)) => {
				a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.same_structure(b))
			}
			(NodeKind::Number(a), NodeKind::Number(b)) => a == b,
			(NodeKind::Identifier(a), NodeKind::Identifier(b)) => a == b,
			(NodeKind::Text(a), NodeKind::Text(b)) => a == b,
			(NodeKind::Operator(a), NodeKind::Operator(b)) => a == b,
			(NodeKind::Group { open: ao, body: ab, close: ac }, NodeKind::Group { open: bo, body: bb, close: bc }) => {
				ao == bo && ac == bc && ab.same_structure(bb)
			}
			(
				NodeKind::Fraction { numerator: an, denominator: ad, closed: ac },
				NodeKind::Fraction { numerator: bn, denominator: bd, closed: bc },
			) => ac == bc && an.same_structure(bn) && opt(ad, bd),
			(
				NodeKind::Stack { upper: au, lower: al, closed: ac },
				NodeKind::Stack { upper: bu, lower: bl, closed: bc },
			) => ac == bc && au.same_structure(bu) && opt(al, bl),
			(
				NodeKind::Table { rows: ar, columns: acolumns, closed: ac },
				NodeKind::Table { rows: br, columns: bcolumns, closed: bc },
			) => {
				let same_cells = |(a, b): (&Vec<Node>, &Vec<Node>)| {
					a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.same_structure(b))
				};
				ac == bc && acolumns == bcolumns && ar.len() == br.len() && ar.iter().zip(br).all(same_cells)
			}
			(
				NodeKind::Radical { index: ai, radicand: ar, closed: ac },
				NodeKind::Radical { index: bi, radicand: br, closed: bc },
			) => ac == bc && opt(ai, bi) && ar.same_structure(br),
			(
				NodeKind::Scripts { base: ab, sub: asub, sup: asup, open: aopen },
				NodeKind::Scripts { base: bb, sub: bsub, sup: bsup, open: bopen },
			) => aopen == bopen && ab.same_structure(bb) && opt(asub, bsub) && opt(asup, bsup),
			(
				NodeKind::Modified { base: ab, under: au, over: ao, open: aopen },
				NodeKind::Modified { base: bb, under: bu, over: bo, open: bopen },
			) => aopen == bopen && ab.same_structure(bb) && opt(au, bu) && opt(ao, bo),
			(NodeKind::Unknown { notation: an, text: at }, NodeKind::Unknown { notation: bn, text: bt }) => {
				an == bn && at == bt
			}
			_ => false,
		}
	}

	/// Checks the shape rules listed in the [module docs](self) and that ids are unique. Returns a description of the first violation.
	pub fn check_invariants(&self) -> Result<(), String> {
		fn slot_is_row(what: &str, n: &Node) -> Result<(), String> {
			if n.row_items().is_none() {
				return Err(format!("{what} of node {} is not a Row", n.id.0));
			}
			Ok(())
		}
		fn check(n: &Node, seen: &mut std::collections::HashSet<NodeId>) -> Result<(), String> {
			if !seen.insert(n.id) {
				return Err(format!("node id {} is used twice", n.id.0));
			}
			match &n.kind {
				NodeKind::Row(items) => {
					if items.iter().any(|i| i.row_items().is_some()) {
						return Err(format!("Row {} directly contains a Row", n.id.0));
					}
				}
				NodeKind::Group { body, .. } => slot_is_row("body", body)?,
				NodeKind::Fraction { numerator, denominator, closed } => {
					slot_is_row("numerator", numerator)?;
					if let Some(d) = denominator {
						slot_is_row("denominator", d)?;
					} else if *closed {
						return Err(format!("Fraction {} is closed but has no denominator", n.id.0));
					}
				}
				NodeKind::Stack { upper, lower, closed } => {
					slot_is_row("upper part", upper)?;
					if let Some(lower) = lower {
						slot_is_row("lower part", lower)?;
					} else if *closed {
						return Err(format!("Stack {} is closed but has no lower part", n.id.0));
					}
				}
				NodeKind::Table { rows, columns, .. } => {
					rows.iter().flatten().try_for_each(|cell| slot_is_row("cell", cell))?;
					if rows.is_empty() || rows.iter().any(Vec::is_empty) {
						return Err(format!("Table {} has no rows, or a row with no cells", n.id.0));
					}
					if rows.iter().map(Vec::len).max() != Some(columns.len()) {
						return Err(format!("the columns of Table {} are not those of its longest row", n.id.0));
					}
					if columns.last().is_some_and(|last| last.rule) {
						return Err(format!("Table {} has a rule after its last column", n.id.0));
					}
				}
				NodeKind::Radical { index, radicand, .. } => {
					if let Some(i) = index {
						slot_is_row("index", i)?;
					}
					slot_is_row("radicand", radicand)?;
				}
				NodeKind::Scripts { base, sub, sup, open } => {
					if let Some(items) = base.row_items()
						&& items.len() == 1
					{
						return Err(format!("base of Scripts {} is a one-item Row", n.id.0));
					}
					if sub.is_none() && sup.is_none() {
						return Err(format!("Scripts {} has neither script", n.id.0));
					}
					let open_is_present = match open {
						None => true,
						Some(Slot::Subscript) => sub.is_some(),
						Some(Slot::Superscript) => sup.is_some(),
						Some(_) => false,
					};
					if !open_is_present {
						return Err(format!("the open script of Scripts {} is not there", n.id.0));
					}
					for s in [sub, sup].into_iter().flatten() {
						slot_is_row("script", s)?;
					}
				}
				NodeKind::Modified { base, under, over, open } => {
					if base.row_items().is_some_and(|items| items.len() == 1) {
						return Err(format!("base of Modified {} is a one-item Row", n.id.0));
					}
					if under.is_none() && over.is_none() {
						return Err(format!("Modified {} has nothing over or under it", n.id.0));
					}
					let open_is_present = match open {
						None | Some(Slot::Base) => true,
						Some(Slot::Under) => under.is_some(),
						Some(Slot::Over) => over.is_some(),
						Some(_) => false,
					};
					if !open_is_present {
						return Err(format!("the open part of Modified {} is not there", n.id.0));
					}
					if let (None, NodeKind::Modified { under: u, over: o, open: None, .. }) = (open, &base.kind)
						&& ((under.is_some() && u.is_none()) || (over.is_some() && o.is_none()))
					{
						return Err(format!("Modified {} leaves a place in its base empty", n.id.0));
					}
					for s in [under, over].into_iter().flatten() {
						slot_is_row("modifier", s)?;
					}
				}
				NodeKind::Number(_)
				| NodeKind::Identifier(_)
				| NodeKind::Text(_)
				| NodeKind::Operator(_)
				| NodeKind::Unknown { .. } => {}
			}
			for (_, c) in n.children() {
				check(c, seen)?;
			}
			Ok(())
		}
		if self.row_items().is_none() {
			return Err("the root is not a Row".to_string());
		}
		check(self, &mut std::collections::HashSet::new())
	}

	/// A multi-line, indented rendering of the tree for people to read.
	pub fn pretty(&self) -> String {
		fn go(n: &Node, place: Option<String>, depth: usize, out: &mut String) {
			for _ in 0..depth {
				out.push_str("  ");
			}
			if let Some(place) = place {
				out.push_str(&format!("{place}: "));
			}
			let head = match &n.kind {
				NodeKind::Row(items) if items.is_empty() => "row (empty)".to_string(),
				NodeKind::Row(_) => "row".to_string(),
				NodeKind::Number(t) => format!("number {t:?}"),
				NodeKind::Identifier(t) => format!("identifier {t:?}"),
				NodeKind::Text(t) => format!("text {t:?}"),
				NodeKind::Operator(t) => format!("operator {t:?}"),
				NodeKind::Group { open, close, .. } => match close {
					Some(c) => format!("group {open:?} {c:?}"),
					None => format!("group {open:?} (unclosed)"),
				},
				NodeKind::Fraction { denominator, closed, .. } => {
					let mut s = "fraction".to_string();
					if denominator.is_none() {
						s.push_str(" (no denominator yet)");
					}
					if !closed {
						s.push_str(" (unclosed)");
					}
					s
				}
				NodeKind::Stack { lower, closed, .. } => {
					let part = if lower.is_none() { " (no lower part yet)" } else { "" };
					format!("stack{part}{}", if *closed { "" } else { " (unclosed)" })
				}
				NodeKind::Table { columns, closed, .. } => {
					format!("table {:?}{}", column_letters(columns), if *closed { "" } else { " (unclosed)" })
				}
				NodeKind::Radical { closed, .. } => {
					if *closed {
						"radical".to_string()
					} else {
						"radical (unclosed)".to_string()
					}
				}
				NodeKind::Scripts { open: Some(slot), .. } => format!("scripts ({} unclosed)", slot.name()),
				NodeKind::Scripts { .. } => "scripts".to_string(),
				NodeKind::Modified { open: Some(slot), .. } => format!("modified ({} unclosed)", slot.name()),
				NodeKind::Modified { .. } => "modified".to_string(),
				NodeKind::Unknown { notation, text } => format!("unknown {} {text:?}", notation.name()),
			};
			out.push_str(&head);
			out.push_str(&format!("  #{}\n", n.id.0));
			if let NodeKind::Table { rows, .. } = &n.kind {
				for (i, cells) in rows.iter().enumerate() {
					for (j, cell) in cells.iter().enumerate() {
						go(cell, Some(format!("cell {},{}", i + 1, j + 1)), depth + 1, out);
					}
				}
				return;
			}
			for (slot, c) in n.children() {
				go(c, slot.map(|slot| slot.name().to_string()), depth + 1, out);
			}
		}
		let mut out = String::new();
		go(self, None, 0, &mut out);
		out
	}
}

impl Slot {
	/// The slot's name in lower case, for example `"numerator"`.
	pub fn name(self) -> &'static str {
		match self {
			Slot::Body => "body",
			Slot::Numerator => "numerator",
			Slot::Denominator => "denominator",
			Slot::Upper => "upper",
			Slot::Lower => "lower",
			Slot::Index => "index",
			Slot::Radicand => "radicand",
			Slot::Base => "base",
			Slot::Subscript => "subscript",
			Slot::Superscript => "superscript",
			Slot::Under => "under",
			Slot::Over => "over",
			Slot::Cell => "cell",
		}
	}
}

/// A compact, single-line S-expression. It contains everything [`Node::same_structure`] compares and nothing else, so two trees print the same text exactly when they have the same structure.
///
/// ```text
/// (row (num "1") (op "+") (frac (row (id "x")) (row (num "2"))))
/// ```
impl fmt::Display for Node {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		match &self.kind {
			NodeKind::Row(items) => {
				f.write_str("(row")?;
				for i in items {
					write!(f, " {i}")?;
				}
				f.write_str(")")
			}
			NodeKind::Number(t) => write!(f, "(num {t:?})"),
			NodeKind::Identifier(t) => write!(f, "(id {t:?})"),
			NodeKind::Text(t) => write!(f, "(text {t:?})"),
			NodeKind::Operator(t) => write!(f, "(op {t:?})"),
			NodeKind::Group { open, body, close } => {
				write!(f, "(group {open:?} {body} ")?;
				match close {
					Some(c) => write!(f, "{c:?})"),
					None => f.write_str("unclosed)"),
				}
			}
			NodeKind::Fraction { numerator, denominator, closed } => {
				write!(f, "(frac {numerator} ")?;
				match denominator {
					Some(d) => write!(f, "{d}")?,
					None => f.write_str("none")?,
				}
				if !closed {
					f.write_str(" unclosed")?;
				}
				f.write_str(")")
			}
			NodeKind::Stack { upper, lower, closed } => {
				write!(f, "(stack {upper} ")?;
				match lower {
					Some(lower) => write!(f, "{lower}")?,
					None => f.write_str("none")?,
				}
				f.write_str(if *closed { ")" } else { " unclosed)" })
			}
			NodeKind::Table { rows, columns, closed } => {
				write!(f, "(table {:?}", column_letters(columns))?;
				for cells in rows {
					f.write_str(" (cells")?;
					cells.iter().try_for_each(|cell| write!(f, " {cell}"))?;
					f.write_str(")")?;
				}
				f.write_str(if *closed { ")" } else { " unclosed)" })
			}
			NodeKind::Radical { index, radicand, closed } => {
				match index {
					Some(i) => write!(f, "(root {i} {radicand}")?,
					None => write!(f, "(sqrt {radicand}")?,
				}
				if !closed {
					f.write_str(" unclosed")?;
				}
				f.write_str(")")
			}
			NodeKind::Scripts { base, sub, sup, open } => {
				let unclosed = |slot| if *open == Some(slot) { " unclosed" } else { "" };
				write!(f, "(scripts {base}")?;
				if let Some(s) = sub {
					write!(f, " (sub {s}{})", unclosed(Slot::Subscript))?;
				}
				if let Some(s) = sup {
					write!(f, " (sup {s}{})", unclosed(Slot::Superscript))?;
				}
				f.write_str(")")
			}
			NodeKind::Modified { base, under, over, open } => {
				let unclosed = |slot| if *open == Some(slot) { " unclosed" } else { "" };
				write!(f, "(modified {base}{}", unclosed(Slot::Base))?;
				if let Some(s) = under {
					write!(f, " (under {s}{})", unclosed(Slot::Under))?;
				}
				if let Some(s) = over {
					write!(f, " (over {s}{})", unclosed(Slot::Over))?;
				}
				f.write_str(")")
			}
			NodeKind::Unknown { notation, text } => write!(f, "(unknown {} {text:?})", notation.name()),
		}
	}
}

/// The scripts given to [`TreeBuilder::scripts`]: a subscript, a superscript, or both, each the items of its row.
#[derive(Clone, Debug)]
pub enum SubSup {
	/// A subscript only.
	Sub(Vec<Node>),
	/// A superscript only.
	Sup(Vec<Node>),
	/// A subscript and a superscript.
	Both(Vec<Node>, Vec<Node>),
}

impl SubSup {
	/// The scripts that are there, or `None` if neither is.
	pub fn new(sub: Option<Vec<Node>>, sup: Option<Vec<Node>>) -> Option<SubSup> {
		match (sub, sup) {
			(Some(sub), Some(sup)) => Some(SubSup::Both(sub, sup)),
			(Some(sub), None) => Some(SubSup::Sub(sub)),
			(None, Some(sup)) => Some(SubSup::Sup(sup)),
			(None, None) => None,
		}
	}
}

/// What [`TreeBuilder::modified`] puts under an expression, over it, or both, each the items of its row.
#[derive(Clone, Debug)]
pub enum UnderOver {
	/// Something under it only.
	Under(Vec<Node>),
	/// Something over it only.
	Over(Vec<Node>),
	/// Something under it and something over it.
	Both(Vec<Node>, Vec<Node>),
}

impl UnderOver {
	/// What is there, or `None` if nothing is under or over.
	pub fn new(under: Option<Vec<Node>>, over: Option<Vec<Node>>) -> Option<UnderOver> {
		match (under, over) {
			(Some(under), Some(over)) => Some(UnderOver::Both(under, over)),
			(Some(under), None) => Some(UnderOver::Under(under)),
			(None, Some(over)) => Some(UnderOver::Over(over)),
			(None, None) => None,
		}
	}
}

/// Builds trees by hand, for tests and for consumers that construct notation rather than parse it. Each method allocates a fresh id.
///
/// ```
/// use mathbridge::tree::TreeBuilder;
/// let mut b = TreeBuilder::new();
/// let one = b.number("1");
/// let two = b.number("2");
/// let half = b.fraction(vec![one], vec![two]);
/// let tree = b.row(vec![half]);
/// assert_eq!(tree.to_string(), r#"(row (frac (row (num "1")) (row (num "2"))))"#);
/// ```
#[derive(Debug, Default)]
pub struct TreeBuilder {
	ids: NodeIds,
}

impl TreeBuilder {
	/// A builder whose first node gets id 0.
	pub fn new() -> Self {
		Self::default()
	}

	fn node(&mut self, kind: NodeKind) -> Node {
		Node { id: self.ids.fresh(), kind }
	}

	/// A row of `items`. Rows among the items are spliced in, so the result never nests rows directly.
	pub fn row(&mut self, items: Vec<Node>) -> Node {
		let mut flat = Vec::with_capacity(items.len());
		for item in items {
			match item.kind {
				NodeKind::Row(inner) => flat.extend(inner),
				_ => flat.push(item),
			}
		}
		self.node(NodeKind::Row(flat))
	}

	/// A numeral.
	pub fn number(&mut self, text: &str) -> Node {
		self.node(NodeKind::Number(text.to_string()))
	}

	/// An identifier.
	pub fn identifier(&mut self, text: &str) -> Node {
		self.node(NodeKind::Identifier(text.to_string()))
	}

	/// Words or abbreviations.
	pub fn text(&mut self, text: &str) -> Node {
		self.node(NodeKind::Text(text.to_string()))
	}

	/// An operator.
	pub fn operator(&mut self, text: &str) -> Node {
		self.node(NodeKind::Operator(text.to_string()))
	}

	/// A closed group.
	pub fn group(&mut self, open: &str, body: Vec<Node>, close: &str) -> Node {
		let body = Box::new(self.row(body));
		self.node(NodeKind::Group { open: open.to_string(), body, close: Some(close.to_string()) })
	}

	/// A complete fraction.
	pub fn fraction(&mut self, numerator: Vec<Node>, denominator: Vec<Node>) -> Node {
		let numerator = Box::new(self.row(numerator));
		let denominator = Some(Box::new(self.row(denominator)));
		self.node(NodeKind::Fraction { numerator, denominator, closed: true })
	}

	/// One thing over another with no line between them. A binomial coefficient is this in parentheses: `b.group("(", vec![stack], ")")`.
	pub fn stack(&mut self, upper: Vec<Node>, lower: Vec<Node>) -> Node {
		let upper = Box::new(self.row(upper));
		let lower = Some(Box::new(self.row(lower)));
		self.node(NodeKind::Stack { upper, lower, closed: true })
	}

	/// A complete table, given the cells of each of its rows, each cell the items in it. Columns that `columns` does not go as far as are centred, and it may be empty. A matrix is this in brackets: `b.group("[", vec![table], "]")`.
	pub fn table(&mut self, rows: Vec<Vec<Vec<Node>>>, columns: &[Column]) -> Node {
		let mut rows: Vec<Vec<Node>> =
			rows.into_iter().map(|cells| cells.into_iter().map(|cell| self.row(cell)).collect()).collect();
		// No table is without a cell.
		if rows.is_empty() {
			rows.push(Vec::new());
		}
		for cells in rows.iter_mut().filter(|cells| cells.is_empty()) {
			cells.push(self.row(Vec::new()));
		}
		let columns = fit_columns(&rows, columns.to_vec());
		self.node(NodeKind::Table { rows, columns, closed: true })
	}

	/// A complete square root.
	pub fn sqrt(&mut self, radicand: Vec<Node>) -> Node {
		let radicand = Box::new(self.row(radicand));
		self.node(NodeKind::Radical { index: None, radicand, closed: true })
	}

	/// A complete radical with an index.
	pub fn root(&mut self, index: Vec<Node>, radicand: Vec<Node>) -> Node {
		let index = Some(Box::new(self.row(index)));
		let radicand = Box::new(self.row(radicand));
		self.node(NodeKind::Radical { index, radicand, closed: true })
	}

	/// `base` with a subscript, a superscript, or both. `base` is used as is unless it is a one-item row, which is unwrapped.
	pub fn scripts(&mut self, base: Node, scripts: SubSup) -> Node {
		let (sub, sup) = match scripts {
			SubSup::Sub(sub) => (Some(sub), None),
			SubSup::Sup(sup) => (None, Some(sup)),
			SubSup::Both(sub, sup) => (Some(sub), Some(sup)),
		};
		let base = match base.kind {
			NodeKind::Row(mut items) if items.len() == 1 => items.pop().expect("one item"),
			kind => Node { id: base.id, kind },
		};
		let sub = sub.map(|s| Box::new(self.row(s)));
		let sup = sup.map(|s| Box::new(self.row(s)));
		self.node(NodeKind::Scripts { base: Box::new(base), sub, sup, open: None })
	}

	/// `base` with something printed under it, over it, or both. `base` is used as is unless it is a one-item row, which is unwrapped.
	pub fn modified(&mut self, base: Node, marks: UnderOver) -> Node {
		let (under, over) = match marks {
			UnderOver::Under(under) => (Some(under), None),
			UnderOver::Over(over) => (None, Some(over)),
			UnderOver::Both(under, over) => (Some(under), Some(over)),
		};
		let base = match base.kind {
			NodeKind::Row(mut items) if items.len() == 1 => items.pop().expect("one item"),
			kind => Node { id: base.id, kind },
		};
		let under = under.map(|s| Box::new(self.row(s)));
		let over = over.map(|s| Box::new(self.row(s)));
		self.node(NodeKind::Modified { base: Box::new(base), under, over, open: None })
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn sample(b: &mut TreeBuilder) -> Node {
		let x = b.identifier("x");
		let two = b.number("2");
		let x2 = b.scripts(x, SubSup::Sup(vec![two]));
		let plus = b.operator("+");
		let one = b.number("1");
		let rad = b.sqrt(vec![x2, plus, one]);
		b.row(vec![rad])
	}

	#[test]
	fn display_is_structural() {
		let mut b = TreeBuilder::new();
		let t = sample(&mut b);
		assert_eq!(t.to_string(), r#"(row (sqrt (row (scripts (id "x") (sup (row (num "2")))) (op "+") (num "1"))))"#);
		t.check_invariants().unwrap();
	}

	#[test]
	fn same_structure_ignores_ids() {
		let mut b1 = TreeBuilder::new();
		let t1 = sample(&mut b1);
		let mut b2 = TreeBuilder::new();
		let _burn = b2.number("9");
		let t2 = sample(&mut b2);
		assert_ne!(t1.id, t2.id);
		assert!(t1.same_structure(&t2));
		assert_eq!(t1.to_string(), t2.to_string());
	}

	#[test]
	fn same_structure_sees_incompleteness() {
		let mut b = TreeBuilder::new();
		let one = b.number("1");
		let two = b.number("2");
		let closed = b.fraction(vec![one], vec![two]);
		let mut open = closed.clone();
		if let NodeKind::Fraction { closed, .. } = &mut open.kind {
			*closed = false;
		}
		assert!(!closed.same_structure(&open));
		assert_ne!(closed.to_string(), open.to_string());
	}

	#[test]
	fn invariants_catch_bad_shapes() {
		let mut b = TreeBuilder::new();
		let leaf = b.number("1");
		assert!(leaf.check_invariants().is_err(), "root must be a row");

		let inner = b.row(vec![]);
		let outer = Node::new(NodeId(99), NodeKind::Row(vec![inner]));
		assert!(outer.check_invariants().is_err(), "nested rows");

		let a = Node::new(NodeId(1), NodeKind::Number("1".into()));
		let dup = Node::new(NodeId(1), NodeKind::Row(vec![a]));
		assert!(dup.check_invariants().is_err(), "duplicate ids");
	}

	#[test]
	fn tables() {
		let mut b = TreeBuilder::new();
		let cells = vec![vec![vec![b.number("1")], vec![]], vec![vec![b.identifier("x")]]];
		let table = b.table(cells, &[Column::new(Align::Left).with_rule()]);
		let tree = b.row(vec![table]);
		tree.check_invariants().unwrap();
		assert_eq!(tree.to_string(), r#"(row (table "l|c" (cells (row (num "1")) (row)) (cells (row (id "x")))))"#);
		assert_eq!(tree.depth(), 4);
		assert!(tree.pretty().contains("cell 2,1: row"), "{}", tree.pretty());
		let last: Vec<String> =
			tree.row_items().unwrap()[0].children().rev().map(|(_, cell)| cell.to_string()).collect();
		assert_eq!(last, [r#"(row (id "x"))"#, "(row)", r#"(row (num "1"))"#]);

		// A rule is between two columns, and there is no table without a cell.
		let empty = b.table(Vec::new(), &[Column::default().with_rule()]);
		let empty = b.row(vec![empty]);
		empty.check_invariants().unwrap();
		assert_eq!(empty.to_string(), r#"(row (table "c" (cells (row))))"#);
		assert!(!empty.same_structure(&tree) && tree.same_structure(&tree));
	}

	#[test]
	fn builder_flattens_rows_and_unwraps_bases() {
		let mut b = TreeBuilder::new();
		let x = b.identifier("x");
		let inner = b.row(vec![x]);
		let two = b.number("2");
		let s = b.scripts(inner, SubSup::Sup(vec![two]));
		let t = b.row(vec![s]);
		t.check_invariants().unwrap();
		assert_eq!(t.to_string(), r#"(row (scripts (id "x") (sup (row (num "2")))))"#);
		assert_eq!(t.depth(), 4);
		assert_eq!(t.node_count(), 5);
	}
}
