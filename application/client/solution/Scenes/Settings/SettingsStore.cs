using Godot;
using NewGameProject.UI;

public static class SettingsStore
{
    public static Vector2I Resolution { get; set; } = new Vector2I(0, 0);
    public static bool Borderless { get; set; }

    public static string SaveDirectory { get; set; } =
        ProjectSettings.GlobalizePath("user://");

    public static void Load()
    {
        var p = SavePath();
        if (System.IO.File.Exists(p))
        {
            try
            {
                var data = Godot.Json.ParseString(System.IO.File.ReadAllText(p));
                var obj = (Godot.Collections.Dictionary)data;
                if (obj.ContainsKey("resolution"))
                {
                    var arr = (Godot.Collections.Array)obj["resolution"];
                    Resolution = new Vector2I((int)arr[0].AsInt32(), (int)arr[1].AsInt32());
                }
                if (obj.ContainsKey("borderless"))
                    Borderless = (bool)obj["borderless"];
                if (obj.ContainsKey("camera"))
                    ApplyCameraSection((Godot.Collections.Dictionary)obj["camera"]);
            }
            catch (System.Exception)
            {
            }
        }
    }

    public static void Save()
    {
        if (!System.IO.Directory.Exists(SaveDirectory))
            System.IO.Directory.CreateDirectory(SaveDirectory);
        var obj = new Godot.Collections.Dictionary
        {
            ["resolution"] = new Godot.Collections.Array { Resolution.X, Resolution.Y },
            ["borderless"] = Borderless,
            ["camera"] = CameraSection(),
        };
        System.IO.File.WriteAllText(SavePath(), Godot.Json.Stringify(obj, "  "));
    }

    public static void Clear()
    {
        var p = SavePath();
        if (System.IO.File.Exists(p))
            System.IO.File.Delete(p);
    }

    // The camera section mirrors UiCameraOptions (the in-memory client
    // preferences the camera input handlers read); Load pulls the file into
    // them, Save writes them back.
    public static Godot.Collections.Dictionary CameraSection() => new()
    {
        ["panMode"] = UiCameraOptions.PanMode,
        ["panKeyUp"] = UiCameraOptions.PanKeyUp,
        ["panKeyDown"] = UiCameraOptions.PanKeyDown,
        ["panKeyLeft"] = UiCameraOptions.PanKeyLeft,
        ["panKeyRight"] = UiCameraOptions.PanKeyRight,
        ["panSpeed"] = UiCameraOptions.PanSpeed,
        ["zoomSensitivity"] = UiCameraOptions.ZoomSensitivity,
        ["edgePanEnabled"] = UiCameraOptions.EdgePanEnabled,
        ["edgePanSpeed"] = UiCameraOptions.EdgePanSpeed,
        ["rotateBinding"] = UiCameraOptions.RotateBinding,
        ["panBinding"] = UiCameraOptions.PanBinding,
    };

    static void ApplyCameraSection(Godot.Collections.Dictionary c)
    {
        UiCameraOptions.PanMode = GetString(c, "panMode", UiCameraOptions.PanMode);
        UiCameraOptions.PanKeyUp = GetString(c, "panKeyUp", UiCameraOptions.PanKeyUp);
        UiCameraOptions.PanKeyDown = GetString(c, "panKeyDown", UiCameraOptions.PanKeyDown);
        UiCameraOptions.PanKeyLeft = GetString(c, "panKeyLeft", UiCameraOptions.PanKeyLeft);
        UiCameraOptions.PanKeyRight = GetString(c, "panKeyRight", UiCameraOptions.PanKeyRight);
        UiCameraOptions.PanSpeed = GetFloat(c, "panSpeed", UiCameraOptions.PanSpeed);
        UiCameraOptions.ZoomSensitivity = GetFloat(c, "zoomSensitivity", UiCameraOptions.ZoomSensitivity);
        UiCameraOptions.EdgePanEnabled = c.ContainsKey("edgePanEnabled") && (bool)c["edgePanEnabled"];
        UiCameraOptions.EdgePanSpeed = GetFloat(c, "edgePanSpeed", UiCameraOptions.EdgePanSpeed);
        UiCameraOptions.RotateBinding = GetString(c, "rotateBinding", UiCameraOptions.RotateBinding);
        UiCameraOptions.PanBinding = GetString(c, "panBinding", UiCameraOptions.PanBinding);
    }

    static string GetString(Godot.Collections.Dictionary c, string key, string fallback) =>
        c.ContainsKey(key) ? (string)c[key] : fallback;

    static float GetFloat(Godot.Collections.Dictionary c, string key, float fallback) =>
        c.ContainsKey(key) && double.IsFinite((double)c[key]) ? (float)(double)c[key] : fallback;

    static string SavePath() => System.IO.Path.Combine(SaveDirectory, "settings.json");

    public static void Apply()
    {
        if (Resolution != Vector2I.Zero)
            DisplayServer.WindowSetSize(Resolution);

        if (Borderless)
            DisplayServer.WindowSetMode(DisplayServer.WindowMode.Fullscreen);
        else
            DisplayServer.WindowSetMode(DisplayServer.WindowMode.Windowed);
    }
}
