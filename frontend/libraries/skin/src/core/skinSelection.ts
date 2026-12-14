import { useSyncExternalStore } from 'react';

export type SkinId = 'tamagui' | 'orca' | 'rn' | 'shadcn';

export const ALL_SKINS: readonly SkinId[] = ['tamagui', 'orca', 'rn', 'shadcn'] as const;

export const DESIGN_LABELS: Record<SkinId, string> = {
  tamagui: 'App',
  orca: 'Orca',
  rn: 'React Native',
  shadcn: 'shadcn',
};

export function defaultSkinForEnv(rawSkin: string | undefined): SkinId {
  return ALL_SKINS.find((skin) => skin === rawSkin) ?? 'tamagui';
}

export function availableSkinsForBuild(options: {
  dev: boolean;
  deviceLab: boolean;
  buildSkin: SkinId;
}): readonly SkinId[] {
  return options.dev || options.deviceLab ? ALL_SKINS : [options.buildSkin];
}

let bootSkin: SkinId = 'tamagui';
let switchHandler: ((next: SkinId) => void | Promise<void>) | null = null;
let pendingSwitch = Promise.resolve();
const listeners = new Set<() => void>();

function notify(): void {
  for (const listener of listeners) listener();
}

export function getBootSkin(): SkinId {
  return bootSkin;
}

export function setBootSkin(next: SkinId): void {
  if (bootSkin === next) return;
  bootSkin = next;
  notify();
}

export function resetSkinSelection(next: SkinId = 'tamagui'): void {
  bootSkin = next;
  notify();
}

export function registerSkinSwitchHandler(handler: ((next: SkinId) => void | Promise<void>) | null): void {
  switchHandler = handler;
}

export function switchAppSkin(next: SkinId): Promise<void> {
  const change = pendingSwitch.then(async () => {
    if (getBootSkin() === next) return;
    await switchHandler?.(next);
    setBootSkin(next);
  });
  pendingSwitch = change.catch(() => undefined);
  return change;
}

export function subscribeSkinSelection(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

export function useSkinSelection(): SkinId {
  return useSyncExternalStore(subscribeSkinSelection, getBootSkin, getBootSkin);
}
