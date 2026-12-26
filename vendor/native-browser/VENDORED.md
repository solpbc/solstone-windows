# Vendored: the native-browser contract

The browser extension's native-messaging contract and its shared Rust framing
crate, copied byte for byte from
[`solstone-browser`](https://github.com/solpbc/solstone-browser) at
`833f90fb1ca2fe1e87054fb7ba299e580bc32b06`:

- `contracts/native-browser/`: the envelope schema, authority, corpus, recipes
  and registration table;
- `crates/native-browser-frame/`: framing, the decoder and encoder, and
  the registration renderer, with its own tests.

`adoption.json` pins the bundle (same shape as the macOS app's adoption pin), and
`vendored-files.sha256` lists every vendored file's upstream hash.
`crates/browser-host/tests/contract.rs` checks both, runs every corpus vector
through the shared decoder and rebuilds every frame recipe byte for byte, so
the Windows gate exercises the same vectors as every other app. (The crate's
own test files stay upstream's; this repository's source-policy scan does not
follow a module outside a member.)

**One local change:** `crates/native-browser-frame/Cargo.toml` declares
`rust-version = "1.96.0"` to match the workspace minimum. Upstream declares
`1.97.1`, which is also the toolchain pinned by this repository. The hash list
omits this file.

The directory sits outside the workspace members: upstream's formatting and
lints are upstream's, and are not re-judged by this repository's gate.

To update: replace both directories from the new upstream revision, regenerate
`vendored-files.sha256` (`find contracts crates -type f ! -name Cargo.toml |
LC_ALL=C sort | xargs sha256sum`), update `adoption.json`, and re-apply the
`rust-version` line.
