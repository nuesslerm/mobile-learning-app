export type BuoyEnv = { os: string; deviceLab: string | undefined; dev: boolean; appEnv: string | undefined };

// Every native dev, staging and device-lab build carries Buoy, so a skin can be switched on any screen.
export const isBuoyEnabled = ({ os, deviceLab, dev, appEnv }: BuoyEnv): boolean =>
  os !== 'web' && (dev || deviceLab === '1' || appEnv === 'staging');
