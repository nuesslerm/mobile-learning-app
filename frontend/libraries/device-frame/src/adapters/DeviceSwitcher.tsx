import { COLOR_SCHEMES, DEVICE_REGISTRY, getDeviceSpecById, type ColorScheme, type DeviceOrientation, type DevicePreset } from '../core/deviceModel.js';

export type DeviceChoice = { device: DevicePreset; orientation: DeviceOrientation; colorScheme: ColorScheme };

type Props = { value: DeviceChoice; onChange: (next: DeviceChoice) => void };

export function DeviceSwitcher({ value, onChange }: Props) {
  const spec = getDeviceSpecById(value.device);
  const set = (patch: Partial<DeviceChoice>) => onChange({ ...value, ...patch });
  return (
    <div className="mcp-switcher" data-testid="mcp-switcher">
      <select
        aria-label="Device"
        value={value.device}
        onChange={(e) => {
          const next = getDeviceSpecById(e.target.value as DevicePreset);
          set({ device: next.id, orientation: next.supportsLandscape ? value.orientation : 'portrait' });
        }}
      >
        {DEVICE_REGISTRY.map((d) => (
          <option key={d.id} value={d.id}>
            {d.label}
          </option>
        ))}
      </select>
      <button
        type="button"
        aria-label="Rotate"
        disabled={!spec.supportsLandscape}
        onClick={() => set({ orientation: value.orientation === 'portrait' ? 'landscape' : 'portrait' })}
      >
        {value.orientation}
      </button>
      {COLOR_SCHEMES.map((scheme) => (
        <button key={scheme} type="button" aria-pressed={value.colorScheme === scheme} onClick={() => set({ colorScheme: scheme })}>
          {scheme}
        </button>
      ))}
    </div>
  );
}
