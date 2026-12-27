/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const font = hostApi.ui.setFont({ file: "fonts/Ubuntu-Regular.ttf", size: 16, color: "#FFFFFF" })
  const { number, string } = hostApi.runtime

  hostApi.runtime.setEntity({
    id: hostApi.runtime.string.of("worker-1"),
    numberMap: { column: number.of(0), row: number.of(0) },
  })

  // Each operation is an effect that logs a distinct line, so the test can
  // tell which operations actually ran and which were dropped.
  hostApi.runtime.setEffect({
    name: "task-start",
    apply: () => {
      hostApi.runtime.log("___interrupt task start fired___")
    },
  })
  hostApi.runtime.setEffect({
    name: "task-step-one",
    apply: () => {
      hostApi.runtime.log("___interrupt task step one fired___")
    },
  })
  hostApi.runtime.setEffect({
    name: "task-step-two",
    apply: () => {
      hostApi.runtime.log("___interrupt task step two fired___")
    },
  })
  hostApi.runtime.setEffect({
    name: "instant-step",
    apply: () => {
      hostApi.runtime.log("___interrupt instant fired___")
    },
  })

  // Main action: one operation before it allows interruption, then two more
  // after a wait with a wait between them. While parked it stays interruptible,
  // so a repeated submit drops the parked plan instead of queueing behind it.
  hostApi.runtime.setAction({
    name: string.of("begin-task"),
    apply: (ctx) => {
      ctx.emitEffect("task-start", {})
      ctx.allowInterrupt()
      ctx.wait(10)
      ctx.emitEffect("task-step-one", {})
      ctx.denyInterrupt()
      ctx.wait(10)
      ctx.emitEffect("task-step-two", {})
    },
  })

  // Instant action: a single operation, no wait. It replaces any parked plan.
  hostApi.runtime.setAction({
    name: string.of("instant-task"),
    apply: (ctx) => {
      ctx.emitEffect("instant-step", {})
    },
  })

  // Readouts bind worker-1's column/row number values: the plan machinery
  // (park, overwrite, reject) never touches the entity data, so the labels
  // stay put through the whole interruption sequence.
  hostApi.ui.window(
    "col",
    {
      panel: {
        width: hostApi.runtime.number.of(80),
        height: hostApi.runtime.number.of(40),
        x: number.of(10),
        y: number.of(10),
      },
    },
    [
      hostApi.ui.field(
        "col-value",
        { entity: "worker-1", map: "number", name: "column", fallback: "0" },
        font,
      ),
    ],
  )

  hostApi.ui.window(
    "row",
    {
      panel: {
        width: hostApi.runtime.number.of(80),
        height: hostApi.runtime.number.of(40),
        x: number.of(100),
        y: number.of(10),
      },
    },
    [
      hostApi.ui.field(
        "row-value",
        { entity: "worker-1", map: "number", name: "row", fallback: "0" },
        font,
      ),
    ],
  )
}
