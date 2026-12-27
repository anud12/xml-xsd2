import { getInventoryModule } from "./inventory";
import { getLandSprites } from "../land/sprites";
import { getLandDragType } from "../land/drag";
export const inventoryUi = (hostApi) => {
    const font = hostApi.ui.setFont({ file: "fonts/Ubuntu-Regular.ttf", size: 14, color: "#FFFFFF" });
    const module = getInventoryModule(hostApi);
    const landDrag = getLandDragType(hostApi);
    const track = hostApi.runtime.setAnimation(hostApi.runtime.string.of("inventory-track"), {
        frames: [{ sprite: hostApi.ui.getSpritePNG("assets/black_pixel.png") }],
        duration: hostApi.runtime.number.of(1),
    });
    const titleTex = hostApi.runtime.setAnimation(hostApi.runtime.string.of("inventory-title-tex"), {
        frames: [{ sprite: hostApi.ui.getSpritePNG("assets/black_pixel.png") }],
        duration: hostApi.runtime.number.of(1),
    });
    const portrait = hostApi.runtime.setAnimation(hostApi.runtime.string.of("inventory-portrait"), {
        frames: getLandSprites(hostApi).map(value => ({ sprite: value })),
        duration: hostApi.runtime.number.of(1),
        loop: true,
    });
    hostApi.ui.window("inventory-list", {
        title: { name: "Inventory", background: { animation: titleTex, fill: { width: "stretch", height: "stretch" } } },
        panel: {
            x: hostApi.runtime.number.of(50),
            y: hostApi.runtime.number.of(100),
            width: hostApi.runtime.number.of(300),
            height: hostApi.runtime.number.of(100),
            layout: "row",
            overflow: {
                width: "scroll",
                height: "show",
                barSize: 16,
                texture: {
                    track: { animation: portrait, fill: { width: "stretch", height: "stretch" } },
                    grabber: { animation: portrait, fill: { width: "stretch", height: "stretch" } },
                },
            },
            background: {
                animation: track,
                fill: { width: "stretch", height: "stretch" },
            },
            // Drop target: accepting the "land" drag type purchases the dropped land
            // (the drag type's onDrop fires the inventory's buy action).
            droppable: landDrag.droppable(),
        },
    }, [
        hostApi.ui.entityList("inventory-items", {
            group: module.container, list: "members",
            vertical: false,
        }, (entity) => [
            hostApi.ui.window(entity.id, {
                panel: {
                    width: hostApi.runtime.number.of(120),
                    height: hostApi.runtime.number.of(100),
                    layout: "column",
                },
            }, [
                hostApi.ui.panel(entity.id + ":portrait", {
                    panel: {
                        width: hostApi.runtime.number.of(100),
                        height: hostApi.runtime.number.of(60),
                        background: {
                            animation: portrait,
                            fill: {
                                width: "fit",
                                height: "stretch",
                                keepAspectRatio: true,
                            }
                        }
                    }
                }),
                hostApi.ui.panel(entity.id + ":stats", {
                    panel: {
                        width: hostApi.runtime.number.of(100),
                        height: hostApi.runtime.number.of(30),
                        layout: "column"
                    }
                }, [
                    hostApi.ui.field(entity.id + ":stats:name", {
                        entity: entity.entity,
                        map: "text",
                        name: "name",
                        fallback: "Unknown",
                    }, font),
                    hostApi.ui.field(entity.id + ":stats:cost", {
                        entity: entity.entity,
                        map: "number",
                        name: "cost",
                        fallback: "0",
                    }, font),
                ])
            ]),
        ]),
    ]);
};
