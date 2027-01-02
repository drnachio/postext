# Postext 2.0.0 release handoff

The maintainer publishes the release. Work on `develop` builds and tests
the candidate. Pushing the release to `main` starts the
[publication workflow](../../.github/workflows/release.yml). A manual run
of that workflow can publish too. Use the local checks below for a rehearsal.

## What goes out

The [changelog](../../CHANGELOG.md) covers the upgrade, compatibility
interfaces and limitations. The SDK, executable, Python client and web
packages carry 2.0.0. The optional music dependency follows the version
of Verovio, **6.4.1**. The first manual crates.io publication is
`postext-verovio`. The `postext` name already has its 1.x releases.

The 2.x web build ships only the Rust compositor. Keep the two WASM
assets together with their loader and worker. Keep the 1.x comparison
build in a separate source directory. The [package checks](STATUS.md)
reject a reference build and inspect the files installed by a consumer.
The [site check](site-check.mjs) also looks for duplicate modules.

## Before the merge

1. Select the reviewed `develop` commit. Verify the six targets in
   [Measure parity](../../.github/workflows/measure-parity.yml) and the
   layout timing run on the relevant source revision. Confirm the
   [offline reports and positions](CONFORMANCE.md#candidate-of-2-january-2027)
   and the [Chrome typing measurements](BENCHMARKS.md#typing-and-partial-repaints-in-chrome-2880).
   See
   [release review](EXIT.md), [native verification](STATUS.md),
   [1.x differences](REVIEW.md),
   [desktop checks](desktop/README.md) and [Sandbox modes](sandbox/README.md#installed-modes-in-200).
   Replay [standalone paragraphs](PARAGRAPHS.md#repeat-from-the-repository-root)
   after building the web package. A book comparison alone misses changes
   to unplaced text and cached inline objects.
   Review changes to text or layout against [decision 433](DECISIONS.md#433-the-criterion-for-differences-with-1x).
   Keep the original comparison data. Certified Nemeth review is tracked
   separately in [#2773](https://github.com/drnachio/postext/issues/2773).
2. Verify the version in the manifests and registries. The
   [version script](../../.github/scripts/release-version.sh) uses a
   checked-in version that is ahead of npm. With 1.149.1 on npm and
   2.0.0 in the checkout the result is 2.0.0. If npm already has
   2.0.0, check what was published before starting a new run.
   On 2 January 2027 the registries still reported 1.149.1 for
   `postext` on npm, PyPI and crates.io and for `postext-cli` on npm.
   The npm baseline archive matched the registry's SHA-512 integrity
   value. The crates.io lookup for `postext-verovio` returned 404.
3. Use a clean checkout, the Node version from `.nvmrc`, pnpm 12, the
   repository Rust toolchain, the WASM target and Binaryen 133. Install
   the dependencies from the repository root, then run these local checks
   and the [web and site commands](STATUS.md). The release script tests use temporary Git repositories.

```sh
pnpm install --frozen-lockfile
node rust/scripts/build-wasm.mjs
git diff --exit-code -- packages/postext/src/knuthPlass/wasm/bytes.generated.ts
node .github/scripts/native-release.test.mjs
bash .github/scripts/release-push.test.sh
node --test rust/migration/session-rust.test.mjs
(cd rust && cargo fmt --all -- --check)
(cd packages/postext-rust && cargo run --locked --no-default-features \
  --features publication,bundled-fonts --example native)
```

Also run the full package selection from the [release workflow](../../.github/workflows/release.yml).
The packed tests and the source tests cover different paths. In particular,
the checkout has a separate embedded WASM module. Two independent builds
of this module agreed on 2 January. The 31 recorded line-break controls
were unchanged. The source checks include an older native addon without
the grey separation kernel and a command that has the font catalogue
for the whole book (#2881). The nine packages passed 15,251 tests,
with 73 skipped, on Node 22.24.0 and Bun.

Check the versioned command on the target systems. The
[desktop replay](desktop/README.md#recreate-the-word-and-acrobat-inputs)
compares file hashes without installing Word or Acrobat. The
[cross-host replay](CONFORMANCE.md#checking-the-same-session-calls-on-a-second-machine-2451)
compares both the requests and the replies. The development runs cover
macOS ARM64 and x86-64 (Rosetta), Linux ARM64 with glibc and Windows
x86-64 with GNU for the file checks. Repeat the checks with the exact
binaries from the release job, including MSVC on Windows. The 2 January
run with `3a1e6ccb1a` compared 15,951 replies from 1,737 sessions on
three systems and reproduced the ten desktop documents on four targets.
Keep the two input digests with the comparison report. If
the cases change, regenerate the requests and replay both clients
on each platform.

### Offline font cache in the command and container

Run the [cache check](cli-cache.py) from the root. The command test
first checks that an empty cache reports the missing family, then
downloads Alegreya with the command under test. The container test
runs a fresh container per command with no network or host volumes.
For a local ARM64 build put the Linux executable under
`packages/postext-cli/bin/postext-linux-arm64` and use

```sh
python3 -B rust/migration/cli-cache.py --cli "$POSTEXT"
docker buildx build --platform linux/arm64 --load --target fonts \
  -t postext-proof:fonts -f packages/postext-cli/docker/Dockerfile packages/postext-cli
python3 -B rust/migration/cli-cache.py --image postext-proof:fonts
```

On 31 December 2026 the macOS binary wrote all four Alegreya faces
to `cache/fonts/alegreya`. The offline PDF embedded Alegreya Regular.
The Linux ARM64 build of the [fonts image](../../packages/postext-cli/docker/Dockerfile)
populated 24 family directories with 262 TTF files. All 72 offline
commands (check, PDF and HTML per family) ran without a font fallback
or warning. The same test with `--build-arg FONTS=Alegreya` and
`--family Alegreya` passed. Inspecting all layers with
[check-image.py](../../packages/postext-cli/docker/check-image.py)
found exactly one copy of the input executable in each image.

## First music crate, once only

The maintainer should check [the crate](https://crates.io/crates/postext-verovio)
and the [bundled source and licence information](../../packages/postext-verovio/README.md).
If 6.4.1 is already present, verify the owner and contents and skip the upload.
For a first publication, run the following in a clean checkout.

```sh
cd packages/postext-verovio
cargo generate-lockfile
cargo test --locked --all-features
cargo publish --dry-run --locked
```

On 2 January 2027 the rehearsal passed in an isolated copy. The
2,638,376-byte archive included the bundled module and licence files.
Cargo stopped before uploading. The SDK rehearsal below used that
local copy of the dependency.

The following step **uploads the crate**. It is for the maintainer only,
after authentication to crates.io with permission to publish a new crate.

```sh
cargo publish --locked
```

Wait for `cargo info postext-verovio@6.4.1 --registry crates-io` to
resolve from the registry outside the checkout. Verify trusted publishing
for [postext](https://crates.io/crates/postext/settings) and
[postext-verovio](https://crates.io/crates/postext-verovio/settings)
using GitHub owner `drnachio`, repository `postext`, workflow `release.yml`
and environment `crates-io`. Retire any single-use upload token.

## Standalone Cargo package

From the repository root, stage the SDK outside the workspace. The
stager vendors the internal workspace libraries. Keep the checkout
manifest as a path dependency for local development. Publishing it
directly would bypass staging.

```sh
set -eu
work=$(mktemp -d)
export CARGO_TARGET_DIR="$work/target"
cargo run --locked --manifest-path rust/Cargo.toml -p postext-package-sdk -- "$work/sdk"
(
  cd "$work/sdk"
  cargo generate-lockfile
  cargo package --locked
  cargo build --locked --all-features --bin postext-native
  export POSTEXT_BIN="$CARGO_TARGET_DIR/debug/postext-native"
  cargo test --locked --all-features --all-targets
  cargo test --locked --all-features --doc
  RUSTDOCFLAGS="-D warnings" cargo doc --locked --all-features --no-deps
  cargo publish --locked --dry-run
)
archive="$CARGO_TARGET_DIR/package/postext-2.0.0.crate"
test "$(wc -c <"$archive")" -lt 10485760
python3 -B rust/migration/sdk-check.py "$archive"
```

The [SDK check](sdk-check.py) inspects the actual archive before
building the independent clients. Use `--contents-only` to repeat just
the release workflow's file check. The four scripts in the SDK are
publication resources for exercises, SCORM, edition selection and
video. The check compares them byte for byte with their sources and
rejects extra JavaScript, TypeScript, Node or WASM modules. The
engine never needs to run these scripts to compose or publish a book.

Before the music crate exists the local rehearsal uses an external Cargo
configuration with a `[patch.crates-io.postext-verovio]` path pointing at
the extracted, verified 6.4.1 package. This tests the source and build
with that dependency. It leaves registry resolution untested. Repeat the
commands above **without a patch** after indexing. The workflow publishes
the staged SDK. Do not upload a second copy by hand.

The 2 January rehearsal produced a 10,254,205-byte SDK archive with
1,587 files and 231,555 bytes to spare under the 10 MiB limit.
The workspace, checkout and packaged clients each returned
7,028,119 checked bytes with SHA-256
`1268082e30af9cae833e116213f4956e2a6cbd044f1bfd65dc20d024c7472a48`.
Fifteen altered archives failed the content check. Recheck the size
against the 10 MiB limit after registry resolution.

## Publication and recovery

### Parallel preparation from 2.1.0

The [release workflow](../../.github/workflows/release.yml) selects one
commit and one version. Two read-only jobs then run in parallel.

* The native matrix builds and tests the six executables and compares
  their measurements.
* The web job builds the WASM modules, packs all nine npm libraries and
  tests them offline. It runs the packaged layout suite and the workspace
  tests, paginates every showcase edition and opens each in a fresh browser
  to verify reuse. A failed check, including pagination, stops publication.

The web job saves the tested archives, pagination and fingerprints together.
It sends a separate SHA-256 digest covering the selected commit, version,
relative paths and file hashes. The publication job starts from a clean
checkout, regenerates the version files, verifies the complete file set and
digest, and assembles the checked native executables. It checks the tip of
`main` again before the first upload. The npm steps send the exact tested
tarballs. No npm credentials are passed to the build or the browser tests.

For a retry of failed jobs, the publisher reads the artifact name from the
successful preparation job. A full rerun uses a fresh name. If an artifact
is missing or fails verification, inspect the producing attempt and confirm
the registry state before retrying. The web and native handoff tests run
locally with `node .github/scripts/release-web.test.mjs` and
`node .github/scripts/native-release.test.mjs`.

### Verify the release

Once the maintainer promotes the reviewed commit to `main`, follow the
Release run through the native build, npm packages, release files, SDK,
PyPI, JSR, package managers, container and action tags. Verify version
2.0.0 and the release checksums before using an installed binary. The
`v2` and `v2.0` tags move within their series. The 1.x tags stay available.
Confirm a clean native consumer, a web worker and a Sandbox export from
the published packages.

For a partial release, identify which registries and tags succeeded.
Retry the affected jobs for the same commit when possible. A fresh
release can select a new version. Never overwrite published package
contents. For a regression pin the previous known-good package set and
binary, restore the matching web assets and recompose from saved sources.
Keep a failing input and its font identities for the corrective release.

### Rehearse a return to the last published version

Use a local copy of each tarball and its matching trusted command.
Use the published 1.149.1 files for the first pair. A checkout labelled
1.149.1 can include later fixes. Keep the two previous assets available
through the rollout. From the repository root run

```sh
node rust/migration/restore.mjs "$OLD_TGZ" "$OLD_BIN" "$NEW_TGZ" "$NEW_BIN"
```

On 2 January the [rehearsal](restore.mjs) went from 1.149.1 to 2.0.0
and back on macOS ARM64. Each step installed its tarball offline in
a new dependency tree with scripts disabled, opened a fresh Node process
and ran the matching executable with an empty `PATH`. The consumer edited
a paragraph and returned to the original text. The restored install
reproduced the original geometry, Braille cells, warnings, PDF and BRF
byte for byte. The original source documents were unchanged. This tests
a local rollback. It does not roll back a registry, deployment or document
saved in a newer format.
