import {NumberReadOnlyExpression} from "../primitives/numberExpression";
import {EntityMutableExpression} from "./Entity";
import {CollisionBlueprint, CollisionBlueprintConfig} from "./collisionExtensions";
import {PathfindingBlueprint, PathfindingBlueprintConfig} from "./pathfindingExtensions";

export type Vector2Expression = { x: NumberReadOnlyExpression; y: NumberReadOnlyExpression };

/**
 * Runtime extension state is stored per (entity, extension key) as two signed
 * 64-bit integers (i64), lazily initialized from `initial` on the first write.
 * `initial` components, `setCoordinates` values, and `distanceTo` points must be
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
  pathfinding: <Key extends string>(config: PathfindingBlueprintConfig<Key>) => PathfindingBlueprint<Key>;
  collision: <Key extends string>(config: CollisionBlueprintConfig<Key>) => CollisionBlueprint<Key>;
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

export type EntityExtensionsView<K extends { key: string }, Operations> = {
  extensions: { [Key in K["key"]]: Operations };
};
