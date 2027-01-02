// The page. The two texts and everything about them are kept by `Editor`, which is the library in WebAssembly; this connects it to the boxes.

import { SixKeys, endOfChange, toUnicode } from "./input.js";
import init, { Editor } from "./pkg/mathbridge_web.js";

const $ = (id) => document.getElementById(id);
const boxes = { braille: $("braille"), print: $("print") };
const PRINT_NAMES = { latex: "LaTeX", asciimath: "AsciiMath", unicodemath: "UnicodeMath", mathml: "MathML", omml: "Office Math" };
const otherOf = (side) => (side === "braille" ? "print" : "braille");
/** What a box is called, as in "the LaTeX". */
const nameOf = (side) => (side === "braille" ? "braille" : PRINT_NAMES[editor.print()]);

// How long to wait after the last key before something is said.
const PAUSE = 1200;

/** A message of the library as a sentence. */
const sentence = (message) => `${message[0].toUpperCase()}${message.slice(1)}.`;

const MATHML = "http://www.w3.org/1998/Math/MathML";
const ATTRIBUTES = new Set(["accent", "accentunder", "display", "fence", "form", "linethickness", "lspace", "mathvariant", "movablelimits", "rspace", "separator", "stretchy"]);

let editor;
/** Set once the editor has failed. Nothing more is asked of it, since after an error in WebAssembly every call fails. */
let stopped = false;
/** The box that was edited last, which the notes and the preview are about. */
let edited = "print";
let timer;
let said = "";

/** Says that the editor stopped, and leaves the texts where they can be read and copied. */
function broken(error) {
	console.error(error);
	if (stopped) return;
	stopped = true;
	clearTimeout(timer);
	for (const box of Object.values(boxes)) box.readOnly = true;
	for (const id of ["code", "print-notation", "example", "load"]) $(id).disabled = true;
	showReport();
	$("failed").textContent =
		"The editor stopped because of an error in it. What you typed is still in the boxes, and can be copied, " +
		"or shared with the link button. Reload the page to go on editing. Reporting the problem helps fix it.";
	$("failed").hidden = false;
}

/** Listens for `type` on `target`, and stops the editor if `handler` fails, at once or later. */
function on(target, type, handler) {
	target.addEventListener(type, (event) => {
		if (stopped) return;
		try {
			const result = handler(event);
			if (result instanceof Promise) result.catch(broken);
		} catch (error) {
			broken(error);
		}
	});
}

function say(message) {
	clearTimeout(timer);
	$("status").textContent = message;
}

/** Shows the text of a box, and leaves the box alone if it shows it already. */
function show(side) {
	const text = editor.text(side === "braille");
	if (boxes[side].value !== text) boxes[side].value = text;
	// The rows of a matrix line up only if none of them wraps.
	if (side === "braille") boxes.braille.wrap = text.includes("\n") ? "off" : "soft";
}

/** Copies an element of MathML, and nothing that is not MathML. */
function safeMathml(element) {
	if (element.namespaceURI !== MATHML) return document.createTextNode(element.textContent);
	const copy = document.createElementNS(MATHML, element.localName);
	for (const { name, value } of element.attributes) {
		if (ATTRIBUTES.has(name)) copy.setAttribute(name, value);
	}
	for (const child of element.childNodes) {
		copy.append(child.nodeType === Node.ELEMENT_NODE ? safeMathml(child) : document.createTextNode(child.data ?? ""));
	}
	return copy;
}

function showPreview() {
	const preview = $("preview");
	preview.replaceChildren();
	if (boxes[edited].value.trim() === "") return;
	const { documentElement } = new DOMParser().parseFromString(editor.mathml(edited === "braille"), "application/xml");
	const math = safeMathml(documentElement);
	if (math.nodeType === Node.ELEMENT_NODE) math.setAttribute("display", "block");
	preview.append(math);
}

function showNotes() {
	const side = edited;
	const problems = editor.problems(side === "braille").map(({ class: kind, message, start, end }) => ({ kind, message, start, end }));
	const items = problems.map(({ message, start, end }) => {
		const item = document.createElement("li");
		if (start === undefined) {
			// It is not known where it is, so there is nowhere to go.
			item.append(sentence(message));
			return item;
		}
		const button = document.createElement("button");
		button.type = "button";
		button.textContent = `Go to character ${start + 1} of the ${nameOf(side)}`;
		button.addEventListener("click", () => {
			boxes[side].focus();
			boxes[side].setSelectionRange(start, end);
		});
		item.append(`${sentence(message)} `, button);
		return item;
	});
	$("notes").replaceChildren(...items);
	$("no-notes").hidden = items.length > 0;
	return problems;
}

function link() {
	// The print under the name of its notation. The braille only if it is not just the translation, which makes most links much shorter.
	// Read from the page and not from the editor, so that it can still be made after the editor has stopped.
	const values = new URLSearchParams({ code: $("code").value, [$("print-notation").value]: boxes.print.value });
	let follows = false;
	if (!stopped) {
		try {
			follows = editor.braille_follows();
		} catch (error) {
			broken(error);
		}
	}
	if (!follows) values.set("braille", boxes.braille.value);
	return `${location.origin}${location.pathname}#${values}`;
}

function showReport() {
	const body = [
		"What is wrong, and what did you expect?",
		"",
		"",
		"",
		`Braille code: ${$("code").value}`,
		`Braille: ${boxes.braille.value}`,
		`${PRINT_NAMES[$("print-notation").value]}: \`${boxes.print.value}\``,
		`Link: ${link()}`,
	];
	$("report").href = `https://github.com/accessware/mathbridge/issues/new?${new URLSearchParams({ body: body.join("\n") })}`;
}

/** Brings the page in line with the editor. `change` is what became of the other box. */
function update(change) {
	show("braille");
	show("print");
	$("code").value = editor.code();
	$("print-notation").value = editor.print();
	$("print-label").textContent = PRINT_NAMES[editor.print()];
	showPreview();
	showReport();
	const problems = showNotes().filter(({ kind }) => kind === "unsupported" || kind === "malformed");

	// Said once typing pauses, and not again while it stays the same.
	clearTimeout(timer);
	const messages = problems.map(({ message }) => sentence(message));
	if (change === "rewritten") {
		messages.unshift(`The ${nameOf(otherOf(edited))} was written anew. Control+Z takes it back.`);
	}
	const message = messages.join(" ");
	if (message === "") {
		said = "";
		$("status").textContent = "";
	} else if (message !== said) {
		timer = setTimeout(() => {
			said = message;
			$("status").textContent = message;
		}, PAUSE);
	}
}

/** Takes over what is in a box that was typed into. */
function take(side) {
	const box = boxes[side];
	// The print is one line, and the braille is Unicode braille, which can have several for a matrix. Neither changes the length, so the cursor can stay.
	const text = side === "braille" ? toUnicode(box.value) : box.value.replace(/\n/g, " ");
	if (text !== box.value) {
		const { selectionStart, selectionEnd } = box;
		box.value = text;
		box.setSelectionRange(selectionStart, selectionEnd);
	}
	edited = side;
	const change = editor.set_text(side === "braille", text);
	update(change);
}

/** Puts the cursor in the other box where it is in this one. */
function jump(from) {
	const to = boxes[otherOf(from)];
	const offset = editor.locate(from === "braille", boxes[from].selectionStart);
	to.focus();
	to.setSelectionRange(offset, offset);
}

function travel(side, step) {
	const before = boxes[side].value;
	if (!step()) return;
	edited = side;
	update("merged");
	const at = endOfChange(before, boxes[side].value);
	boxes[side].setSelectionRange(at, at);
}

function connect(side) {
	const box = boxes[side];
	on(box, "input", (event) => {
		if (!event.isComposing) take(side);
	});
	on(box, "compositionend", () => take(side));
	on(box, "beforeinput", (event) => {
		const step = { historyUndo: () => editor.undo(), historyRedo: () => editor.redo() }[event.inputType];
		if (!step) return;
		event.preventDefault();
		travel(side, step);
	});
	on(box, "keydown", (event) => {
		if (event.isComposing || event.altKey) return;
		const command = event.ctrlKey || event.metaKey;
		const key = event.key.toLowerCase();
		if (event.key === "Enter") {
			// A matrix takes several lines of braille.
			if (side === "braille" && !command) return;
			event.preventDefault();
			if (command) jump(side);
		} else if (command && key === "z") {
			event.preventDefault();
			travel(side, () => (event.shiftKey ? editor.redo() : editor.undo()));
		} else if (command && key === "y") {
			event.preventDefault();
			travel(side, () => editor.redo());
		}
	});
}

function connectSixKeys() {
	const keys = new SixKeys();
	const box = boxes.braille;
	on(box, "keydown", (event) => {
		if (!$("six-keys").checked || event.ctrlKey || event.metaKey || event.altKey) return;
		// Any other letter or sign would be one of ASCII braille.
		if (keys.press(event.code) || (event.key.length === 1 && event.key !== " ")) event.preventDefault();
	});
	on(box, "keyup", (event) => {
		const cell = keys.release(event.code);
		if (cell === null) return;
		box.setRangeText(cell, box.selectionStart, box.selectionEnd, "end");
		take("braille");
	});
	box.addEventListener("blur", () => keys.clear());
}

function restoreFromLink() {
	const values = new URLSearchParams(location.hash.slice(1));
	const print = Object.keys(PRINT_NAMES).find((name) => values.has(name)) ?? "latex";
	if (!values.has("braille") && !values.has(print)) return;
	const code = values.get("code") === "ueb" ? "ueb" : "nemeth";
	edited = "print";
	let change = "none";
	if (values.has("braille")) {
		edited = "braille";
		change = editor.restore(code, print, toUnicode(values.get("braille").replace(/\r\n?/g, "\n")), values.get(print) ?? "");
	} else {
		editor.set_code(code);
		editor.set_print(print);
		editor.set_text(false, values.get(print));
	}
	// A link with only one of the texts asks for the other.
	update(values.has(print) ? change : "merged");
}

async function start() {
	await init();
	editor = new Editor("nemeth", "latex");
	connect("braille");
	connect("print");
	connectSixKeys();
	on($("code"), "change", () => {
		edited = "print";
		editor.set_code($("code").value);
		update("merged");
	});
	on($("print-notation"), "change", () => {
		edited = "braille";
		editor.set_print($("print-notation").value);
		update("merged");
	});
	on($("load"), "click", () => {
		edited = "print";
		// The examples are written in LaTeX.
		editor.set_latex($("example").value);
		update("merged");
		say("Loaded.");
	});
	$("copy").addEventListener("click", async () => {
		try {
			await navigator.clipboard.writeText(link());
			say("Link copied.");
		} catch {
			history.replaceState(null, "", link());
			say("The browser did not allow copying. The link is in the address bar.");
		}
	});
	on(window, "hashchange", restoreFromLink);
	for (const id of ["code", "print-notation", "braille", "print", "example", "load", "copy"]) $(id).disabled = false;
	update("none");
	restoreFromLink();
}

start().catch((error) => {
	console.error(error);
	$("failed").textContent =
		typeof WebAssembly === "undefined"
			? "The editor could not be loaded. It needs a browser with WebAssembly."
			: "The editor could not be loaded. Reload the page to try again.";
	$("failed").hidden = false;
});
