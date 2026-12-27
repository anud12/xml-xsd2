/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const { string, number } = hostApi.runtime

  // ---- the rendered dispatch probe ----------------------------------
  // The consumed-vs-bubbled dispatch evidence RENDERS: a UI slot carries
  // the last dispatch mark ("none" / "map" / "spy"); the child's accepted
  // press writes "map" (inside its onInput execute — the consumed path),
  // the host ancestor handlers write "spy" (the bubbled path), and the
  // "dispatch-probe" window renders the mark as text. A rejected press
  // that bubbles (Stage_33's fix) lands on the host handler and flips the
  // rendered mark; a press swallowed at the division (pre-fix) leaves the
  // probe at "none".
  const dispatch = hostApi.ui.setSlot("dispatch", {
    initial: { label: string.of("none") },
    setters: {
      mark: (current, label) => ({ label: string.of(String(label)) }),
    },
  })

  const spyPress = hostApi.runtime.setAction({
    name: string.of("spy-press"),
    apply: () => {
      hostApi.runtime.log("___Stage33 spy press fired___")
    },
  })

  const mapRight = hostApi.runtime.setAction({
    name: string.of("map-right"),
    apply: () => {
      hostApi.runtime.log("___Stage33 map right press fired___")
    },
  })

  // The child shape: a "ui.panel" division whose onInputWhileHovered
  // accepts RIGHT presses only — and whose accepted dispatch also stamps
  // the rendered probe ("map").
  const childPanel = (id) =>
    hostApi.ui.panel(id, {
      panel: {
        width: hostApi.runtime.number.of(300),
        height: hostApi.runtime.number.of(300),
        background: {
          animation: fillTex,
          fill: /** @type {const} */ ({ width: "stretch", height: "stretch" }),
        },
        onInputWhileHovered: (ctx) => {
          ctx.onInput([
            (i) => i.type.isMouseButton().pressed,
            (i) => i.type.isMouseButton().buttonIndex.isEqualTo(number.of(2)),
          ]).execute(() => {
            ctx.emitSetter(dispatch.setters.mark, "map")
            ctx.emitAction(mapRight)
          })
        },
      },
    }, [])

  // The host panels' fill paint (the Stage_29 checker convention): the
  // camera zoom rescales the window content, so the zoomed state is
  // legible in the viewport crops (a bare panel would crop identically).
  const fillTex = hostApi.runtime.setAnimation(string.of("panel-fill-tex"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("panel_fill.png") }],
    duration: number.of(1),
  })

  // The camera-less host: the same division/child shape WITHOUT a camera
  // clip — the rejected middle press bubbles all the way to THIS host's
  // own handler (the ancestor spy); the camera host's clip is a STOP-
  // filtered control where the Godot walk breaks for non-scroll presses.
  // The host handlers are FUNCTION form so they can stamp the rendered
  // probe ("spy") alongside the logged action (the string form could
  // only emit the action).
  hostApi.ui.window(
    "plain-host",
    {
      panel: {
        x: number.of(500),
        y: number.of(100),
        width: hostApi.runtime.number.of(300),
        height: hostApi.runtime.number.of(300),
        onInputWhileHovered: (ctx) => {
          ctx.emitSetter(dispatch.setters.mark, "spy")
          ctx.emitAction(spyPlain)
        },
      },
    },
    [childPanel("plain-panel")],
  )
  hostApi.ui.window(
    "map-host",
    {
      panel: {
        x: number.of(100),
        y: number.of(100),
        width: hostApi.runtime.number.of(300),
        height: hostApi.runtime.number.of(300),
        onInputWhileHovered: (ctx) => {
          ctx.emitSetter(dispatch.setters.mark, "spy")
          ctx.emitAction(spyPress)
        },
      },
      camera: { zoom: "viewportCenterAnchor" },
    },
    [childPanel("map-panel")],
  )

  // The rendered dispatch probe: the slot's mark as LARGE text — the
  // viewport crop's pixel diff between the marks ("map" / "spy" / "none")
  // must clear the 1% ViewportMatches tolerance, so the glyphs render big.
  const probeFont = hostApi.ui.setFont({ file: "fonts/Ubuntu-Regular.ttf", size: 40, color: "#FFFFFF" })
  hostApi.ui.window(
    "dispatch-probe",
    {
      panel: {
        x: number.of(700),
        y: number.of(500),
        width: hostApi.runtime.number.of(250),
        height: hostApi.runtime.number.of(80),
      },
    },
    [hostApi.ui.field("dispatch-label", { value: dispatch.state.label }, probeFont)],
  )

  const spyPlain = hostApi.runtime.setAction({
    name: string.of("spy-plain"),
    apply: () => {
      hostApi.runtime.log("___Stage33 spy plain fired___")
    },
  })
}