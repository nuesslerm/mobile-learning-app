import { preloadMascotRenderer } from '@lib/skin/mascot';
import { beforeAll } from 'vitest';

// The dock draws the mascot over every route, Settings included: a renderer that lands mid-test re-renders it outside act().
beforeAll(() => preloadMascotRenderer());
