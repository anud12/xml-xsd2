/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const number = hostApi.runtime.number
  const checker = (file) => ({
    animation: hostApi.runtime.setAnimation(hostApi.runtime.string.of(file), {
      frames: [{ sprite: hostApi.ui.getSpritePNG(file) }],
      duration: number.of(1),
    }),
    fill: { width: "stretch", height: "stretch", keepAspectRatio: false },
  })

  // One host window carries every demo panel: 900x900 at (50, 50) in the
  // 1000x1000 viewport, gray checkerboard. All child positions below are
  // host-local (anchors and x/y resolve against the parent's rect).
  //
  // Placement branches demonstrated inside the host:
  // - x/y: xy-default (100, 100); xy-center puts its CENTER on (600, 150)
  //   => (550, 100).
  // - anchor: anchor-default "top-left" => (0, 0); anchor-center "center"
  //   with the center origin => (450, 450) - 50 => (400, 400).
  // - anchorChild: the host anchors its FIRST child (ac-default) at
  //   "bottom-left" => (0, 800). The second center-origin anchorChild case
  //   lives in a background-less scaffolding parent inside the host
  //   (anchorChild only ever anchors one child per parent): "top" with the
  //   center origin => scaffold-local (100, -50).
  hostApi.ui.window(
    "stage",
    {
      panel: {
        x: number.of(50),
        y: number.of(50),
        width: 900,
        height: 900,
        anchorChild: "bottom-left",
        background: checker("stage-bg.png"),
      },
    },
    [
      // First child: the host's anchorChild "bottom-left" targets it.
      hostApi.ui.window(
        "ac-default",
        { panel: { width: 100, height: 100, background: checker("ac-default-bg.png") } },
        [],
      ),
      hostApi.ui.window(
        "anchor-default",
        {
          panel: {
            anchor: "top-left",
            width: 100,
            height: 100,
            background: checker("anchor-default-bg.png"),
          },
        },
        [],
      ),
      hostApi.ui.window(
        "anchor-center",
        {
          panel: {
            anchor: "center",
            anchorOrigin: "center",
            width: 100,
            height: 100,
            background: checker("anchor-center-bg.png"),
          },
        },
        [],
      ),
      hostApi.ui.window(
        "xy-default",
        {
          panel: {
            x: number.of(100),
            y: number.of(100),
            width: 100,
            height: 100,
            background: checker("xy-default-bg.png"),
          },
        },
        [],
      ),
      hostApi.ui.window(
        "xy-center",
        {
          panel: {
            x: number.of(600),
            y: number.of(150),
            width: 100,
            height: 100,
            anchorOrigin: "center",
            background: checker("xy-center-bg.png"),
          },
        },
        [],
      ),
      // Scaffolding parent for the center-origin anchorChild case: placed
      // by its x/y, anchors its own first child at "top".
      hostApi.ui.window(
        "ac-center-parent",
        {
          panel: {
            x: number.of(550),
            y: number.of(500),
            width: 300,
            height: 300,
            anchorChild: "top",
          },
        },
        [
          hostApi.ui.window(
            "ac-center",
            {
              panel: {
                width: 100,
                height: 100,
                anchorOrigin: "center",
                background: checker("ac-center-bg.png"),
              },
            },
            [],
          ),
        ],
      ),
    ],
  )
}
