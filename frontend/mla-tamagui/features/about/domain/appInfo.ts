export const REPOSITORY_URL = 'https://github.com/nuesslerm/mobile-learning-app';
export const LICENCES_URL = `${REPOSITORY_URL}/blob/main/LICENSE`;
export const NOT_AVAILABLE = 'not available in this build';

export type AppInfo = {
  version: string | null;
  channel: string | null;
};

export function formatAppInfoValue(value: string | null | undefined): string {
  return value?.trim() ? value : NOT_AVAILABLE;
}
