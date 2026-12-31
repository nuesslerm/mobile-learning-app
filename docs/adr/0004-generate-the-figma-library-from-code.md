# Generate the Figma library from code

Designing is easier in Figma than in code, so making Figma the source of the **design system** was the tempting choice. Code stays the only source instead: the **design library** is generated from the **showcase**, one component per item with a variant per **skin** and **showcase state**, and nobody edits it by hand. Four skins fulfil one contract in code already, and a hand-kept Figma copy of all four would drift with every commit.

Ideation still happens in Figma, in the **exploration area**, which uses only library components and token-bound layout frames. An approved exploration becomes an issue that links its frame. The code changes, then the library is regenerated. Nothing flows from Figma to code automatically.

## Considered options

- Figma as the source, with code generated from it. No tool we found produces our skin contract from Figma, and Figma's own variable sync from CI needs an Enterprise plan.
- A third-party generator (story.to.design, Anima, `tofig`). They need Storybook or a hosted service, or emit plain layers without components and variants.
- The connector's `html_to_figma`. It emits plain layers only, and two capture paths are harder to tune than one.

## Consequences

- A component reaches Figma only through a showcase item. A check lists contract members that have none.
- The generator has two halves with a JSON layer tree between them: a page-side walker and a Figma-side script that builds component sets and binds variables. The repo stores a fingerprint of each tree. CI reports stale fingerprints and an agent session regenerates those components on demand. CI cannot write to Figma, and there is no schedule.
- Skins switch in Figma through a `Skin` variant bound to a variable mode, so every skin's variant of a component must expose the same properties.
