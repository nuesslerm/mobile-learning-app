import { Logger } from '@lib/logging';
import { defaultSkinForEnv, registerSkinSwitchHandler, setBootSkin, type SkinId } from '@lib/skin';
import { File, Paths } from 'expo-file-system';
import * as Updates from 'expo-updates';
import { DevSettings } from 'react-native';

const SKIN_FILENAME = 'mla-active-skin.txt';

export function parseSkinId(raw: string | null | undefined): SkinId | null {
  const trimmed = raw?.trim();
  if (trimmed === 'tamagui' || trimmed === 'orca') return trimmed;
  return null;
}

export interface NativeBootSkinDeps {
  readTextSync?: () => string | null;
  writeText?: (value: string) => Promise<void>;
  reload?: () => Promise<void> | void;
  defaultSkin?: SkinId;
}

function defaultReadTextSync(): string | null {
  const file = new File(Paths.document, SKIN_FILENAME);
  return file.exists ? file.textSync() : null;
}

async function defaultWriteText(value: string): Promise<void> {
  const file = new File(Paths.document, SKIN_FILENAME);
  await file.write(value);
}

async function defaultReload(): Promise<void> {
  if (Updates.isEnabled) {
    await Updates.reloadAsync();
    return;
  }
  DevSettings.reload();
}

export function resolveNativeBootSkin(deps: NativeBootSkinDeps = {}): SkinId {
  try {
    const raw = (deps.readTextSync ?? defaultReadTextSync)();
    const parsed = parseSkinId(raw);
    if (parsed) return parsed;
  } catch (error) {
    Logger.withError(error).warn('shell.boot_skin.read_failed');
  }
  return deps.defaultSkin ?? defaultSkinForEnv(process.env.EXPO_PUBLIC_SKIN);
}

export async function persistAndReloadNativeSkin(next: SkinId, deps: NativeBootSkinDeps = {}): Promise<void> {
  try {
    await (deps.writeText ?? defaultWriteText)(next);
  } catch (error) {
    Logger.withError(error).warn('shell.boot_skin.write_failed');
  }
  await (deps.reload ?? defaultReload)();
}

let initializedBootSkin: SkinId | null = null;

export function resolveBootSkin(): SkinId {
  if (initializedBootSkin) return initializedBootSkin;
  const resolved = resolveNativeBootSkin();
  initializedBootSkin = resolved;
  setBootSkin(resolved);
  registerSkinSwitchHandler((next) => persistAndReloadNativeSkin(next));
  return resolved;
}
