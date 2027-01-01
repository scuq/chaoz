# chaoz dependencies - the registry of all images, libraries, and tools

## BLUF

This file lists each container image, Alpine package, vendored C library, toolchain, GitHub Action, font, and Rust crate of chaoz.
Each entry has its version and the parts that use it: server, client, test, or build.
`scripts/deps.py` writes this file, so do not edit it by hand.
Run `scripts/deps.py check` to find newer versions and known vulnerabilities.

## Description

The parts that use a dependency:

- Server: the image of `chaoz-server`.
- Client: the macOS app and the command-line tool.
- Test: the tests and the benchmarks only.
- Build: a tool that builds or publishes chaoz, which no binary contains.
- Other platforms: a crate of Cargo.lock for a target that chaoz does not build, for example Windows.

After each change of a pinned version, run `scripts/deps.py` and commit this file with the change.
The pinned versions are in `server/Containerfile`, `Cargo.lock`, `.github/workflows/`, `server/tests/`, and `app/*/Package.swift`.

## Container images

| Image | Version | Used by | Pinned in |
|---|---|---|---|
| `rust` | 1.100.1-alpine3.24 | server, build stage | `server/Containerfile` |
| `rust` | 1.100.1-alpine3.24 | server, build stage | `server/Containerfile` |
| `scratch` | none, an empty image | server, runtime | `server/Containerfile` |
| `traefik` | v3.6.25 | test | `server/tests/traefik.rs` |

## Alpine packages of the build stage

The build stage installs the newest package of Alpine 3.24 for each name.
No package is in the image of the server.

| Package | Version | Used by |
|---|---|---|
| `musl-dev` | 1.2.6-r3 | server, build stage |
| `clang22` | 22.1.3-r2 | server, build stage |
| `llvm22` | 22.1.3-r1 | server, build stage |
| `nodejs` | 24.22.3-r0 | server, build stage |
| `npm` | 11.12.1-r0 | server, build stage |
| `musl-dev` | 1.2.6-r3 | server, build stage |
| `perl` | 5.42.3-r0 | server, build stage |
| `make` | 4.4.1-r4 | server, build stage |
| `linux-headers` | 7.0.0-r1 | server, build stage |

## Vendored C libraries

A crate compiles each of these libraries into the binary.

| Library | Version | Crate | Used by |
|---|---|---|---|
| OpenSSL | 3.6.3 | `openssl-src` 300.6.1+3.6.3 | server |
| SQLCipher | 4.20.0 (SQLite 3.54.1) | `sqlcipher-src` 420.0.0+sqlcipher-4.20.0-sqlite-3.54.1-libtomcrypt-1.18.2 | server |
| SQLite | 3.54.1 | `libsqlite3-sys` 0.40.0 | server, client |

## Toolchains

| Tool | Version | Used by | Pinned in |
|---|---|---|---|
| Rust | 1.100.1 | server, build stage | `server/Containerfile` |
| Rust | stable, not pinned | client, build on GitHub | `.github/workflows/app.yml` |
| Swift tools | 6.0 | client, `Chaoz` | `app/Chaoz/Package.swift` |
| Swift tools | 6.0 | client, `ChaozCore` | `app/ChaozCore/Package.swift` |
| Swift tools | 6.0 | client, `ChaozEditor` | `app/ChaozEditor/Package.swift` |
| macOS SDK and minimum system | 27.0 | client | `app/*/Package.swift` |

## Swift packages

The Swift packages of the app use only the packages of this repository and the system frameworks.

## GitHub Actions and runners

| Action or runner | Version | Workflow |
|---|---|---|
| `actions/cache` | v4 | `.github/workflows/app.yml` |
| `actions/checkout` | v4 | `.github/workflows/app.yml`, `.github/workflows/server.yml` |
| `actions/upload-artifact` | v4 | `.github/workflows/app.yml` |
| `docker/build-push-action` | v6 | `.github/workflows/server.yml` |
| `docker/login-action` | v3 | `.github/workflows/server.yml` |
| `docker/setup-buildx-action` | v3 | `.github/workflows/server.yml` |
| `dtolnay/rust-toolchain` | stable | `.github/workflows/app.yml` |
| runner `macos-latest` | not pinned | `.github/workflows/app.yml` |
| runner `ubuntu-24.04-arm` | not pinned | `.github/workflows/server.yml` |

## Fonts

| Font | Version | Styles | Used by |
|---|---|---|---|
| IBMPlexMono | Version 2.005 | Bold, BoldItalic, Italic, Regular | client, app bundle |
| IBMPlexSans | Version 3.006 | Bold, BoldItalic, Italic, Regular, SemiBold, SemiBoldItalic | client, app bundle |

## Rust crates

Cargo.lock has 530 crates from crates.io.
A crate with a member in Direct is a dependency of that member, and each other crate comes through one.

| Crate | Version | Used by | Direct | License |
|---|---|---|---|---|
| `aead` | 0.6.1 | server |  | MIT OR Apache-2.0 |
| `aes` | 0.9.4 | server |  | MIT OR Apache-2.0 |
| `aes-gcm` | 0.11.1 | server |  | Apache-2.0 OR MIT |
| `aes-kw` | 0.3.1 | server |  | MIT OR Apache-2.0 |
| `ahash` | 0.8.15 | server, client |  | MIT OR Apache-2.0 |
| `aho-corasick` | 1.1.5 | other platforms |  | Unlicense OR MIT |
| `android_system_properties` | 0.1.7 | other platforms |  | MIT OR Apache-2.0 |
| `anstream` | 1.0.0 | server, client |  | MIT OR Apache-2.0 |
| `anstyle` | 1.0.15 | server, client |  | MIT OR Apache-2.0 |
| `anstyle-parse` | 1.0.0 | server, client |  | MIT OR Apache-2.0 |
| `anstyle-query` | 1.1.5 | server, client |  | MIT OR Apache-2.0 |
| `anstyle-wincon` | 3.0.11 | other platforms |  | MIT OR Apache-2.0 |
| `anyhow` | 1.0.105 | client |  | MIT OR Apache-2.0 |
| `append-only-bytes` | 0.1.12 | server, client |  | MIT |
| `arbitrary` | 1.5.0 | server, client |  | MIT OR Apache-2.0 |
| `archery` | 1.2.3 | server, client |  | MIT |
| `argon2` | 0.6.0 | server | server | MIT OR Apache-2.0 |
| `arrayvec` | 0.7.9 | server, client |  | MIT OR Apache-2.0 |
| `arref` | 0.1.0 | server, client |  | MIT |
| `askama` | 0.16.1 | client |  | MIT OR Apache-2.0 |
| `askama_derive` | 0.16.1 | client |  | MIT OR Apache-2.0 |
| `askama_macros` | 0.16.1 | client |  | MIT OR Apache-2.0 |
| `askama_parser` | 0.16.1 | client |  | MIT OR Apache-2.0 |
| `asn1-rs` | 0.7.2 | server |  | MIT OR Apache-2.0 |
| `asn1-rs-derive` | 0.6.0 | server |  | MIT OR Apache-2.0 |
| `asn1-rs-impl` | 0.2.0 | server |  | MIT/Apache-2.0 |
| `async-trait` | 0.1.92 | client |  | MIT OR Apache-2.0 |
| `atomic-polyfill` | 1.0.3 | other platforms |  | MIT OR Apache-2.0 |
| `atomic-waker` | 1.1.2 | server |  | Apache-2.0 OR MIT |
| `autocfg` | 1.5.1 | server, client |  | Apache-2.0 OR MIT |
| `aws-lc-rs` | 1.19.0 | client |  | ISC AND (Apache-2.0 OR ISC) |
| `aws-lc-sys` | 0.47.0 | client |  | ISC AND (Apache-2.0 OR ISC) AND Apache-2.0 AND MIT AND BSD-3-Clause AND (Apache-2.0 OR ISC OR MIT) AND (Apache-2.0 OR ISC OR MIT-0) |
| `axum` | 0.8.9 | server | server | MIT |
| `axum-core` | 0.5.6 | server |  | MIT |
| `base16ct` | 1.0.0 | server |  | Apache-2.0 OR MIT |
| `base64` | 0.21.7 | server |  | MIT OR Apache-2.0 |
| `base64` | 0.22.1 | server |  | MIT OR Apache-2.0 |
| `base64` | 0.23.1 | server, client |  | MIT OR Apache-2.0 |
| `base64ct` | 1.8.3 | server |  | Apache-2.0 OR MIT |
| `basic-toml` | 0.1.10 | client |  | MIT OR Apache-2.0 |
| `bit-vec` | 0.9.1 | other platforms |  | Apache-2.0 OR MIT |
| `bitflags` | 2.13.2 | server, client |  | MIT OR Apache-2.0 |
| `blake2` | 0.11.0 | server |  | MIT OR Apache-2.0 |
| `block-buffer` | 0.10.4 | server |  | MIT OR Apache-2.0 |
| `block-buffer` | 0.12.1 | server, client |  | MIT OR Apache-2.0 |
| `block-padding` | 0.4.2 | server |  | MIT OR Apache-2.0 |
| `bs58` | 0.5.1 | other platforms |  | MIT/Apache-2.0 |
| `bumpalo` | 3.20.4 | other platforms |  | MIT OR Apache-2.0 |
| `bytemuck` | 1.25.2 | server, client |  | Zlib OR Apache-2.0 OR MIT |
| `byteorder` | 1.5.1 | server, client |  | Unlicense OR MIT |
| `bytes` | 1.12.2 | server, client | server | MIT |
| `camino` | 1.2.6 | client |  | MIT OR Apache-2.0 |
| `cargo-platform` | 0.3.3 | client |  | MIT OR Apache-2.0 |
| `cargo_metadata` | 0.23.1 | client |  | MIT |
| `cbc` | 0.2.1 | server |  | MIT OR Apache-2.0 |
| `cc` | 1.13.0 | server, client |  | MIT OR Apache-2.0 |
| `cfg-if` | 1.0.5 | server, client |  | MIT OR Apache-2.0 |
| `cfg_aliases` | 0.2.2 | server |  | MIT |
| `chacha20` | 0.10.2 | server |  | MIT OR Apache-2.0 |
| `chacha20poly1305` | 0.11.0 | server | server | Apache-2.0 OR MIT |
| `chrono` | 0.4.45 | other platforms |  | MIT OR Apache-2.0 |
| `ciborium` | 0.2.2 | test | server | Apache-2.0 |
| `ciborium-io` | 0.2.2 | test |  | Apache-2.0 |
| `ciborium-ll` | 0.2.2 | test |  | Apache-2.0 |
| `cipher` | 0.5.2 | server |  | MIT OR Apache-2.0 |
| `clap` | 4.6.10 | server, client | cli, server | MIT OR Apache-2.0 |
| `clap_builder` | 4.6.10 | server, client |  | MIT OR Apache-2.0 |
| `clap_derive` | 4.6.9 | server, client |  | MIT OR Apache-2.0 |
| `clap_lex` | 1.1.2 | server, client |  | MIT OR Apache-2.0 |
| `cmake` | 0.1.58 | client |  | MIT OR Apache-2.0 |
| `cmov` | 0.5.4 | server |  | Apache-2.0 OR MIT |
| `cobs` | 0.3.0 | server, client |  | MIT OR Apache-2.0 |
| `codespan-reporting` | 0.13.1 | client |  | Apache-2.0 |
| `colorchoice` | 1.0.5 | server, client |  | MIT OR Apache-2.0 |
| `combine` | 4.6.9 | other platforms |  | MIT |
| `const-oid` | 0.10.3 | server, client |  | Apache-2.0 OR MIT |
| `cookie` | 0.18.3 | test |  | MIT OR Apache-2.0 |
| `cookie_store` | 0.22.1 | test |  | MIT OR Apache-2.0 |
| `core-foundation` | 0.10.1 | client |  | MIT OR Apache-2.0 |
| `core-foundation-sys` | 0.8.7 | client |  | MIT OR Apache-2.0 |
| `cpubits` | 0.1.1 | server |  | MIT OR Apache-2.0 |
| `cpufeatures` | 0.2.17 | server |  | MIT OR Apache-2.0 |
| `cpufeatures` | 0.3.1 | server, client |  | MIT OR Apache-2.0 |
| `critical-section` | 1.2.0 | other platforms |  | MIT OR Apache-2.0 |
| `crunchy` | 0.2.4 | other platforms |  | MIT |
| `crypto-bigint` | 0.7.11 | server |  | Apache-2.0 OR MIT |
| `crypto-common` | 0.1.7 | server |  | MIT OR Apache-2.0 |
| `crypto-common` | 0.2.2 | server, client |  | MIT OR Apache-2.0 |
| `crypto-glue` | 0.2.3 | server |  | MPL-2.0 |
| `crypto-primes` | 0.7.2 | server |  | Apache-2.0 OR MIT |
| `ctr` | 0.10.1 | server |  | MIT OR Apache-2.0 |
| `cts` | 0.7.0 | server |  | MIT OR Apache-2.0 |
| `ctutils` | 0.4.8 | server |  | Apache-2.0 OR MIT |
| `darling` | 0.20.11 | server, client |  | MIT |
| `darling` | 0.24.1 | server |  | MIT |
| `darling_core` | 0.20.11 | server, client |  | MIT |
| `darling_core` | 0.24.1 | server |  | MIT |
| `darling_macro` | 0.20.11 | server, client |  | MIT |
| `darling_macro` | 0.24.1 | server |  | MIT |
| `data-encoding` | 2.11.1 | server, client | server, sync | MIT |
| `der` | 0.8.3 | server |  | Apache-2.0 OR MIT |
| `der-parser` | 10.0.0 | server |  | MIT OR Apache-2.0 |
| `der_derive` | 0.8.0 | server |  | Apache-2.0 OR MIT |
| `deranged` | 0.5.9 | server |  | MIT OR Apache-2.0 |
| `derive_arbitrary` | 1.5.0 | server, client |  | MIT OR Apache-2.0 |
| `diff` | 0.1.13 | server, client |  | MIT OR Apache-2.0 |
| `digest` | 0.10.7 | server |  | MIT OR Apache-2.0 |
| `digest` | 0.11.3 | server, client |  | MIT OR Apache-2.0 |
| `displaydoc` | 0.2.7 | server, client |  | MIT OR Apache-2.0 |
| `document-features` | 0.2.12 | test |  | MIT OR Apache-2.0 |
| `dunce` | 1.0.5 | client |  | CC0-1.0 OR MIT-0 OR Apache-2.0 |
| `dyn-clone` | 1.0.20 | other platforms |  | MIT OR Apache-2.0 |
| `ecdsa` | 0.17.0 | server |  | Apache-2.0 OR MIT |
| `either` | 1.19.0 | server, client |  | MIT OR Apache-2.0 |
| `elliptic-curve` | 0.14.3 | server |  | Apache-2.0 OR MIT |
| `embedded-io` | 0.4.0 | other platforms |  | MIT OR Apache-2.0 |
| `embedded-io` | 0.6.1 | other platforms |  | MIT OR Apache-2.0 |
| `ensure-cov` | 0.1.0 | server, client |  | MIT OR Apache-2.0 |
| `enum-as-inner` | 0.5.1 | server, client |  | MIT/Apache-2.0 |
| `enum-as-inner` | 0.6.1 | server, client |  | MIT/Apache-2.0 |
| `enum_dispatch` | 0.3.13 | server, client |  | MIT OR Apache-2.0 |
| `equivalent` | 1.0.3 | server, client |  | Apache-2.0 OR MIT |
| `errno` | 0.3.15 | server, client |  | MIT OR Apache-2.0 |
| `fallible-iterator` | 0.3.0 | server, client |  | MIT/Apache-2.0 |
| `fallible-streaming-iterator` | 0.1.9 | server, client |  | MIT/Apache-2.0 |
| `fastbloom` | 0.17.0 | test |  | MIT OR Apache-2.0 |
| `fastrand` | 2.5.0 | server, client |  | Apache-2.0 OR MIT |
| `ff` | 0.14.0 | server |  | MIT/Apache-2.0 |
| `fiat-crypto` | 0.3.0 | other platforms |  | MIT OR Apache-2.0 OR BSD-1-Clause |
| `find-msvc-tools` | 0.1.17 | server, client |  | MIT OR Apache-2.0 |
| `flagset` | 0.4.7 | server |  | Apache-2.0 |
| `fnv` | 1.0.7 | server, client |  | Apache-2.0 / MIT |
| `foldhash` | 0.2.0 | server, client |  | Zlib |
| `form_urlencoded` | 1.2.3 | server, client |  | MIT OR Apache-2.0 |
| `fs-err` | 3.3.2 | client |  | MIT OR Apache-2.0 |
| `fs_extra` | 1.3.0 | client |  | MIT |
| `futures` | 0.3.34 | server |  | MIT OR Apache-2.0 |
| `futures-channel` | 0.3.34 | server |  | MIT OR Apache-2.0 |
| `futures-core` | 0.3.34 | server |  | MIT OR Apache-2.0 |
| `futures-executor` | 0.3.34 | server |  | MIT OR Apache-2.0 |
| `futures-io` | 0.3.34 | server |  | MIT OR Apache-2.0 |
| `futures-macro` | 0.3.34 | server |  | MIT OR Apache-2.0 |
| `futures-sink` | 0.3.34 | server |  | MIT OR Apache-2.0 |
| `futures-task` | 0.3.34 | server |  | MIT OR Apache-2.0 |
| `futures-util` | 0.3.34 | server | server | MIT OR Apache-2.0 |
| `generator` | 0.8.13 | other platforms |  | MIT/Apache-2.0 |
| `generic-array` | 0.14.7 | server |  | MIT |
| `generic-btree` | 0.10.9 | server, client |  | MIT |
| `getrandom` | 0.2.17 | server, client |  | MIT OR Apache-2.0 |
| `getrandom` | 0.3.4 | server |  | MIT OR Apache-2.0 |
| `getrandom` | 0.4.3 | server, client | server, sync | MIT OR Apache-2.0 |
| `ghash` | 0.6.0 | server |  | Apache-2.0 OR MIT |
| `glob` | 0.3.4 | client |  | MIT OR Apache-2.0 |
| `goblin` | 0.8.2 | client |  | MIT |
| `group` | 0.14.0 | server |  | MIT/Apache-2.0 |
| `h2` | 0.4.21 | server |  | MIT |
| `h3` | 0.0.8 | server | server | MIT |
| `h3-quinn` | 0.0.10 | server | server | MIT |
| `half` | 2.7.1 | server |  | MIT OR Apache-2.0 |
| `hash32` | 0.2.1 | server, client |  | MIT OR Apache-2.0 |
| `hash32` | 0.3.1 | server, client |  | MIT OR Apache-2.0 |
| `hashbrown` | 0.12.3 | other platforms |  | MIT OR Apache-2.0 |
| `hashbrown` | 0.16.1 | server, client |  | MIT OR Apache-2.0 |
| `hashbrown` | 0.17.2 | server, client |  | MIT OR Apache-2.0 |
| `hashlink` | 0.12.2 | server, client |  | MIT OR Apache-2.0 |
| `heapless` | 0.7.17 | server, client |  | MIT OR Apache-2.0 |
| `heapless` | 0.8.0 | server, client |  | MIT OR Apache-2.0 |
| `heapless` | 0.9.4 | server, client |  | MIT OR Apache-2.0 |
| `heck` | 0.4.1 | server, client |  | MIT OR Apache-2.0 |
| `heck` | 0.5.0 | server, client |  | MIT OR Apache-2.0 |
| `hex` | 0.4.3 | server | server | MIT OR Apache-2.0 |
| `hkdf` | 0.13.0 | server | server | MIT OR Apache-2.0 |
| `hmac` | 0.13.0 | server | server | MIT OR Apache-2.0 |
| `http` | 1.6.0 | server, client | server | MIT OR Apache-2.0 |
| `http-body` | 1.1.0 | server |  | MIT |
| `http-body-util` | 0.1.5 | server | server | MIT |
| `httparse` | 1.10.1 | server, client |  | MIT OR Apache-2.0 |
| `httpdate` | 1.0.3 | server |  | MIT OR Apache-2.0 |
| `hybrid-array` | 0.4.15 | server, client |  | MIT OR Apache-2.0 |
| `hyper` | 1.13.0 | server | server | MIT |
| `hyper-rustls` | 0.27.10 | test |  | Apache-2.0 OR ISC OR MIT |
| `hyper-util` | 0.1.21 | server | server | MIT |
| `iana-time-zone` | 0.1.65 | other platforms |  | MIT OR Apache-2.0 |
| `iana-time-zone-haiku` | 0.1.2 | other platforms |  | MIT OR Apache-2.0 |
| `icu_collections` | 2.4.0 | server, client |  | Unicode-3.0 |
| `icu_locale_core` | 2.4.0 | server, client |  | Unicode-3.0 |
| `icu_normalizer` | 2.4.0 | server, client |  | Unicode-3.0 |
| `icu_normalizer_data` | 2.4.0 | server, client |  | Unicode-3.0 |
| `icu_properties` | 2.4.0 | server, client |  | Unicode-3.0 |
| `icu_properties_data` | 2.4.0 | server, client |  | Unicode-3.0 |
| `icu_provider` | 2.4.0 | server, client |  | Unicode-3.0 |
| `ident_case` | 1.0.1 | server, client |  | MIT/Apache-2.0 |
| `idna` | 1.1.0 | server, client |  | MIT OR Apache-2.0 |
| `idna_adapter` | 1.2.2 | server, client |  | Apache-2.0 OR MIT |
| `imbl` | 7.0.2 | server, client |  | MPL-2.0+ |
| `imbl-sized-chunks` | 0.2.0 | server, client |  | MPL-2.0+ |
| `indexmap` | 1.9.3 | other platforms |  | Apache-2.0 OR MIT |
| `indexmap` | 2.14.2 | server, client |  | Apache-2.0 OR MIT |
| `inout` | 0.2.6 | server |  | MIT OR Apache-2.0 |
| `ipnet` | 2.12.3 | server | server | MIT OR Apache-2.0 |
| `is_terminal_polyfill` | 1.70.2 | server, client |  | MIT OR Apache-2.0 |
| `itertools` | 0.11.0 | server, client |  | MIT OR Apache-2.0 |
| `itertools` | 0.12.1 | server, client |  | MIT OR Apache-2.0 |
| `itoa` | 1.0.19 | server, client |  | MIT OR Apache-2.0 |
| `jiff` | 0.2.46 | other platforms |  | Unlicense OR MIT |
| `jiff` | 1.1.0 | other platforms |  | Unlicense OR MIT |
| `jiff-core` | 0.1.8 | other platforms |  | Unlicense OR MIT |
| `jiff-core` | 1.1.0 | other platforms |  | Unlicense OR MIT |
| `jiff-static` | 0.2.46 | other platforms |  | Unlicense OR MIT |
| `jiff-static` | 1.1.0 | other platforms |  | Unlicense OR MIT |
| `jiff-tzdb` | 0.1.10 | other platforms |  | Unlicense OR MIT |
| `jiff-tzdb` | 1.0.0 | other platforms |  | Unlicense OR MIT |
| `jiff-tzdb-platform` | 0.1.3 | other platforms |  | Unlicense OR MIT |
| `jiff-tzdb-platform` | 1.0.0 | other platforms |  | Unlicense OR MIT |
| `jni` | 0.22.4 | other platforms |  | MIT OR Apache-2.0 |
| `jni-macros` | 0.22.4 | other platforms |  | MIT OR Apache-2.0 |
| `jni-sys` | 0.4.1 | other platforms |  | MIT OR Apache-2.0 |
| `jni-sys-macros` | 0.4.1 | other platforms |  | MIT OR Apache-2.0 |
| `jobserver` | 0.1.35 | client |  | MIT OR Apache-2.0 |
| `js-sys` | 0.3.107 | other platforms |  | MIT OR Apache-2.0 |
| `kbkdf` | 0.1.0-rc.1 | server |  | MIT OR Apache-2.0 |
| `lazy_static` | 1.5.1 | server |  | MIT OR Apache-2.0 |
| `leb128` | 0.2.7 | server, client |  | MIT OR Apache-2.0 |
| `libc` | 0.2.191 | server, client |  | MIT OR Apache-2.0 |
| `libm` | 0.2.16 | test |  | MIT |
| `libsqlite3-sys` | 0.40.0 | server, client |  | MIT |
| `linux-raw-sys` | 0.12.1 | test |  | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| `litemap` | 0.8.3 | server, client |  | Unicode-3.0 |
| `litrs` | 1.1.0 | test |  | MIT OR Apache-2.0 |
| `lock_api` | 0.4.14 | server, client |  | MIT OR Apache-2.0 |
| `log` | 0.4.35 | server, client |  | MIT OR Apache-2.0 |
| `loom` | 0.7.3 | other platforms |  | MIT |
| `loro` | 1.20.0 | server, client | core | MIT |
| `loro-common` | 1.20.0 | server, client |  | MIT |
| `loro-delta` | 1.20.0 | server, client |  | MIT |
| `loro-internal` | 1.20.0 | server, client |  | MIT |
| `loro-kv-store` | 1.20.0 | server, client |  | MIT |
| `loro-rle` | 1.6.0 | server, client |  | MIT |
| `loro-thunderdome` | 0.6.2 | server, client |  | MIT OR Apache-2.0 |
| `loro_fractional_index` | 1.18.0 | server, client |  | MIT |
| `lru-slab` | 0.1.3 | server |  | MIT OR Apache-2.0 OR Zlib |
| `lz4_flex` | 0.11.7 | server, client |  | MIT |
| `matchers` | 0.2.0 | other platforms |  | MIT |
| `matchit` | 0.8.4 | server |  | MIT AND BSD-3-Clause |
| `md5` | 0.7.0 | server, client |  | Apache-2.0/MIT |
| `md5` | 0.8.1 | server |  | Apache-2.0 OR MIT |
| `memchr` | 2.8.3 | server, client |  | Unlicense OR MIT |
| `mime` | 0.3.18 | server |  | MIT OR Apache-2.0 |
| `minimal-lexical` | 0.2.1 | server, client |  | MIT/Apache-2.0 |
| `mio` | 1.2.5 | server |  | MIT |
| `nom` | 7.1.3 | server, client |  | MIT |
| `nonmax` | 0.5.5 | server, client |  | MIT OR Apache-2.0 |
| `nu-ansi-term` | 0.50.3 | other platforms |  | MIT |
| `num` | 0.4.3 | server, client |  | MIT OR Apache-2.0 |
| `num-bigint` | 0.4.8 | server, client |  | MIT OR Apache-2.0 |
| `num-complex` | 0.4.6 | server, client |  | MIT OR Apache-2.0 |
| `num-conv` | 0.2.2 | server |  | MIT OR Apache-2.0 |
| `num-integer` | 0.1.47 | server, client |  | MIT OR Apache-2.0 |
| `num-iter` | 0.1.46 | server, client |  | MIT OR Apache-2.0 |
| `num-rational` | 0.4.2 | server, client |  | MIT OR Apache-2.0 |
| `num-traits` | 0.2.19 | server, client |  | MIT OR Apache-2.0 |
| `oid-registry` | 0.8.1 | server |  | MIT OR Apache-2.0 |
| `once_cell` | 1.21.4 | server, client |  | MIT OR Apache-2.0 |
| `once_cell_polyfill` | 1.70.2 | other platforms |  | MIT OR Apache-2.0 |
| `openssl-probe` | 0.2.2 | test |  | MIT OR Apache-2.0 |
| `openssl-src` | 300.6.1+3.6.3 | server |  | MIT/Apache-2.0 |
| `openssl-sys` | 0.9.118 | server |  | MIT |
| `p256` | 0.14.0 | server | server | Apache-2.0 OR MIT |
| `p384` | 0.14.0 | server |  | Apache-2.0 OR MIT |
| `p521` | 0.14.0 | server |  | Apache-2.0 OR MIT |
| `parking_lot` | 0.12.5 | server, client |  | MIT OR Apache-2.0 |
| `parking_lot_core` | 0.9.12 | server, client |  | MIT OR Apache-2.0 |
| `password-hash` | 0.6.1 | server |  | MIT OR Apache-2.0 |
| `pbkdf2` | 0.13.0 | server |  | MIT OR Apache-2.0 |
| `pem` | 4.0.0 | server |  | MIT |
| `pem-rfc7468` | 1.0.0 | server |  | Apache-2.0 OR MIT |
| `percent-encoding` | 2.3.2 | server, client |  | MIT OR Apache-2.0 |
| `phc` | 0.6.1 | server |  | Apache-2.0 OR MIT |
| `pin-project-lite` | 0.2.19 | server, client |  | Apache-2.0 OR MIT |
| `pkcs1` | 0.8.0 | server |  | Apache-2.0 OR MIT |
| `pkcs5` | 0.8.1 | server |  | Apache-2.0 OR MIT |
| `pkcs8` | 0.11.0 | server |  | Apache-2.0 OR MIT |
| `pkg-config` | 0.3.34 | server, client |  | MIT OR Apache-2.0 |
| `plain` | 0.2.3 | client |  | MIT/Apache-2.0 |
| `poly1305` | 0.9.1 | server |  | Apache-2.0 OR MIT |
| `polyval` | 0.7.3 | server |  | Apache-2.0 OR MIT |
| `portable-atomic` | 1.15.0 | test |  | Apache-2.0 OR MIT |
| `portable-atomic-util` | 0.2.8 | other platforms |  | Apache-2.0 OR MIT |
| `postcard` | 1.2.0 | server, client |  | MIT OR Apache-2.0 |
| `potential_utf` | 0.1.6 | server, client |  | Unicode-3.0 |
| `powerfmt` | 0.2.1 | server |  | MIT OR Apache-2.0 |
| `ppv-lite86` | 0.2.21 | server, client |  | MIT OR Apache-2.0 |
| `pretty_assertions` | 1.4.1 | server, client |  | MIT OR Apache-2.0 |
| `primefield` | 0.14.0 | server |  | Apache-2.0 OR MIT |
| `primeorder` | 0.14.0 | server |  | Apache-2.0 OR MIT |
| `proc-macro2` | 1.0.107 | server, client |  | MIT OR Apache-2.0 |
| `psl-types` | 2.0.11 | test |  | MIT/Apache-2.0 |
| `publicsuffix` | 2.3.0 | test |  | MIT/Apache-2.0 |
| `pulldown-cmark` | 0.13.6 | server, client | core | MIT |
| `qrcode` | 0.15.0 | server | server | MIT OR Apache-2.0 |
| `quick_cache` | 0.6.24 | server, client |  | MIT |
| `quinn` | 0.11.12 | server | server | MIT OR Apache-2.0 |
| `quinn-proto` | 0.11.19 | server |  | MIT OR Apache-2.0 |
| `quinn-udp` | 0.5.16 | server |  | MIT OR Apache-2.0 |
| `quote` | 1.0.47 | server, client |  | MIT OR Apache-2.0 |
| `r-efi` | 5.3.0 | other platforms |  | MIT OR Apache-2.0 OR LGPL-2.1-or-later |
| `r-efi` | 6.0.0 | other platforms |  | MIT OR Apache-2.0 OR LGPL-2.1-or-later |
| `rand` | 0.10.4 | server |  | MIT OR Apache-2.0 |
| `rand` | 0.8.8 | server, client |  | MIT OR Apache-2.0 |
| `rand` | 0.9.5 | server | bench, core | MIT OR Apache-2.0 |
| `rand_chacha` | 0.10.0 | server |  | MIT OR Apache-2.0 |
| `rand_chacha` | 0.3.1 | server, client |  | MIT OR Apache-2.0 |
| `rand_chacha` | 0.9.0 | server |  | MIT OR Apache-2.0 |
| `rand_core` | 0.10.1 | server |  | MIT OR Apache-2.0 |
| `rand_core` | 0.6.4 | server, client |  | MIT OR Apache-2.0 |
| `rand_core` | 0.9.5 | server, client |  | MIT OR Apache-2.0 |
| `rand_pcg` | 0.10.3 | server |  | MIT OR Apache-2.0 |
| `rand_xoshiro` | 0.7.0 | server, client |  | MIT OR Apache-2.0 |
| `rcgen` | 0.14.11 | server | server | MIT OR Apache-2.0 |
| `redox_syscall` | 0.5.18 | other platforms |  | MIT |
| `ref-cast` | 1.0.27 | other platforms |  | MIT OR Apache-2.0 |
| `ref-cast-impl` | 1.0.27 | other platforms |  | MIT OR Apache-2.0 |
| `regex-automata` | 0.4.19 | other platforms |  | MIT OR Apache-2.0 |
| `regex-syntax` | 0.8.12 | other platforms |  | MIT OR Apache-2.0 |
| `reqwest` | 0.13.5 | test | server, sync | MIT OR Apache-2.0 |
| `rfc6979` | 0.6.0 | server |  | Apache-2.0 OR MIT |
| `ring` | 0.17.14 | server |  | Apache-2.0 AND ISC |
| `rsa` | 0.10.0 | server |  | MIT OR Apache-2.0 |
| `rsqlite-vfs` | 0.2.0 | other platforms |  | MIT |
| `rusqlite` | 0.43.0 | server, client | core, server | MIT |
| `rustc-hash` | 2.1.3 | server, client |  | Apache-2.0 OR MIT |
| `rustc_version` | 0.4.1 | server, client |  | MIT OR Apache-2.0 |
| `rusticata-macros` | 4.1.0 | server |  | MIT/Apache-2.0 |
| `rustix` | 1.1.6 | client |  | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| `rustls` | 0.23.48 | server, client | server, sync | Apache-2.0 OR ISC OR MIT |
| `rustls-native-certs` | 0.8.5 | test |  | Apache-2.0 OR ISC OR MIT |
| `rustls-pemfile` | 2.2.0 | server | server | Apache-2.0 OR ISC OR MIT |
| `rustls-pki-types` | 1.16.0 | server, client |  | MIT OR Apache-2.0 |
| `rustls-platform-verifier` | 0.7.1 | test |  | MIT OR Apache-2.0 |
| `rustls-platform-verifier-android` | 0.2.0 | other platforms |  | MIT OR Apache-2.0 |
| `rustls-webpki` | 0.103.17 | server, client |  | ISC |
| `rustversion` | 1.0.23 | other platforms |  | MIT OR Apache-2.0 |
| `ryu` | 1.0.23 | server |  | Apache-2.0 OR BSL-1.0 |
| `safe_arch` | 0.7.4 | server, client |  | Zlib OR Apache-2.0 OR MIT |
| `salsa20` | 0.11.0 | server |  | MIT OR Apache-2.0 |
| `same-file` | 1.0.6 | other platforms |  | Unlicense/MIT |
| `schannel` | 0.1.30 | other platforms |  | MIT |
| `schemars` | 0.9.0 | other platforms |  | MIT |
| `schemars` | 1.2.3 | other platforms |  | MIT |
| `scoped-tls` | 1.0.1 | other platforms |  | MIT/Apache-2.0 |
| `scopeguard` | 1.2.0 | server, client |  | MIT OR Apache-2.0 |
| `scroll` | 0.12.0 | client |  | MIT |
| `scroll_derive` | 0.12.1 | client |  | MIT |
| `scrypt` | 0.12.0 | server |  | MIT OR Apache-2.0 |
| `sec1` | 0.8.1 | server |  | Apache-2.0 OR MIT |
| `security-framework` | 3.7.0 | client | sync | MIT OR Apache-2.0 |
| `security-framework-sys` | 2.17.0 | client |  | MIT OR Apache-2.0 |
| `semver` | 1.0.28 | server, client |  | MIT OR Apache-2.0 |
| `serde` | 1.0.229 | server, client | server, sync | MIT OR Apache-2.0 |
| `serde_cbor_2` | 0.13.0 | server |  | MIT OR Apache-2.0 |
| `serde_columnar` | 0.3.14 | server, client |  | MIT OR Apache-2.0 |
| `serde_columnar_derive` | 0.3.7 | server, client |  | MIT OR Apache-2.0 |
| `serde_core` | 1.0.229 | server, client |  | MIT OR Apache-2.0 |
| `serde_derive` | 1.0.229 | server, client |  | MIT OR Apache-2.0 |
| `serde_json` | 1.0.154 | server, client | cli, core, ffi, mcp, server, sync | MIT OR Apache-2.0 |
| `serde_path_to_error` | 0.1.20 | server |  | MIT OR Apache-2.0 |
| `serde_spanned` | 1.1.3 | server, client |  | MIT OR Apache-2.0 |
| `serde_urlencoded` | 0.7.1 | server |  | MIT/Apache-2.0 |
| `serde_with` | 3.25.0 | server |  | MIT OR Apache-2.0 |
| `serde_with_macros` | 3.25.0 | server |  | MIT OR Apache-2.0 |
| `serdect` | 0.4.3 | other platforms |  | Apache-2.0 OR MIT |
| `sha1` | 0.10.7 | server |  | MIT OR Apache-2.0 |
| `sha1` | 0.11.0 | server | server | MIT OR Apache-2.0 |
| `sha2` | 0.11.3 | server, client | core, server, sync | MIT OR Apache-2.0 |
| `sharded-slab` | 0.1.7 | other platforms |  | MIT |
| `shlex` | 2.0.1 | server, client |  | MIT OR Apache-2.0 |
| `signal-hook-registry` | 1.4.9 | server |  | MIT OR Apache-2.0 |
| `signature` | 3.0.0 | server |  | Apache-2.0 OR MIT |
| `simd_cesu8` | 1.2.0 | other platforms |  | Apache-2.0 OR MIT |
| `simdutf8` | 0.1.5 | other platforms |  | MIT OR Apache-2.0 |
| `siphasher` | 1.0.4 | client |  | MIT OR Apache-2.0 |
| `slab` | 0.4.12 | server |  | MIT |
| `smallvec` | 1.16.6 | server, client |  | MIT OR Apache-2.0 |
| `smawk` | 0.3.3 | client |  | MIT |
| `socket2` | 0.6.5 | server |  | MIT OR Apache-2.0 |
| `spin` | 0.9.9 | other platforms |  | MIT |
| `spki` | 0.8.1 | server |  | Apache-2.0 OR MIT |
| `sqlcipher-src` | 420.0.0+sqlcipher-4.20.0-sqlite-3.54.1-libtomcrypt-1.18.2 | server |  | MIT AND BSD-3-Clause AND blessing AND WTFPL |
| `sqlite-wasm-rs` | 0.6.3 | other platforms |  | MIT |
| `stable_deref_trait` | 1.2.1 | server, client |  | MIT OR Apache-2.0 |
| `static_assertions` | 1.1.0 | client |  | MIT OR Apache-2.0 |
| `strsim` | 0.11.1 | server, client |  | MIT |
| `subtle` | 2.6.1 | server, client | server | BSD-3-Clause |
| `syn` | 1.0.109 | server, client |  | MIT OR Apache-2.0 |
| `syn` | 2.0.119 | server, client |  | MIT OR Apache-2.0 |
| `syn` | 3.0.10 | server, client |  | MIT OR Apache-2.0 |
| `sync_wrapper` | 1.0.3 | server |  | Apache-2.0 |
| `synstructure` | 0.13.2 | server |  | MIT |
| `synstructure` | 0.14.0 | server, client |  | MIT |
| `target-lexicon` | 0.13.6 | client |  | Apache-2.0 WITH LLVM-exception |
| `tempfile` | 3.27.0 | client | cli, core, ffi, mcp, server, sync | MIT OR Apache-2.0 |
| `termcolor` | 1.4.1 | client |  | Unlicense OR MIT |
| `textwrap` | 0.16.4 | client |  | MIT |
| `thiserror` | 1.0.69 | server, client |  | MIT OR Apache-2.0 |
| `thiserror` | 2.0.21 | server, client | core, ffi, server, sync | MIT OR Apache-2.0 |
| `thiserror-impl` | 1.0.69 | server, client |  | MIT OR Apache-2.0 |
| `thiserror-impl` | 2.0.21 | server, client |  | MIT OR Apache-2.0 |
| `thread_local` | 1.1.10 | server, client |  | MIT OR Apache-2.0 |
| `time` | 0.3.55 | server | server | MIT OR Apache-2.0 |
| `time-core` | 0.1.9 | server |  | MIT OR Apache-2.0 |
| `time-macros` | 0.2.32 | server |  | MIT OR Apache-2.0 |
| `tinystr` | 0.8.5 | server, client |  | Unicode-3.0 |
| `tinyvec` | 1.13.3 | server |  | Zlib OR Apache-2.0 OR MIT |
| `tls_codec` | 0.4.2 | other platforms |  | Apache-2.0 OR MIT |
| `tls_codec_derive` | 0.4.2 | other platforms |  | Apache-2.0 OR MIT |
| `tokio` | 1.54.1 | server | server, sync | MIT |
| `tokio-macros` | 2.7.2 | server |  | MIT |
| `tokio-rustls` | 0.26.6 | server | server | MIT OR Apache-2.0 |
| `tokio-tungstenite` | 0.29.0 | server |  | MIT |
| `tokio-tungstenite` | 0.30.0 | test | server | MIT |
| `tokio-util` | 0.7.20 | server |  | MIT |
| `toml` | 1.2.3+spec-1.1.0 | server, client | server | MIT OR Apache-2.0 |
| `toml_datetime` | 1.1.3+spec-1.1.0 | server, client |  | MIT OR Apache-2.0 |
| `toml_parser` | 1.1.7+spec-1.1.0 | server, client |  | MIT OR Apache-2.0 |
| `toml_writer` | 1.2.0+spec-1.1.0 | server, client |  | MIT OR Apache-2.0 |
| `tower` | 0.5.3 | server | server | MIT |
| `tower-http` | 0.6.11 | test |  | MIT |
| `tower-http` | 0.7.1 | server | server | MIT |
| `tower-layer` | 0.3.3 | server |  | MIT |
| `tower-service` | 0.3.3 | server |  | MIT |
| `tracing` | 0.1.44 | server, client |  | MIT |
| `tracing-attributes` | 0.1.31 | server, client |  | MIT |
| `tracing-core` | 0.1.36 | server, client |  | MIT |
| `tracing-log` | 0.2.0 | other platforms |  | MIT |
| `tracing-subscriber` | 0.3.23 | other platforms |  | MIT |
| `try-lock` | 0.2.5 | test |  | MIT |
| `tungstenite` | 0.29.0 | server |  | MIT OR Apache-2.0 |
| `tungstenite` | 0.30.0 | test |  | MIT OR Apache-2.0 |
| `twox-hash` | 2.1.5 | server, client |  | MIT |
| `typenum` | 1.20.1 | server, client |  | MIT OR Apache-2.0 |
| `unicase` | 2.10.0 | server, client |  | MIT OR Apache-2.0 |
| `unicode-ident` | 1.0.27 | server, client |  | (MIT OR Apache-2.0) AND Unicode-3.0 |
| `unicode-width` | 0.2.3 | client |  | MIT OR Apache-2.0 |
| `uniffi` | 0.33.0 | client | ffi | MPL-2.0 |
| `uniffi_bindgen` | 0.33.0 | client |  | MPL-2.0 |
| `uniffi_core` | 0.33.0 | client |  | MPL-2.0 |
| `uniffi_internal_macros` | 0.33.0 | client |  | MPL-2.0 |
| `uniffi_macros` | 0.33.0 | client |  | MPL-2.0 |
| `uniffi_meta` | 0.33.0 | client |  | MPL-2.0 |
| `uniffi_parse_rs` | 0.33.0 | client |  | MPL-2.0 |
| `uniffi_pipeline` | 0.33.0 | client |  | MPL-2.0 |
| `uniffi_udl` | 0.33.0 | client |  | MPL-2.0 |
| `universal-hash` | 0.6.1 | server |  | MIT OR Apache-2.0 |
| `untrusted` | 0.9.0 | server, client |  | ISC |
| `ureq` | 3.6.0 | client | sync | MIT OR Apache-2.0 |
| `ureq-proto` | 0.7.2 | client |  | MIT OR Apache-2.0 |
| `url` | 2.5.9 | server, client | server, sync | MIT OR Apache-2.0 |
| `utf8-zero` | 0.8.1 | client |  | MIT OR Apache-2.0 |
| `utf8_iter` | 1.1.0 | server, client |  | Apache-2.0 OR MIT |
| `utf8parse` | 0.2.2 | server, client |  | Apache-2.0 OR MIT |
| `utf_types` | 1.0.0 | server, client |  | Apache-2.0 OR MIT |
| `uuid` | 1.29.3 | server, client | core, server, sync | Apache-2.0 OR MIT |
| `valuable` | 0.1.1 | other platforms |  | MIT |
| `vcpkg` | 0.2.15 | server, client |  | MIT/Apache-2.0 |
| `version_check` | 0.9.5 | server, client |  | MIT/Apache-2.0 |
| `walkdir` | 2.5.1 | other platforms |  | Unlicense/MIT |
| `want` | 0.3.2 | test |  | MIT |
| `wasi` | 0.11.1+wasi-snapshot-preview1 | other platforms |  | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| `wasip2` | 1.0.4+wasi-0.2.12 | other platforms |  | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| `wasm-bindgen` | 0.2.130 | other platforms |  | MIT OR Apache-2.0 |
| `wasm-bindgen-futures` | 0.4.80 | other platforms |  | MIT OR Apache-2.0 |
| `wasm-bindgen-macro` | 0.2.130 | other platforms |  | MIT OR Apache-2.0 |
| `wasm-bindgen-macro-support` | 0.2.130 | other platforms |  | MIT OR Apache-2.0 |
| `wasm-bindgen-shared` | 0.2.130 | other platforms |  | MIT OR Apache-2.0 |
| `web-sys` | 0.3.107 | other platforms |  | MIT OR Apache-2.0 |
| `web-time` | 1.1.0 | other platforms |  | MIT OR Apache-2.0 |
| `webauthn-attestation-ca` | 0.6.2 | server |  | MPL-2.0 |
| `webauthn-rs` | 0.6.2 | server | server | MPL-2.0 |
| `webauthn-rs-core` | 0.6.2 | server |  | MPL-2.0 |
| `webauthn-rs-proto` | 0.6.2 | server |  | MPL-2.0 |
| `webpki-root-certs` | 1.0.12 | other platforms |  | CDLA-Permissive-2.0 |
| `webpki-roots` | 0.26.11 | test |  | CDLA-Permissive-2.0 |
| `webpki-roots` | 1.0.12 | client |  | CDLA-Permissive-2.0 |
| `weedle2` | 5.0.0 | client |  | MIT |
| `wide` | 0.7.33 | server, client |  | Zlib OR Apache-2.0 OR MIT |
| `winapi-util` | 0.1.11 | other platforms |  | Unlicense OR MIT |
| `windows-core` | 0.100.0 | other platforms |  | MIT OR Apache-2.0 |
| `windows-core` | 0.62.2 | other platforms |  | MIT OR Apache-2.0 |
| `windows-implement` | 0.100.0 | other platforms |  | MIT OR Apache-2.0 |
| `windows-implement` | 0.60.2 | other platforms |  | MIT OR Apache-2.0 |
| `windows-interface` | 0.100.0 | other platforms |  | MIT OR Apache-2.0 |
| `windows-interface` | 0.59.3 | other platforms |  | MIT OR Apache-2.0 |
| `windows-link` | 0.100.0 | other platforms |  | MIT OR Apache-2.0 |
| `windows-link` | 0.2.1 | other platforms |  | MIT OR Apache-2.0 |
| `windows-result` | 0.100.0 | other platforms |  | MIT OR Apache-2.0 |
| `windows-result` | 0.4.1 | other platforms |  | MIT OR Apache-2.0 |
| `windows-strings` | 0.100.0 | other platforms |  | MIT OR Apache-2.0 |
| `windows-strings` | 0.5.1 | other platforms |  | MIT OR Apache-2.0 |
| `windows-sys` | 0.52.0 | other platforms |  | MIT OR Apache-2.0 |
| `windows-sys` | 0.61.2 | other platforms |  | MIT OR Apache-2.0 |
| `windows-targets` | 0.52.6 | other platforms |  | MIT OR Apache-2.0 |
| `windows_aarch64_gnullvm` | 0.52.6 | other platforms |  | MIT OR Apache-2.0 |
| `windows_aarch64_msvc` | 0.52.6 | other platforms |  | MIT OR Apache-2.0 |
| `windows_i686_gnu` | 0.52.6 | other platforms |  | MIT OR Apache-2.0 |
| `windows_i686_gnullvm` | 0.52.6 | other platforms |  | MIT OR Apache-2.0 |
| `windows_i686_msvc` | 0.52.6 | other platforms |  | MIT OR Apache-2.0 |
| `windows_x86_64_gnu` | 0.52.6 | other platforms |  | MIT OR Apache-2.0 |
| `windows_x86_64_gnullvm` | 0.52.6 | other platforms |  | MIT OR Apache-2.0 |
| `windows_x86_64_msvc` | 0.52.6 | other platforms |  | MIT OR Apache-2.0 |
| `winnow` | 1.0.5 | server, client |  | MIT |
| `wit-bindgen` | 0.57.1 | other platforms |  | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| `wnaf` | 0.14.1 | server |  | Apache-2.0 OR MIT |
| `writeable` | 0.6.4 | server, client |  | Unicode-3.0 |
| `x509-cert` | 0.3.1 | server |  | Apache-2.0 OR MIT |
| `x509-parser` | 0.18.1 | server |  | MIT OR Apache-2.0 |
| `xxhash-rust` | 0.8.21 | server, client |  | BSL-1.0 |
| `yansi` | 1.0.1 | server, client |  | MIT OR Apache-2.0 |
| `yasna` | 0.6.0 | server |  | MIT OR Apache-2.0 |
| `yoke` | 0.8.4 | server, client |  | Unicode-3.0 |
| `yoke-derive` | 0.8.4 | server, client |  | Unicode-3.0 |
| `zerocopy` | 0.8.66 | server, client |  | BSD-2-Clause OR Apache-2.0 OR MIT |
| `zerocopy-derive` | 0.8.66 | server |  | BSD-2-Clause OR Apache-2.0 OR MIT |
| `zerofrom` | 0.1.8 | server, client |  | Unicode-3.0 |
| `zerofrom-derive` | 0.1.8 | server, client |  | Unicode-3.0 |
| `zeroize` | 1.9.2 | server, client |  | Apache-2.0 OR MIT |
| `zeroize_derive` | 1.5.0 | other platforms |  | Apache-2.0 OR MIT |
| `zerotrie` | 0.2.5 | server, client |  | Unicode-3.0 |
| `zerovec` | 0.11.9 | server, client |  | Unicode-3.0 |
| `zerovec-derive` | 0.11.7 | server, client |  | Unicode-3.0 |
| `zmij` | 1.0.23 | server, client |  | MIT |

## Web client

The web client (`web/app`, ADR-034) is in the image of the server as files.
`scripts/deps.py check` does not look for newer versions or vulnerabilities of this section yet.

`web/app/package-lock.json` has 101 npm packages. The build puts the packages with the use web client into the files of the client, with the packages that they need.

| npm package | Version | Used by |
|---|---|---|
| `@codemirror/commands` | 6.11.2 | web client |
| `@codemirror/state` | 6.7.6 | web client |
| `@codemirror/view` | 6.44.2 | web client |
| `@sveltejs/vite-plugin-svelte` | 6.2.4 | build |
| `playwright` | 1.65.2 | test |
| `svelte` | 5.60.2 | web client |
| `vite` | 7.3.8 | build |

`web/app/core/Cargo.lock` has 263 crates. These are not in `Cargo.lock` of the repository with the same version:

| Crate | Version | Used by |
|---|---|---|
| `ahash` | 0.8.16 | web client |
| `console_error_panic_hook` | 0.1.7 | web client |
| `memchr` | 2.8.4 | web client |
| `rustc-hash` | 2.1.4 | web client |
| `sqlite-wasm-vfs` | 0.3.0 | web client |

## See also

- [server.md](server.md)
- [principles.md](principles.md)
