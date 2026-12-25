using Godot;

namespace GdUnit4.Examples.Basics.Setup.Sources.UI;

/// Layered click pass-through routing. Godot delivers GuiInput only up the
/// ancestor chain of the deepest hit control, so a left click landing on a
/// passive region of an overlapping view never reaches a sibling branch
/// painted below it (hover already routes geometrically — see
/// RootNode.Hover.cs — clicks did not). When a click-less, explicitly-placed
/// covering view receives such a press (UiWindow.EvaluateLayerPassThrough
/// keeps it passive and subscribes the forwarder), this router finds the
/// frontmost input-capable window under the point that lives inside the same
/// authored host — a descendant of the covering's host window, strictly behind
/// the covering in real Godot draw order — and invokes its own input dispatch
/// with target-local coordinates (UiWindow.EmitInputMouseButton). Upper
/// interactive items keep precedence for free: a Stop-filtered control above
/// the covering consumes the press natively before it ever bubbles to the
/// covering's forwarder. A Stop-filtered control painting BETWEEN the candidate
/// and the covering (same host, other branch) also keeps precedence: the router
/// then declines to route at all rather than punching through it (see
/// HasInterveningStopBlocker).
public partial class RootNode
{
    /// Routes a mouse button press/release that landed on the passive region
    /// of the explicitly-placed covering window to the input-capable branch
    /// below it within the covering's authored host. No-op when no eligible
    /// candidate exists (the press then keeps bubbling natively to the
    /// ancestors).
    internal void RouteLayeredClick(UiWindow covering, InputEventMouseButton mb)
    {
        if (covering == null || IsDead(covering))
            return;
        var host = covering.GetParent() as UiWindow;
        if (host == null || IsDead(host))
            return;
        var global = mb.GlobalPosition;
        UiWindow? best = null;
        // Snapshot: EmitInputMouseButton may emit actions that mutate the tree.
        foreach (var win in _windows.Values.ToArray())
        {
            if (!IsClickRouteCandidate(win, covering, host, global))
                continue;
            if (best == null || CompareDrawOrder(win, best) > 0)
                best = win;
        }
        if (best == null)
            return;
        // Occlusion arbitration: never route past a genuine input-consuming
        // (Stop) control that paints between the candidate and the covering
        // inside the same host — the press then keeps bubbling natively to the
        // ancestors (the pre-router precedence) instead of firing a window the
        // author placed behind that blocker.
        if (HasInterveningStopBlocker(host, best, covering, global))
            return;
        // Target-local coordinates for the routed dispatch (the same canvas
        // transform convention the hover path uses).
        var local = best.GetGlobalTransformWithCanvas().AffineInverse() * global;
        best.EmitInputMouseButton(mb, local, global);
    }

    /// A candidate is a live, visible, input-capable window strictly inside
    /// the covering's host (which excludes the host itself, its ancestors,
    /// screens/chrome on other hosts, and transient hover windows), outside
    /// the covering's own subtree, not clipped out of the press point, not a
    /// camera window, and not pressed on its own resize chrome.
    bool IsClickRouteCandidate(UiWindow win, UiWindow covering, UiWindow host, Godot.Vector2 global)
    {
        if (win == null || IsDead(win) || win == covering)
            return false;
        if (!win.HasInputHandler || win.CameraActive)
            return false;
        // Same-authored-host scope: strict descendant of the covering's host.
        if (!IsAncestorOf(host, win))
            return false;
        // Strictly BEHIND the covering in real draw order: a candidate that
        // paints above the covering would have consumed the press natively,
        // so routing to it is never legitimate (enforced explicitly rather
        // than relying on that practical unreachability).
        if (CompareDrawOrder(covering, win) <= 0)
            return false;
        // Never route into the covering's own subtree; never route to an
        // ancestor of the covering (the native bubble already reaches those —
        // routing them here would duplicate the ancestor fallback).
        if (IsAncestorOf(win, covering))
            return false;
        if (!win.Visible || !win.IsVisibleInTree())
            return false;
        if (!ReachableThroughChain(win, host, global))
            return false;
        if (!win.GetGlobalRect().HasPoint(global))
            return false;
        // A press on the candidate's own resize hit zone is a resize gesture
        // on that window, not a click.
        if (win.IsResizable && win.ResizeEdgeAtGlobal(global) != 0)
            return false;
        return true;
    }

    static bool IsAncestorOf(Node ancestor, Node node)
    {
        for (Node? n = node.GetParent(); n != null; n = n.GetParent())
            if (n == ancestor)
                return true;
        return false;
    }

    /// True when every control between `win` and `host` (both exclusive of
    /// host, inclusive of win) is visible and its global rect contains the
    /// point — the clip-chain approximation that keeps a candidate clipped out
    /// of the press point from being invoked.
    static bool ReachableThroughChain(Node win, Node host, Godot.Vector2 global)
    {
        for (Node? n = win; n != null && n != host; n = n.GetParent())
        {
            if (n is Control c)
            {
                if (!c.Visible || !c.GetGlobalRect().HasPoint(global))
                    return false;
            }
            else if (n is CanvasItem ci && !ci.IsVisibleInTree())
                return false;
        }
        return true;
    }

    /// True when a genuine Stop-filtered control sits between `best` and
    /// `covering` at the press point: inside the same host, actually painted
    /// above `best` and below `covering`, visible, and its rect contains the
    /// point. Nodes on the candidate's or the covering's own branch (the
    /// endpoints themselves, their ancestor/decorative chain, or the
    /// covering's own layers) are never treated as intervening blockers.
    static bool HasInterveningStopBlocker(Node host, Node best, Node covering, Godot.Vector2 global)
    {
        foreach (var c in DescendantControls(host))
        {
            if (c == best || c == covering)
                continue;
            if (IsAncestorOf(c, best) || IsAncestorOf(best, c)
                || IsAncestorOf(c, covering) || IsAncestorOf(covering, c))
                continue;
            if (!c.Visible || c.MouseFilter != Godot.Control.MouseFilterEnum.Stop)
                continue;
            if (!c.GetGlobalRect().HasPoint(global))
                continue;
            // Real draw order strictly between candidate and covering.
            if (CompareDrawOrder(c, best) <= 0 || CompareDrawOrder(covering, c) <= 0)
                continue;
            return true;
        }
        return false;
    }

    static System.Collections.Generic.IEnumerable<Godot.Control> DescendantControls(Node root)
    {
        foreach (Node child in root.GetChildren())
        {
            if (child is Godot.Control c)
                yield return c;
            foreach (var deeper in DescendantControls(child))
                yield return deeper;
        }
    }

    static int TreeDepth(Node n)
    {
        var d = 0;
        while (n != null) { d++; n = n.GetParent(); }
        return d;
    }

    /// Real Godot draw order: returns > 0 when `a` paints above `b`. Walks the
    /// deeper node up to the shallower one's depth, then ascends together;
    /// the first sibling pair under a common parent decides by child index
    /// (later index paints on top), and a node containing the other paints
    /// above it (descendants render over their ancestor). Unlike a plain
    /// depth count, this reflects actual branch/stacking order across sibling
    /// branches of one host.
    static int CompareDrawOrder(Node a, Node b)
    {
        if (a == b)
            return 0;
        var pa = a;
        var pb = b;
        var da = TreeDepth(a);
        var db = TreeDepth(b);
        while (da > db) { pa = pa.GetParent()!; da--; }
        while (db > da) { pb = pb.GetParent()!; db--; }
        while (pa != pb)
        {
            var qa = pa.GetParent();
            var qb = pb.GetParent();
            if (qa == null || qb == null)
                break;
            if (qa == qb)
                return pa.GetIndex() - pb.GetIndex();
            pa = qa;
            pb = qb;
        }
        if (pa == pb)
            return TreeDepth(a) > TreeDepth(b) ? 1 : -1;
        return 0;
    }
}