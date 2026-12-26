# postext-verovio

The music engraver that the [`postext`](https://crates.io/crates/postext) crate runs in its process, with its feature `music`.

`src/verovio.wasm.br` is [Verovio](https://www.verovio.org) 6.4.1, by the RISM Digital Center and its contributors, with its Humdrum reader.
It is the WebAssembly module of the [`verovio`](https://www.npmjs.com/package/verovio) package of npm without its C++ exceptions,
compressed with Brotli. Its source is at <https://github.com/rism-digital/verovio> under the tag `version-6.4.1`.

Verovio is free software under the GNU Lesser General Public License, version 3. Its text is in `COPYING.LESSER`, and the General Public
License that it refers to in `COPYING`. `postext::music::Engraver::with_module` runs another build of the module.

In the [repository of Postext](https://github.com/drnachio/postext) this command writes the file again from the version of the package
installed. It needs `wasm-opt`, of Binaryen:

```sh
node rust/scripts/build-verovio.mjs
```
