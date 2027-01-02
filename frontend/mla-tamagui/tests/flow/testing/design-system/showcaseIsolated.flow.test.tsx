import type { ComponentType } from 'react';
import { act, createFlowApp, flowSkin, screen, waitFor } from '@lib/flow-test-harness';
import { SHOWCASE_CATALOG, SHOWCASE_ITEMS } from '@lib/skin';
import { describe, expect, it } from 'vitest';

const app = createFlowApp({
  routes: import.meta.glob<{ default: ComponentType }>('../../../../app/**/*.tsx'),
  routesRoot: '../../../../app/',
  includeRootLayout: true,
});

/** How an element and the text in it are painted: what tells a selected control from the rest by eye. */
function look(element: Element): string[] {
  return [element, ...Array.from(element.querySelectorAll('*'))].flatMap((node) => {
    const style = getComputedStyle(node);
    return [style.backgroundColor, style.color, style.opacity, style.fontWeight];
  });
}

/** The App skin reads the keyboard itself, from the field in focus: a state that shows it up has its field focused here. */
async function focusFieldFor(state: string): Promise<void> {
  if (state !== 'keyboard-up') return;
  const field = await screen.findByTestId('ShowcaseKeyboardField');
  await act(async () => field.focus());
}

describe(`showcase isolated mode (${flowSkin})`, () => {
  it('Given an item with declared states, When the showcase opens with one of them, Then that state stands alone on the page', async () => {
    await app.render('/showcase', { search: { item: 'compact-icon-button', state: 'disabled' } });

    const specimen = await screen.findByTestId('ShowcaseSpecimen');
    const buttons = Array.from(specimen.querySelectorAll('[role="button"], button'));
    expect(buttons).toHaveLength(1);
    expect(buttons[0].getAttribute('aria-label')).toBe('Save');
    expect(buttons[0].getAttribute('aria-disabled') ?? String(buttons[0].hasAttribute('disabled'))).toBe('true');
    expect(screen.queryByTestId('ShowcaseScroll')).toBeNull();
    expect(screen.queryByTestId('ShowcaseNavigation')).toBeNull();
  });

  it('Given the agent mascot that rides above every screen, When a state opens in isolated mode, Then the mascot is not on the page', async () => {
    await app.render('/showcase', { search: { item: 'compact-icon-button', state: 'disabled' } });

    expect(await screen.findByTestId('ShowcaseSpecimen')).toBeTruthy();
    expect(screen.queryAllByTestId('AgentMascot')).toHaveLength(0);
  });

  it.each(['light', 'dark'] as const)('Given scheme=%s in the link, When a state opens in isolated mode, Then it is drawn in that theme whatever the device prefers', async (scheme) => {
    await app.render('/showcase', { search: { item: 'placed-text', state: 'default', scheme } });

    const specimen = await screen.findByTestId('ShowcaseSpecimen');
    const [red] = (getComputedStyle(specimen.querySelector('[dir]') as HTMLElement).color.match(/\d+/g) ?? []).map(Number);
    // dark ink on the light theme, light ink on the dark one
    expect(red < 128).toBe(scheme === 'light');
  });

  it.each(['light', 'dark'] as const)('Given the colors the skin paints with, When the colors item opens in scheme=%s, Then each named color is a swatch painted with it', async (scheme) => {
    await app.render('/showcase', { search: { item: 'colors', state: 'theme', scheme } });

    const specimen = await screen.findByTestId('ShowcaseSpecimen');
    const named = Array.from(specimen.querySelectorAll('[data-testid^="Color-"]')).map((swatch) => swatch.getAttribute('data-testid'));
    expect(named).toEqual(expect.arrayContaining(['Color-colors.bgBase', 'Color-colors.syntax.keyword', 'Color-tabs.terminal.cursor', 'Color-compact.foreground']));
    expect(new Set(named).size).toBe(named.length);
    const [red] = (getComputedStyle(screen.getByTestId('Color-colors.textPrimary')).backgroundColor.match(/\d+/g) ?? []).map(Number);
    expect(red < 128).toBe(scheme === 'light');
  });

  it('Given a text field marked secure, When its state opens in isolated mode, Then the field hides what it holds', async () => {
    await app.render('/showcase', { search: { item: 'text-field', state: 'secure' } });

    const specimen = await screen.findByTestId('ShowcaseSpecimen');
    const field = specimen.querySelector('input') as HTMLInputElement;
    expect(field.value).toBe('two-sum-42');
    expect(field.type).toBe('password');
  });

  it.each([
    { item: 'sparkline', state: 'default', strokes: ['1.5'] },
    { item: 'line-chart', state: 'with-threshold-and-band', strokes: ['1', '2'] },
  ])('Given $item is drawn on the web, When its state $state opens in isolated mode, Then its lines are plain strokes placed in shares of the plot', async ({ item, state, strokes }) => {
    await app.render('/showcase', { search: { item, state } });

    const specimen = await screen.findByTestId('ShowcaseSpecimen');
    const lines = Array.from(specimen.querySelectorAll('svg:not([width="16"]) line'));
    expect(lines.length).toBeGreaterThan(1);
    // No browser has a scale to keep a stroke's width against: the drawing is not stretched from a grid of its own.
    expect(specimen.querySelectorAll('[vector-effect], svg[viewBox][preserveAspectRatio="none"], polyline')).toHaveLength(0);
    for (const line of lines) expect(['x1', 'y1', 'x2', 'y2'].every((end) => line.getAttribute(end)?.endsWith('%'))).toBe(true);
    expect([...new Set(lines.map((line) => line.getAttribute('stroke-width')))].sort()).toEqual(strokes);
  });

  it.each([
    { item: 'session-header', state: 'connected', shows: ['Mobile checkout', 'review', 'Review the changed files'] },
    { item: 'message-bubble', state: 'assistant', shows: ['Ready to review.'] },
    { item: 'message-bubble', state: 'user', shows: ['Why is the resume test flaky when the app returns from the background?'] },
    { item: 'chat-message-text', state: 'assistant', shows: ['Ready to review.'] },
    { item: 'chat-message-meta', state: 'with-time', shows: ['09:41'] },
  ])('Given the chat screen draws $item, When its state $state opens in isolated mode, Then it shows what the chat shows', async ({ item, state, shows }) => {
    await app.render('/showcase', { search: { item, state } });

    const specimen = await screen.findByTestId('ShowcaseSpecimen');
    for (const text of shows) expect(specimen.textContent).toContain(text);
  });

  it.each([
    { state: 'empty', value: '', canSend: false },
    { state: 'draft', value: 'Looks right. Ship it', canSend: true },
  ])('Given the chat composer, When its state $state opens in isolated mode, Then the field holds "$value" beside the add and send controls', async ({ state, value, canSend }) => {
    await app.render('/showcase', { search: { item: 'composer', state } });

    const specimen = await screen.findByTestId('ShowcaseSpecimen');
    const field = specimen.querySelector('textarea, input') as HTMLTextAreaElement;
    expect([field.value, field.getAttribute('placeholder')]).toEqual([value, 'Ask anything, @ to mention files, / for commands']);
    const send = specimen.querySelector('[aria-label="Send message"]') as HTMLElement;
    expect((send.getAttribute('aria-disabled') ?? String(send.hasAttribute('disabled'))) === 'true').toBe(!canSend);
    expect(specimen.querySelector('[aria-label="Add to message"]')).toBeTruthy();
  });

  it('Given a state that spins without end, When it opens in isolated mode, Then its animation is over at once so every read of it is the same picture', async () => {
    await app.render('/showcase', { search: { item: 'spinner', state: 'large' } });

    const specimen = await screen.findByTestId('ShowcaseSpecimen');
    const moving = Array.from(specimen.querySelectorAll('*')).filter((node) => getComputedStyle(node).animationName && getComputedStyle(node).animationName !== 'none');
    expect(moving.length).toBeGreaterThan(0);
    for (const node of moving) expect([getComputedStyle(node).animationDuration, getComputedStyle(node).animationIterationCount]).toEqual(['0s', '1']);
  });

  it('Given a dialog that takes the keyboard as it opens, When its state opens in isolated mode, Then its field shows no caret and no focus ring of the browser', async () => {
    await app.render('/showcase', { search: { item: 'prompt-dialog', state: 'filled' } });

    const field = await screen.findByTestId('ShowcaseOverlay-Input');
    await waitFor(() => expect(document.activeElement).toBe(field));
    const style = getComputedStyle(field);
    expect(style.caretColor).toBe('rgba(0, 0, 0, 0)');
    // `auto` is the ring a browser draws by itself; a skin that outlines its focused field says how.
    expect(style.outlineStyle).not.toBe('auto');
  });

  it('Given a sheet whose body scrolls, When its state opens in isolated mode, Then the body shows no scroll bar of the browser', async () => {
    await app.render('/showcase', { search: { item: 'sheet-scroll', state: 'rows' } });

    const row = await screen.findByTestId('ShowcaseOverlayRow-Row 1');
    const scrollers = [];
    for (let node = row.parentElement; node; node = node.parentElement) if (getComputedStyle(node).overflowY === 'auto' || getComputedStyle(node).overflowY === 'scroll') scrollers.push(node);
    expect(scrollers.length).toBeGreaterThan(0);
    for (const scroller of scrollers) expect(getComputedStyle(scroller).scrollbarWidth).toBe('none');
  });

  it('Given a state no item declares, When the showcase opens with it, Then the page says so instead of showing the list', async () => {
    await app.render('/showcase', { search: { item: 'compact-icon-button', state: 'hovering' } });

    expect((await screen.findByTestId('ShowcaseStateMissing')).textContent).toContain('hovering');
    expect(screen.queryByTestId('ShowcaseSpecimen')).toBeNull();
    expect(screen.queryByTestId('ShowcaseScroll')).toBeNull();
  });

  it('Given no state in the link, When the showcase opens on an item, Then the whole list shows as before', async () => {
    await app.render('/showcase', { search: { item: 'button' } });

    expect(await screen.findByTestId('ShowcaseScroll')).toBeTruthy();
    expect(screen.queryByTestId('ShowcaseIsolated')).toBeNull();
    expect(screen.queryAllByTestId('AgentMascot').length).toBeGreaterThan(0);
  });

  it('Given the catalog a tool reads, When compared with the items the app draws, Then both declare the same items and states', () => {
    const drawn = SHOWCASE_ITEMS.map((item) => ({ id: item.id, specimen: item.specimen, states: item.states?.map((state) => state.id) ?? [] }));
    const listed = SHOWCASE_CATALOG.map((item) => ({ id: item.id, specimen: item.specimen, states: [...(item.states ?? [])] }));

    expect(drawn).toEqual(listed);
  });

  it.each(
    SHOWCASE_CATALOG.flatMap((item) => (item.states ?? []).map((state) => ({ item: item.id, state, page: item.specimen === 'page' })))
  )('Given the declared state $item/$state, When it opens in isolated mode, Then it renders', async ({ item, state, page }) => {
    await app.render('/showcase', { search: { item, state } });

    const specimen = await screen.findByTestId('ShowcaseSpecimen');
    await focusFieldFor(state);
    // A state that draws on the page may draw outside the specimen: what it opened is named instead.
    if (page) expect((await screen.findAllByTestId(/^ShowcaseOverlay/)).length).toBeGreaterThan(0);
    else expect(specimen.childElementCount).toBeGreaterThan(0);
  });

  it.each([
    { state: 'default', title: 'Leave the session?', confirm: 'Leave' },
    { state: 'destructive', title: 'Delete everything?', confirm: 'Delete' },
  ])('Given the alert dialog state $state, When it opens in isolated mode, Then the dialog is already up with its question and both answers', async ({ state, title, confirm }) => {
    await app.render('/showcase', { search: { item: 'alert-dialog', state } });

    expect((await screen.findByTestId('ShowcaseOverlay-Title')).textContent).toBe(title);
    expect(screen.getByTestId('ShowcaseOverlay-Confirm').textContent).toBe(confirm);
    expect(screen.getByTestId('ShowcaseOverlay-Cancel')).toBeTruthy();
  });

  it.each([
    { state: 'empty', value: '' },
    { state: 'filled', value: 'Graph problems' },
  ])('Given the prompt dialog state $state, When it opens in isolated mode, Then its field is up and holds "$value"', async ({ state, value }) => {
    await app.render('/showcase', { search: { item: 'prompt-dialog', state } });

    const field = (await screen.findByTestId('ShowcaseOverlay-Input')) as HTMLInputElement;
    expect(field.value).toBe(value);
    expect(field.placeholder).toBe('New name');
  });

  it.each([
    { item: 'sheet', state: 'two-heights', title: 'Two heights' },
    { item: 'sheet', state: 'compact', title: 'Compact sheet' },
    { item: 'sheet', state: 'no-backdrop', title: 'Interactive background' },
    { item: 'sheet-scroll', state: 'rows', title: 'Scrolling body' },
  ])('Given the sheet state $item/$state, When it opens in isolated mode, Then the sheet is already up under its title', async ({ item, state, title }) => {
    await app.render('/showcase', { search: { item, state } });

    expect((await screen.findByTestId('ShowcaseOverlayHeader')).textContent).toContain(title);
    if (item === 'sheet-scroll') expect(await screen.findByTestId('ShowcaseOverlayRow-Row 1')).toBeTruthy();
  });

  it('Given a sheet header with a close control and one on each side, When its state opens in isolated mode, Then all three stand in the header', async () => {
    await app.render('/showcase', { search: { item: 'sheet-header', state: 'leading-and-trailing' } });

    const specimen = await screen.findByTestId('ShowcaseSpecimen');
    expect(specimen.textContent).toContain('Filters');
    expect(specimen.querySelector('[aria-label="Back"]')).toBeTruthy();
    expect(specimen.querySelector('[aria-label="Save filters"]')).toBeTruthy();
    expect(screen.getByTestId('ShowcaseSheetHeaderLeadingAndTrailingClose')).toBeTruthy();
  });

  it('Given a pager of three pages, When its state opens in isolated mode, Then the first page shows and its dot alone stands out among one a page', async () => {
    await app.render('/showcase', { search: { item: 'sheet-pager', state: 'first-page' } });

    const specimen = await screen.findByTestId('ShowcaseSpecimen');
    expect(specimen.textContent).toContain('Arrays');
    const dots = ['Arrays', 'Graphs', 'Dynamic programming'].map((label) => Array.from(specimen.querySelectorAll(`[aria-label="${label}"]`)));
    expect(dots.map((found) => found.length)).toEqual([1, 1, 1]);
    const [first, second, third] = dots.map(([dot]) => look(dot));
    expect(second).toEqual(third);
    expect(first).not.toEqual(second);
  });

  it('Given compact tabs with the second selected, When its state opens in isolated mode, Then the second tab alone stands out', async () => {
    await app.render('/showcase', { search: { item: 'compact-tabs', state: 'second-selected' } });

    await screen.findByTestId('ShowcaseSpecimen');
    const tabs = ['all', 'saved', 'recent'].map((id) => screen.getByTestId(`ShowcaseCompactTabsSecond-${id}`));
    expect(tabs.map((tab) => tab.textContent)).toEqual(['All', 'Saved', 'Recent']);
    const [first, second, third] = tabs.map(look);
    expect(first).toEqual(third);
    expect(second).not.toEqual(first);
  });

  it.each([
    { item: 'placed-input', state: 'empty', tag: 'input', value: '', placeholder: 'Enter a list name' },
    { item: 'placed-input', state: 'filled', tag: 'input', value: 'Graph problems', placeholder: 'Enter a list name' },
    { item: 'textarea', state: 'empty', tag: 'textarea', value: '', placeholder: 'Describe your approach' },
    { item: 'textarea', state: 'filled', tag: 'textarea', value: 'Keep a map from each value to its index.', placeholder: 'Describe your approach' },
  ])('Given $item holds text or none, When its state $state opens in isolated mode, Then its field holds that text and names what to type', async ({ item, state, tag, value, placeholder }) => {
    await app.render('/showcase', { search: { item, state } });

    const specimen = await screen.findByTestId('ShowcaseSpecimen');
    const field = specimen.querySelector(tag) as HTMLInputElement | HTMLTextAreaElement;
    expect(field.value).toBe(value);
    expect(field.placeholder).toBe(placeholder);
  });

  it('Given a textarea that is disabled, When its state opens in isolated mode, Then its text cannot be changed', async () => {
    await app.render('/showcase', { search: { item: 'textarea', state: 'disabled' } });

    const specimen = await screen.findByTestId('ShowcaseSpecimen');
    const field = specimen.querySelector('textarea') as HTMLTextAreaElement;
    expect(field.value).toBe('Keep a map from each value to its index.');
    expect(field.readOnly || field.disabled).toBe(true);
  });

  it('Given a textarea the browser would let a reader resize, When its state opens in isolated mode, Then it shows no resize grip of the browser', async () => {
    await app.render('/showcase', { search: { item: 'textarea', state: 'filled' } });

    const specimen = await screen.findByTestId('ShowcaseSpecimen');
    expect(getComputedStyle(specimen.querySelector('textarea') as HTMLTextAreaElement).resize).toBe('none');
  });

  it('Given a toggle group with the second option chosen, When its state opens in isolated mode, Then the second option alone stands out', async () => {
    await app.render('/showcase', { search: { item: 'toggle-group', state: 'second-chosen' } });

    const specimen = await screen.findByTestId('ShowcaseSpecimen');
    const options = ['Day', 'Week', 'Month'].map((label) => {
      const text = Array.from(specimen.querySelectorAll('*')).find((node) => node.children.length === 0 && node.textContent === label) as Element;
      return text.closest('[role="radio"], [role="button"], button') ?? text;
    });
    const [first, second, third] = options.map(look);
    expect(first).toEqual(third);
    expect(second).not.toEqual(first);
  });

  it.each([
    { state: 'empty', now: '0' },
    { state: 'half', now: '50' },
    { state: 'full', now: '100' },
  ])('Given a progress bar that is $state, When its state opens in isolated mode, Then it tells how far along it is out of 100', async ({ state, now }) => {
    await app.render('/showcase', { search: { item: 'progress-bar', state } });

    await screen.findByTestId('ShowcaseSpecimen');
    const bar = screen.getByTestId('ShowcaseProgressBar');
    expect([bar.getAttribute('role'), bar.getAttribute('aria-valuemin'), bar.getAttribute('aria-valuemax'), bar.getAttribute('aria-valuenow')]).toEqual(['progressbar', '0', '100', now]);
    expect(screen.getByTestId('ShowcaseProgressBarFill')).toBeTruthy();
    expect(screen.getByTestId('ShowcaseProgressBarTrack')).toBeTruthy();
  });

  it.each([
    { item: 'notice', state: 'default', shows: ['The agent is offline', 'Pair this phone with your computer to start a session.', 'Pair now'], hides: [] },
    { item: 'admonition', state: 'info', shows: ['Hint', 'One pass over the array is enough.'], hides: [] },
    { item: 'admonition', state: 'error', shows: ['Wrong answer', 'One pass over the array is enough.'], hides: ['Hint'] },
    { item: 'admonition', state: 'untitled', shows: ['One pass over the array is enough.'], hides: ['Hint'] },
    { item: 'card-header', state: 'title', shows: ['Runs per day'], hides: ['The last seven days'] },
    { item: 'card-header', state: 'title-and-detail', shows: ['Runs per day', 'The last seven days'], hides: [] },
    { item: 'card-content', state: 'tight', shows: ['Two Sum', 'Solved in 4 minutes'], hides: [] },
  ])('Given $item says something, When its state $state opens in isolated mode, Then it shows those words and no others of the item', async ({ item, state, shows, hides }) => {
    await app.render('/showcase', { search: { item, state } });

    const specimen = await screen.findByTestId('ShowcaseSpecimen');
    for (const text of shows) expect(specimen.textContent).toContain(text);
    for (const text of hides) expect(specimen.textContent).not.toContain(text);
  });

  it('Given a notice that offers one way out, When its state opens in isolated mode, Then that way out is a button named by its label', async () => {
    await app.render('/showcase', { search: { item: 'notice', state: 'default' } });

    const specimen = await screen.findByTestId('ShowcaseSpecimen');
    const buttons = Array.from(specimen.querySelectorAll('[role="button"], button'));
    expect(buttons.map((button) => button.textContent)).toEqual(['Pair now']);
  });

  it.each([
    { item: 'screen-header', state: 'title', shows: ['Lists'], hides: ['12 problems'], controls: [] },
    { item: 'screen-header', state: 'with-subtitle', shows: ['Lists', '12 problems'], hides: [], controls: [] },
    { item: 'screen-header', state: 'with-actions', shows: ['Lists'], hides: [], controls: ['Search', 'New list'] },
    { item: 'menu-screen-header', state: 'title', shows: ['Graph problems'], hides: ['12 problems', 'Online'], controls: [] },
    { item: 'menu-screen-header', state: 'with-actions-and-menu', shows: ['Graph problems', '12 problems'], hides: [], controls: ['Share', 'More'] },
    { item: 'menu-screen-header', state: 'two-groups', shows: ['Graph problems'], hides: [], controls: ['Share', 'Add to favourites', 'More'] },
    { item: 'menu-screen-header', state: 'with-status', shows: ['Graph problems', 'Online'], hides: [], controls: ['More'] },
  ])('Given $item heads a screen, When its state $state opens in isolated mode, Then it shows its words and names each control it offers', async ({ item, state, shows, hides, controls }) => {
    await app.render('/showcase', { search: { item, state } });

    const specimen = await screen.findByTestId('ShowcaseSpecimen');
    for (const text of shows) expect(specimen.textContent).toContain(text);
    for (const text of hides) expect(specimen.textContent).not.toContain(text);
    const named = Array.from(specimen.querySelectorAll('[aria-label]')).map((control) => control.getAttribute('aria-label'));
    expect(named).toEqual(expect.arrayContaining(controls));
  });

  it.each([
    { item: 'screen-header', state: 'title', back: false },
    { item: 'screen-header', state: 'with-back', back: true },
    { item: 'menu-screen-header', state: 'title', back: false },
    { item: 'menu-screen-header', state: 'with-back-and-menu', back: true },
  ])('Given $item on a screen a reader can leave or not, When its state $state opens in isolated mode, Then it offers a way back only where there is one', async ({ item, state, back }) => {
    await app.render('/showcase', { search: { item, state } });

    const specimen = await screen.findByTestId('ShowcaseSpecimen');
    const named = Array.from(specimen.querySelectorAll('[aria-label]')).map((control) => control.getAttribute('aria-label') ?? '');
    expect(named.some((name) => /back/i.test(name))).toBe(back);
  });

  it('Given a header whose menu has not been opened, When its state opens in isolated mode, Then the menu button stands alone and its choices are not on the page', async () => {
    await app.render('/showcase', { search: { item: 'menu-screen-header', state: 'with-back-and-menu' } });

    const specimen = await screen.findByTestId('ShowcaseSpecimen');
    expect(screen.getByTestId('ShowcaseMenuScreenHeader-More')).toBeTruthy();
    expect(specimen.textContent).not.toContain('Rename');
    expect(specimen.textContent).not.toContain('Delete');
  });

  it.each([
    { item: 'screen-scroll', state: 'default', shows: ['Two Sum', 'Valid Anagram', 'Merge Intervals'] },
    { item: 'collapsing-header', state: 'expanded', shows: ['Favourites', '12 problems', 'Two Sum', 'Valid Anagram', 'Merge Intervals'] },
  ])('Given $item holds the body of a screen, When its state $state opens in isolated mode, Then everything it holds is on the page', async ({ item, state, shows }) => {
    await app.render('/showcase', { search: { item, state } });

    const specimen = await screen.findByTestId('ShowcaseSpecimen');
    for (const text of shows) expect(specimen.textContent).toContain(text);
  });

  it('Given a control that sits on the glass of the platform, When its state opens in isolated mode, Then the control shows its icon whether or not there is glass behind it', async () => {
    await app.render('/showcase', { search: { item: 'glass-fill', state: 'in-control' } });

    await screen.findByTestId('ShowcaseSpecimen');
    expect(screen.getByTestId('ShowcaseGlassFill').querySelector('svg')).toBeTruthy();
  });

  it.each([
    { item: 'bottom-sheet', state: 'open', shows: ['Discard changes?', 'Replace the phone draft with the latest desktop file?', 'Discard', 'Keep editing'], hides: [] },
    { item: 'page-sheet', state: 'open', shows: ['Symbol bar', 'Choose the symbols the keyboard bar offers while you write code.'], hides: [] },
    { item: 'content-dialog', state: 'default', shows: ['Solved this week', 'Two Sum', 'Merge Intervals', 'Close'], hides: ['3 problems', 'Copy', 'Share'] },
    { item: 'content-dialog', state: 'with-subtitle-and-actions', shows: ['Solved this week', '3 problems', 'Copy', 'Share', 'Close'], hides: [] },
    { item: 'content-dialog', state: 'scrolling', shows: ['8 problems', 'Two Sum', 'Valid Sudoku', 'Close'], hides: ['Copy'] },
    { item: 'option-sheet', state: 'one-selected', shows: ['Chat font', 'System', 'The font of this phone', 'Serif', 'For long answers', 'Monospace'], hides: [] },
  ])('Given $item draws over the page, When its state $state opens in isolated mode, Then it is up with its words and no others of the item', async ({ item, state, shows, hides }) => {
    await app.render('/showcase', { search: { item, state } });

    await waitFor(() => {
      for (const text of shows) expect(document.body.textContent).toContain(text);
    });
    for (const text of hides) expect(document.body.textContent).not.toContain(text);
    expect(screen.queryByTestId('ShowcaseScroll')).toBeNull();
  });

  it.each([
    { state: 'one-selected', standsOut: true },
    { state: 'none-selected', standsOut: false },
  ])('Given an option sheet of fonts, When its state $state opens in isolated mode, Then the chosen font stands out from another only where one is chosen', async ({ state, standsOut }) => {
    await app.render('/showcase', { search: { item: 'option-sheet', state } });

    await waitFor(() => expect(document.body.textContent).toContain('Serif'));
    const [system, serif] = ['System', 'Serif'].map((label) => {
      const text = Array.from(document.body.querySelectorAll('*')).find((node) => node.children.length === 0 && node.textContent === label) as Element;
      return look(text.closest('[role="button"], [role="radio"], [role="menuitem"], button') ?? (text.parentElement as Element));
    });
    expect(JSON.stringify(system) !== JSON.stringify(serif)).toBe(standsOut);
  });

  it('Given a dialog whose content is taller than it may grow, When its scrolling state opens in isolated mode, Then the content sits in a part that scrolls and is no taller than asked', async () => {
    await app.render('/showcase', { search: { item: 'content-dialog', state: 'scrolling' } });

    const scroll = await screen.findByTestId('ShowcaseOverlay-Scroll');
    expect(scroll.textContent).toContain('Valid Sudoku');
    expect(getComputedStyle(scroll).maxHeight).toBe('120px');
  });

  it.each([
    { state: 'keyboard-down', toolbar: false },
    { state: 'keyboard-up', toolbar: true },
  ])('Given a page whose field has a keyboard toolbar, When its state $state opens in isolated mode, Then the toolbar with its keys is up only with the keyboard', async ({ state, toolbar }) => {
    await app.render('/showcase', { search: { item: 'keyboard-toolbar-target', state } });

    expect((await screen.findByTestId('ShowcaseKeyboardField')).closest('[data-testid="ShowcaseSpecimen"]')).toBeTruthy();
    await focusFieldFor(state);
    if (toolbar) expect(await screen.findByTestId('ShowcaseKeyboardKey-Tab')).toBeTruthy();
    else expect(screen.queryByTestId('ShowcaseKeyboardKey-Tab')).toBeNull();
  });

  // The accent is left out: shadcn's is its text colour.
  it('Given a toolbar key of each status tone, When their states open in isolated mode, Then success and danger have colours of their own and a disabled one is fainter', async () => {
    const painted: Record<string, string[]> = {};
    for (const state of ['label', 'success', 'danger', 'disabled']) {
      const session = await app.render('/showcase', { search: { item: 'keyboard-toolbar-button', state } });
      const key = (await screen.findByTestId('ShowcaseSpecimen')).querySelector('[data-testid^="ShowcaseKeyboardKey-"]') as Element;
      const text = Array.from(key.querySelectorAll('*')).find((node) => node.children.length === 0 && node.textContent) as Element;
      painted[state] = [getComputedStyle(text).color, getComputedStyle(key).opacity];
      session.unmount();
    }
    const { label, success, danger, disabled } = painted;
    expect(new Set([label[0], success[0], danger[0]]).size).toBe(3);
    expect(Number(disabled[1])).toBeLessThan(Number(label[1] || '1'));
  });

  it.each([
    { item: 'pie-chart', state: 'default', shows: ['Easy', 'Medium', 'Hard'] },
    { item: 'pie-chart', state: 'empty', shows: ['Nothing solved yet'] },
    { item: 'stacked-bar-chart', state: 'default', shows: ['Mon', 'Tue', 'Wed', 'Input', 'Output'] },
    { item: 'stacked-bar-chart', state: 'empty', shows: ['No tokens spent'] },
    { item: 'time-series-chart', state: 'with-threshold', shows: ['gateway', 'worker'] },
    { item: 'time-series-chart', state: 'empty', shows: ['No samples yet'] },
  ])('Given $item says what it holds beside its drawing, When its state $state opens in isolated mode, Then its words show and nothing is drawn on a canvas', async ({ item, state, shows }) => {
    await app.render('/showcase', { search: { item, state } });

    const specimen = await screen.findByTestId('ShowcaseSpecimen');
    await waitFor(() => {
      for (const text of shows) expect(specimen.textContent).toContain(text);
    });
    expect(specimen.querySelector('canvas, [data-chart]')).toBeNull();
  });
});
