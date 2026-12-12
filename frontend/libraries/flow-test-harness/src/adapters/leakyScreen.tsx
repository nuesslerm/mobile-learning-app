import { useState } from 'react';

/** A screen that starts an interval and a window listener on mount and never stops them: what the leak probe must count. */
export const LeakyScreen = () => {
  useState(() => {
    setInterval(() => undefined, 1000);
    window.addEventListener('resize', () => undefined);
  });
  return null;
};
