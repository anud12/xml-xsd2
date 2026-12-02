import { UiWindowOptions, WindowDeclaration } from "../../../../module_types/ui/Ui";

declare const window: (id: string, options?: UiWindowOptions) => unknown;
const cameraWindow: UiWindowOptions = {
  panel: { width: 640, height: 480 },
  camera: {
    pan: true,
    keyboardPan: true,
    zoom: "pointerAnchor",
    edgePan: true,
    rotate: true,
    limit: { overscroll: "keepInside", offset: 0 },
  },
};
window("camera", cameraWindow);
const hoverDeclaration: WindowDeclaration = {
  options: { panel: { width: 320, height: 240 }, camera: { zoom: "viewportCenterAnchor" } },
};
void hoverDeclaration;
