# Publishing to the package registries

What is out: 0.2.0 of everything, on 2026-12-30: `mathbridge` and `mathbridge-cli` on crates.io, `mathbridge-py` on PyPI, and `mathbridge` on npm. Maven Central and Swift are still to come. This is what to check, registry by registry, before each release. The first section applies to all of them.

## Before any of them

- One version everywhere, from 0.2.0 on: the library, the tool, and the Python and npm packages are released together with the same number, so that a package's version says which library is in it. (Before, the packages at 0.1.0 had the library at 0.1.1 in them.) The version is in five places, and they have to agree:
  - `version` under `[workspace.package]` in `Cargo.toml` (the library and the CLI)
  - the CLI's dependency on the library, in `crates/mathbridge-cli/Cargo.toml`
  - `version` under `[workspace.package]` in `bindings/Cargo.toml` (the Python module and the UniFFI library; maturin takes the Python version from there)
  - `version` in `bindings/js/package.json`
  - the git tag, which is the bare version, `0.1.0` and not `v0.1.0`, since Swift Package Manager expects that
- `CHANGELOG.md` says what changed. The newest version is "not released yet" until the day it is, and then has the date. Every breaking change is in it.
- The version is permanent. None of these registries lets a version be published twice, even after it is withdrawn. A mistake costs a version number. Use the trial run each section names first.
- What can be published. In the main workspace, the library and the CLI can; the tools say `publish = false` each. The `bindings` workspace stays off crates.io, since its crates are only the means to the other packages.
- The descriptions are current. Every manifest lists the notations: `Cargo.toml` of the library, `pyproject.toml`, and `package.json`. Check that they name all seven, UnicodeMath included.
- The licence goes with each package. It is MIT, in `LICENSE` at the root. The `license` field only names it, and does not put the file in a package. Cargo copies in the README, which is outside the crate's folder, but not the licence, so `crates/mathbridge/LICENSE` is a copy, and CI checks that the two agree. If the CLI is published, it needs a copy too. npm needs one in `bindings/js`, or the package goes out without one. Check that maturin's wheel and sdist have it.
- No material that is not ours. The examples from BANA's and ICEB's books (`tests/support/code_book.rs`, `tests/support/ueb_book.rs`, the spec tests that use them, and `examples/corpus.rs`) are not covered by the MIT licence, and the library's `exclude` keeps them out of its package. CI's "The package" step checks the list. Nothing else may ship them either.
- BANA and ICEB decide about the examples from their books at meetings in January 2027. No package ships any of them, and CI checks that, so their answer concerns the tests in the repository and does not hold up a release. The examples from *The Rules of Unified English Braille* are already out of the tests until ICEB answers.
- CI passes on the tag, on all three systems, with every job, including Swift and Kotlin.
- Two-factor authentication on every account below. Publish from GitHub Actions with "trusted publishing" where the registry has it, so that no token sits in the repository's secrets. crates.io, npm, and PyPI have it.
- Names. Check them shortly before the first release, since anyone can take a free one first:
  - crates.io: `mathbridge`
  - npm: `mathbridge`, which was free in December 2026, or a scope such as `@accessware/mathbridge`, which no one else can take
  - PyPI: `mathbridge-py`. PyPI would not take `mathbridge`, which it counts as the same name as `math-bridge`, an unrelated project. The module is still imported as `mathbridge`.
  - Maven Central: `org.accessware:mathbridge`
  - Swift Package Manager has no registry and no names to claim

## crates.io (Rust)

What goes up: the library, `mathbridge`, and the CLI, `mathbridge-cli`, which installs the command `mathbridge`. The binding crates stay unpublished, since they are only the means to the other packages. 0.1.0 of both went up on 2026-12-18, and 0.1.1 the same day, to give the README full links (crates.io keeps the README each version was uploaded with, and resolves a relative link against the crate's folder) and to write a pair of double bars after a single one in LaTeX as `\lVert` and `\rVert`.

1. The version is set once, in `[workspace.package]`. The CLI's dependency on the library names it too, so change that with it.
2. `rust-version` is 1.95, since the code uses `if let` guards. CI's "The oldest Rust" step builds both crates with it; raise both together.
3. `cargo package --list -p mathbridge`, and the same for `mathbridge-cli`: check that `README.md` and `LICENSE` are in each list, and that nothing large or private is, and none of the code books. CI does this on every push. The README sits outside the crate's folder, and Cargo copies it in; this checks that it did. The packaged crate's own tests leave out the code-book tests, which need the files left out.
4. `cargo publish --dry-run -p mathbridge -p mathbridge-cli` builds both packages exactly as crates.io will, the CLI against the library as packaged. The limit is 10 MB.
5. `cargo doc --no-deps` with no warnings: docs.rs builds the same thing, with the default features, which are all seven notations.
6. Keywords are at most five, and the categories have to be slugs from crates.io's list. Both are fine now.
7. Publish: `cargo publish -p mathbridge -p mathbridge-cli`, which puts the library up first. The first version had to be published by hand; trusted publishing from CI can be set up on crates.io now that both crates exist.

A version can be yanked later, which stops new projects from picking it, but it cannot be deleted.

## npm (JavaScript)

What goes up: `bindings/js`, built. The package is the one file `dist/mathbridge.js` and its types, `dist/mathbridge.d.ts`, with the README, the licence, and `package.json`. On npm it is `mathbridge`, the name was free; 0.1.0 went up on 2026-12-19.

`.github/workflows/release-npm.yml` does it. Start it from the Actions tab ("Release (npm)", "Run workflow"). With "publish" off it builds, tests, and packs the package, and keeps the packed file as an artifact; with it on, it uploads that file too.

1. It builds with all seven notations, with the wasm-bindgen CLI at the version in `Cargo.toml`, and runs `npm test`.
2. It packs the package and checks that it holds exactly `dist/mathbridge.js`, `dist/mathbridge.d.ts`, `README.md`, `LICENSE`, and `package.json`.
3. It installs the packed file in an empty project and translates with it in Node.
4. `bindings/js/LICENSE` is a copy of the root one, which CI checks. Links in `bindings/js/README.md` have to be full URLs, since npmjs.com does not resolve relative ones against the repository.
5. The upload uses npm's trusted publishing: on npmjs.com, the package's settings trust the workflow `release-npm.yml` of `accessware/mathbridge`, with "Allow npm publish" ticked (and "Allow npm dist-tag" left off), so CI publishes directly rather than only staging. No token is stored, and npm records provenance, which lets anyone see that the package was built from this repository. npm lets a package trust a workflow only once it exists, and new accounts can no longer set up an authenticator-app second factor, only a passkey or security key, which CI cannot do; so 0.1.0 was uploaded by hand, logged in as the owner, from the `npm-package` artifact of a run with "publish" off: `npm publish mathbridge-0.1.0.tgz --access public`. After that, the workflow with "publish" on does it. If the upload ends with `ENEEDAUTH`, look for `oidc` in its log: "package not found" there, for a package that exists, means that npm has no trusted publisher that matches this workflow, or that it has expired. A new one expires unless something is published with it within about two days, which is how the first one was lost; the package's settings then say "Expired", and it has to be deleted and made again. So make it just before a release. After the upload npm takes a few minutes to list the version.
6. Afterwards, `npm install mathbridge` in a clean folder, and run one translation in Node and in a browser.

npm allows an unpublish only within 72 hours, and never reuses the version.

## PyPI (Python)

What goes up: wheels of `bindings/python` for each platform, and a source distribution. The package's version is the `bindings` workspace's. 0.1.0 went up on 2026-12-18, built from 7145032, with the library at 0.1.1.

`.github/workflows/release-python.yml` does all of it. Start it from the Actions tab ("Release (Python)", "Run workflow"). With "publish" off it builds and tests everything and uploads nothing, which is the way to try a release; with it on, it uploads too, once every wheel has passed.

1. The module is built with pyo3's `abi3-py39`, so one wheel per platform serves every Python from 3.9. The workflow builds:
   - Windows x64, x86 (for NVDA up to 2025), and Arm
   - macOS, one universal2 wheel for Arm and Intel. It is tested on Arm only.
   - Linux x86_64 and aarch64, manylinux, and x86_64 musllinux for Alpine
2. Each wheel is installed in a fresh virtual environment and `tests/test_mathbridge.py` is run against it, from another folder so that it imports the installed module. The source distribution is installed too, which builds the module from it, and tested the same way, and it is checked for the licence and for none of the code books.
3. maturin puts `mathbridge.pyi` in each wheel with a `py.typed` marker, so that editors see the types. The test step prints what the installed package holds.
4. `bindings/python/LICENSE` is a copy of the root one, since a wheel only takes the licence from beside `pyproject.toml`. CI checks that the two agree.
5. The upload uses PyPI's trusted publishing: on pypi.org, the project `mathbridge-py` trusts the workflow `release-python.yml` of `accessware/mathbridge` in the environment `pypi`, and no token is stored. `pypa/gh-action-pypi-publish` checks the metadata before it uploads, and adds attestations of where each file was built.
6. Afterwards, `pip install mathbridge-py` in a fresh virtual environment on another machine, and translate one expression.

A file name can never be uploaded twice on PyPI, even after deletion. A broken wheel needs a new version.

## Maven Central (Kotlin, for the JVM and Android)

What goes up: the Kotlin that UniFFI writes, and the native library it loads. This needs the most setup.

1. An account on the Central Portal, `central.sonatype.com`.
2. The namespace `org.accessware`, proven by a DNS TXT record on `accessware.org`. That record goes in at Porkbun, where the domain's DNS is.
3. A GPG key for signing, published to a public key server. Every file uploaded is signed with it.
4. Each artifact needs a POM with `name`, `description`, `url`, `licenses`, `developers`, and `scm`, and a sources jar and a javadoc jar besides the main one. Gradle's `maven-publish` and `signing` plugins, or the vanniktech maven-publish plugin, produce all of them.
5. Decide the packaging:
   - JVM: one jar with the native library for each system inside, where JNA looks for it: `win32-x86-64/`, `darwin-aarch64/`, `darwin-x86-64/`, and `linux-x86-64/`. CI builds each on its own runner and puts them together.
   - Android: an AAR with `jniLibs` for `arm64-v8a`, `armeabi-v7a`, and `x86_64`, built with `cargo-ndk`. It has to be a separate artifact, for example `mathbridge-android`.
6. Test the jar from a fresh Gradle project on each system, and the AAR in an emulator, before the release.
7. The portal validates the upload before it is published. Read what it reports.

Nothing on Maven Central can be removed or changed once published.

## Swift Package Manager (Swift, for Apple platforms)

There is no registry. A Swift package is a git repository with a `Package.swift` at its root, and a version is a git tag. What needs doing is making the repository work as one.

1. Build the UniFFI library for every target as a static library:
   - iOS devices, `aarch64-apple-ios`
   - iOS Simulator, `aarch64-apple-ios-sim` and `x86_64-apple-ios`, joined with `lipo`
   - macOS, `aarch64-apple-darwin` and `x86_64-apple-darwin`, joined with `lipo`
2. Put them together into one XCFramework with `xcodebuild -create-xcframework`, with the header and module map that UniFFI writes.
3. Zip it, attach the zip to the GitHub release, and work out its checksum with `swift package compute-checksum`.
4. Write a `Package.swift` with a `binaryTarget` pointing to that URL and checksum, and a Swift target holding the Swift that UniFFI writes. It goes at the repository's root, or in a small repository of its own, since Swift users would otherwise clone the whole project.
5. Tag the version without a `v` (`0.1.0`), which is what Swift Package Manager expects.
6. Test in a fresh Xcode project: add the package by URL, and build for a device, the Simulator, and macOS.
7. Optional: submit the package to the Swift Package Index, which lists it and builds its documentation.

A tag can be moved, but anyone who has already resolved the old one keeps it, and a different checksum breaks their build. Treat tags as permanent.

## After each release

- Install each package as a stranger would, from the registry and not the repository, and translate one expression.
- Update the README's install instructions to match what was published.
- Note what changed in the GitHub release.
