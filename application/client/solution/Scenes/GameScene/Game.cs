using System.Collections.Concurrent;
using System.IO.Compression;
using GdUnit4.Examples.Basics.Setup.Sources.UI;
using Godot;
using NewGameProject.Module;
using NewGameProject.Runtime;

public partial class Game : Node {
    static readonly ConcurrentQueue<string> _pendingLogs = new();
    static StreamWriter? _logWriter;
    static Thread? _logWriterThread;
    static volatile bool _logWriterRunning;
    static bool _logWriterStarted;
    public static string? ARCHIVE_DIR;
    public static string? MODULE_DIR;
    // LXM PRNG seed for the module's number.random, chosen in the module
    // picker. Null keeps the default (0x7FFFFFFF) sequence.
    public static uint? SEED;
    public static bool RUN_RUNTIME_LOOP = true;
    public static bool SKIP_CREATE_ARCHIVE = false;
    public static bool TEST_MODE = false;
    public static bool AUTO_HOT_RELOAD = false;
    static bool _runtimeRunning = false;
    bool _ready = false;
    int _frameCount = 0;
    ActionsWindow? _actionsWindow;
    ModuleWatcher? _moduleWatcher;
    bool _hotReloadPending = false;

    public override void _Ready() {
        RuntimeInterop.RegisterLogger(_pendingLogs.Enqueue);
        RootNode.DiagnosticLogger = _pendingLogs.Enqueue;
        StartLogWriter();
        // The module picker (SelectModule) sets this before loading the game
        // scene; fall back to the first module when the game is launched
        // directly.
        MODULE_DIR ??= ProjectSettings.GlobalizePath("res://Modules/TestTick");

        if (ARCHIVE_DIR == null && !SKIP_CREATE_ARCHIVE) {
            // Apply the chosen seed (or the default) before the module is
            // installed, so its number.random PRNG starts from it.
            RuntimeInterop.SetSeed(SEED ?? 0x7FFFFFFF);
            string zip = CreateArchive(MODULE_DIR);
            string db = RuntimeInterop.ProcessArchive(zip);
            if (db == null) {
                GD.PrintErr("Failed to load archive");
                return;
            }
            GD.Print($"Archive loaded: {db}");
            GD.Print($"Loaded {RuntimeInterop.GetPanelIds().Length} panels");
        }

        _ready = true;

        // Diagnostic: log per-phase paint + real frame time every ~2s so the
        // windowed run shows where hitching time goes (fetch/apply/layout/render).
        // Off in tests (they read GetPaintTimingMs directly; a log reset would
        // truncate their window).
        if (!TEST_MODE) RootNode.EnablePaintTimingLog = true;

        // UI layers: coreUI (hardcoded UI: settings, actions buttons) is the
        // base layer; moduleUI (the JS-module UI painted by RootNode) sits on
        // top of it, above the play area.
        var moduleUI = GetNode<Control>("uiLayers/moduleUI");
        var coreUI = GetNode<Control>("uiLayers/coreUI");
        if (!TEST_MODE) {
            // Remove all existing children (cleanup from previous runs)
            while (moduleUI.GetChildCount() > 0) {
                var child = moduleUI.GetChild(0);
                moduleUI.RemoveChild(child);
                child.QueueFree();
            }

            // Create fresh RootNode with panels from current archive state
            var root = new RootNode();
            root.SetAnchorsPreset(Control.LayoutPreset.FullRect);
            moduleUI.AddChild(root);
        }

        // Show the effective random seed (decimal + hex) so any run can be
        // reproduced exactly from the game screen. The label is a runtime-only
        // feature: the pixel-harness tests screenshot the full viewport and
        // their references predate it, so the label's glyphs would push the
        // screenshot diff past the 1% tolerance - hide it in TEST_MODE.
        uint seed = SEED ?? 0x7FFFFFFF;
        var seedLabel = GetNode<Label>("uiLayers/coreUI/SeedLabel");
        if (TEST_MODE) {
            seedLabel.Visible = false;
        } else {
            seedLabel.Text = $"Seed: {seed} (0x{seed:X8})";
            seedLabel.Visible = true;
        }

        // Settings button is available in both game and test modes.
        GetNode<Button>("uiLayers/coreUI/SettingsButton").Pressed += OnSettingsButton;
        GetNode<Button>("uiLayers/coreUI/ActionsButton").Pressed += ToggleActionsWindow;
        GetNode<Button>("uiLayers/coreUI/ReloadButton").Pressed += DoHotReload;
        GetNode<Button>("uiLayers/coreUI/PauseResumeButton").Pressed += TogglePauseResume;

        if (AUTO_HOT_RELOAD && !TEST_MODE) {
            _moduleWatcher = new ModuleWatcher(MODULE_DIR,
                () => _hotReloadPending = true);
            _moduleWatcher.Start();
        }

        RuntimeInterop.emitAction("increment");

        if (RUN_RUNTIME_LOOP && !_runtimeRunning) {
            _runtimeRunning = true;
            new Thread(() => {
                var stopwatch = new System.Diagnostics.Stopwatch();
                const long cycleDurationMs = 33;

                while (RUN_RUNTIME_LOOP) {
                    stopwatch.Restart();
                    RuntimeInterop.RunIteration(1);
                    stopwatch.Stop();

                    long sleepTimeMs = cycleDurationMs - stopwatch.ElapsedMilliseconds;
                    if (sleepTimeMs > 0) {
                        Thread.Sleep((int)sleepTimeMs);
                    }
                }
                _runtimeRunning = false;
            }).Start();
        }

    }

    public override void _Process(double delta) {
        if (_hotReloadPending) {
            _hotReloadPending = false;
            DoHotReload();
        }
    }

    /// Starts the "Logging" thread (once per process). It shares the file-logging
    /// workload: runtime log lines go to <c>user://runtime.log</c> and UI
    /// traceability events (recorded by <see cref="UiTraceability"/>) go to the
    /// configured <c>.replay</c> file. All file I/O happens here, off the main
    /// thread, so a slow sink (e.g. a minimized IDE console) can never hitch a
    /// frame.
    void StartLogWriter() {
        if (_logWriterStarted) return;
        _logWriterStarted = true;
        string path = ProjectSettings.GlobalizePath("user://runtime.log");
        GD.Print($"Log file: {path}");
        _logWriter = new StreamWriter(path, append: true, new System.Text.UTF8Encoding(false), bufferSize: 65536);
        _logWriterRunning = true;
        _logWriterThread = new Thread(LogWriterLoop) { IsBackground = true, Name = "Logging" };
        _logWriterThread.Start();
    }

    void LogWriterLoop() {
        var buf = new System.Text.StringBuilder(4096);
        while (_logWriterRunning || _pendingLogs.Count > 0 || UiTraceability.PendingCount > 0) {
            bool busy = false;
            while (_pendingLogs.TryDequeue(out string line)) {
                buf.AppendLine(line);
                busy = true;
            }
            if (buf.Length > 0) {
                _logWriter.Write(buf.ToString());
                _logWriter.Flush();
                buf.Clear();
            }
            if (UiTraceability.DrainAndWrite() > 0) busy = true;
            if (!busy) Thread.Sleep(2);
        }
        while (_pendingLogs.TryDequeue(out string line))
            buf.AppendLine(line);
        if (buf.Length > 0) _logWriter.Write(buf.ToString());
        _logWriter.Flush();
        UiTraceability.Stop();
        _logWriter.Dispose();
        _logWriter = null;
    }

    public override void _ExitTree() {
        _moduleWatcher?.Dispose();
        _moduleWatcher = null;
    }

    /// Re-ships the module directory as an archive and hot-reloads it against
    /// the live runtime: the previous game state (entity values, elapsed
    /// time, in-flight action plans) is kept and the module's new
    /// declarations/actions take effect.
    void DoHotReload() {
        string dir = MODULE_DIR;
        if (dir == null || !Directory.Exists(dir)) {
            GD.PrintErr("Hot reload skipped: module directory missing");
            return;
        }
        string zip = ModuleArchive.CreateZipFromDir(dir);
        string? db = RuntimeInterop.ReloadArchive(zip);
        if (db == null) {
            GD.PrintErr("Hot reload aborted; the previous module stays live");
            return;
        }
        GD.Print($"Hot reload complete: {db}");
        GetNode<Control>("uiLayers/moduleUI")
            .GetChildren().OfType<RootNode>().FirstOrDefault()?.ForceFullPaint();
        RuntimeInterop.emitAction("increment");
    }

    void OnSettingsButton() {
        GetTree().ChangeSceneToFile("res://Scenes/Settings/Settings.tscn");
    }

    /// Toggles the runtime loop between running and paused and relabels the
    /// button to reflect the next action it will perform.
    void TogglePauseResume() {
        var button = GetNode<Button>("uiLayers/coreUI/PauseResumeButton");
        RuntimeInterop.TogglePause();
        button.Text = RuntimeInterop.Paused ? "Resume" : "Pause";
        GD.Print(RuntimeInterop.Paused ? "Runtime paused" : "Runtime resumed");
    }

    void ToggleActionsWindow() {
        if (_actionsWindow != null && IsInstanceValid(_actionsWindow)) {
            _actionsWindow.QueueFree();
            _actionsWindow = null;
            return;
        }
        _actionsWindow = new ActionsWindow();
        GetNode<Control>("uiLayers/coreUI").AddChild(_actionsWindow);
    }

    string CreateArchive(string dir) {
        string z = Path.Combine(Path.GetTempPath(),
            $"mod_{Guid.NewGuid()}.zip");
        using var fs = new FileStream(z, FileMode.Create);
        using var a = new ZipArchive(fs,
            ZipArchiveMode.Create);
        foreach (var f in Directory.GetFiles(dir, "*.*",
                     SearchOption.AllDirectories)) {
            string n = Path.GetRelativePath(dir, f)
                .Replace('\\', '/');
            var e = a.CreateEntry(n);
            using var es = e.Open();
            using var s = File.OpenRead(f);
            s.CopyTo(es);
        }
        return z;
    }
}
