import { HostApi } from "module_types/HostApi";
import { EntityReadOnlyExpression } from "module_types/dataExpression/Entity";
import { FilterLambda } from "module_types/EntityFilter";
import { Expression } from "module_types/Expression";
import { ConditionReadOnlyExpression } from "module_types/primitives/conditionExpression";
import { NumberReadOnlyExpression } from "module_types/primitives/numberExpression";
import { MARGIN, MIN_SPACING, RESOURCE_COUNT, WORLD } from "../../constants";

export type ResourceModule = {
  /** The procedurally placed resource entities, in draw order. */
  resources: EntityReadOnlyExpression[];
  /** `isResource > 0` predicate: the view/membership gate and the collision
   *  participant set (every patch declares a 320_000x320_000 footprint). */
  isResource: FilterLambda;
};

// The rejection draw's carried value is the context's number wrapper —
// `{_raw, value, ...}` in the sim contexts — or a raw number in the extract
// context (its wrap is the identity). The d.ts surface is expression-only,
// so this narrow, documented read covers both shapes.
const rawValue = (n: NumberReadOnlyExpression): number => {
  const w = n as unknown as { value?: number; _raw?: number };
  if (w && typeof w === 'object') {
    return typeof w.value === 'number' ? w.value : Number(w._raw);
  }
  return Number(n);
};

// ─── Procedural resources ──────────────────────────────────────────────────

// Places RESOURCE_COUNT resource patches over the CONTINUOUS world at
// module load: every position is drawn by number.random's rejection
// sampling (the shared seeded LXM stream) over the flat index domain of the
// inner world rectangle [MARGIN, WORLD - MARGIN]^2 (a 320_000x320_000
// footprint fits
// fully inside the world), decoded back to (x, y). One stream draw is
// consumed per trial (the sampler's contract), and the accept predicate
// rejects draws within MIN_SPACING (squared distance) of the MCV spawn and
// of every previously drawn patch — so the layout is reproducible for a
// fixed seed (the GdUnit4 goldens pin it) and both evaluation contexts
// (sim install + extraction) draw the same stream and land identically.
// The drawn patches join the collision participant set with 320_000x320_000
// footprints: the visibility-graph planner routes the MCV around their
// footprint-inflated corners and the mid-walk contact model bumps against
// them.
export const createResourceModule = (hostApi: HostApi): ResourceModule => {
  const { number, string, condition } = hostApi.runtime;
  // The flat index domain of the inner rectangle: SIDE draws per axis.
  const side = WORLD - 2 * MARGIN + 1;
  const domain = side * side - 1;

  // Occupancy starts with the MCV spawn (0,0) — patches never sit within
  // MIN_SPACING of it. The set grows with every accepted draw; the
  // predicate is rebuilt per trial from the captured set, so rejection
  // sampling guarantees the spacing without a hand-rolled retry loop.
  const occupied: Array<[number, number]> = [[0, 0]];

  // The exclusion predicate: the candidate's decoded (x, y) must be
  // MIN_SPACING away (squared distance, <= rejects) from every occupied
  // position. The entry runs in TWO evaluation contexts — the sim install
  // (the candidate is the number wrapper) and the extraction pass that
  // fills the entity store (the extract context's number.of is the
  // identity, so the candidate is a raw number) — so the predicate reads
  // the candidate through rawValue (both shapes) and answers with a plain
  // condition, rather than the comparison surface (which only the wrapper
  // carries).
  const tooClose = (x: number, y: number): boolean =>
    occupied.some(([ox, oy]) => (x - ox) * (x - ox) + (y - oy) * (y - oy) <= MIN_SPACING * MIN_SPACING);
  const isFree = (candidate: NumberReadOnlyExpression): ConditionReadOnlyExpression<Expression> => {
    const idx = rawValue(candidate);
    return condition.of(!tooClose(MARGIN + (idx % side), MARGIN + Math.floor(idx / side)));
  };

  const resources: EntityReadOnlyExpression[] = [];
  for (let i = 0; i < RESOURCE_COUNT; i++) {
    // Rejection draw over the flat index domain of the inner rectangle.
    const draw = number.random(number.of(0), number.of(domain), isFree);
    // Absent only when the domain is fully excluded within the cap (never
    // at 24 draws on the ~9.37e13 domain); the sentinel keeps the loop total
    // anyway.
    const idx = rawValue(draw.orElse(number.of(-1)));
    if (idx < 0) continue;
    const x = MARGIN + (idx % side);
    const y = MARGIN + Math.floor(idx / side);
    occupied.push([x, y]);
    resources.push(hostApi.runtime.setEntity({
      id: string.of("resource-" + i),
      numberMap: {
        x: number.of(x),
        y: number.of(y),
        isResource: number.of(1),
        // The extractor binding, declared at creation (a stable key: the
        // build effect's conditional put reads it through the same
        // Maybe/orElse contract as every other key). 0 = raw patch,
        // 1 = an extractor has been built on it (the build gate fails on
        // > 0, so a patch can only ever host one extractor).
        extractor: number.of(0),
      },
      stringMap: { name: string.of("Resource") },
    }));
  }

  // The resource gate: the same shape as the movement module's isMovable —
  // true while the entity carries a positive isResource tag.
  const isResource: FilterLambda = (e) => e.number_map.get(string.of("isResource"))
    .map((v) => v.isGreaterThan(number.of(0)))
    .orElse(condition.of(false));

  return { resources, isResource };
};
