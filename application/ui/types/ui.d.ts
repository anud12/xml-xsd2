// Canonical .ui type contracts (Phase 0 spine).
// Supersedes application/suite/types/ui (retirement in TASK-2026-08-24-013).

import type { UiPanelOptions } from '../../module_types/ui/Ui';

export interface UiDivisionOptions {
  [option: string]: unknown;
}

export interface UiNode {
  id: string;
  kind: 'division' | 'text';
  children: string[];
  options?: UiDivisionOptions;
  value?: string;
}

export interface UiContainerEntity {
  id: string;
  index: number;
  /** Selects one of the entity's declared areas for rendering: a live handle
   * that serializes to the area's point list ([[x, y], ...]), or null when the
   * entity declares no such area (the engine then draws a 1x1 fallback). */
  polygon(name: string): Array<[number, number]> | null;
}

export type UiTexture = { animation: unknown; fill: { width: 'stretch' | 'fit' | 'tile'; height: 'stretch' | 'fit' | 'tile'; keepAspectRatio?: boolean }; nineSlice?: unknown };

export type UiOverflow = {
  width: 'show' | 'scroll'; height: 'show' | 'scroll'; barSize: number;
  texture: { track: UiTexture; grabber: UiTexture };
};

export type UiTrackEntity = string | { id: string };
export type UiTrackEntityProxy = {
  id: string;
  number_map: { get(key: string): { orElse(fallback: number): number } };
  text_map: { get(key: string): { orElse(fallback: string): string } };
};
export type UiTrackDefValue = number | { length?: number; name?: string };
export type UiTrackAxisFunction = (entity: UiTrackEntityProxy) => Record<number, UiTrackDefValue>;
export type UiTrackViewPosition = {
  x: (entity: UiTrackEntityProxy) => number;
  y: (entity: UiTrackEntityProxy) => number;
  spanX?: (entity: UiTrackEntityProxy) => number;
  spanY?: (entity: UiTrackEntityProxy) => number;
};
/** A division nested under a window, with an explicit view size. */
export type UiTrackViewOptions = {
  panel: { width: number; height: number; background?: UiTexture | string; resize?: boolean; overflow?: UiOverflow };
  trackView?: {
    columns?: UiTrackAxisFunction;
    rows?: UiTrackAxisFunction;
    defaultTrackLength?: number;
    /** Texture for unoccupied declared cells. */
    /** Per-empty-cell texture, re-evaluated each tick. column/row are signed track keys. Return null to leave the cell blank. */
    emptyCell?: (ctx: { column: number; row: number }) => UiTexture | null;
    /** Header cross extent: height on top/bottom, width on left/right; main extent is the track length. */
    /** Required when an axis is declared. */
    headerLength: number;
    /** Default texture; required when an axis is declared. */
    headerBackground: UiTexture | string;
    /** Context name and length are static declaration defaults, not entity-bound values.
     * Labels resolve in order: user nameOverride, override label, track name, index. */
    overrideColumnHeaders?: (ctx: { column: number; name: string; length: number }) => { label?: string; background?: UiTexture | string } | null;
    /** Context name and length are static declaration defaults, not entity-bound values.
     * Labels resolve in order: user nameOverride, override label, track name, index. */
    overrideRowHeaders?: (ctx: { row: number; name: string; length: number }) => { label?: string; background?: UiTexture | string } | null;
  };
};
export interface UiTrackViewHandle {
  id: string; value: string;
  addChild(child: unknown): UiTrackViewHandle;
}
export interface UiTrackContextApi {
  /** Read the current entity number value during expansion. */
  numberValue(entity: string, key: string, fallback: number): number;
  add(entity: UiTrackEntity, position: UiTrackViewPosition, panel?: UiPanelOptions['panel']): UiTrackViewHandle;
}

export interface UiFactories {
  /** The only layout node. Returns the node id. */
  div(id: string, options: UiDivisionOptions | undefined, children: string[]): string;
  /** A leaf rendering a string value. Returns the node id. */
  text(id: string, value: string): string;
  /**
   * A sized view of one named group list (a real window node): the engine
   * places each member on its cell every tick, and the render lambda declares
   * the item windows to place per entity and returns their node ids as a list.
   * Each item keeps the geometry it declares; the engine translates the item's
   * `panel.areaOutline` polygons into view-local space. Returns the view node id.
   */
  areaOutlineView(name: string, args: { group: string; list: string; panel: { width: number; height: number } }, render: (entity: UiContainerEntity, index: number) => string[]): string;
  trackView(name: string, args: UiTrackViewOptions, render: (ctx: UiTrackContextApi) => UiTrackViewHandle[]): UiTrackViewHandle;
  entityList(name: string, args: { group: string; list: string }, render: (entity: UiContainerEntity) => string | string[]): string;
  /**
   * A filter-sourced view (not a node): the handle stringifies to a
   * `$$entityView:` marker embeddable in a window/panel's children; expansion
   * evaluates the filter over every entity and splices the render's items in
   * at the marker (sites beyond the first get cloned item subtrees).
   */
  entityView(name: string, args: { filter: unknown }, render: (entity: UiContainerEntity, index: number) => string[]): string;
}

export interface UiTransport {
  registerNode(node: UiNode): void;
  emitDelta(delta: UiDelta): void;
  readClientState(): UiClientState;
  resolveResource(name: string): string;
}

export interface UiClientState {
  clientId: string;
  actor: string | null;
  values: Record<string, unknown>;
}

export interface UiDelta {
  ops: UiDeltaOp[];
}

export type UiDeltaOp =
  | { op: 'add'; node: UiNode }
  | { op: 'update'; node: UiNode }
  | { op: 'remove'; id: string };
