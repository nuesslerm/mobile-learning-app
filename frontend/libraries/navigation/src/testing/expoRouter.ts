// Stands in for expo-router in this library's tests (the alias in vitest.config.ts): a router whose calls a test programs and reads back.
import { vi } from 'vitest';

export const router = { canGoBack: vi.fn<() => boolean>(), back: vi.fn<() => void>(), replace: vi.fn<(href: unknown) => void>() };
