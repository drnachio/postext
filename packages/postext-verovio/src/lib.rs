//! [Verovio](https://www.verovio.org) as a WebAssembly module without C++
//! exceptions, for the interpreter of the `postext` crate. See the README
//! for its source and its license.
#![no_std]

/// The module, compressed with Brotli.
pub static MODULE: &[u8] = include_bytes!("verovio.wasm.br");
