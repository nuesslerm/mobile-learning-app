import { ciReportEnvelopeSchema, type CiReportDocument, type CiTracesReport } from '@db/ci-store';
import { realCiReportTests } from '@db/ci-store/testing';
import { act, screen, userEvent, waitFor } from '@lib/flow-test-harness';
import { afterEach, describe, expect, it } from 'vitest';

import { createFixtureCiGateway } from '../../data/ciGateway';
import { app } from '../../../../tests/flow/app';

const traces: CiTracesReport = {
  runs: 2,
  useCases: [
    { service: 'mla-tamagui', useCase: 'load_problem', calls: 12, failed: 0, cancelled: 1, io: [{ kind: 'http', calls: 12 }], ownMs: 1.5, totalMs: 48 },
    { service: 'remote-chat-agent', useCase: 'answer_turn', calls: 4, failed: 1, cancelled: 0, io: [{ kind: 'database', calls: 44 }, { kind: 'http', calls: 4 }, { kind: 'model', calls: 4 }], ownMs: 30, totalMs: 2100 },
  ],
  screens: [
    { platform: 'web', screen: 'leetcode/library', fcp: { samples: 9, p50Ms: 40, p95Ms: 90 }, lcp: { samples: 9, p50Ms: 210, p95Ms: 480 } },
    { platform: 'android', screen: 'coding-agent', fcp: { samples: 3, p50Ms: 120, p95Ms: 200 }, lcp: { samples: 3, p50Ms: 700, p95Ms: 1300 } },
  ],
};
const real: CiReportDocument = ciReportEnvelopeSchema.parse(realCiReportTests);
const open = (doc: CiReportDocument) => app.render('/dashboards/traces', { overrides: { dashboards: { ciGateway: createFixtureCiGateway(doc) } } });
const text = (id: string) => screen.getByTestId(id).textContent;

function viewport(width: number) {
  Object.defineProperty(document.documentElement, 'clientWidth', { configurable: true, value: width });
  window.dispatchEvent(new Event('resize'));
}

afterEach(() => act(() => viewport(0)));

describe('Traces tab (fixture gateway, no network)', () => {
  it('given a desktop and a use case with many calls out, when the tab opens, then it is the first row with the reason to split it, and the slowest screen leads the timings', async () => {
    act(() => viewport(1400));
    await open({ ...real, traces });
    await waitFor(() => expect(screen.getByTestId('UseCases')).toBeTruthy());

    expect(screen.getByTestId('DashboardsTabs-traces').getAttribute('aria-selected')).toBe('true');
    expect(['Name', 'Split', 'Calls', 'Io', 'Kinds', 'Own', 'Failed'].map((cell) => text(`UseCase-0-${cell}`))).toEqual([
      'answer_turn', '3 kinds of I/O, 13 I/O calls per run', '4', '13', 'store, http, model', '30ms', '25%',
    ]);
    expect(text('UseCase-1-Name')).toBe('load_problem');
    expect(screen.queryByTestId('UseCase-1-Split')).toBeNull();
    expect([text('ScreenTiming-0-Name'), text('ScreenTiming-0-Lcp')]).toEqual(['coding-agent', '1.3s']);
  });

  it('given two services, when one is picked, then only its use cases are listed', async () => {
    await open({ ...real, traces });
    await waitFor(() => expect(screen.getByTestId('UseCase-1')).toBeTruthy());

    await userEvent.click(screen.getByTestId('UseCases-Service-mla-tamagui'));

    await waitFor(() => expect(text('UseCase-0-Name')).toBe('load_problem'));
    expect(screen.queryByTestId('UseCase-1')).toBeNull();
  });

  it('given runs with timed steps, when the tab opens, then the newest run is drawn as job lanes', async () => {
    await open(real);

    await waitFor(() => expect(screen.getByTestId('CiRunTrace-Chart-Group-Jobs')).toBeTruthy());
    expect(text('CiRunTrace-Opened')).toContain('Jobs, then the steps of');
  });

  it('given a report whose runs kept no spans, when the tab opens, then it says which jobs record them', async () => {
    await open(real);

    await waitFor(() => expect(text('TracesTab-Empty-Reason')).toContain('browser and Android test jobs'));
  });
});
