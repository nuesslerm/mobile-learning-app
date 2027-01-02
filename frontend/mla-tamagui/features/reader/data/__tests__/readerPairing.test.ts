import { afterEach, expect, it, vi } from 'vitest';
import { restore } from '../rca';

const io = vi.hoisted(() => ({ get: vi.fn(), save: vi.fn(), request: vi.fn() }));
vi.mock('react-native', () => ({ Platform: { OS: 'ios' } }));
vi.mock('../deviceModules', () => ({
  secureStore: async () => ({ getItemAsync: io.get, setItemAsync: io.save }),
}));
vi.mock('@lib/tracing', () => ({ tracedFetchInternal: io.request }));
vi.mock('../media', () => ({ readBytes: vi.fn() }));

const origin = 'https://reader.example.org';
const saved = { url: 'https://mac.example.ts.net:33889', token: 'private', scope: 'device' };
afterEach(() => vi.resetAllMocks());

it('Given a private device, when RCA confirms the new origin, then store a scoped credential and keep the journal', async () => {
  io.get.mockResolvedValue(JSON.stringify(saved));
  io.request.mockResolvedValue({ ok: true, json: async () => ({ origin, token: 'scoped' }) });
  const result = await restore(origin);
  expect(result).toEqual({ ...saved, url: origin, token: 'scoped' });
  expect(io.request).toHaveBeenCalledExactlyOnceWith(saved.url + '/agent/v1/pair/reader', expect.objectContaining({ redirect: 'error' }));
  expect(io.save).toHaveBeenCalledWith(expect.anything(), JSON.stringify(result), expect.anything());
});

it('Given a different origin, when restoring a local device, then keep the old token private', async () => {
  const local = 'http://127.0.0.1:33891';
  io.get.mockResolvedValue(JSON.stringify({ ...saved, url: local }));
  io.request.mockResolvedValue({ ok: true, json: async () => ({ origin: 'https://different.invalid' }) });
  expect(await restore(origin)).toBeUndefined();
  expect(io.request).toHaveBeenCalledExactlyOnceWith(local + '/agent/v1/pair/origin', expect.objectContaining({ method: 'GET' }));
  expect(io.save).not.toHaveBeenCalled();
});

it('Given a paired public device, when reopened, then use secure storage without repeating enrollment', async () => {
  const device = { ...saved, url: origin, token: 'scoped' };
  io.get.mockResolvedValue(JSON.stringify(device));
  expect(await restore(origin)).toEqual(device);
  expect(io.request).not.toHaveBeenCalled();
});
