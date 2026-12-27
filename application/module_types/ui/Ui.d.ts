import {NumberReadOnlyExpression} from "../primitives/numberExpression";
import {StringReadOnlyExpression} from "../primitives/stringExpression";
import {EntityReadOnlyExpression} from "../dataExpression/Entity";
import {AnimationReadOnlyExpression, GetAnimationFunction} from "../dataExpression/animation/AnimationRegistration";
import {SpriteResource} from "../texture/SpriteResource";
import {SpriteMap, MapLayerBinding} from "../texture/SpriteMap";
import {GridReadOnlyExpression} from "../dataExpression/Sector";
import {ActionReadOnlyExpression} from "../dataExpression/action/no-input-action";
import { DraggableOptions, DroppableOptions, DragAndDropChannelFunction } from "./dragdrop";
import { EmitUiSetter, SetUiSlot, UiSlotValue } from "./slot";
import { ConditionReadOnlyExpression } from "../primitives/conditionExpression";
import { Expression } from "../Expression";

/**
 * A raw node id string.
 */
export type UiNodeId = string;

/**
 * Configuration for `ui.setFont`: registers a font file from the archive and
 * returns a reference handle usable on `text`/`field` nodes.
 */
export type UiFontConfig = {
  /** Archive-relative path to the .ttf file. */
  file: string;
  /** Font size in logical units. */
  size: number;
  /** Text color as a CSS hex string, e.g. "#FF0000". */
  color: string;
};

/**
 * The handle returned by `ui.setFont`. Pass it (or its name string) as the
 * `fontRef` argument to `ui.text` / `ui.field`.
 */
export type UiFontReference = {
  readonly name: string;
  readonly value: string;
  toString(): string;
  toJSON(): string;
};

/**
 * The *Expression handle a ui factory returns for the node it registered —
 * the same object shape as the handles returned by `setAnimation` or
 * `world.sectorGrid`. It carries the node id on `.id`/`.value` and
 * stringifies back to it (`toString`/`toJSON`), so it flows into any
 * id-accepting slot (a parent's `children`, `binding.entity`,
 * `args.group`) or is used where a plain id string is expected.
 */
export type UiNodeExpression = {
  readonly id: string;
  readonly value: string;
  toString(): string;
  toJSON(): string;
};

/**
 * A reference to a node usable anywhere a child is expected: a raw
 * {@link UiNodeId} string or the {@link UiNodeExpression} handle a factory
 * returned. The common child type shared by every parent component.
 */
export type UiChildRef = UiNodeId | UiNodeExpression;

/**
 * A list of children: the `children` parameter of panel/window, and the
 * render return of entityList.
 */
export type UiChildren = UiChildRef[];

/**
 * The *Expression handle returned by the child-list components
 * (`panel`/`window`): the common node handle plus `addChild`, which
 * appends a child to the node's children list after the node was created
 * (the child is a raw id or another expression handle). Returns the same
 * handle, so calls can be chained.
 */
export type UiParentExpression = UiNodeExpression & {
  addChild: (child: UiChildRef) => UiParentExpression;
};

/**
 * Per-axis paint rule: `"stretch"` scales the texture to fill that axis
 * (distorting when the two axes use different scales) or, with
 * `keepAspectRatio`, scales uniformly and clips; `"tile"` repeats the texture
 * at the scale set by the stretch axis (native pixel size when both axes tile);
 * `"fit"` scales uniformly to avoid overflow on that axis (contain), centered.
 */
export type TextureFillAxis = "stretch" | "tile" | "fit";

/**
 * The paint rule for a texture: one entry per axis. The stretch axis(es) set
 * the scale; the tile axis(es) repeat at that scale; the fit axis(es) cap the
 * uniform scale to avoid overflow (centered/letterboxed). Both tile = native
 * pixel size. `keepAspectRatio` makes the scale uniform (stretch axes clip,
 * tile axes may letterbox) instead of per-axis.
 */
export type TextureFill = {
  width: TextureFillAxis;
  height: TextureFillAxis;
  keepAspectRatio?: boolean;
};

/**
 * 9-slice scaling geometry (en.wikipedia.org/wiki/9-slice_scaling): the slice
 * margins in px. Purely additive to {@link TextureFill}, which remains the
 * paint rule for the edges and the center — `nineSlice` only adds the slice
 * boundaries (the four corners are fixed at `width`×`height`). A frame/border
 * is a nine-slice whose source center is transparent, so the center paints
 * nothing.
 */
export type NineSlice = {
  width: number;
  height: number;
};

/**
 * A texture: what to paint + how to paint it. The single shape every textured
 * ui slot accepts (background, border, hover outline/background, progress
 * fill/track, screen). Replaces the old `UiBackground = AnimationReadOnlyExpression |
 * SpriteResource` union — a still image is a one-frame animation registration
 * and sprite maps are reachable only through animation frames.
 */
export type UiTexture = {
  /** What to paint: a registered animation — the `setAnimation`/`getAnimation`
   * handle, or a `{name}` ref. The engine resolves the registration's
   * frames/duration/loop live every tick. */
  animation: AnimationReadOnlyExpression;
  /** How to paint: required, per axis. */
  fill: TextureFill;
  /** Optional 9-slice geometry. */
  nineSlice?: NineSlice;
};

/**
 * A panel background: the unified {@link UiTexture} shape.
 */
export type UiBackground = UiTexture;


/**
 * Grid layout tracks. Modules use either weighted columns or explicit scale
 * tracks; the host consumes whatever shape the renderer supports.
 */
export type UiTrack = { scale?: number; weight?: number; min?: number; max?: number };

/**
 * Alignment preset options for content inside a panel.
 * Determines where text or numbers are positioned within the panel bounds.
 */
export type AlignOption = "top"
  | "top-left"
  | "top-right"
  | "center"
  | "center-left"
  | "center-right"
  | "bottom"
  | "bottom-left"
  | "bottom-right";

export type UiLayout = {
  columns?: UiTrack[];
  rows?: UiTrack[];
  rowFirst?: boolean;
  reverse?: boolean;
  gap?: { row?: number; column?: number };
  /**
   * The group this layout's cell grid maps to for click->cursor
   * resolution (the "board" pattern): a click resolves to a group cell
   * from the group's sizeX/sizeY, independent of the layout tracks.
   */
  group?: EntityReadOnlyExpression;
} | "column" | "row";

/**
 * Per-axis overflow handling value: `"show"` (content overflows the panel/list
 * bounds, no scrolling) or `"scroll"` (the content becomes scrollable along
 * that axis when it overflows).
 */
export type UiOverflowAxis = "show" | "scroll";
/**
 * The overflow option: per-axis handling, the scrollbar thickness, and the
 * scrollbar appearance. Each axis is `"show"` (content overflows the panel/list
 * bounds, no scrolling) or `"scroll"` (the content becomes scrollable along that
 * axis when it overflows). `barSize` is the scrollbar thickness in logical px;
 * the content viewport is reduced by it on each scrolling axis, so declared
  * size = viewport + bar. `texture` is required: the two textures that paint
  * the scrollbar — `track` (the bar the grabber slides on) and `grabber` (the
  * draggable part), each a {@link UiTexture}.
  */
export type UiOverflow = {
  width: UiOverflowAxis;
  height: UiOverflowAxis;
  barSize: number;
  /** Custom textures for the scrollbar. */
  texture: {
    /** Texture of the track (the bar the grabber slides on). */
    track: UiTexture;
    /** Texture of the grabber (the draggable part). */
    grabber: UiTexture;
  };
};

export type WindowReference = { readonly id: string };
export type UiNodeReference = { readonly id: string };
/** Cursor and node rectangle are in global canvas coordinates. */
// cell is resolved by the same group-grid resolver as clicks, or null for non-group nodes.
export type UiHoverContext = { window: WindowReference; node: UiNodeReference; cursor: { x: number; y: number }; rect: { x: number; y: number; width: number; height: number }; cell: { x: number; y: number } | null };
/** A window's usual options and child references, without a caller-supplied id. */
export type WindowDeclaration = { options?: UiWindowOptions; children?: UiChildren };
export type UiHoverOptions = {
  texture?: UiTexture;
  background?: UiTexture;
  thickness?: number;
  emitAction?: ActionReadOnlyExpression;
  stopPropagation?: boolean;
  /** Intent: **event callback** — invoked by the runtime while the cursor hovers the node; not part of the declaration pass. Return null for no hover window. */
  window?: (ctx: UiHoverContext) => WindowDeclaration | null;
};

/**
 * Options for the positioned/decorated ui panel surface (window or division).
 * The panel configuration is nested under a required `panel` key. The
 * positioning/size fields (x/y/width/height/anchor) only take effect on window
 * nodes — divisions are flow containers placed by their parent's layout. The
 * host passes it through as the node's `options.panel` (the renderer reads
 * `panel.*`). A `panel.overflow`, when present, requires `width`, `height`,
 * and `barSize`.
 */
export type UiWindowOptions = UiPanelOptions & {
  /**
   * Window title: drawn as a title strip across the top of the window with
   * the text centered, and makes the window draggable by the strip
   * (native-window style). Window concept — divisions never get a title strip.
   * On a `resizable` window the edge/corner resize hit zones keep precedence
   * over the strip.
   */
  /** Window title strip configuration. */
  title?: {
    /** Title text shown centered in the 20px strip. */
    name: string;
    /** Strip background — REQUIRED; the same texture api as `background`. */
    background: UiTexture;
  };
  /** Per-window camera behaviors. Each behavior is opt-in and combines independently. */
  camera?: {
    /** Enable drag panning (mode chosen by client options: grab map or steer camera). */
    pan?: boolean;
    /** Pan this window with the player's directional bindings while it owns keyboard focus. */
    keyboardPan?: boolean;
    /** Wheel zoom anchor; omit to leave zoom disabled. */
    zoom?: "pointerAnchor" | "viewportCenterAnchor";
    /** Edge panning at the window's own edges: while the pointer is inside the window near one of its edges, the content pans away from it (also requires the player's edge-pan toggle). */
    edgePan?: boolean;
    /** In-plane rotation bound through player options. */
    rotate?: boolean;
    /** View constraint. Omit to leave the view unconstrained. */
    limit?: {
      overscroll: "allowOutside" | "keepInside";
      /** Finite, non-negative viewport-logical pixels (constant across zoom levels). */
      offset: number;
    };
  };
};

export type UiPanelOptions = {
  panel: {
    /** Key used to pin or unpin a transient window (Godot key name, e.g. "P" or "F1"). */
    pinnable?: { key: string };
    /** Position relative to another node or to the global cursor. */
    position?: { link?: { target: string; anchor?: string; selfAnchor?: string; offset?: { x?: number; y?: number } }; cursor?: { offset?: { x?: number; y?: number } } };
    /**
     * Panel x position in window-local logical units, as a
     * NumberReadOnlyExpression (e.g. `number.of(10)` or an entity-bound read
     * such as `hero.number_map.get("px").orElse(number.of(0))`). The engine
     * evaluates the expression every tick and stamps the resolved number into
     * the panel's position. A missing or throwing expression falls back to
     * the declared or default geometry; a user drag wins until the window is
     * recreated.
     */
    x?: NumberReadOnlyExpression;
    /** Panel y position; same semantics as {@link UiPanelOptions.panel.x}. */
    y?: NumberReadOnlyExpression;
    /**
     * Panel width in window-local logical units, as a
     * NumberReadOnlyExpression (e.g. `number.of(10)` or an entity-bound read
     * such as `hero.number_map.get("w").orElse(number.of(10))`). The engine
     * evaluates the expression every tick and stamps the resolved number into
     * the panel's geometry. Static geometry is written as `number.of(n)`;
     * a missing or throwing expression falls back to the declared or default
     * value; a user drag-resize wins until the window is recreated.
     */
    width?: NumberReadOnlyExpression;
    /** Panel height; same semantics as {@link UiPanelOptions.panel.width}. */
    height?: NumberReadOnlyExpression;
    anchor?: "top-left" | "top" | "top-right" | "center-left" | "center" | "center-right" | "bottom-left" | "bottom" | "bottom-right" | { x?: number; y?: number };
    /** Anchor the first declared child window by matching its corresponding
     * point to this parent's point (e.g. center subtracts half its size).
     * Other children and non-positioned first children are unaffected. A
     * child x or y or user-dragged position wins; otherwise this overrides
     * the child's own anchor. */
    anchorChild?: "top-left" | "top" | "top-right" | "center-left" | "center" | "center-right" | "bottom-left" | "bottom" | "bottom-right";
    align?: AlignOption;
    background?: UiTexture | (() => UiTexture);
    /** Border texture and nine-slice margin. When present, both fields are required. */
    border?: {
      texture: UiTexture;
      width: number;
      /** Where the border is drawn relative to the declared size. Default
       * "inside". "inside": the window keeps its declared width/height and
       * the content area is inset by `width` on each side. "outside": the
       * content keeps its declared size and the window grows by `width` on
       * each side. Window concept — no effect on divisions. */
      placement: "inside" | "outside";
      /** Per-axis user drag-resize; the border's outer edge is the manipulation boundary; hit thickness equals border.width. */
      resize?: {
        horizontal?: boolean;
        vertical?: boolean;
        keepAspectRatio?: boolean;
      };
    };
    onHover?: UiHoverOptions;
    /** Intent: **event callback** — declared here once, invoked by the runtime on every input event that lands on the panel while the pointer hovers it (mouse button presses/releases, mouse motion, and key events). The triggering event is carried on `ctx.input` as a declarative input surface (modeled after Godot's InputEvent classes): every field is a runtime expression, and the reaction is built with the short `ctx.onInput(...)` combination API —
     * ```ts
     * ctx.onInput([
     *   (i) => i.type.isMouseButton().pressed,
     * ]).execute((i) => { ctx.emitAction(myAction, { x: i.cursor.getX() }); })
     * ```
     * The legacy forms are accepted as well and keep the press-only onClick
     * intent (the JS-handler form is the only one that sees release and
     * motion): a bare action name (the string form) and a `{ steps }` plan
     * (each step emits its named action on press). */
    onInputWhileHovered?: ((ctx: UiInputContext) => void) | string | { steps: [UiInputPlanStep, ...UiInputPlanStep[]] };
    layout?: UiLayout;
    /**
     * Per-axis overflow handling for the flow content (see {@link UiOverflow}).
     * Requires `width`, `height`, `barSize` (the scrollbar thickness), and
     * `texture` (the scrollbar track/grabber textures).
     */
    overflow?: UiOverflow;
    /**
     * The polygons to draw over the item, each as a solid outline (line color
     * + thickness) and a translucent rgba body. Modules declare this list on a
     * container-view item (one entry per polygon, each selecting a named area
     * via `entity.polygon(name)`); the engine translates the points into
     * view-local logical units every tick and rewrites this key into
     * `{ polygons: [{ points, ... }] }` for the renderer. An entry whose
     * polygon resolves to null (the entity declares no such area) gets a 1x1
     * rectangle fallback.
     */
    areaOutline?: {
      /** The area's vertices in the entity's local space — a polygon handle from
       * `entity.polygon(name)` — implicitly closed; `null` draws a 1x1 fallback. */
      polygon: Array<[number, number]> | null;
      /** Outline line color as [r, g, b, a] in 0..1 (default red). */
      color?: [number, number, number, number];
      /** Body fill color as [r, g, b, a] in 0..1 (default green). */
      bodyColor?: [number, number, number, number];
      /** Outline line thickness in logical units (default 2). */
      thickness?: number;
    }[];
    /** Marks this panel as a drag source. See {@link DraggableOptions}. */
    draggable?: DraggableOptions;
    /** Marks this panel as a drop target. See {@link DroppableOptions}. */
    droppable?: DroppableOptions;
  }
};

/**
 * Context handed to a panel's onInputWhileHovered handler.
 */
export type UiInputContext = {
  emitAction: (action: ActionReadOnlyExpression, args?: Record<string, unknown>) => void;
  emitSetter: EmitUiSetter;
  /** Everything about the triggering input: the declarative surface over the Godot-modeled event (see {@link UiInputSurface}). */
  input: UiInputSurface;
  /** Declarative combination entry point — the short form of the handler's reaction: applies the entity-filter rule (a predicates array, or a `{filters|and|or|not}` combination) against the input and returns a guard whose `execute` branch reacts to it. */
  onInput: (combination: UiInputPredicate[] | UiInputCombination) => UiInputGuard;
};

/**
 * A vector-valued input field (position / globalPosition / relative /
 * velocity / …): an x/y pair of number expressions.
 */
export type UiInputVector = {
  x: NumberReadOnlyExpression;
  y: NumberReadOnlyExpression;
};

/** Event-kind names, modeled after Godot's InputEvent classes. */
export type UiInputEventKind = "InputEventMouseButton" | "InputEventMouseMotion" | "InputEventKey";

/**
 * The event's `type` field. Instead of asserting the raw kind string, each
 * kind has its own test function — one per {@link UiInputEventKind} element.
 * Each always returns its view: the kind-match condition (usable directly as
 * a predicate) plus every assertion available for that kind.
 */
export type UiInputType = {
  /** Assertions for a mouse-button event; always returns the view. */
  isMouseButton: () => UiInputMouseButtonView;
  /** Assertions for a mouse-motion event; always returns the view. */
  isMouseMotion: () => UiInputMouseMotionView;
  /** Assertions for a key event; always returns the view. */
  isKey: () => UiInputKeyView;
};

/** Assertions available for a mouse-button event (InputEventMouseButton).
 * The view itself is the kind-match condition; boolean assertions are
 * conjoined with it. */
export type UiInputMouseButtonView = ConditionReadOnlyExpression<Expression> & {
  /** Press (conjoined with the kind match). */
  pressed: ConditionReadOnlyExpression<Expression>;
  doubleClick: ConditionReadOnlyExpression<Expression>;
  canceled: ConditionReadOnlyExpression<Expression>;
  buttonIndex: NumberReadOnlyExpression;
  /** Convenience: the Godot MouseButton name of the button. */
  button: StringReadOnlyExpression;
  buttonMask: NumberReadOnlyExpression;
  factor: NumberReadOnlyExpression;
  position: UiInputVector;
  globalPosition: UiInputVector;
};

/** Assertions available for a mouse-motion event (InputEventMouseMotion). */
export type UiInputMouseMotionView = ConditionReadOnlyExpression<Expression> & {
  position: UiInputVector;
  globalPosition: UiInputVector;
  relative: UiInputVector;
  screenRelative: UiInputVector;
  velocity: UiInputVector;
  screenVelocity: UiInputVector;
  pressure: NumberReadOnlyExpression;
  tilt: UiInputVector;
  penInverted: ConditionReadOnlyExpression<Expression>;
  buttonMask: NumberReadOnlyExpression;
};

/** Assertions available for a key event (InputEventKey). */
export type UiInputKeyView = ConditionReadOnlyExpression<Expression> & {
  /** Press (conjoined with the kind match). */
  pressed: ConditionReadOnlyExpression<Expression>;
  keycode: NumberReadOnlyExpression;
  key: StringReadOnlyExpression;
  physicalKeycode: NumberReadOnlyExpression;
  physicalKey: StringReadOnlyExpression;
  keyLabel: NumberReadOnlyExpression;
  unicode: NumberReadOnlyExpression;
  unicodeChar: StringReadOnlyExpression;
  location: StringReadOnlyExpression;
  echo: ConditionReadOnlyExpression<Expression>;
};

/**
 * A per-input predicate, entity-filter style: yields the condition the
 * combination evaluates. Every predicate of an array combination must yield
 * a truthy condition for the combination to apply; an empty array applies.
 */
export type UiInputPredicate = (input: UiInputSurface) => ConditionReadOnlyExpression<Expression>;

/**
 * Leaf variant: the combination applies iff every predicate yields a truthy
 * condition. Empty array applies (matches everything).
 */
export type UiInputFilters = { filters: UiInputPredicate[] };

/** The combination applies iff every child combination applies. Empty array applies. */
export type UiInputAnd = { and: UiInputCombination[] };

/** The combination applies iff at least one child combination applies. Empty array applies. */
export type UiInputOr = { or: UiInputCombination[] };

/** The combination applies iff no child combination applies. Empty array applies. */
export type UiInputNot = { not: UiInputCombination[] };

/**
 * Entity-filter-style combination: a plain object with exactly one of the
 * four keys (mirrors the entity filter's FilterArg — several keys, none, or a
 * bare function is malformed and the combination fails). A predicates array
 * is the short form {@link UiInputContext.onInput} accepts directly.
 */
export type UiInputCombination = UiInputFilters | UiInputAnd | UiInputOr | UiInputNot;

/**
 * One step of the legacy `{ steps }` input plan (the pre-rename onClick
 * plan): the panel emits the step's named action when it receives input —
 * press only, like the legacy string form.
 */
export type UiInputPlanStep = {
  /** The action emitted for this step. */
  action: string;
  /** Literal arguments for the action. A value of the shape `{ "__cursor": "x" | "y" }` is replaced by the resolved cursor cell column/row. */
  args?: Record<string, unknown>;
};

/**
 * Guard returned by {@link UiInputContext.onInput} — mirrors
 * the condition API's ifTrue branching, over the input event.
 */
export type UiInputGuard = {
  /** React to (consume) the input when the combination applied. The callback receives the input surface. Returns whether the combination applied. */
  execute: (cb: (input: UiInputSurface) => void) => boolean;
};

/**
 * The declarative input surface carried on {@link UiInputContext.input}:
 * the event's common fields (the Godot InputEvent the client serializes
 * across the FFI boundary) as runtime expressions — {@link
 * NumberReadOnlyExpression} for numbers, {@link
 * ConditionReadOnlyExpression} for booleans — plus the direct kind test
 * {@link UiInputType}, the `isMousePress()` / `isMouseRelease()` /
 * `isMouseMotion()` / `isKey()` narrowing guards, and the resolved `cursor`
 * cell as a raw handle. The kind-specific assertions (button, position,
 * velocity, keycode, …) live on the views returned by `type.isMouseButton()`
 * / `type.isMouseMotion()` / `type.isKey()`.
 */
export type UiInputSurface = {
  /** The event's kind — direct condition testing via `isMouseButton()` / `isMouseMotion()` / `isKey()`. */
  type: UiInputType;
  /** Godot InputEvent.device. */
  device: NumberReadOnlyExpression;
  /** Godot InputEventWithModifiers modifier state. */
  altPressed: ConditionReadOnlyExpression<Expression>;
  shiftPressed: ConditionReadOnlyExpression<Expression>;
  ctrlPressed: ConditionReadOnlyExpression<Expression>;
  metaPressed: ConditionReadOnlyExpression<Expression>;
  /** Narrowing guards — return the surface itself when the event matches the kind, undefined otherwise. */
  isMousePress: () => UiInputSurface | undefined;
  isMouseRelease: () => UiInputSurface | undefined;
  isMouseMotion: () => UiInputSurface | undefined;
  isKey: () => UiInputSurface | undefined;
  /** The resolved grid/trackView cell under the input point (raw handle). */
  cursor: { getX: () => number; getY: () => number };
};

/**
 * Binding for a ui.field node: reads a single field of an entity and renders
 * it as the field's text/number value.
 */
export type UiFieldBinding = {
  /** Identifier of the entity whose field is rendered. */
  entity: EntityReadOnlyExpression;
  map: "number" | "text";
  name: string;
  fallback?: string;
  align?: AlignOption;
  value?: never;
} | { value: UiSlotValue; entity?: never };

/**
 * Options for a ui.progress node: a progress bar that paints the
 * `progress.fill` texture tiled along the fill orientation, clipped to the
 * current value fraction (the last tile is cropped at the fill boundary). The
 * value is always entity-bound: a `progress.value` lambda selects the
 * entity's number field, normalized across the [min, max] range and quantized
 * into `steps` (the node stores an integer 0..steps). Each of fill/track is a
 * static archive PNG path or an animation reference (the panel-background
 * shape) whose frames advance per runtime elapsed time unit. The progress data
 * binding and presentation live under the `progress` key.
 */
export type UiProgressOptions = UiPanelOptions & {
  /** The progress bar's data binding and presentation. */
  progress: {
    /** Tiled fill texture: an archive PNG path or the panel-background (UiTexture) shape. Required. */
    fill: string | UiTexture;
    /** Tiled track texture behind the fill (same resolution as fill). Optional. */
    track?: string | UiTexture;
    /** Fill orientation: "horizontal" fills left-to-right (default), "vertical" fills top-to-bottom. */
    orientation?: "horizontal" | "vertical";
    /**
     * Number of discrete fill steps the bar is quantized into (default 100). The
     * engine stores `round(fraction * steps)` as the node value and the renderer
     * divides by `steps` to recover the fill fraction.
     */
    steps?: number;
    /**
     * Intent: **per-tick query** — re-invoked every tick against the bound
     * entity to capture the field selection (its `.orElse` default) and value.
     *
     * Lower bound of the value's range (default 0 when omitted). A lambda that
     * selects a field from the bound entity's number map (re-read every tick):
     * `(entity) => entity.number_map.get(key).orElse(...)`. The `.orElse` default
     * is used when the field is absent on the entity. Alternatively, a lambda
     * may return a constant NumberReadOnlyExpression (e.g. `(entity) => number.of(0)`),
     * which is used as-is with no per-tick re-read.
     */
    min?: (entity: EntityReadOnlyExpression) => NumberReadOnlyExpression;
    /**
     * Intent: **per-tick query** — re-invoked every tick against the bound
     * entity to capture the field selection (its `.orElse` default) and value.
     *
     * Upper bound of the value's range. A lambda that selects a field from the
     * bound entity's number map (re-read every tick):
     * `(entity) => entity.number_map.get(key).orElse(...)`. The `.orElse` default
     * is used when the field is absent on the entity. Alternatively, a lambda
     * may return a constant NumberReadOnlyExpression (e.g. `(entity) => number.of(10)`),
     * which is used as-is with no per-tick re-read. Required.
     */
    max: (entity: EntityReadOnlyExpression) => NumberReadOnlyExpression;
    /** Entity to bind. Required. */
    entity: EntityReadOnlyExpression;
    /**
     * Intent: **per-tick query** — re-invoked every tick against the bound
     * entity to capture the field selection (its `.orElse` default) and value.
     *
     * Selects the entity's number field to read. A lambda that uses the
     * EntityReadOnlyExpression api to pick the field from the number map and returns a
     * `NumberReadOnlyExpression`, e.g.
     * `(entity) => entity.number_map.get("hp").orElse(...)`. Returning a
     * `NumberReadOnlyExpression` (rather than the raw `MaybeReadOnlyExpression`) forces the
     * `Maybe` to be resolved via `orElse`. The selected field is re-read from
     * the entity's number data every tick; its `.orElse` default is the raw
     * value used when the field is absent. Alternatively, a lambda may return
     * a constant NumberReadOnlyExpression (e.g. `(entity) => number.of(3)`), which is
     * used as-is with no per-tick re-read. Required.
     */
    value: (entity: EntityReadOnlyExpression) => NumberReadOnlyExpression;
  };
};

/**
 * Arguments for ui.areaOutlineView: a sized view of one named group list. Each
 * member is placed using its own position/span keys and the view is re-laid-out
 * every tick so panels track movement. The view's total width/height live in
 * `panel` (host-validated as positive). Each item's `panel.areaOutline` declares
 * the polygons to draw; the engine translates them into view-local space.
 */
export type UiAreaOutlineViewOptions = Omit<UiPanelOptions, "panel"> & {
  /** The view's total width/height are engine-stamped concrete geometry: raw
   * numbers, not expressions (every call site sizes the view statically). */
  panel: Omit<UiPanelOptions["panel"], "width" | "height"> & { width: number; height: number };
  group: string | EntityReadOnlyExpression;
  list: string;
};

export type UiTrackDefValue = number | { length?: number; name?: string };
/** Intent: **per-tick query** — re-evaluated every tick against each entity placed on the view. */
export type UiTrackAxisFunction = (entity: EntityReadOnlyExpression) => Record<number, UiTrackDefValue>;
/** Intent: **per-tick queries** — x/y/spanX/spanY are re-evaluated every tick against the placed entity (the engine re-lays-out the view each tick). */
export type UiTrackViewPosition = {
  x: (entity: EntityReadOnlyExpression) => NumberReadOnlyExpression;
  y: (entity: EntityReadOnlyExpression) => NumberReadOnlyExpression;
  spanX?: (entity: EntityReadOnlyExpression) => NumberReadOnlyExpression;
  spanY?: (entity: EntityReadOnlyExpression) => NumberReadOnlyExpression;
};
export type UiTrackContextApi = {
  /** Read the current number value during expansion, or fallback when absent. */
  numberValue: (entity: string | EntityReadOnlyExpression, key: string, fallback: number) => number;
  add: (entity: EntityReadOnlyExpression, position: UiTrackViewPosition, panel?: UiPanelOptions["panel"]) => UiNodeExpression;
};
/** A division nested under a window; its explicit width and height define the view size. */
export type UiTrackViewOptions = {
  panel: Omit<UiPanelOptions["panel"], "x" | "y" | "width" | "height" | "anchor" | "position" | "pinnable" | "anchorChild" | "resize"> & { width: number; height: number; resize?: boolean; overflow?: UiOverflow };
  trackView?: {
    columns?: UiTrackAxisFunction;
    rows?: UiTrackAxisFunction;
    defaultTrackLength?: number;
    /** Intent: **per-tick query**. Per-empty-cell texture, re-evaluated each tick. column/row are signed track keys. Return null to leave the cell blank. */
    emptyCell?: (ctx: { column: number; row: number }) => UiTexture | null;
    /** Header cross extent: height on top/bottom, width on left/right; main extent is the track length. */
    /** Required when an axis is declared. */
    headerLength: number;
    /** Default texture; required when an axis is declared. */
    headerBackground: UiTexture | string;
    /** Intent: **per-tick query**. Context name and length are static declaration defaults, not entity-bound values.
     * Labels resolve in order: user nameOverride, override label, track name, index. */
    overrideColumnHeaders?: (ctx: { column: number; name: string; length: number }) => { label?: string; background?: UiTexture | string } | null;
    /** Intent: **per-tick query**. Context name and length are static declaration defaults, not entity-bound values.
     * Labels resolve in order: user nameOverride, override label, track name, index. */
    overrideRowHeaders?: (ctx: { row: number; name: string; length: number }) => { label?: string; background?: UiTexture | string } | null;
  };
};

/**
 * Arguments for ui.sectorGrid: a sized top-down view of a runtime sector grid.
 * The engine materializes one cell window per footprint square (positioned by
 * cellSize, rendered by `render`) and one headless arrow per portal (drawn by
 * the engine as a straight shaft, width portalThickness), re-resolved every
 * tick. Portals are engine-owned; the render is never invoked for them.
 */
export type UiSectorGridOptions = UiPanelOptions & {
  /** The runtime sector grid (a {@link GridReadOnlyExpression} reference, declared via world.sectorGrid). */
  grid: GridReadOnlyExpression;
  /** Edge length of one grid cell in logical units (default 32). */
  cellSize?: number;
  /** Gap between adjacent cells in logical units: each cell is inset by half
   * this on every side, so the space between two neighbors is `cellGap`
   * (default 0 = cells are flush). */
  cellGap?: number;
  /** Shaft width of the engine-drawn portal headless arrows (default 6). */
  portalThickness?: number;
};

/**
 * One item a sector grid view materializes: a footprint cell. The render
 * receives this descriptor and returns the node id to place; the engine sets
 * its position/size from the grid. Portals are not passed to the render.
 */
export type UiSectorGridItem = {
  /** Stable id for the item node (e.g. "<view>-cell-<x>-<y>"). */
  id: string;
  /** Ordinal index within the view's materialized items. */
  index: number;
  /** Always "cell": a footprint square of the sector grid. */
  sector: "cell";
  /** The grid square's x. */
  x?: number;
  /** The grid square's y. */
  y?: number;
  /** The owning container id. */
  container?: string;
};

/**
 * Arguments for ui.entityList: a flow list that materializes one child (from
 * the render lambda) per entity in the named container. The list only emits
 * and arranges its children (`vertical` picks the flow direction); it carries
 * no panel of its own. Any sizing/overflow (the scroll region) belongs on the
 * parent that consumes the list — a window or panel with its own
 * {@link UiPanelOptions} (`width`/`height`/`overflow`), which clips and
 * scrolls the list's content.
 */
export type UiEntityListOptions = {
  group: EntityReadOnlyExpression;
  list: string;
  vertical?: boolean;
};

/**
 * Options for the global full-screen screen (ui.setScreen): the panel api
 * minus positioning/sizing — the renderer always fills the viewport, so the
 * sizing fields (x/y/width/height/anchor) do not exist here. The
 * presentation is nested under a required `screen` key. `background` and `anchorChild` are honored (the same {@link UiTexture} as a panel).
 */
export type UiScreenOptions = {
  screen: {
    /** Anchor the first declared child window by matching its corresponding
     * point to this parent's point (e.g. center subtracts half its size).
     * Other children and non-positioned first children are unaffected. A
     * child x or y or user-dragged position wins; otherwise this overrides
     * the child's own anchor. */
    anchorChild?: "top-left" | "top" | "top-right" | "center-left" | "center" | "center-right" | "bottom-left" | "bottom" | "bottom-right";
    background?: UiTexture;
  }
};

/**
 * The common parent type for every ui component that hosts children. It
 * defines the children channel they all share: the `children` parameter is
 * either an explicit {@link UiChildren} list (panel/window) or a render
 * lambda that materializes children per item (entityList: a list per entity;
 * areaOutlineView/sectorGrid: one per item). Every child-hosting factory in
 * {@link UiApi} extends it; all return the registered node's
 * {@link UiNodeExpression} handle (the child-list components return the
 * richer {@link UiParentExpression}).
 */
export interface UiParentComponent<Options, ChildSource, Result extends UiNodeExpression = UiNodeExpression> {
  (id: string, options: Options, children: ChildSource): Result;
}

/** A plain flow container (a division): laid out by its parent's box/grid. A standalone one is a no-op (never added to the view). */
export interface UiPanelComponent extends UiParentComponent<UiPanelOptions, UiChildren, UiParentExpression> {
  (id: string, options?: UiPanelOptions, children?: UiChildren): UiParentExpression;
}

/** The only factory that creates a window — the only top-level surface (positioned by x/y/anchor, explicitly sized or sized to content). */
export interface UiWindowComponent extends UiParentComponent<UiWindowOptions, UiChildren, UiParentExpression> {
  (id: string, options?: UiWindowOptions, children?: UiChildren): UiParentExpression;
}

/**
 * The global full-screen screen (a top-level surface like a window, always
 * filling the viewport). Each call replaces the current screen — there is at
 * most one visible screen at a time.
 */
export interface UiScreenComponent {
  (options: UiScreenOptions, window: UiNodeExpression | UiNodeId): UiParentExpression;
}

/**
 * A flow list: one child per entity in the container (render returns an array of node ids or handles). Must be nested under a window.
 *
 * Intent: **per-tick render** — the item callback is invoked for each matching entity at every re-resolution (each tick), not during the declaration pass.
 */
export interface UiEntityListComponent
  extends UiParentComponent<UiEntityListOptions, (item: { id: string; index: number; entity: EntityReadOnlyExpression }) => UiChildren> {}

/**
 * A sized view of a container (a window): one item per entity placed on its
 * cell and re-resolved each tick. Unlike entityView this IS a node — the
 * returned handle is the view window itself. The render receives the entity
 * proxy and MUST return a list of node ids (the item windows) per entity;
 * every item is stamped with `options.entity`.
 *
 * Intent: **per-tick render** — `render` is invoked per entity at every
 * re-resolution (each tick).
 */
export interface UiAreaOutlineViewComponent {
  (name: string, args: UiAreaOutlineViewOptions, render: (entity: EntityReadOnlyExpression, index: number) => UiChildRef[]): UiParentExpression;
}
/**
 * Arguments for ui.entityView: a filter-sourced view. The view is NOT a node —
 * its handle embeds into a host node's children (window/panel), and every
 * entity matching the filter is materialized there per site (sites beyond the
 * first get cloned item subtrees with `@site`-suffixed ids).
 */
export type UiEntityViewOptions = {
  /** A FilterArg evaluated per entity each tick (see the entity-filter
   * runtime: { filters } / { and } / { or } / { not }). */
  filter: unknown;
};

/**
 * A filter-sourced view. Unlike the other view factories it takes no node id
 * for placement — the returned handle stringifies to the `$$entityView:`
 * marker a host stores in its children. The render receives the entity proxy
 * and MUST return a list of node ids (windows) per entity; every item is
 * stamped with `options.entity`.
 *
 * Intent: **per-tick render** — `render` is invoked per matching entity at
 * every re-resolution (each tick).
 */
export interface UiEntityViewComponent {
  (name: string, args: UiEntityViewOptions, render: (entity: EntityReadOnlyExpression, index: number) => UiChildRef[]): UiNodeExpression;
}

/** Intent: **per-tick expansion** — the children callback re-expands the view's items every tick (expansion is destructive; the engine re-materializes items each tick). */
export interface UiTrackViewComponent
  extends UiParentComponent<UiTrackViewOptions, (ctx: UiTrackContextApi) => UiChildRef[], UiParentExpression> {}

/** A top-down view of a sector grid (a window): one cell per footprint square (rendered by `render`) + one engine-drawn headless arrow per portal, all positioned by the engine each tick. Intent: **per-tick render** — the item callback is invoked per cell at every re-resolution. */
export interface UiSectorGridComponent
  extends UiParentComponent<UiSectorGridOptions, (item: UiSectorGridItem) => UiChildRef> {}

/**
 * The module-facing ui surface: node factories plus texture/animation helpers.
 *
 * View invariant: only `window` nodes and the screen (`setScreen`) can be
 * top-level. Every other node (panel/division, text, field, progress, image,
 * entityList) must be nested under a window or the screen — directly or
 * through divisions. Creating a standalone node (one no surface ever
 * reaches) is a no-op: it registers, but it is never added to the view.
 *
 * Every factory returns the registered node's {@link UiNodeExpression} handle,
 * so a node can be built in any order and handed to a parent's `children`
 * (which also accept raw {@link UiNodeId} strings). The child-hosting
 * factories (panel, window, setScreen, entityList, areaOutlineView, sectorGrid)
 * all return a {@link UiParentExpression}, whose `addChild` appends a child
 * to the node's children list after the node was created.
 */
/**
 * Legacy panel descriptor (stage-2 FFI path). `registerPanel` forwards this to
 * the C# host, which reads the full shape; the JS side is a no-op. `id` is
 * required; the rest are the legacy positioning / size / content / background
 * slots. Numeric slots take {@link NumberReadOnlyExpression} values (e.g.
 * `number.of(0)`), matching how legacy JS modules build them.
 */
export type UiLegacyPanelOptions = {
  id: string;
  /** Legacy content slot (constant / field / container-list value). */
  content?: {
    type: string;
    value?: string;
    name?: string;
    entityId?: string;
    fallback?: string;
    align?: string;
    group?: string;
    list?: string;
    vertical?: boolean;
  };
  /** Legacy anchor point. */
  anchor?: { x?: NumberReadOnlyExpression; y?: NumberReadOnlyExpression };
  /** Legacy edge insets. */
  offset?: {
    top?: NumberReadOnlyExpression;
    bottom?: NumberReadOnlyExpression;
    left?: NumberReadOnlyExpression;
    right?: NumberReadOnlyExpression;
  };
  /** Legacy explicit size. */
  size?: { height?: NumberReadOnlyExpression; width?: NumberReadOnlyExpression };
  /** Legacy background (sprite frames). */
  background?: { frames?: { sprite: SpriteResource }[] };
  /** Legacy child node ids. */
  children?: string[];
};
export type UiApi = {
  /** Declare a named presentation slot and the setters that update it from UI callbacks. */
  setSlot: SetUiSlot;
  /** Append a message to the client's error message viewer (stacked, auto-fading). */
  appendErrorMessage: (message: string) => void;
  panel: UiPanelComponent;
  window: UiWindowComponent;
  /**
   * The global full-screen screen (always filling the viewport, below app
   * buttons and windows). Each call replaces the current screen. Unlike the
   * node factories it takes no id (the id is managed).
   */
  setScreen: UiScreenComponent;
  /**
   * Legacy panel registration (stage-2 FFI path): a no-op on the JS side, the
   * descriptor is handled by the C# host. Accepts the legacy panel descriptor.
   */
  registerPanel: (panelOptions: UiLegacyPanelOptions) => void;
  /** Register a font from an archive .ttf file; returns a reference handle. */
  setFont: (config: UiFontConfig) => UiFontReference;
  /** A text label: must be nested under a window. */
  text: (id: string, value: string | number, fontRef?: UiFontReference) => UiNodeExpression;
  /** A bound field: must be nested under a window. */
  field: (id: string, binding: UiFieldBinding, fontRef?: UiFontReference) => UiNodeExpression;
  /** A progress bar: tiled fill clipped to a 0..1 fraction (static or entity-bound). Must be nested under a window. */
  progress: (id: string, options: UiProgressOptions) => UiNodeExpression;

  entityList: UiEntityListComponent;

  areaOutlineView: UiAreaOutlineViewComponent;
  entityView: UiEntityViewComponent;
  trackView: UiTrackViewComponent;

  sectorGrid: UiSectorGridComponent;

  spriteMapTIFF: (mapPath: string, layers: MapLayerBinding[]) => SpriteMap;
  getSpritePNG: (path: string) => SpriteResource;
  getAnimation: GetAnimationFunction;
  /** Register (or retrieve) a drag type by name. Returns a `DragTypeReference` handle. */
  dragAndDropChannel: DragAndDropChannelFunction;
};
