import {NumberReadOnlyExpression} from "../primitives/numberExpression";
import {StringReadOnlyExpression} from "../primitives/stringExpression";
import {MaybeReadOnlyExpression} from "../primitives/maybeExpression";
import {ConditionReadOnlyExpression} from "../primitives/conditionExpression";
import {Expression} from "../Expression";
import {EntityMutableExpression} from "./Entity";

export type Vector2Expression = { x: NumberReadOnlyExpression; y: NumberReadOnlyExpression };

/**
 * Runtime extension state is stored per (entity, extension key) as two signed
 * 64-bit integers (i64), lazily initialized from `initial` on the first write.
 * `initial` components, `setCoordinates`/`requestAdd` values, and `distanceTo` points must be
 * finite and within the i64 range; non-finite values and values with absolute
 * magnitude greater than 9223372036854775807 are rejected at validation time.
 * Fractional inputs are truncated toward zero to the i64 domain (1.5 becomes 1,
 * and -1.5 becomes -1). Values above 2^53 may lose precision when read back
 * through number expressions at the JavaScript boundary.
 */
export type Vector2Blueprint<Key extends string = string> = {
  key: Key;
  initial: Vector2Expression;
  state?: {
    x?: (entity: EntityMutableExpression, next: NumberReadOnlyExpression) => void;
    y?: (entity: EntityMutableExpression, next: NumberReadOnlyExpression) => void;
  };
};

/**
 * A move target for the pathfinding extension: the group whose `sizeX`/`sizeY`
 * bound the A* search, the goal cell, and the per-tick speed in GTU (Q16.16
 * fixed point in the runtime store; fractional speeds keep their sub-GTU
 * residue in the route's arc progress). `setGoal` accepts number expressions
 * or plain numbers for `x`/`y`/`speed`.
 */
export type RouteTarget = {
  groupId: StringReadOnlyExpression;
  x: NumberReadOnlyExpression;
  y: NumberReadOnlyExpression;
  speed: NumberReadOnlyExpression;
};

/**
 * Pathfinding extension blueprint. Runtime state lives per (entity, key) as
 * integer route state (goal cell, Q16 speed, resolved A* polyline, Q16 arc
 * progress) and survives JSON round trips like the vector2 store. Presence is
 * presence: `(0, 0)` is a valid goal — there is no sentinel value.
 *
 * `initial` is the fallback position pair for `get()` before a goal is set
 * (finite, i64-range, truncated toward zero — same validation as vector2).
 *
 * `state.x`/`state.y` fire after each per-tick position write (vector2
 * cadence). `state.goal` fires ONLY on goal set/clear transitions, receiving
 * a RAW Maybe: present(goal) ⇒ publish the intent; empty ⇒ REMOVE the
 * published keys. Empty fires on arrival, on `clearGoal`, and on the
 * unreachable-clear of `advance()`.
 */
/**
 * Input config for `runtime.extensions.pathfinding`. The factory stamps the
 * `__family` discriminator and the resolved `__initial` pair onto the returned
 * blueprint, so callers do NOT pass `__family` (mirrors the vector2 factory,
 * whose config is its output type).
 */
export type PathfindingBlueprintConfig<Key extends string = string> = {
  key: Key;
  initial: { x: NumberReadOnlyExpression; y: NumberReadOnlyExpression };
  state?: {
    x?: (entity: EntityMutableExpression, next: NumberReadOnlyExpression) => void;
    y?: (entity: EntityMutableExpression, next: NumberReadOnlyExpression) => void;
    goal?: (entity: EntityMutableExpression, goal: MaybeReadOnlyExpression<RouteTarget>) => void;
  };
};

/**
 * The pathfinding blueprint returned by `runtime.extensions.pathfinding`.
 * Adds the required `__family` discriminator on top of the config so the
 * per-family ops-map conditional types in Entity.d.ts can tell pathfinding
 * blueprints apart from vector2 ones — structurally the two blueprints are
 * otherwise mutually assignable. The runtime dispatches on `__family`
 * (absent => vector2), so only factory-produced blueprints carry it.
 */
export type PathfindingBlueprint<Key extends string = string> = PathfindingBlueprintConfig<Key> & {
  readonly __family: 'pathfinding';
};

export type ExtensionsApi = {
  vector2: <Key extends string>(config: Vector2Blueprint<Key>) => Vector2Blueprint<Key>;
  pathfinding: <Key extends string>(config: PathfindingBlueprintConfig<Key>) => PathfindingBlueprint<Key>;
};

/**
 * `get` returns the stored integer components, or `initial` before the first
 * write, and never creates a store entry. `distanceTo` point components must be
 * number expressions. Number expressions are wrapper objects in host/extract
 * contexts and plain numbers in simulation contexts (where `number.of` is the
 * identity); both representations are accepted and unwrapped identically.
 * Non-numeric, non-unwrapable, non-finite, or out-of-i64-range values are
 * rejected with `runtime.extensions: vector2 value must be finite numbers`.
 * After unwrapping, point components are truncated toward zero to the i64
 * domain before distance is computed. `length` and `distanceTo` compute
 * the Euclidean result in 64-bit floating point (f64), then truncate it toward
 * zero to i64 before returning a number expression: (3, 4) gives 5 and
 * (1, 1) gives 1. The result saturates at i64::MAX (9223372036854775807).
 * The canonical angle form is BAM (Binary Angle Measurement), a 16.16
 * binary fixed point with 65536 units per full turn. `angleBinaryMeasurement()`
 * returns the direction as an integer in 0...65535, derived from the current
 * stored (x, y): atan2(y, x), wrapped to [0, 2π), scaled by 65536/(2π),
 * and rounded to the nearest integer. The zero vector yields 0.
 * `angleDegree(decimals?)` converts the derived integer BAM to degrees in
 * [0, 360): bam × 360/65536. The factor 360/65536 = 45/8192 is exactly
 * representable. It returns an integer (i64-domain) number expression: the
 * degree value scaled by 10^decimals and truncated toward zero, integral like
 * `length` and `distanceTo`. `decimals` is optional (default 0) and specifies
 * the decimal places preserved in the scaled integer: for 125.01°,
 * `angleDegree()` gives 125 and `angleDegree(2)` gives 12501. `decimals` is
 * truncated toward zero to an integer and must be in 0...13; 13 is the
 * exactness ceiling of the BAM-to-degree conversion. Out-of-range or
 * non-numeric values are rejected with `runtime.extensions: vector2 angleDegree decimals must be an integer between 0 and 13`.
 * Both angles are pure reads, like `length`: no store writes and no state
 * callbacks.
 */
export type Vector2ReadOnlyExtensionExpression = {
  get: () => Vector2Expression;
  length: () => NumberReadOnlyExpression;
  distanceTo: (v: { x: NumberReadOnlyExpression; y: NumberReadOnlyExpression }) => NumberReadOnlyExpression;
  angleBinaryMeasurement: () => NumberReadOnlyExpression;
  angleDegree: (decimals?: number) => NumberReadOnlyExpression;
};

/**
 * `setCoordinates` replaces the stored i64 pair immediately and synchronously
 * in the current effect application. After the store update, the blueprint's `state.x`
 * and `state.y` callbacks fire in x-then-y order, each receiving the mutable
 * entity and a number expression holding the next integral component.
 * Publishing (for example, `number_map.put`) is the callback's job; callback
 * failure does not roll back the store update. Writes return void, and the
 * stored vector is authoritative over any published field of the same name.
 * Both polar setters write the same stored (x, y) vector through the normal
 * write path, firing state callbacks exactly as `setCoordinates` does:
 * x = trunc(length · cos θ), y = trunc(length · sin θ).
 * `setAngleBinaryMeasurement(angle, length)` takes BAM (65536 units per full
 * turn), truncates angle toward zero and wraps it into 0...65535 (-1 becomes
 * 65535). `setAngleDegrees(angle, length)` takes degrees kept as 64-bit
 * floating point, without truncation. Both truncate length toward zero to the
 * i64 domain; a negative length flips the direction by 180°. Non-numeric or
 * non-finite arguments are rejected with
 * `runtime.extensions: vector2 value must be finite numbers`.
 * After any of the three writers, `angleBinaryMeasurement` and `angleDegree`
 * derive from the new stored components as always.
 */
export type Vector2EffectExtensionExpression = Vector2ReadOnlyExtensionExpression & {
  setCoordinates: (v: Vector2Expression) => void;
  setAngleBinaryMeasurement: (angle: number, length: number) => void;
  setAngleDegrees: (angle: number, length: number) => void;
};

/** The action-phase vector2 extension expression: the read-only queries plus `requestAdd`, which defers a component-wise add to the next iteration. */
export type Vector2ActionExtensionExpression = Vector2ReadOnlyExtensionExpression & {
  requestAdd: (v: Vector2Expression) => void;
};

/**
 * The read-phase pathfinding extension expression. Read ops are available in
 * EVERY phase (read, effect and action views).
 *
 * `get` returns the stored goal cell, or `initial` before the first `setGoal`
 * (never creates a store entry). `goal` is the RAW stored intent: present
 * while a goal is set (including the inert post-arrival goal), absent after a
 * clear. `arrived` is true when a goal is set, no route is active, and the
 * entity stands on the goal. `active` is present exactly while a resolved A*
 * route is being walked (the effect gate: absent ⇒ the schedule dies).
 */
export type PathfindingReadOnlyExtensionExpression = {
  get: () => { x: NumberReadOnlyExpression; y: NumberReadOnlyExpression };
  goal: () => MaybeReadOnlyExpression<RouteTarget>;
  arrived: () => ConditionReadOnlyExpression<Expression>;
  active: () => MaybeReadOnlyExpression<RouteTarget>;
};

/**
 * The effect-phase pathfinding extension expression: the read ops plus the
 * three state-machine ops. There is NO action phase for pathfinding — actions
 * only emit effects.
 *
 * `setGoal(target)` stores the goal (and the route-local group/speed) and
 * fires `state.goal` present ONLY on a set transition. Setting the same goal
 * while its route is active is a no-op (no callback, no re-path). Setting a
 * different goal clears any resolved route so the next `advance` re-resolves
 * from the current cell.
 *
 * `clearGoal()` clears goal and route; `state.goal` fires empty only when a
 * goal was actually set.
 *
 * `advance(blocked?)` performs ONE state-machine transition: lazy A* resolve
 * when the goal has no route, then one tick of Q16-arc stepping along the
 * polyline (exact landings on waypoints and on the goal). `blocked` is an
 * optional per-request list of static-obstacle cells (`{x, y}` or `[x, y]`);
 * entity-occupancy blocking is not modelled. A* is 8-way without diagonal
 * corner cutting over the group's sizeX×sizeY bounds (goal clamped into
 * bounds). An unreachable goal is noop-with-clear: goal and route are cleared
 * and `state.goal` fires empty. Speed <= 0 is "try, then stop": no motion,
 * goal and route cleared with an empty `state.goal` fire. After each position
 * write `state.x`/`state.y` fire; the polyline itself never escapes to module
 * code.
 */
export type PathfindingEffectExtensionExpression = PathfindingReadOnlyExtensionExpression & {
  setGoal: (target: RouteTarget) => void;
  clearGoal: () => void;
  advance: (blocked?: readonly ({ x: number; y: number } | [number, number])[]) => void;
};

export type EntityExtensionsView<K extends Vector2Blueprint, Operations> = {
  extensions: { [Key in K["key"]]: Operations };
};
