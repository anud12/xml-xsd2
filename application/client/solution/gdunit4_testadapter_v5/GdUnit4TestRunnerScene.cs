// Copyright (c) 2025 Mike Schulze
// MIT License - See LICENSE file in the repository root for full license text

// ReSharper disable once CheckNamespace
namespace GdUnit4.TestRunner;

using Core.Runners;

/// <summary>
///     The GdUnit4Net test runner scene.
/// </summary>
public partial class GdUnit4TestRunnerScene : GdUnit4TestRunnerSceneCore
{
    /// <summary>
    /// Covergate hook: attaches the env-gated coverlet hits flusher when
    /// COVERGATE_CSHARP_OUT is set (see Sources/Covergate/CovergateBootstrap.cs).
    /// No-op on normal runs.
    /// </summary>
    public override void _Initialize() {
        NewGameProject.Covergate.CovergateBootstrap.Attach();
        base._Initialize();
    }
}
