/** @type {ModuleEntrypoint} */
export default ({ runtime }) => {
  const { number } = runtime
  runtime.extensions.vector2({ initial: { x: number.of(0), y: number.of(0) } })
}
