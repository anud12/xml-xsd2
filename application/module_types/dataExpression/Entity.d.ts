import {StringReadOnlyExpression} from "../primitives/stringExpression";
import {ListReadOnlyExpression} from "../primitives/ListExpression";
import {NumberReadOnlyExpression} from "../primitives/numberExpression";
import {MaybeReadOnlyExpression} from "../primitives/maybeExpression";
import {Expression} from "../Expression";
import {EntityFilter} from "../EntityFilter";
import {ConditionReadOnlyExpression} from "../primitives/conditionExpression";
import {EventApplyContext, EventPrepareContext} from "./Effect";
import {ActionContext} from "./action/common";
import {Vector2Blueprint, Vector2ReadOnlyExtensionExpression, Vector2EffectExtensionExpression, EntityExtensionsView} from "./entityExtensions";
import {PathfindingBlueprint, PathfindingReadOnlyExtensionExpression, PathfindingEffectExtensionExpression} from "./pathfindingExtensions";
import {CollisionBlueprint, CollisionReadOnlyExtensionExpression} from "./collisionExtensions";

/** Any runtime extension blueprint family (see entityExtensions.d.ts and the per-family collisionExtensions.d.ts / pathfindingExtensions.d.ts). */
export type ExtensionBlueprint = Vector2Blueprint | PathfindingBlueprint | CollisionBlueprint;

/**
 * Per-family ops map: pathfinding blueprints (tagged `__family: 'pathfinding'`)
 * resolve to the pathfinding ops; collision blueprints (tagged
 * `__family: 'collision'`) resolve to the collision ops; every other
 * blueprint — vector2 and legacy manual ones — keeps the vector2 ops
 * unchanged. No family has action-phase mutation ops (actions only emit
 * effects): the action view carries the read ops of its family. The
 * COLLISION family is all-read in every phase (decision 12 — collision is
 * query + contact; movement is pathfinding-only), so its effect view carries
 * the same read-only ops type.
 */
export type ReadOnlyExtensionOpsFor<B extends ExtensionBlueprint> = B extends CollisionBlueprint ? CollisionReadOnlyExtensionExpression : B extends PathfindingBlueprint ? PathfindingReadOnlyExtensionExpression : Vector2ReadOnlyExtensionExpression;
export type EffectExtensionOpsFor<B extends ExtensionBlueprint> = B extends CollisionBlueprint ? CollisionReadOnlyExtensionExpression : B extends PathfindingBlueprint ? PathfindingEffectExtensionExpression : Vector2EffectExtensionExpression;
export type ActionExtensionOpsFor<B extends ExtensionBlueprint> = B extends CollisionBlueprint ? CollisionReadOnlyExtensionExpression : B extends PathfindingBlueprint ? PathfindingReadOnlyExtensionExpression : Vector2ReadOnlyExtensionExpression;

export type EntityExpressionApi = {
  /** Create an empty entity builder */
  create: () => EntityReadOnlyExpression,

  /** Optional rule registration helpers (follow repository pattern) */
  asRule?: (ruleName: string, expr: EntityReadOnlyExpression) => EntityExpressionApi,
  getRule?: (ruleName: string) => EntityReadOnlyExpression,

  type: EntityExpressionType,
}

import {SectorDeclaration} from "./Sector";
import {BehaviorReadOnlyExpression} from "./behavior";

export type EntityDeclaration = {
  id: StringReadOnlyExpression;
  /** Intrinsic numbers including x/y, spanX/spanY, or group sizeX/sizeY. */
  numberMap?: Record<string, number | NumberReadOnlyExpression>;
  /** Intrinsic strings including optional position key names, alignment and bounds rule metadata. */
  stringMap?: Record<string, string | StringReadOnlyExpression>;
  /** Named, implicitly closed polygons in entity-local units (y down). */
  polygons?: Record<string, [number, number][]>;
  /** The group role: ordered, named lists of entity references, with no placement. */
  entityListMap?: Record<string, readonly EntityReadOnlyExpression[]>;
  behavior?: BehaviorReadOnlyExpression;
  sector?: SectorDeclaration;
}

export type EntityExpressionType = {
  // marker for dynamic HostApi typing
}

/** A named relationship list with entity-specific filtering. */
export type EntityListReadOnlyExpression = ListReadOnlyExpression<EntityReadOnlyExpression> & {
  /** Return matching members in declaration order; chainable and empty on no match. */
  findBy: (filter: EntityFilter) => EntityListReadOnlyExpression;
  /** True if at least one member matches; false for an absent or empty list. */
  hasEntity: (filter: EntityFilter) => ConditionReadOnlyExpression<Expression>;
};

export type EntityReadOnlyExpression = Expression & {
  withReadOnlyExtensions: <K extends ExtensionBlueprint>(blueprints: K[]) => EntityReadOnlyExpression & EntityExtensionsView<K, ReadOnlyExtensionOpsFor<K>>;
  withEffectExtensions: <K extends ExtensionBlueprint>(context: EventPrepareContext | EventApplyContext, blueprints: K[]) => EntityReadOnlyExpression & EntityExtensionsView<K, ReadOnlyExtensionOpsFor<K>>;
  withActionExtensions: <K extends ExtensionBlueprint>(context: ActionContext, blueprints: K[]) => EntityReadOnlyExpression & EntityExtensionsView<K, ActionExtensionOpsFor<K>>;
  /** Compare two references by entity identity. */
  isSameEntity: (other: EntityReadOnlyExpression) => ConditionReadOnlyExpression<EntityReadOnlyExpression>;
  /** Read a named membership list, in declaration order. */
  members: (name: string) => EntityListReadOnlyExpression;
  /**
   * Reverse relation: the owner entities that contain THIS entity in a named list
   * whose key passes `keyTest`, as a read-only entity list of the OWNERS (bare
   * entities). Scan-based (storage is forward-only) — O(all entities × list sizes)
   * per candidate; a reverse index may be added later without API change.
   *
   * `keyTest` receives the list key as a StringReadOnlyExpression (isContainingExactly,
   * isContaining, ...) and must yield a condition. Intent: **per-evaluation query** —
   * the runtime invokes it per (owner, key) while resolving the relation, not during
   * the declaration pass.
   * Owners are deduped by id (an owner qualifying via two different keys appears once)
   * and ordered by id ascending. A keyTest that throws or yields a malformed condition
   * is caught and treated as falsy for that key. No qualifying owner yields an empty
   * list (not an error). Chain .findBy / .hasEntity on the result to test the owners.
   */
  parentsInKey: (
    keyTest: (key: StringReadOnlyExpression) => ConditionReadOnlyExpression<Expression>,
  ) => EntityListReadOnlyExpression;
  /** The entity's id as a StringReadOnlyExpression (isContainingExactly, isContaining, ...). */
  id: StringReadOnlyExpression;
  /** The entity's number_map accessor (keyed lookups returning MaybeReadOnlyExpressions). */
  number_map: { get: (key: string | StringReadOnlyExpression) => MaybeReadOnlyExpression<NumberReadOnlyExpression> };
  /** The entity's string_map accessor (keyed lookups returning MaybeReadOnlyExpressions). */
  string_map: { get: (key: string | StringReadOnlyExpression) => MaybeReadOnlyExpression<StringReadOnlyExpression> };
  /** Selects one of the entity's declared areas for rendering: a live handle
   * that serializes to the area's point list ([[x, y], ...]), or null when the
   * entity declares no such area. Geometry, not a filter value, so it carries
   * no expression combinators. */
  polygon: (name: string) => Array<[number, number]> | null;
  /**
   * The entities inside one *named* area of this entity. The area name is
   * required: it is resolved first, then the containment/overlap test runs.
   * Only peers in a shared named list are considered (areas
   * have no global space); the entity itself is excluded; the result is
   * deduped by id and ordered by id ascending. An entity with no such area
   * yields an empty list (not an error).
   */
  getEntitiesInsideArea: (areaName: string | StringReadOnlyExpression) => ListReadOnlyExpression<EntityReadOnlyExpression>
}

/**
 * A mutable reference to an entity, returned by `EventApplyContext.getMutableEntityBy`.
 * Extends the read-only expression with in-place map mutation. Available only
 * during the `apply` phase.
 */
export type EntityMutableExpression = Omit<EntityReadOnlyExpression, "withReadOnlyExtensions" | "withEffectExtensions" | "withActionExtensions"> & {
  withReadOnlyExtensions: <K extends ExtensionBlueprint>(blueprints: K[]) => EntityMutableExpression & EntityExtensionsView<K, ReadOnlyExtensionOpsFor<K>>;
  withEffectExtensions: <K extends ExtensionBlueprint>(context: EventPrepareContext | EventApplyContext, blueprints: K[]) => EntityMutableExpression & EntityExtensionsView<K, EffectExtensionOpsFor<K>>;
  withActionExtensions: <K extends ExtensionBlueprint>(context: ActionContext, blueprints: K[]) => EntityMutableExpression & EntityExtensionsView<K, ActionExtensionOpsFor<K>>;
  /** Add to a declared list without duplicating the member; return the group as a read-only expression. */
  addMember: (list: string, member: EntityReadOnlyExpression) => EntityReadOnlyExpression;
  removeMember: (list: string, entity: EntityReadOnlyExpression) => EntityMutableExpression;
  /** The entity's number_map accessor with in-place mutation. */
  number_map: EntityReadOnlyExpression["number_map"] & {
    put: (key: string | StringReadOnlyExpression, transform: (current: MaybeReadOnlyExpression<NumberReadOnlyExpression>) => MaybeReadOnlyExpression<NumberReadOnlyExpression>) => EntityMutableExpression;
    remove: (key: string | StringReadOnlyExpression) => EntityMutableExpression;
  };
  /** The entity's string_map accessor with in-place mutation. */
  string_map: EntityReadOnlyExpression["string_map"] & {
    put: (key: string | StringReadOnlyExpression, transform: (current: MaybeReadOnlyExpression<StringReadOnlyExpression>) => MaybeReadOnlyExpression<StringReadOnlyExpression>) => EntityMutableExpression;
    remove: (key: string | StringReadOnlyExpression) => EntityMutableExpression;
  };
}
