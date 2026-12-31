// Removes the compiled output folder (../Ecocide) before a rebuild.
// Static files there (assets, manifest.json) are tracked by git, so they
// are restored from the repo; index.js is re-emitted by tsc.
import { rmSync } from "node:fs";

rmSync(new URL("../Ecocide", import.meta.url), { recursive: true, force: true });
console.log("cleaned Modules/Ecocide");