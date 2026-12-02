export type BuoyEnv = { os: string; deviceLab: string | undefined; dev: boolean; appEnv: string | undefined };

// A device-lab build is driven through the accessibility tree, and Buoy's overlay leaves only its own button in it on iOS.
export const isBuoyEnabled = ({ os, deviceLab, dev, appEnv }: BuoyEnv): boolean =>
  os !== 'web' && deviceLab !== '1' && (dev || appEnv === 'staging');
