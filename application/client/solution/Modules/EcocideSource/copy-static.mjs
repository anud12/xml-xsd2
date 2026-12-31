// Copies the static module files (manifest.json, assets/) from ./res into
// the compiled output folder (../Ecocide), completing the rebuild started
// by clean.mjs. Run after tsc emits index.js.
import { cpSync } from "node:fs";

const SRC = new URL("./res/", import.meta.url);
const DEST = new URL("../Ecocide/", import.meta.url);

cpSync(SRC, DEST, { recursive: true });
console.log("copied res/ -> Modules/Ecocide");