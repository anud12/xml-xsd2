using GdUnit4;
using Godot;
using NewGameProject.Tests.XUnit;
using NewGameProject.UI;

using SettingsScene = global::Settings;
using MainMenuScene = global::MainMenu;

namespace GdUnit4.Examples.Basics.Setup.Test.Menu.Settings;

[TestSuite]
public partial class TestClass : Steps
{
    [BeforeTest]
    public async Task Setup()
    {
        await LoadTestScene("res://Scenes/Settings/Settings.tscn");
    }

    [AfterTest]
    public void Teardown()
    {
        ClearSimulatedMouse();
        SettingsStore.Resolution = Vector2I.Zero;
        SettingsStore.Borderless = false;
        UiCameraOptions.Reset();
    }

    [TestCase]
    [RequireGodotRuntime]
    public void Given_settings_page_it_should_show_resolution_and_borderless_options()
    {
        var scene = runner.Scene();
        var options = scene.GetNode<OptionButton>("Content/ResolutionRow/ResolutionOption");
        var borderless = scene.GetNode<CheckButton>("Content/BorderlessRow/BorderlessOption");

        Assertions.AssertThat(options.ItemCount).IsGreater(0);
        Assertions.AssertThat(borderless.Text).Contains("Borderless");
    }

    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_settings_page_changing_resolution_should_update_store()
    {
        var scene = runner.Scene();
        var settings = (SettingsScene)scene;

        // 2560x1440 is preset index 1.
        settings.OnResolutionSelected(1L);
        await runner.SimulateFrames(1);

        Assertions.AssertThat(SettingsStore.Resolution).IsEqual(new Vector2I(2560, 1440));
    }

    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_settings_page_toggling_borderless_should_update_store()
    {
        var scene = runner.Scene();
        var settings = (SettingsScene)scene;

        settings.OnBorderlessToggled(true);
        await runner.SimulateFrames(1);

        Assertions.AssertThat(SettingsStore.Borderless).IsTrue();
    }

    [TestCase]
    [RequireGodotRuntime]
    public void Given_settings_page_it_should_show_camera_options()
    {
        var scene = runner.Scene();
        var mode = scene.GetNode<OptionButton>("Content/CameraModeRow/CameraModeOption");
        var edgePan = scene.GetNode<CheckButton>("Content/CameraEdgePanRow/CameraEdgePanOption");
        var edgeLabel = scene.GetNode<Label>("Content/CameraEdgePanRow/CameraEdgePanLabel");
        var rotate = scene.GetNode<OptionButton>("Content/CameraRotateRow/CameraRotateOption");
        var panBinding = scene.GetNode<OptionButton>("Content/CameraPanBindingRow/CameraPanBindingOption");

        Assertions.AssertThat(panBinding.ItemCount).IsEqual(3);
        Assertions.AssertThat(panBinding.Selected).IsEqual(1);
        Assertions.AssertThat(mode.ItemCount).IsEqual(2);
        Assertions.AssertThat(edgeLabel.Text).Contains("Edge");
        Assertions.AssertThat(rotate.ItemCount).IsEqual(3);
    }

    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_settings_page_camera_rows_should_reflect_client_preferences()
    {
        // Point the store at an empty directory so _Ready's Load() cannot
        // overwrite the preferences we set, then reload the scene so the
        // rows initialize from them.
        var oldDirectory = SettingsStore.SaveDirectory;
        var temp = System.IO.Path.Combine(System.IO.Path.GetTempPath(),
            "settings_camera_reflect_" + System.DateTime.Now.Ticks);
        try
        {
            SettingsStore.SaveDirectory = temp;
            System.IO.Directory.CreateDirectory(temp);
            UiCameraOptions.PanMode = "steerCamera";
            UiCameraOptions.PanKeyLeft = "A";
            UiCameraOptions.PanSpeed = 320f;
            UiCameraOptions.EdgePanEnabled = false;
            UiCameraOptions.EdgePanSpeed = 150f;
            UiCameraOptions.ZoomSensitivity = 0.5f;
            UiCameraOptions.RotateBinding = "Middle";
            UiCameraOptions.PanBinding = "Left";
            await LoadTestScene("res://Scenes/Settings/Settings.tscn");

        var scene = runner.Scene();
        var mode = scene.GetNode<OptionButton>("Content/CameraModeRow/CameraModeOption");
        var keyLeft = scene.GetNode<LineEdit>("Content/CameraKeysRow/CameraPanKeyLeft");
        var panSpeed = scene.GetNode<SpinBox>("Content/CameraPanSpeedRow/CameraPanSpeed");
        var edgePan = scene.GetNode<CheckButton>("Content/CameraEdgePanRow/CameraEdgePanOption");
        var edgeSpeed = scene.GetNode<SpinBox>("Content/CameraEdgePanSpeedRow/CameraEdgePanSpeed");
        var sensitivity = scene.GetNode<SpinBox>("Content/CameraZoomSensitivityRow/CameraZoomSensitivity");
        var rotate = scene.GetNode<OptionButton>("Content/CameraRotateRow/CameraRotateOption");
        var panBinding = scene.GetNode<OptionButton>("Content/CameraPanBindingRow/CameraPanBindingOption");

        Assertions.AssertThat(panBinding.Selected).IsEqual(0);
        Assertions.AssertThat(mode.Selected).IsEqual(1);
        Assertions.AssertThat(keyLeft.Text).IsEqual("A");
        Assertions.AssertThat(panSpeed.Value).IsEqual(320.0);
        Assertions.AssertThat(edgePan.ButtonPressed).IsFalse();
        Assertions.AssertThat(edgeSpeed.Value).IsEqual(150.0);
        Assertions.AssertThat(sensitivity.Value).IsEqual(0.5);
        Assertions.AssertThat(rotate.Selected).IsEqual(1);
        }
        finally
        {
            SettingsStore.SaveDirectory = oldDirectory;
            if (System.IO.Directory.Exists(temp))
                System.IO.Directory.Delete(temp, true);
        }
    }

    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_settings_page_changing_camera_options_should_update_client_preferences()
    {
        var scene = runner.Scene();
        var settings = (SettingsScene)scene;

        settings.OnCameraPanModeSelected(1);
        settings.OnCameraPanKeyUpChanged("W");
        settings.OnCameraPanKeyDownChanged("S");
        settings.OnCameraPanKeyLeftChanged("A");
        settings.OnCameraPanKeyRightChanged("D");
        settings.OnCameraPanSpeedChanged(123.5f);
        settings.OnCameraEdgePanToggled(false);
        settings.OnCameraEdgePanSpeedChanged(400f);
        settings.OnCameraZoomSensitivityChanged(0.75f);
        settings.OnCameraRotateBindingSelected(0);
        settings.OnCameraPanBindingSelected(2);
        await runner.SimulateFrames(1);

        Assertions.AssertThat(UiCameraOptions.PanMode).IsEqual("steerCamera");
        Assertions.AssertThat(UiCameraOptions.PanKeyUp).IsEqual("W");
        Assertions.AssertThat(UiCameraOptions.PanKeyDown).IsEqual("S");
        Assertions.AssertThat(UiCameraOptions.PanKeyLeft).IsEqual("A");
        Assertions.AssertThat(UiCameraOptions.PanKeyRight).IsEqual("D");
        Assertions.AssertThat(UiCameraOptions.PanSpeed).IsEqual(123.5f);
        Assertions.AssertThat(UiCameraOptions.EdgePanEnabled).IsFalse();
        Assertions.AssertThat(UiCameraOptions.EdgePanSpeed).IsEqual(400f);
        Assertions.AssertThat(UiCameraOptions.ZoomSensitivity).IsEqual(0.75f);
        Assertions.AssertThat(UiCameraOptions.RotateBinding).IsEqual("Left");
        Assertions.AssertThat(UiCameraOptions.PanBinding).IsEqual("Right");
    }

    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_settings_page_saving_should_persist_camera_section()
    {
        var oldDirectory = SettingsStore.SaveDirectory;
        var temp = System.IO.Path.Combine(System.IO.Path.GetTempPath(),
            "settings_camera_test_" + System.DateTime.Now.Ticks);
        try
        {
            SettingsStore.SaveDirectory = temp;
            UiCameraOptions.PanMode = "steerCamera";
            UiCameraOptions.PanKeyRight = "D";
            UiCameraOptions.PanSpeed = 555f;
            UiCameraOptions.EdgePanEnabled = false;
            UiCameraOptions.RotateBinding = "Middle";

            ((SettingsScene)runner.Scene()).OnApply();
            await runner.SimulateFrames(1);

            var file = System.IO.Path.Combine(temp, "settings.json");
            Assertions.AssertThat(System.IO.File.Exists(file)).IsTrue();
            var obj = (Godot.Collections.Dictionary)Godot.Json.ParseString(System.IO.File.ReadAllText(file));
            var camera = (Godot.Collections.Dictionary)obj["camera"];
            Assertions.AssertThat((string)camera["panMode"]).IsEqual("steerCamera");
            Assertions.AssertThat((string)camera["panKeyRight"]).IsEqual("D");
            Assertions.AssertThat((float)(double)camera["panSpeed"]).IsEqual(555f);
            Assertions.AssertThat((bool)camera["edgePanEnabled"]).IsFalse();
            Assertions.AssertThat((string)camera["rotateBinding"]).IsEqual("Middle");
            Assertions.AssertThat((string)camera["panBinding"]).IsEqual("Middle");
        }
        finally
        {
            SettingsStore.SaveDirectory = oldDirectory;
            if (System.IO.Directory.Exists(temp))
                System.IO.Directory.Delete(temp, true);
        }
    }

    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_saved_camera_settings_loading_should_restore_client_preferences()
    {
        var oldDirectory = SettingsStore.SaveDirectory;
        var temp = System.IO.Path.Combine(System.IO.Path.GetTempPath(),
            "settings_camera_load_" + System.DateTime.Now.Ticks);
        try
        {
            SettingsStore.SaveDirectory = temp;
            System.IO.Directory.CreateDirectory(temp);
            System.IO.File.WriteAllText(System.IO.Path.Combine(temp, "settings.json"), @"{
  ""resolution"": [0, 0],
  ""borderless"": false,
  ""camera"": {
    ""panMode"": ""steerCamera"",
    ""panKeyUp"": ""W"",
    ""panKeyDown"": ""S"",
    ""panKeyLeft"": ""A"",
    ""panKeyRight"": ""D"",
    ""panSpeed"": 210,
    ""zoomSensitivity"": 0.5,
    ""edgePanEnabled"": false,
    ""edgePanSpeed"": 300,
    ""rotateBinding"": ""Middle"",
    ""panBinding"": ""Left""
  }
}");

            SettingsStore.Load();
            await runner.SimulateFrames(1);

            Assertions.AssertThat(UiCameraOptions.PanMode).IsEqual("steerCamera");
            Assertions.AssertThat(UiCameraOptions.PanKeyUp).IsEqual("W");
            Assertions.AssertThat(UiCameraOptions.PanKeyLeft).IsEqual("A");
            Assertions.AssertThat(UiCameraOptions.PanSpeed).IsEqual(210f);
            Assertions.AssertThat(UiCameraOptions.ZoomSensitivity).IsEqual(0.5f);
            Assertions.AssertThat(UiCameraOptions.EdgePanEnabled).IsFalse();
            Assertions.AssertThat(UiCameraOptions.EdgePanSpeed).IsEqual(300f);
            Assertions.AssertThat(UiCameraOptions.RotateBinding).IsEqual("Middle");
            Assertions.AssertThat(UiCameraOptions.PanBinding).IsEqual("Left");
        }
        finally
        {
            SettingsStore.SaveDirectory = oldDirectory;
            if (System.IO.Directory.Exists(temp))
                System.IO.Directory.Delete(temp, true);
        }
    }

    [TestCase]
    [RequireGodotRuntime]
    public async Task Given_settings_page_clicking_back_should_return_to_main_menu()
    {
        var scene = runner.Scene();
        // Drive the back handler directly; the scene change is deferred.
        ((SettingsScene)scene).OnBack();
        await runner.SimulateFrames(5);

        Assertions.AssertThat(GetCurrentScene() is MainMenuScene).IsTrue();
    }
}
