import type { CiTracesReport, CiUseCaseFigures } from '@db/ci-store';
import { describe, expect, it } from 'vitest';

import { formatPerRun, screenRows, servicesOf, useCaseRows } from '../ci/traceView';

const useCase = (name: string, over: Partial<CiUseCaseFigures> = {}): CiUseCaseFigures => ({ service: 'rca', useCase: name, calls: 2, failed: 0, cancelled: 0, io: [], ownMs: 1, totalMs: 2, ...over });
const report = (useCases: CiUseCaseFigures[], screens: CiTracesReport['screens'] = []): CiTracesReport => ({ runs: 1, useCases, screens });
const names = (rows: { name: string }[]) => rows.map((r) => r.name);

describe('the use case rows', () => {
  it('given use cases with few and many calls out, when they are listed, then the ones with three kinds or ten calls per run come first, each with its reason', () => {
    const kinds = ['database', 'http', 'model'].map((kind) => ({ kind, calls: 2 }));
    const doc = report([useCase('plain', { io: [{ kind: 'http', calls: 18 }] }), useCase('loops', { io: [{ kind: 'database', calls: 20 }] }), useCase('mixes', { io: kinds })]);

    const rows = useCaseRows(doc, null, 'split');

    expect(rows.map((r) => [r.name, r.split])).toEqual([['mixes', '3 kinds of I/O'], ['loops', '10 I/O calls per run'], ['plain', null]]);
  });

  it('given a service and another order, when they are picked, then only its use cases are listed in that order', () => {
    const doc = report([useCase('quick', { failed: 1 }), useCase('slow', { ownMs: 40 }), useCase('load_word', { service: 'app' })]);

    expect(servicesOf(doc)).toEqual(['app', 'rca']);
    expect(names(useCaseRows(doc, 'rca', 'own'))).toEqual(['slow', 'quick']);
    expect(useCaseRows(doc, 'rca', 'failures').map((r) => [r.name, r.failedPct])).toEqual([['quick', 50], ['slow', 0]]);
  });

  it('given a count per run, when it is written, then a small fraction keeps one decimal', () => {
    expect([0, 0.4, 3, 12.4].map(formatPerRun)).toEqual(['0', '0.4', '3', '12']);
  });
});

describe('the screen rows', () => {
  it('given screens with and without a data paint, when they are listed, then the slowest p95 is first and a screen without one is last', () => {
    const timing = (p95Ms: number) => ({ samples: 3, p50Ms: 1, p95Ms });
    const screen = (name: string, lcp: number | null) => ({ platform: 'web', screen: name, fcp: timing(5), lcp: lcp === null ? null : timing(lcp) });

    const rows = screenRows(report([], [screen('none', null), screen('fast', 100), screen('slow', 900)]));

    expect(rows.map((r) => r.screen)).toEqual(['slow', 'fast', 'none']);
  });
});
