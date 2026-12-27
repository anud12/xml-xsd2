/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const { number, string } = hostApi.runtime
  const stageAction = hostApi.runtime.setAction({
    name: string.of("stageAction"),
    apply: () => {
      hostApi.runtime.log("___From module stageAction fired line___")
    },
  })
  const childAction = hostApi.runtime.setAction({
    name: string.of("childAction"),
    apply: () => {
      hostApi.runtime.log("___From module childAction fired line___")
    },
  })

  // One action per input-aspect window below; each log line names the action
  // so a test can tell which aspect reacted.
  const motionAction = hostApi.runtime.setAction({
    name: string.of("motionAction"),
    apply: () => {
      hostApi.runtime.log("___From module motionAction fired line___")
    },
  })
  const pressAction = hostApi.runtime.setAction({
    name: string.of("pressAction"),
    apply: () => {
      hostApi.runtime.log("___From module pressAction fired line___")
    },
  })
  const keyAction = hostApi.runtime.setAction({
    name: string.of("keyAction"),
    apply: () => {
      hostApi.runtime.log("___From module keyAction fired line___")
    },
  })
  const leftAction = hostApi.runtime.setAction({
    name: string.of("leftAction"),
    apply: () => {
      hostApi.runtime.log("___From module leftAction fired line___")
    },
  })
  const rightAction = hostApi.runtime.setAction({
    name: string.of("rightAction"),
    apply: () => {
      hostApi.runtime.log("___From module rightAction fired line___")
    },
  })
  const ctrlAction = hostApi.runtime.setAction({
    name: string.of("ctrlAction"),
    apply: () => {
      hostApi.runtime.log("___From module ctrlAction fired line___")
    },
  })
  // Legacy-form actions (string / steps-plan handlers): fired on press only.
  const legacyAction = hostApi.runtime.setAction({
    name: string.of("legacyAction"),
    apply: () => {
      hostApi.runtime.log("___From module legacyAction fired line___")
    },
  })
  const planAction = hostApi.runtime.setAction({
    name: string.of("planAction"),
    apply: () => {
      hostApi.runtime.log("___From module planAction fired line___")
    },
  })
  const guardPressAction = hostApi.runtime.setAction({
    name: string.of("guardPressAction"),
    apply: () => {
      hostApi.runtime.log("___From module guardPressAction fired line___")
    },
  })
  const guardMotionAction = hostApi.runtime.setAction({
    name: string.of("guardMotionAction"),
    apply: () => {
      hostApi.runtime.log("___From module guardMotionAction fired line___")
    },
  })
  // Motion-propagation pair: the host is a JS-handler window, the nested
  // child a legacy string-form division. Legacy motion is not consumed, so
  // it must reach the host's handler (pinned by the Stage_0 propagation
  // test).
  const motionHostAction = hostApi.runtime.setAction({
    name: string.of("motionHostAction"),
    apply: () => {
      hostApi.runtime.log("___From module motionHostAction fired line___")
    },
  })
  const motionLegacyChildAction = hostApi.runtime.setAction({
    name: string.of("motionLegacyChildAction"),
    apply: () => {
      hostApi.runtime.log("___From module motionLegacyChildAction fired line___")
    },
  })

  hostApi.ui.window(
    "parent",
    {
      panel: {
        width: hostApi.runtime.number.of(100),
        height: hostApi.runtime.number.of(100),
        onInputWhileHovered: (ctx) => {
          ctx.onInput([(i) => i.type.isMouseButton().pressed]).execute(() => {
            ctx.emitAction(stageAction)
          })
        },
      },
    },
    [
      hostApi.ui.window(
        "child",
        {
          panel: {
            width: hostApi.runtime.number.of(10),
            height: hostApi.runtime.number.of(10),
            x: hostApi.runtime.number.of(10),
            y: hostApi.runtime.number.of(10),
            onInputWhileHovered: (ctx) => {
              ctx.onInput([(i) => i.type.isMouseButton().pressed]).execute(() => {
                ctx.emitAction(childAction)
              })
            },
          },
        },
        [],
      ),
      hostApi.ui.window(
        "keypad",
        {
          panel: {
            width: hostApi.runtime.number.of(40),
            height: hostApi.runtime.number.of(40),
            x: hostApi.runtime.number.of(50),
            y: hostApi.runtime.number.of(50),
            // Any input while hovered reaches this handler: keys, other mouse
            // buttons, and motion — the declarative combination simply omits
            // the predicates, so every input event reacts.
            onInputWhileHovered: (ctx) => {
              ctx.onInput([]).execute(() => {
                ctx.emitAction(stageAction)
              })
            },
          },
        },
        [],
      ),
      // Bare kind view as a predicate: the kind-match condition itself gates
      // the reaction — motion fires, a press does not.
      hostApi.ui.window(
        "motionWin",
        {
          panel: {
            width: hostApi.runtime.number.of(10),
            height: hostApi.runtime.number.of(10),
            x: number.of(30),
            y: number.of(10),
            onInputWhileHovered: (ctx) => {
              ctx.onInput([(i) => i.type.isMouseMotion()]).execute(() => {
                ctx.emitAction(motionAction)
              })
            },
          },
        },
        [],
      ),
      // Conjoined pressed condition: the press of a click reacts, the release
      // of the same click does not (it fails the `pressed` conjunct).
      hostApi.ui.window(
        "pressWin",
        {
          panel: {
            width: hostApi.runtime.number.of(10),
            height: hostApi.runtime.number.of(10),
            x: number.of(10),
            y: number.of(30),
            onInputWhileHovered: (ctx) => {
              ctx.onInput([(i) => i.type.isMouseButton().pressed]).execute(() => {
                ctx.emitAction(pressAction)
              })
            },
          },
        },
        [],
      ),
      // Key-view assertion: only the key named in the comparison fires. The
      // surface's string fields are rich StringReadOnlyExpressions
      // (globalThis.host.string.of), so the comparison uses the assertion
      // directly — isContainingExactly matches the key name.
      hostApi.ui.window(
        "keyWin",
        {
          panel: {
            width: hostApi.runtime.number.of(10),
            height: hostApi.runtime.number.of(10),
            x: number.of(30),
            y: number.of(30),
            onInputWhileHovered: (ctx) => {
              ctx.onInput([(i) => i.type.isKey().key.isContainingExactly(string.of("A"))]).execute(() => {
                ctx.emitAction(keyAction)
              })
            },
          },
        },
        [],
      ),
      // Button identity: the `button` field discriminates left from right;
      // each branch gates its own action. (The button field is a rich
      // StringReadOnlyExpression too, so isContainingExactly matches the
      // button name.)
      hostApi.ui.window(
        "buttonWin",
        {
          panel: {
            width: hostApi.runtime.number.of(10),
            height: hostApi.runtime.number.of(10),
            x: number.of(10),
            y: number.of(50),
            onInputWhileHovered: (ctx) => {
              ctx.onInput([
                (i) => i.type.isMouseButton(),
                (i) => i.type.isMouseButton().button.isContainingExactly(string.of("left")),
              ]).execute(() => {
                ctx.emitAction(leftAction)
              })
              ctx.onInput([
                (i) => i.type.isMouseButton(),
                (i) => i.type.isMouseButton().button.isContainingExactly(string.of("right")),
              ]).execute(() => {
                ctx.emitAction(rightAction)
              })
            },
          },
        },
        [],
      ),
      // Modifier condition: the ctrl modifier rides the event descriptor and
      // gates the reaction as a second predicate.
      hostApi.ui.window(
        "ctrlWin",
        {
          panel: {
            width: hostApi.runtime.number.of(10),
            height: hostApi.runtime.number.of(10),
            x: number.of(30),
            y: number.of(50),
            onInputWhileHovered: (ctx) => {
              ctx.onInput([
                (i) => i.type.isMouseButton().pressed,
                (i) => i.ctrlPressed,
              ]).execute(() => {
                ctx.emitAction(ctrlAction)
              })
            },
          },
        },
        [],
      ),
      // Guard branching: the handler body narrows by kind directly on the
      // surface guards instead of using the declarative combination.
      hostApi.ui.window(
        "guardWin",
        {
          panel: {
            width: hostApi.runtime.number.of(10),
            height: hostApi.runtime.number.of(10),
            x: number.of(50),
            y: number.of(10),
            onInputWhileHovered: (ctx) => {
              if (ctx.input.isMousePress()) {
                ctx.emitAction(guardPressAction)
              }
              else if (ctx.input.isMouseMotion()) {
                ctx.emitAction(guardMotionAction)
              }
            },
          },
        },
        [],
      ),
      // Legacy string form: the pre-rename onClick shape (a bare action
      // name). Press-only — the release of the same click and any motion
      // must not re-fire it (pinned by the Stage_0 legacy-form test).
      hostApi.ui.window(
        "legacyWin",
        {
          panel: {
            width: hostApi.runtime.number.of(10),
            height: hostApi.runtime.number.of(10),
            x: number.of(60),
            y: number.of(10),
            onInputWhileHovered: "legacyAction",
          },
        },
        [],
      ),
      // Legacy steps plan: the same press-only gate as the string form.
      hostApi.ui.window(
        "planWin",
        {
          panel: {
            width: hostApi.runtime.number.of(10),
            height: hostApi.runtime.number.of(10),
            x: number.of(60),
            y: number.of(30),
            onInputWhileHovered: {
              steps: [{ action: "planAction" }],
            },
          },
        },
        [],
      ),
      // Motion-propagation pair: a JS-handler host containing a nested
      // legacy string-form division (a Pass-filter panel). The legacy form
      // never marks motion handled, so motion over the division bubbles up
      // to the host's handler (pinned by the Stage_0 propagation test).
      hostApi.ui.window(
        "motionHost",
        {
          panel: {
            width: hostApi.runtime.number.of(24),
            height: hostApi.runtime.number.of(24),
            x: number.of(70),
            y: number.of(10),
            onInputWhileHovered: (ctx) => {
              ctx.onInput([(i) => i.type.isMouseMotion()]).execute(() => {
                ctx.emitAction(motionHostAction)
              })
            },
          },
        },
        [
          hostApi.ui.panel(
            "motionLegacyChild",
            {
              panel: {
                width: hostApi.runtime.number.of(16),
                height: hostApi.runtime.number.of(16),
                x: number.of(2),
                y: number.of(2),
                onInputWhileHovered: "motionLegacyChildAction",
              },
            },
            [],
          ),
        ],
      ),
    ],
  )
}
