using System;
using System.IO;
using System.Runtime.CompilerServices;
using GdUnit4;
using GdUnit4.Examples.Basics.Setup.Sources.UI;
using Godot;

namespace NewGameProject.Tests.XUnit;

public partial class Steps
{
    /// <summary>
    /// Captures the viewport and crops it to the on-screen rectangle of the
    /// UiWindow with the given id (located by node name, recursively, exactly
    /// like <see cref="AssertScene.Window"/>), saving the crop as a PNG next
    /// to the calling .cs file. The crop is device-pixel aware: the control's
    /// global rect is in canvas coordinates and is scaled by the ratio between
    /// the viewport texture width and the viewport's visible width.
    /// </summary>
    /// <param name="windowId">The declared window id (the .ui node name).</param>
    /// <param name="fileName">PNG file name, relative to the calling .cs file.</param>
    /// <returns>The absolute path of the saved PNG.</returns>
    public string SaveWindowScreenshot(string windowId, string fileName, [CallerFilePath] string callerPath = "")
    {
        using Image crop = CaptureWindowImage(windowId);

        string baseDir = Path.GetDirectoryName(callerPath);
        string absolutePath = Path.Combine(baseDir, fileName);
        string globalPath = ProjectSettings.GlobalizePath(absolutePath);

        Directory.CreateDirectory(baseDir);

        Error err = crop.SavePng(globalPath);
        if (err != Error.Ok)
            GD.PrintErr($"Failed to save window screenshot to {globalPath}: {err}");
        else
            GD.Print($"Window screenshot saved to: {globalPath}");
        return globalPath;
    }

    /// <summary>
    /// Asserts that the cropped viewport region of the UiWindow with the given
    /// id matches a per-test reference image, using the SAME semantics as
    /// <see cref="AssertScreenshot"/>: when the expected file is missing the
    /// current crop is saved as the new reference (reference-regen mode) and
    /// the assertion passes; otherwise width/height must match and at most
    /// <paramref name="tolerance"/> of the RGBA channels may differ by more
    /// than 1.
    /// </summary>
    /// <remarks>
    /// Unlike the whole-viewport <see cref="AssertScreenshot"/>, the crop only
    /// contains the pixels of the addressed window, so the assertion proves
    /// something about that window's rendered state instead of the static main
    /// scene behind it. For the assertion to be meaningful the window should
    /// carry visible, state-dependent content (e.g. bound ui.field nodes) and
    /// a fixed position/size so the crop rectangle is deterministic.
    /// </remarks>
    public void AssertWindowScreenshot(string windowId, string relativeImagePath, float tolerance = 0.01f,
        [CallerFilePath] string callerPath = "")
    {
        var actualName = DateTime.Now.ToFileTimeUtc() + "_window_actual.png";
        string actualPath = SaveWindowScreenshot(windowId, actualName, callerPath);
        string baseDir = Path.GetDirectoryName(callerPath);
        string fullExpectedPath = Path.Combine(baseDir, relativeImagePath);

        // Reference-generation mode: when the expected image is missing,
        // save the current crop as the new reference and pass.
        if (!File.Exists(fullExpectedPath))
        {
            Directory.CreateDirectory(baseDir);
            File.Copy(actualPath, fullExpectedPath);
            GD.Print($"[refgen] created window reference {fullExpectedPath}");
            File.Delete(actualPath);
            return;
        }

        bool equal = false;
        try
        {
            var actualImg = new Image();
            actualImg.LoadPngFromBuffer(File.ReadAllBytes(actualPath));
            var expectedImg = new Image();
            expectedImg.LoadPngFromBuffer(File.ReadAllBytes(fullExpectedPath));

            if (actualImg.GetWidth() != expectedImg.GetWidth() || actualImg.GetHeight() != expectedImg.GetHeight())
            {
                equal = false;
            }
            else
            {
                int diffChannels = 0;
                var actualData = actualImg.GetData();
                var expectedData = expectedImg.GetData();
                for (int i = 0; i < actualData.Length; i++)
                {
                    if (Math.Abs(actualData[i] - expectedData[i]) > 1)
                    {
                        diffChannels++;
                    }
                }
                double diffRatio = (double)diffChannels / actualData.Length;
                equal = diffRatio <= tolerance;
            }
        }
        catch (Exception ex)
        {
            Assertions.AssertBool(false).OverrideFailureMessage($"Error comparing window images: {ex.Message}").IsTrue();
            return;
        }

        Assertions.AssertBool(equal)
            .OverrideFailureMessage($"Window image mismatch! Actual: \"{actualPath}\" vs Expected: \"{relativeImagePath}\"")
            .IsTrue();
        File.Delete(actualPath);
    }

    /// <summary>
    /// Captures the viewport, locates the UiWindow node by id and crops the
    /// capture to its (device-pixel-scaled) global rect. The caller owns the
    /// returned image (dispose it).
    /// </summary>
    Image CaptureWindowImage(string windowId)
    {
        var scene = runner.Scene();
        var viewport = scene.GetViewport();
        using Image full = viewport.GetTexture().GetImage();
        Assertions.AssertThat(full)
            .OverrideFailureMessage("Failed to capture screenshot, Viewport texture image is null")
            .IsNotNull();

        var window = FindUiWindow(scene, windowId);
        Assertions.AssertThat(window)
            .OverrideFailureMessage($"No UiWindow named \"{windowId}\" in the scene")
            .IsNotNull();

        var rect = window.GetGlobalRect();

        // Device-pixel awareness: the texture may be rendered at a content
        // scale factor above the viewport's logical size (HiDPI); scale the
        // canvas-space rect into texture pixels.
        double visibleWidth = viewport.GetVisibleRect().Size.X;
        double scale = visibleWidth > 0 ? full.GetWidth() / visibleWidth : 1.0;

        int x1 = Mathf.Clamp((int)Math.Round(rect.Position.X * scale), 0, full.GetWidth());
        int y1 = Mathf.Clamp((int)Math.Round(rect.Position.Y * scale), 0, full.GetHeight());
        int x2 = Mathf.Clamp((int)Math.Round((rect.Position.X + rect.Size.X) * scale), 0, full.GetWidth());
        int y2 = Mathf.Clamp((int)Math.Round((rect.Position.Y + rect.Size.Y) * scale), 0, full.GetHeight());
        int w = x2 - x1;
        int h = y2 - y1;
        Assertions.AssertThat(w > 0 && h > 0)
            .OverrideFailureMessage($"UiWindow \"{windowId}\" has no visible area to capture")
            .IsTrue();

        return full.GetRegion(new Rect2I(x1, y1, w, h));
    }

    /// <summary>
    /// Recursive scene-tree search for a UiWindow with the given node name —
    /// the same lookup AssertScene performs (direct child of the UI root
    /// first, then nested windows).
    /// </summary>
    static UiWindow? FindUiWindow(Node node, string name)
    {
        if (node is UiWindow win && win.Name == name)
            return win;
        for (var i = 0; i < node.GetChildCount(); i++)
        {
            var found = FindUiWindow(node.GetChild(i), name);
            if (found != null)
                return found;
        }
        return null;
    }
}