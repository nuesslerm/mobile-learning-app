import { writeFileSync } from 'node:fs';

import { createRenderProfile, fireEvent, screen, userEvent } from '@lib/flow-test-harness';
import { expect, it } from 'vitest';

import { app } from '../../../../tests/flow/app';
import { subscribeReviewRenders } from '../reviewRenderCounts';

it('Given a Tamil Review deck, when opened and Reveal is tapped, then the hidden answer appears', async () => {
  const profile = createRenderProfile();
  const renders = { TamilReviewScreen: 0, TracingCanvas: 0 };
  const unsubscribe = subscribeReviewRenders((component) => { renders[component] += 1; });

  function sample() {
    const result = {
      commits: profile.commits('tamil-writing/review'),
      componentRenders: { ...renders },
    };
    profile.reset();
    renders.TamilReviewScreen = 0;
    renders.TracingCanvas = 0;
    return result;
  }

  async function openReview() {
    const session = await app.render('/tamil/review', { search: { lessonId: 'uyir-1' } });
    return { session, reveal: await screen.findByTestId('TamilReviewReveal') };
  }

  try {
    const baseline = await openReview();
    expect(screen.queryByTestId('TamilReviewAnswerGlyph')).toBeNull();
    const open = { interaction: 'open', ...sample() };

    await userEvent.click(baseline.reveal);
    expect((await screen.findByTestId('TamilReviewAnswerGlyph')).textContent).toBeTruthy();
    const reveal = { interaction: 'reveal', ...sample() };

    const output = process.env.WF_REACT_PERF_REPORT;
    if (!output) return;

    baseline.session.unmount();
    const phased = await openReview();
    sample();
    const pointer = userEvent.setup();
    await pointer.hover(phased.reveal);
    const hover = sample();
    await pointer.pointer({ keys: '[MouseLeft>]', target: phased.reveal });
    const press = sample();
    expect(screen.queryByTestId('TamilReviewAnswerGlyph')).toBeNull();
    await pointer.pointer({ keys: '[/MouseLeft]', target: phased.reveal });
    expect(screen.getByTestId('TamilReviewAnswerGlyph').textContent).toBeTruthy();
    const release = sample();
    await pointer.unhover(phased.reveal);
    const leave = sample();

    phased.session.unmount();
    const activation = await openReview();
    sample();
    fireEvent.click(activation.reveal);
    expect(screen.getByTestId('TamilReviewAnswerGlyph').textContent).toBeTruthy();

    writeFileSync(output, JSON.stringify({
      schemaVersion: 1,
      skin: process.env.FLOW_SKIN === 'orca' ? 'orca' : 'tamagui',
      journey: 'tamil-review',
      interactions: [open, reveal],
      inputDiagnostics: { hover, press, release, leave, activation: sample() },
    }));
  } finally {
    unsubscribe();
    profile.stop();
  }
});
