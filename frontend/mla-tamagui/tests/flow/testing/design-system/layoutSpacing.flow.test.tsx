import { renderScreen, screen } from '@lib/flow-test-harness';
import { Row, Stack, Text } from '@lib/skin/layout';
import { describe, expect, it } from 'vitest';

/** Every length the stylesheets give an element for one kind of spacing; jsdom cannot compute a token's variable. */
function lengths(testID: string, kind: 'gap' | 'padding' | 'margin'): string[] {
  const element = screen.getByTestId(testID);
  const rules = Array.from(document.styleSheets)
    .flatMap((sheet) => Array.from(sheet.cssRules))
    .filter((rule): rule is CSSStyleRule => rule instanceof CSSStyleRule)
    .filter((rule) => Array.from(element.classList).some((name) => rule.selectorText.split(/[\s,:>]+/).includes(`.${name}`)));
  return [element.style, ...rules.map((rule) => rule.style)].flatMap((style) =>
    Array.from(style)
      .filter((name) => name.includes(kind))
      .map((name) => style.getPropertyValue(name))
  );
}

describe('the spacing a screen asks the skin for', () => {
  it.each([
    ['Row', Row],
    ['Stack', Stack],
  ] as const)('given a %s with one step on a spacing prop, when it is drawn, then the box gets that step', (_name, Box) => {
    // Given one box per spacing prop, all on the same step
    // When they are drawn
    renderScreen(
      <>
        <Box gap="md" testID="gap" />
        <Box padding="md" testID="padding" />
        <Box paddingX="md" testID="paddingX" />
        <Box paddingY="md" testID="paddingY" />
        <Box paddingTop="md" testID="paddingTop" />
        <Box paddingBottom="md" testID="paddingBottom" />
        <Box marginX="md" testID="marginX" />
        <Box marginTop="md" testID="marginTop" />
        <Box marginBottom="md" testID="marginBottom" />
      </>
    );

    // Then each of them holds the length the gap has
    const step = lengths('gap', 'gap').at(-1);
    expect(step).toMatch(/\d/);
    for (const prop of ['padding', 'paddingX', 'paddingY', 'paddingTop', 'paddingBottom'])
      expect(lengths(prop, 'padding'), prop).toContain(step);
    for (const prop of ['marginX', 'marginTop', 'marginBottom']) expect(lengths(prop, 'margin'), prop).toContain(step);
  });

  it.each([4, 6, 10, 14, 18, 32] as const)('given a box asking for %d points on a spacing prop, when it is drawn, then it gets those points', (points) => {
    // Given one box per spacing prop
    // When they are drawn
    renderScreen(
      <>
        <Row gap={points} testID="gap" />
        <Row padding={points} testID="padding" />
        <Row paddingX={points} testID="paddingX" />
        <Row paddingTop={points} testID="paddingTop" />
        <Row marginX={points} testID="marginX" />
        <Row marginTop={points} testID="marginTop" />
      </>
    );

    // Then each of them holds the points
    expect(lengths('gap', 'gap')).toContain(`${points}px`);
    for (const prop of ['padding', 'paddingX', 'paddingTop']) expect(lengths(prop, 'padding'), prop).toContain(`${points}px`);
    for (const prop of ['marginX', 'marginTop']) expect(lengths(prop, 'margin'), prop).toContain(`${points}px`);
  });

  it.each(['marginX', 'marginTop', 'marginBottom'] as const)('given a text with one step on %s, when it is drawn, then it gets that step', (prop) => {
    // Given a text and a gap on the same step
    // When they are drawn
    renderScreen(
      <Stack gap="md" testID="gap">
        <Text {...{ [prop]: 'md' }} testID="text">
          Words
        </Text>
      </Stack>
    );

    // Then the margin holds the length the gap has
    expect(lengths('text', 'margin')).toContain(lengths('gap', 'gap').at(-1));
  });
});
