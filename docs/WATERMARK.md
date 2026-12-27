# The mark in exported machines

Every model Vehicle Studio exports (plain `.glb`, game packs with and without textures) carries two marks, so a website can tell where it was made. They hold nothing about the user, their PC or the project, only "made with Vehicle Studio".

1. **A tag** in the file: `asset.extras.mark` is `"vs1"`. Any glTF reader can see it. Saving the model in another program usually drops it.
2. **A pattern in the shape.** The last bit of every vertex coordinate follows a rule. Points move by less than a thousandth of a millimetre. In other models about half of these bits follow the rule by chance; in ours all do.

## Checking a file

`tools/check-watermark.mjs` is one file without dependencies, for a web page or for a server with Node 18 or newer:

```js
import { checkWatermark } from "./check-watermark.mjs";

const result = await checkWatermark(await file.arrayBuffer()); // a pack (.zip) or a .glb
if (result.madeWithVehicleStudio) {
  // show the badge
}
```

`result.models` lists each model in the file with `tag`, `pattern` and the counts behind it. A damaged file throws an error, so catch it. To try it by hand: `node tools/check-watermark.mjs my_pack.zip`.

## What it can and can't do

- The pattern stays when somebody renames things, repaints, deletes parts, mirrors the model, swaps its axes, or puts its parts into a larger model.
- It is lost when the points themselves change: scaling or moving the shape for good, simplifying it, or compressing it (Draco, meshopt, whole-number coordinates).
- Models exported before version 0.1.37 don't have it.
- It is a label, not a proof. This code is public, so somebody who wants to can remove the mark or put it on a model of their own. Don't let anything important depend on it alone.
