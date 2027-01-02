import type { TimersPort } from '../domain/ports';

export const realTimers: TimersPort = { set: (fn, ms) => setTimeout(fn, ms), clear: (handle) => clearTimeout(handle as ReturnType<typeof setTimeout>) };
