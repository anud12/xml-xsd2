/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const { string, number } = hostApi.runtime

  const itemA = hostApi.runtime.setEntity({ id: string.of("item-a") })
  const itemB = hostApi.runtime.setEntity({ id: string.of("item-b") })
  const itemC = hostApi.runtime.setEntity({ id: string.of("item-c") })
  const itemD = hostApi.runtime.setEntity({ id: string.of("item-d") })
  const itemE = hostApi.runtime.setEntity({ id: string.of("item-e") })
  const inv = hostApi.runtime.setEntity({
    id: string.of("inventory"),
    entityListMap: { members: [itemA, itemB, itemC, itemD, itemE] },
  })

  const red = hostApi.runtime.setAnimation(string.of("red"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("item_red.png") }],
    duration: number.of(1),
  })
  const green = hostApi.runtime.setAnimation(string.of("green"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("item_green.png") }],
    duration: number.of(1),
  })
  const blue = hostApi.runtime.setAnimation(string.of("blue"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("item_blue.png") }],
    duration: number.of(1),
  })
  const panelBg = hostApi.runtime.setAnimation(string.of("panelBg"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("panel_bg.png") }],
    duration: number.of(1),
  })
  // Scrollbar track / grabber: dedicated specific solid colors (distinct from the
  // item colors) so the textured bar is visually unambiguous in the references.
  const scrollTrack = hostApi.runtime.setAnimation(string.of("scrollTrack"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("scroll_track.png") }],
    duration: number.of(1),
  })
  const scrollGrabber = hostApi.runtime.setAnimation(string.of("scrollGrabber"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("scroll_grabber.png") }],
    duration: number.of(1),
  })

  // Horizontal scroll list: 5 x 40px items = 200px wide inside a 120px-wide
  // panel, so the right-hand items are clipped until the user scrolls right.
  // Positioned in the clear lower-right so it never covers the coreUI
  // settings/actions/reload buttons or the actions window.
  hostApi.ui.window(
    "hscroll-host",
    {
      panel: {
        x: number.of(400),
        y: number.of(450),
        width: hostApi.runtime.number.of(120),
        height: hostApi.runtime.number.of(60),
        layout: "row",
        overflow: {
          width: "scroll",
          height: "show",
          barSize: 8,
          texture: {
            track: { animation: scrollTrack, fill: { width: "stretch", height: "stretch" } },
            grabber: { animation: scrollGrabber, fill: { width: "stretch", height: "stretch" } },
          },
        },
        background: { animation: panelBg, fill: { width: "stretch", height: "stretch" } },
      },
    },
    [
      hostApi.ui.entityList(
        "hscroll-list",
        {
          group: inv,
          list: "members",
          vertical: false,
        },
        (entity) => {
          const tex = entity.id.endsWith("-a") ? red : entity.id.endsWith("-b") ? green : blue // entityList renders with RAW ids under the test shim; no expression surface here
          return [
            hostApi.ui.window(entity.id + "-h", {
              panel: {
                width: hostApi.runtime.number.of(40),
                height: hostApi.runtime.number.of(40),
                background: { animation: tex, fill: { width: "stretch", height: "stretch" } },
              },
            }),
          ]
        },
      ),
    ],
  )

  // Window-level scroll: the window itself carries overflow {width: scroll};
  // the entityList is a pass-through (no size, no overflow). The 5 x 40px
  // items (200px) overflow the 140px-wide window, so the window's own scroll
  // wrapper must show a horizontal scrollbar.
  hostApi.ui.window(
    "win-scroll-host",
    {
      panel: {
        x: number.of(600),
        y: number.of(450),
        width: hostApi.runtime.number.of(140),
        height: hostApi.runtime.number.of(70),
        layout: "row",
        overflow: {
          width: "scroll",
          height: "show",
          barSize: 8,
          texture: {
            track: { animation: scrollTrack, fill: { width: "stretch", height: "stretch" } },
            grabber: { animation: scrollGrabber, fill: { width: "stretch", height: "stretch" } },
          },
        },
        background: { animation: panelBg, fill: { width: "stretch", height: "stretch" } },
      },
    },
    [
      hostApi.ui.entityList(
        "win-scroll-list",
        {
          group: inv,
          list: "members",
          vertical: false,
        },
        (entity) => {
          const tex = entity.id.endsWith("-a") ? red : entity.id.endsWith("-b") ? green : blue // entityList renders with RAW ids under the test shim; no expression surface here
          return [
            hostApi.ui.window(entity.id + "-w", {
              panel: {
                width: hostApi.runtime.number.of(40),
                height: hostApi.runtime.number.of(40),
                background: { animation: tex, fill: { width: "stretch", height: "stretch" } },
              },
            }),
          ]
        },
      ),
    ],
  )

  // Vertical scroll list: 5 x 40px items = 200px tall inside a 120px-tall
  // panel, so the bottom items are clipped until the user scrolls down.
  hostApi.ui.window(
    "vscroll-host",
    {
      panel: {
        x: number.of(400),
        y: number.of(560),
        width: hostApi.runtime.number.of(60),
        height: hostApi.runtime.number.of(120),
        overflow: {
          width: "show",
          height: "scroll",
          barSize: 8,
          texture: {
            track: { animation: scrollTrack, fill: { width: "stretch", height: "stretch" } },
            grabber: { animation: scrollGrabber, fill: { width: "stretch", height: "stretch" } },
          },
        },
        background: { animation: panelBg, fill: { width: "stretch", height: "stretch" } },
      },
    },
    [
      hostApi.ui.entityList(
        "vscroll-list",
        {
          group: inv,
          list: "members",
        },
        (entity) => {
          const tex = entity.id.endsWith("-a") ? red : entity.id.endsWith("-b") ? green : blue // entityList renders with RAW ids under the test shim; no expression surface here
          return [
            hostApi.ui.window(entity.id + "-v", {
              panel: {
                width: hostApi.runtime.number.of(40),
                height: hostApi.runtime.number.of(40),
                background: { animation: tex, fill: { width: "stretch", height: "stretch" } },
              },
            }),
          ]
        },
      ),
    ],
  )
}
