import { HostApi } from "module_types/HostApi";
import { EntityReadOnlyExpression } from "module_types/dataExpression/Entity";
import { EcocideTextures } from "./textures";

// ─── Resource bar (always visible) ─────────────────────────────────────────

// One catalog entry per resource type. Every resource the game tracks lives
// here; the bar renders one row each. Building points are a resource like
// any other: held on the MCV entity as numberMap.buildingPoints (0 while it
// can march, DEPLOY_BUILDING_POINTS from deployment on) — future resources
// (harvested ore, ...) join this catalog with their own entity/map key.
type ResourceRow = {
  /** Node-id suffix; the value field is "ecocide-res-<id>". */
  id: string;
  /** Row label rendered before the value. */
  label: string;
  /** Key of the resource amount on the carrier entity's number map. */
  mapKey: string;
};

// Fixed geometry: the title strip (20 px) plus one row per resource.
const TITLE_HEIGHT = 20;
const ROW_HEIGHT = 24;

// The catalog: one row per tracked resource amount. Building Points is the
// held budget; Upkeep is the SUM of every standing order's upkeep (the
// MCV carries both keys). AVAILABLE is NOT a row — it is computed
// (buildingPoints - upkeep) by the conditions/UI contract and never stored
// or bound here (the fields bind stored values only).
const RESOURCE_ROWS: ResourceRow[] = [
  { id: "building-points", label: "Building Points", mapKey: "buildingPoints" },
  { id: "upkeep", label: "Upkeep", mapKey: "upkeep" },
];

// Builds the resource bar: a fixed, always-visible window listing EVERY
// resource type with its current amount. Each value is a bound field over
// the carrier entity's number map — the engine re-resolves the binding every
// tick, so the bar reacts to grants and spends without any view rewiring.
// The host sits below the Command Panel (top-right, outside the map crop), so
// the map viewport goldens stay untouched.
export const createResourceViewModule = (
  hostApi: HostApi,
  deps: {
    /** The carrier entity: the MCV holds the resource amounts. */
    mcv: EntityReadOnlyExpression;
    textures: EcocideTextures;
  },
): void => {
  const { number } = hostApi.runtime;
  const { mcv, textures } = deps;

  hostApi.ui.window("ecocide-resource-host", {
    // The same title banner strip the command panel uses (consistency).
    title: { name: "Resources", background: { animation: textures.titleStrip, fill: { width: "stretch", height: "stretch" } } },
    panel: {
      width: number.of(250),
      height: number.of(TITLE_HEIGHT + RESOURCE_ROWS.length * ROW_HEIGHT),
      x: number.of(740), y: number.of(200),
      layout: "column",
      background: { animation: textures.borderTex, fill: { width: "stretch", height: "stretch", keepAspectRatio: false } },
    },
  }, RESOURCE_ROWS.map((row) =>
    hostApi.ui.panel("ecocide-res-" + row.id + "-row", { panel: { layout: "row" } }, [
      hostApi.ui.text("ecocide-res-" + row.id + "-label", row.label + ": "),
      hostApi.ui.field("ecocide-res-" + row.id, { entity: mcv, map: "number", name: row.mapKey, fallback: "0" }),
    ])));
};