import { Logger } from '@lib/logging';
import { defaultSkinForEnv, registerSkinSwitchHandler, setBootSkin, type SkinId } from '@lib/skin';

export const BOOT_SKIN_STORAGE_KEY = 'mla.activeSkin';

export function parseSkinId(raw: string | null | undefined): SkinId | null {
  if (raw === 'tamagui' || raw === 'orca') return raw;
  return null;
}

export interface WebBootSkinDeps {
  search?: string;
  readStorage?: (key: string) => string | null;
  writeStorage?: (key: string, value: string) => void;
  reload?: () => void;
  defaultSkin?: SkinId;
}

export function resolveWebBootSkin(deps: WebBootSkinDeps = {}): SkinId {
  const search = deps.search ?? (typeof window !== 'undefined' ? window.location.search : '');
  if (search) {
    const querySkin = parseSkinId(new URLSearchParams(search).get('skin'));
    if (querySkin) return querySkin;
  }
  try {
    const read =
      deps.readStorage ??
      (typeof localStorage !== 'undefined' ? (key: string) => localStorage.getItem(key) : undefined);
    const stored = parseSkinId(read?.(BOOT_SKIN_STORAGE_KEY));
    if (stored) return stored;
  } catch (error) {
    Logger.withError(error).warn('shell.boot_skin.web_read_failed');
  }
  return deps.defaultSkin ?? defaultSkinForEnv(process.env.EXPO_PUBLIC_SKIN);
}

export function persistAndReloadWebSkin(next: SkinId, deps: WebBootSkinDeps = {}): void {
  try {
    const write =
      deps.writeStorage ??
      (typeof localStorage !== 'undefined' ? (key: string, value: string) => localStorage.setItem(key, value) : undefined);
    write?.(BOOT_SKIN_STORAGE_KEY, next);
  } catch (error) {
    Logger.withError(error).warn('shell.boot_skin.web_write_failed');
  }
  if (deps.reload) {
    deps.reload();
    return;
  }
  if (typeof window !== 'undefined' && typeof window.location?.reload === 'function') {
    window.location.reload();
  }
}

let initializedBootSkin: SkinId | null = null;

export function resolveBootSkin(): SkinId {
  if (initializedBootSkin) return initializedBootSkin;
  const resolved = resolveWebBootSkin();
  initializedBootSkin = resolved;
  setBootSkin(resolved);
  registerSkinSwitchHandler((next) => {
    persistAndReloadWebSkin(next);
  });
  return resolved;
}
