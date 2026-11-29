using System;
using Godot;

namespace NewGameProject.UI;

/// Copies runtime-only appearance state to a freshly duplicated control without mutating the original.
public interface IControlDuplicateState
{
    void CopyStateTo(Control duplicate);
}

/// Transfers opt-in state across corresponding nodes of a duplicated tree.
public static class ControlDuplicateState
{
    public static void CopyTree(Node original, Node duplicate)
    {
        if (original.GetType() != duplicate.GetType() || original.GetChildCount() != duplicate.GetChildCount())
            throw new InvalidOperationException("Duplicate tree does not match the original tree.");
        if (original is IControlDuplicateState source && duplicate is Control control && duplicate is IControlDuplicateState)
            source.CopyStateTo(control);
        // ScrollContainer recreates its internal bars during Duplicate(), rather
        // than duplicating them as ordinary children. Preserve their draw state.
        if (original is ScrollContainer src && duplicate is ScrollContainer dst)
        {
            CopyBar(src.GetHScrollBar(), dst.GetHScrollBar());
            CopyBar(src.GetVScrollBar(), dst.GetVScrollBar());
        }
        for (int i = 0; i < original.GetChildCount(); i++)
            CopyTree(original.GetChild(i), duplicate.GetChild(i));
    }

    static void CopyBar(ScrollBar source, ScrollBar target)
    {
        target.SelfModulate = source.SelfModulate;
        target.Modulate = source.Modulate;
    }
}
