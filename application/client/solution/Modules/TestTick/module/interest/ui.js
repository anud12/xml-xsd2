import { getInterestModule } from "./interest";
export const interestUi = (hostApi, game) => {
    const font = hostApi.ui.setFont({ file: "fonts/Allura-Regular.ttf", size: 16, color: "#FFFFFF" });
    const module = getInterestModule(hostApi);
    const fill = hostApi.runtime.setAnimation(hostApi.runtime.string.of("fill"), {
        frames: [{ sprite: hostApi.ui.getSpritePNG("assets/loading_bar.png") }],
        duration: hostApi.runtime.number.of(1),
    });
    const track = hostApi.runtime.setAnimation(hostApi.runtime.string.of("track"), {
        frames: [{ sprite: hostApi.ui.getSpritePNG("assets/black_pixel.png") }],
        duration: hostApi.runtime.number.of(1),
    });
    const incrementEffect = hostApi.runtime.setEffect({
        name: hostApi.runtime.string.of("increment-effect"),
        apply: (context) => {
            context.getMutableEntityBy({
                filters: [(e) => e.id.isContainingExactly(hostApi.runtime.string.of("game"))],
            }).forEach((entity) => {
                entity.number_map.put(module.propertyKey, (current) => current.map(c => c.sum(hostApi.runtime.number.of(200))));
            });
        },
    });
    const increment = hostApi.runtime.setAction({
        name: hostApi.runtime.string.of("increment"),
        apply: (ctx) => {
            ctx.emitEffect(incrementEffect, {});
        },
    });
    hostApi.ui.window("progress", {
        panel: {
            x: hostApi.runtime.number.of(600),
            y: hostApi.runtime.number.of(400),
            width: hostApi.runtime.number.of(500),
            height: hostApi.runtime.number.of(30),
        },
    }, [
        hostApi.ui.progress("progress-bar", {
            panel: {
                x: hostApi.runtime.number.of(0),
                y: hostApi.runtime.number.of(0),
                width: hostApi.runtime.number.of(500),
                height: hostApi.runtime.number.of(30),
            },
            progress: {
                value: (entity) => entity.number_map.get(module.propertyKey).orElse(hostApi.runtime.number.of(0)),
                max: (entity) => module.maxValue,
                min: (entity) => hostApi.runtime.number.of(0),
                entity: game,
                steps: 100,
                fill: {
                    animation: fill,
                    fill: { width: "tile", height: "stretch" },
                },
                track: {
                    animation: track,
                    fill: { width: "tile", height: "stretch" },
                },
            },
        }),
    ]);
    hostApi.ui.window("add-btn", {
        panel: {
            x: hostApi.runtime.number.of(600),
            y: hostApi.runtime.number.of(440),
            width: hostApi.runtime.number.of(100),
            height: hostApi.runtime.number.of(40),
            background: {
                animation: track,
                fill: { width: "stretch", height: "stretch" },
            },
            onInputWhileHovered: (ctx) => {
                ctx.onInput([
                    (i) => i.type.isMouseButton().pressed,
                ])
                    .execute(() => {
                    ctx.emitAction(increment);
                });
            },
        },
    }, [
        hostApi.ui.field("add-label", { entity: game, map: "number", name: module.propertyKey, fallback: "0" }, font),
    ]);
};
