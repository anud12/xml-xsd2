/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const { string, number } = hostApi.runtime;

  // Solid fills so the references read unambiguously: parent = blue, the
  // oversized child = red, the parts of the child that escape the parent are
  // the claim of case (a).
  const bg = hostApi.runtime.setAnimation(string.of("bg"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("panel_bg.png") }],
    duration: number.of(1),
  });
  const fg = hostApi.runtime.setAnimation(string.of("fg"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("item_red.png") }],
    duration: number.of(1),
  });
  // Overflow requires the scrollbar textures; both hosts' overflow axes are
  // "scroll", so the bars paint at the parent edges while the flow content
  // is clipped to the parent rect.
  const track = hostApi.runtime.setAnimation(string.of("track"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("scroll_track.png") }],
    duration: number.of(1),
  });
  const grabber = hostApi.runtime.setAnimation(string.of("grabber"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("scroll_grabber.png") }],
    duration: number.of(1),
  });

  // Host 1 — the DEFAULT parent/child relationship: a 120x120 parent with a
  // 240x240 child offset (-60,-60) in parent-local coordinates, so the child
  // escapes the parent's rect on all four sides. Divisions keep Godot's
  // default ClipContents=false: the child paints beyond the parent.
  hostApi.ui.window("child-host-default", {
    panel: { x: number.of(350), y: number.of(350), width: number.of(300), height: number.of(300) },
  }, [
    hostApi.ui.panel("clip-parent", {
      panel: {
        x: number.of(60), y: number.of(60),
        width: number.of(120), height: number.of(120),
        background: { animation: bg, fill: { width: "stretch", height: "stretch", keepAspectRatio: false } },
      },
    }, [
      hostApi.ui.panel("oversized-child", {
        panel: {
          x: number.of(-60), y: number.of(-60),
          width: number.of(240), height: number.of(240),
          background: { animation: fg, fill: { width: "stretch", height: "stretch", keepAspectRatio: false } },
        },
      }, []),
    ]),
  ]);

  // Host 2 — the same shape with a DECLARED overflow: the overflow wrapper
  // clips the content viewport to the parent's rect, so the child is cut
  // exactly at the parent boundary (the bars never paint: both axes "show").
  hostApi.ui.window("child-host-clipped", {
    panel: { x: number.of(650), y: number.of(350), width: number.of(300), height: number.of(300) },
  }, [
    hostApi.ui.panel("clip-parent-overflow", {
      panel: {
        x: number.of(60), y: number.of(60),
        width: number.of(120), height: number.of(120),
        overflow: {
          width: "scroll",
          height: "scroll",
          barSize: 8,
          texture: {
            track: { animation: track, fill: { width: "stretch", height: "stretch" } },
            grabber: { animation: grabber, fill: { width: "stretch", height: "stretch" } },
          },
        },
        background: { animation: bg, fill: { width: "stretch", height: "stretch", keepAspectRatio: false } },
      },
    }, [
      // FLOW child (no x/y): the overflow wrapper clips the FLOW viewport to
      // the parent's rect; a positioned child (x/y declared) is added
      // directly to the parent and escapes the clip — the contract under
      // test is the clipped flow content.
      hostApi.ui.panel("oversized-child-clip", {
        panel: {
          width: number.of(240), height: number.of(240),
          background: { animation: fg, fill: { width: "stretch", height: "stretch", keepAspectRatio: false } },
        },
      }, []),
    ]),
  ]);
};
