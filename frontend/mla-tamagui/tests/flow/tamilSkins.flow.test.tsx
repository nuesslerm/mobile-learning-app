import { screen } from '@lib/flow-test-harness';
import { afterAll, describe, expect, it } from 'vitest';

import { useSkinStore } from '../../app-shell/skin/skinStore';
import { app } from './app';

describe.each(['tamagui', 'orca'] as const)('Tamil under the %s skin', (skin) => {
  afterAll(() => {
    useSkinStore.setState({ skin: 'tamagui' });
  });

  it.each([
    ['/tamil/alphabet', 'TamilCourseScreen'],
    ['/tamil/uyir-1', 'TamilLessonScreen'],
    ['/tamil/review', 'TamilReviewScreen'],
    ['/tamil/tracks', 'TamilTracksScreen'],
    ['/tamil/write/uyir-a', 'TamilWriteScreen'],
    ['/tamil/handwriting', 'TamilHandwritingCatalog'],
  ])('Given the skin is chosen, When %s opens, Then the skin draws the screen', async (route, id) => {
    useSkinStore.setState({ skin });

    await app.render(route);

    expect(await screen.findByTestId(id)).toBeTruthy();
  });
});
