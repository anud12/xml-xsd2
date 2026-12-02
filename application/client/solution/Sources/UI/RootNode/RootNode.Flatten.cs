using Godot;
using NewGameProject.UI;
using System.Text.Json;

namespace GdUnit4.Examples.Basics.Setup.Sources.UI;

/// Text flattening: a window whose only content is a single text/field child
/// renders that text directly as a "text" Label on the window itself (the
/// child node is folded away), matching the legacy panel content semantics.
public partial class RootNode
{
    void FlattenTextChildren(List<UiNodeData> nodes, Dictionary<string, UiNodeData> byId)
    {
        foreach (var node in nodes)
        {
            if (IsProtected(node.Id)) continue;
            if (node.Kind != UiNodeKind.Window && node.Kind != UiNodeKind.Division) continue;
            if (node.Children.Count != 1) continue;
            if (!byId.TryGetValue(node.Children[0], out var childNode)) continue;
            if (childNode.Kind != UiNodeKind.Text && childNode.Kind != UiNodeKind.Field) continue;
            if (!_windows.TryGetValue(node.Id, out var win)) continue;
            if (!byId.TryGetValue(childNode.Id, out _)) continue;

            // A folded field is re-materialized in Pass 1 every frame and would
            // persist as a duplicate "text" label showing stale value over the
            // host's live label; free it each frame so only the host label
            // remains. Text children are static (their re-materialized window
            // renders identically to the host label) and keep the legacy
            // frame-1-only free below.
            if (childNode.Kind == UiNodeKind.Field
                && _windows.TryGetValue(childNode.Id, out var fieldWin))
            {
                fieldWin.QueueFree();
                _windows.Remove(childNode.Id);
                _hoverStates.Remove(fieldWin);
            }

            var label = win.GetNodeOrNull<Label>("text");
            if (label == null)
            {
                if (_windows.TryGetValue(childNode.Id, out var childWin))
                {
                    childWin.QueueFree();
                    _windows.Remove(childNode.Id);
                    _hoverStates.Remove(childWin);
                }
                _flattenedFields.Remove(childNode.Id);
                label = new Label
                {
                    Name = "text",
                    HorizontalAlignment = HorizontalAlignment.Center,
                    VerticalAlignment = VerticalAlignment.Center
                };
                label.SetAnchorsPreset(LayoutPreset.FullRect);
                ApplyLabelAlignment(label, ParseOptions(node), ParseOptions(childNode));
                label.Text = childNode.Value;
                ((Node?)win.CameraContent ?? win).AddChild(label);
                if (childNode.Font != null)
                    win.ApplyFont(label, childNode.Font);
                _flattenedFontSig[childNode.Id] = FontKey(childNode);
                _flattened.Add(childNode.Id);
                if (childNode.Kind == UiNodeKind.Field)
                    _flattenedFields[childNode.Id] = (win, childNode.Id);
            }
        }
    }

    /// Re-resolves the value of every flattened field node from the current
    /// entity store and pushes it into the host window's "text" Label, so
    /// entity value changes surface live (the id-keyed delta alone only
    /// re-applies node state, not the folded-away label).
    void RefreshFlattenedFieldValues(Dictionary<string, UiNodeData> byId)
    {
        foreach (var kv in _flattenedFields)
        {
            var (host, childId) = kv.Value;
            if (host == null || host.IsQueuedForDeletion())
            {
                _flattenedFields.Remove(kv.Key);
                _flattenedFontSig.Remove(kv.Key);
                continue;
            }
            if (!byId.TryGetValue(childId, out var childNode)) continue;
            var label = host.GetNodeOrNull<Label>("text");
            if (label == null) continue;
            if (label.Text != childNode.Value)
                label.Text = childNode.Value;
            // A font change (size/color/style) arrives as an update op for the
            // field; re-apply it to the host label only when it changed.
            var sig = FontKey(childNode);
            if (!_flattenedFontSig.TryGetValue(childId, out var prevSig) || prevSig != sig)
            {
                if (childNode.Font != null)
                    host.ApplyFont(label, childNode.Font);
                _flattenedFontSig[childId] = sig;
            }
        }
    }

    /// A comparable signature of a node's font config (empty when none).
    static string FontKey(UiNodeData n)
    {
        var f = n.Font;
        return f == null
            ? ""
            : $"{f.File}\u0001{f.Size:0.0####}\u0001{f.Color:X8}\u0001{f.Style:X8}";
    }

    static JsonElement ParseOptions(UiNodeData node)
    {
        // Clone detaches the element from the (unreferenced) JsonDocument,
        // whose finalizer would otherwise invalidate the pooled backing
        // memory under GC pressure.
        if (string.IsNullOrEmpty(node.OptionsJson)) return default;
        try
        {
            return JsonDocument.Parse(node.OptionsJson).RootElement.Clone();
        }
        catch
        {
            return JsonDocument.Parse("{}").RootElement.Clone();
        }
    }

    /// Applies a legacy 9-point align ("top", "center-left", ...) from the
    /// host or child node options to the flattened content label.
    static void ApplyLabelAlignment(Label label, JsonElement hostOpts, JsonElement childOpts)
    {
        string? align = null;
        foreach (var opts in new[] { hostOpts, childOpts })
        {
            if (opts.ValueKind == JsonValueKind.Object
                && opts.TryGetProperty("align", out var a)
                && a.ValueKind == JsonValueKind.String)
            {
                align = a.GetString();
                break;
            }
        }
        if (string.IsNullOrEmpty(align)) return;
        label.HorizontalAlignment = align switch
        {
            "top-left" or "center-left" or "bottom-left" => HorizontalAlignment.Left,
            "top-right" or "center-right" or "bottom-right" => HorizontalAlignment.Right,
            _ => HorizontalAlignment.Center
        };
        label.VerticalAlignment = align switch
        {
            "top" or "top-left" or "top-right" => VerticalAlignment.Top,
            "bottom" or "bottom-left" or "bottom-right" => VerticalAlignment.Bottom,
            _ => VerticalAlignment.Center
        };
    }
}
