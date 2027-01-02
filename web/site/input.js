// What is typed into the braille box, as braille. Nothing here needs a browser, so that it can be tested without one.

// ASCII braille, in the order of the Unicode patterns from U+2800.
const ASCII = " A1B'K2L@CIF/MSP\"E3H9O6R^DJG>NTQ,*5<-U8V.%[$+X!&;:4\\0Z7(_?W]#Y)=";
const BLANK = 0x2800;

// The keys of a braille keyboard on a computer keyboard, and their dots.
const DOTS = { KeyF: 1, KeyD: 2, KeyS: 4, KeyJ: 8, KeyK: 16, KeyL: 32 };

/** Turns ASCII braille into Unicode braille. Line breaks stay, since a matrix has several lines. The length stays the same. */
export function toUnicode(text) {
	return text.replace(/[\s -~]/g, (c) => {
		if (c === "\n") return c;
		const code = c.charCodeAt(0);
		const upper = code >= 0x60 ? String.fromCharCode(code - 0x20) : c;
		return String.fromCharCode(BLANK + Math.max(0, ASCII.indexOf(upper)));
	});
}

/** Where the cursor goes when `before` has become `after`: to the end of the change. */
export function endOfChange(before, after) {
	let start = 0;
	while (start < before.length && before[start] === after[start]) start++;
	let end = 0;
	const most = Math.min(before.length, after.length) - start;
	while (end < most && before[before.length - 1 - end] === after[after.length - 1 - end]) end++;
	return after.length - end;
}

/** Cells from keys that are pressed together, as on a braille writer. */
export class SixKeys {
	#down = new Set();
	#dots = 0;

	/** True if the key is one of the six. */
	press(code) {
		if (!(code in DOTS)) return false;
		this.#down.add(code);
		this.#dots |= DOTS[code];
		return true;
	}

	/** The cell, when the last of the keys is let go. Otherwise null. */
	release(code) {
		if (!this.#down.delete(code) || this.#down.size > 0) return null;
		const cell = String.fromCharCode(BLANK + this.#dots);
		this.#dots = 0;
		return cell;
	}

	/** Forgets the keys that are down, as when the box is left. */
	clear() {
		this.#down.clear();
		this.#dots = 0;
	}
}
