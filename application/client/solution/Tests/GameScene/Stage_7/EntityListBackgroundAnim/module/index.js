/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const { number, string } = hostApi.runtime

  const game = hostApi.runtime.setEntity({
    id: string.of("game"),
    numberMap: { landCount: number.of(0) },
  })

  const inventory = hostApi.runtime.setEntity({
    id: string.of("inventory"),
    entityListMap: { members: [] },
  })

  const font = hostApi.ui.setFont({ file: "fonts/Ubuntu-Regular.ttf", size: 14, color: "#FFFFFF" })

  const titleTex = hostApi.runtime.setAnimation(string.of("inventory-title-tex"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("black_pixel.png") }],
    duration: number.of(1),
  })

  const track = hostApi.runtime.setAnimation(string.of("item-track"), {
    frames: [{ sprite: hostApi.ui.getSpritePNG("black_pixel.png") }],
    duration: number.of(1),
  })

  hostApi.ui.window(
    "inv-list",
    {
      title: { name: "Inventory", background: {animation: titleTex, fill: {width: "stretch", height: "stretch"}} },
      panel: {
        x: number.of(10),
        y: number.of(10),
        width: hostApi.runtime.number.of(200),
        height: hostApi.runtime.number.of(300),
      },
    },
    [
      hostApi.ui.entityList("inv-items", { group: inventory, list: "members" }, (entity) => [
        hostApi.ui.window(
          entity.id,
          {
            panel: {
              width: hostApi.runtime.number.of(180),
              height: hostApi.runtime.number.of(40),
              layout: "column",
              background: {
                animation: track,
                fill: { width: "stretch", height: "stretch" },
              },
            },
          },
          [
            hostApi.ui.field(
              entity.id + ":name",
              {
                entity: entity.entity,
                map: "text",
                name: "name",
                fallback: "Unknown",
              },
              font,
            ),
          ],
        ),
      ]),
    ],
  )

  const tickEffect = hostApi.runtime.setEffect({
    name: string.of("tick"),
    reoccurAfterMs: () => hostApi.runtime.maybe.of(number.of(10)),
    apply: (context) => {
      context
        .getMutableEntityBy({
          filters: [(e) => e.id.isContainingExactly(string.of("game"))],
        })
        .forEach((g) => {
          const count = g.number_map.get("landCount").orElse(number.of(0))
          const next = count.sum(number.of(1))
          const item = hostApi.runtime.setEntity({
            id: next.toStringExpression(),
            numberMap: { cost: number.of(10) },
            stringMap: { name: string.of("Item") },
          })
          context.createEntity(item)
          context
            .getMutableEntityBy({
              filters: [(c) => c.id.isContainingExactly(string.of("inventory"))],
            })
            .forEach((container) => {
              container.addMember("members", item)
            })
          g.number_map.put("landCount", () => hostApi.runtime.maybe.of(next))
        })
    },
  })

  hostApi.runtime.emitEvent(tickEffect, {})
}
