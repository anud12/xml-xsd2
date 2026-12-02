# Window camera implementation

A module enables camera behaviors individually on a window. The C# UI maintains the view and responds to input on the UI thread. The window defines the viewport, and its children define the content at the baseline scale. The player configures camera input in the options menu.

## Module API

```ts
export type UiWindowOptions = UiPanelOptions & {
  camera?: {
    pan?: boolean;
    keyboardPan?: boolean;
    zoom?: "pointerAnchor" | "viewportCenterAnchor";
    edgePan?: boolean;
    rotate?: boolean;
    limit?: {
      overscroll: "allowOutside" | "keepInside";
      offset: number;
    };
  };
};
```

Use `UiWindowOptions` for both call signatures of `UiWindowComponent`. Use the same options type for `WindowDeclaration`, which describes windows created by hover callbacks. Keep the existing `panel` key for layout, appearance, scrollbars, and window chrome.

```ts
const map = ui.window("map", {
  panel: { width: 800, height: 600, title: "Map" },
  camera: {
    pan: true,
    keyboardPan: true,
    zoom: "pointerAnchor",
    edgePan: true,
    rotate: true,
    limit: { overscroll: "allowOutside", offset: 0 },
  },
}, [mapView]);

ui.setScreen({ screen: { anchorChild: "center" } }, [map]);
```

| Declaration | Behavior |
|---|---|
| Omitted, empty, or no behavior enabled | Regular window |
| `{ pan: true }` | Grab map or steer camera, according to player preferences |
| `{ keyboardPan: true }` | Pan the focused camera window with the player's directional bindings |
| `{ zoom: "pointerAnchor" }` | Wheel zoom anchored at the pointer |
| `{ zoom: "viewportCenterAnchor" }` | Wheel zoom anchored at the content viewport center |
| `{ edgePan: true }` | Edge panning when enabled in player preferences |
| `{ rotate: true }` | Rotation |
| `{ limit: { overscroll: "allowOutside", offset: 0 } }` | Keep the view within the content bounds where possible |
| `{ limit: { overscroll: "allowOutside", offset: 30 } }` | Allow up to 30 pixels of empty space past a content edge |
| `{ limit: { overscroll: "keepInside", offset: 30 } }` | ``Allow the content to slide out until only 30 pixels of its bounds remain in view |

Each behavior is opt-in and combines independently. Omit `zoom` to leave it disabled. The module chooses the zoom anchor per window. Client preferences supply bindings, speeds, zoom sensitivity, and the player toggle for edge panning. A new camera starts at 1× scale, zero pan, and zero rotation. Tile and child sizes establish the initial apparent scale.

## C# view and input

Keep camera state on each live window. Preserve it when ordinary UI updates refresh the same window and reset it when the window is destroyed or the camera is disabled. Read input preferences from the client options so changes apply to existing windows.

Place the camera content under a fixed clipping region sized to the window's content area. Apply translation, uniform scale, and rotation together to the content inside that region. Lay out children in logical units. The title, border, resize handles, and window placement stay in window coordinates. Screen anchoring continues to use the normal window bounds. A HUD can use a separate regular window.

Use one transform for rendering and its inverse for picking. Resolve the topmost eligible window first and reject hits outside its content clip. Convert the pointer from the window viewport into content coordinates before running existing child, grid, or track-cell hit resolution. Use the same conversion for click, hover-cell, and drop-cell resolution. Captured drags can continue outside the clip until release or cancellation.

| Behavior | C# responsibility |
|---|---|
| Drag pan | Capture the configurable pan gesture (default middle mouse button) over the content region; it takes priority over content controls inside the window. Use the player's pan mode for the gesture and release capture on completion, cancellation, or focus loss. |
| Keyboard pan | Read the player's directional bindings while the camera window owns keyboard focus. Move in viewport directions using elapsed frame time and the configured pan speed. Normalize diagonal movement. Give focused text inputs and other controls that consume the bindings priority. Clear held directions on release or focus loss. |
| Wheel zoom | Adjust uniform scale within positive bounds. Use the same operation for either anchor. Take the pointer or the viewport center according to the zoom mode, then recompute translation so the content point at that anchor stays fixed, including when rotation is active. |
| Edge pan | Require both the window flag and the player preference. For the first implementation, activate at the game viewport edge only where the eligible window's visible content reaches it. Move in viewport directions using elapsed frame time. Stop when the pointer leaves the edge band, another surface blocks the map, or the game loses focus. |
| Rotate | Apply in-plane rotation around the content point at the viewport center. Keep that point fixed. Bind rotation through the player options. |

Offer two drag pan modes in the options menu. Default to **Grab map**, which moves the content by the pointer delta in viewport pixels and stops when the pointer stops. In **Steer camera**, record the press point in viewport coordinates. Each frame, use the pointer displacement from that point to set camera direction and speed. Inside a dead zone the camera stays still. Outside it, speed increases with distance up to the configured pan speed. The view keeps moving while the pointer is held away from the press point. Returning to the dead zone or releasing the button stops movement. Apply steering using elapsed frame time and capture the pointer throughout the gesture. Suspend edge panning during either captured pan mode so the two inputs cannot add movement.

Use independent input handlers that update the same camera state. Keep window chrome first in hit testing and preserve active gesture capture. For a window using both `panel.overflow` and a camera, leave scrollbar chrome outside the camera transform and feed its scroll offset into the logical content origin. A wheel gesture consumed by camera zoom must be handled once. Unclaimed wheel input can follow the existing scroll path.

Use the logical layout bounds of the content and project them through the camera's current zoom and rotation. Clamp translation against the resulting axis-aligned bounds in viewport coordinates. The offset is a finite, non-negative number in viewport logical pixels, so a 30-pixel limit stays 30 pixels at different zoom levels. Omit `limit` to leave the view unconstrained.

- **Allow outside.** Allow the viewport to extend beyond the projected content bounds by at most the offset on each side. If the viewport is larger than the projected content plus both margins on an axis, center the content on that axis. Use offset zero for strict bounds.
- **Keep inside.** Require the projected content bounds to overlap the viewport by at least the offset on each axis. Cap the required overlap at the smaller of the viewport extent and projected content extent on that axis. With rotation, the overlap is measured against the projected bounds.

Reapply the limit after pan, zoom, rotation, resize, or content layout changes. The limit takes precedence over preserving the zoom or rotation anchor at the boundary. An empty content area stays at its baseline position. The limit constrains the view without adding an input gesture.

## Integration steps

1. Update both module declaration copies in `application/module_types/ui/Ui.d.ts` and `application/suite/types/ui/Ui.d.ts`. Preserve the top-level `camera` option through module compilation and native graph registration wherever window options are serialized.
2. Extend the native UI slab path in `application/runtime/src/ui/abi.rs` and the matching C# definitions and decoder in `Sources/UI/UiSlab.cs`. Carry the four boolean flags, a zoom mode representing disabled, `pointerAnchor`, or `viewportCenterAnchor`, and the limit mode and offset. Preserve the difference between an omitted limit and an enabled limit with an offset of zero. Derive camera activation from whether any behavior or the limit is enabled. Keep the Rust and C# binary layout in sync.
3. Add the camera content layer to `UiWindow`. Trace `RootNode` child reparenting and text flattening so both regular children and flattened labels attach to the same transformed layer when a camera is active.
4. Wire input through the existing window routing and client preferences. Keep camera state local to C#. If a click or drop emits a module action, pass the logical target resolved by the existing dispatch path.

## Verification

- Check omitted, empty, single-behavior, and combined declarations through the module-to-client path. Cover both zoom modes and verify that the TypeScript declaration rejects boolean values for `camera` and `zoom`.
- Verify that a new camera preserves the child layout at 1× and that title dragging, screen anchoring, and window resizing keep working.
- Pan, zoom, and rotate a track view and check that clicking, hovering, and dropping on a visible tile resolve to the same cell. Verify that clipped content receives no hits and that rotation preserves the viewport-center anchor.
- Verify that both zoom modes preserve their respective anchor after rotation. Check drag capture outside the viewport and cancellation on focus loss.
- Check that Grab map stops when the pointer stops. Check that Steer camera keeps moving at a steady pointer displacement, stops in the dead zone and on release, and moves at the same rate across frame rates. Verify that edge panning is suspended during either drag.
- Check that keyboard pan works by itself, moves only the focused camera window, keeps diagonal and cardinal speeds equal, and stops on key release or focus loss. Verify that typing in a focused text input leaves the camera still.
- Check that edge panning requires both opt-ins, works at the game viewport edge, and stays idle at a floating window border.
- Verify independent state across two windows, persistence across UI updates, reset after destruction, and wheel routing when scrollbars and a camera coexist.
- Check that zero overscroll uses strict bounds, 30 pixels of overscroll permits 30 pixels of empty space, and keeping 30 pixels visible preserves 30 pixels of overlap. Repeat across zoom levels, with rotated content, and after viewport or content size changes. Check undersized content and reject unknown modes and negative or non-finite offsets.

## Future implementations

Add the following TODO comments to the C# camera as part of the initial implementation. Box zoom and camera bookmarks remain future work.

- Near camera gesture routing, add `// TODO: Add box zoom with a binding distinct from box selection. Use a reusable fit-bounds operation to fit the dragged content rectangle into the viewport.`
- Near the per-window camera state, add `// TODO: Add camera bookmarks that save and restore the window's camera center, zoom, and rotation.`
