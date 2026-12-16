::::page{template="plaque-sheet" id="plaque-sheet" label="Plate I" series="Herbarium Archive"}

# Crisp Corners Across Growing Frames

:::frame{slot="summary"}
## Compact Summary

One 160 × 160 px bitmap backs every frame on this sheet. Because `fit: 'slice'` locks all four 15 pt corner medallions at their exact inset size, this shallow banner keeps square, unstretched corners.
:::

:::frame{slot="notes"}
## Extended Field Description

When an editor adds a full paragraph—or translates the caption into a longer language—the frame expands vertically to fit its copy. Standard scaling would stretch the corner flourishes vertically into tall ovals. Nine-slice rendering splits the artwork into nine patches: the four corners stay locked at 15 × 15 pt, the top and bottom borders stretch horizontally only, the left and right rules stretch vertically only, and the parchment centre fills the interior cleanly.

In PDF export, the bitmap is embedded once as a single image XObject and clipped across all nine destination patches, so file size stays minimal regardless of how many frames share the same asset.
:::

:::frame{slot="checklist"}
## Repeating Border Mode

Setting `edges: 'repeat'` tiles the side strips cleanly instead of stretching them—ideal for stitched, beaded or patterned decorative frames.
:::

::::

::::page{template="guarded-sheet" id="guarded-sheet" label="Plate II" series="Herbarium Archive"}

# Guarding a Moving Illustration Against the Footer

:::frame{slot="entry"}
## Specimen Notes · *Laurus nobilis*

Collected along sheltered coastal limestone slopes at 240 m elevation. Glossy lanceolate leaves, 6–10 cm long, strongly aromatic when crushed; small umbels of pale yellow-green flowers appear in early spring and mature into dark ovoid drupes by autumn.

The botanical stamp directly below this frame is anchored to `#entry` (`edge: 'below'`) and declares `avoidOverlapWith: ['footer-band']`. As long as the text keeps enough clearance above the bottom margin, the page builds with zero warnings. If a later translation or editorial addition lengthens this box enough to push the stamp onto the navy footer bar, Postext immediately raises `decorationPairOverlap` reporting the exact overlap area and the minimum upward shift required in millimetres and points.
:::

:::frame{slot="caption"}
**Overlap guard active**

`specimen-stamp` watches `footer-band` in final sheet coordinates across Canvas, PDF, CLI preflight and the Sandbox Checks panel.
:::

::::
