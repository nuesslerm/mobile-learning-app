import { tracedPort } from '@lib/tracing';
import { overrideKey, useDependencyOverrides } from '@lib/app-di';
import { ContextBoundary } from '@lib/app-platform';
import { QueryClientProvider } from '@tanstack/react-query';
import { useMemo, type ReactNode } from 'react';
import { createJSONStorage } from 'zustand/middleware';

import { createExpoTamilAudio } from '../data/lessons/audio';
import { curriculum } from '../data/lessons/curriculum';
import { createFlashCardProgress } from '../data/progress/flashCards';
import { createCourseProgress } from '../data/progress/courseProgress';
import { createDeviceStorage } from '../data/progress/deviceStorage';
import { createSnapshotStorage } from '../data/progress/snapshotStorage';
import { createWritingStorage } from '../data/progress/writingStorage';
import type { TamilWritingPorts } from '../domain/ports';
import { TamilWritingPortsProvider } from '../state/ports';
import { createTamilQueryClient } from '../state/queryClient';
import { useTamilProgressStore } from '../state/tamilProgressStore';

export const TAMIL_WRITING_OVERRIDES = overrideKey<TamilWritingPorts>('tamilWriting');

const storage = createSnapshotStorage(tracedPort(createDeviceStorage(), 'device_storage'));
const flashCards = createFlashCardProgress(storage);
const courseProgress = createCourseProgress(storage);

useTamilProgressStore.persist.setOptions({ storage: createJSONStorage(() => createWritingStorage(storage)) });

export function createDefaultPorts(overrides: Partial<TamilWritingPorts> = {}): TamilWritingPorts {
  return {
    flashCards: tracedPort(overrides.flashCards ?? flashCards, 'flash_cards'),
    curriculum: tracedPort(overrides.curriculum ?? curriculum, 'curriculum'),
    courseProgress: tracedPort(overrides.courseProgress ?? courseProgress, 'course_progress'),
    audio: overrides.audio ?? createExpoTamilAudio(),
  };
}

export function TamilWritingContainer({ children }: { children: ReactNode }) {
  const overrides = useDependencyOverrides(TAMIL_WRITING_OVERRIDES);
  // PROBE
  const { ports, client } = useMemo(() => ({ ports: createDefaultPorts(overrides), client: createTamilQueryClient() }), [overrides]);
  return (
    <ContextBoundary name="tamil-writing">
      <QueryClientProvider client={client}>
        <TamilWritingPortsProvider value={ports}>{children}</TamilWritingPortsProvider>
      </QueryClientProvider>
    </ContextBoundary>
  );
}
