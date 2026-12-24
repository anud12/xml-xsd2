import { Expression } from "./Expression";
import { ConditionReadOnlyExpression } from "./primitives/conditionExpression";
import { NumberReadOnlyExpression } from "./primitives/numberExpression";
import { EntityReadOnlyExpression } from "./dataExpression/Entity";
import { ActionReadOnlyExpression } from "./dataExpression/action/no-input-action";

/**
 * Level 0 script builder — a linear sequence of atomic steps.
 *
 * Intent: **one-shot declaration** — inside an idle/reaction `fn` these
 * methods RECORD steps into the state machine's IR (they neither wait nor
 * execute at call time); the runtime's executor replays the recorded script
 * across ticks.
 */
export type ScriptBuilder = {
  /** Wait for a duration (in game time units). */
  wait: (duration: NumberReadOnlyExpression) => ScriptBuilder;
  /** Execute an action (an {@link ActionReadOnlyExpression} reference). */
  executeAction: (action: ActionReadOnlyExpression) => ScriptBuilder;
  /** Navigate to a position. */
  navigateTo: (x: NumberReadOnlyExpression, y: NumberReadOnlyExpression) => ScriptBuilder;
  /** Transition to a named reaction state. */
  goto: (stateName: string) => ScriptBuilder;
  /** Return to the idle state. */
  gotoIdle: () => ScriptBuilder;
};

/**
 * Chain builder for appending reactions to the idle state.
 */
export type ReactionChainBuilder = {
  /**
   * Append a reaction state: when `condition` is true, execute the script body,
   * then transition as the script dictates via `goto` / `gotoIdle`.
   *
   * Intent: **one-shot declaration** — `fn` runs once at registration and
   * records the reaction's script steps; `condition` is re-evaluated by the
   * runtime when the state machine is consulted.
   *
   * @param name      - Unique name for this reaction state.
   * @param condition - ConditionReadOnlyExpression gating the transition into this state.
   * @param fn        - Callback receiving the level 0 script builder (runs once, at registration).
   */
  reaction: (
    name: string,
    condition: ConditionReadOnlyExpression<Expression>,
    fn: (script: ScriptBuilder) => void
  ) => ReactionChainBuilder;
};

/**
 * Top-level autonomy builder for a reactive state machine.
 */
export type AutonomyBuilder = {
  /**
   * Define the initial idle state with a level 0 script body.
   * Returns a chain builder for appending reactions.
   *
   * Intent: **one-shot declaration** — `fn` runs once at registration; the
   * recorded steps form the idle state's script.
   *
   * @param fn - Callback receiving the level 0 script builder (runs once, at registration).
   */
  idle: (fn: (script: ScriptBuilder) => void) => ReactionChainBuilder;
};

/**
 * API for registering autonomy (reactive state machines) on entities.
 *
 * Exposed as `hostApi.runtime.setAutonomy` inside module scripts.
 */
export type AutonomyApi = {
  /**
   * Register a reactive autonomy state machine for an entity.
   *
   * Intent: **one-shot declaration** — `fn` (and the builders it receives)
   * run once, during the module's declaration pass, to bake the state
   * machine; the runtime then executes the baked machine across ticks.
   *
   * @param entityName - The entity to attach autonomy to (an {@link EntityReadOnlyExpression} reference).
   * @param fn         - Callback receiving the autonomy builder (runs once, at registration).
   */
  setAutonomy: (
    entityName: EntityReadOnlyExpression,
    fn: (builder: AutonomyBuilder) => void
  ) => void;
};
