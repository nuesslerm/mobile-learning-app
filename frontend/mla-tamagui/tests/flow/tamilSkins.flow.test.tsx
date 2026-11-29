import { screen, flowSkin } from '@lib/flow-test-harness';
import { describe, expect, it } from 'vitest';

import { app } from './app';

describe(`Tamil under the ${flowSkin} skin`, () => {
  it.each([
    ['/tamil/alphabet', 'TamilCourseScreen'],
    ['/tamil/uyir-1', 'TamilLessonScreen'],
    ['/tamil/review', 'TamilReviewScreen'],
    ['/tamil/tracks', 'TamilTracksScreen'],
    ['/tamil/write/uyir-a', 'TamilWriteScreen'],
    ['/tamil/handwriting', 'TamilHandwritingCatalog'],
  ])('Given a build made for the skin, When %s opens, Then the skin draws the screen', async (route, id) => {
    await app.render(route);

    expect(await screen.findByTestId(id)).toBeTruthy();
  });
});
