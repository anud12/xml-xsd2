import {ConditionReadOnlyExpressionApi} from "./primitives/conditionExpression";
import {NumberReadOnlyExpressionApi} from "./primitives/numberExpression";
import {StringReadOnlyExpression, StringReadOnlyExpressionApi} from "./primitives/stringExpression";
import {StringBlueprintApi} from "./primitives/stringBlueprint";
import {NumberBlueprintApi} from "./primitives/numberBlueprint";
import {EntityBlueprintApi} from "./primitives/entityBlueprint";
import {AreaExpressionApi} from "./primitives/areaExpression";
import {ListReadOnlyExpressionApi} from "./primitives/ListExpression";
import {MaybeReadOnlyExpressionApi} from "./primitives/maybeExpression";
import {TemporalExpressionApi} from "./primitives/temporalExpression";
import {SetEffectFunction, EffectReadOnlyExpression} from "./dataExpression/Effect";
import {EntityDeclaration, EntityReadOnlyExpression} from "./dataExpression/Entity";
import {SectorSide, GridReadOnlyExpression} from "./dataExpression/Sector";
import {NumberMapReadOnlyExpressionApi} from "./numberMap";
import {TextMapReadOnlyExpressionApi} from "./textMap";
import {SetActionFunction} from "./dataExpression/action";
import {UiApi} from "./ui/Ui";
import {SpriteResource} from "./texture/SpriteResource";
import {SpriteMap, MapLayerBinding} from "./texture/SpriteMap";
import {SetAnimationFunction, GetAnimationFunction} from "./dataExpression/animation/AnimationRegistration";
import {AutonomyApi} from "./autonomy";
import {BehaviorReadOnlyExpression} from "./dataExpression/behavior";
import {ExtensionsApi} from "./dataExpression/entityExtensions";

/**
 * Module-facing runtime surface.
 *
 * Lifecycle (see {@link ModuleEntrypoint}): the entry runs ONCE — every
 * `hostApi.runtime.*` call here records a declaration into the runtime's IR.
 * The lambdas handed to these APIs carry their own per-lambda intent (one-shot
 * declaration / commit-time body / per-tick query / event callback / lazy
 * composition), documented on each type.
 *
 * World/sector namespace: `world.sectorGrid(id)` declares a named grid.
 * Sectors attach to a grid via an entity's optional `sector` field.
 */
export type WorldApi = {
  /** Declares a named sector grid and returns a {@link GridReadOnlyExpression} reference to it. */
  sectorGrid: (id: StringReadOnlyExpression) => GridReadOnlyExpression,
}

/**
 * The top-level host API surface exposed to modules.
 */
export type HostApi = {
  /** UI-related APIs for panels, textures, and animations. */
  ui: UiApi,
  /** World/sector namespace for declaring named sector grids. */
  world: WorldApi,
  /** Runtime APIs for entities, effects, actions, and events. */
  runtime: {
    condition: ConditionReadOnlyExpressionApi,
    number: NumberReadOnlyExpressionApi,
    string: StringReadOnlyExpressionApi,
    stringBlueprint: StringBlueprintApi,
    numberBlueprint: NumberBlueprintApi,
    entityBlueprint: EntityBlueprintApi,
    extensions: ExtensionsApi,
    /** Collision area factory (entity-local, center-anchored polygons). */
    area: AreaExpressionApi,
    /** Literal list constructor (used e.g. by the pathfinding `getArea` lambda). */
    list: ListReadOnlyExpressionApi,
    maybe: MaybeReadOnlyExpressionApi,
    temporal: TemporalExpressionApi,

    numberMap: NumberMapReadOnlyExpressionApi,
    textMap: TextMapReadOnlyExpressionApi,

    /** Declare an entity (or group, when entityListMap is present). */
    setEntity: (declaration: EntityDeclaration) => EntityReadOnlyExpression;

    /**
     * Links two sector openings into an explicit portal. Each opening names its
     * sector entity, its local cell `[x, y]`, and the boundary side (`"N"|"E"|"S"|"W"`).
     */
    linkOpening: (
      a: { sector: EntityReadOnlyExpression, cell: [number, number], side: SectorSide },
      b: { sector: EntityReadOnlyExpression, cell: [number, number], side: SectorSide },
    ) => void;

    /**
     * Sets (creates or updates) a named behavior (priority/utility policy) for entities to attach.
     * Lambda intents: `condition` / `score` are **per-invalidation queries**;
     * `do` is a **one-shot declaration** baked into the behavior IR at
     * registration (see behavior.d.ts).
     */
    setBehavior: (arguments: {
      name: StringReadOnlyExpression;
      priority?: Array<{
        label?: string;
        condition?: (entity: EntityReadOnlyExpression) => any;
        utility?: Array<{
          label?: string;
          score?: (entity: EntityReadOnlyExpression) => any;
          do?: (ctx: any) => any;
        }>;
      }>;
    }) => BehaviorReadOnlyExpression;

    /** Sets (creates or updates) an effect handler in the runtime. */
    setEffect: SetEffectFunction,
    /** Sets (creates or updates) an action handler in the runtime. */
    setAction: SetActionFunction,
    /** Sets (creates or updates) an animation with the given name and frame definitions. */
    setAnimation: SetAnimationFunction,
    /** Returns the animation registration for the given name and duration configuration. */
    getAnimation: GetAnimationFunction,

    /** Emits a registered event (an {@link EffectReadOnlyExpression} reference). The `arguments` must match the effect's declared `prepare` input. */
    emitEvent: <Input, Output>(effect: EffectReadOnlyExpression<Input, Output>, arguments: Input) => void
    /** Logs a string message to the runtime log. */
    log:(string:string) => void;

    /** Registers a reactive autonomy state machine on an entity. */
    setAutonomy: AutonomyApi["setAutonomy"];
  }
}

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
 * - **event callback** — fires on a user/runtime event (UI `onInputWhileHovered`, drag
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
