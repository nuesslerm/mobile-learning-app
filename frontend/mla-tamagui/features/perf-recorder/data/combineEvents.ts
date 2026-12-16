import type { EventTally } from '../domain/ports';

export const combineEvents = (...tallies: EventTally[]): EventTally => ({ drain: () => tallies.flatMap((tally) => tally.drain()) });
