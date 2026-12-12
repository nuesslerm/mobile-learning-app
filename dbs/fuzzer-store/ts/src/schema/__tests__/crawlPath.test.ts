import { expect, test } from 'vitest';
import { crawlPathSchema } from '../CrawlPath';

test('Given a journey receipt, when parsed, then it retains ordered steps and completion', () => {
  const receipt = {
    id: 'route',
    kind: 'journey',
    name: 'open settings',
    destination: 'settings',
    completion: '{"met":true}',
    steps: [
      { source: 'home', action: 'open menu', destination: 'menu' },
      { source: 'menu', action: 'open settings', destination: 'settings' },
    ],
  };

  expect(crawlPathSchema.parse(receipt)).toEqual(receipt);
});
