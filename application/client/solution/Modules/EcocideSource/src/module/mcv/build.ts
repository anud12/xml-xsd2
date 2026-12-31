import { HostApi } from "module_types/HostApi";
import { EntityReadOnlyExpression } from "module_types/dataExpression/Entity";
import { FilterLambda } from "module_types/EntityFilter";
import { Expression } from "module_types/Expression";
import { ActionReadOnlyExpression } from "module_types/dataExpression/action";
import { ConditionReadOnlyExpression } from "module_types/primitives/conditionExpression";
import { NumberReadOnlyExpression } from "module_types/primitives/numberExpression";
import { EXTRACTOR_COST, EXTRACTOR_UPKEEP } from "../../constants";

export type BuildModule = {
  /** UI gate: true when the entity is a resource (the `extractor` key is
   *  present — only patches declare it), no extractor yet (extractor <= 0),
   *  the MCV is deployed (isMovable <= 0), the resource is within logistic
   *  range (squared-distance <= logisticRange^2, WORLD units — no sqrt),
   *  and the HELD balance covers the cost (buildingPoints >= EXTRACTOR_COST
   *  — the build cost is deducted from buildingPoints on success, so the
   *  gate reads the held balance; upkeep is stored alongside as the
   *  standing obligation, NOT subtracted a second time here). Takes the
   *  view-callback entity expression. */
  canBuildExtractor: (entity: EntityReadOnlyExpression) => ConditionReadOnlyExpression<Expression>;
  /** The action the UI emits: builds on the currently SELECTED resource
   *  (selection is unique). Re-gates inside the effect (defensive):
   *  non-resource / already-built / out-of-range / unaffordable /
   *  MCV-not-deployed all leave the store untouched. On success:
   *  resource.extractor = 1, mcv.buildingPoints -= EXTRACTOR_COST,
   *  mcv.upkeep += EXTRACTOR_UPKEEP. */
  buildExtractor: ActionReadOnlyExpression;
};

// ─── Build ─────────────────────────────────────────────────────────────────

// The extractor build module: the canBuildExtractor UI gate (a lazy
// condition the detail view re-evaluates per tick) and the buildExtractor
// action/effect pair.
//
// RANGE, WITHOUT SQRT: the gate compares squared distances —
// dx*dx + dy*dy <= logisticRange * logisticRange — because the expression
// API carries sum/multiply/subtract/comparisons but no root; squaring is
// monotone on non-negative magnitudes, so the test is exact (the same
// squared-distance idiom the resource sampler's spacing predicate uses).
//
// DEFENSIVE RE-GATE: the action only emits the effect; the effect re-reads
// every gate before it writes (the UI gate and the effect can straddle a
// tick boundary — the MCV may move, the range may shrink, points may drop
// between the render and the commit). A failed gate leaves the store
// untouched: every put is the conditional-put idiom (deploy.ts's
// `put(key, cur => cond.map(...).orElse(...))` shape) whose false branch
// puts the value back — an identity write, the current value preserved.
export const createBuildModule = (
  hostApi: HostApi,
  deps: { mcv: EntityReadOnlyExpression },
): BuildModule => {
  const { mcv } = deps;
  const { number, string, condition, maybe } = hostApi.runtime;

  // The carried value of a number wrapper: `{_raw, value, ...}` in the sim
  // contexts — or a raw number in the extract context (its wrap is the
  // identity). The d.ts surface is expression-only, so this narrow,
  // documented read covers both shapes (the movement module's helper). It
  // lives INSIDE the factory on purpose: the sim/extract install bundles
  // every module into ONE script scope, so a top-level `const` here would
  // collide with the resource module's identically-named helper.
  const rawValue = (n: NumberReadOnlyExpression): number => {
    const w = n as unknown as { value?: number; _raw?: number };
    if (w && typeof w === 'object') {
      return typeof w.value === 'number' ? w.value : Number(w._raw);
    }
    return Number(n);
  };

  // The discovery filters for the effect's target query: the resource tag
  // (every patch declares isResource = 1 at creation) AND selected > 0.
  // Under the selection module's replacement semantics at most ONE entity
  // matches — the currently-selected resource patch.
  const isResource: FilterLambda = (e) => e.number_map.get(string.of("isResource"))
    .map((v) => v.isGreaterThan(number.of(0)))
    .orElse(condition.of(false));
  const isSelected: FilterLambda = (e) => e.number_map.get(string.of("selected"))
    .map((v) => v.isGreaterThan(number.of(0)))
    .orElse(condition.of(false));

  // ── The UI gate ────────────────────────────────────────────────────────
  //
  // A lazy condition expression: the detail view binds it per tick, so a
  // mid-tick MCV move, range rewrite (ecocide-set-logistic-range) or point
  // spend flips the button's visibility with no view-side invalidation.
  // Every sub-gate falls back to condition.of(false) on an ABSENT key — an
  // entity without the `extractor` key is not a patch, so the gate fails
  // for the MCV, the yard and the map group for free.
  const canBuildExtractor = (entity: EntityReadOnlyExpression): ConditionReadOnlyExpression<Expression> => {
    // (a) resource, no extractor yet: the extractor key is present (patch-
    // only) and still 0.
    const notBuilt = entity.number_map.get(string.of("extractor"))
      .map((v) => v.isLessOrEqualTo(number.of(0)))
      .orElse(condition.of(false));
    // (b) the MCV is deployed: isMovable <= 0 (a yard fails the movable
    // gate the movement module reads — the same tag, read inverted).
    const deployed = mcv.number_map.get(string.of("isMovable"))
      .map((v) => v.isLessOrEqualTo(number.of(0)))
      .orElse(condition.of(false));
    // (c) logistic range, squared (no sqrt): dx*dx + dy*dy <= range*range,
    // all in WORLD units. The .orElse defaults keep the expression total
    // (an absent x/y/range simply fails the comparison below).
    const dx = entity.number_map.get(string.of("x")).orElse(number.of(0))
      .subtract(mcv.number_map.get(string.of("x")).orElse(number.of(0)));
    const dy = entity.number_map.get(string.of("y")).orElse(number.of(0))
      .subtract(mcv.number_map.get(string.of("y")).orElse(number.of(0)));
    const range = mcv.number_map.get(string.of("logisticRange")).orElse(number.of(0));
    const inRange = dx.multiply(dx).sum(dy.multiply(dy)).isLessOrEqualTo(range.multiply(range));
    // (d) affordable: the HELD balance covers the cost. The build cost is
    // deducted from buildingPoints on success, so the gate must NOT subtract
    // upkeep as well — that double-counted the obligation and capped the
    // economy at three extractors (held 4, upkeep 6 -> 4-6 = -2 < 2). The
    // two stored values are the only truth; upkeep is the standing
    // obligation the UI reports and future drain mechanics spend against.
    const affordable = mcv.number_map.get(string.of("buildingPoints")).orElse(number.of(0))
      .isGreaterOrEqualTo(number.of(EXTRACTOR_COST));
    return notBuilt.and(deployed).and(inRange).and(affordable);
  };

  // ── The effect ─────────────────────────────────────────────────────────
  //
  // Defensive re-gate + the three puts. The MCV stats are read EAGERLY
  // (the sim context evaluates the reads in the effect phase — the
  // movement module's readSlot contract), so the gates decide in plain
  // JS; the puts then use the conditional-put idiom: the true branch
  // writes the new value, the false branch writes the value back (an
  // identity — a failed gate keeps the current value).
  const buildEffect = hostApi.runtime.setEffect({
    name: string.of("ecocide-build-extractor-effect"),
    apply: (ctx) => {
      // The MCV side of the gates: deployed?, position, range, budget.
      // A one-element ARRAY holder, not a `let stats: T | null`: the
      // forEach callback's assignment is invisible to the control-flow
      // analyser, so the null-guard pattern narrows `stats` to `never` at
      // the use site (in the TS source AND in the compiled JS the solution
      // tsc checks). The array's length check carries the same meaning —
      // the MCV filter matches at most one entity.
      type McvStats = { deployed: boolean; x: number; y: number; range: number; bp: number; upkeep: number };
      const stats: McvStats[] = [];
      ctx.getMutableEntityBy({ filters: [(e) => e.isSameEntity(mcv)] })
        .forEach((u) => {
          stats.push({
            deployed: rawValue(u.number_map.get(string.of("isMovable")).orElse(number.of(1))) <= 0,
            x: rawValue(u.number_map.get(string.of("x")).orElse(number.of(0))),
            y: rawValue(u.number_map.get(string.of("y")).orElse(number.of(0))),
            range: rawValue(u.number_map.get(string.of("logisticRange")).orElse(number.of(0))),
            bp: rawValue(u.number_map.get(string.of("buildingPoints")).orElse(number.of(0))),
            upkeep: rawValue(u.number_map.get(string.of("upkeep")).orElse(number.of(0))),
          });
        });
      if (stats.length === 0) return;
      const s = stats[0];

      // The target: the currently-SELECTED resource patch — at most one
      // entity matches under the selection module's replacement semantics.
      ctx.getMutableEntityBy({ filters: [isResource, isSelected] })
        .forEach((u) => {
          const ext = u.number_map.get(string.of("extractor"));
          // Already built? (extractor > 0 — the gate fails; an absent key
          // means the entity is not a patch: also a no-op.)
          const extPresent = rawValue(ext.isPresent().ifTrue(() => number.of(1)).or(() => number.of(0)));
          if (extPresent !== 1) return;
          const extVal = rawValue(ext.orElse(number.of(1)));
          const x = rawValue(u.number_map.get(string.of("x")).orElse(number.of(0)));
          const y = rawValue(u.number_map.get(string.of("y")).orElse(number.of(0)));

          // The defensive re-gate — every canBuildExtractor clause, re-read
          // against the CURRENT store state at commit time.
          const dx = x - s.x;
          const dy = y - s.y;
          const inRange = dx * dx + dy * dy <= s.range * s.range;
          // The held balance, NOT held - upkeep (the cost is deducted on
          // success; subtracting upkeep here double-counted it).
          const affordable = s.bp >= EXTRACTOR_COST;
          const canBuild = condition.of(extVal === 0 && s.deployed && inRange && affordable);
          const newBp = s.bp - EXTRACTOR_COST;
          const newUp = s.upkeep + EXTRACTOR_UPKEEP;

          // The conditional puts: true branch writes the new state; false
          // branch writes the value back (identity — the store is untouched
          // when a gate fails).
          u.number_map.put("extractor", (cur) =>
            cur.map((v) => canBuild
              .ifTrue(() => maybe.of(number.of(1)))
              .or(() => maybe.of(v)))
              .orElse(maybe.none()));
          ctx.getMutableEntityBy({ filters: [(e) => e.isSameEntity(mcv)] })
            .forEach((mu) => {
              mu.number_map.put("buildingPoints", (cur) =>
                cur.map((v) => canBuild
                  .ifTrue(() => maybe.of(number.of(newBp)))
                  .or(() => maybe.of(v)))
                  .orElse(maybe.none()));
              mu.number_map.put("upkeep", (cur) =>
                cur.map((v) => canBuild
                  .ifTrue(() => maybe.of(number.of(newUp)))
                  .or(() => maybe.of(v)))
                  .orElse(maybe.none()));
            });
        });
    },
  });

  // The action shell the UI (and the tests) emit: the action phase only
  // emits; the effect owns the mutation and the defensive re-gate.
  const buildExtractor = hostApi.runtime.setAction({
    name: string.of("ecocide-build-extractor"),
    apply: (ctx) => { ctx.emitEffect(buildEffect, {}); },
  });

  return { canBuildExtractor, buildExtractor };
};