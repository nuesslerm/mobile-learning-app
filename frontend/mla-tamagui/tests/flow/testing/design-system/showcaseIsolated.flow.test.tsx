import type { ComponentType } from 'react';
import { createFlowApp, flowSkin, screen } from '@lib/flow-test-harness';
import { SHOWCASE_CATALOG, SHOWCASE_ITEMS } from '@lib/skin';
import { describe, expect, it } from 'vitest';

const app = createFlowApp({
  routes: import.meta.glob<{ default: ComponentType }>('../../../../app/**/*.tsx'),
  routesRoot: '../../../../app/',
  includeRootLayout: true,
});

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
    { item: 'message-bubble', state: 'user', shows: ['Why is the resume test flaky?'] },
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
    const drawn = SHOWCASE_ITEMS.map((item) => ({ id: item.id, states: item.states?.map((state) => state.id) ?? [] }));
    const listed = SHOWCASE_CATALOG.map((item) => ({ id: item.id, states: [...(item.states ?? [])] }));

    expect(drawn).toEqual(listed);
  });

  it.each(
    SHOWCASE_CATALOG.flatMap((item) => (item.states ?? []).map((state) => ({ item: item.id, state })))
  )('Given the declared state $item/$state, When it opens in isolated mode, Then it renders', async ({ item, state }) => {
    await app.render('/showcase', { search: { item, state } });

    const specimen = await screen.findByTestId('ShowcaseSpecimen');
    expect(specimen.childElementCount).toBeGreaterThan(0);
  });
});
