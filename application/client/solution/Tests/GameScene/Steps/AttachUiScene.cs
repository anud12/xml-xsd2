using GdUnit4.Examples.Basics.Setup.Sources.UI;
using Godot;

namespace NewGameProject.Tests.XUnit;

public partial class Steps
{
    /// <summary>
    /// Boots the test scene: loads the game scene, attaches a
    /// <see cref="RootNode"/> (which paints the runtime's UI state from the
    /// processed archive) and pumps one frame so window positioning — which
    /// <see cref="RootNode"/> defers to <c>_Ready</c> — has settled. The
    /// returned <see cref="AssertScene"/> is the entry point for all
    /// window assertions.
    /// </summary>
    /// <remarks>
    /// In Debug builds run under a debugger (e.g. "Start" from Visual
    /// Studio), the runner window is maximized so the rendered scene is
    /// visible while the test runs. After each test the window stays open
    /// until a key is pressed (see the <c>[TearDown]</c> hold in
    /// <c>DebugView.cs</c>). Plain <c>dotnet test</c> runs (no debugger
    /// attached) skip both and finish normally.
    /// </remarks>
    /// <example>
    /// var scene = await AttachUiScene();
    /// scene.AssertPanelThat("center").IsPositionEqual(500, 500);
    /// </example>
    public async Task<AssertScene> AttachUiScene()
    {
        var scene = await LoadTestScene();
        // Mount the module UI root in the scene's own uiLayers/moduleUI
        // layer (z 2), mirroring the production scene structure: the global
        // screen (hosted on uiLayers at z 0) renders below the app buttons
        // (uiLayers/coreUI, z 1), which render below the module windows.
        var moduleUI = scene.GetNode<Control>("uiLayers/moduleUI");
        var root = new RootNode { Name = "root" };
        moduleUI.AddChild(root);
        // Establish a deterministic initial mouse position so hover tracking
        // starts from a known, off-window state. RootNode.SimulatedMouse is
        // static and can leak between tests when a prior test fails before
        // ClearSimulatedMouse; resetting it here makes each test independent.
        // The pin must be OFF-WINDOW for every window: (0, 0) sits inside the
        // full-viewport map window's camera EDGE-PAN band, and the pump frame
        // below then drifts the camera by EdgePanSpeed * delta — a load-
        // dependent pan offset that shifted every subsequent viewport crop.
        RootNode.SimulatedMouse = SimulatedMouseOffscreen;
        root.Pump();
        await runner.SimulateFrames(1);
        root.Pump();
#if DEBUG
        if (System.Diagnostics.Debugger.IsAttached)
            runner.MaximizeView();
#endif
        return new AssertScene(root);
    }
}
