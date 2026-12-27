/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const { condition } = hostApi.runtime

  // A slot whose leaves are CONDITIONS: the asserted boolean is reachable
  // only through the ifTrue/ifFalse branch protocol (the condition object
  // carries no `value` property), so serialization must route through the
  // branch reader and render "true"/"false" — never "undefined".
  const flags = hostApi.ui.setSlot("flags", {
    initial: { on: condition.of(true), off: condition.of(false) },
    setters: {},
  })

  // The ui.field value-binding path: each condition leaf serializes
  // through the field's toJSON (the branch protocol).
  hostApi.ui.window("cond-win", {
    panel: { width: hostApi.runtime.number.of(120), height: hostApi.runtime.number.of(80) },
  }, [
    hostApi.ui.field("cond-on-field", { value: flags.state.on }),
    hostApi.ui.field("cond-off-field", { value: flags.state.off }),
  ])
}
