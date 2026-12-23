using Godot;
using NewGameProject.Tests.XUnit;
using NewGameProject.UI;

namespace GdUnit4.Examples.Basics.Setup.Test.Stage_0.Border.CameraCorner;

[TestSuite]
public partial class TestClass : Steps
{
    // Initial plate sweep readback: (95,39,39) and (79,31,31).
    static readonly Color Plate1 = new(95f/255, 39f/255, 39f/255, 1);
    static readonly Color Plate2 = new(79f/255, 31f/255, 31f/255, 1);
    static bool IsPlate(Color pixel) => pixel == Plate1 || pixel == Plate2;
    static void CheckPlate(Image image, Vector2 point, string label)
    {
        var pixel = Pixel(image, point);
        Assertions.AssertThat(pixel.A > 0 && IsPlate(pixel)).OverrideFailureMessage($"{label} at {point}: unexpected {pixel}").IsTrue();
    }
    // Half-alpha frame over the scene: uniform (91,91,91), calibrated
    // along the left strip at window offsets (5,55) through (5,145).
    static readonly Color Frame = new(91f/255, 91f/255, 91f/255, 1);
    static bool IsFrame(Color pixel) => pixel == Frame;

    async Task<AssertScene> Setup()
    {
        AddFileToArchive("module/index.js", "index.js")
            .AddFileToArchive("module/manifest.json", "manifest.json")
            .AddFileToArchive("module/frame.png", "frame.png")
            .AddFileToArchive("module/bg-grad.png", "bg-grad.png")
            .AddFileToArchive("module/plate.png", "plate.png")
            .EnsureDllAccessible().ProcessArchive();
        SimulateMouse(Vector2.Zero);
        var scene = await AttachUiScene();
        await runner.SimulateFrames(5);
        return scene;
    }

    static Color Pixel(Image image, Vector2 p) => image.GetPixel((int)p.X, (int)p.Y);
    static void Check(Image image, Vector2 point, Color expected, string label)
    {
        var actual = Pixel(image, point);
        Assertions.AssertThat(actual).OverrideFailureMessage($"{label} at {point}: expected {expected}, got {actual}").IsEqual(expected);
    }
    // Calibrated viewport RGB8 readbacks; rendering transforms the source PNG.
    static Color Rgb(int r, int g, int b) => new(r / 255f, g / 255f, b / 255f, 1);
    static readonly Color[] BackgroundReadbacks = {
        Rgb(26,27,43), Rgb(36,27,43), Rgb(25,27,43), Rgb(31,60,42),
        Rgb(60,67,41), Rgb(72,67,41), Rgb(60,53,41), Rgb(72,53,41), Rgb(107,94,39)
    };
    static bool IsBackground(Color pixel) => BackgroundReadbacks.Contains(pixel);
    static void CheckBackground(Image image, Vector2 point, Color expected, string label)
    {
        var pixel = Pixel(image, point);
        Assertions.AssertThat(pixel.A > 0).OverrideFailureMessage($"{label} at {point}: transparent {pixel}").IsTrue();
        Assertions.AssertThat(IsPlate(pixel)).IsFalse();
        Assertions.AssertThat(IsFrame(pixel)).IsFalse();
        Check(image, point, expected, label);
    }
    static void BackgroundSamples(Image image, Rect2 w)
    {
        CheckBackground(image, w.Position + new Vector2(52, 52), Rgb(26,27,43), "gradient sample 1");
        CheckBackground(image, w.Position + new Vector2(68, 52), Rgb(36,27,43), "gradient sample 2");
    }
    static void Borders(Image image, Rect2 w)
    {
        void Strip(Vector2 point, string label)
        {
            var pixel = Pixel(image, point);
            Assertions.AssertThat(pixel.A > 0 && IsFrame(pixel) && !IsBackground(pixel) && !IsPlate(pixel))
                .OverrideFailureMessage($"{label} at {point}: unexpected {pixel}").IsTrue();
        }
        Strip(w.Position + new Vector2(5, 105), "left border sample 1");
        Strip(w.Position + new Vector2(5, 137), "left border sample 2");
        Strip(new(w.Position.X + 5, w.GetCenter().Y), "left border");
        Strip(new(w.End.X - 5, w.GetCenter().Y), "right border");
        Strip(new(w.GetCenter().X, w.Position.Y + 5), "top border");
        Strip(new(w.GetCenter().X, w.End.Y - 5), "bottom border");
    }

    [TestCategory("Stage_0")]
    [TestCase, RequireGodotRuntime]
    public async Task Given_a_bordered_camera_window_its_initial_plate_and_frame_readbacks_should_match_the_calibration()
    {
        CleanupArchive();
        var scene = await Setup();
        var window = scene.Root.FindWindowById("cgc-window")!;
        await AssertPanelThat(window).AssertRenderMatches("corner_initial.png");
        var w = window.GetGlobalRect();
        var p = scene.Root.FindWindowById("cgc-plate")!.GetGlobalRect();
        Assertions.AssertThat(p).IsEqual(new Rect2(w.Position + new Vector2(70, 70), new Vector2(100, 60)));
        using var image = runner.Scene().GetViewport().GetTexture().GetImage();
        BackgroundSamples(image, w);
        CheckBackground(image, w.Position + new Vector2(50, 52), Rgb(25,27,43), "inner edge background");
        CheckBackground(image, w.Position + new Vector2(60, 100), Rgb(31,60,42), "initial background");
        CheckPlate(image, p.GetCenter(), "initial plate");
        Borders(image, w);
    }

    async Task Corner(int sx, int sy, string snapshot)
    {
        var oldMode = UiCameraOptions.PanMode;
        try
        {
            UiCameraOptions.PanMode = "grabMap";
            var scene = await Setup();
            var window = scene.Root.FindWindowById("cgc-window")!;
            var child = scene.Root.FindWindowById("cgc-plate")!;
            var w = window.GetGlobalRect();
            var clip = window.CameraClip!.GetGlobalRect();
            var viewport = runner.Scene().GetViewport();
            var initial = child.GetGlobalRect();
            using (var initialImage = viewport.GetTexture().GetImage()) BackgroundSamples(initialImage, w);
            var corner = new Vector2(sx < 0 ? clip.Position.X : clip.End.X, sy < 0 ? clip.Position.Y : clip.End.Y);
            var delta = corner - initial.GetCenter();
            var p = clip.GetCenter();
            SimulateMouse(p);
            viewport.PushInput(new InputEventMouseButton { Position = p, GlobalPosition = p, ButtonIndex = MouseButton.Middle, Pressed = true, ButtonMask = MouseButtonMask.Middle });
            var moved = p + delta;
            viewport.PushInput(new InputEventMouseMotion { Position = moved, GlobalPosition = moved, Relative = moved - p, ButtonMask = MouseButtonMask.Middle });
            await runner.SimulateFrames(1);
            viewport.PushInput(new InputEventMouseButton { Position = moved, GlobalPosition = moved, ButtonIndex = MouseButton.Middle, Pressed = false });
            await runner.SimulateFrames(1);
            ClearSimulatedMouse();
            await AssertPanelThat(window).AssertRenderMatches(snapshot);
            Assertions.AssertThat(Mathf.Abs(window.CameraPan.X - delta.X) < 1).IsTrue();
            Assertions.AssertThat(Mathf.Abs(window.CameraPan.Y - delta.Y) < 1).IsTrue();
            var inward = new Vector2(-sx, -sy);
            var actual = child.GetGlobalRect();
            GD.Print($"CameraCorner ({sx}, {sy}) child rect: {actual}");
            Assertions.AssertThat(Mathf.Abs(actual.Position.X - (initial.Position.X + delta.X)) < 1).IsTrue();
            Assertions.AssertThat(Mathf.Abs(actual.Position.Y - (initial.Position.Y + delta.Y)) < 1).IsTrue();
            Assertions.AssertThat(actual.Size).IsEqual(initial.Size);
            using var image = viewport.GetTexture().GetImage();
            CheckPlate(image, corner + inward * 2, "covered corner");
            CheckBackground(image, corner + inward * 60,
                Rgb(sx < 0 ? 60 : 72, sy < 0 ? 67 : 53, 41), "vacated area");
            Borders(image, w);
            var outside = Pixel(image, corner + new Vector2(sx * 53, sy * 53));
            Assertions.AssertThat(IsPlate(outside)).OverrideFailureMessage($"outside window: {outside}").IsFalse();
            Assertions.AssertThat(IsBackground(outside)).OverrideFailureMessage($"outside window: {outside}").IsFalse();
            if (sx < 0 && sy < 0) CheckBackground(image, clip.End - new Vector2(2, 2), Rgb(107,94,39), "opposite corner");
        }
        finally { ClearSimulatedMouse(); UiCameraOptions.PanMode = oldMode; }
    }
    [TestCategory("Stage_0")]
    [TestCase, RequireGodotRuntime] public async Task Given_the_camera_window_its_top_left_corner_should_render_the_expected_gap() { CleanupArchive(); await Corner(-1, -1, "corner_top_left.png"); }
    [TestCategory("Stage_0")]
    [TestCase, RequireGodotRuntime] public async Task Given_the_camera_window_its_top_right_corner_should_render_the_expected_gap() { CleanupArchive(); await Corner(1, -1, "corner_top_right.png"); }
    [TestCategory("Stage_0")]
    [TestCase, RequireGodotRuntime] public async Task Given_the_camera_window_its_bottom_left_corner_should_render_the_expected_gap() { CleanupArchive(); await Corner(-1, 1, "corner_bottom_left.png"); }
    [TestCategory("Stage_0")]
    [TestCase, RequireGodotRuntime] public async Task Given_the_camera_window_its_bottom_right_corner_should_render_the_expected_gap() { CleanupArchive(); await Corner(1, 1, "corner_bottom_right.png"); }
}
