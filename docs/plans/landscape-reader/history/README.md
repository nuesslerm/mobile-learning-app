# R4 · History, forks and source excerpts

[Questions, sources and problem preview](history.mp4) · [Out-of-order reading and nested branches](forks.mp4)

[First choice](history.png) · [Current question](nested.png) · [Inactive problem](preview.png) · [First branch](tree.png) · [Nested branch](child.png) · [Source excerpts](evidence.png)

The recordings use the iPhone 14 Pro simulator (05396DAA-D1B0-4E52-A592-E90667D4EBF6), 852 × 393 pt landscape, iOS 27.0, Expo Go 58.0.7 and the production-mode reader-only Metro build. They show the real `/reader` route with synthetic Word Ladder II and Two Sum examples on 09a52a2a2 with the source cards in this commit. The Two Sum excerpt was expanded after recording to avoid repeating the card title. The clips show its solution and History entry. The left panels of the pairs are Figma at the same point scale. History keeps the close target clear of long questions, uses a Follow-up label for a branch and shows only problems that have actually been opened. Sources uses Add context in the header and the actual evidence for that answer.

- Run `run-b902ffe2260be29c` starts with two alternatives at 1/1. It asks for a count, reads it, then asks for one path. All three source excerpts are visible in reverse order. Scrolling clears the close control. Returning keeps the code in place. Opening Two Sum collapses Word Ladder. Previewing it leaves Two Sum selected. Selecting the header resumes the original at 3/3. Focus survives Previous and Next. New question creates a branch and a single unread answer opens directly.
- Run `run-f0d2862eb885c364` leaves question one visible through two arrivals, opens the last answer ahead of the second, then returns to the unread answer. A question on a fork creates another nested path. The minimised reader shows its unread count on the question mark. The expanded reader puts it on History.

Local reports were generated. The separate metrics sink returned HTTP 400. These are demo runs. Live RCA persistence and the ordinary chat comparison require separate evidence.
