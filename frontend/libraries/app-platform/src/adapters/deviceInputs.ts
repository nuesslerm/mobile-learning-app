export type DeviceFile = { uri: string; mime: string };
export type DeviceRecording = {
  stop: () => Promise<DeviceFile>;
  cancel: () => Promise<void>;
};
export type DeviceInputs = {
  record: () => Promise<DeviceRecording>;
  pick: (source: 'camera' | 'photos' | 'video') => Promise<DeviceFile[]>;
  paste: () => Promise<{ text: string } | { image: DeviceFile }>;
};

export class InputError extends Error {}
