import { expect, it } from 'vitest';
import { draggedShare } from '../paneSplit';

it('Given either pane order, when dragging the divider, then it follows the finger relative to the starting split', () => {
  expect(draggedShare(50, 80, 800, 'Right')).toBe(60);
  expect(draggedShare(60, -80, 800, 'Right')).toBe(50);
  expect(draggedShare(50, 80, 800, 'Left')).toBe(40);
  expect(draggedShare(40, -80, 800, 'Left')).toBe(50);
});

it('Given a drag past an edge, when resizing, then both panes retain at least thirty percent', () => {
  expect(draggedShare(62, 900, 900, 'Right')).toBe(70);
  expect(draggedShare(40, 900, 900, 'Left')).toBe(30);
});
