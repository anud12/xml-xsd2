using System.IO;
using GdUnit4;
using Godot;
using NewGameProject.Runtime;

namespace NewGameProject.Tests.XUnit;

public partial class Steps
{
    /// <summary>
    /// Loads a scene file into the runner (replacing the previous scene) and
    /// returns the root node. Useful for testing non-game scenes like the
    /// main menu and settings.
    /// </summary>
    public Node LoadSceneForTest(string path)
    {
        runner = ISceneRunner.Load(path, true);
        var scene = runner.Scene();
        Assertions.AssertThat(runner).IsNotNull();
        Assertions.AssertThat(scene).IsNotNull();
        return scene;
    }

    /// <summary>
    /// Pushes synthetic mouse press + release events at the given control's
    /// center so the control's gui_input handler runs and its signal fires.
    /// A frame is pumped between press and release so the engine services the
    /// button-press before the release; pushing both in one frame deadlocks
    /// the scene-tree's input processing and SimulateFrames never returns.
    /// </summary>
    public async Task<Steps> ClickControl(string path, Node root)
    {
        var control = root.GetNode<Control>(path);
        var viewport = runner.Scene().GetViewport();
        var center = control.GlobalPosition + control.Size / 2f;
        var press = new InputEventMouseButton {
            Position = center,
            GlobalPosition = center,
            ButtonIndex = MouseButton.Left,
            Pressed = true,
            ButtonMask = MouseButtonMask.Left
        };
        viewport.PushInput(press);
        await runner.SimulateFrames(1);
        var release = new InputEventMouseButton {
            Position = center,
            GlobalPosition = center,
            ButtonIndex = MouseButton.Left,
            Pressed = false,
            ButtonMask = 0
        };
        viewport.PushInput(release);
        return this;
    }

    /// <summary>
    /// Sets a CheckButton's pressed state directly (fires its toggled signal).
    /// </summary>
    public Steps SetCheckButton(string path, Node root, bool pressed)
    {
        var button = root.GetNode<CheckButton>(path);
        button.ButtonPressed = pressed;
        return this;
    }

    /// <summary>
    /// Selects an OptionButton item by index (fires its item_selected signal).
    /// </summary>
    public Steps SetOptionButton(string path, Node root, int index)
    {
        var option = root.GetNode<OptionButton>(path);
        option.Selected = index;
        return this;
    }

    /// <summary>
    /// Returns the scene tree's current scene (the scene most recently loaded
    /// via ChangeSceneToFile or ISceneRunner.Load).
    /// </summary>
    public Node GetCurrentScene()
    {
        return ((SceneTree)Engine.GetMainLoop()).CurrentScene;
    }

    /// <summary>
    /// Zeroes the map window's camera edge-pan drift: the offset left by the
    /// previous test's pointer varies between runs, and every viewport capture
    /// in the Ecocide/Stage_35 suites must start from the same transform.
    /// </summary>
    public void ResetMapCamera(AssertScene scene)
    {
        var mw = scene.GetWindowOrNull("ecocide-map-view");
        var mc = scene.GetWindowOrNull("ecocide-map-view-content");
        if (mw == null || mc == null) return;
        var off = mc.GetGlobalRect().Position - mw.GetGlobalRect().Position;
        mw.ApplyPanDelta(-off);
    }

    /// <summary>Resets the map camera pan, then captures the map content
    /// viewport against `name` (references beside the CALLING test: ViewportMatches
    /// resolves via its own caller, so the helper passes an absolute path).
    /// A frame is pumped between the reset and the crop: the crop rect follows
    /// the reset transform immediately, but the viewport TEXTURE only updates
    /// when a frame renders — cropping without pumping bakes whatever pan
    /// drift the last rendered frame carried into the capture (the reference
    /// then reproduces only when the next run's drift happens to match).</summary>
    public async Task AssertMapViewport(AssertScene scene, string name,
        [System.Runtime.CompilerServices.CallerFilePath] string callerPath = "")
    {
        ResetMapCamera(scene);
        await runner.SimulateFrames(2);
        var full = Path.IsPathRooted(name)
            ? name
            : Path.Combine(Path.GetDirectoryName(callerPath)!, name);
        scene.AssertPanelThat("ecocide-map-view-content").ViewportMatches(full);
    }

    /// <summary>
    /// Spins the runtime until the MCV rests at (x, y) (or maxSteps exhaust).
    /// The move-step schedule re-arms on a 1 ms timer (reoccurAfterMs), so a
    /// tight RunIteration loop starves it under load; one tick + one frame +
    /// a short wall-clock delay per step keeps every fire deterministic.
    /// </summary>
    public async Task MarchMcvTo(double x, double y, int maxSteps)
    {
        for (var i = 0; i < maxSteps; i++)
        {
            RuntimeInterop.RunIteration(1);
            await runner.SimulateFrames(1);
            await Task.Delay(2);
            var s = EntityInterop.GetEntityById("mcv");
            if (s != null
                && System.Math.Abs(s.NumberMap.GetValueOrDefault("x") - x) < 1.0
                && System.Math.Abs(s.NumberMap.GetValueOrDefault("y") - y) < 1.0) return;
        }
    }
}
