import { ContextBoundary, profiledRoute, ReportingBoundary, useRaise } from '@lib/app-platform';
import { expectWarning } from '@lib/flow-test-harness';
import { act, render, screen } from '@testing-library/react';
import { useLifetime } from '@lib/effects';
import { describe, expect, it } from 'vitest';

import { loggedLines } from '../../loggedLines';

function Thrower(): never {
  throw new Error('route exploded');
}

function RaisesLater({ error, trigger }: { error: Error; trigger: Promise<void> }) {
  const raise = useRaise();
  useLifetime(() => {
    let active = true;
    void trigger.then(() => { if (active) raise(error); });
    return () => { active = false; };
  });
  return <span>still fine</span>;
}

describe('given a boundary around part of the app', () => {
  it('when a child throws while rendering, then the error is logged as app.render_crash with the boundary name and the sibling keeps rendering', async () => {
    // Given a sibling that works and a child that throws
    expectWarning(/app\.render_crash/);
    expectWarning(/route exploded/);
    const before = (await loggedLines('app.render_crash')).length;

    // When both render
    render(
      <>
        <span>sibling</span>
        <ReportingBoundary name="probe" fallback={<span>fallback</span>}>
          <Thrower />
        </ReportingBoundary>
      </>,
    );

    // Then the fallback replaces only the failed part, and the failure is reported without anyone calling Logger
    expect(screen.getByText('sibling')).toBeTruthy();
    expect(screen.getByText('fallback')).toBeTruthy();
    const logged = (await loggedLines('app.render_crash')).slice(before);
    expect(logged.map((e) => [e.context?.boundary, e.context?.message])).toEqual([['probe', 'route exploded']]);
  });

  it('when a handler outside rendering raises an error, then it reaches the boundary and is reported', async () => {
    // Given a child that raises when an asynchronous operation completes
    let complete!: () => void;
    const trigger = new Promise<void>((resolve) => { complete = resolve; });
    expectWarning(/app\.render_crash/);
    expectWarning(/from a timer/);
    const before = (await loggedLines('app.render_crash')).length;
    render(
      <ReportingBoundary name="timers" fallback={<span>recovered view</span>}>
        <RaisesLater error={new Error('from a timer')} trigger={trigger} />
      </ReportingBoundary>,
    );
    expect(screen.getByText('still fine')).toBeTruthy();

    // When the asynchronous operation completes
    await act(async () => {
      complete();
      await trigger;
    });

    // Then the boundary shows its fallback and the error is in the log
    expect(screen.getByText('recovered view')).toBeTruthy();
    const logged = (await loggedLines('app.render_crash')).slice(before);
    expect(logged.map((e) => [e.context?.boundary, e.context?.message])).toEqual([['timers', 'from a timer']]);
  });
});

describe('given routes registered through profiledRoute', () => {
  it('when one route throws, then only that route is replaced by a retry notice and the failure is logged under its id', async () => {
    // Given a healthy route beside a route that throws
    expectWarning(/app\.render_crash/);
    expectWarning(/route exploded/);
    const Broken = profiledRoute('probe/broken', Thrower);
    const Healthy = profiledRoute('probe/healthy', () => <span>healthy route</span>);
    const before = (await loggedLines('app.render_crash')).length;

    // When both mount
    render(
      <>
        <Healthy />
        <Broken />
      </>,
    );

    // Then the healthy route is untouched, the broken one offers a retry, and the log names the broken route
    expect(screen.getByText('healthy route')).toBeTruthy();
    expect(screen.getByText('Try again')).toBeTruthy();
    const logged = (await loggedLines('app.render_crash')).slice(before);
    expect(logged.map((e) => e.context?.boundary)).toEqual(['probe/broken']);
  });
});

describe('given contexts wrapped in a ContextBoundary', () => {
  it('when an optional context throws, then it leaves a hole, the app goes on and the failure is logged as that context', async () => {
    // Given an optional overlay context that throws beside content that works
    expectWarning(/app\.render_crash/);
    expectWarning(/route exploded/);
    const before = (await loggedLines('app.render_crash')).length;

    // When they mount
    render(
      <>
        <span>content</span>
        <ContextBoundary name="overlay" optional>
          <Thrower />
        </ContextBoundary>
      </>,
    );

    // Then the content stays, nothing is shown in the overlay's place, and the log names the context
    expect(screen.getByText('content')).toBeTruthy();
    expect(screen.queryByText('Try again')).toBeNull();
    expect((await loggedLines('app.render_crash')).slice(before).map((e) => e.context?.boundary)).toEqual(['context:overlay']);
  });

  it('when a required context throws, then a retry notice replaces it and the failure is logged as that context', async () => {
    // Given a required context that throws
    expectWarning(/app\.render_crash/);
    expectWarning(/route exploded/);
    const before = (await loggedLines('app.render_crash')).length;

    // When it mounts
    render(
      <ContextBoundary name="ports">
        <Thrower />
      </ContextBoundary>,
    );

    // Then the notice offers a retry and the log names the context
    expect(screen.getByText('Try again')).toBeTruthy();
    expect((await loggedLines('app.render_crash')).slice(before).map((e) => e.context?.boundary)).toEqual(['context:ports']);
  });
});
