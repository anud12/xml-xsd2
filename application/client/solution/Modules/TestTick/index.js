import { getInterestModule } from "./module/interest/interest";
import { getLandModule } from "./module/land/land";
import { getInventoryModule } from "./module/inventory/inventory";
import { getValueModule } from "./module/value/value";
const MAP_CELLS = 10;
const MAP_WIDTH = 800;
const MAP_HEIGHT = 600;
const entry = (hostApi) => {
    const { number, string } = hostApi.runtime;
    const interest = getInterestModule(hostApi);
    const land = getLandModule(hostApi);
    getInventoryModule(hostApi);
    const value = getValueModule(hostApi);
    const game = hostApi.runtime.setEntity({
        id: string.of("game"),
        numberMap: { ...interest.entityNumberMap, ...value.entityNumberMap },
    });
    const border = hostApi.runtime.setAnimation(hostApi.runtime.string.of("inventory-title-tex"), {
        frames: [{ sprite: hostApi.ui.getSpritePNG("assets/black_pixel.png") }],
        duration: hostApi.runtime.number.of(1),
    });
    // interest.initialize();
    // land.initialize();
    // value.initialize();
    // interestUi(hostApi, game);
    // landUi(hostApi);
    // inventoryUi(hostApi);
    // valueUi(hostApi, game);
    const mcv = hostApi.runtime.setEntity({
        id: string.of("mcv"),
        numberMap: { movementSpeed: 10, resource: 70, x: 0, y: 0 },
        stringMap: { xKey: "x", yKey: "y" },
    });
    const map = hostApi.runtime.setEntity({
        id: string.of("mcv-map"),
        entityListMap: { members: [mcv] },
        numberMap: { sizeX: MAP_CELLS, sizeY: MAP_CELLS },
        stringMap: { outOfBoundsX: "clamp", outOfBoundsY: "clamp" },
    });
    const moveMcv = hostApi.runtime.setAction({
        name: string.of("move-mcv-to-cell"),
        apply: (ctx) => ctx.teleportTo({
            groupId: map, entityId: mcv, x: ctx.args.x, y: ctx.args.y, clamp: true,
        }),
    });
    const global = hostApi.runtime.setEntity({
        id: string.of("global"),
        numberMap: { Interest: 0 },
    });
    const portrait = hostApi.runtime.setAnimation(string.of("mcv-portrait"), {
        frames: [{ sprite: hostApi.ui.getSpritePNG("assets/mcv-portrait.png") }],
        duration: number.of(1),
        loop: true,
    });
    const titleTex = hostApi.runtime.setAnimation(string.of("mcv-title-tex"), {
        frames: [{ sprite: hostApi.ui.getSpritePNG("assets/black_pixel.png") }],
        duration: number.of(1),
    });
    const titleCellTex = hostApi.runtime.setAnimation(string.of("mcv-cell-title-tex"), {
        frames: [{ sprite: hostApi.ui.getSpritePNG("assets/black_pixel.png") }],
        duration: number.of(1),
    });
    const mapCell = hostApi.runtime.setAnimation(string.of("mcv-map-cell"), {
        frames: [{ sprite: hostApi.ui.getSpritePNG("assets/map-cell.png") }],
        duration: number.of(1),
        loop: true,
    });
    hostApi.ui.setScreen({ screen: { anchorChild: "center" } }, hostApi.ui.window("mcv-map-view", {
        panel: { width: number.of(MAP_WIDTH), height: number.of(MAP_HEIGHT), anchorChild: "center" },
        camera: {
            edgePan: true,
            pan: true,
            keyboardPan: true,
            zoom: "viewportCenterAnchor",
            // limit: {
            //   offset: 20,
            //   overscroll: "keepInside"
            // }
        },
    }, [hostApi.ui.trackView("mcv-map-view-content", {
            panel: {
                width: MAP_WIDTH, height: MAP_HEIGHT, resize: true,
                onInputWhileHovered: (ctx) => {
                    ctx.onInput([
                        (i) => i.type.isMouseButton().pressed,
                    ])
                        .execute((i) => {
                        ctx.emitAction(moveMcv, { x: i.cursor.getX(), y: i.cursor.getY() });
                    });
                },
            },
            trackView: {
                emptyCell: () => ({ animation: mapCell, fill: { width: "stretch", height: "stretch", keepAspectRatio: false } }),
                headerLength: 20, headerBackground: "assets/mcv-portrait.png",
                columns: () => Object.fromEntries(Array.from({ length: MAP_CELLS }, (_, i) => [i, MAP_WIDTH / MAP_CELLS])),
                rows: () => Object.fromEntries(Array.from({ length: MAP_CELLS }, (_, i) => [i, MAP_HEIGHT / MAP_CELLS])),
            },
        }, (ctx) => [ctx.add(mcv, {
                x: (entity) => entity.number_map.get("x").orElse(number.of(0)),
                y: (entity) => entity.number_map.get("y").orElse(number.of(0)),
            }, {
                background: { animation: portrait, fill: { width: "fit", height: "fit", keepAspectRatio: true } },
                onHover: {
                    window: () => ({
                        options: {
                            panel: {
                                width: number.of(190),
                                height: number.of(110),
                                title: {
                                    name: "MCV cell",
                                    background: { animation: titleCellTex, fill: { width: "stretch", height: "stretch" } }
                                },
                                layout: "column",
                                pinnable: { key: "P" },
                                position: { cursor: { offset: { x: 12, y: 12 } } },
                            }
                        },
                        children: [
                            hostApi.ui.panel("minimap-stats-x-row", { panel: { layout: "row" } }, [
                                hostApi.ui.text("minimap-stats-x-label", "Cell X: "),
                                hostApi.ui.field("minimap-stats-x", { entity: mcv, map: "number", name: "x", fallback: "0" }),
                            ]),
                            hostApi.ui.panel("minimap-stats-y-row", { panel: { layout: "row" } }, [
                                hostApi.ui.text("minimap-stats-y-label", "Cell Y: "),
                                hostApi.ui.field("minimap-stats-y", { entity: mcv, map: "number", name: "y", fallback: "0" }),
                            ]),
                            hostApi.ui.panel("minimap-stats-resource-row", { panel: { layout: "row" } }, [
                                hostApi.ui.text("minimap-stats-resource-label", "MCV resource: "),
                                hostApi.ui.field("minimap-stats-resource", { entity: mcv, map: "number", name: "resource", fallback: "0" }),
                            ]),
                        ],
                    }),
                },
            })])]));
    hostApi.ui.window("mcv-window", {
        title: {
            name: "MCV",
            background: {
                animation: titleTex,
                fill: {
                    width: "stretch",
                    height: "stretch"
                }
            }
        },
        panel: {
            width: number.of(280),
            height: number.of(140),
            border: {
                width: 50,
                placement: "inside",
                texture: {
                    fill: {
                        width: "tile",
                        height: "tile"
                    },
                    animation: border,
                },
                resize: {
                    horizontal: true,
                    vertical: true,
                }
            }, layout: "row"
        },
        camera: {
            edgePan: true,
            pan: true,
            keyboardPan: true,
            zoom: "viewportCenterAnchor",
            limit: {
                offset: 20,
                overscroll: "keepInside"
            }
        }
    }, [
        hostApi.ui.panel("mcv-portrait", {
            panel: {
                width: number.of(80), height: number.of(80),
                background: { animation: portrait, fill: { width: "fit", height: "stretch", keepAspectRatio: true } },
            },
        }),
        hostApi.ui.panel("mcv-values", {
            panel: { width: number.of(180), height: number.of(110), layout: "column" },
        }, [
            hostApi.ui.panel("mcv-speed-row", { panel: { layout: "row" } }, [
                hostApi.ui.text("mcv-speed-label", "Movement Speed: "),
                hostApi.ui.field("mcv-speed-value", { entity: mcv, map: "number", name: "movementSpeed", fallback: "0" }),
            ]),
            hostApi.ui.panel("mcv-resource-row", { panel: { layout: "row" } }, [
                hostApi.ui.text("mcv-resource-label", "Resource: "),
                hostApi.ui.field("mcv-resource-value", { entity: mcv, map: "number", name: "resource", fallback: "0" }),
            ]),
            hostApi.ui.progress("mcv-resource", {
                panel: { width: number.of(140), height: number.of(24) },
                progress: {
                    fill: "assets/resource-fill.png",
                    track: "assets/resource-track.png",
                    entity: mcv,
                    min: () => number.of(0),
                    max: () => number.of(100),
                    value: (entity) => entity.number_map.get("resource").orElse(number.of(0)),
                },
            }),
            hostApi.ui.panel("mcv-interest-row", { panel: { layout: "row" } }, [
                hostApi.ui.text("mcv-interest-label", "Interest: "),
                hostApi.ui.field("mcv-interest-value", { entity: global, map: "number", name: "Interest", fallback: "0" }),
            ]),
        ]),
    ]);
};
export default entry;
