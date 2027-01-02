//! What has to survive being written and read again. Included with `#[path]` by the property tests and by the fuzz targets in `fuzz/`.
//!
//! `docs/architecture.md` ("Equivalence") says what is and is not kept.

use mathbridge::{
	DiagnosticClass, DiagnosticCode, Node, NodeKind, Notation, Options, parse, render, translate,
	tree::{Align, Column},
};

/// `tree` as `notation` can show its tables. Cells with nothing in them at the end of a row cannot be seen in any. AsciiMath, UnicodeMath, and braille do not say where in a column its cells are.
fn as_shown(tree: &Node, notation: Notation) -> Node {
	let mut tree = tree.clone();
	settle_tables(
		&mut tree,
		matches!(notation, Notation::AsciiMath | Notation::UnicodeMath | Notation::Nemeth | Notation::Ueb),
	);
	tree
}

/// True if `read`, which was read from `notation`, is `tree` as it can show it.
fn same_as_shown(read: &Node, tree: &Node, notation: Notation) -> bool {
	let (read, meant) = (as_shown(read, notation), as_shown(tree, notation));
	// Braille writes the two sides of an equation in a column together, and what a definition by cases says with its condition.
	read.same_structure(&meant)
		|| (matches!(notation, Notation::Nemeth | Notation::Ueb)
			&& (same_but_for_dashes(&read, &meant)
				|| (has_lines(tree) && same_but_for_dashes(&as_lines(&read), &as_lines(&meant)))))
}

/// True if a table in `tree` is a definition by cases, or equations with their signs lined up.
fn has_lines(tree: &Node) -> bool {
	let mut found = false;
	tree.walk(&mut |node| {
		found |= match &node.kind {
			NodeKind::Group { open, close, .. } => open == "{" && close.as_deref().is_none_or(str::is_empty),
			NodeKind::Table { columns, .. } => {
				columns.len() > 1 && columns[0].align == Align::Right && columns[1].align == Align::Left
			}
			_ => false,
		};
	});
	found
}

/// `tree` with everything in a row of a table in one cell.
fn as_lines(tree: &Node) -> Node {
	let mut tree = tree.clone();
	each_table(&mut tree, &|rows, columns| {
		for cells in rows.iter_mut() {
			let items = cells.iter().filter_map(Node::row_items).flatten().cloned().collect();
			*cells = vec![Node::new(cells[0].id, NodeKind::Row(items))];
		}
		*columns = vec![Column::default()];
	});
	tree
}

fn settle_tables(tree: &mut Node, centered: bool) {
	each_table(tree, &|rows, columns| {
		for cells in rows.iter_mut() {
			while cells.len() > 1 && cells.last().is_some_and(Node::is_empty_row) {
				cells.pop();
			}
		}
		if centered {
			columns.iter_mut().for_each(|column| column.align = Align::Center);
		}
		columns.truncate(rows.iter().map(Vec::len).max().unwrap_or(0));
		columns.last_mut().into_iter().for_each(|column| column.rule = false);
	});
}

/// Changes the rows and the columns of a table.
type Change<'a> = &'a dyn Fn(&mut Vec<Vec<Node>>, &mut Vec<Column>);

fn each_table(node: &mut Node, change: Change) {
	if let NodeKind::Table { rows, columns, .. } = &mut node.kind {
		change(rows, columns);
	}
	let each = |child: &mut Node| each_table(child, change);
	match &mut node.kind {
		NodeKind::Row(items) => items.iter_mut().for_each(each),
		NodeKind::Group { body, .. } => each(body),
		NodeKind::Fraction { numerator: above, denominator: below, .. }
		| NodeKind::Stack { upper: above, lower: below, .. } => {
			each(above);
			below.iter_mut().for_each(|row| each(row));
		}
		NodeKind::Table { rows, .. } => rows.iter_mut().flatten().for_each(each),
		NodeKind::Radical { index, radicand, .. } => {
			index.iter_mut().for_each(|row| each(row));
			each(radicand);
		}
		NodeKind::Scripts { base, sub: below, sup: above, .. }
		| NodeKind::Modified { base, under: below, over: above, .. } => {
			each(base);
			below.iter_mut().chain(above).for_each(|row| each(row));
		}
		_ => {}
	}
}

/// True if `read`, which was read from braille, is `tree`. Braille has one dash for both lengths, Nemeth one pair of double quotation marks, and no way to write a delimiter that prints nothing.
pub fn same_but_for_dashes(read: &Node, tree: &Node) -> bool {
	// A delimiter that prints nothing, as Office Math's empty `endChr` does, is not written in braille, and so the group reads back as not closed.
	let plain = |node: &Node| {
		node.to_string().replace('—', "–").replace('«', "“").replace('»', "”").replace(r#" "")"#, " unclosed)")
	};
	read.same_structure(tree) || plain(read) == plain(tree)
}

/// Braille does not show whether a full stop or the like beside a word is in the tree as part of the text or on its own, and a space before one that is in a text is not kept.
fn mark_beside_word(tree: &Node) -> bool {
	let marks = [".", ",", ";", ":", "?"];
	let mut found = false;
	tree.walk(&mut |node| {
		found |= matches!(&node.kind, NodeKind::Text(text)
			if marks.iter().any(|mark| text.starts_with(mark) || text.contains(&format!(" {mark}"))));
		found |= node.row_items().is_some_and(|items| {
			items.windows(2).any(|pair| {
				matches!((&pair[0].kind, &pair[1].kind),
					(NodeKind::Text(_), NodeKind::Operator(op)) if marks.contains(&op.as_str()))
			})
		});
	});
	found
}

/// True if `tree` has what neither print nor Nemeth shows: scripts on several items at once, or numerals side by side.
fn not_seen_in_nemeth(tree: &Node) -> bool {
	let numeral = |node: &Node| match &node.kind {
		NodeKind::Number(_) => true,
		NodeKind::Scripts { base, .. } => matches!(base.kind, NodeKind::Number(_)),
		_ => false,
	};
	let mut found = false;
	tree.walk(&mut |node| {
		found |= match &node.kind {
			NodeKind::Row(items) => {
				items.windows(2).any(|pair| matches!(pair[0].kind, NodeKind::Number(_)) && numeral(&pair[1]))
			}
			NodeKind::Scripts { base, .. } => base.row_items().is_some_and(|items| !items.is_empty()),
			_ => false,
		};
	});
	found
}

/// True if the braille for `tree` can come back as another tree with nothing said, because the two print the same.
fn prints_as_another(notation: Notation, tree: &Node) -> bool {
	match notation {
		Notation::Nemeth => mark_beside_word(tree) || not_seen_in_nemeth(tree),
		Notation::Ueb => mark_beside_word(tree),
		_ => false,
	}
}

/// A tree that a notation can write without any complaint is read back from that notation as the same tree, and writing it again gives the same text.
///
/// A writer reads what it wrote, and reports it if it is not what was meant. So this fails only where that does not see a difference. See also [`read_otherwise`].
pub fn check_read_back(tree: &Node, options: &Options) {
	if let Err(problem) = tree.check_invariants() {
		panic!("{problem}\n{}", tree.pretty());
	}
	for notation in Notation::ALL {
		let written = render(tree, notation, options);
		if !written.diagnostics.is_empty() {
			continue;
		}
		if prints_as_another(notation, tree) {
			continue;
		}
		let read = parse(written.text(), notation, options);
		assert!(
			same_as_shown(read.tree(), tree, notation)
				|| (matches!(notation, Notation::Nemeth | Notation::Ueb) && same_but_for_dashes(read.tree(), tree)),
			"{notation}: {:?}\n  was written from {tree}\n  and read back as {}",
			written.text(),
			read.tree()
		);
		let again = read.render(notation, options);
		assert_eq!(again.text(), written.text(), "{notation}: not stable");
		// AsciiMath writes nothing that it does not read.
		assert!(
			notation != Notation::AsciiMath || !read.has(DiagnosticClass::Unsupported),
			"{:?} from {tree}: {:?}",
			written.text(),
			read.diagnostics
		);
	}
}

/// The notations in which `tree` was written as something that is read as something else, going by what the writer reports, with what it wrote.
#[allow(dead_code, reason = "not every file that includes this needs it")]
pub fn read_otherwise(tree: &Node, options: &Options) -> Vec<(Notation, String)> {
	let mut found = Vec::new();
	for notation in Notation::ALL {
		let written = render(tree, notation, options);
		if written.diagnostics.iter().any(|d| d.code == DiagnosticCode::ReadOtherwise) {
			found.push((notation, written.text().to_string()));
		}
	}
	found
}

/// Going through a second notation changes nothing either: A to B to A is A, when A and B can both write the tree without complaint.
pub fn check_through_others(tree: &Node, options: &Options) {
	for a in Notation::ALL {
		let first = render(tree, a, options);
		if !first.diagnostics.is_empty() {
			continue;
		}
		if prints_as_another(a, tree) {
			continue;
		}
		for b in Notation::ALL {
			let there = translate(first.text(), a, b, options);
			if !there.rendered().diagnostics.is_empty() {
				continue;
			}
			if prints_as_another(b, there.parsed().tree()) {
				continue;
			}
			// What braille has no way to write: one length of dash, Nemeth's angle quotation marks, and a delimiter that prints nothing.
			let printed = there.parsed().tree().to_string();
			let kept = match b {
				Notation::Nemeth => ["—", "«", "»", r#" "")"#].iter().all(|sign| !printed.contains(sign)),
				Notation::Ueb => !printed.contains('—') && !printed.contains(r#" "")"#),
				_ => true,
			};
			if !kept {
				continue;
			}
			let back = translate(there.text(), b, a, options);
			// What `b` does not show of a table comes back as `b` has it.
			let table = printed.contains("(table ");
			if table && !back.parsed().tree().same_structure(there.parsed().tree()) {
				let (read, meant) = (back.parsed().tree(), there.parsed().tree());
				assert!(same_as_shown(read, meant, b), "{a} through {b}, which was {:?}", there.text());
				continue;
			}
			assert_eq!(back.text(), first.text(), "{a} through {b}, which was {:?}", there.text());
		}
	}
}
