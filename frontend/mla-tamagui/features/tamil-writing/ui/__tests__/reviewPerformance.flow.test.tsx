import { writeFileSync } from 'node:fs';

import { createRenderProfile, screen, userEvent } from '@lib/flow-test-harness';
import { expect, it } from 'vitest';

import { app } from '../../../../tests/flow/app';

import { subscribeReviewRenders } from '../reviewRenderCounts';

it('Given a Tamil Review deck, when opened and Reveal is tapped, then the hidden answer appears', async () => {
  const profile = createRenderProfile();
  const renders = { TamilReviewScreen: 0, TracingCanvas: 0 };
  const unsubscribe = subscribeReviewRenders((component) => { renders[component] += 1; });
  const measure = (interaction: 'open' | 'reveal') => ({
    interaction,
    commits: profile.commits('tamil-writing/review'),
    componentRenders: { ...renders },
  });

  try {
    await app.render('/tamil/review', { search: { lessonId: 'uyir-1' } });
    await screen.findByTestId('TamilReviewPrompt');
    expect(screen.queryByTestId('TamilReviewAnswerGlyph')).toBeNull();
    const open = measure('open');
    profile.reset();
    renders.TamilReviewScreen = 0;
    renders.TracingCanvas = 0;

    await userEvent.click(screen.getByTestId('TamilReviewReveal'));
    expect((await screen.findByTestId('TamilReviewAnswerGlyph')).textContent).toBeTruthy();
    const reveal = measure('reveal');

    const output = process.env.WF_REACT_PERF_REPORT;
    if (output) {
      writeFileSync(output, JSON.stringify({
        schemaVersion: 1,
        skin: process.env.FLOW_SKIN === 'orca' ? 'orca' : 'tamagui',
        journey: 'tamil-review',
        interactions: [open, reveal],
      }));
    }
  } finally {
    unsubscribe();
    profile.stop();
  }
});
