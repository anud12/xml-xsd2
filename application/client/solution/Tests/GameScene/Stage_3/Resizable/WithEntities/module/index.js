/**
 * A panel that is BOTH resizable and a container of child entities. The
 * entities are rendered as child windows through `entityList`, which is a
 * division (container view). The division must pass mouse input through so the
 * panel's corner-drag resize hit zone stays reachable: without that, the
 * entityList would swallow the corner press and the panel could never be
 * resized.
 */
/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const { number, string } = hostApi.runtime

  const texture = hostApi.runtime.setAnimation(string.of("texture"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("texture.png") }],
    duration: number.of(1),
  })
  const itemTexture = hostApi.runtime.setAnimation(string.of("item"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("item.png") }],
    duration: number.of(1),
  })

  // Two child entities that the panel renders through its entityList.
  const entA = hostApi.runtime.setEntity({ id: string.of("ent-a") })
  const entB = hostApi.runtime.setEntity({ id: string.of("ent-b") })
  const entContainer = hostApi.runtime.setEntity({
    id: string.of("ent-container"),
    entityListMap: { members: [entA, entB] },
  })

  const borderAnim = hostApi.runtime.setAnimation(hostApi.runtime.string.of("border"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("border.png") }],
    duration: hostApi.runtime.number.of(1),
  })

  hostApi.ui.window(
    "resizable-entities",
    {
      panel: {
        width: hostApi.runtime.number.of(200),
        height: hostApi.runtime.number.of(200),
        x: number.of(350),
        y: number.of(100),
        border: {
          placement: "inside",
          width: 3,
          texture: { animation: borderAnim, fill: { width: "stretch", height: "stretch" } },
          resize: { horizontal: true, vertical: true },
        },
        background: { animation: texture, fill: { width: "stretch", height: "stretch" } },
      },
    },
    [
      hostApi.ui.entityList("ents", { group: entContainer, list: "members" }, (entity) => [
        hostApi.ui.window(
          entity.id,
          {
            panel: {
              width: hostApi.runtime.number.of(60),
              height: hostApi.runtime.number.of(20),
              background: { animation: itemTexture, fill: { width: "stretch", height: "stretch" } },
            },
          },
          [],
        ),
      ]),
    ],
  )
}
