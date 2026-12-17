export function buildOffsetPanel(hostApi) {
  hostApi.ui.window(
    "offset",
    {
      panel: {
        width: 50,
        height: 50,
        x: hostApi.runtime.number.of(20),
        y: hostApi.runtime.number.of(30),
      },
    },
    [],
  )
}
