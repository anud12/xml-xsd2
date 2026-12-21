using Godot;
using NewGameProject.UI;

namespace GdUnit4.Examples.Basics.Setup.Sources.UI;

/// Reparents a painted window under its declared parent (flow container,
/// x/y-positioned direct child, or top-level under the root).
public partial class RootNode
{
    /// Moves <paramref name="win"/> under its declared parent: flow children
    /// go into the parent's flow container (box/grid), x/y-positioned child
    /// windows go directly under the parent window. Top-level nodes stay under
    /// this root.
    void Reparent(UiWindow win, UiWindow? parent, UiNodeData node, bool anchorChild)
    {
        if (parent == null || parent == win)
        {
            if (win.GetParent() != this)
                (win.GetParent() as Node)?.RemoveChild(win);
            if (win.GetParent() != this) AddChild(win);
            return;
        }
        bool hasXY = win.HasWindowXY;
        // A child that declares its own `anchor` positions against the
        // parent's rect (PositionWithin's anchor branch), so it belongs
        // directly under the parent instead of the flow container.
        bool hasAnchor = DeclaresPanelAnchor(node);
        if ((hasXY || anchorChild || hasAnchor) && !(parent.FlowContainer() is Control content
            && content.Name == "positioned" && (node.Id.StartsWith(parent.TrackItemPrefix) || node.Id.StartsWith(parent.TrackEmptyPrefix))))
        {
            var target = (parent.CameraActive && parent.CameraContent != null) ? parent.CameraContent! : (Node)parent;
            if (win.GetParent() != target)
            {
                (win.GetParent() as Node)?.RemoveChild(win);
                target.AddChild(win);
            }
        }
        else
        {
            var flow = parent.CameraContentTarget(positioned: false);
            if (flow == null)
            {
                // Parent has no flow container yet (e.g. text node): keep the
                // child directly under the parent window.
                if (win.GetParent() != parent)
                {
                    (win.GetParent() as Node)?.RemoveChild(win);
                    parent.AddChild(win);
                }
            }
            else
            {
                win.ApplyFixedFlowSize(win.FixedFlowSize);
                if (win.GetParent() != flow)
                {
                    (win.GetParent() as Node)?.RemoveChild(win);
                    flow.AddChild(win);
                }
            }
        }
    }

    /// True when the node's options declare a panel `anchor` (string or
    /// fraction-pair form).
    static bool DeclaresPanelAnchor(UiNodeData node)
    {
        try
        {
            using var options = System.Text.Json.JsonDocument.Parse(node.OptionsJson);
            return options.RootElement.ValueKind == System.Text.Json.JsonValueKind.Object
                && options.RootElement.TryGetProperty("anchor", out _);
        }
        catch (System.Text.Json.JsonException) { return false; }
    }
}
