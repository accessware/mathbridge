//! Reading back what a renderer wrote.
//!
//! Braille has fewer signs than print has meanings, and a reader settles what is left by context. Where that goes wrong is hard to foresee case by case, so a renderer can have its output read and compared instead.

use std::collections::{HashMap, HashSet};

use crate::{
	Notation, Options, Parsed, Rendered, Unclosed,
	diag::{self, Diagnostic, DiagnosticClass, DiagnosticCode},
	letters,
	map::{Part, Segment},
	symbols::{self as sym, OperatorClass, operator_class, prime_count, single_char},
	text::Span,
	tree::{Align, Column, Node, NodeId, NodeKind, column_letters},
};

/// What to do where the braille is read as it was meant, but with a notice that it has another reading.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Notices {
	Report,
	Ignore,
}

/// Reads what was written with `parse`, and reports it if that does not give `tree` again for certain. What is reported already is not reported again, and is left out of the comparison, with what was written for it; the rest is compared all the same.
pub(crate) fn read_back(
	tree: &Node,
	rendered: &mut Rendered,
	options: &Options,
	notices: Notices,
	parse: impl Fn(&str, &Options) -> Parsed,
) {
	// Read at the caller's own depth: what was written can nest deeper than the tree, as a base in UEB's grouping indicators does, and a reader allowed deeper could take more of the stack than the caller allowed for. What nests too deeply to read is not compared.
	let mut options = options.clone();
	options.limits.max_input_bytes = usize::MAX;
	options.ueb.input = Some(options.ueb.output);
	options.nemeth.input = Some(options.nemeth.output);
	let read = parse(&rendered.text, &options);
	if is_too_deep(&read) {
		return;
	}
	let nemeth = rendered.notation == Notation::Nemeth;
	let printed = (nemeth || has_table(tree)).then(|| (as_printed(tree, nemeth), as_printed(&read.tree, nemeth)));
	let (wanted_tree, read_tree) = printed.as_ref().map_or((tree, &read.tree), |(wanted, read)| (wanted, read));
	if let Some((wanted, got)) = first_difference(wanted_tree, read_tree, rendered, &read) {
		let node = wanted.as_ref().map_or(tree.id, |w| w.1);
		let whole = wholes(wanted_tree, node, rendered, read_tree, &read);
		diag::push_capped(&mut rendered.diagnostics, read_otherwise(node, wanted.as_ref(), &got, whole));
	}
	if notices == Notices::Ignore {
		return;
	}
	// What the reader noticed is reported too, where it is not said already: elsewhere in the expression, a misreading that was reported does not make another reading less likely.
	// That a bar's partner may still come concerns only what is being typed.
	let matters = |d: &&Diagnostic| d.class() != DiagnosticClass::Incomplete && d.code != DiagnosticCode::BarMayOpen;
	for found in read.diagnostics.iter().filter(matters) {
		let at = found.span.map_or(0, |span| span.start);
		let segment = rendered.segments.get(rendered.segments.partition_point(|s| s.span.end <= at));
		let node = segment.map_or(tree.id, |s| s.node);
		let said = |d: &Diagnostic| d.class() == DiagnosticClass::Ambiguous || d.code == DiagnosticCode::ReadOtherwise;
		if rendered.diagnostics.iter().any(|d| said(d) && d.node == Some(node)) {
			continue;
		}
		let mut diagnostic = Diagnostic::for_node(DiagnosticCode::AmbiguousSymbol, node, found.message.clone());
		diagnostic.alternatives = found.alternatives.clone();
		diag::push_capped(&mut rendered.diagnostics, diagnostic);
	}
}

/// `tree` without what print does not show either, which Nemeth then has no way to write and no need to: that a script is on several items and not on the last of them (`{ab}^2`), and that a numeral is two side by side. In both codes, which columns of a table are written as one: if `nemeth` is false, that is all that is settled.
fn as_printed(tree: &Node, nemeth: bool) -> Node {
	let mut tree = tree.clone();
	settle_tables(&mut tree);
	if nemeth {
		settle_as_printed(&mut tree);
	}
	tree
}

fn has_table(tree: &Node) -> bool {
	let mut found = false;
	tree.walk(&mut |node| found |= matches!(node.kind, NodeKind::Table { .. }));
	found
}

/// True if these delimiters are those of a definition by cases, which has one only at the left. What is not closed yet in a brace may as well be one.
#[cfg(any(feature = "nemeth", feature = "ueb"))]
fn is_open_ended(open: &str, close: Option<&str>) -> bool {
	match close {
		Some(close) => close.is_empty() && operator_class(open) == OperatorClass::Open,
		None => open == "{",
	}
}

#[cfg(any(feature = "nemeth", feature = "ueb"))]
fn settle_tables(node: &mut Node) {
	if let NodeKind::Group { open, body, close } = &mut node.kind
		&& let Some(table) = body.only_table()
		&& let std::borrow::Cow::Owned(table) =
			crate::spatial::run_together(table, is_open_ended(open, close.as_deref()))
	{
		body.kind = NodeKind::Row(vec![table]);
	}
	node.children_mut().into_iter().for_each(settle_tables);
}

/// No braille is written in this build.
#[cfg(not(any(feature = "nemeth", feature = "ueb")))]
fn settle_tables(_: &mut Node) {}

fn settle_as_printed(node: &mut Node) {
	match &mut node.kind {
		NodeKind::Row(items) => {
			let mut out: Vec<Node> = Vec::with_capacity(items.len());
			for mut item in items.drain(..) {
				settle_as_printed(&mut item);
				if let NodeKind::Scripts { base, .. } = &mut item.kind
					&& let NodeKind::Row(inner) = &mut base.kind
					&& let Some(last) = inner.pop()
				{
					let before = std::mem::take(inner);
					**base = last;
					before.into_iter().for_each(|item| push_as_printed(&mut out, item));
				}
				push_as_printed(&mut out, item);
			}
			*items = out;
		}
		NodeKind::Group { body, .. } => settle_as_printed(body),
		NodeKind::Fraction { numerator, denominator, .. }
		| NodeKind::Stack { upper: numerator, lower: denominator, .. } => {
			settle_as_printed(numerator);
			denominator.iter_mut().for_each(|part| settle_as_printed(part));
		}
		NodeKind::Radical { index, radicand, .. } => {
			index.iter_mut().for_each(|part| settle_as_printed(part));
			settle_as_printed(radicand);
		}
		NodeKind::Table { rows, .. } => rows.iter_mut().flatten().for_each(settle_as_printed),
		NodeKind::Scripts { base, sub, sup, .. } => {
			settle_as_printed(base);
			sub.iter_mut().chain(sup).for_each(|part| settle_as_printed(part));
		}
		NodeKind::Modified { base, under, over, .. } => {
			settle_as_printed(base);
			under.iter_mut().chain(over).for_each(|part| settle_as_printed(part));
		}
		_ => {}
	}
}

/// Adds `item`, which a numeral before it joins if it begins with one.
fn push_as_printed(out: &mut Vec<Node>, mut item: Node) {
	let numeral = match &mut item.kind {
		NodeKind::Scripts { base, .. } => &mut base.kind,
		kind => kind,
	};
	if let NodeKind::Number(text) = numeral
		&& let Some(Node { kind: NodeKind::Number(before), .. }) = out.last()
	{
		text.insert_str(0, before);
		out.pop();
	}
	out.push(item);
}

/// Does the same for what was written in print, where a finished tree has to come back as it was. One with something still open comes back as it was only where the writer leaves it open as it was typed; by default print is closed for the reader's sake, and is then not compared. Nor is a tree with something in it that was not understood, which is written as it came.
pub(crate) fn read_back_print(
	tree: &Node,
	rendered: &mut Rendered,
	options: &Options,
	parse: impl Fn(&str, &Options) -> Parsed,
) {
	let unclosed = match rendered.notation {
		Notation::Latex => options.latex.unclosed,
		Notation::AsciiMath => options.asciimath.unclosed,
		Notation::UnicodeMath => options.unicodemath.unclosed,
		_ => Unclosed::Close,
	};
	if has_unknown(tree) || (!is_closed(tree) && unclosed != Unclosed::AsTyped) {
		return;
	}
	let mut options = options.clone();
	options.limits.max_input_bytes = usize::MAX;
	let read = parse(&rendered.text, &options);
	if is_too_deep(&read) || read.tree.same_structure(tree) {
		return;
	}
	if let Some((wanted, got)) = first_difference(tree, &read.tree, rendered, &read) {
		let node = wanted.as_ref().map_or(tree.id, |w| w.1);
		let whole = wholes(tree, node, rendered, &read.tree, &read);
		diag::push_capped(&mut rendered.diagnostics, read_otherwise(node, wanted.as_ref(), &got, whole));
	}
}

/// What is left out of the comparison, on each side: what the renderer has reported already, and what reading that took with it, since a misreading that is reported can spread to what is next to it. A bar that is read as opening a pair, for one, takes in what follows it.
#[derive(Default)]
struct LeftOut {
	/// Nodes of the tree that was written.
	wanted: HashSet<NodeId>,
	/// Nodes of what was read.
	got: HashSet<NodeId>,
	/// Nodes of the tree that was written that hold something reported. A report can be named on a part of what it concerns, such as the first of the scripts that will be read as being on something else, and a difference in one of these may be the same thing again.
	above: HashSet<NodeId>,
}

impl LeftOut {
	fn find(tree: &Node, rendered: &Rendered, parsed: &Parsed) -> LeftOut {
		// That something is still to come is said of the tree, not of what was written for it, which can be read as it was meant all the same.
		let named: HashSet<NodeId> = rendered
			.diagnostics
			.iter()
			.filter(|d| d.class() != DiagnosticClass::Incomplete)
			.filter_map(|d| d.node)
			.collect();
		if named.is_empty() {
			return LeftOut::default();
		}
		// What was reported, with all that is in it, and what holds it.
		let mut wanted = HashSet::new();
		let mut parents = HashMap::new();
		let mut inside = vec![(tree, false)];
		while let Some((node, within)) = inside.pop() {
			let within = within || named.contains(&node.id);
			if within {
				wanted.insert(node.id);
			}
			for (_, child) in node.children() {
				parents.insert(child.id, node);
				inside.push((child, within));
			}
		}
		let mut above = HashSet::new();
		for id in &named {
			let mut at = *id;
			while let Some(parent) = parents.get(&at) {
				if !matches!(parent.kind, NodeKind::Row(_)) && !above.insert(parent.id) {
					break;
				}
				at = parent.id;
			}
		}
		// Spaces and the like are put with one node or another as it happens, and are not what it is read from.
		let print = |s: &&Segment| s.part != Part::Extra;
		let reported =
			stretches(rendered.segments.iter().filter(print).filter(|s| wanted.contains(&s.node)).map(|s| s.span));
		// What was read from any of that. A row has no print of its own to speak of, and is never left out itself, only what is in it.
		let rows = rows_of(&parsed.tree);
		let got: HashSet<NodeId> = parsed
			.segments
			.iter()
			.filter(print)
			.filter(|s| !rows.contains(&s.node) && touches(&reported, s.span))
			.map(|s| s.node)
			.collect();
		// And what was written for something that is all in what those were read from. Where a node was read from is gone by its print, and not by its span, which can leave out the end of something in it, such as the closing tag of a script that comes before what it is on.
		let read_extents = extents(&parsed.tree, &parsed.segments);
		let gone = stretches(
			reported
				.iter()
				.copied()
				.chain(read_extents.iter().filter(|(id, _)| got.contains(id)).map(|(_, span)| *span)),
		);
		for (id, span) in extents(tree, &rendered.segments) {
			if gone.get(gone.partition_point(|g| g.end <= span.start)).is_some_and(|g| g.contains_span(span)) {
				wanted.insert(id);
			}
		}
		for row in rows_of(tree) {
			wanted.remove(&row);
		}
		LeftOut { wanted, got, above }
	}
}

/// The stretches that `spans` make up, in order, with those that meet or overlap made one.
fn stretches(spans: impl Iterator<Item = Span>) -> Vec<Span> {
	let mut spans: Vec<Span> = spans.filter(|s| !s.is_empty()).collect();
	spans.sort_by_key(|s| s.start);
	let mut out: Vec<Span> = Vec::new();
	for span in spans {
		match out.last_mut() {
			Some(last) if span.start <= last.end => last.end = last.end.max(span.end),
			_ => out.push(span),
		}
	}
	out
}

/// True if `span` shares a byte with one of `stretches`, or is empty and inside one, not at an end of it.
fn touches(stretches: &[Span], span: Span) -> bool {
	let i = stretches.partition_point(|s| s.end <= span.start);
	stretches
		.get(i)
		.is_some_and(|s| if span.is_empty() { s.start < span.start && span.end < s.end } else { s.intersects(span) })
}

/// The rows in `tree`.
fn rows_of(tree: &Node) -> HashSet<NodeId> {
	let mut rows = HashSet::new();
	tree.walk(&mut |node| {
		if matches!(node.kind, NodeKind::Row(_)) {
			rows.insert(node.id);
		}
	});
	rows
}

/// The stretch of the print of each node in `tree` and all in it, where it has some, by `segments`.
fn extents(tree: &Node, segments: &[Segment]) -> Vec<(NodeId, Span)> {
	let mut own: HashMap<NodeId, Span> = HashMap::new();
	for segment in segments.iter().filter(|s| s.part != Part::Extra && !s.span.is_empty()) {
		own.entry(segment.node).and_modify(|span| *span = span.cover(segment.span)).or_insert(segment.span);
	}
	let mut out = Vec::new();
	extent(tree, &own, &mut out);
	out
}

/// Adds to `out` the stretch of what was written for `node` and all in it, and the same for each node in it, where something was, given in `own` what was written for each node itself. Gives that stretch.
fn extent(node: &Node, own: &HashMap<NodeId, Span>, out: &mut Vec<(NodeId, Span)>) -> Option<Span> {
	let inner = node.children().filter_map(|(_, child)| extent(child, own, out));
	let all = own.get(&node.id).copied().into_iter().chain(inner).reduce(Span::cover)?;
	out.push((node.id, all));
	Some(all)
}

/// The first entries of the outlines of `tree` and of `read`, which is `parsed` read from what was written for it, that differ, leaving out what is reported already, with a few of the entries that were read after that one. `None` if they do not differ.
fn first_difference(
	tree: &Node,
	read: &Node,
	rendered: &Rendered,
	parsed: &Parsed,
) -> Option<(Option<Entry>, Vec<Entry>)> {
	let left_out = LeftOut::find(tree, rendered, parsed);
	let (mut wanted, mut got) = (Vec::new(), Vec::new());
	outline(tree, rendered.notation, &mut wanted, &|node| left_out.wanted.contains(&node.id));
	outline(read, rendered.notation, &mut got, &|node| left_out.got.contains(&node.id));
	let at = (0..wanted.len().max(got.len())).find(|&i| wanted.get(i).map(|w| &w.0) != got.get(i).map(|g| &g.0))?;
	if wanted.get(at).is_some_and(|(_, id)| left_out.above.contains(id)) {
		return None;
	}
	Some((wanted.get(at).cloned(), got.get(at..(at + 32).min(got.len())).unwrap_or_default().to_vec()))
}

/// An entry of an outline: what a node is, and the node.
type Entry = (String, NodeId);

/// True if what was written nests too deeply to be read at the caller's own limit, so that there is nothing to compare. Reading it at a higher one could take more of the stack than the caller allowed for.
fn is_too_deep(read: &Parsed) -> bool {
	read.diagnostics.iter().any(|d| d.code == DiagnosticCode::NestingTooDeep)
}

/// What is said where what was written will not be read as it was meant, and nothing names what it will be read as.
const READ_OTHERWISE: &str = "as written here, this will be read as something else";

/// The start of the same, where something does.
const READ_AS: &str = "as written here, this will be read as";

/// The report that what was written will be read otherwise, given the first entry of the outline that was wanted that differs, and what was read from there on. It says what will be read and what was meant where both are something a person can name, and only that it will be read otherwise where they are not. Where the entry is of something with parts, such as scripts, `whole` names all of it and all that is read in its place, if they can be named: the first entry of each says too little.
fn read_otherwise(node: NodeId, wanted: Option<&Entry>, got: &[Entry], whole: Option<(String, String)>) -> Diagnostic {
	let has_parts = |(head, _): &Entry| {
		matches!(head.split(' ').next(), Some("scripts" | "modified" | "fraction" | "radical" | "group"))
	};
	let whole = whole.filter(|(meant, read)| meant != read);
	let named = |entry: Option<&Entry>| entry.and_then(|(head, _)| name_of(head));
	// In place of a word, what reads in its place, which is seldom only its first letter.
	let in_place = wanted.and_then(|(head, _)| head.strip_prefix("text ")).and_then(|word| in_place_of_word(word, got));
	let first = match (named(wanted), in_place.or_else(|| named(got.first()))) {
		(Some(meant), Some(read)) if meant != read => Some((meant, read)),
		_ => None,
	};
	let said = if wanted.is_some_and(has_parts) { whole.or(first) } else { first.or(whole) };
	match said {
		Some((meant, read)) => Diagnostic::for_node(
			DiagnosticCode::ReadOtherwise,
			node,
			format!("{READ_AS} {read}, where {meant} was meant"),
		)
		.with_alternatives(&[meant.as_str()]),
		None => Diagnostic::for_node(DiagnosticCode::ReadOtherwise, node, READ_OTHERWISE)
			.with_alternatives(&["what was meant"]),
	}
}

/// What node `id` of `tree` is, and what was read in its place in `read`, which is `parsed` read from `rendered`, in words: all of each, and not only how it begins. `None` if either cannot be named so.
fn wholes(tree: &Node, id: NodeId, rendered: &Rendered, read: &Node, parsed: &Parsed) -> Option<(String, String)> {
	let wanted = find(tree, id)?;
	let stretch = extents(tree, &rendered.segments).into_iter().find(|(node, _)| *node == id)?.1;
	let read_extents: HashMap<NodeId, Span> = extents(read, &parsed.segments).into_iter().collect();
	// The outermost of what was read from there, in order. A row is not one thing, and what is in it is taken.
	let mut found = Vec::new();
	let mut left = vec![read];
	while let Some(node) = left.pop() {
		let Some(&span) = read_extents.get(&node.id) else { continue };
		if !matches!(node.kind, NodeKind::Row(_)) && stretch.contains_span(span) {
			found.push((span.start, node));
		} else if span.intersects(stretch) || matches!(node.kind, NodeKind::Row(_)) {
			left.extend(node.children().map(|(_, child)| child));
		}
	}
	found.sort_by_key(|(start, _)| *start);
	let found: Vec<&Node> = found.into_iter().map(|(_, node)| node).collect();
	Some((described(&[wanted])?, described(&found)?))
}

/// The node with `id` in `tree`.
fn find(tree: &Node, id: NodeId) -> Option<&Node> {
	let mut left = vec![tree];
	while let Some(node) = left.pop() {
		if node.id == id {
			return Some(node);
		}
		left.extend(node.children().map(|(_, child)| child));
	}
	None
}

/// `nodes`, one after another, in words: `the letters "of", with a superscript on "f"`. `None` if they are none, too many to say, or something that has no name.
fn described(nodes: &[&Node]) -> Option<String> {
	/// The most things that are named in one report.
	const MOST: usize = 4;
	let letter = |node: &Node| match &node.kind {
		NodeKind::Identifier(text) => single_char(text).filter(|c| c.is_alphabetic()),
		_ => None,
	};
	let scripts = |sub: bool, sup: bool| match (sub, sup) {
		(true, true) => Some("a subscript and a superscript"),
		(true, false) => Some("a subscript"),
		(false, true) => Some("a superscript"),
		(false, false) => None,
	};
	let mut parts: Vec<String> = Vec::new();
	let mut run = String::new();
	let flush = |run: &mut String, parts: &mut Vec<String>| match run.chars().count() {
		0 => {}
		1 => parts.push(format!("the letter \"{}\"", std::mem::take(run))),
		_ => parts.push(format!("the letters \"{}\"", std::mem::take(run))),
	};
	for node in nodes {
		if let Some(c) = letter(node) {
			run.push(c);
			continue;
		}
		// A script on the last of some letters is on that one.
		if let NodeKind::Scripts { base, sub, sup, .. } = &node.kind
			&& let Some(c) = letter(base)
			&& !run.is_empty()
		{
			run.push(c);
			let which = scripts(sub.is_some(), sup.is_some())?;
			parts.push(format!("the letters \"{}\", with {which} on \"{c}\"", std::mem::take(&mut run)));
			continue;
		}
		flush(&mut run, &mut parts);
		parts.push(match &node.kind {
			NodeKind::Row(items) => described(&items.iter().collect::<Vec<_>>())?,
			NodeKind::Text(text) => format!("the word \"{}\"", text.trim()),
			NodeKind::Number(text) => format!("the number \"{text}\""),
			NodeKind::Scripts { base, sub, sup, .. } => {
				format!("{} with {}", described(&[base])?, scripts(sub.is_some(), sup.is_some())?)
			}
			NodeKind::Modified { base, under, over, .. } => {
				let marks = match (under.is_some(), over.is_some()) {
					(true, true) => "something under and over it",
					(true, false) => "something under it",
					(false, true) => "something over it",
					(false, false) => return None,
				};
				format!("{} with {marks}", described(&[base])?)
			}
			NodeKind::Fraction { .. } => "a fraction".to_string(),
			NodeKind::Table { .. } => "a table".to_string(),
			NodeKind::Radical { index: Some(_), .. } => "a root with an index".to_string(),
			NodeKind::Radical { .. } => "a square root".to_string(),
			NodeKind::Group { open, close, .. } => format!("the brackets \"{open}{}\"", close.as_deref().unwrap_or("")),
			NodeKind::Operator(op) if operator_class(op) != OperatorClass::Invisible => name_of(op)?,
			_ => return None,
		});
	}
	flush(&mut run, &mut parts);
	(!parts.is_empty() && parts.len() <= MOST).then(|| parts.join(" and "))
}

/// What was read in place of `word`, where that is letters and words that spell it: `the letters "ab" and the word "cd"`. `None` if it is anything else.
fn in_place_of_word(word: &str, got: &[Entry]) -> Option<String> {
	let letters = |text: &str| text.chars().filter(|c| !c.is_whitespace()).count();
	let wanted = letters(word);
	// Each a word, or letters side by side.
	let mut parts: Vec<(bool, String)> = Vec::new();
	let mut have = 0;
	for (head, _) in got.iter().filter(|(head, _)| head != "end") {
		if have >= wanted {
			break;
		}
		let (is_word, text) = match head.strip_prefix("text ") {
			Some(text) => (true, text),
			None if head.chars().count() == 1 && head.chars().all(char::is_alphabetic) => (false, head.as_str()),
			None => return None,
		};
		have += letters(text);
		match parts.last_mut() {
			Some((false, run)) if !is_word => run.push_str(text),
			_ => parts.push((is_word, text.to_string())),
		}
	}
	if have != wanted || parts.iter().all(|(is_word, _)| *is_word) {
		return None;
	}
	let named: Vec<String> = parts
		.iter()
		.map(|(is_word, text)| match (is_word, text.chars().count()) {
			(true, _) => format!("the word \"{text}\""),
			(false, 1) => format!("the letter \"{text}\""),
			(false, _) => format!("the letters \"{text}\""),
		})
		.collect();
	Some(named.join(" and "))
}

/// An entry of an outline in words, if it is something a person can name.
fn name_of(head: &str) -> Option<String> {
	let flag = |word: Option<&str>| word == Some("true");
	let mut words = head.split(' ');
	let first = words.next()?;
	Some(match first {
		"row" | "cells" | "end" | "space" | "unknown" => return None,
		"text" => format!("the word \"{}\"", head.strip_prefix("text ")?),
		"group" => format!("the brackets \"{}\"", head.strip_prefix("group ")?.replace('?', "")),
		"fraction" => "a fraction".to_string(),
		"table" => "a table".to_string(),
		"radical" if flag(words.next()) => "a root with an index".to_string(),
		"radical" => "a square root".to_string(),
		"scripts" | "modified" => {
			let (under, over) = (flag(words.next()), flag(words.next()));
			let (low, high) =
				if first == "scripts" { ("subscript", "superscript") } else { ("something under", "something over") };
			let a = if first == "scripts" { "a " } else { "" };
			match (under, over) {
				(true, true) => format!("{a}{low} and {a}{high}"),
				(true, false) => format!("{a}{low}"),
				(false, true) => format!("{a}{high}"),
				(false, false) => return None,
			}
		}
		_ => match LOOKALIKES.iter().find(|(sign, _)| *sign == head) {
			Some((_, name)) => format!("{name} \"{head}\""),
			None => format!("\"{head}\""),
		},
	})
}

/// Names for signs that look and sound like others, and that braille may not tell apart.
const LOOKALIKES: &[(&str, &str)] = &[
	(":", "a colon"),
	(sym::RATIO, "a ratio sign"),
	(sym::SUM, "a summation sign"),
	("Σ", "the capital letter sigma"),
	(sym::PRODUCT, "a product sign"),
	("Π", "the capital letter pi"),
	(sym::MINUS, "a minus sign"),
	("-", "a hyphen"),
	("<", "a less-than sign"),
	(">", "a greater-than sign"),
	(sym::OPEN_ANGLE, "a left angle bracket"),
	(sym::CLOSE_ANGLE, "a right angle bracket"),
	(".", "a full stop"),
	(sym::BAR, "a vertical bar"),
	(sym::SUCH_THAT, "a single vertical bar"),
];

/// True if something in `tree` was not understood.
fn has_unknown(tree: &Node) -> bool {
	let mut unknown = false;
	tree.walk(&mut |node| unknown |= matches!(node.kind, NodeKind::Unknown { .. }));
	unknown
}

/// True if nothing in `tree` is still to be completed.
fn is_closed(tree: &Node) -> bool {
	let mut finished = true;
	tree.walk(&mut |node| {
		finished &= match &node.kind {
			NodeKind::Group { close, .. } => close.is_some(),
			NodeKind::Fraction { denominator, closed, .. } | NodeKind::Stack { lower: denominator, closed, .. } => {
				*closed && denominator.is_some()
			}
			NodeKind::Radical { closed, .. } | NodeKind::Table { closed, .. } => *closed,
			NodeKind::Scripts { open, .. } => open.is_none(),
			NodeKind::Modified { open, .. } => open.is_none(),
			_ => true,
		};
	});
	finished
}

/// A tree as a list of what is in it, leaving out the differences that braille does not write and other diagnostics or the documentation cover, and the nodes that `skip` is true of.
fn outline(node: &Node, notation: Notation, out: &mut Vec<(String, NodeId)>, skip: &dyn Fn(&Node) -> bool) {
	if skip(node) {
		return;
	}
	let head = match &node.kind {
		NodeKind::Row(_) => "row".to_string(),
		NodeKind::Number(text) => text.clone(),
		NodeKind::Identifier(text) => match single_char(text) {
			Some(letter) => letters::greek_spelling_variant(letter).to_string(),
			None => text.clone(),
		},
		NodeKind::Text(text) => {
			// A mark of punctuation after a word is the same whether the tree has it as part of the text or on its own.
			let mut rest = text.as_str();
			while let Some(at) = rest.find(['.', ',', ';', ':', '?']) {
				if !rest[..at].trim().is_empty() {
					out.push((format!("text {}", rest[..at].trim()), node.id));
				}
				out.push((rest[at..=at].to_string(), node.id));
				out.push(("end".to_string(), node.id));
				let period = rest[at..].starts_with('.');
				rest = &rest[at + 1..];
				if period && rest.starts_with(' ') {
					// Two words of one text, and not two texts.
					out.push(("space".to_string(), node.id));
				}
			}
			if !rest.trim().is_empty() {
				out.push((format!("text {}", rest.trim()), node.id));
			}
			return;
		}
		NodeKind::Operator(op) => match operator_class(op) {
			OperatorClass::Invisible => return,
			OperatorClass::Ellipsis if op != sym::BLANK => sym::ELLIPSIS.to_string(),
			OperatorClass::Prime => {
				out.extend((0..prime_count(op)).map(|_| (sym::PRIME.to_string(), node.id)));
				return;
			}
			// Braille does not always show which of these print has.
			_ if sym::is_dash(op) => sym::DASH.to_string(),
			OperatorClass::OpenQuote if op == sym::OPEN_ANGLE_QUOTE => sym::OPEN_QUOTE.to_string(),
			OperatorClass::CloseQuote if op == sym::CLOSE_ANGLE_QUOTE => sym::CLOSE_QUOTE.to_string(),
			_ => sym::ordinary_length(op).to_string(),
		},
		// Braille writes nothing for a delimiter that prints nothing, which is then the same as one not yet typed.
		NodeKind::Group { open, close, .. } => match close.as_deref() {
			Some("") | None if matches!(notation, Notation::Nemeth | Notation::Ueb) => format!("group {open}?"),
			close => format!("group {open}{}", close.unwrap_or("?")),
		},
		NodeKind::Fraction { denominator, closed, .. } => format!("fraction {} {closed}", denominator.is_some()),
		// Braille has no closing sign for one, and has the indicator that comes between the parts in any case.
		NodeKind::Stack { .. } => "stack".to_string(),
		NodeKind::Table { rows, columns, closed } => {
			// Where the cells of a column are is for the eye, and not every notation has a way to say it. Each says what it can, and what is lost is in the documentation. A writer that cannot write a rule reports that.
			let columns: Vec<Column> = match notation {
				Notation::AsciiMath => columns.iter().map(|c| Column { align: Align::Center, ..*c }).collect(),
				Notation::UnicodeMath => vec![Column::default(); columns.len()],
				// Nemeth sets every cell at the left of its column (Rule 25.8.1).
				Notation::Nemeth => columns.iter().map(|c| Column { align: Align::Center, ..*c }).collect(),
				Notation::Ueb => vec![Column::default(); columns.len()],
				Notation::Omml => columns.iter().map(|c| Column::new(c.align)).collect(),
				_ => columns.clone(),
			};
			// In braille, whether it is finished shows only in the sign that closes each row, which is the group's.
			let closed = *closed || matches!(notation, Notation::Nemeth | Notation::Ueb);
			out.push((format!("table {} {closed}", column_letters(&columns)), node.id));
			for cells in rows {
				out.push(("cells".to_string(), node.id));
				// An empty cell at the end of a row prints as none does.
				let last = cells.iter().rposition(|cell| !cell.is_empty_row()).map_or(0, |at| at + 1);
				cells[..last].iter().for_each(|cell| outline(cell, notation, out, skip));
				out.push(("end".to_string(), node.id));
			}
			out.push(("end".to_string(), node.id));
			return;
		}
		NodeKind::Radical { index, closed, .. } => format!("radical {} {closed}", index.is_some()),
		// Nor has Nemeth a sign that closes a script.
		NodeKind::Scripts { sub, sup, .. } if notation == Notation::Nemeth => {
			format!("scripts {} {}", sub.is_some(), sup.is_some())
		}
		NodeKind::Scripts { sub, sup, open, .. } => format!("scripts {} {} {open:?}", sub.is_some(), sup.is_some()),
		// Braille has no closing sign for one of these that could be missing.
		NodeKind::Modified { under, over, .. } => format!("modified {} {}", under.is_some(), over.is_some()),
		NodeKind::Unknown { text, .. } => format!("unknown {text}"),
	};
	out.push((head, node.id));
	node.children().for_each(|(_, child)| outline(child, notation, out, skip));
	if matches!(node.kind, NodeKind::Stack { lower: None, .. }) {
		out.extend([("row".to_string(), node.id), ("end".to_string(), node.id)]);
	}
	out.push(("end".to_string(), node.id));
}

#[cfg(test)]
mod tests {
	use std::cell::Cell;

	use super::*;

	/// What was written is read at the caller's own depth in every notation, never deeper, so read-back takes no more of the stack than parsing did.
	#[test]
	fn reads_at_the_callers_depth() {
		let mut options = Options::default();
		options.limits.max_depth = 12;
		let tree = crate::parse(r"\overline{a+\overline{b}^2}^2+\frac{1}{x}", Notation::Latex, &options).tree().clone();
		for notation in Notation::ALL {
			let seen = Cell::new(None);
			let mut rendered = crate::render(&tree, notation, &options);
			read_back(&tree, &mut rendered, &options, Notices::Report, |text, read_options| {
				seen.set(Some(read_options.limits.max_depth));
				crate::parse(text, notation, read_options)
			});
			assert_eq!(seen.get(), Some(12), "{notation}");
		}
	}
}
