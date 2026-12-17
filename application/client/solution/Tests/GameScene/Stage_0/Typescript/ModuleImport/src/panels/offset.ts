import type { HostApi } from "module_types/HostApi";

/**
 * Registers an offset panel displaced from the viewport center.
 * The panel is 50x50 and sits at (20, 30) in parent space.
 */
export function buildOffsetPanel(hostApi: HostApi) {
  hostApi.ui.window("offset", {
    panel: {
      width: 50,
      height: 50,
      x: hostApi.runtime.number.of(20),
      y: hostApi.runtime.number.of(30),
    },
  }, [])
}
