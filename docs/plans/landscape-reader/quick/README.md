# R5a · Quick adjustments

[Watch the picker walkthrough](quick.mp4) · [Code](code.png) · [Density choices](density.png) · [Explanation](comments.png) · [Columns](columns.png) · [Breaks](breaks.png)

The recording is run `run-287bc1f4d57d32b7` on an iPhone 14 Pro simulator, 852 × 393 pt landscape, iOS 27.0, Expo Go 58.0.7. Production-mode reader-only Metro served the real `/reader` route at 9d939d8e5 plus the changes in this commit. The input was the synthetic Word Ladder II lookup solution. The pairs show Figma on the left and iOS on the right, with one pixel per point. Some Figma nodes cover just the menu or part of it.

The comments menu opens directly from Explanation. In the code view, open Code, pick a setting, then choose its value. The value applies and the glass closes in three taps. The recording changes comment frequency and length independently, chooses 18 pt, changes the column break and count, moves the map, sets four spaces, switches to pseudocode and enables imports. The final Code menu shows the selected values. The demo has no Python imports. A separate route fixture exercises a folded import and reveals the actual line.

The native menu now stacks the longer value under the title. The second level shows the complete descriptions and a single selected value. The size picker uses 44 pt targets to fit all seven sizes at the default system scale. Larger system text can scroll. iOS supplies the native glass, divider and symbols. Titles and secondary lines follow the same wording as the cross-platform menu. The illustrated Full comment setting is selectable. The default stays Brief.

20 reader flows passed. The long-answer cases cover Dark, OLED and Light with a 60-line fixture, enlarged text, every quick setting and the immediate effects on code or controls. The video covers the dark iOS appearance. Type checking and lint passed. The metrics endpoint returned HTTP 400 during report publication.
