import { HostApi } from "module_types/HostApi";
import { EntityReadOnlyExpression, EntityMutableExpression } from "module_types/dataExpression/Entity";
import { FilterLambda } from "module_types/EntityFilter";
import { ActionReadOnlyExpression } from "module_types/dataExpression/action";
import { NumberReadOnlyExpression } from "module_types/primitives/numberExpression";
import { FOOTPRINT, MAP_GROUP_ID, MCV_ID, SPEED, WORLD } from "../../constants";

export type MovementModule = {
  /** The move-order action shell the map panel emits on click. */
  moveMcv: ActionReadOnlyExpression;
  /** The stop action: removes the pending slot + clears the goal. */
  stopMove: ActionReadOnlyExpression;
};

// ─── Movement ──────────────────────────────────────────────────────────────

// The route-state blueprint plus the pending-target slot, the recurring
// move-step effect, the move-order action shell and the stop action.
// `gates` filters the MCV query: a move order only steps an entity that
// passes every gate (selection AND not-deployed). `isResource` is the patch
// gate: every patch joins the collision participant set and declares a
// 320_000x320_000 footprint, so the visibility-graph planner routes around the
// footprint-INFLATED patches (the Minkowski sum with the mover's half
// extents) and the contact model bumps the MCV against them.
//
// REPLACEMENT SEMANTICS (plan §8 — last-wins, single pending-target slot):
// the MCV's `moveX`/`moveY` number_map keys are the single pending-target
// slot holding a pending move command's world-unit target. A new move
// command REPLACES/REMOVES the previous one: the action overwrites the
// slot, so N same-tick commands collapse to the LAST target — no queue, no
// N× speed spike. The kick rule: the action emits the step effect iff the
// slot was EMPTY before its put, so N same-tick commands yield exactly one
// fire (the spike dies by construction; no tick source needed). The step
// effect's apply consumes the slot (setGoal + remove the keys + advance);
// with no slot it continues an active route; with neither it no-ops. The
// stop action removes the slot + clears the goal, so a pending command is
// removed with the stop and a stray idle fire afterwards no-ops.

// The runtime's mutable entity proxy for an entity reference. The effect
// contexts hand these out via `getMutableEntityBy`, but the ACTION phase is
// read-only by contract (actions only emit effects) — and the pending-slot
// put needs the in-place `number_map` mutation, so the action reaches the
// same proxy the runtime builds internally (`globalThis.__entityProxy(id,
// true)`, installed with every host-api context). A narrow, documented
// internal read (like the rawValue helper inside the factory below). When
// the proxy is absent (a bare context that never dispatches actions), the
// put throws into the dispatch catch (observable no-op).
const mutableEntity = (e: EntityReadOnlyExpression): EntityMutableExpression => {
  const g = globalThis as unknown as {
    __entityProxy?: (id: string, mutable: boolean) => EntityMutableExpression;
  };
  if (typeof g.__entityProxy !== "function") return e as unknown as EntityMutableExpression;
  return g.__entityProxy(String(e.id), true);
};

export const createMovementModule = (
  hostApi: HostApi,
  mcv: EntityReadOnlyExpression,
  gates: FilterLambda[],
  isResource: FilterLambda,
): MovementModule => {
  const { number, string, maybe, area, list, condition } = hostApi.runtime;

  // The carried value of a number wrapper: `{_raw, value, ...}` in the sim
  // contexts — or a raw number in the extract context (its wrap is the
  // identity). The d.ts surface is expression-only, so this narrow,
  // documented read covers both shapes (the same read the resource module
  // makes). It lives INSIDE the factory on purpose: the sim/extract install
  // bundles every module into ONE script scope, so a top-level `const`
  // here would collide with the resource module's identically-named helper
  // (an already-declared SyntaxError kills the whole install).
  const rawValue = (n: NumberReadOnlyExpression): number => {
    const w = n as unknown as { value?: number; _raw?: number };
    if (w && typeof w === 'object') {
      return typeof w.value === 'number' ? w.value : Number(w._raw);
    }
    return Number(n);
  };

  // Read the pending-target slot off an entity: the world-unit target when
  // the `moveX`/`moveY` keys are present, null when the slot is empty. The
  // presence is read through the strict ifTrue/or branch contract and the
  // carried numbers through rawValue — the action and effect phases run in
  // the sim context, where these reads are eager.
  const readSlot = (u: EntityReadOnlyExpression): { x: number; y: number } | null => {
    const xs = u.number_map.get(string.of("moveX"));
    const ys = u.number_map.get(string.of("moveY"));
    const present = xs.isPresent().ifTrue(() => number.of(1)).or(() => number.of(0));
    if (rawValue(present) !== 1) return null;
    return {
      x: rawValue(xs.orElse(number.of(0))),
      y: rawValue(ys.orElse(number.of(0))),
    };
  };

  // Typed filter lambdas: FilterArg leaves are `{ filters: [...] }` objects,
  // so each predicate is wrapped before joining the `or`.
  const isMapGroupFn: FilterLambda = (e) => e.id.isContainingExactly(string.of(MAP_GROUP_ID));
  const isMcvFn: FilterLambda = (e) => e.isSameEntity(mcv);

  // The walk world: the STANDALONE collision declaration (the collision
  // extension family — plans/collision-extension-spec.md). The participant
  // set and the footprint contract live HERE; the pathfinding blueprint
  // below consumes the world by reference (the family-stamped `collision`
  // reference is required — the inline `{ getArea, isStatic }` sugar is
  // rejected — and the pathfinding config carries no `entities` field).
  const world = hostApi.runtime.extensions.collision({
    key: "world",
    // Participant set: the map group (declares the 10M world rectangle as
    // the walk world), the MCV (the only mover) and every resource patch
    // (static obstacles).
    entities: {
      or: [
        { filters: [isMapGroupFn] },
        { filters: [isMcvFn] },
        { filters: [isResource] },
      ],
    },
    // The map group's entity-local bounding box 0..WORLD is the 10M world
    // rectangle (the walk world / traversability carrier); every other
    // participant (MCV, patches) declares a 320_000x320_000 footprint —
    // its marker size, centre-anchored on the entity's world-unit position.
    getArea: (entity) =>
      entity.id.isContainingExactly(string.of(MAP_GROUP_ID))
        .ifTrue(() => list.of(area.fromBoundingPoints([
          [0, 0], [WORLD, 0], [WORLD, WORLD], [0, WORLD],
        ])))
        .or(() => list.of(area.fromRectangle(FOOTPRINT, FOOTPRINT))),
    // The MCV is the mover (participates in contacts); the map group is
    // the WORLD carrier (its rectangle area is traversability, not a
    // footprint) and the patches are the static obstacles — so the map
    // and the MCV never join the planner's obstacle set (the bridge
    // inflates the patches by the mover's half-extents for the route).
    isStatic: (entity) =>
      entity.id.isContainingExactly(string.of(MCV_ID))
        .ifTrue(() => condition.of(false))
        .or(() => entity.id.isContainingExactly(string.of(MAP_GROUP_ID))
          .ifTrue(() => condition.of(false))
          .or(() => condition.of(true))),
  });

  // Route-state blueprint: the native advance bridge writes the MCV's
  // position keys on every step; the state.x/y hooks mirror the same value
  // onto the number map (the native write stays the source of truth).
  const route = hostApi.runtime.extensions.pathfinding({
    key: "route",
    initial: { x: number.of(0), y: number.of(0) },
    speed: () => number.of(SPEED),
    // The walk world by REFERENCE (the collision declaration above).
    collision: world,
    state: {
      x: (entity, next) => entity.number_map.put("x", () => maybe.of(next)),
      y: (entity, next) => entity.number_map.put("y", () => maybe.of(next)),
    },
  });

  // The recurring move effect: one step per fire at the declared speed
  // (SPEED world units per tick). The gates filter the MCV query, so a move
  // order issued while nothing is selected — or while the MCV is deployed as
  // a Construction Yard — is a no-op. reoccurAfterMs
  // keeps the schedule armed (1 GTU) while the route is active; once the
  // route ends (arrival or clear) active() goes absent and the schedule dies.
  //
  // APPLY (the slot consumer): the pending slot is consumed FIRST, ungated —
  // the slot is the MCV's own bookkeeping, and consuming it keeps the
  // last-wins replacement alive even when a gate closes between the command
  // and this fire (a stale slot would swallow the next command's kick). The
  // STEP is then gated: a pending slot sets the new goal (the replacement
  // target — the kick payload's x/y are IGNORED, the slot is the truth: a
  // command overwriting the slot mid-tick leaves the payload lagging); with
  // no slot, an active route CONTINUES (one step per tick regardless of the
  // emit count — a mid-walk replacement's armed schedule steps the new
  // route, it does not spike); with neither, the fire NO-OPS (a stray idle
  // fire after a stop).
  const moveStep = hostApi.runtime.setEffect({
    name: string.of("ecocide-move-step"),
    prepare: (ctx, input: { entityId: string; x: number; y: number }) => input,
    apply: (ctx, output) => {
      // Consume the pending slot (ungated): capture the target and remove
      // both keys — the command is spent whether or not the gates let the
      // step through this tick.
      let pending: { x: number; y: number } | null = null;
      ctx.getMutableEntityBy({ filters: [(e) => e.isSameEntity(mcv)] })
        .forEach((u) => {
          pending = readSlot(u);
          if (pending !== null) {
            u.number_map.remove("moveX");
            u.number_map.remove("moveY");
          }
        });
      // Step (gated): the replacement target — or the active route's
      // continuation. The route resolves lazily around the
      // footprint-inflated patches and the contact model bumps mid-walk.
      ctx.getMutableEntityBy({ filters: [(e) => e.isSameEntity(mcv), ...gates] })
        .forEach((u) => {
          const r = u.withEffectExtensions(ctx, [route]).extensions.route;
          if (pending !== null) {
            // setGoal of a DIFFERENT target discards the old goal's resolved
            // polyline; the next advance re-resolves from the CURRENT
            // position, so a mid-walk replacement stays continuous.
            r.setGoal({ groupId: string.of(MAP_GROUP_ID), x: number.of(pending.x), y: number.of(pending.y) });
            r.advance();
          } else {
            // No slot: continue the active route (one step); an idle
            // no-op fire (slot empty + route inactive) leaves the schedule
            // dead — reoccurAfterMs sees active() absent.
            const active = r.active().isPresent().ifTrue(() => number.of(1)).or(() => number.of(0));
            if (rawValue(active) === 1) r.advance();
          }
        });
    },
    reoccurAfterMs: (ctx, executionCount, input) => {
      let target = mcv;
      ctx.getEntityBy({ filters: [(e) => e.isSameEntity(mcv)] }).forEach((u) => { target = u });
      const active = target.withReadOnlyExtensions([route]).extensions.route.active();
      // Keep the schedule armed while the route is active; .ifTrue/.or is
      // the condition API's branch, not an if statement.
      return active.isPresent().ifTrue(() => maybe.of(number.of(1))).or(() => maybe.none());
    },
  });

  // The stop effect: removes the pending slot + clears the goal — a pending
  // command is removed with the stop. A stray idle fire afterwards (the slot
  // gone, the route inactive) no-ops, and the armed schedule dies on its own
  // (reoccurAfterMs sees active() absent).
  const stopStep = hostApi.runtime.setEffect({
    name: string.of("ecocide-move-stop"),
    apply: (ctx) => {
      ctx.getMutableEntityBy({ filters: [(e) => e.isSameEntity(mcv)] })
        .forEach((u) => {
          u.number_map.remove("moveX");
          u.number_map.remove("moveY");
          u.withEffectExtensions(ctx, [route]).extensions.route.clearGoal();
        });
    },
  });

  // The move-order action shell — the REPLACEMENT side of the slot:
  //  1. gates first: a command while nothing is selected — or while the MCV
  //     is deployed — never touches the slot (a stale slot would swallow the
  //     next command's kick);
  //  2. reads whether the slot was EMPTY before the put;
  //  3. overwrites the slot (`moveX`/`moveY` — replace/remove the previous
  //     one, last-wins);
  //  4. emits the kick effect iff the slot was empty before this put — one
  //     fire per tick by construction: N same-tick commands yield exactly
  //     one fire (the N× spike dies by construction; no tick source
  //     needed). The kick payload carries the MCV's entityId so the armed
  //     schedule row is keyed by entity (the runtime's scheduled-effect
  //     identity), keeping ONE step per tick across replacements; the
  //     payload's x/y lag a mid-tick overwrite, which is why apply reads
  //     the entity's slot instead (documented above).
  // The first advance resolves the visibility-graph route lazily (taut
  // polyline over the inflated footprints) and steps SPEED world units per
  // tick along it.
  const moveMcv = hostApi.runtime.setAction({
    name: string.of("ecocide-move-mcv"),
    apply: (ctx) => {
      ctx.getEntityBy({ filters: [(e) => e.isSameEntity(mcv), ...gates] })
        .forEach((u) => {
          // The slot was EMPTY before this put? (the kick rule)
          const wasEmpty = readSlot(u) === null;
          // Overwrite the pending-target slot (replace the previous command).
          const m = mutableEntity(u);
          m.number_map.put("moveX", () => maybe.of(number.of(ctx.args.x)));
          m.number_map.put("moveY", () => maybe.of(number.of(ctx.args.y)));
          // Kick: emit the step effect iff the slot was empty before the put.
          if (wasEmpty) {
            ctx.emitEffect(moveStep, { entityId: MCV_ID, x: ctx.args.x, y: ctx.args.y });
          }
        });
    },
  });

  // The stop action shell: emits the stop effect (slot + goal removal).
  const stopMove = hostApi.runtime.setAction({
    name: string.of("ecocide-move-stop-action"),
    apply: (ctx) => { ctx.emitEffect(stopStep, {}); },
  });

  return { moveMcv, stopMove };
};
