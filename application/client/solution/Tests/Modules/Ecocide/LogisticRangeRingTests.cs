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
/// Modules/Ecocide (moved out of Tests/GameScene/Stage_35) — the logistic-range ring: a hollow circle shown while the MCV
/// is SELECTED, sized from the entity's own logisticRange field (WORLD units
/// x VIEW_SCALE = screen px) and drawn at 0.3 opacity (the alpha baked into
/// the ring sprite's stroke — the panel options expose no opacity channel).
///
/// Contract pinned here (one viewport assertion per decisive state,
/// references auto-generated on first run and committed beside this file):
///  1. fresh game      -> ring absent (selection gate: `selected > 0`).
///  2. first left click -> ring shown at the DEFAULT range (LOGISTIC_RANGE
///     960_000 -> 57.6 px radius on the 600 px map), centred on the MCV.
///     The MCV first marches to the WORLD CENTRE so the whole circle sits
///     inside the 600 px viewport (at the (0,0) spawn only a quarter of
///     the ring would be on screen).
///  3. second click     -> ring hidden again (toggle deselect).
///  4. rules rewrite    -> the ring RESIZES: emitting ecocide-set-logistic-range
///     with a raised payload (the rule-facing action; ctx.args -> effect ->
///     number_map.put) re-materializes the panel at the new diameter on the
///     next tick — the radius is a PROPERTY, not a view constant. The MCV
///     marches to the centre first, as in case 2.
///
/// The 0.3 opacity is pinned by the committed references themselves: the ring
/// pixels blend over the board pattern at alpha 76/255, so any change to the
/// stroke alpha or the blend breaks the comparison.
///
/// The marker click and the map-content viewport follow the Ecocide module
/// fixture (EcocideModuleTests): the marker panel is positioned live from the
/// entity's x/y, so the local centre offset is the half-marker (9.6 px).
/// </summary>
[TestSuite]
public partial class LogisticRangeRingTests : Steps
{
    /// The MCV marker panel the engine positions live from the entity's x/y.
    const string McvItem = "ecocide-mcv-marker";

    /// The map content panel whose viewport the ring assertions capture.
    const string MapContent = "ecocide-map-view-content";

    /// Local click offset at the centre of a marker panel (MARKER / 2 = 9.6 px).
    static readonly Vector2 MarkerCenter = new(9.6f, 9.6f);

    async Task<AssertScene> SetupEcocide()
    {
        CleanupArchive();
        // One Godot process for every test class: reset the runtime's entity
        // state so a previous test's selection / position / logisticRange
        // cannot leak into this one (the viewport references below are only
        // meaningful against a clean spawn).
        RuntimeInterop.ClearState();
        RuntimeInterop.SetSeed(0x7FFFFFFF);
        AddFileToArchive("../../../Modules/Ecocide/manifest.json", "manifest.json")
            .AddFileToArchive("../../../Modules/Ecocide/assets/black_pixel.png", "assets/black_pixel.png")
            .AddFileToArchive("../../../Modules/Ecocide/assets/mcv-portrait.png", "assets/mcv-portrait.png")
            .AddFileToArchive("../../../Modules/Ecocide/assets/yard.png", "assets/yard.png")
            .AddFileToArchive("../../../Modules/Ecocide/assets/map-cell.png", "assets/map-cell.png")
            .AddFileToArchive("../../../Modules/Ecocide/assets/resource.png", "assets/resource.png")
            .AddFileToArchive("../../../Modules/Ecocide/assets/ring.png", "assets/ring.png");
        var outDir = ModuleOutDir();
        foreach (var js in Directory.GetFiles(outDir, "*.js", SearchOption.AllDirectories))
        {
            var rel = Path.GetRelativePath(outDir, js).Replace('\\', '/');
            AddFileToArchive("../../../Modules/Ecocide/" + rel, rel);
        }
        EnsureDllAccessible().ProcessArchive();
        var scene = await AttachUiScene();
        ClearSimulatedMouse();
        // Zero any camera pan drift before the first tick: the map window's
        // camera edge-pans from the pinned mouse, and every viewport capture
        // must start from the same transform as the references.
        ResetMapCamera(scene);
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(3);
        return scene;
    }

    /// Absolute path of the module's emitted output folder, resolved from
    /// this test file's location (same relative layout AddFileToArchive uses).
    static string ModuleOutDir([CallerFilePath] string callerPath = "") =>
        Path.GetFullPath(Path.Combine(Path.GetDirectoryName(callerPath)!, "..", "..", "..", "Modules", "Ecocide"));

    void Click(UiWindow window, Vector2 local, MouseButton button)
    {
        var pos = window.GetGlobalTransformWithCanvas() * local;
        var viewport = runner.Scene().GetViewport();
        var press = new InputEventMouseButton {
            Position = pos, GlobalPosition = pos,
            ButtonIndex = button, Pressed = true,
            ButtonMask = button == MouseButton.Left ? MouseButtonMask.Left : MouseButtonMask.Right,
        };
        viewport.PushInput(press);
        var release = (InputEventMouseButton)press.Duplicate();
        release.Pressed = false;
        viewport.PushInput(release);
    }

    [TestCategory("Modules")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_a_fresh_game_the_ring_should_be_absent()
    {
        var scene = await SetupEcocide();
        await AssertMapViewport(scene, "expected/ring-absent.png");
    }

    [TestCategory("Modules")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_selected_the_ring_should_show_at_the_default_logistic_range()
    {
        var scene = await SetupEcocide();
        Click(scene.GetWindowOrNull(McvItem)!, MarkerCenter, MouseButton.Left);
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        // March to the world centre so the FULL ring sits in the viewport.
        RuntimeInterop.emitAction("ecocide-move-mcv", "{\"x\": 5000000, \"y\": 5000000}");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        await MarchMcvTo(5000000.0, 5000000.0, 200);
        await runner.SimulateFrames(3);
        await AssertMapViewport(scene, "expected/ring-selected.png");
    }

    [TestCategory("Modules")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_a_second_click_it_should_hide_the_ring()
    {
        var scene = await SetupEcocide();
        var marker = scene.GetWindowOrNull(McvItem)!;
        Click(marker, MarkerCenter, MouseButton.Left);
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        Click(scene.GetWindowOrNull(McvItem)!, MarkerCenter, MouseButton.Left);
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(3);
        await AssertMapViewport(scene, "expected/ring-hidden.png");
    }

    [TestCategory("Modules")]
    [TestCase(Timeout = 30_000)]
    [RequireGodotRuntime]
    public async Task Given_the_range_raised_the_ring_should_resize()
    {
        var scene = await SetupEcocide();
        Click(scene.GetWindowOrNull(McvItem)!, MarkerCenter, MouseButton.Left);
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        RuntimeInterop.emitAction("ecocide-move-mcv", "{\"x\": 5000000, \"y\": 5000000}");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(2);
        await MarchMcvTo(5000000.0, 5000000.0, 200);
        await runner.SimulateFrames(2);
        // Rules rewrite: double the radius through the rule-facing action.
        RuntimeInterop.emitAction("ecocide-set-logistic-range", "{\"range\": 5760000}");
        RuntimeInterop.RunIteration(1);
        await runner.SimulateFrames(3);
        await AssertMapViewport(scene, "expected/ring-range-raised.png");
    }
}