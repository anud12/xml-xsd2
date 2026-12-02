using Godot;

namespace GdUnit4.Examples.Basics.Setup.Sources.UI;

/// Per-frame hover tracking: polls the mouse position and drives hover
/// enter/exit for every window, because the engine's built-in
/// MouseEntered/MouseExited signals are not delivered reliably for Controls
/// created at runtime in headless test runs.
public partial class RootNode
{
    /// <summary>
    /// Authoritative mouse position for hover tracking when set (test
    /// simulation). The live cursor is only used when this is null, so the
    /// developer's real mouse moving over the runner window cannot cancel a
    /// simulated hover between frames.
    /// </summary>
    public static Vector2? SimulatedMouse;

    Vector2? _lastHoverMouse;
    bool _hoverDataRecheckPending;
    // Last camera content window hovered; retained until a different camera window
    // is hovered or the pointer is over no camera content.
    public UiWindow? FocusedCameraWindow { get; private set; }
    readonly HashSet<Key> _cameraPanKeysHeld = new();

    void UpdateHoverTracking()
    {
        // The deepest hover-capable window under the mouse owns the hover.
        // Ancestors whose rect contains the mouse do not fire their own
        // hover while a descendant owns it (this is stopPropagation), and a
        // child without its own hover never "covers" its parent, so the
        // parent's hover fires when the child is hovered (bubble-up).
        var sim = SimulatedMouse;
        var mouse = sim.HasValue
            ? sim.Value
            : GetGlobalMousePosition();
        // Snapshot window list: NotifyHoverEnter/Exit may repaint.
        var windows = _windows.Values.ToArray();
        var hoverable = new List<UiWindow>();
        foreach (var win in windows)
        {
            // A window a delta freed this frame is still reachable through
            // stale references; drop it instead of touching its Godot side.
            if (win == null || win.IsQueuedForDeletion())
            {
                _hoverStates.Remove(win);
                continue;
            }
            if (win.Visible
                && win.GetGlobalRect().HasPoint(mouse))
                hoverable.Add(win);
        }
        // A derived hover window holds its source's existing hover without
        // sending move events (which could fail the source's cell gate).
        var held = new HashSet<UiWindow>();
        foreach (var pair in _windows)
            if (pair.Key.EndsWith(HoverWindowSuffix, StringComparison.Ordinal)
                && !_pinnedSubtrees.ContainsKey(pair.Key)
                && pair.Value.Visible && pair.Value.GetGlobalRect().HasPoint(mouse)
                && _windows.TryGetValue(pair.Key[..^HoverWindowSuffix.Length], out var source)
                && _hoverStates.TryGetValue(source, out var active) && active)
                held.Add(source);
        // Camera focus follows actual camera content hover, not arbitrary window chrome.
        var cameraHover = windows.Where(w => w.CameraActive && w.Visible && w.CameraClip != null
                && w.CameraClip.GetGlobalTransformWithCanvas().AffineInverse() * mouse is var cp
                && w.CameraClip.GetRect().HasPoint(cp))
            .OrderByDescending(Depth).FirstOrDefault();
        if (cameraHover != null) SetFocusedCameraWindow(cameraHover);
        else SetFocusedCameraWindow(null);

        UiWindow owner = null;
        var bestDepth = -1;
        foreach (var win in hoverable)
        {
            if (!win.IsHoverCapable()) continue;
            var d = Depth(win);
            if (d > bestDepth)
            {
                bestDepth = d;
                owner = win;
            }
        }
        foreach (var win in hoverable)
        {
            var hovered = win == owner || held.Contains(win);
            var was = _hoverStates.TryGetValue(win, out var s) && s;
            if (hovered != was)
            {
                _hoverStates[win] = hovered;
                if (hovered)
                    win.NotifyHoverEnter();
                else
                    win.NotifyHoverExit();
            }
        }
        var moved = _lastHoverMouse.HasValue && _lastHoverMouse.Value != mouse;
        _lastHoverMouse = mouse;
        // Windows no longer under the mouse exit.
        foreach (var win in windows)
        {
            if (hoverable.Contains(win) || held.Contains(win)) continue;
            var was = _hoverStates.TryGetValue(win, out var s) && s;
            if (was)
            {
                _hoverStates[win] = false;
                win.NotifyHoverExit();
            }
        }
        foreach (var win in windows)
            if (win != null && !win.IsQueuedForDeletion()) win.FlushHoverWindowEnter();

        // Clear before emitting: hover events themselves latch DeltaPending.
        var recheck = _hoverDataRecheckPending;
        _hoverDataRecheckPending = false;
        if (owner != null && !owner.IsQueuedForDeletion() && !held.Contains(owner)
            && (moved || recheck) && _hoverStates.TryGetValue(owner, out var ownerHovered) && ownerHovered)
            owner.NotifyHoverMove();
    }

    void SetFocusedCameraWindow(UiWindow? window)
    {
        if (FocusedCameraWindow == window) return;
        FocusedCameraWindow = window;
        _cameraPanKeysHeld.Clear();
    }

    static int Depth(Node n)
    {
        var d = 0;
        var cur = n;
        while (cur != null)
        {
            d++;
            cur = cur.GetParent();
        }
        return d;
    }
}
