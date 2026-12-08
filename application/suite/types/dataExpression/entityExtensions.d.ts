import {NumberReadOnlyExpression} from "../primitives/numberExpression";
import {EntityMutableExpression} from "./Entity";

export type Vector2Expression = { x: NumberReadOnlyExpression; y: NumberReadOnlyExpression };

/**
 * Runtime extension state is stored per (entity, extension key) as two signed
 * 64-bit integers (i64), lazily initialized from `initial` on the first write.
 * `initial` components, `set`/`add` values, and `distanceTo` points must be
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

export type ExtensionsApi = {
  vector2: <Key extends string>(config: Vector2Blueprint<Key>) => Vector2Blueprint<Key>;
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
 */
export type Vector2ReadOnlyExtensionExpression = {
  get: () => Vector2Expression;
  length: () => NumberReadOnlyExpression;
  distanceTo: (v: { x: NumberReadOnlyExpression; y: NumberReadOnlyExpression }) => NumberReadOnlyExpression;
};

/**
 * `set` replaces and `add` component-wise increments the stored i64 pair
 * immediately, synchronously in the current effect application. `add` overflow
 * wraps in two's complement. After the store update, the blueprint's `state.x`
 * and `state.y` callbacks fire in x-then-y order, each receiving the mutable
 * entity and a number expression holding the next integral component.
 * Publishing (for example, `number_map.put`) is the callback's job; callback
 * failure does not roll back the store update. Writes return void, and the
 * stored vector is authoritative over any published field of the same name.
 */
export type Vector2EffectExtensionExpression = Vector2ReadOnlyExtensionExpression & {
  set: (v: Vector2Expression) => void;
  add: (v: Vector2Expression) => void;
};

/** The action-phase vector2 extension expression: the read-only queries plus `requestAdd`, which defers a component-wise add to the next iteration. */
export type Vector2ActionExtensionExpression = Vector2ReadOnlyExtensionExpression & {
  requestAdd: (v: Vector2Expression) => void;
};

export type EntityExtensionsView<K extends Vector2Blueprint, Operations> = {
  extensions: { [Key in K["key"]]: Operations };
};
