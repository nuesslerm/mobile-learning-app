import { Logger } from '@lib/logging';
import { drainAllBufferedSinks } from '@lib/logging/primitives';
import React, { Component, useCallback, useState, type ErrorInfo, type ReactNode } from 'react';

type Props = {
  /** Names the boundary in the log, so a report says which part of the app failed. */
  name: string;
  /** What stands in for the failed subtree: null leaves a hole, a function can offer a retry. */
  fallback?: ReactNode | ((recover: () => void) => ReactNode);
  /** A change recovers the subtree, so a new failure upstream is rendered and reported again. */
  resetKey?: unknown;
  children?: ReactNode;
};

type State = { failed: boolean; error: unknown };

/**
 * Every error thrown while its subtree renders is logged as `app.render_crash` and the subtree is replaced by the
 * fallback; the rest of the app keeps running. Code throws and does not log: this is where it is reported.
 */
export class ReportingBoundary extends Component<Props, State> {
  state: State = { failed: false, error: undefined };

  static getDerivedStateFromError(error: unknown): State {
    return { failed: true, error };
  }

  componentDidCatch(error: unknown, info: ErrorInfo): void {
    reportRenderCrash(this.props.name, error, info.componentStack ?? undefined);
  }

  componentDidUpdate(previous: Props): void {
    if (this.state.failed && !Object.is(previous.resetKey, this.props.resetKey)) this.recover();
  }

  private recover = (): void => this.setState({ failed: false, error: undefined });

  render(): ReactNode {
    if (!this.state.failed) return this.props.children;
    const { fallback } = this.props;
    return typeof fallback === 'function' ? fallback(this.recover) : (fallback ?? null);
  }
}

/** The report a boundary writes, for a caller that has an error and no boundary around it (a route's error screen). */
export function reportRenderCrash(boundary: string, error: unknown, componentStack?: string): void {
  Logger.error('app.render_crash', { boundary, message: messageOf(error), componentStack, error });
  void drainAllBufferedSinks();
}

/**
 * Hands an error from an event handler, a timer or a library's own callback to the nearest boundary: an error caught
 * outside rendering reaches no boundary by itself, and this throws it where one will.
 */
export function useRaise(): (error: unknown) => void {
  const [, setState] = useState<void>();
  return useCallback((error: unknown) => {
    setState(() => {
      throw error;
    });
  }, []);
}

function messageOf(error: unknown): string {
  if (error instanceof Error) return error.message;
  if ((typeof error === 'object' && error !== null) || typeof error === 'function') return Object.prototype.toString.call(error);
  return String(error);
}
