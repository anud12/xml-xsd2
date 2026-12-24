import {StringReadOnlyExpression} from "../primitives/stringExpression";
import {Expression} from "../Expression";
import {MaybeReadOnlyExpression} from "../primitives/maybeExpression";
import {NumberReadOnlyExpression} from "../primitives/numberExpression";
import {ConditionReadOnlyExpression} from "../primitives/conditionExpression";
import {EntityReadOnlyExpression, EntityMutableExpression} from "./Entity";
import {EntityFilter} from "../EntityFilter";
import {ListReadOnlyExpression} from "../primitives/ListExpression";

/** Phantom key: carries the effect's `prepare` input type through the reference. */
export {EffectInputType} from "../../../module_types/dataExpression/Effect";
import {EffectInputType} from "../../../module_types/dataExpression/Effect";
/** Phantom key: carries the effect's `prepare` output type through the reference. */
export {EffectOutputType} from "../../../module_types/dataExpression/Effect";
import {EffectOutputType} from "../../../module_types/dataExpression/Effect";

/**
 * A read-only reference to a registered effect, returned by
 * `hostApi.runtime.setEffect`. Use it anywhere an effect is referenced.
 *
 * Generic over the effect's `prepare` input (`Input`) and output (`Output`).
 * The emit-family functions (`emitEvent`/`emitEffect`) use `Input` to require
 * that the payload passed when emitting matches what the effect's `prepare`
 * expects, and return `Output`.
 */
export type EffectReadOnlyExpression<Input, Output> = Expression & {
  /** The effect's name. */
  name: string;
  /** Phantom: the input shape this effect's `prepare` expects (never present at runtime). */
  readonly [EffectInputType]: Input;
  /** Phantom: the output shape this effect's `prepare` produces (never present at runtime). */
  readonly [EffectOutputType]: Output;
}

export type SetEffectFunction = <Input, Output>(argument: SetEventArgs<Input, Output>) => EffectReadOnlyExpression<Input, Output>;

export type EventPrepareContext = {
  /**
   * Intent: **commit-time action** — callable from a commit-time body only,
   * never from the module's one-shot declaration pass.
   *
   * Emit a named event synchronously within the current `prepare` wave.
   *
   * The emitted event enters the same synchronous prepare wave and follows the
   * same stage ordering (prepare → apply → commit). Must only be called from
   * `prepare`, not from `apply`.
   *
   * The runtime enforces a recursion guard to prevent infinite synchronous
   * emission chains.
   */
  emitEvent: <Input, Output>(effect: EffectReadOnlyExpression<Input, Output>, input: Input) => Output;

  /**
   * Query the entity repository for entities matching the given filter.
   *
   * Returns a lazy ListReadOnlyExpression<EntityReadOnlyExpression> that is bound to the read-buffer snapshot
   * (double-buffer semantics). The filter is applied deterministically at commit time
   * against the immutable snapshot of the repository state at the start of the current tick.
   *
   * Available in `prepare` phase. Multiple calls
   * with the same filter produce semantically identical results (deterministic), but each
   * call returns a freshly-constructed expression node.
   *
   * The returned ListReadOnlyExpression can be composed with other list operations:
   * - map, filter, length, forEach, randomElement, etc.
   * - Composition is lazy; evaluation occurs only at commit time.
   *
   * If the filter matches no entities, the expression evaluates to an empty list (not an error).
   *
   * @param entityFilter - The EntityFilter (a FilterArg object) to apply against the global repository
   * @returns A lazy ListReadOnlyExpression<EntityReadOnlyExpression> representing matching entities
   */
  getEntityBy: (entityFilter: EntityFilter) => ListReadOnlyExpression<EntityReadOnlyExpression>;
}

export type EventApplyContext = {
  /**
   * Create a new entity during the effect's `apply` phase.
   *
   * Entities are created as part of the effect's recorded mutations and are
   * committed atomically with other state changes. If the commit fails, the
   * entity creation is rolled back.
   *
   * Must only be called from `apply`, not from `prepare`.
   *
   * The newly created entity is not available for querying or mutation within
   * the same apply phase; it materializes at commit time.
   *
   * @param entity - A read-only entity expression, such as one returned by an entity blueprint.
   * @returns This EventApplyContext for method chaining.
   */
  createEntity: (entity: EntityReadOnlyExpression) => EventApplyContext;

  /**
   * Query the entity repository for entities matching the given filter.
   *
   * Returns a lazy ListReadOnlyExpression<EntityReadOnlyExpression> that is bound to the read-buffer snapshot
   * (double-buffer semantics). The filter is applied deterministically at commit time
   * against the immutable snapshot of the repository state at the start of the current tick.
   *
   * Available in `apply` phase. Multiple calls
   * with the same filter produce semantically identical results (deterministic), but each
   * call returns a freshly-constructed expression node.
   *
   * The returned ListReadOnlyExpression can be composed with other list operations:
   * - map, filter, length, forEach, randomElement, etc.
   * - Composition is lazy; evaluation occurs only at commit time.
   *
   * If the filter matches no entities, the expression evaluates to an empty list (not an error).
   *
   * @param entityFilter - The EntityFilter (a FilterArg object) to apply against the global repository
   * @returns A lazy ListReadOnlyExpression<EntityReadOnlyExpression> representing matching entities
   */
    getMutableEntityBy: (entityFilter: EntityFilter) => ListReadOnlyExpression<EntityMutableExpression>;

}

export type SetEventArgs<Input, Output> = {
  name: StringReadOnlyExpression;
  description?: string;
  /**
   * Intent: **commit-time body** — `setEffect` itself runs once during the
   * module's declaration pass, but this lambda is re-invoked by the runtime
   * at every commit the effect fires, with the payload stashed by the
   * emitting `emitEvent`.
   */
  prepare?: (context: EventPrepareContext, input: Input /* structure declared in `this.input` */) => Output; /* returns structure declared in `this.output` */
  /**
   * Intent: **commit-time body** — runs immediately after `prepare` in the
   * same commit wave; the world access it declares is applied at commit.
   */
  apply?: (context: EventApplyContext, output: Output /* passed from result of `this.prepare` */) => void;

  // Optional repeat hooks for effects that reoccur
  /**
   * Intent: **commit-time body**. Called during `apply` to declare a delay until the next invocation.
   * Return a MaybeReadOnlyExpression<NumberReadOnlyExpression> evaluated at commit time. If the Maybe is empty (or the function is not provided), no scheduling will occur.
   * When present, the runtime computes nextScheduledTime = currentCommitTime + evaluatedDelay (values <= 0 schedule for next tick).
   */
  reoccurAfterMs?: (context: EventPrepareContext, executionCount: number, input: Input /* structure declared in `this.input` */, output: Output /* passed from result of `this.prepare` */) => MaybeReadOnlyExpression<NumberReadOnlyExpression>;

  /**
   * Intent: **commit-time body**. Called when a scheduled delay elapses to determine whether the effect should re-run.
   * Returns a ConditionReadOnlyExpression evaluated in a fresh ExecutionContext. If true, the runtime re-enqueues the effect using the preserved input and increments executionCount.
   */
  isReoccuranceApplicable?: (context: EventPrepareContext, executionCount: number, input: Input /* structure declared in `this.input` */, output: Output /* passed from result of `this.prepare` */) => ConditionReadOnlyExpression<Expression>;
}
