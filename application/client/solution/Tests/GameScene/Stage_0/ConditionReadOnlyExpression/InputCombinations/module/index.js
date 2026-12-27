/** @type {ModuleEntrypoint} */
export default (hostApi) => {
  const { number, string } = hostApi.runtime

  // One action per combination window; each log line names the combination
  // that let the reaction through.
  const andAction = hostApi.runtime.setAction({
    name: string.of("andAction"),
    apply: () => {
      hostApi.runtime.log("___From module andAction fired line___")
    },
  })
  const orAction = hostApi.runtime.setAction({
    name: string.of("orAction"),
    apply: () => {
      hostApi.runtime.log("___From module orAction fired line___")
    },
  })
  const notAction = hostApi.runtime.setAction({
    name: string.of("notAction"),
    apply: () => {
      hostApi.runtime.log("___From module notAction fired line___")
    },
  })
  const nestAction = hostApi.runtime.setAction({
    name: string.of("nestAction"),
    apply: () => {
      hostApi.runtime.log("___From module nestAction fired line___")
    },
  })
  const filtersAction = hostApi.runtime.setAction({
    name: string.of("filtersAction"),
    apply: () => {
      hostApi.runtime.log("___From module filtersAction fired line___")
    },
  })
  const filtersPairAction = hostApi.runtime.setAction({
    name: string.of("filtersPairAction"),
    apply: () => {
      hostApi.runtime.log("___From module filtersPairAction fired line___")
    },
  })
  const emptyOrAction = hostApi.runtime.setAction({
    name: string.of("emptyOrAction"),
    apply: () => {
      hostApi.runtime.log("___From module emptyOrAction fired line___")
    },
  })
  const emptyAndAction = hostApi.runtime.setAction({
    name: string.of("emptyAndAction"),
    apply: () => {
      hostApi.runtime.log("___From module emptyAndAction fired line___")
    },
  })
  const emptyFiltersAction = hostApi.runtime.setAction({
    name: string.of("emptyFiltersAction"),
    apply: () => {
      hostApi.runtime.log("___From module emptyFiltersAction fired line___")
    },
  })
  const notCompoundAction = hostApi.runtime.setAction({
    name: string.of("notCompoundAction"),
    apply: () => {
      hostApi.runtime.log("___From module notCompoundAction fired line___")
    },
  })
  const deepNestAction = hostApi.runtime.setAction({
    name: string.of("deepNestAction"),
    apply: () => {
      hostApi.runtime.log("___From module deepNestAction fired line___")
    },
  })

  // AND: every branch must hold — the kind match AND the conjoined pressed
  // condition; the release of a click fails the second branch. (Each branch
  // is a {filters: [...]} leaf: the type admits only combinations inside
  // and/or/not, and a filters leaf is the predicate-array form.)
  hostApi.ui.window(
    "andWin",
    {
      panel: {
        width: hostApi.runtime.number.of(40),
        height: hostApi.runtime.number.of(40),
        x: number.of(0),
        y: number.of(0),
        onInputWhileHovered: (ctx) => {
          ctx.onInput({
            and: [
              { filters: [(i) => i.type.isMouseButton()] },
              { filters: [(i) => i.type.isMouseButton().pressed] },
            ],
          }).execute(() => {
            ctx.emitAction(andAction)
          })
        },
      },
    },
    [],
  )

  // OR: the first matching branch lets the reaction through — a plain press
  // or a ctrl-modified click; a plain release matches neither.
  hostApi.ui.window(
    "orWin",
    {
      panel: {
        width: hostApi.runtime.number.of(40),
        height: hostApi.runtime.number.of(40),
        x: number.of(60),
        y: number.of(0),
        onInputWhileHovered: (ctx) => {
          ctx.onInput({
            or: [
              { filters: [(i) => i.type.isMouseButton().pressed] },
              { filters: [(i) => i.ctrlPressed] },
            ],
          }).execute(() => {
            ctx.emitAction(orAction)
          })
        },
      },
    },
    [],
  )

  // NOT: everything except the negated kind reacts — motion is excluded.
  hostApi.ui.window(
    "notWin",
    {
      panel: {
        width: hostApi.runtime.number.of(40),
        height: hostApi.runtime.number.of(40),
        x: number.of(0),
        y: number.of(60),
        onInputWhileHovered: (ctx) => {
          ctx.onInput({
            not: [{ filters: [(i) => i.type.isMouseMotion()] }],
          }).execute(() => {
            ctx.emitAction(notAction)
          })
        },
      },
    },
    [],
  )

  // Recursion: and over a nested not combination — a button event of either
  // state reacts (the nested not admits everything but motion, the and
  // requires the button kind); motion never reacts.
  hostApi.ui.window(
    "nestWin",
    {
      panel: {
        width: hostApi.runtime.number.of(40),
        height: hostApi.runtime.number.of(40),
        x: number.of(60),
        y: number.of(60),
        onInputWhileHovered: (ctx) => {
          ctx.onInput({
            and: [
              { filters: [(i) => i.type.isMouseButton()] },
              { not: [{ filters: [(i) => i.type.isMouseMotion()] }] },
            ],
          }).execute(() => {
            ctx.emitAction(nestAction)
          })
        },
      },
    },
    [],
  )

  // Filters object: the top-level {filters: [...]} form is the predicate
  // array wrapped in an object — a press passes, the release fails.
  hostApi.ui.window(
    "filtersWin",
    {
      panel: {
        width: hostApi.runtime.number.of(40),
        height: hostApi.runtime.number.of(40),
        x: number.of(0),
        y: number.of(120),
        onInputWhileHovered: (ctx) => {
          ctx.onInput({
            filters: [(i) => i.type.isMouseButton().pressed],
          }).execute(() => {
            ctx.emitAction(filtersAction)
          })
        },
      },
    },
    [],
  )

  // Filters with two predicates: every predicate in the leaf must hold —
  // the kind match AND the ctrl condition; a plain press fails the second.
  hostApi.ui.window(
    "filtersPairWin",
    {
      panel: {
        width: hostApi.runtime.number.of(40),
        height: hostApi.runtime.number.of(40),
        x: number.of(60),
        y: number.of(120),
        onInputWhileHovered: (ctx) => {
          ctx.onInput({
            filters: [
              (i) => i.type.isMouseButton(),
              (i) => i.ctrlPressed,
            ],
          }).execute(() => {
            ctx.emitAction(filtersPairAction)
          })
        },
      },
    },
    [],
  )

  // Empty {or: []}: no branch can fail — every input kind reacts.
  hostApi.ui.window(
    "emptyOrWin",
    {
      panel: {
        width: hostApi.runtime.number.of(40),
        height: hostApi.runtime.number.of(40),
        x: number.of(0),
        y: number.of(180),
        onInputWhileHovered: (ctx) => {
          ctx.onInput({ or: [] }).execute(() => {
            ctx.emitAction(emptyOrAction)
          })
        },
      },
    },
    [],
  )

  // Empty {and: []}: no branch can fail — every input kind reacts.
  hostApi.ui.window(
    "emptyAndWin",
    {
      panel: {
        width: hostApi.runtime.number.of(40),
        height: hostApi.runtime.number.of(40),
        x: number.of(60),
        y: number.of(180),
        onInputWhileHovered: (ctx) => {
          ctx.onInput({ and: [] }).execute(() => {
            ctx.emitAction(emptyAndAction)
          })
        },
      },
    },
    [],
  )

  // Empty {filters: []}: no predicate can fail — every input kind reacts.
  hostApi.ui.window(
    "emptyFiltersWin",
    {
      panel: {
        width: hostApi.runtime.number.of(40),
        height: hostApi.runtime.number.of(40),
        x: number.of(120),
        y: number.of(180),
        onInputWhileHovered: (ctx) => {
          ctx.onInput({ filters: [] }).execute(() => {
            ctx.emitAction(emptyFiltersAction)
          })
        },
      },
    },
    [],
  )

  // Not over a compound branch: the negation applies to the whole nested
  // or — motion or key makes the or true and the not false.
  hostApi.ui.window(
    "notCompoundWin",
    {
      panel: {
        width: hostApi.runtime.number.of(40),
        height: hostApi.runtime.number.of(40),
        x: number.of(0),
        y: number.of(240),
        onInputWhileHovered: (ctx) => {
          ctx.onInput({
            not: [
              { or: [
                { filters: [(i) => i.type.isMouseMotion()] },
                { filters: [(i) => i.type.isKey()] },
              ] },
            ],
          }).execute(() => {
            ctx.emitAction(notCompoundAction)
          })
        },
      },
    },
    [],
  )

  // Deep mixed nesting (or over and over not over filters): a press passes
  // the and-branch (not-motion + isButton), a key passes the or's second
  // branch, and motion fails both (not-motion kills the and-branch).
  hostApi.ui.window(
    "deepNestWin",
    {
      panel: {
        width: hostApi.runtime.number.of(40),
        height: hostApi.runtime.number.of(40),
        x: number.of(60),
        y: number.of(240),
        onInputWhileHovered: (ctx) => {
          ctx.onInput({
            or: [
              {
                and: [
                  { not: [{ filters: [(i) => i.type.isMouseMotion()] }] },
                  { filters: [(i) => i.type.isMouseButton()] },
                ],
              },
              { filters: [(i) => i.type.isKey()] },
            ],
          }).execute(() => {
            ctx.emitAction(deepNestAction)
          })
        },
      },
    },
    [],
  )
}