import {HostApi} from "./HostApi";

/**
 * The module entry — a ONE-SHOT declaration pass.
 *
 * Lifecycle: the runtime evaluates the entry exactly once, when the module
 * archive is installed. Everything the entry does — setEntity, setEffect,
 * setAction, setBehavior, setAutonomy, UI registration — is *recorded*, not
 * applied: the declarations are harvested into the runtime's IR and executed
 * from then on. The entry itself never runs again (not on tick, not on hot
 * reload of another module).
 *
 * Every lambda a module provides falls into exactly one of these intents:
 *
 * - **one-shot declaration** — runs once during the entry pass; its returned
 *   structure is baked into IR; the runtime never re-invokes it
 *   (behavior `do`, autonomy `fn`s, drag-type `onDrop` registration, slot
 *   setters' declaration, UI `render`/expansion factories at declaration).
 * - **commit-time body** — declared once, re-invoked by the runtime at every
 *   commit it is scheduled for (effect `prepare` / `apply` / `reoccurAfterMs`
 *   / `isReoccuranceApplicable`).
 * - **per-tick query** — evaluated against live entity data every tick (or on
 *   dependency invalidation); returns fresh expressions, no side effects
 *   (entity filters, behavior `score`/`condition`, progress-bar `min`/`max`/
 *   `value` bindings, track-position lambdas).
 * - **event callback** — fires on a user/runtime event (UI `onClick`, drag
 *   start/end, hover windows).
 * - **lazy composition** — runs while the enclosing lambda builds its
 *   expression graph, receiving expression NODES (not values); the resulting
 *   graph is what the runtime evaluates at commit time (`map`, `forEach`,
 *   `ifTrue`/`ifFalse`/`or` branch callbacks, blueprint `makeList` at
 *   generation time).
 *
 * Consequences:
 * - Don't keep mutable state in module scope — the entry runs once, so state
 *   would be shared across ticks; state belongs to entities/effects.
 * - Values built during the entry (expressions, blueprints) are structure,
 *   not results: evaluation happens lazily, at the runtime's commit time.
 */
export type ModuleEntrypoint = (hostApi:HostApi) => void;
