# Two editable graphics before fitting and control changes

These are the actual [retained capture](../../results/idml-alternatives-retained.json)
archives for #2595 and #2600. `original` is the 1.x native host
and `rust` is the native session before the video overlay work.
Both WASM hosts produce their corresponding native bytes.

- `named` holds an uncut bitmap with alternate text.
- `poster` holds a cropped bitmap used for a video. Compare the
  controls in the original with the earlier native omission.
- `embed` keeps the PNG inside the IDML archive.
- `link` refers to `Links/lamp.png`. For manual inspection copy the
  [fixture](../../../../packages/postext-idml/corpus/pictures/lamp.png)
  there alongside the package.

The checks compare the eight digests to the captured archives and
resolve the linked image in memory. Keep these files immutable.
The [reproduction procedure](../../BENCHMARKS.md#idml-picture-descriptions-before-2592)
uses fresh output paths.
