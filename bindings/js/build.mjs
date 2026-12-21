// Builds the npm package into dist/: one ES module with the WebAssembly in it, so that there is no second file to serve and nothing to set up. See README.md.
//
//   node build.mjs                          every notation
//   node build.mjs --features latex,nemeth  only these, for a smaller file
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { constants, deflateRawSync } from "node:zlib";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const run = (program, args) => execFileSync(program, args, { cwd: here, stdio: "inherit" });

const at = process.argv.indexOf("--features");
const features = at < 0 ? [] : ["--no-default-features", "--features", process.argv[at + 1]];

// The wasm-bindgen program has to be the version that the crate was built with.
const version = readFileSync(join(here, "Cargo.toml"), "utf8").match(/^wasm-bindgen = "=(.*)"$/m)[1];
let found;
try {
	found = execFileSync("wasm-bindgen", ["--version"], { encoding: "utf8" }).trim();
} catch {
	found = "nothing";
}
if (found !== `wasm-bindgen ${version}`) {
	console.error(`This needs wasm-bindgen ${version}, and found ${found}:`);
	console.error(`cargo install wasm-bindgen-cli --locked --version ${version}`);
	process.exit(1);
}

run("cargo", ["build", "--locked", "--profile", "wasm", "--target", "wasm32-unknown-unknown", ...features]);
const work = join(here, ".bindgen");
rmSync(work, { recursive: true, force: true });
run("wasm-bindgen", [
	"--target", "web",
	// Objects that are no longer used are freed when they are collected.
	"--weak-refs",
	"--remove-name-section",
	"--remove-producers-section",
	"--out-dir", work,
	join(here, "..", "target", "wasm32-unknown-unknown", "wasm", "mathbridge_js.wasm"),
]);

// Takes `old` out of `text`, which has to hold it once.
function cut(text, old, replacement, file) {
	const at = text.indexOf(old);
	if (at < 0 || text.indexOf(old, at + 1) >= 0) {
		throw new Error(`${file} has changed: there is not one ${JSON.stringify(old)}`);
	}
	return text.slice(0, at) + replacement + text.slice(at + old.length);
}

// What wasm-bindgen wrote loads the WebAssembly from a file next to it. That is replaced by the WebAssembly itself, and starting it when imported. It is compressed, as base64 would otherwise make the download a third larger, even with the server's own compression: compressed bytes in base64 are only about as large as the compressed WebAssembly.
let js = readFileSync(join(work, "mathbridge_js.js"), "utf8");
const loader = js.indexOf("async function __wbg_load(");
if (loader < 0 || !js.endsWith("export { initSync, __wbg_init as default };\n")) {
	throw new Error("mathbridge_js.js has changed: its loader is not where it was");
}
const wasm = deflateRawSync(readFileSync(join(work, "mathbridge_js_bg.wasm")), {
	level: 9,
	memLevel: 9,
	strategy: constants.Z_DEFAULT_STRATEGY,
}).toString("base64");
js = `${js.slice(0, loader)}const packed = Uint8Array.fromBase64
	? Uint8Array.fromBase64(WASM)
	: Uint8Array.from(atob(WASM), (c) => c.charCodeAt(0));
const unpacked = new Blob([packed]).stream().pipeThrough(new DecompressionStream("deflate-raw"));
const bytes = await new Response(unpacked).arrayBuffer();
const { instance, module } = await WebAssembly.instantiate(bytes, __wbg_get_imports());
__wbg_finalize_init(instance, module);
`;
js = `// mathbridge ${JSON.parse(readFileSync(join(here, "package.json"), "utf8")).version}. Made by build.mjs; do not edit.\nconst WASM = "${wasm}";\n${js}`;

let types = readFileSync(join(work, "mathbridge_js.d.ts"), "utf8");
types = types.slice(0, types.indexOf("export type InitInput ="));
types = types.replaceAll(/\(([^)]*)settings: Settings\)/g, "($1settings?: Settings)");
if (!types.includes("settings?: Settings")) throw new Error("mathbridge_js.d.ts has changed: there are no settings");

const dist = join(here, "dist");
mkdirSync(dist, { recursive: true });
writeFileSync(join(dist, "mathbridge.js"), js);
writeFileSync(join(dist, "mathbridge.d.ts"), types.trimEnd() + "\n");
rmSync(work, { recursive: true, force: true });
console.log(`dist/mathbridge.js: ${(js.length / 1024).toFixed(0)} KB`);
