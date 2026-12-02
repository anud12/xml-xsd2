using Godot;
using NewGameProject.UI;

public partial class Settings : Control
{
    static readonly (string Label, Vector2I Size)[] Presets =
    {
        ("1920 x 1080", new Vector2I(1920, 1080)),
        ("2560 x 1440", new Vector2I(2560, 1440)),
        ("3840 x 2160", new Vector2I(3840, 2160)),
        ("2560 x 1080 (Widescreen)", new Vector2I(2560, 1080)),
    };

    static readonly (string Label, string Mode)[] PanModes =
    {
        ("Grab map", "grabMap"),
        ("Steer camera", "steerCamera"),
    };

    static readonly (string Label, string Value)[] PanBindings =
    {
        ("Left", "Left"),
        ("Middle", "Middle"),
        ("Right", "Right"),
    };

    static readonly (string Label, string Value)[] RotateBindings =
    {
        ("Left", "Left"),
        ("Middle", "Middle"),
        ("Right", "Right"),
    };

    public override void _Ready()
    {
        SettingsStore.Load();

        var options = GetNode<OptionButton>("Content/ResolutionRow/ResolutionOption");
        var current = GetNode<CheckButton>("Content/BorderlessRow/BorderlessOption");

        for (int i = 0; i < Presets.Length; i++)
            options.AddItem(Presets[i].Label);
        options.Selected = IndexForSize(SettingsStore.Resolution);
        options.ItemSelected += i => OnResolutionSelected(i);

        current.ButtonPressed = SettingsStore.Borderless;
        current.Toggled += v => OnBorderlessToggled(v);

        var mode = GetNode<OptionButton>("Content/CameraModeRow/CameraModeOption");
        for (int i = 0; i < PanModes.Length; i++)
            mode.AddItem(PanModes[i].Label);
        mode.Selected = IndexForPanMode(UiCameraOptions.PanMode);
        mode.ItemSelected += i => OnCameraPanModeSelected(i);

        WireKeyEdit("Content/CameraKeysRow/CameraPanKeyUp", UiCameraOptions.PanKeyUp, OnCameraPanKeyUpChanged);
        WireKeyEdit("Content/CameraKeysRow/CameraPanKeyDown", UiCameraOptions.PanKeyDown, OnCameraPanKeyDownChanged);
        WireKeyEdit("Content/CameraKeysRow/CameraPanKeyLeft", UiCameraOptions.PanKeyLeft, OnCameraPanKeyLeftChanged);
        WireKeyEdit("Content/CameraKeysRow/CameraPanKeyRight", UiCameraOptions.PanKeyRight, OnCameraPanKeyRightChanged);

        WireSpeed("Content/CameraPanSpeedRow/CameraPanSpeed", UiCameraOptions.PanSpeed, OnCameraPanSpeedChanged);
        WireSpeed("Content/CameraEdgePanSpeedRow/CameraEdgePanSpeed", UiCameraOptions.EdgePanSpeed, OnCameraEdgePanSpeedChanged);

        var sensitivity = GetNode<SpinBox>("Content/CameraZoomSensitivityRow/CameraZoomSensitivity");
        sensitivity.Value = UiCameraOptions.ZoomSensitivity;
        sensitivity.ValueChanged += v => OnCameraZoomSensitivityChanged((float)v);

        var edgePan = GetNode<CheckButton>("Content/CameraEdgePanRow/CameraEdgePanOption");
        edgePan.ButtonPressed = UiCameraOptions.EdgePanEnabled;
        edgePan.Toggled += v => OnCameraEdgePanToggled(v);

        var panBinding = GetNode<OptionButton>("Content/CameraPanBindingRow/CameraPanBindingOption");
        for (int i = 0; i < PanBindings.Length; i++)
            panBinding.AddItem(PanBindings[i].Label);
        panBinding.Selected = IndexForPanBinding(UiCameraOptions.PanBinding);
        panBinding.ItemSelected += i => OnCameraPanBindingSelected(i);

        var rotate = GetNode<OptionButton>("Content/CameraRotateRow/CameraRotateOption");
        for (int i = 0; i < RotateBindings.Length; i++)
            rotate.AddItem(RotateBindings[i].Label);
        rotate.Selected = IndexForRotateBinding(UiCameraOptions.RotateBinding);
        rotate.ItemSelected += i => OnCameraRotateBindingSelected(i);

        GetNode<Button>("Content/ApplyButton").Pressed += OnApply;
        GetNode<Button>("Content/BackButton").Pressed += OnBack;
    }

    void WireKeyEdit(string path, string initial, System.Action<string> setter)
    {
        var edit = GetNode<LineEdit>(path);
        edit.Text = initial;
        edit.TextChanged += v => setter(v);
    }

    void WireSpeed(string path, float initial, System.Action<float> setter)
    {
        var spin = GetNode<SpinBox>(path);
        spin.Value = initial;
        spin.ValueChanged += v => setter((float)v);
    }

    public void OnResolutionSelected(long index)
    {
        SettingsStore.Resolution = Presets[(int)index].Size;
    }

    public void OnBorderlessToggled(bool toggled)
    {
        SettingsStore.Borderless = toggled;
    }

    public void OnCameraPanModeSelected(long index)
    {
        UiCameraOptions.PanMode = PanModes[(int)index].Mode;
    }

    public void OnCameraPanKeyUpChanged(string key) => UiCameraOptions.PanKeyUp = key;
    public void OnCameraPanKeyDownChanged(string key) => UiCameraOptions.PanKeyDown = key;
    public void OnCameraPanKeyLeftChanged(string key) => UiCameraOptions.PanKeyLeft = key;
    public void OnCameraPanKeyRightChanged(string key) => UiCameraOptions.PanKeyRight = key;
    public void OnCameraPanSpeedChanged(float speed) => UiCameraOptions.PanSpeed = speed;
    public void OnCameraEdgePanToggled(bool enabled) => UiCameraOptions.EdgePanEnabled = enabled;
    public void OnCameraEdgePanSpeedChanged(float speed) => UiCameraOptions.EdgePanSpeed = speed;
    public void OnCameraZoomSensitivityChanged(float sensitivity) => UiCameraOptions.ZoomSensitivity = sensitivity;
    public void OnCameraPanBindingSelected(long index)
    {
        UiCameraOptions.PanBinding = PanBindings[(int)index].Value;
    }

    public void OnCameraRotateBindingSelected(long index)
    {
        UiCameraOptions.RotateBinding = RotateBindings[(int)index].Value;
    }

    int IndexForSize(Vector2I size)
    {
        for (int i = 0; i < Presets.Length; i++)
            if (Presets[i].Size == size)
                return i;
        return 0;
    }

    int IndexForPanMode(string value)
    {
        for (int i = 0; i < PanModes.Length; i++)
            if (PanModes[i].Mode == value)
                return i;
        return 0;
    }

    int IndexForPanBinding(string value)
    {
        for (int i = 0; i < PanBindings.Length; i++)
            if (PanBindings[i].Value == value)
                return i;
        return 0;
    }

    int IndexForRotateBinding(string value)
    {
        for (int i = 0; i < RotateBindings.Length; i++)
            if (RotateBindings[i].Value == value)
                return i;
        return 0;
    }

    public void OnApply()
    {
        SettingsStore.Save();
        SettingsStore.Apply();
    }

    public void OnBack()
    {
        GetTree().ChangeSceneToFile("res://Scenes/MainMenu/MainMenu.tscn");
    }
}
