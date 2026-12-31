using System.IO;
using System.Runtime.CompilerServices;

using Godot;
using GdUnit4;
using GdUnit4.Examples.Basics.Setup.Sources.UI;
using NewGameProject.Runtime;
using NewGameProject.Tests.XUnit;
using Vector2 = Godot.Vector2;

namespace GdUnit4.Examples.Basics.Setup.Test.Modules.Ecocide;

/// <summary>
/// Ecocide module: an MCV on the DE-GRIDDED 10_000_000 x 10_000_000 world
/// (raw i64 integer units — the declared play area resolves at 1000 px per
/// unit of the old scale: 1 unit = 1/1000 of a declared px of the old
/// scale) rendered as plain panels. The map group declares the world
/// rectangle fromBoundingPoints(0..10_000_000) and its sizeX/sizeY carry
/// the world extent, so a click resolves to a WORLD-UNIT destination (the
/// layout group's cursor cell IS the inverse of the view transform). The MCV
/// and the
/// resource patches carry 320_000x320_000 footprints (the 320px hitbox at
/// the new declaration scale — 19.2 screen px on the 600px map, unchanged
/// by the x1000 rescale); the march rate is 51_500 world units per tick
/// (51.5 old-scale units x 1000 — the same ticks-to-cross ratio as the
/// legacy 103 rate — kept low through the footprint bump); the view maps
/// world -> screen with a single scale (600/10_000_000 = 0.00006) and the
/// markers bind position x scale at the footprint's on-view size (MARKER =
/// FOOTPRINT x VIEW_SCALE = 19.2 px), centred on the position. Clicking the
/// MCV toggles its selection (a detail window with name + position
/// materializes via the selection entity-view); clicking the map while
/// selected issues a pathfinding move order (the step effect gates on
/// selected > 0); the MCV marches 51_500 world units per tick toward the
/// goal along the visibility-graph route.
/// Deploying flips the MCV into a "Construction Yard": the `isMovable` tag
/// drops to 0 (the movement gate), the name changes, the marker graphic
/// swaps to the yard sprite, and the deploy button disappears — deployment
/// is irreversible and the yard has no actions of its own.
/// Resource patches: twenty-four gold-ore entities spawn at distinct world
/// positions — rejection-sampled draws (number.random's predicate form) off
/// the shared seeded LXM stream over the inner world rectangle, MIN_SPACING
/// (960_000 units — the legacy 3x-footprint ratio, 3 x 320_000) away from
/// the MCV spawn and each other; the seed is pinned to 0x7FFFFFFF so the
/// layout (and the goldens below) is reproducible. Each patch renders a
/// marker panel on the map and joins the collision participant set with a
/// 320_000x320_000 footprint: the visibility-graph planner routes around
/// the footprint-inflated corners (the Minkowski sum with the mover's
/// half-extents 160_000) and the contact model bumps the MCV at their
/// doorstep.
/// </summary>
[TestSuite]
public partial class EcocideModuleTests : Steps
{
    /// The MCV marker panel the engine positions live from the entity's x/y.
    const string McvItem = "ecocide-mcv-marker";

    /// Local click offset at the centre of a marker panel: the markers draw
    /// at the footprint's on-view size (FOOTPRINT x VIEW_SCALE = 19.2 px),
    /// so the offset is the half-marker (MARKER / 2 = 9.6 px).
    static readonly Vector2 MarkerCenter = new(9.6f, 9.6f);
    /// The deployed yard's marker panel (swapped in by the marker entity view).
    const string YardItem = "ecocide-yard-marker";

    /// The resource-layout goldens for the pinned seed 0x7FFFFFFF, in draw
    /// order (resource-0 .. resource-23): the rejection sampler keeps every
    /// draw MIN_SPACING (960_000 units — the legacy 3x-footprint ratio) from
    /// the MCV spawn (0,0) and from every previously drawn patch, so every
    /// position is distinct, well-spaced and none sits on the spawn. World
    /// units. Re-probed after the x1000 domain rescale: the sampler's flat
    /// index domain (side^2, side = WORLD - 2*MARGIN + 1) re-chops at the
    /// new scale (side 9_681 -> 9_680_001), so the draws are NOT the old
    /// positions x 1000 — these are the probed live layout.
    static readonly (double X, double Y)[] ResourceGoldens =
    {
        (3747049, 3031484), (7242107, 3673309), (2665217, 6502013), (4306998, 6066275),
        (7437847, 4874054), (9124409, 7970402), (9108909, 9126579), (390460, 6569123),
        (1828145, 7942329), (7743387, 1363684), (6065389, 2682370), (800714, 872093),
        // Draws 12..23 (the RESOURCE_COUNT 12 -> 24 doubling): the sampler
        // draws sequentially off the seeded LXM stream, so the first 12
        // positions are IDENTICAL to the pre-doubling goldens — these
        // entries only ADD draws.
        (7693227, 6431003), (2272486, 377092), (884366, 2459320), (9772545, 4438584),
        (6745171, 9025728), (4583409, 4960708), (3407069, 4396579), (4475128, 7275299),
        (9628793, 2326317), (5555061, 1343298), (4764064, 9596194), (1173043, 4840521),
    };

    async Task<AssertScene> SetupEcocide()
    {
        CleanupArchive();
        // GdUnit runs every test class in ONE Godot process: the runtime's
        // entity state survives a test, so a previous test's selection /
        // position / logisticRange leak into the next one. ClearState resets
        // the runtime before each archive is processed.
        RuntimeInterop.ClearState();
        // Pin the resource-layout goldens to the default seed (set explicitly
        // so the layout cannot drift if an earlier test left another seed).
        RuntimeInterop.SetSeed(0x7FFFFFFF);
        // The module emits as multiple ESM files (index.js + constants.js +
        // module/**); archive every emitted .js so the runtime's relative
        // import resolution finds them all.
        AddFileToArchive("../../../Modules/Ecocide/manifest.json", "manifest.json")
            .AddFileToArchive("../../../Modules/Ecocide/assets/black_pixel.png", "assets/black_pixel.png")
            // The command-panel rework sprites (art agent contract): the
            // title banner strip, the nine-patch command frame and the
            // raised button face.
            .AddFileToArchive("../../../Modules/Ecocide/assets/title-strip.png", "assets/title-strip.png")
            .AddFileToArchive("../../../Modules/Ecocide/assets/command-frame.png", "assets/command-frame.png")
            .AddFileToArchive("../../../Modules/Ecocide/assets/button.png", "assets/button.png")
            .AddFileToArchive("../../../Modules/Ecocide/assets/mcv-portrait.png", "assets/mcv-portrait.png")
            .AddFileToArchive("../../../Modules/Ecocide/assets/yard.png", "assets/yard.png")
            .AddFileToArchive("../../../Modules/Ecocide/assets/map-cell.png", "assets/map-cell.png")
            .AddFileToArchive("../../../Modules/Ecocide/assets/resource.png", "assets/resource.png")
            .AddFileToArchive("../../../Modules/Ecocide/assets/extractor.png", "assets/extractor.png")
            .AddFileToArchive("../../../Modules/Ecocide/assets/selection-circle.png", "assets/selection-circle.png");
        var outDir = ModuleOutDir();
        foreach (var js in Directory.GetFiles(outDir, "*.js", SearchOption.AllDirectories))
        {
            var rel = Path.GetRelativePath(outDir, js).Replace('\\', '/');
            AddFileToArchive("../../../Modules/Ecocide/" + rel, rel);
        }
        EnsureDllAccessible().ProcessArchive();
        var scene = await AttachUiScene();
        ClearSimulatedMouse();
        ResetMapCamera(scene);
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(3);
        return scene;
    }

    /// Absolute path of the module's emitted output folder, resolved from
    /// this test file's location (same relative layout AddFileToArchive uses).
    static string ModuleOutDir([CallerFilePath] string callerPath = "") =>
        Path.GetFullPath(Path.Combine(Path.GetDirectoryName(callerPath)!, "..", "..", "..", "Modules", "Ecocide"));

    [TestCategory("Modules")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_a_fresh_game_the_mcv_should_be_unselected()
    {
        var scene = await SetupEcocide();
        var mcv = EntityInterop.GetEntityById("mcv");
        Assertions.AssertThat(mcv).IsNotNull();
        // The spawn is the world rectangle's corner (0,0) — world units.
        Assertions.AssertThat(mcv!.X).IsEqual(0.0);
        Assertions.AssertThat(mcv.Y).IsEqual(0.0);
        // No selection => the detail entity-view item never materializes.
        Assertions.AssertThat(scene.GetWindowOrNull("mcv-detail")).IsNull();
        // Visual pin: the untouched board — MCV marker at the (0,0) corner,
        // the resource patches at their golden layout, no ring, no detail.
        await AssertMapViewport(scene, "expected/fresh-game.png");
    }

    [TestCategory("Modules")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_the_resource_bar_it_should_track_every_resource_amount()
    {
        var scene = await SetupSelectedEcocide();

        // The bar is always visible (no selection needed) and renders the
        // Building Points resource at its carried amount: 0 while movable.
        Assertions.AssertThat(scene.GetWindowOrNull("ecocide-resource-host"))
            .OverrideFailureMessage("Resource bar did not materialize").IsNotNull();
        scene.AssertPanelThat("ecocide-res-building-points").HasContentText("0");

        // Deploying grants the budget; the bound field re-resolves every
        // tick, so the bar reacts without any view rewiring.
        RuntimeInterop.emitAction("ecocide-deploy-action");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("ecocide-res-building-points").HasContentText("10");
    }

    [TestCategory("Modules")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_left_click_on_the_mcv_it_should_be_selected_and_show_the_detail_window()
    {
        var scene = await SetupEcocide();
        var item = scene.GetWindowOrNull(McvItem);
        Assertions.AssertThat(item).OverrideFailureMessage($"No item window {McvItem}").IsNotNull();

        // Click the MCV marker (left press+release, like a user).
        Click(item!, MarkerCenter, MouseButton.Left);
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);

        // The detail window materializes inside the detail host with the
        // MCV's name and world-unit position.
        var detail = scene.GetWindowOrNull("mcv-detail");
        Assertions.AssertThat(detail).OverrideFailureMessage("Detail window did not materialize").IsNotNull();
        scene.AssertPanelThat("mcv-name").HasContentText("MCV");
        scene.AssertPanelThat("mcv-x").HasContentText("0");
        scene.AssertPanelThat("mcv-y").HasContentText("0");
        // Visual pin: selected state — the ring at the default logistic range
        // around the corner-spawned MCV plus the detail window overlay.
        await AssertMapViewport(scene, "expected/selected.png");
    }

    [TestCategory("Modules")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_a_second_left_click_on_the_mcv_it_should_deselect()
    {
        var scene = await SetupEcocide();
        var item = scene.GetWindowOrNull(McvItem);
        Click(item!, MarkerCenter, MouseButton.Left);
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(scene.GetWindowOrNull("mcv-detail")).IsNotNull();

        // Clicking the marker again toggles the selection off.
        Click(item!, MarkerCenter, MouseButton.Left);
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(scene.GetWindowOrNull("mcv-detail")).IsNull();
    }

    [TestCategory("Modules")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_a_left_click_on_an_empty_cell_while_selected_it_should_not_move_the_mcv()
    {
        var scene = await SetupEcocide();
        var item = scene.GetWindowOrNull(McvItem);
        Click(item!, MarkerCenter, MouseButton.Left);
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(scene.GetWindowOrNull("mcv-detail")).IsNotNull();

        // Click the panel centre (300, 300) while selected: the layout group
        // resolves it to the world-unit destination (5_000_000, 5_000_000),
        // but the map
        // panel's press predicate accepts RIGHT presses only (buttonIndex 2),
        // so the left press issues no move order — the MCV stays at spawn
        // (the move command is right-click; selection is left-click).
        Click(scene.GetWindowOrNull("ecocide-map-view-content")!, new Vector2(300, 300), MouseButton.Left);
        RuntimeInterop.RunIteration(3);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(EntityInterop.GetEntityById("mcv")!.X).IsEqual(0.0);
        Assertions.AssertThat(EntityInterop.GetEntityById("mcv")!.Y).IsEqual(0.0);

        // Still selected: the detail window stays open and tracks the live position.
        Assertions.AssertThat(scene.GetWindowOrNull("mcv-detail")).IsNotNull();
        scene.AssertPanelThat("mcv-x").HasContentText("0");
    }

    /// <summary>
    /// Button discrimination on the map: the move order rides RIGHT presses
    /// only, so a scroll-wheel event (modelled as a button press with index
    /// WHEEL_DOWN) and a middle click never issue orders — the old
    /// "any pressed button moves" predicate let both through.
    /// </summary>
    [TestCategory("Modules")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_a_scroll_or_middle_click_on_the_map_it_should_not_move_the_mcv()
    {
        var scene = await SetupEcocide();
        // Select first: the move gate is open, so only button discrimination
        // can keep the wheel/middle presses order-free.
        Click(scene.GetWindowOrNull(McvItem)!, MarkerCenter, MouseButton.Left);
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        Click(scene.GetWindowOrNull("ecocide-map-view-content")!, new Vector2(300, 300), MouseButton.WheelDown);
        Click(scene.GetWindowOrNull("ecocide-map-view-content")!, new Vector2(300, 300), MouseButton.Middle);
        RuntimeInterop.RunIteration(3);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(EntityInterop.GetEntityById("mcv")!.X).IsEqual(0.0);
        Assertions.AssertThat(EntityInterop.GetEntityById("mcv")!.Y).IsEqual(0.0);
    }

    /// <summary>
    /// Bubbling: a wheel press over the map is rejected by the move
    /// predicate (right-press only), so the dispatch is not consumed and the
    /// event keeps bubbling up the native GUI walk — the camera clip's wheel
    /// zoom (OnCameraGuiInput) receives it and zooms, while the MCV stays at
    /// spawn (no move order). The pre-fix dispatch marked EVERY button event
    /// handled (SetInputAsHandled ran even when the JS predicates rejected
    /// the event), so the wheel never reached the camera while the cursor
    /// sat on the map.
    /// </summary>
    [TestCategory("Modules")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_a_scroll_wheel_over_the_map_it_should_zoom_the_camera_not_move_the_mcv()
    {
        var scene = await SetupEcocide();
        var window = scene.GetWindowOrNull("ecocide-map-view")!;
        var content = window.CameraContent!;
        var scaleBefore = content.Scale;
        Click(scene.GetWindowOrNull("ecocide-map-view-content")!, new Vector2(300, 300), MouseButton.WheelDown);
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        // Zoomed out (WheelDown = negative steps) and no move order fired.
        Assertions.AssertThat(content.Scale.X < scaleBefore.X)
            .OverrideFailureMessage($"camera scale did not shrink: {scaleBefore.X} -> {content.Scale.X}").IsTrue();
        Assertions.AssertThat(EntityInterop.GetEntityById("mcv")!.X).IsEqual(0.0);
    }

    [TestCategory("Modules")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_a_move_click_while_unselected_it_should_not_move_the_mcv()
    {
        var scene = await SetupEcocide();
        // The move gate (selected > 0) is closed: the click is a no-op.
        Click(scene.GetWindowOrNull("ecocide-map-view-content")!, new Vector2(440, 30), MouseButton.Right);
        RuntimeInterop.RunIteration(3);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(EntityInterop.GetEntityById("mcv")!.X).IsEqual(0.0);
    }

    [TestCategory("Modules")]
    [TestCase(Timeout = 60_000)]
    [RequireGodotRuntime]
    public async Task Given_a_move_order_the_mcv_should_march_to_the_destination()
    {
        var scene = await SetupEcocide();

        // Select the MCV: a move order is only issued while selected.
        Click(scene.GetWindowOrNull(McvItem)!, MarkerCenter, MouseButton.Left);
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);

        // Fire the move order toward (2_400_000, 0): the visibility-graph
        // planner resolves the taut polyline lazily on the first advance
        // (the corridor is clear of every footprint-inflated patch), then
        // one 51_500-unit step per tick.
        RuntimeInterop.emitAction("ecocide-move-mcv", "{\"x\": 2400000, \"y\": 0}");
        for (var i = 0; i < 20; i++)
        {
            RuntimeInterop.RunIteration(1);
            await runner.SimulateFrames(1);
            await Task.Delay(2);
            if (EntityInterop.GetEntityById("mcv")!.X > 0.0) break;
        }
        var mcv = EntityInterop.GetEntityById("mcv");
        Assertions.AssertThat(mcv!.X).IsEqual(51500.0);
        Assertions.AssertThat(mcv.Y).IsEqual(0.0);

        // Spin to the destination (the arrival snap lands exactly on it).
        await MarchMcvTo(2400000.0, 0.0, 80);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(EntityInterop.GetEntityById("mcv")!.X).IsEqual(2400000.0);
        Assertions.AssertThat(EntityInterop.GetEntityById("mcv")!.Y).IsEqual(0.0);
        // Visual pin: mid-destination — the marker tracks the MCV live and
        // the ring rides along with the selection.
        await AssertMapViewport(scene, "expected/marched.png");

        // The route is done: the recurring schedule died when active() went
        // absent on arrival, so further ticks do not move the MCV.
        RuntimeInterop.RunIteration(2);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(EntityInterop.GetEntityById("mcv")!.X).IsEqual(2400000.0);

        // The marker panel tracks the MCV live: world (2_400_000, 0) =>
        // marker at (2_400_000 * 0.00006 - 9.6, 0 * 0.00006 - 9.6) =
        // (134.4, -9.6) within the map panel (the marker draws at the
        // footprint's on-view size — MARKER = FOOTPRINT x VIEW_SCALE =
        // 19.2 px — centred on position x scale; local Position is
        // camera-independent). The x1000 rescale leaves these screen-px
        // pins unchanged (WORLD and FOOTPRINT both scaled x1000).
        var marker = scene.GetWindowOrNull(McvItem)!;
        Assertions.AssertThat(marker.Position).IsEqual(new Vector2(134.4f, -9.6f));

        // The MCV stayed selected through the march: the detail window
        // shows its live position.
        Assertions.AssertThat(scene.GetWindowOrNull("mcv-detail")).IsNotNull();
        scene.AssertPanelThat("mcv-x").HasContentText("2400000");
    }

    /// <summary>
    /// Right-click moves the MCV: the engine dispatches every button state
    /// (UiWindow.OnGuiInput), so a right press reaches the map's handler —
    /// its press predicate accepts RIGHT presses only (buttonIndex 2). The
    /// MCV is selected first so
    /// the move gate is open; the click resolves to the world-unit
    /// destination (5_000_000, 5_000_000), so after one iteration the MCV
    /// has stepped 51_500 units along the bent route (the diagonal detours
    /// around resource-11's inflated bottom-right corner (1120714, 552093)
    /// — the probed landing (46198, 22759): the diagonal moves both axes).
    /// </summary>
    [TestCategory("Modules")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_right_click_on_the_map_it_should_move_the_mcv()
    {
        var scene = await SetupEcocide();
        // Select first: the move gate is open.
        Click(scene.GetWindowOrNull(McvItem)!, MarkerCenter, MouseButton.Left);
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        Click(scene.GetWindowOrNull("ecocide-map-view-content")!, new Vector2(300, 300), MouseButton.Right);
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        // One march step toward (5_000_000, 5_000_000): the diagonal moves
        // both axes.
        Assertions.AssertThat(EntityInterop.GetEntityById("mcv")!.X).IsEqual(46198.0);
        Assertions.AssertThat(EntityInterop.GetEntityById("mcv")!.Y).IsEqual(22759.0);
    }

    // ─── Move-command replacement (last-wins, single pending-target slot) ───

    /// <summary>
    /// Two move commands in the SAME tick (two emitAction calls before one
    /// RunIteration): the second REPLACES the first in the pending-target
    /// slot (the MCV's moveX/moveY keys), and the action kicks the step
    /// effect iff the slot was EMPTY before its put — so the tick yields
    /// exactly ONE step (51_500 units) toward the LAST target
    /// (2_400_000, 0): no 103_000-unit same-tick spike. The march then
    /// continues to the last target; the first target (960_000, 0) was
    /// replaced and never walked to.
    /// </summary>
    [TestCategory("Modules")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_two_move_commands_in_the_same_tick_it_should_take_one_step_to_the_last_target()
    {
        var scene = await SetupEcocide();
        // Select the MCV: the move gate is open.
        Click(scene.GetWindowOrNull(McvItem)!, MarkerCenter, MouseButton.Left);
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);

        // Two commands before one iteration — the last one wins the slot.
        RuntimeInterop.emitAction("ecocide-move-mcv", "{\"x\": 960000, \"y\": 0}");
        RuntimeInterop.emitAction("ecocide-move-mcv", "{\"x\": 2400000, \"y\": 0}");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        // Exactly ONE step (51_500 units) toward the LAST target — not a
        // 103_000-unit spike.
        Assertions.AssertThat(EntityInterop.GetEntityById("mcv")!.X).IsEqual(51500.0);
        Assertions.AssertThat(EntityInterop.GetEntityById("mcv")!.Y).IsEqual(0.0);

        // The march continues to the LAST target (2_400_000, 0) at
        // 51_500/tick — the replaced first target (960_000, 0) is never
        // walked to.
        RuntimeInterop.RunIteration(46);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(EntityInterop.GetEntityById("mcv")!.X).IsEqual(2400000.0);
        Assertions.AssertThat(EntityInterop.GetEntityById("mcv")!.Y).IsEqual(0.0);
    }

    /// <summary>
    /// Triple same-tick command (three emitAction calls before one
    /// RunIteration): still exactly ONE step (51_500 units) toward the LAST
    /// target (2_400_000, 0) — the N× spike dies by construction (the slot's
    /// first put kicks; the later puts only overwrite it).
    /// </summary>
    [TestCategory("Modules")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_three_move_commands_in_the_same_tick_it_should_take_one_step_to_the_last_target()
    {
        var scene = await SetupEcocide();
        Click(scene.GetWindowOrNull(McvItem)!, MarkerCenter, MouseButton.Left);
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);

        // Three commands before one iteration: only the FIRST kick fires
        // (the slot was empty before that put); the slot ends on the LAST
        // target.
        RuntimeInterop.emitAction("ecocide-move-mcv", "{\"x\": 480000, \"y\": 0}");
        RuntimeInterop.emitAction("ecocide-move-mcv", "{\"x\": 960000, \"y\": 0}");
        RuntimeInterop.emitAction("ecocide-move-mcv", "{\"x\": 2400000, \"y\": 0}");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(EntityInterop.GetEntityById("mcv")!.X).IsEqual(51500.0);
        Assertions.AssertThat(EntityInterop.GetEntityById("mcv")!.Y).IsEqual(0.0);

        // One step per tick to the LAST target (2_400_000, 0).
        RuntimeInterop.RunIteration(46);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(EntityInterop.GetEntityById("mcv")!.X).IsEqual(2400000.0);
        Assertions.AssertThat(EntityInterop.GetEntityById("mcv")!.Y).IsEqual(0.0);
    }

    /// <summary>
    /// Mid-walk replacement: a move command issued while the route is
    /// active retargets — the next fire sets the new goal (the old goal's
    /// resolved polyline is discarded, re-resolving from the CURRENT
    /// position) and the positions stay continuous: the kick tick steps
    /// exactly 51_500 units from (51_500, 0) along the NEW bearing toward
    /// (3_674_069, 4_235_579) — no spike, no teleport, no jump back onto the
    /// old route — and the replacement route then completes with one step per
    /// tick, resting TOUCHING the new obstacle's inflated footprint: the
    /// goal (3_674_069, 4_235_579) now sits INSIDE resource-18's inflated
    /// rect (the x1000 rescale re-chopped the sampler domain, so the goal is
    /// re-anchored to the NEW resource-18 at (3407069, 4396579) — the same
    /// offset the old goal had from the old resource-18), so the MCV rests
    /// at (3727069, 4223151) on the rect's right face.
    /// </summary>
    [TestCategory("Modules")]
    [TestCase(Timeout = 60_000)]
    [RequireGodotRuntime]
    public async Task Given_a_move_command_mid_walk_it_should_replace_the_route_with_continuous_positions()
    {
        var scene = await SetupEcocide();
        Click(scene.GetWindowOrNull(McvItem)!, MarkerCenter, MouseButton.Left);
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);

        // First command: one 51_500-unit step along (0,0) -> (2_400_000, 0).
        RuntimeInterop.emitAction("ecocide-move-mcv", "{\"x\": 2400000, \"y\": 0}");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(EntityInterop.GetEntityById("mcv")!.X).IsEqual(51500.0);
        Assertions.AssertThat(EntityInterop.GetEntityById("mcv")!.Y).IsEqual(0.0);

        // Replace mid-walk: the pending slot is empty again (the first
        // command's fire consumed it), so this command kicks once — the
        // fire retargets to (3_674_069, 4_235_579) and steps from
        // (51_500, 0).
        RuntimeInterop.emitAction("ecocide-move-mcv", "{\"x\": 3674069, \"y\": 4235579}");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        // Continuous: the kick tick moves EXACTLY one 51_500-unit step from
        // (51_500, 0) along the new bearing — toward resource-11's inflated
        // bottom-right corner (1120714, 552093), the first obstacle on this
        // bearing (the probed landing (97260, 23628)): no spike, no jump,
        // no teleport back onto the old route.
        Assertions.AssertThat(EntityInterop.GetEntityById("mcv")!.X).IsEqual(97260.0);
        Assertions.AssertThat(EntityInterop.GetEntityById("mcv")!.Y).IsEqual(23628.0);
        // The step left (51_500, 0) along the new bearing (Y > 0: the old
        // goal's heading was pure +x).
        var mcv = EntityInterop.GetEntityById("mcv")!;
        Assertions.AssertThat(mcv.Y > 0.0)
            .OverrideFailureMessage($"kick tick did not step along the new bearing: ({mcv.X}, {mcv.Y})").IsTrue();

        // The replacement route completes: the goal (3_674_069, 4_235_579)
        // sits INSIDE resource-18's inflated footprint (3087069..3727069 x
        // 4076579..4716579 — the x1000 rescale re-chopped the sampler
        // domain, putting resource-18 on this bearing), so the route
        // resolves via the rect's bottom-right corner (3727069, 4076579)
        // and the §3b slide walks the MCV up the RIGHT face (x = 3727069;
        // the one-tick interior transient (3710783, 4125436) self-corrects
        // back onto the face) to the rest (3727069, 4223151) — the MCV
        // rests TOUCHING the patch cell (mover left 3567069 = patch right
        // 3567069), never entering it (the move schedule dies on arrival;
        // 117 ticks after the kick).
        RuntimeInterop.RunIteration(117);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(Pos("mcv") == (3727069.0, 4223151.0))
            .OverrideFailureMessage($"the resting position is {Pos("mcv")}").IsTrue();
    }

    /// <summary>
    /// Stop removes the pending slot + clears the goal: the MCV freezes
    /// mid-march (the armed schedule dies on its own — active() goes
    /// absent), and a stray idle fire after the stop (the step effect
    /// queued DIRECTLY, bypassing the action and the slot put) no-ops —
    /// the slot is empty and the route is inactive. A fresh command after
    /// the stop works again: the slot was removed (empty), so the kick
    /// fires and one step resumes.
    /// </summary>
    [TestCategory("Modules")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_a_stop_the_pending_slot_and_goal_are_removed_and_stray_fires_no_op()
    {
        var scene = await SetupEcocide();
        Click(scene.GetWindowOrNull(McvItem)!, MarkerCenter, MouseButton.Left);
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);

        // March one tick, then stop mid-walk.
        RuntimeInterop.emitAction("ecocide-move-mcv", "{\"x\": 2400000, \"y\": 0}");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(EntityInterop.GetEntityById("mcv")!.X).IsEqual(51500.0);

        RuntimeInterop.emitAction("ecocide-move-stop-action");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        // Frozen: the goal is gone, the armed schedule dies (the pre-gate
        // sees active() absent) — no further steps.
        RuntimeInterop.RunIteration(3);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(EntityInterop.GetEntityById("mcv")!.X).IsEqual(51500.0);
        Assertions.AssertThat(EntityInterop.GetEntityById("mcv")!.Y).IsEqual(0.0);

        // Stray idle fire after the stop = no-op: queue the step effect
        // directly (bypassing the action + the slot put) — the slot is
        // empty and the route is inactive, so nothing moves.
        RuntimeInterop.PublishActionArgsAndQueueEffect(
            "ecocide-move-mcv", "ecocide-move-step", "{\"x\": 6000000, \"y\": 0}");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(EntityInterop.GetEntityById("mcv")!.X).IsEqual(51500.0);
        Assertions.AssertThat(EntityInterop.GetEntityById("mcv")!.Y).IsEqual(0.0);

        // A fresh command after the stop works again: the slot was removed
        // (empty), so the kick fires and one step resumes toward
        // (2_400_000, 0).
        RuntimeInterop.emitAction("ecocide-move-mcv", "{\"x\": 2400000, \"y\": 0}");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(EntityInterop.GetEntityById("mcv")!.X).IsEqual(103000.0);
        Assertions.AssertThat(EntityInterop.GetEntityById("mcv")!.Y).IsEqual(0.0);
    }

    // ─── Deploy ────────────────────────────────────────────────────────────

    /// Selects the MCV (so the detail window with the deploy button exists).
    /// <summary>
    /// The logistic area is standing information once the yard is DEPLOYED:
    /// the ring shows WITHOUT selection and stays up across deselect. While
    /// the MCV is undeployed the ring keeps following the selection as before
    /// (select shows it, deselect removes it).
    /// </summary>
    [TestCategory("Modules")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_the_mcv_is_deployed_the_logistic_area_should_always_show()
    {
        var scene = await SetupEcocide();

        // Undeployed + unselected: no ring.
        Assertions.AssertThat(scene.GetWindowOrNull("mcv-ring"))
            .OverrideFailureMessage("Ring materialized before selection").IsNull();

        // Select: the ring shows (the selection affordance, undeployed).
        Click(scene.GetWindowOrNull(McvItem)!, MarkerCenter, MouseButton.Left);
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(scene.GetWindowOrNull("mcv-ring")).IsNotNull();

        // Deselect while undeployed: the ring goes away again.
        Click(scene.GetWindowOrNull(McvItem)!, MarkerCenter, MouseButton.Left);
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(scene.GetWindowOrNull("mcv-ring"))
            .OverrideFailureMessage("Ring survived deselect while undeployed").IsNull();

        // Deploy: the ring materializes and is ALWAYS up afterwards.
        RuntimeInterop.emitAction("ecocide-deploy-action");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(scene.GetWindowOrNull("mcv-ring"))
            .OverrideFailureMessage("Deployed yard shows no logistic area").IsNotNull();

        // Selecting and deselecting the yard does not take it down.
        Click(scene.GetWindowOrNull(YardItem)!, MarkerCenter, MouseButton.Left);
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        Click(scene.GetWindowOrNull(YardItem)!, MarkerCenter, MouseButton.Left);
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(scene.GetWindowOrNull("mcv-ring"))
            .OverrideFailureMessage("Ring dropped on deselect while deployed").IsNotNull();
    }

    /// <summary>
    /// The logistic ring is a bare decorative division: its rectangle must
    /// not swallow (or re-route) presses meant for other layers. A LEFT
    /// press on the map background INSIDE the ring's rectangle but away
    /// from the marker used to bubble up the ring's ancestor chain into
    /// the MARKER's toggle handler — flipping the MCV's selection off from
    /// a click that never touched the marker. With the ring Ignore (bare
    /// divisions), the press dies on the map panel and the selection
    /// survives. (The always-up ring of a deployed yard had the same
    /// capture over the whole logistic area.)
    /// </summary>
    [TestCategory("Modules")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_the_ring_up_its_area_should_be_purely_decorative()
    {
        var scene = await SetupSelectedEcocide();

        // The ring is up (selection) and the detail window exists.
        Assertions.AssertThat(scene.GetWindowOrNull("mcv-ring")).IsNotNull();
        Assertions.AssertThat(scene.GetWindowOrNull("mcv-detail")).IsNotNull();

        // Left-press the map background at (60,60): inside the ring's
        // rectangle (radius 172.8 px around the corner-spawned marker)
        // but well away from the 19.2 px marker itself.
        Click(scene.GetWindowOrNull("ecocide-map-view-content")!, new Vector2(60, 60), MouseButton.Left);
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);

        // The selection survived: the ring's rectangle is decorative —
        // the press neither toggled the marker's handler nor moved on.
        Assertions.AssertThat(scene.GetWindowOrNull("mcv-detail"))
            .OverrideFailureMessage("The ring re-routed a map press into the marker toggle — selection flipped")
            .IsNotNull();
        Assertions.AssertThat(scene.GetWindowOrNull("mcv-ring")).IsNotNull();
    }

    async Task<AssertScene> SetupSelectedEcocide()
    {
        var scene = await SetupEcocide();
        Click(scene.GetWindowOrNull(McvItem)!, MarkerCenter, MouseButton.Left);
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(scene.GetWindowOrNull("mcv-detail")).IsNotNull();
        return scene;
    }

    [TestCategory("Modules")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_deploy_the_mcv_should_become_an_immobile_construction_yard()
    {
        var scene = await SetupSelectedEcocide();

        // A movable MCV carries no building points yet.
        Assertions.AssertThat(EntityInterop.GetEntityById("mcv")!.NumberMap.GetValueOrDefault("buildingPoints", -1)).IsEqual(0.0);

        // Deploy: the entity flips to a Construction Yard.
        RuntimeInterop.emitAction("ecocide-deploy-action");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);

        // The detail window's name field now renders the yard's name.
        scene.AssertPanelThat("mcv-name").HasContentText("Construction Yard");

        // Deploying grants the one-time building-points budget.
        Assertions.AssertThat(EntityInterop.GetEntityById("mcv")!.NumberMap.GetValueOrDefault("buildingPoints", -1)).IsEqual(10.0);

        // The marker graphic swapped to the yard sprite (distinct node id;
        // the MCV marker node is reconciled away by the id-diff).
        Assertions.AssertThat(scene.GetWindowOrNull(YardItem))
            .OverrideFailureMessage("Yard marker did not materialize").IsNotNull();
        Assertions.AssertThat(scene.GetWindowOrNull(McvItem))
            .OverrideFailureMessage("MCV marker survived the deploy").IsNull();

        // The deploy button is gone: the yard has no actions of its own.
        Assertions.AssertThat(scene.GetWindowOrNull("mcv-deploy-button")).IsNull();

        // The yard cannot move: a move order while selected is a no-op.
        Click(scene.GetWindowOrNull("ecocide-map-view-content")!, new Vector2(440, 30), MouseButton.Right);
        RuntimeInterop.RunIteration(3);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(EntityInterop.GetEntityById("mcv")!.X).IsEqual(0.0);
        Assertions.AssertThat(EntityInterop.GetEntityById("mcv")!.Y).IsEqual(0.0);
        // Visual pin: the deployed yard — yard sprite marker (selected, so
        // the ring is still up), detail window with the yard's name.
        await AssertMapViewport(scene, "expected/deployed.png");
    }

    [TestCategory("Modules")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_deploying_twice_the_construction_yard_stays_a_yard()
    {
        var scene = await SetupSelectedEcocide();

        // Deploy, then re-emit the deploy action on the yard: deployment is
        // irreversible, so the second emit is a guarded no-op.
        RuntimeInterop.emitAction("ecocide-deploy-action");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("mcv-name").HasContentText("Construction Yard");

        RuntimeInterop.emitAction("ecocide-deploy-action");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("mcv-name").HasContentText("Construction Yard");

        // The second deploy is a guarded no-op: the building-points grant
        // does not stack (still 10, not 20).
        Assertions.AssertThat(EntityInterop.GetEntityById("mcv")!.NumberMap.GetValueOrDefault("buildingPoints", -1)).IsEqual(10.0);

        // Still immobile and still showing the yard marker (no MCV swap).
        Click(scene.GetWindowOrNull("ecocide-map-view-content")!, new Vector2(440, 30), MouseButton.Right);
        RuntimeInterop.RunIteration(3);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(EntityInterop.GetEntityById("mcv")!.X).IsEqual(0.0);
        Assertions.AssertThat(scene.GetWindowOrNull(YardItem)).IsNotNull();
        Assertions.AssertThat(scene.GetWindowOrNull(McvItem)).IsNull();
    }

    [TestCategory("Modules")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_left_click_on_the_deploy_button_it_should_deploy()
    {
        var scene = await SetupSelectedEcocide();

        // The detail window carries the deploy control; clicking it emits
        // the deploy action. Once deployed the button is gone (irreversible).
        var button = scene.GetWindowOrNull("mcv-deploy-button");
        Assertions.AssertThat(button).OverrideFailureMessage("No deploy button in the detail window").IsNotNull();
        Click(button!, new Vector2(10, 8), MouseButton.Left);
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);

        scene.AssertPanelThat("mcv-name").HasContentText("Construction Yard");
        Assertions.AssertThat(scene.GetWindowOrNull("mcv-deploy-button")).IsNull();
        Assertions.AssertThat(scene.GetWindowOrNull(YardItem)).IsNotNull();
        Assertions.AssertThat(scene.GetWindowOrNull(McvItem)).IsNull();
    }

    // ─── Resources ──────────────────────────────────────────────────────────────

    /// <summary>
    /// The procedural resource layout: twenty-four patches at distinct world
    /// positions (the pinned-seed goldens), each MIN_SPACING (960_000 units)
    /// from the MCV spawn and from every other patch, each rendered as a marker
    /// panel by the resource entity-view.
    /// </summary>
    [TestCategory("Modules")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_a_fresh_game_the_resources_should_spawn_on_distinct_free_cells()
    {
        var scene = await SetupEcocide();
        var positions = new List<(double X, double Y)>();
        for (var i = 0; i < ResourceGoldens.Length; i++)
        {
            var res = EntityInterop.GetEntityById("resource-" + i);
            Assertions.AssertThat(res).OverrideFailureMessage($"No resource-{i} entity").IsNotNull();
            Assertions.AssertThat(res!.X).IsEqual(ResourceGoldens[i].X);
            Assertions.AssertThat(res.Y).IsEqual(ResourceGoldens[i].Y);
            positions.Add((res.X, res.Y));
        }
        // Distinct positions (the rejection sampler's guarantee), none on
        // the MCV spawn, and every pair MIN_SPACING (960_000 units) apart — the
        // placement predicate's guarantee, pinned explicitly so a sampler
        // regression cannot slip through.
        Assertions.AssertThat(positions.Distinct().Count()).IsEqual(ResourceGoldens.Length);
        Assertions.AssertThat(positions.Count(p => p == (0.0, 0.0))).IsEqual(0);
        for (var i = 0; i < positions.Count; i++)
        {
            Assertions.AssertThat(positions[i].X * positions[i].X + positions[i].Y * positions[i].Y > 960_000.0 * 960_000.0)
                .OverrideFailureMessage($"resource-{i} sits within MIN_SPACING of the spawn").IsTrue();
            for (var j = i + 1; j < positions.Count; j++)
            {
                var dx = positions[i].X - positions[j].X;
                var dy = positions[i].Y - positions[j].Y;
                Assertions.AssertThat(dx * dx + dy * dy > 960_000.0 * 960_000.0)
                    .OverrideFailureMessage($"resources {i} and {j} sit within MIN_SPACING of each other").IsTrue();
            }
        }

        // The resource entity-view materializes one marker panel per patch
        // (the node id carries the view's match index — stable for the
        // static resource set).
        for (var i = 0; i < ResourceGoldens.Length; i++)
        {
            Assertions.AssertThat(scene.GetWindowOrNull("ecocide-resource-" + i))
                .OverrideFailureMessage($"No resource marker panel {i}")
                .IsNotNull();
        }
        // Visual pin: the whole board with all twenty-four patches at the
        // pinned-seed golden layout (the marker-1:1 hitbox pins too).
        await AssertMapViewport(scene, "expected/resources.png");
    }

    /// <summary>
    /// The footprint inflation reaches the planner: a move order toward
    /// (2_500_000, 3_500_000) — whose straight line crosses resource-11's
    /// 320_000x320_000 footprint at (800714, 872093) INFLATED by the
    /// mover's half-extents (the 640_000x640_000 span 480714..1120714 x
    /// 552093..1192093) — routes around it as the taut visibility-graph
    /// polyline bending at the inflated footprint's TOP-left corner
    /// (480714, 1192093) (the detour passes OVER the patch). The first step
    /// is the bearing step toward that corner bend (19260, 47763) — a
    /// straight-line step would sit further along the (2_500_000, 3_500_000)
    /// bearing; the route crosses the bend between ticks 25 (482118,
    /// 1193697) and 26 (516029, 1232456), and the remaining steps complete
    /// the detour, arriving at (2_500_000, 3_500_000) on tick 85.
    /// </summary>
    [TestCategory("Modules")]
    [TestCase(Timeout = 60_000)]
    [RequireGodotRuntime]
    public async Task Given_a_resource_blocking_a_straight_route_the_mcv_should_path_around_it()
    {
        var scene = await SetupEcocide();
        // Select the MCV: the move gate is open.
        Click(scene.GetWindowOrNull(McvItem)!, MarkerCenter, MouseButton.Left);
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);

        RuntimeInterop.emitAction("ecocide-move-mcv", "{\"x\": 2500000, \"y\": 3500000}");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        // The first step runs along the (0,0) -> (480714, 1192093)
        // corner-bend leg (the taut path's first waypoint).
        Assertions.AssertThat(EntityInterop.GetEntityById("mcv")!.X).IsEqual(19260.0);
        Assertions.AssertThat(EntityInterop.GetEntityById("mcv")!.Y).IsEqual(47763.0);

        // The remaining 84 steps complete the detour (the route crosses the
        // inflated corner's bend between ticks 25 and 26) and the arrival
        // lands EXACTLY on the destination on tick 85.
        RuntimeInterop.RunIteration(84);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(EntityInterop.GetEntityById("mcv")!.X).IsEqual(2500000.0);
        Assertions.AssertThat(EntityInterop.GetEntityById("mcv")!.Y).IsEqual(3500000.0);
    }

    /// <summary>
    /// The live-game rest-on-patch pin (the arrival landing guard):
    /// the click on the patch's RIGHT EDGE — 30_000 world units right of
    /// the resource-0 center, inside its 320_000x320_000 footprint
    /// (3587049..3907049 x 2871484..3191484). The march's penultimate steps
    /// forward-clamp onto the expanded rect's boundary and the FINAL step's
    /// chord then starts EXACTLY on the boundary (tmin == 0) and traverses
    /// INTO the rect while also arriving — the corner-start chord the swept
    /// clamp (CCD) misses (the forward-entry branch needs tmin &gt; 0; the
    /// doorstep hold needs tmax &lt;= 1) whose documented "short step"
    /// escape assumes a SUBSEQUENT advance runs the §3b slide — but the step
    /// also arrives, the route clears and the move schedule dies, so the
    /// overlapping write would rest FOREVER (the live "MCV resting ON the
    /// resource patch" report: the pre-fix rest was strictly overlapping the
    /// patch). The arrival landing guard (collision::arrival_landing) pulls
    /// the landing back along the chord to the touching point: the MCV rests
    /// TOUCHING the patch and the dead schedule never advances. BEHAVIOR
    /// NOTE (x1000 rescale): the sampler's index domain re-chopped, so the
    /// target is re-anchored to the NEW resource-0 at (3747049, 3031484) —
    /// the same (30_000, -1_000) offset the old target had from the old
    /// resource-0 center. With the rescaled footprint and the shallow
    /// spawn-to-patch approach, the contact face is the patch's BOTTOM face
    /// (the min-y face of the expanded rect 3427049..4067049 x 2711484..
    /// 3351484) — the rest (3769744, 2711484) touches the bottom face at
    /// y = 2871484 (mover top = patch bottom), the exact touching distance
    /// FOOTPRINT = 320_000 between the mover's top and the patch's bottom
    /// (the center distance is sqrt(22695^2 + 320000^2) ~= 320804 — the
    /// y-separation alone is exactly 320_000).
    /// </summary>
    [TestCategory("Modules")]
    [TestCase(Timeout = 60_000)]
    [RequireGodotRuntime]
    public async Task Given_a_move_order_onto_the_patch_edge_it_should_rest_touching_the_patch_not_on_it()
    {
        var scene = await SetupEcocide();
        Click(scene.GetWindowOrNull(McvItem)!, MarkerCenter, MouseButton.Left);
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);

        RuntimeInterop.emitAction("ecocide-move-mcv", "{\"x\": 3777049, \"y\": 3030484}");
        var history = new List<(double, double)>();
        for (var t = 0; t < 185; t++) {
            history.Add(Pos("mcv"));
            RuntimeInterop.RunIteration(1);
            await runner.SimulateFrames(2);
        }
        history.Add(Pos("mcv"));

        // The written positions NEVER come to rest strictly overlapping
        // the resource-0 footprint (3587049..3907049 x 2871484..3191484,
        // half-extent 160_000): exact touching is not overlap (the §3b
        // rect_overlap convention). The pre-fix bug rested the MCV strictly
        // overlapping the patch. The rescaled rate shifts the corner
        // approach's chords: the probed history has NO strictly-overlapping
        // position at all (the corner-slide transient self-corrects onto
        // the bottom face before the overlap window opens) — every position
        // touches or clears.
        var overlaps = new List<(double, double)>();
        foreach (var p in history) {
            var ox = System.Math.Min(p.Item1 + 160000, 3907049.0) - System.Math.Max(p.Item1 - 160000, 3587049.0);
            var oy = System.Math.Min(p.Item2 + 160000, 3191484.0) - System.Math.Max(p.Item2 - 160000, 2871484.0);
            if (ox > 0.0 && oy > 0.0) overlaps.Add(p);
        }
        Assertions.AssertThat(overlaps.Count)
            .OverrideFailureMessage($"footprint overlaps the patch interior at {string.Join(", ", overlaps)}").IsEqual(0);
        // The exact tail: the guarded arrival rests TOUCHING the
        // patch's bottom face (y = 2711484 — the mover center on the
        // expanded-rect boundary; mover top 2871484 = patch bottom
        // 2871484) and the dead schedule never advances.
        Assertions.AssertThat(Pos("mcv") == (3769744.0, 2711484.0))
            .OverrideFailureMessage($"the resting position is {Pos("mcv")}").IsTrue();
    }

    /// <summary>
    /// The goal overrides the inflated footprint at resolve time: the route
    /// toward resource-0's position (3747049, 3031484) — INSIDE its own
    /// footprint-inflated obstacle (the 640_000x640_000 span
    /// 3427049..4067049 x 2711484..3351484) — resolves via the containing
    /// polygon's corner (3427049, 2711484), but the SWEPT CLAMP (CCD) stops
    /// the final step at the doorstep: the penultimate chord lands
    /// (3404218, 2690107) one short of the corner, the next step is
    /// swept-clamped onto the expanded-rect's LEFT face (x = 3427049) at
    /// (3427049, 2712044), the §3b pipeline lands on the bottom face
    /// (y = 2711484) at (3427324, 2711484) (normal clamped to touching; the
    /// route arrives and clears there) and it RESTS TOUCHING the patch
    /// (doorstep on the expanded-rect boundary 3427049..4067049 x
    /// 2711484..3351484) at (3718652, 2711484) while the static patch never
    /// moves — it never enters the patch cell (the move schedule dies on
    /// arrival, so the resting ticks never advance). The walk runs two
    /// legs: leg 1 (0,0) -> (1120714, 552093) (resource-11's inflated
    /// bottom-right corner — the x1000 rescale re-chopped the sampler
    /// domain, putting resource-11 on the near corridor), then leg 2 ->
    /// (3427049, 2711484).
    /// </summary>
    [TestCategory("Modules")]
    [TestCase(Timeout = 60_000)]
    [RequireGodotRuntime]
    public async Task Given_a_move_order_toward_a_resource_cell_it_should_rest_on_the_patch_cell_while_the_patch_holds()
    {
        var scene = await SetupEcocide();
        Click(scene.GetWindowOrNull(McvItem)!, MarkerCenter, MouseButton.Left);
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);

        RuntimeInterop.emitAction("ecocide-move-mcv", "{\"x\": 3747049, \"y\": 3031484}");
        var history = new List<(double, double)>();
        for (var t = 0; t < 185; t++) {
            history.Add(Pos("mcv"));
            RuntimeInterop.RunIteration(1);
            await runner.SimulateFrames(2);
        }
        history.Add(Pos("mcv"));
        // The exact probed landing sequence: the march legs 1-2 (the corner
        // bends at (1120714, 552093) — resource-11's inflated corner — then
        // straight to resource-0's corner), then the 86th position
        // (3404218, 2690107) — one short of the corner — the 87th
        // swept-clamped (CCD) at the expanded-rect LEFT-face touch
        // (3427049, 2712044), never tunneling into the patch — the §3b
        // pipeline lands on the bottom face (3427324, 2711484), eight more
        // face slides (+36416 per tick: 3463740, 3500156, 3536572, 3572988,
        // 3609404, 3645820, 3682236) and the rest (3718652, 2711484) — the
        // route arrives and clears there and the MCV rests TOUCHING the
        // patch (mover top 2871484 = patch bottom 2871484) from index 95
        // on — the move schedule dies on arrival, so the repeated
        // (3718652, 2711484) is the untouched resting position.
        var expected = new (double, double)[] {
            (0, 0), (46198, 22759), (92397, 45517), (138595, 68276), (184794, 91034), (230992, 113793), (277191, 136551), (323389, 159310),
            (369588, 182069), (415786, 204827), (461985, 227586), (508183, 250344), (554382, 273103), (600580, 295861), (646778, 318620), (692977, 341379),
            (739175, 364137), (785374, 386896), (831572, 409654), (877771, 432413), (923969, 455171), (970168, 477930), (1016366, 500688), (1062565, 523447),
            (1108763, 546206), (1148583, 578186), (1186177, 613385), (1223771, 648584), (1261365, 683782), (1298958, 718981), (1336552, 754180), (1374146, 789378),
            (1411740, 824577), (1449334, 859776), (1486928, 894974), (1524522, 930173), (1562116, 965372), (1599710, 1000570), (1637304, 1035769), (1674898, 1070968),
            (1712492, 1106167), (1750085, 1141365), (1787679, 1176564), (1825273, 1211763), (1862867, 1246961), (1900461, 1282160), (1938055, 1317359), (1975649, 1352557),
            (2013243, 1387756), (2050837, 1422955), (2088431, 1458153), (2126025, 1493352), (2163619, 1528551), (2201212, 1563749), (2238806, 1598948), (2276400, 1634147),
            (2313994, 1669345), (2351588, 1704544), (2389182, 1739743), (2426776, 1774942), (2464370, 1810140), (2501964, 1845339), (2539558, 1880538), (2577152, 1915736),
            (2614746, 1950935), (2652339, 1986134), (2689933, 2021332), (2727527, 2056531), (2765121, 2091730), (2802715, 2126928), (2840309, 2162127), (2877903, 2197326),
            (2915497, 2232524), (2953091, 2267723), (2990685, 2302922), (3028279, 2338121), (3065873, 2373319), (3103466, 2408518), (3141060, 2443717), (3178654, 2478915),
            (3216248, 2514114), (3253842, 2549313), (3291436, 2584511), (3329030, 2619710), (3366624, 2654909), (3404218, 2690107), (3427049, 2712044), (3427324, 2711484),
            (3463740, 2711484), (3500156, 2711484), (3536572, 2711484), (3572988, 2711484), (3609404, 2711484), (3645820, 2711484), (3682236, 2711484), (3718652, 2711484),
            (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484),
            (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484),
            (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484),
            (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484),
            (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484),
            (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484),
            (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484),
            (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484),
            (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484),
            (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484),
            (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484), (3718652, 2711484),
            (3718652, 2711484), (3718652, 2711484)
        };
        for (var i = 0; i < expected.Length; i++) {
            Assertions.AssertThat(history[i] == expected[i])
                .OverrideFailureMessage($"tick {i}: expected {expected[i]}, got {history[i]}").IsTrue();
        }
        // The static patch never moves.
        Assertions.AssertThat(Pos("resource-0") == (3747049.0, 3031484.0)).IsTrue();
        // Every visited position stays on the walk corridor (the three legs
        // spawn -> corner bends) or on the doorstep faces of the inflated
        // footprint.
        foreach (var p in history) {
            Assertions.AssertThat(OnCorridor(p)).OverrideFailureMessage($"off-corridor position {p}").IsTrue();
        }
    }

    /// The walk corridor: leg 1 (0,0) -> (1120714, 552093) (resource-11's
    /// inflated bottom-right corner), leg 2 (1120714, 552093) ->
    /// (3427049, 2711484) (resource-0's inflated bottom-left corner) —
    /// on-segment within
    /// 1 world unit (the probed landings are the segments' integer-unit
    /// roundings) — or on the DOORSTEP faces of the expanded rect
    /// (3427049..4067049 x 2711484..3351484): the swept-clamp (CCD)
    /// doorstep landing lies ON the left face (x = 3427049) and the §3b
    /// slide landings lie ON the bottom face (y = 2711484, x within the
    /// face span) — slightly off the leg
    /// LINES, so the 1-unit cross bands do not admit them (the spec's
    /// "corridor predicate unchanged" is widened by exactly these face
    /// clauses; without them the doorstep landings would read off-corridor).
    /// The patch cell itself (3747049, 3031484) is never visited (the clamp +
    /// dead schedule stop the MCV on the doorstep face).
    static bool OnCorridor((double X, double Y) p)
    {
        // The doorstep faces: the bottom face y = 2711484 (the expanded-rect
        // bottom boundary — the CCD touch + §3b slide landings) and the
        // left face x = 3427049 (the CCD corner-start clamp landing).
        if (p.Y == 2711484.0 && p.X >= 3427049.0 && p.X <= 4067049.0) return true;
        if (p.X == 3427049.0 && p.Y >= 2711484.0 && p.Y <= 3351484.0) return true;
        // Leg 1: (0,0) -> (1120714, 552093), length ~= 1249322 => |cross| <= 1249323.
        if (OnSegment(p, 0, 0, 1120714, 552093, 1249323.0)) return true;
        // Leg 2: (1120714, 552093) -> (3427049, 2711484), length ~= 3159454
        // => |cross| <= 3159455.
        return OnSegment(p, 1120714, 552093, 3427049, 2711484, 3159455.0);
    }

    /// True when `p` lies within 1 world unit of the segment (a, b) and
    /// inside its bounding box: |cross(b - a, p - a)| <= band (band = the
    /// segment length, the 1-unit cross tolerance).
    static bool OnSegment((double X, double Y) p, double ax, double ay, double bx, double by, double band)
    {
        if (p.X < System.Math.Min(ax, bx) - 1 || p.X > System.Math.Max(ax, bx) + 1) return false;
        if (p.Y < System.Math.Min(ay, by) - 1 || p.Y > System.Math.Max(ay, by) + 1) return false;
        var cross = (bx - ax) * p.Y - (by - ay) * p.X + (by * ax - bx * ay);
        return System.Math.Abs(cross) <= band;
    }

    // ─── Extractor build (selection + build) ────────────────────────────────

    /// <summary>
    /// The extractor flow end to end: DEPLOY first (the build gates on the
    /// MCV being a yard), then the selection dance — click the patch marker
    /// to SELECT it (the detail window materializes), click the yard marker
    /// to REPLACE the selection (the resource detail is reconciled away),
    /// re-select the patch. Only AFTER the dance the logistic range is
    /// raised over the world (resource-0 sits ~4.8M units from the spawn —
    /// outside the default 2_880_000 range): a raised range grows the MCV's
    /// selection ring (radius = range x VIEW_SCALE) OVER the patch marker,
    /// and a click landing on the ring bubbles up the ring's ancestor chain
    /// (the MCV marker) instead — so the dance runs at the default range,
    /// where the ring's 172.8 px radius does not reach resource-0's 289 px.
    /// The detail window's Build Extractor button (gated by
    /// canBuildExtractor — re-evaluated every tick, so it materializes the
    /// moment the raised range opens the gate) spends 2 building points and
    /// adds 2 upkeep on the MCV; the patch marker swaps to the extractor
    /// graphic (distinct node id) and the resource bar's Upkeep field tracks
    /// the MCV's upkeep. A second build on the same patch is a no-op: the
    /// gate (extractor > 0) closes the row AND re-emitting the action leaves
    /// the store untouched.
    ///
    /// NOTE: every MCV/resource read re-calls EntityInterop.GetEntityById —
    /// the interop returns an ENTITY SNAPSHOT (a deserialized copy), not a
    /// live view, so a cached reference would read stale numbers (the
    /// pre-existing tests re-call it the same way).
    /// </summary>
    [TestCategory("Modules")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_a_selected_resource_it_can_build_an_extractor()
    {
        var scene = await SetupEcocide();
        // Fresh-snapshot readers (GetEntityById returns a SNAPSHOT, not a
        // live view — a cached reference would read stale numbers).
        double McvNum(string key) => EntityInterop.GetEntityById("mcv")!.NumberMap.GetValueOrDefault(key, -1);
        double Res0Num(string key) => EntityInterop.GetEntityById("resource-0")!.NumberMap.GetValueOrDefault(key, -1);

        // Deploy first: the build needs a deployed yard (buildingPoints 10).
        RuntimeInterop.emitAction("ecocide-deploy-action");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(scene.GetWindowOrNull(YardItem)).IsNotNull();
        Assertions.AssertThat(McvNum("buildingPoints")).IsEqual(10.0);
        Assertions.AssertThat(McvNum("upkeep")).IsEqual(0.0);

        // Select resource-0: clicking the patch marker materializes the
        // detail window with the patch's name (the MCV is unselected, so no
        // ring overlaps the patch marker).
        Click(scene.GetWindowOrNull("ecocide-resource-0")!, MarkerCenter, MouseButton.Left);
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(scene.GetWindowOrNull("resource-0-detail"))
            .OverrideFailureMessage("Detail window did not materialize for resource-0").IsNotNull();
        scene.AssertPanelThat("resource-0-name").HasContentText("Resource");

        // Selection REPLACES: clicking the yard marker selects the MCV and
        // the resource-0 detail window is reconciled away. The MCV's ring
        // (default range: 172.8 px radius) does not reach resource-0's
        // marker (289 px from the spawn), so the next click lands on it.
        Click(scene.GetWindowOrNull(YardItem)!, MarkerCenter, MouseButton.Left);
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(scene.GetWindowOrNull("mcv-detail")).IsNotNull();
        Assertions.AssertThat(scene.GetWindowOrNull("resource-0-detail")).IsNull();

        // Re-select resource-0 (the MCV's selection clears by replacement).
        Click(scene.GetWindowOrNull("ecocide-resource-0")!, MarkerCenter, MouseButton.Left);
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(scene.GetWindowOrNull("resource-0-detail")).IsNotNull();

        // Raise the range over the world AFTER the dance (see the doc
        // comment): the build gate needs resource-0 within logistic range.
        // The button row materializes on the next tick (the gate is a lazy
        // per-tick condition — canBuildExtractor re-evaluates the range).
        RuntimeInterop.emitAction("ecocide-set-logistic-range", "{\"range\": 10000000}");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);

        // Click the Build Extractor button: the build spends 2 points and
        // adds 2 upkeep.
        var buildButton = scene.GetWindowOrNull("resource-0-build-extractor-button");
        Assertions.AssertThat(buildButton)
            .OverrideFailureMessage("No Build Extractor button in the resource detail window").IsNotNull();
        Click(buildButton!, new Vector2(10, 8), MouseButton.Left);
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);

        Assertions.AssertThat(McvNum("buildingPoints")).IsEqual(8.0);
        Assertions.AssertThat(McvNum("upkeep")).IsEqual(2.0);
        // The marker node swapped to the extractor graphic (the distinct-id
        // id-diff reconciles the patch panel away).
        Assertions.AssertThat(scene.GetWindowOrNull("ecocide-extractor-0"))
            .OverrideFailureMessage("Extractor marker did not materialize").IsNotNull();
        Assertions.AssertThat(scene.GetWindowOrNull("ecocide-resource-0")).IsNull();
        // The resource bar's Upkeep field tracks the MCV's upkeep.
        scene.AssertPanelThat("ecocide-res-upkeep").HasContentText("2");

        // Second build on the same resource: the extractor gate closes the
        // button row, and re-emitting the action is a defensive no-op.
        Assertions.AssertThat(scene.GetWindowOrNull("resource-0-build-extractor-button")).IsNull();
        RuntimeInterop.emitAction("ecocide-build-extractor");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(McvNum("buildingPoints")).IsEqual(8.0);
        Assertions.AssertThat(McvNum("upkeep")).IsEqual(2.0);
        Assertions.AssertThat(Res0Num("extractor")).IsEqual(1.0);

        // The BUILT-extractor state (resource panel branch): the patch is
        // still selected, so its command panel shows the read-only
        // "Extractor: built" row IN PLACE OF the build button (no dead
        // button) — re-selecting changes nothing (the store is already
        // built).
        Assertions.AssertThat(scene.GetWindowOrNull("resource-0-detail")).IsNotNull();
        // The built row carries a single text child — the engine FOLDS a
        // single-text/field child into the host panel's own "text" label
        // (RootNode.FlattenTextChildren), so the row panel IS the node that
        // carries the content text.
        scene.AssertPanelThat("resource-0-extractor-built-row").HasContentText("Extractor: built");
        Assertions.AssertThat(scene.GetWindowOrNull("resource-0-build-extractor-button")).IsNull();
        // Toggle OFF then re-select (the toggle flavour flips the target):
        // the built row — not the button — is what the panel shows after
        // the re-selection.
        RuntimeInterop.emitAction("ecocide-toggle-select-action:resource-0");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(scene.GetWindowOrNull("resource-0-detail")).IsNull();
        RuntimeInterop.emitAction("ecocide-toggle-select-action:resource-0");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        scene.AssertPanelThat("resource-0-extractor-built-row").HasContentText("Extractor: built");
        Assertions.AssertThat(scene.GetWindowOrNull("resource-0-build-extractor-button")).IsNull();
    }

    /// <summary>
    /// The YARD command panel (per-target rework): after deploying, the
    /// selected MCV's panel swaps its Deploy button for the read-only
    /// economy rows — "Building Points" bound to the yard's buildingPoints
    /// and "Upkeep" bound to its upkeep (the same numberMap keys the
    /// resource bar binds). The rows track the live values: 10/0 right
    /// after the deploy grant, then 8/2 once one extractor has been built
    /// (the selection is replaced back to the yard for the second assert).
    /// </summary>
    [TestCategory("Modules")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_the_yard_its_command_panel_should_show_the_economy_rows()
    {
        var scene = await SetupSelectedEcocide();
        double McvNum(string key) => EntityInterop.GetEntityById("mcv")!.NumberMap.GetValueOrDefault(key, -1);

        // Deploy: the branch flips MCV -> YARD (the deploy button row dies).
        RuntimeInterop.emitAction("ecocide-deploy-action");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);

        // The yard panel carries the economy rows bound to the live values.
        Assertions.AssertThat(scene.GetWindowOrNull("mcv-deploy-button")).IsNull();
        scene.AssertPanelThat("mcv-points").HasContentText("10");
        scene.AssertPanelThat("mcv-upkeep").HasContentText("0");

        // Build one extractor on resource-0 (range raised over the world,
        // the patch selected through the toggle action), then select the
        // yard back: the economy rows track the spends live.
        RuntimeInterop.emitAction("ecocide-set-logistic-range", "{\"range\": 20000000}");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        RuntimeInterop.emitAction("ecocide-toggle-select-action:resource-0");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        var button = scene.GetWindowOrNull("resource-0-build-extractor-button");
        Assertions.AssertThat(button).IsNotNull();
        Click(button!, new Vector2(10, 8), MouseButton.Left);
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(McvNum("buildingPoints")).IsEqual(8.0);
        Assertions.AssertThat(McvNum("upkeep")).IsEqual(2.0);

        // Yard re-selected: the economy rows show the RUNNING upkeep.
        RuntimeInterop.emitAction("ecocide-toggle-select-action:mcv");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(scene.GetWindowOrNull("mcv-detail")).IsNotNull();
        scene.AssertPanelThat("mcv-points").HasContentText("8");
        scene.AssertPanelThat("mcv-upkeep").HasContentText("2");
    }

    /// <summary>
    /// Regression: the build gate double-counted upkeep — it checked
    /// held - upkeep >= cost while the cost is ALREADY deducted from
    /// buildingPoints on success, capping the economy at three extractors
    /// (held 4, upkeep 6 -> 4-6 = -2 &lt; 2). The gate reads the HELD
    /// balance, so the fourth and fifth builds succeed (held
    /// 10 -> 8 -> 6 -> 4 -> 2 -> 0, upkeep +2 each); with an empty
    /// balance the gate closes again. Selection runs through the
    /// per-entity toggle action (not marker clicks) so the enlarged
    /// ring never swallows the press.
    /// </summary>
    [TestCategory("Modules")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_several_extractors_the_economy_keeps_building_until_the_balance_is_empty()
    {
        var scene = await SetupSelectedEcocide();
        double McvNum(string key) => EntityInterop.GetEntityById("mcv")!.NumberMap.GetValueOrDefault(key, -1);

        // Deploy, then raise the range over the whole world (20M covers the
        // 14.15M world diagonal from the corner spawn).
        RuntimeInterop.emitAction("ecocide-deploy-action");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        RuntimeInterop.emitAction("ecocide-set-logistic-range", "{\"range\": 20000000}");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);

        for (var i = 0; i < 5; i++)
        {
            // Select patch i through the module's per-entity toggle action
            // (ecocide-toggle-select-action:<entity id>) — the selection
            // replaces, so the previous patch deselects itself.
            RuntimeInterop.emitAction("ecocide-toggle-select-action:resource-" + i);
            RuntimeInterop.RunIteration(1);
            await runner.SimulateFrames(2);
            var button = scene.GetWindowOrNull("resource-" + i + "-build-extractor-button");
            Assertions.AssertThat(button)
                .OverrideFailureMessage($"No Build Extractor button for resource-{i} (build #{i + 1})").IsNotNull();
            Click(button!, new Vector2(10, 8), MouseButton.Left);
            RuntimeInterop.RunIteration(1);
            await runner.SimulateFrames(2);

            // Build #i+1: held loses the cost, upkeep grows by its share.
            Assertions.AssertThat(McvNum("buildingPoints")).IsEqual(8.0 - 2.0 * i);
            Assertions.AssertThat(McvNum("upkeep")).IsEqual(2.0 * (i + 1));
            Assertions.AssertThat(EntityInterop.GetEntityById("resource-" + i)!.NumberMap.GetValueOrDefault("extractor", -1))
                .IsEqual(1.0);
        }

        // The balance is empty (held 0): the gate closes on the next patch.
        RuntimeInterop.emitAction("ecocide-toggle-select-action:resource-5");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(scene.GetWindowOrNull("resource-5-build-extractor-button"))
            .OverrideFailureMessage("Build Extractor button appeared with an empty balance").IsNull();
    }

    /// <summary>
    /// The build gates: UNDEPLOYED (buildingPoints 0 — the MCV gate keeps
    /// the store untouched and the UI gate closes the row), then OUT OF
    /// RANGE (the logistic range lowered to 1 through the rule-facing
    /// action — the squared-distance gate fails), then back IN RANGE (the
    /// range raised over the world — the build succeeds: points 8, upkeep
    /// 2). The blue selection circle rides the marker while the patch is
    /// selected and is reconciled away on deselect.
    /// </summary>
    [TestCategory("Modules")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_an_out_of_range_or_undeployed_resource_the_build_is_gated()
    {
        var scene = await SetupEcocide();
        // Fresh-snapshot readers (GetEntityById returns a SNAPSHOT, not a
        // live view — a cached reference would read stale numbers).
        double McvNum(string key) => EntityInterop.GetEntityById("mcv")!.NumberMap.GetValueOrDefault(key, -1);

        // Select resource-0 on the UNDEPLOYED MCV (buildingPoints 0).
        Click(scene.GetWindowOrNull("ecocide-resource-0")!, MarkerCenter, MouseButton.Left);
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(scene.GetWindowOrNull("resource-0-detail")).IsNotNull();
        // The blue selection circle rides the marker while selected.
        Assertions.AssertThat(scene.GetWindowOrNull("ecocide-resource-0-sel-circle"))
            .OverrideFailureMessage("Selection circle did not materialize on the marker").IsNotNull();

        // Undeployed: emitting the build action is a no-op (the MCV gate)
        // and the UI gate keeps the Build Extractor row closed.
        RuntimeInterop.emitAction("ecocide-build-extractor");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(McvNum("buildingPoints")).IsEqual(0.0);
        Assertions.AssertThat(McvNum("upkeep")).IsEqual(0.0);
        Assertions.AssertThat(scene.GetWindowOrNull("ecocide-extractor-0")).IsNull();
        Assertions.AssertThat(scene.GetWindowOrNull("resource-0-build-extractor-button")).IsNull();

        // Deploy (budget 10) but shrink the logistic range to 1: the patch
        // is now out of range (the selection survives the deploy). Two
        // actions in ONE tick would last-wins-overwrite each other's parked
        // plan (the move-command tests pin the same engine semantics), so
        // each emit gets its own iteration.
        RuntimeInterop.emitAction("ecocide-deploy-action");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        RuntimeInterop.emitAction("ecocide-set-logistic-range", "{\"range\": 1}");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);

        // Out of range: the build stays gated.
        RuntimeInterop.emitAction("ecocide-build-extractor");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(McvNum("buildingPoints")).IsEqual(10.0);
        Assertions.AssertThat(McvNum("upkeep")).IsEqual(0.0);
        Assertions.AssertThat(scene.GetWindowOrNull("ecocide-extractor-0")).IsNull();

        // Raise the range back over the world: the build succeeds.
        RuntimeInterop.emitAction("ecocide-set-logistic-range", "{\"range\": 10000000}");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        RuntimeInterop.emitAction("ecocide-build-extractor");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(McvNum("buildingPoints")).IsEqual(8.0);
        Assertions.AssertThat(McvNum("upkeep")).IsEqual(2.0);
        Assertions.AssertThat(scene.GetWindowOrNull("ecocide-extractor-0")).IsNotNull();
        // The selection circle rode the patch marker through the swap and
        // is still up while selected.
        Assertions.AssertThat(scene.GetWindowOrNull("ecocide-extractor-0-sel-circle")).IsNotNull();

        // Deselect: the circle is reconciled away with the selection. The
        // MCV was never selected, so no ring overlaps the marker and the
        // click lands on it.
        Click(scene.GetWindowOrNull("ecocide-extractor-0")!, MarkerCenter, MouseButton.Left);
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        Assertions.AssertThat(scene.GetWindowOrNull("ecocide-extractor-0-sel-circle")).IsNull();
    }

    static (double X, double Y) Pos(string id) {
        var entity = EntityInterop.GetEntityById(id)!;
        return (entity.X, entity.Y);
    }

    /// Clicks the given window at the given local offset with the given
    /// mouse button: a press+release at the on-screen pixel. The offset is
    /// mapped through the window's FULL transform chain (the map window's
    /// camera scales its content), so the engine's click context sees
    /// exactly the local coordinates this test intends — plain
    /// GlobalPosition arithmetic would land off-content wherever the
    /// camera transform is non-identity.
    void Click(UiWindow window, Vector2 local, MouseButton button)
    {
        var pos = window.GetGlobalTransformWithCanvas() * local;
        var viewport = runner.Scene().GetViewport();
        var press = new InputEventMouseButton {
            Position = pos, GlobalPosition = pos,
            ButtonIndex = button, Pressed = true,
            ButtonMask = button == MouseButton.Left ? MouseButtonMask.Left : MouseButtonMask.Right
        };
        viewport.PushInput(press);
        var release = (InputEventMouseButton)press.Duplicate();
        release.Pressed = false;
        viewport.PushInput(release);
    }
}
