export { renderScreen, FlowProviders, type RenderScreenOptions } from './adapters/render';
export { renderRoute, type RenderRouteOptions } from './adapters/route';
export { createFlowApp, type FlowApp } from './adapters/flowApp';
export { createRenderProfile, type RenderProfile } from './adapters/profiler';
export { defineRouteBudgets, type RouteBudget } from './adapters/routeBudgets';
export { startLeakProbe, type LeakProbe } from './adapters/leakProbe';
export { hydrationErrors } from './adapters/hydration';
export { setLiquidGlass, resetLiquidGlass } from './adapters/glass';
export { setReducedMotion, resetReducedMotion } from './adapters/reducedMotion';
export {
  createSession,
  screenshot,
  type FlowSession,
} from './adapters/interactions/session';
export type {
  StrokePoint,
  StrokeTransform,
  StrokeUnits,
} from '@lib/gesture-geometry';
export { setSafeAreaDevice, resetSafeArea, type FlowSafeAreaDevice } from './adapters/safeArea';
export {
  routerHarness,
  resetRouterHarness,
  setStackHeadersRendered,
  navigationTheme,
  type NavigationThemeValue,
  type RouterHarness,
  type RouterCall,
} from './adapters/router';
export { drawerNavigationContext, flowRouterState } from './adapters/flowRouterState';
export { storageHarness, resetStorageHarness, type StorageHarness } from './adapters/storage';
export { createFakeAudioRecorder, type FakeAudioRecorder } from './adapters/doubles/fakeAudioRecorder';
export {
  createFakeVoiceEditTransport,
  type FakeVoiceEditTransport,
} from './adapters/doubles/fakeVoiceEditTransport';
export { screen, within, waitFor, act, fireEvent, renderHook } from '@testing-library/react';
export { default as userEvent } from '@testing-library/user-event';
export { mountedCodeEditor, type FlowCodeEditor } from './adapters/interactions/editor';
export { breakAt, logAt, type DebugOptions, type DebugProbe, type Frame, type Stop } from './adapters/debugger';
export { expectWarning } from './adapters/vitest/warningGate';

/** The skin this run was made for, as a build is made for one: `FLOW_SKIN`, Tamagui unless it names another. A test of one skin's own chrome runs only under it. */
export const flowSkin: 'tamagui' | 'orca' | 'rn' | 'shadcn' = (['orca', 'rn', 'shadcn'] as const).find((skin) => skin === process.env.FLOW_SKIN) ?? 'tamagui';
