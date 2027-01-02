//! Bookkeeping shared by the parsers and renderers.
//!
//! A parser builds nodes and, as it consumes input, records which node each piece of text belongs to. [`Sink`] collects that. A renderer does the same in the other direction through [`Writer`]. Neither knows anything about a particular notation.
//!
//! # Bounding the tree
//!
//! Everything that walks a tree recurses, so the height of a parsed tree must be bounded however hostile the input. The bound is [`Limits::max_tree_height`]. Parsers keep to it by construction:
//!
//! * they never nest constructs more than [`Limits::max_depth`] deep, and
//! * before making an already finished subtree deeper they ask [`Sink::can_wrap`] (for the base of a script) or [`Sink::can_enclose`] (for what the MathML parser's delimiters enclose).
//!
//! [`Sink::node`] checks the result anyway and, if a node would still be too tall, keeps its source text as an unknown node instead.

mod texts;

use std::collections::{HashMap, HashSet};

pub(crate) use texts::reads_apart;

use crate::{
	Limits, Notation, Parsed, Rendered, analysis,
	diag::{self, Diagnostic, DiagnosticCode},
	map::{Part, Segment},
	text::Span,
	tree::{Node, NodeId, NodeIds, NodeKind, Slot},
};

/// Collects what a parser produces besides the tree itself.
pub(crate) struct Sink<'a> {
	source: &'a str,
	notation: Notation,
	max_depth: usize,
	max_height: usize,
	ids: NodeIds,
	spans: Vec<Span>,
	/// Height of each built node, by id. Zero for ids not built yet.
	heights: Vec<u32>,
	segments: Vec<Segment>,
	diagnostics: Vec<Diagnostic>,
	/// Nodes that were kept as text, with those that took their text.
	dropped: HashMap<NodeId, NodeId>,
}

impl<'a> Sink<'a> {
	pub(crate) fn new(source: &'a str, notation: Notation, limits: &Limits) -> Self {
		Sink {
			source,
			notation,
			max_depth: limits.max_depth,
			max_height: limits.max_tree_height(),
			ids: NodeIds::new(),
			spans: Vec::new(),
			heights: Vec::new(),
			segments: Vec::new(),
			diagnostics: Vec::new(),
			dropped: HashMap::new(),
		}
	}

	/// One for the same source with nothing in it, for a reading that is not kept, or to stand in for one that is used elsewhere for a while.
	#[cfg(any(feature = "nemeth", feature = "ueb"))]
	pub(crate) fn blank(&self) -> Sink<'a> {
		Sink {
			source: self.source,
			notation: self.notation,
			max_depth: self.max_depth,
			max_height: self.max_height,
			ids: NodeIds::new(),
			spans: Vec::new(),
			heights: Vec::new(),
			segments: Vec::new(),
			diagnostics: Vec::new(),
			dropped: HashMap::new(),
		}
	}

	/// How deeply the parser may nest constructs.
	pub(crate) fn max_depth(&self) -> usize {
		self.max_depth
	}

	/// Reserves an id for a node that will be built later with [`Sink::node_with`].
	pub(crate) fn fresh(&mut self) -> NodeId {
		self.spans.push(Span::empty(0));
		self.heights.push(0);
		self.ids.fresh()
	}

	/// The source text a node covers, as recorded so far.
	pub(crate) fn span(&self, id: NodeId) -> Span {
		self.spans[id.0 as usize]
	}

	/// Builds a node with a fresh id covering `span`.
	pub(crate) fn node(&mut self, kind: NodeKind, span: Span) -> Node {
		let id = self.fresh();
		self.node_with(id, kind, span)
	}

	/// Builds a node with a previously reserved id.
	pub(crate) fn node_with(&mut self, id: NodeId, mut kind: NodeKind, span: Span) -> Node {
		// An italic letter is the plain one; see `crate::faces`.
		if let NodeKind::Identifier(text) = &mut kind
			&& let Some(c) = crate::symbols::single_char(text).and_then(crate::faces::normalize)
		{
			*text = c.to_string();
		}
		let mut node = Node { id, kind };
		let mut height = self.height_from_children(&node);
		if height > self.max_height {
			// The parser should not have let this happen; see the module docs.
			self.flatten(&mut node, span);
			height = 1;
		}
		self.spans[id.0 as usize] = span;
		self.heights[id.0 as usize] = height as u32;
		node
	}

	/// Adds `more` to the end of `row`, which now ends at `end`, in time for what is added and not for what is there: a row that grows an item at a time, as primes do, is otherwise built again for each. `row` must be a row, as [`Sink::node_with`] built it.
	pub(crate) fn extend_row(&mut self, row: Node, more: Vec<Node>, end: usize) -> Node {
		let Node { id, kind: NodeKind::Row(mut items) } = row else { unreachable!("extend_row is given a row") };
		let height = more.iter().map(|item| self.height(item) + 1).fold(self.height_of(id), usize::max);
		items.extend(more);
		let span = Span::new(self.spans[id.0 as usize].start, end.max(self.spans[id.0 as usize].end));
		if height > self.max_height {
			return self.node_with(id, NodeKind::Row(items), span);
		}
		self.spans[id.0 as usize] = span;
		self.heights[id.0 as usize] = height as u32;
		Node { id, kind: NodeKind::Row(items) }
	}

	/// Has the node `id` go on to `end`, after something was added at the end of what is in it.
	pub(crate) fn lengthen(&mut self, id: NodeId, end: usize) {
		let span = &mut self.spans[id.0 as usize];
		span.end = span.end.max(end);
	}

	/// Measures `node` again, after something in it was changed in place. What it is in has to be measured after it.
	pub(crate) fn measure(&mut self, node: &Node) {
		self.heights[node.id.0 as usize] = self.height_from_children(node) as u32;
	}

	fn height_from_children(&self, node: &Node) -> usize {
		1 + node.children().map(|(_, child)| self.height(child)).max().unwrap_or(0)
	}

	/// Whether no node of the tree at `root` is taller than it was measured to be. A parser that changes a finished node in place and does not measure it again asks [`Sink::can_wrap`] about a height that is no longer right.
	fn is_measured(&self, root: &Node) -> bool {
		let mut measured = true;
		root.walk(&mut |node| measured &= self.height(node) >= self.height_from_children(node));
		measured
	}

	fn height_of(&self, id: NodeId) -> usize {
		self.heights[id.0 as usize] as usize
	}

	/// Keeps `node`, which covers `span`, as unparsed text. The text of the nodes in it then belongs to it.
	fn flatten(&mut self, node: &mut Node, span: Span) {
		let mut dropped = HashSet::new();
		node.walk(&mut |n| {
			dropped.insert(n.id);
		});
		for segment in &mut self.segments {
			if dropped.contains(&segment.node) {
				segment.node = node.id;
				segment.part = Part::Atom;
			}
		}
		for diagnostic in &mut self.diagnostics {
			if diagnostic.node.is_some_and(|node| dropped.contains(&node)) {
				diagnostic.node = Some(node.id);
			}
		}
		self.dropped.extend(dropped.into_iter().filter(|&id| id != node.id).map(|id| (id, node.id)));
		let text = self.source.get(span.start..span.end).unwrap_or_default().to_string();
		node.kind = NodeKind::Unknown { notation: self.notation, text };
		self.diag(DiagnosticCode::NestingTooDeep, span, "this is nested too deeply and was kept as unparsed text");
	}

	/// The node that the text of `id` belongs to: that node, unless it was dropped.
	fn kept(&self, mut id: NodeId) -> NodeId {
		while let Some(&other) = self.dropped.get(&id) {
			id = other;
		}
		id
	}

	/// `node`, which is to be an item of a row nested `depth` constructs deep, if the tree does not grow too tall with it, and otherwise its text. For nodes that can be taller than the two levels a construct is allowed.
	pub(crate) fn item(&mut self, mut node: Node, depth: usize) -> Node {
		if self.height(&node) + 2 * depth + 1 > self.max_height {
			let span = self.span(node.id);
			self.flatten(&mut node, span);
			self.heights[node.id.0 as usize] = 1;
		}
		node
	}

	/// An empty row at `offset`, for a slot the input left empty.
	pub(crate) fn empty_row(&mut self, offset: usize) -> Node {
		self.node(NodeKind::Row(Vec::new()), Span::empty(offset))
	}

	/// How many levels of nodes `node` has. A leaf has height 1.
	pub(crate) fn height(&self, node: &Node) -> usize {
		self.heights[node.id.0 as usize] as usize
	}

	/// Whether `base`, an item of a row nested `depth` constructs deep, can become the base of a script without the tree growing too tall.
	pub(crate) fn can_wrap(&self, base: &Node, depth: usize) -> bool {
		self.height(base) + 2 * depth + 2 <= self.max_height
	}

	/// Whether `item`, an item of a row nested `depth` constructs deep, can go into a group in that row without the tree growing too tall. With `scripted`, the group is itself the base of a script.
	pub(crate) fn can_enclose(&self, item: &Node, depth: usize, scripted: bool) -> bool {
		self.height(item) + 2 * depth + 3 + usize::from(scripted) <= self.max_height
	}

	/// Whether a leaf in a row nested `depth` constructs deep can become the base of a script.
	pub(crate) fn can_wrap_leaf(&self, depth: usize) -> bool {
		2 * depth + 3 <= self.max_height
	}

	/// Gives the segment at `span`, which is at `from` or after it, to another node, and changes what it writes.
	pub(crate) fn claim(&mut self, from: usize, span: Span, node: NodeId, part: Part, label: &'static str) {
		if let Some(segment) = self.segments.iter_mut().skip(from).find(|segment| segment.span == span) {
			(segment.node, segment.part, segment.label) = (node, part, label);
		}
	}

	/// Attributes a piece of source text to a node. Empty spans are ignored.
	pub(crate) fn seg(&mut self, span: Span, node: NodeId, part: Part, label: &'static str) {
		if !span.is_empty() {
			self.segments.push(Segment { span, node: self.kept(node), part, label });
		}
	}

	/// Attributes the source text at `span`, which is all or part of the words of a [`NodeKind::Text`], to that node character by character. `at` is where in the node's text it begins. A run of white space is one character there, and stands for nothing. Returns where the next character goes.
	#[cfg(any(feature = "asciimath", feature = "mathml"))]
	pub(crate) fn text_segs(&mut self, span: Span, node: NodeId, mut at: u32, label: &'static str) -> u32 {
		let source = self.source;
		let mut in_space = false;
		for (offset, c) in source[span.start..span.end].char_indices() {
			let start = span.start + offset;
			let here = Span::new(start, start + c.len_utf8());
			if c.is_whitespace() {
				self.seg(here, node, Part::Extra, "space");
				at += u32::from(!in_space);
			} else {
				self.seg(here, node, Part::Char(at), label);
				at += 1;
			}
			in_space = c.is_whitespace();
		}
		at
	}

	/// How many segments have been recorded. A parser that may have to revise what it records next notes this first; the segments it then records are the ones from this position on.
	pub(crate) fn mark(&self) -> usize {
		self.segments.len()
	}

	/// Where [`Sink::mark`] was when the last segments were recorded that are all at `offset` or after it. It looks only at those.
	pub(crate) fn mark_at(&self, offset: usize) -> usize {
		self.segments.iter().rposition(|segment| segment.span.start < offset).map_or(0, |last| last + 1)
	}

	/// Gives the segments at `range` (positions from [`Sink::mark`]) to another node. Used when a parser only learns later what some text was: a `)` that turns out to close a group belongs to the group. With `demote`, the segments also stop standing for any part of the node.
	pub(crate) fn give(&mut self, range: std::ops::Range<usize>, node: NodeId, demote: bool) {
		for segment in self.segments.get_mut(range).unwrap_or_default() {
			segment.node = node;
			if demote {
				segment.part = Part::Extra;
			}
		}
	}

	/// Gives the segments from `from` on that belong to `others` to `main`, as standing for no part of it. For when several nodes turn out to be one.
	pub(crate) fn fold(&mut self, from: usize, others: &[NodeId], main: NodeId) {
		for segment in self.segments.iter_mut().skip(from).filter(|s| others.contains(&s.node)) {
			segment.node = main;
			segment.part = Part::Extra;
		}
	}

	/// Gives the segments from `from` on that belong to `old` to `new`, for when `old` turns out not to be in the tree.
	pub(crate) fn demote(&mut self, from: usize, node: NodeId) {
		for segment in self.segments.iter_mut().skip(from).filter(|s| s.node == node) {
			segment.part = Part::Extra;
		}
	}

	pub(crate) fn reassign(&mut self, from: usize, old: NodeId, new: NodeId) {
		for segment in self.segments.iter_mut().skip(from).filter(|s| s.node == old) {
			segment.node = new;
		}
	}

	/// Calls `change` on each of the segments from `from` on, for when several of them turn out to be something else at once.
	#[cfg(any(feature = "asciimath", feature = "omml"))]
	pub(crate) fn revise(&mut self, from: usize, change: impl FnMut(&mut Segment)) {
		self.segments.iter_mut().skip(from).for_each(change);
	}

	/// Has the signs in `separators`, whose segments are at `from` or after it, write the beginning of a cell of a table: each sign's node has become that cell.
	#[cfg(any(feature = "asciimath", feature = "omml"))]
	pub(crate) fn begin_cells(&mut self, from: usize, separators: &HashSet<NodeId>) {
		self.revise(from, |segment| {
			if segment.part == Part::Atom && separators.contains(&segment.node) {
				(segment.part, segment.label) = (Part::Open, "column separator");
			}
		});
	}

	/// The cells that `items` are, with the signs that `separates` is true of between them. The first has the id `first`, and each of the others takes the id of the sign before it, which is added to `separators` for [`Sink::begin_cells`]. They go from `start` to `end`.
	#[cfg(any(feature = "asciimath", feature = "omml"))]
	pub(crate) fn cells(
		&mut self,
		first: NodeId,
		items: Vec<Node>,
		separates: impl Fn(&Node) -> bool,
		separators: &mut HashSet<NodeId>,
		[start, end]: [usize; 2],
	) -> Vec<Node> {
		let mut cells = Vec::new();
		let (mut id, mut start) = (first, start);
		let mut cell = Vec::new();
		for item in items {
			if separates(&item) {
				let at = self.span(item.id);
				cells.push(self.node_with(
					id,
					NodeKind::Row(std::mem::take(&mut cell)),
					Span::new(start, at.start.max(start)),
				));
				separators.insert(item.id);
				(id, start) = (item.id, at.end);
			} else {
				cell.push(item);
			}
		}
		cells.push(self.node_with(id, NodeKind::Row(cell), Span::new(start, end.max(start))));
		cells
	}

	/// The source text at `span`.
	pub(crate) fn text(&self, span: Span) -> &'a str {
		self.source.get(span.start..span.end).unwrap_or_default()
	}

	/// Gives everything that belongs to the nodes in `dropped` to the nodes they are mapped to.
	pub(crate) fn absorb(&mut self, dropped: &HashMap<NodeId, NodeId>) {
		if dropped.is_empty() {
			return;
		}
		let kept = |mut id: NodeId| {
			while let Some(&other) = dropped.get(&id) {
				id = other;
			}
			id
		};
		for segment in &mut self.segments {
			segment.node = kept(segment.node);
		}
		for diagnostic in &mut self.diagnostics {
			diagnostic.node = diagnostic.node.map(kept);
		}
	}

	/// The positions of the segments of each node, in the order of the source.
	pub(crate) fn segments_by_node(&self) -> HashMap<NodeId, Vec<usize>> {
		let mut found: HashMap<NodeId, Vec<usize>> = HashMap::new();
		for (i, segment) in self.segments.iter().enumerate() {
			found.entry(segment.node).or_default().push(i);
		}
		for positions in found.values_mut() {
			positions.sort_by_key(|&i| self.segments[i].span.start);
		}
		found
	}

	/// Where the segment at `index` is, and which part of its node it writes.
	pub(crate) fn segment(&self, index: usize) -> (Span, Part) {
		(self.segments[index].span, self.segments[index].part)
	}

	/// Gives the segment at `index` to another node.
	pub(crate) fn hand_over(&mut self, index: usize, node: NodeId) {
		self.segments[index].node = node;
	}

	/// Changes which part of its node the segment at `index` (a position from [`Sink::mark`]) writes.
	pub(crate) fn set_part(&mut self, index: usize, part: Part, label: &'static str) {
		if let Some(segment) = self.segments.get_mut(index) {
			segment.part = part;
			segment.label = label;
		}
	}

	/// How many diagnostics there are, for [`Sink::withdraw`].
	#[cfg(any(feature = "nemeth", feature = "ueb"))]
	pub(crate) fn reported(&self) -> usize {
		self.diagnostics.len()
	}

	/// Takes back those diagnostics from `from` on that `wrong` is true of, now that it is known what they are about.
	#[cfg(any(feature = "nemeth", feature = "ueb"))]
	pub(crate) fn withdraw(&mut self, from: usize, wrong: impl Fn(&Diagnostic) -> bool) {
		let mut later = self.diagnostics.split_off(from.min(self.diagnostics.len()));
		later.retain(|diagnostic| !wrong(diagnostic));
		self.diagnostics.append(&mut later);
	}

	pub(crate) fn diag(&mut self, code: DiagnosticCode, span: Span, message: impl Into<String>) {
		diag::push_capped(&mut self.diagnostics, Diagnostic::new(code, span, message));
	}

	pub(crate) fn diag_full(&mut self, mut d: Diagnostic) {
		// What it is about may have been kept as text since.
		d.node = d.node.map(|id| self.kept(id));
		diag::push_capped(&mut self.diagnostics, d);
	}

	/// Finishes a parse. Sorts the segments, attributes any text the parser left unclaimed to the root so that coverage always holds, and runs the notation-independent completeness checks.
	pub(crate) fn finish(mut self, mut root: Node) -> Parsed {
		debug_assert!(self.is_measured(&root), "a node was changed and not measured again: {root}");
		self.split_texts(&mut root);
		self.segments.sort_by_key(|s| (s.span.start, s.span.end));
		let mut segments = Vec::with_capacity(self.segments.len());
		let mut at = 0;
		for mut seg in self.segments {
			if seg.span.end <= at {
				debug_assert!(false, "overlapping segment {seg:?}");
				continue;
			}
			if seg.span.start < at {
				debug_assert!(false, "overlapping segment {seg:?}");
				seg.span.start = at;
			}
			if seg.span.start > at {
				debug_assert!(false, "unclaimed source text {at}..{}", seg.span.start);
				segments.push(unattributed(at, seg.span.start, root.id));
			}
			at = seg.span.end;
			segments.push(seg);
		}
		if at < self.source.len() {
			debug_assert!(false, "unclaimed source text {at}..{}", self.source.len());
			segments.push(unattributed(at, self.source.len(), root.id));
		}

		let spans = self.spans;
		let mut diagnostics = self.diagnostics;
		analysis::check(&root, &spans, &mut diagnostics);
		diagnostics.sort_by_key(|d| d.span.map_or((usize::MAX, usize::MAX), |s| (s.start, s.end)));
		Parsed { notation: self.notation, source: self.source.to_string(), tree: root, segments, diagnostics, spans }
	}
}

fn unattributed(start: usize, end: usize, root: NodeId) -> Segment {
	Segment { span: Span::new(start, end), node: root, part: Part::Extra, label: "unattributed" }
}

/// The parse of an input that exceeds [`Limits::max_input_bytes`]: the whole text kept as one unknown node.
pub(crate) fn too_long(input: &str, notation: Notation, limits: &Limits) -> Parsed {
	let mut sink = Sink::new(input, notation, limits);
	let all = Span::new(0, input.len());
	let root_id = sink.fresh();
	let unknown = sink.node(NodeKind::Unknown { notation, text: input.to_string() }, all);
	sink.seg(all, unknown.id, Part::Atom, "unparsed input");
	sink.diag(
		DiagnosticCode::InputTooLong,
		all,
		format!(
			"the input is {} bytes long, and the limit is {}; it was not parsed",
			input.len(),
			limits.max_input_bytes
		),
	);
	let root = sink.node_with(root_id, NodeKind::Row(vec![unknown]), all);
	sink.finish(root)
}

/// The message for a notation that this build leaves out.
#[allow(dead_code, reason = "used only when a notation is left out")]
fn not_built_message(notation: Notation) -> String {
	let shown = match notation {
		Notation::Latex => "LaTeX",
		Notation::MathMl => "MathML",
		Notation::Nemeth => "Nemeth",
		Notation::Ueb => "UEB",
		Notation::AsciiMath => "AsciiMath",
		Notation::Omml => "Office Math",
		Notation::UnicodeMath => "UnicodeMath",
	};
	format!("this build of mathbridge leaves out {shown}, which its `{}` feature puts in", notation.name())
}

/// What is read for a notation that this build leaves out: the input whole, as one unknown node, reported as unsupported.
#[allow(dead_code, reason = "used only when a notation is left out")]
pub(crate) fn not_built(input: &str, notation: Notation, limits: &Limits) -> Parsed {
	let mut sink = Sink::new(input, notation, limits);
	let all = Span::new(0, input.len());
	let root_id = sink.fresh();
	let mut items = Vec::new();
	if !input.is_empty() {
		let unknown = sink.node(NodeKind::Unknown { notation, text: input.to_string() }, all);
		sink.seg(all, unknown.id, Part::Atom, "input in a notation left out of this build");
		items.push(unknown);
	}
	sink.diag(DiagnosticCode::UnsupportedConstruct, all, not_built_message(notation));
	let root = sink.node_with(root_id, NodeKind::Row(items), all);
	sink.finish(root)
}

/// What is written for a notation that this build leaves out: nothing, and that reported.
#[allow(dead_code, reason = "used only when a notation is left out")]
pub(crate) fn not_built_render(tree: &Node, notation: Notation) -> Rendered {
	let mut writer = Writer::new();
	writer.diag(DiagnosticCode::UnsupportedConstruct, tree.id, not_built_message(notation));
	writer.finish(notation)
}

/// A base and the scripts read after it so far, as the readers of LaTeX and AsciiMath build them up.
pub(crate) struct Scripted {
	pub id: NodeId,
	pub start: usize,
	pub base: Node,
	pub sub: Option<Node>,
	pub sup: Option<Node>,
	/// The script that is not closed, if one is not.
	pub open: Option<Slot>,
}

impl Sink<'_> {
	/// `row`, if it is a row, with `more` after what is in it, and ending at `end`; otherwise a row of `more` from `start`. Primes are added to a superscript so, and so is a script after primes.
	pub(crate) fn join_row(&mut self, row: Option<Node>, more: Vec<Node>, start: usize, end: usize) -> Node {
		match row {
			Some(row @ Node { kind: NodeKind::Row(_), .. }) => self.extend_row(row, more, end),
			_ => self.node(NodeKind::Row(more), Span::new(start, end)),
		}
	}

	/// What a script `script` adds to `row`, as [`Sink::join_row`] has it: what is in it, if it is a row, and otherwise itself.
	pub(crate) fn join_script(&mut self, row: Option<Node>, script: Node, start: usize, end: usize) -> Node {
		let more = match script.kind {
			NodeKind::Row(more) => more,
			kind => vec![Node { id: script.id, kind }],
		};
		self.join_row(row, more, start, end)
	}

	/// An argument that something goes over or under, as the base of that: what is in it, if that is one thing, or an empty row at `at` if there is no argument.
	pub(crate) fn as_base(&mut self, argument: Option<Node>, at: usize) -> Node {
		match argument {
			Some(Node { kind: NodeKind::Row(mut items), .. }) if items.len() == 1 => items.remove(0),
			Some(row) => row,
			None => self.empty_row(at),
		}
	}

	/// No scripts yet on `base`.
	pub(crate) fn scripted(&mut self, base: Node) -> Scripted {
		let start = self.span(base.id).start;
		Scripted { id: self.fresh(), start, base, sub: None, sup: None, open: None }
	}

	/// The node for `scripted`, which ends at `end`.
	pub(crate) fn finish_scripts(&mut self, scripted: Scripted, end: usize) -> Node {
		let Scripted { id, start, base, sub, sup, open } = scripted;
		let kind = NodeKind::Scripts { base: Box::new(base), sub: sub.map(Box::new), sup: sup.map(Box::new), open };
		self.node_with(id, kind, Span::new(start, end))
	}

	/// The node for the scripts read so far, which end at `at`, where a second script of one kind comes: TeX reports "Double superscript" and carries on as if `{}` stood before it, and so do LaTeX and AsciiMath here. `scripted` begins again on an empty base at `at`.
	pub(crate) fn restart_scripts(&mut self, scripted: &mut Scripted, at: usize) -> Node {
		let placeholder = Node { id: scripted.id, kind: NodeKind::Row(Vec::new()) };
		let done = Scripted {
			id: scripted.id,
			start: scripted.start,
			base: std::mem::replace(&mut scripted.base, placeholder),
			sub: scripted.sub.take(),
			sup: scripted.sup.take(),
			open: scripted.open.take(),
		};
		let node = self.finish_scripts(done, at);
		scripted.base = self.empty_row(at);
		scripted.start = at;
		scripted.id = self.fresh();
		node
	}
}

/// A delimiter that a writer of text leaves out, because the tree says that what it closes is open. A right delimiter closes the innermost left one, so it can be left out only at the very end: if anything is written after all, what is owed is written before it.
#[derive(Clone, Copy)]
pub(crate) struct Owed {
	pub text: &'static str,
	pub node: NodeId,
	pub part: Part,
	pub label: &'static str,
}

impl Owed {
	pub(crate) const fn new(text: &'static str, node: NodeId, part: Part, label: &'static str) -> Self {
		Self { text, node, part, label }
	}
}

/// The delimiters a writer of text owes so far, oldest first.
#[derive(Default)]
pub(crate) struct Debts(Vec<Owed>);

impl Debts {
	/// `owed`, back to be written straight away if `now`; otherwise it is noted as owed.
	pub(crate) fn unless(&mut self, now: bool, owed: Owed) -> Option<Owed> {
		if now {
			Some(owed)
		} else {
			self.0.push(owed);
			None
		}
	}

	/// Notes that `owed` is owed.
	pub(crate) fn owe(&mut self, owed: Owed) {
		self.0.push(owed);
	}

	/// What is owed, to be written now, since something follows it.
	pub(crate) fn take(&mut self) -> Vec<Owed> {
		std::mem::take(&mut self.0)
	}

	pub(crate) fn is_empty(&self) -> bool {
		self.0.is_empty()
	}

	/// Forgets the last two, if they are `open` and `close`.
	pub(crate) fn forgive_pair(&mut self, open: &str, close: &str) {
		if let [.., first, second] = self.0.as_slice()
			&& first.text == open
			&& second.text == close
		{
			self.0.truncate(self.0.len() - 2);
		}
	}
}

/// Collects what a renderer produces.
pub(crate) struct Writer {
	pub(crate) text: String,
	segments: Vec<Segment>,
	diagnostics: Vec<Diagnostic>,
}

impl Writer {
	pub(crate) fn new() -> Self {
		Writer { text: String::new(), segments: Vec::new(), diagnostics: Vec::new() }
	}

	/// Writes `mark`, an empty group, after the text if it ends in a decimal point, which would otherwise be read as a full stop there: see [`crate::symbols::point_is_decimal`].
	pub(crate) fn keep_final_point(&mut self, mark: &str) {
		if let Some(&Segment { node, label: "decimal point", .. }) = self.segments.last()
			&& self.text.ends_with('.')
		{
			self.push(mark, node, Part::Extra, "empty group that keeps a decimal point");
		}
	}

	/// Appends `text` and attributes it to `node`. Empty text is ignored.
	pub(crate) fn push(&mut self, text: &str, node: NodeId, part: Part, label: &'static str) {
		if text.is_empty() {
			return;
		}
		let start = self.text.len();
		self.text.push_str(text);
		self.segments.push(Segment { span: Span::new(start, self.text.len()), node, part, label });
	}

	/// What was written, in its parts.
	#[cfg(any(feature = "nemeth", feature = "ueb"))]
	pub(crate) fn into_parts(self) -> (String, Vec<Segment>, Vec<Diagnostic>) {
		(self.text, self.segments, self.diagnostics)
	}

	/// How many characters have been written.
	#[cfg(any(feature = "nemeth", feature = "ueb"))]
	pub(crate) fn width(&self) -> usize {
		self.text.chars().count()
	}

	/// Appends what was written elsewhere, and gives back what was reported there.
	#[cfg(any(feature = "nemeth", feature = "ueb"))]
	pub(crate) fn append(&mut self, other: Writer) -> Vec<Diagnostic> {
		let by = self.text.len();
		self.text.push_str(&other.text);
		self.segments.extend(
			other
				.segments
				.into_iter()
				.map(|segment| Segment { span: Span::new(segment.span.start + by, segment.span.end + by), ..segment }),
		);
		other.diagnostics
	}

	/// Appends `text` one character at a time, as the characters of a number.
	#[cfg(any(feature = "asciimath", feature = "mathml", feature = "omml"))]
	pub(crate) fn push_chars(&mut self, text: &str, node: NodeId, label: &'static str) {
		let mut buf = [0u8; 4];
		for (i, ch) in text.chars().enumerate() {
			self.push(ch.encode_utf8(&mut buf), node, Part::Char(i as u32), label);
		}
	}

	/// Writes one character of a [`NodeKind::Text`], as `written`. The space between two words stands for nothing that all notations write.
	pub(crate) fn push_text_char(&mut self, index: usize, c: char, written: &str, node: NodeId) {
		if c.is_whitespace() {
			self.push(written, node, Part::Extra, "space");
		} else {
			self.push(written, node, Part::Char(index as u32), "text");
		}
	}

	pub(crate) fn diag(&mut self, code: DiagnosticCode, node: NodeId, message: impl Into<String>) {
		diag::push_capped(&mut self.diagnostics, Diagnostic::for_node(code, node, message));
	}

	pub(crate) fn diag_full(&mut self, d: Diagnostic) {
		diag::push_capped(&mut self.diagnostics, d);
	}

	pub(crate) fn finish(self, notation: Notation) -> Rendered {
		Rendered { notation, text: self.text, segments: self.segments, diagnostics: self.diagnostics }
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::map::check_coverage;

	#[test]
	fn too_long_keeps_everything() {
		let limits = Limits { max_input_bytes: 3, ..Limits::default() };
		let p = too_long("abcdef", Notation::Latex, &limits);
		assert_eq!(p.source, "abcdef");
		assert_eq!(p.tree.to_string(), r#"(row (unknown latex "abcdef"))"#);
		check_coverage(&p.segments, 6).unwrap();
		assert_eq!(p.diagnostics.len(), 1);
		assert_eq!(p.diagnostics[0].code, DiagnosticCode::InputTooLong);
	}

	#[test]
	fn heights_and_the_backstop() {
		let limits = Limits { max_depth: 1, ..Limits::default() };
		assert_eq!(limits.max_tree_height(), 4);
		let source = "abcdefgh";
		let mut sink = Sink::new(source, Notation::Latex, &limits);
		let all = Span::new(0, source.len());
		let leaf = sink.node(NodeKind::Identifier("a".into()), all);
		assert_eq!(sink.height(&leaf), 1);
		assert!(sink.can_wrap(&leaf, 0));
		assert!(!sink.can_wrap(&leaf, 1));
		let mut node = leaf;
		for expected in 2..=4 {
			node = sink.node(NodeKind::Row(vec![node]), all);
			assert_eq!(sink.height(&node), expected);
		}
		let too_tall = sink.node(NodeKind::Row(vec![node]), all);
		assert_eq!(sink.height(&too_tall), 1);
		assert_eq!(too_tall.to_string(), r#"(unknown latex "abcdefgh")"#);
	}

	#[test]
	#[cfg(any(feature = "asciimath", feature = "mathml", feature = "omml"))]
	fn writer_tracks_spans() {
		let mut w = Writer::new();
		w.push("", NodeId(0), Part::Extra, "nothing");
		w.push("⠼", NodeId(1), Part::Extra, "numeric indicator");
		w.push_chars("12", NodeId(1), "digit");
		let r = w.finish(Notation::Nemeth);
		assert_eq!(r.text, "⠼12");
		check_coverage(&r.segments, r.text.len()).unwrap();
		assert_eq!(r.segments[2].part, Part::Char(1));
		assert_eq!(r.segments[2].span, Span::new(4, 5));
	}
}
