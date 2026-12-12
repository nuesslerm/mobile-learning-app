import { fail, withServedApp } from './lib/servedApp.mts';

await withServedApp(
  { port: 8226, name: 'tamil-verify', path: 'tamil/alphabet' },
  async ({ container, name, evalInApp, tapInApp, goto }) => {
    const list = await evalInApp(`(() => {
      const q = (id) => appDoc.querySelector('[data-testid="' + id + '"]');
      const rows = [...appDoc.querySelectorAll('[data-testid="TamilLessonRow"]')];
      const titles = [...appDoc.querySelectorAll('[data-testid="TamilLessonRowTitle"]')].map((e) => e.textContent);
      const sections = [...appDoc.querySelectorAll('[data-testid="TamilCourseSectionTitle"]')];
      const hero = q('TamilCourseHeroTitle');
      const heroBox = hero ? hero.getBoundingClientRect() : null;
      const banner = q('TamilCourseHero');
      const fill = q('TamilCourseOverallBarFill');
      const opaque = (v) => !!v && v !== 'rgba(0, 0, 0, 0)' && v !== 'transparent';
      return {
        hero: hero ? hero.textContent : null,
        heroPainted: !!heroBox && heroBox.width > 0,
        // The hero title is white, so an unresolved banner token is white on
        // white -- invisible, and indistinguishable from a render failure.
        heroBg: banner ? getComputedStyle(banner).backgroundColor : null,
        heroBgOpaque: banner ? opaque(getComputedStyle(banner).backgroundColor) : false,
        heroCount: q('TamilCourseHeroCountText') ? q('TamilCourseHeroCountText').textContent : null,
        overallBar: !!q('TamilCourseOverallBar'),
        // Nothing practised yet, so the fill must be zero-width. Tamagui drops
        // a percentage width of 0, which renders an empty bar as a full one.
        overallFillWidth: fill ? getComputedStyle(fill).width : null,
        rowCount: rows.length,
        sectionCount: sections.length,
        firstTitle: titles[0] ?? null,
      };
    })()`);

    if (!list?.hero || !list.heroPainted) {
      fail(`the course hero did not render: ${JSON.stringify(list)}`);
      return;
    }
    // Six base lessons plus one per consonant. A hero over zero rows is the
    // shape a broken catalogue import takes, and it reads as a styling bug.
    if (list.rowCount !== 24) {
      fail(`expected 24 lesson rows, got ${list.rowCount}: ${JSON.stringify(list)}`);
      return;
    }
    if (list.sectionCount !== 4) {
      fail(`expected 4 lesson sections, got ${list.sectionCount}: ${JSON.stringify(list)}`);
      return;
    }
    if (!list.overallBar) {
      fail(`the course progress bar is missing: ${JSON.stringify(list)}`);
      return;
    }
    if (!list.heroBgOpaque) {
      fail(`the hero banner has no background: ${JSON.stringify(list)}`);
      return;
    }
    if (list.overallFillWidth !== '0px') {
      fail(`an unpractised course reported progress: ${JSON.stringify(list)}`);
      return;
    }
    const listShot = await container.screenshot({ name });
    console.log(
      `ok: course list — ${list.rowCount} lessons in ${list.sectionCount} sections, hero "${list.hero}" on ${list.heroBg} (${listShot?.path ?? 'no shot'})`
    );

    await tapInApp('[data-testid="TamilLessonRow"]');

    const bigPad = () => evalInApp(`(() => {
      const q = (id) => appDoc.querySelector('[data-testid="' + id + '"]');
      const surface = appDoc.querySelector('[data-testid="TamilWriteCanvasSurface"]');
      const box = surface ? surface.getBoundingClientRect() : null;
      const screen = q('TamilWriteScreen');
      const screenBox = screen ? screen.getBoundingClientRect() : null;
      const check = q('TamilWriteDone');
      const checkBox = check ? check.getBoundingClientRect() : null;
      const glyph = q('TamilWriteCanvasGuideGlyph');
      const glyphBox = glyph ? glyph.getBoundingClientRect() : null;
      return {
        padHeight: box ? Math.round(box.height) : 0,
        padWidth: box ? Math.round(box.width) : 0,
        // The template is the font glyph, not a traced outline: crisp, and
        // sized to the pad.
        vectorTemplate: !!glyph,
        rasterOutline: !!q('TamilWriteCanvasOutline'),
        templateHeight: glyphBox ? Math.round(glyphBox.height) : 0,
        // A word wider than the pad is clipped by it, and a person cannot copy what it hides.
        templateInside: !!glyphBox && !!box && glyphBox.left >= box.left && glyphBox.right <= box.right,
        templateWidth: glyphBox ? Math.round(glyphBox.width) : 0,
        // Everything on one screen: the check button's bottom edge is inside
        // the screen box, and nothing scrolls.
        checkBottom: checkBox ? Math.round(checkBox.bottom) : null,
        screenBottom: screenBox ? Math.round(screenBox.bottom) : null,
        overflow: screen ? screen.scrollHeight - screen.clientHeight : null,
        // expo-router's own bar shows the route file name when a screen is
        // not registered with headerShown:false.
        strayRouteHeader: appDoc.body.textContent.includes('tamil/write/['),
        headerTitle: q('TamilWriteHeaderTitle') ? q('TamilWriteHeaderTitle').textContent : null,
        hint: q('TamilWriteHint') ? q('TamilWriteHint').textContent : null,
        inkCount: surface ? Number(surface.getAttribute('data-ink-count') ?? 0) : 0,
      };
    })()`);

    async function waitFor(read, ready, description) {
      for (let attempt = 0; attempt < 40; attempt++) {
        const state = await read();
        if (ready(state)) return state;
        await new Promise((resolve) => setTimeout(resolve, 100));
      }
      throw new Error(description);
    }

    const before = await waitFor(bigPad, (pad) => pad.padHeight > 0 && pad.vectorTemplate, 'The alphabet lesson did not open the full-size pad');
    if (before.strayRouteHeader) {
      fail(`expo-router drew its own header above the screen's: ${JSON.stringify(before)}`);
      return;
    }
    if (!before.headerTitle?.includes('அ')) {
      fail(`the screen header does not name the letter: ${JSON.stringify(before)}`);
      return;
    }
    if (before.padHeight < 260) {
      fail(`the writing pad is only ${before.padHeight}px tall: ${JSON.stringify(before)}`);
      return;
    }
    if (!before.vectorTemplate || before.rasterOutline) {
      fail(`the template is not the crisp font glyph: ${JSON.stringify(before)}`);
      return;
    }
    if (before.templateHeight < before.padHeight * 0.5) {
      fail(`the template is small on the pad (${before.templateHeight}px of ${before.padHeight}px): ${JSON.stringify(before)}`);
      return;
    }
    if (before.overflow !== 0 || before.checkBottom > before.screenBottom) {
      fail(`the write screen does not fit on one screen: ${JSON.stringify(before)}`);
      return;
    }

    // Two strokes, wherever the hand likes -- no start dot, nothing refused.
    for (const points of [
      [
        { x: 0.15, y: 0.2 },
        { x: 0.5, y: 0.35 },
        { x: 0.35, y: 0.6 },
        { x: 0.7, y: 0.75 },
      ],
      [
        { x: 0.85, y: 0.15 },
        { x: 0.85, y: 0.8 },
      ],
    ]) {
      await container.stroke({
        name,
        ref: '[data-testid="TamilWriteCanvasSurface"]',
        points,
        samplesPerSegment: 8,
        stepDelayMs: 8,
      });
      await new Promise((r) => setTimeout(r, 300));
    }

    const written = await bigPad();
    if (written.inkCount !== 2) {
      fail(`the big pad kept ${written.inkCount} of 2 strokes: ${JSON.stringify(written)}`);
      return;
    }
    if (!written.hint?.includes('2 strokes')) {
      fail(`the pad did not count the strokes: ${JSON.stringify(written)}`);
      return;
    }
    const writeShot = await container.screenshot({ name });
    console.log(
      `ok: write large — ${before.padWidth}x${before.padHeight} pad, ` +
        `template ${before.templateHeight}px, fits on screen (overflow ${before.overflow}), ` +
        `2 strokes anywhere on it (${writeShot?.path ?? 'no shot'})`
    );

    // The ink is in the pad's pixels and the template is sized to the pad, so a
    // verdict that shrinks the pad leaves the writing off its template (G2).
    // A local self-check should leave that layout stable.
    await container.tap({ name, ref: '[data-testid="TamilWriteDone"]' });
    let verdict = null;
    for (let i = 0; i < 60 && !verdict; i += 1) {
      await new Promise((r) => setTimeout(r, 500));
      verdict = await evalInApp(`(() => {
        const badge = appDoc.querySelector('[data-testid="TamilWriteVerdict"]');
        return badge ? badge.textContent : null;
      })()`);
    }
    if (verdict !== 'Practice complete') {
      fail('Local self-check showed no completion');
      return;
    }
    const checked = await bigPad();
    if (checked.padHeight !== written.padHeight) {
      fail(
        `the verdict resized the pad from ${written.padHeight}px to ${checked.padHeight}px, ` +
          `so the ink no longer lies on the template: ${JSON.stringify(checked)}`
      );
      return;
    }
    console.log(`ok: the pad keeps its ${checked.padHeight}px when the verdict (${verdict}) shows`);

    // Tracks: the list, a track's tiles, and a word on the pad.
    await goto('tamil/tracks');
    await new Promise((r) => setTimeout(r, 900));
    const tracks = await evalInApp(`(() => {
      const rows = [...appDoc.querySelectorAll('[data-testid="TamilTrackRowTitle"]')].map((e) => e.textContent);
      const sections = [...appDoc.querySelectorAll('[data-testid="TamilTracksSectionTitle"]')].map((e) => e.textContent);
      return { rows, sections, stray: appDoc.body.textContent.includes('tamil/tracks') };
    })()`);
    if (tracks.sections.length !== 2 || tracks.rows.length < 5 || tracks.stray) {
      fail(`the track list is not right: ${JSON.stringify(tracks)}`);
      return;
    }

    await goto('tamil/tracks/first-words');
    await new Promise((r) => setTimeout(r, 900));
    const tiles = await evalInApp(`(() => {
      const glyphs = [...appDoc.querySelectorAll('[data-testid="TamilTrackTileGlyph"]')].map((e) => e.textContent);
      return { glyphs, header: (appDoc.querySelector('[data-testid="TamilTrackHeaderTitle"]') || {}).textContent || null };
    })()`);
    if (!tiles.glyphs.includes('அம்மா')) {
      fail(`the first-words track has no அம்மா tile: ${JSON.stringify(tiles)}`);
      return;
    }

    await goto('tamil/write/word-uyir-a');
    await new Promise((r) => setTimeout(r, 900));
    const word = await bigPad();
    if (!word.headerTitle?.includes('அம்மா') || word.overflow !== 0) {
      fail(`the word pad is not right: ${JSON.stringify(word)}`);
      return;
    }
    if (!word.templateInside) {
      fail(`the word's template runs past the pad (${word.templateWidth}px on a ${word.padWidth}px pad): ${JSON.stringify(word)}`);
      return;
    }
    const wordShot = await container.screenshot({ name });
    console.log(
      `ok: tracks — ${tracks.sections.length} sections, ${tracks.rows.length} tracks; ` +
        `${tiles.glyphs.length} tiles in first words; அம்மா on the pad (${wordShot?.path ?? 'no shot'})`
    );

    console.log('ok: alphabet practice, direct word links, and full-size handwriting');
  }
);
