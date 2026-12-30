# Bindings

mathbridge from other languages. This is a Cargo workspace of its own, so that pyo3, UniFFI, and wasm-bindgen stay out of the library's build: the library has no dependencies.

| Folder | What it is |
| --- | --- |
| `api` | What every binding needs, in plain Rust: notations by name, the settings as plain fields, and offsets counted as the host language counts them. The others wrap it. |
| `js` | The npm package `mathbridge`: one ES module with the WebAssembly in it, for browsers, Node, Deno, and Bun. Offsets count UTF-16 units, as string indices do. See its [README](js/README.md). |
| `python` | The Python module `mathbridge`, built with pyo3 and maturin. Offsets count characters. See its [README](python/README.md). |
| `uniffi` | The library for Swift and Kotlin, through [UniFFI](https://mozilla.github.io/uniffi-rs/). Offsets count UTF-16 units, as Kotlin strings and Swift's `utf16` view do. |
| `uniffi-bindgen` | UniFFI's tool, at the version `uniffi` is built with, which writes the Swift and the Kotlin. |
| `kotlin` | A Gradle project that builds the library, writes its Kotlin, and tests it on the JVM: `gradle test`. |
| `swift` | A test of the Swift: `swift/test.sh`, on macOS. |

All of them offer the same things:

- `translate`, from one notation to another, with the problems found and a map between positions, and between selections, in the two texts.
- `Editor`, two texts of one expression kept in step, as on the web page: an edit to either is carried to the other, which changes only where it makes a difference.

Bad math is never an error: it is reported in the problems. Errors are only for offsets outside the text, and, in Python and JavaScript, for unknown notations and sides.

## Kotlin and Swift by hand

```text
cargo build --release -p mathbridge-uniffi
cargo run -p uniffi-bindgen -- generate --library target/release/libmathbridge_uniffi.so --language kotlin --out-dir out
```

The Kotlin needs [JNA](https://github.com/java-native-access/jna), and is in the package `org.accessware.mathbridge`. For Android, build the library for each Android target and put it in `jniLibs`. The Swift is the module `MathBridge`, with a C module `MathBridgeFFI`; link it with `libmathbridge_uniffi.a`, built for each Apple target.

A C API would go beside these, on the same `api` layer.
