import type { ColorScheme, DeviceOrientation, DevicePreset, FrameStyle } from '@lib/device-frame';

export * from '@lib/device-frame';

export type ShellStatus = {
  device: DevicePreset;
  orientation: DeviceOrientation;
  colorScheme: ColorScheme;
  targetUrl: string;
  keyboardVisible: boolean;
  lastError: string | null;
};

export type ShellBridge = {
  setDevice(preset: DevicePreset, orientation?: DeviceOrientation): boolean;
  setColorScheme(scheme: ColorScheme): boolean;
  setTarget(url: string): boolean;
  toggleKeyboard(visible?: boolean): void;
  getStatus(): ShellStatus;
  sendKey(key: string): void;
};

export type ShellInternal = {
  drainKeyQueue(): string | null;
};

export type ShellInstance = {} & ShellBridge & ShellInternal;

export type ShellState = {
  device: DevicePreset;
  orientation: DeviceOrientation;
  colorScheme: ColorScheme;
  frame: FrameStyle;
  /** False hides the caption under the screen, for clean screenshots. */
  chrome: boolean;
  targetUrl: string;
  keyboardVisible: boolean;
  keyQueue: string[];
  lastError: string | null;
};
