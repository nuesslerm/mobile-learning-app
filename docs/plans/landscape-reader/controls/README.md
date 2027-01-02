# R2a · Glass controls

[Recording](rail.mp4) · [Read code](read.png) · [Rail](rail.png) · [Add](add.png) · [Open and close sequence](transition.png)

Run `run-876515af3a1faab7` used an iPhone 14 Pro simulator, iOS 27.0, 852 × 393 pt, Expo Go 58.0.7, production-mode reader-only Metro and the real `/reader` route. The code under test was e9cd242c0 with the iOS rail in this commit (Git blob 435dc8f73a1a3005e54168473f1c10184d24cad6). Word Ladder II came from the explicit synthetic demo. The paired stills show Figma on the left and iOS on the right, one pixel per point.

- Start the demo. The base shows the fork button. Select the lookup solution in History. The clock takes its place. Toggle Focus twice and minimize. The new rail has two 46 pt groups at the trailing edge, with 44 pt targets and an 8 pt gap.
- Wait for dimming. The first tap on Add opens the two actions over the map. A tap on the code dismisses the menu without moving the code. The sequence shows the lower group expand, the native blur track the underlying map and the panel contract back into that group.
- Open Code and its indentation picker. Dismiss and return to Explanation. XCTest found the History and Focus controls again. Two additional controlled runs used the parent-link solution. The first probe hit History by using the wrong row. The corrected probe exercised both Focus states.
- The prototype's Read code frame uses a different algorithm. Compare the rail geometry there. Add uses the corresponding one-letter lookup solution. Its Python is generated differently, so the fold and wrap positions differ. The app keeps the map enabled under the glass. SwiftUI computes the highlight and shadow from the backdrop, so its tint changes over text. The Add panel measures 280 × 105 pt including its divider. The illustrated panel is 280 × 104 pt.
- Type checking, reader lint and 17 route flows passed. The separate metrics upload returned HTTP 400. The recordings here are independent of that service. Quick menu descriptions and selection coverage belong to R5a.
