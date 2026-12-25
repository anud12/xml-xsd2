using Godot;

namespace GdUnit4.Examples.Basics.Setup.Sources.UI;

public partial class RootNode
{
    /// Routes a key event to the top-most input-capable window under the
    /// mouse — the keyboard half of the onInputWhileHovered dispatch (mouse
    /// events arrive natively through each window's GuiInput). Ownership
    /// mirrors the hover rule: the deepest window whose rect contains the
    /// pointer owns the input; ancestors never see it. The window's handler
    /// runs without consuming the event, so window-level bindings (pin keys,
    /// camera pan) keep receiving the key as before.
    void DispatchHoveredKeyInput(InputEventKey key)
    {
        var mouse = SimulatedMouse ?? GetGlobalMousePosition();
        UiWindow best = null;
        var bestDepth = -1;
        // Snapshot: DispatchKeyInput may emit actions that mutate the tree.
        foreach (var win in _windows.Values.ToArray())
        {
            if (win == null || win.IsQueuedForDeletion() || !win.Visible)
                continue;
            if (!win.HasInputHandler)
                continue;
            if (!win.GetGlobalRect().HasPoint(mouse))
                continue;
            var d = Depth(win);
            if (d > bestDepth)
            {
                bestDepth = d;
                best = win;
            }
        }
        best?.DispatchKeyInput(key, mouse);
    }
}
