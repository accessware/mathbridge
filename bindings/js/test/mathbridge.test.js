// Tests of the package, after `node build.mjs`: npm test
import assert from "node:assert/strict";
import { test } from "node:test";
import { Editor, notations, translate } from "../dist/mathbridge.js";

test("a complete expression", () => {
	const t = translate("\\frac{1}{2}", "latex", "nemeth");
	assert.equal(t.text, "⠹⠂⠌⠆⠼");
	assert.equal(t.source, "\\frac{1}{2}");
	assert.equal(t.isClean, true);
	assert.deepEqual(t.problems, []);
});

test("offsets count UTF-16 code units, as string indices do", () => {
	const t = translate("\\frac{1}{2}", "latex", "nemeth");
	assert.equal(t.toTarget(t.source.length), t.text.length);
	assert.equal(t.toSource(t.text.length), t.source.length);
	// 𝑥 is two code units. After it, in the braille, is after it in print.
	const wide = translate("𝑥+1", "latex", "nemeth");
	assert.equal(wide.toSource(wide.text.length), 4);
	assert.equal(wide.toTarget(4), wide.text.length);
	assert.throws(() => wide.toTarget(1), RangeError, "the middle of 𝑥");
	assert.throws(() => t.toTarget(t.source.length + 1), RangeError);
	assert.throws(() => t.toTarget(-1), RangeError);
	assert.throws(() => t.toTarget(1.5), RangeError);
});

test("a selection can be in several places", () => {
	const t = translate("𝐱+𝐲", "latex", "mathml");
	const written = (ranges) => ranges.map(({ start, end }) => t.text.slice(start, end));
	assert.deepEqual(written(t.targetRanges(0, 5)), ["𝐱", "+", "𝐲"]);
	assert.deepEqual(t.sourceRanges(0, t.text.length), [{ start: 0, end: 5 }]);
	assert.deepEqual(t.targetRanges(2, 2), []);
	assert.throws(() => t.targetRanges(3, 2), RangeError);
	assert.throws(() => t.targetRanges(0, 1), RangeError, "the middle of 𝐱");
	assert.throws(() => t.sourceRanges(0, t.text.length + 1), RangeError);
});

test("unfinished braille reports what is missing", () => {
	const t = translate("⠹⠂⠌", "nemeth", "latex");
	assert.equal(t.text, "\\frac{1}{}");
	assert.equal(t.isClean, false);
	assert.ok(t.problems.length > 0);
	for (const problem of t.problems) {
		assert.equal(problem.kind, "incomplete");
		assert.equal(typeof problem.code, "string");
		assert.equal(typeof problem.message, "string");
		assert.ok(problem.end <= 3);
		assert.ok(Array.isArray(problem.alternatives));
	}
});

test("settings", () => {
	assert.equal(translate("\\frac{1}{2}", "latex", "ueb", { asciiBraille: true }).text, "#a/b");
	assert.ok(!translate("x", "latex", "mathml", { omitNamespaces: true }).text.includes("xmlns"));
	assert.ok(translate("x", "latex", "mathml", {}).text.includes("xmlns"));
	assert.equal(translate("⠹⠂⠌⠆", "nemeth", "nemeth", { closeUnfinished: true }).text, "⠹⠂⠌⠆⠼");
	assert.equal(translate("⠹⠂⠌⠆", "nemeth", "nemeth", { closeUnfinished: undefined }).text, "⠹⠂⠌⠆");
	const matrix = "\\begin{pmatrix}1\\\\2\\end{pmatrix}";
	assert.equal(translate(matrix, "latex", "ueb", { asciiBraille: true }).text, ',"<#a,">\n,"<#b,">');
	assert.equal(translate(matrix, "latex", "ueb", { leaveOutTables: true }).text, "");
	assert.throws(() => translate("x", "latex", "ueb", { asciiBraille: "yes" }), RangeError);
});

test("braille ASCII is read", () => {
	assert.equal(translate("?1/2#", "nemeth", "latex").text, "\\frac{1}{2}");
});

test("an unknown notation throws", () => {
	assert.throws(() => translate("x", "latex", "klingon"), (e) => e instanceof RangeError && e.message.includes("nemeth"));
	assert.equal(translate("x+1", "LaTeX", "Nemeth").text, "⠭⠬⠂");
});

test("notations", () => {
	assert.deepEqual(notations(), ["latex", "mathml", "nemeth", "ueb", "asciimath", "omml", "unicodemath"]);
});

test("an editor keeps two texts in step", () => {
	const editor = new Editor("nemeth", "latex");
	assert.equal(editor.notation("first"), "nemeth");
	assert.equal(editor.setText("latex", "\\frac{1}{2}"), "merged");
	assert.equal(editor.text("nemeth"), "⠹⠂⠌⠆⠼");
	assert.equal(editor.text("first"), "⠹⠂⠌⠆⠼");
	// The numerator, in the braille.
	assert.equal(editor.replace("nemeth", 1, 2, "⠒"), "merged");
	assert.equal(editor.text("latex"), "\\frac{3}{2}");
	assert.equal(editor.locate("nemeth", 2), 7);
	assert.deepEqual(editor.problems("nemeth"), []);
	assert.ok(editor.render("latex", "mathml").includes("<mfrac>"));
	assert.equal(editor.setText("latex", "\\frac{3}{2}"), "none");
	editor.free();
});

test("bad sides and ranges throw, and change nothing", () => {
	using editor = new Editor("ueb", "ueb");
	assert.throws(() => editor.text("ueb"), RangeError);
	assert.throws(() => editor.text("latex"), RangeError);
	assert.throws(() => editor.replace("first", 2, 1, ""), RangeError);
	assert.throws(() => editor.replace("first", 0, 1, ""), RangeError);
	assert.equal(editor.text("second"), "");
	assert.throws(() => new Editor("latex", "klingon"), RangeError);
});

test("a side changes its notation", () => {
	const editor = new Editor("nemeth", "latex");
	editor.setText("latex", "\\dfrac{1}{2}");
	assert.equal(editor.setNotation("nemeth", "ueb"), undefined);
	assert.equal(editor.notation("first"), "ueb");
	assert.equal(editor.text("ueb"), "⠼⠁⠌⠃");
	assert.equal(editor.text("latex"), "\\dfrac{1}{2}");
	assert.throws(() => editor.text("nemeth"), RangeError);
	assert.throws(() => editor.setNotation("first", "klingon"), RangeError);
	assert.equal(editor.notation("first"), "ueb");
});

test("restore", () => {
	const editor = new Editor("latex", "nemeth");
	assert.equal(editor.restore("\\frac{1}{2}", "⠹⠂⠌⠆⠼"), "none");
	assert.equal(editor.text("nemeth"), "⠹⠂⠌⠆⠼");
});
