import assert from "node:assert/strict";
import { test } from "node:test";

import { SixKeys, endOfChange, toUnicode } from "../site/input.js";

test("ASCII braille becomes Unicode braille of the same length", () => {
	assert.equal(toUnicode("?1/2#"), "⠹⠂⠌⠆⠼");
	assert.equal(toUnicode("x X"), "⠭⠀⠭");
	assert.equal(toUnicode("`{|}~"), toUnicode("@[\\]^"));
	assert.equal(toUnicode("⠹1é\t"), "⠹⠂é⠀");
});

test("line breaks stay, for the rows of a matrix", () => {
	assert.equal(toUnicode(",(1,)\n,(2,)"), "⠠⠷⠂⠠⠾\n⠠⠷⠆⠠⠾");
});

test("every cell has one ASCII character", () => {
	const all = Array.from({ length: 64 }, (_, i) => String.fromCharCode(0x20 + i)).join("");
	assert.equal(new Set(toUnicode(all)).size, 64);
});

test("keys pressed together make one cell", () => {
	const keys = new SixKeys();
	for (const code of ["KeyF", "KeyJ", "KeyK", "KeyL"]) assert.ok(keys.press(code));
	assert.equal(keys.release("KeyF"), null);
	assert.equal(keys.release("KeyJ"), null);
	assert.equal(keys.release("KeyK"), null);
	assert.equal(keys.release("KeyL"), "⠹");
	assert.equal(keys.press("KeyA"), false);
	assert.equal(keys.release("KeyA"), null);
	keys.press("KeyS");
	keys.clear();
	keys.press("KeyF");
	assert.equal(keys.release("KeyF"), "⠁");
});

test("the cursor goes to the end of a change", () => {
	assert.equal(endOfChange("", "abc"), 3);
	assert.equal(endOfChange("abc", ""), 0);
	assert.equal(endOfChange("ac", "abc"), 2);
	assert.equal(endOfChange("abc", "ac"), 1);
	assert.equal(endOfChange("aa", "aaa"), 3);
	assert.equal(endOfChange("same", "same"), 4);
});
