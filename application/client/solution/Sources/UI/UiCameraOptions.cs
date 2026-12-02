using Godot;

namespace NewGameProject.UI;

/// In-memory client preferences consumed by window camera input handlers.
/// The settings scene edits these values; <c>SettingsStore</c> persists and
/// restores them in the <c>camera</c> section of settings.json.
public static class UiCameraOptions
{
    public static string PanMode { get; set; } = "grabMap";
    public static string PanBinding { get; set; } = "Middle";
    public static string PanKeyUp { get; set; } = "Up";
    public static string PanKeyDown { get; set; } = "Down";
    public static string PanKeyLeft { get; set; } = "Left";
    public static string PanKeyRight { get; set; } = "Right";
    public static float PanSpeed { get; set; } = 800f;
    public static float SteerDeadZone { get; set; } = 6f;
    public static float SteerFullRange { get; set; } = 48f;
    public static float ZoomSensitivity { get; set; } = 0.33f;
    public static float ZoomMin { get; set; } = 0.1f;
    public static float ZoomMax { get; set; } = 16f;
    public static bool EdgePanEnabled { get; set; } = true;
    public static float EdgePanBand { get; set; } = 8f;
    public static float EdgePanSpeed { get; set; } = 600f;
    public static string RotateBinding { get; set; } = "Right";

    public static void Reset()
    {
        PanMode = "grabMap";
        PanBinding = "Middle";
        PanKeyUp = "Up";
        PanKeyDown = "Down";
        PanKeyLeft = "Left";
        PanKeyRight = "Right";
        PanSpeed = 800f;
        SteerDeadZone = 6f;
        SteerFullRange = 48f;
        ZoomSensitivity = 0.33f;
        ZoomMin = 0.1f;
        ZoomMax = 16f;
        EdgePanEnabled = true;
        EdgePanBand = 8f;
        EdgePanSpeed = 600f;
        RotateBinding = "Right";
    }
}
