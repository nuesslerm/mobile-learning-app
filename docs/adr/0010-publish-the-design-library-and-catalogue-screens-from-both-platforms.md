# Publish the design library from its own file and catalogue the app's screens from both platforms

The **design library** was drawn into the file that also held one feature's redesign, in a personal drafts folder. Nothing could use it from another file, a component set gave no hint which variant was which **skin**, and the app's real screens were not in a design file at all. The library now lives alone in a published **library file**, with a **skin page** per skin and **compare pages**. A second generated file, the **app screens file**, shows each **screen state** of the **screen list** in every skin, once as the phone shows it and once as the browser shows it. The tool that draws both names no vendor: it reaches the design tool through one port, as [ADR 0007](0007-select-ci-work-by-hash-behind-an-engine-port.md) asks of every tool.

The phone and the browser are equal sources. The phone's glass headers, menus and sheets exist only there, and the browser is a design language of its own, so neither stands in for the other.

## Considered options

- One file for everything, which we had and dropped. A file in a drafts folder cannot publish a library, and the owner does not want one file that holds the library, the screens and every exploration.
- The browser as the only source of screens. Its pages can be rebuilt as real layers, but it never shows the phone's native glass.
- Rebuilding phone screens as layers. The simulator reports each element's name, text and box, and no colour, font or radius. A phone frame is therefore the screenshot with a named, invisible layer per element on top.
- Comparing the two platforms by pixels. Fonts and glass differ on purpose, so every screen would be reported. Elements are compared by name instead, and cheap vision models add a judgement that never fails a run.
- Taking the screen list from the crawler's store. It held 5,884 screen identities for 55 routes, because any visible difference made a new one. The **chart** names each state from the source instead.
- Drawing only the default skin's screens. Then nobody could see what a skin does to a real screen, which is the reason for the catalogue.

## Consequences

- The design tool offers no call for publishing. An agent presses the button in a browser of its own, signed in once, whose profile stays outside the repository. Publishing therefore runs on the owner's Mac and never in CI.
- A published change does not reach an instance that already exists in another file. A script re-imports each used component and swaps the instance, and a check reports instances left on an old version.
- A publish has no version number. Its history entry carries the commit it was drawn from, and rolling back means restoring that entry and publishing again.
- A build carries one skin, so a capture run of four skins needs four web exports and four app bundles.
- A phone frame can be read and measured in the design file. It cannot be restyled there.
- A screen state that depends on data needs a **scenario** before it can be captured. States without one are reported, never drawn by hand.
