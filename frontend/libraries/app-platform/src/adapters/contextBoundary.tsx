import React, { type ReactNode } from 'react';

import { FailureNotice } from './failureNotice';
import { ReportingBoundary } from './reportingBoundary';

/**
 * The error boundary of one context: a feature's container, a provider, an overlay. A throw while it builds its value or
 * renders is reported as `app.render_crash` named `context:<name>` and stops at this scope. An `optional` context (an
 * overlay, a toast host) leaves a hole and the app goes on; a required one shows a retry notice in its place.
 */
export function ContextBoundary({ name, optional = false, children }: { name: string; optional?: boolean; children?: ReactNode }) {
  return (
    <ReportingBoundary name={`context:${name}`} fallback={optional ? null : (recover) => <FailureNotice onRetry={recover} />}>
      {children}
    </ReportingBoundary>
  );
}
