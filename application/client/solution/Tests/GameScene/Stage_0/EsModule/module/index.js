import { buildBasePanel } from "./panels/base"
import { buildOffsetPanel } from "./panels/offset"

/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  buildBasePanel(hostApi)
  buildOffsetPanel(hostApi)
}
