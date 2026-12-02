export default (hostApi) => {
  hostApi.ui.window("slab-camera", { panel: { width: 200, height: 100 }, camera: { pan: true, zoom: "pointerAnchor", limit: { overscroll: "allowOutside", offset: 0 } } }, []);
};
