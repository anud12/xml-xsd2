import { HostApi } from "module_types/HostApi";
import { EntityReadOnlyExpression } from "module_types/dataExpression/Entity";
import { FilterLambda } from "module_types/EntityFilter";
import { LOGISTIC_RANGE, MAP_GROUP_ID, MCV_ID, SPEED, WORLD } from "../../constants";

export type McvModule = {
  mcv: EntityReadOnlyExpression;
  /** `isMovable > 0` predicate: the movement gate (a yard fails it). */
  isMovable: FilterLambda;
};

export type MapModule = {
  map: EntityReadOnlyExpression;
};

// ─── Entities ──────────────────────────────────────────────────────────────

// Declares the MCV entity: x/y are WORLD-UNIT positions (raw i64 integer
// units on the 10M world (1 unit = 1/1000 of a declared px of the old
// scale) — decision 21), `selected` drives the detail view's
// filter, `name` is rendered in the detail window. `isMovable` is the
// mobility tag: 1 while the MCV can march, 0 once deployed into a
// Construction Yard (deploying is irreversible).
export const createMcvModule = (hostApi: HostApi): McvModule => {
  const { number, string, condition } = hostApi.runtime;

  // The MCV: x/y are world-unit positions (the spawn (0,0) — the world
  // rectangle's corner), `selected` drives the detail view's filter, and
  // `name` is rendered in the detail window. movementSpeed mirrors the
  // march rate knob (SPEED world units per tick). `upkeep` is the running
  // sum of every built extractor's upkeep (EXTRACTOR_UPKEEP per build):
  // the AVAILABLE points budget is COMPUTED as buildingPoints - upkeep
  // (never stored) — see the build module's gates.
  //
  // SPAWN AT THE (0,0) CORNER with the 320_000 footprint (half-extent
  // 160_000): the mover's own box spans -160_000..160_000 at spawn — half
  // of it hangs out of
  // the world — and that is TOLERATED, deliberately: traversability is a
  // POINT test at the position (the footprint is a collision/marker overlay,
  // never a containment constraint on the centre), the world clamp keeps the
  // corner point in-world (on-edge counts as inside), the planner inflates
  // the STATIC patches by the mover's half-extents and its world-aware edges
  // keep every detour leg inside the world, and the §3b contact pipeline +
  // arrival landing are integer centre-vs-rect tests with no world-edge term
  // of their own. The first patch draw is MIN_SPACING (960_000) from the
  // spawn, so nothing can touch the edge-spawned box at rest either. Moving
  // the spawn to (160_000, 160_000) would buy nothing but re-pin the layout
  // goldens.
  const mcv = hostApi.runtime.setEntity({
    id: string.of(MCV_ID),
    numberMap: { x: number.of(0), y: number.of(0), movementSpeed: number.of(SPEED), selected: number.of(0), isMovable: number.of(1), logisticRange: number.of(LOGISTIC_RANGE), buildingPoints: number.of(0), upkeep: number.of(0) },
    stringMap: { name: string.of("MCV") },
  });

  // The movement gate: true while the entity can still move (isMovable > 0).
  // A deployed yard carries isMovable = 0 and fails this filter, so move
  // orders toward it are no-ops.
  const isMovable: FilterLambda = (e) => e.number_map.get(string.of("isMovable"))
    .map((v) => v.isGreaterThan(number.of(0)))
    .orElse(condition.of(false));

  return { mcv, isMovable };
};

// Declares the map group that drives BOTH the walk world and the
// click->world resolution: the map panel declares it as its layout group,
// so a click resolves to a cell (0..sizeX-1, 0..sizeY-1) from the click's
// proportion of the panel extent — with sizeX/sizeY = WORLD the resolved
// cell IS the world-unit destination (the click->world inverse transform;
// the square panel keeps the two axes on the same scale). The group owns
// the world inventory: the MCV plus every procedurally placed resource
// patch. The walk world itself (the 10_000_000 x 10_000_000 rectangle
// area) is
// declared by the movement module's collision config.
export const createMapModule = (
  hostApi: HostApi,
  deps: { mcv: EntityReadOnlyExpression; resources: EntityReadOnlyExpression[] },
): MapModule => {
  const { number, string } = hostApi.runtime;
  const { mcv, resources } = deps;

  const map = hostApi.runtime.setEntity({
    id: string.of(MAP_GROUP_ID),
    entityListMap: { members: [mcv, ...resources] },
    numberMap: { sizeX: number.of(WORLD), sizeY: number.of(WORLD) },
  });

  return { map };
};
