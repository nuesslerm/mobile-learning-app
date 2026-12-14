export type BuoyEnv = { os: string; deviceLab: string | undefined; dev: boolean; appEnv: string | undefined; optOut?: string | undefined };

// Every native dev, staging and device-lab build carries Buoy, so a skin can be switched on any screen.
// EXPO_PUBLIC_BUOY=off leaves it out of a build a test reads through the accessibility tree or measures for performance.
export const isBuoyEnabled = ({ os, deviceLab, dev, appEnv, optOut }: BuoyEnv): boolean =>
  os !== 'web' && optOut !== 'off' && (dev || deviceLab === '1' || appEnv === 'staging');
