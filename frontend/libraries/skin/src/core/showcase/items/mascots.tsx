import { Logger } from '@lib/logging';
import { useSyncExternalStore } from 'react';
import { View } from 'react-native';

import type { MascotStripProps } from '../../mascot/MascotCanvas';
import { MASCOT_POSES, type MascotPose } from '../../mascot/rig';
import { MASCOTS } from '../../mascot/rigs';
import { useSkin } from '../../SkinContext';
import { ShowcaseCompare } from '../showcaseEnv';

// The skin barrel lists these items; Skia is imported once a mascot item shows, never by every consumer of the barrel.
let loadedFigure: typeof import('../../mascot/figure') | null = null;
let loading: Promise<void> | null = null;
const listeners = new Set<() => void>();
const subscribe = (listener: () => void) => {
  listeners.add(listener);
  loading ??= import('../../mascot/figure')
    .then((module) => {
      loadedFigure = module;
      listeners.forEach((notify) => notify());
    })
    .catch((cause: unknown) => Logger.withError(cause).warn('skin.showcase.mascot_load_failed'));
  return () => void listeners.delete(listener);
};

function MascotStrip(props: MascotStripProps) {
  const loaded = useSyncExternalStore(subscribe, () => loadedFigure, () => null);
  return loaded ? <loaded.MascotStrip {...props} /> : <View style={{ height: props.size }} testID={props.testID} />;
}

const POSE_LABELS: Record<MascotPose, string> = {
  docked: 'Docked',
  waving: 'Waving',
  dangling: 'Dangling',
  'needs-you': 'Needs you',
  working: 'Working',
  idle: 'Idle',
};

/** All five in every pose, one row each, at the size the edge dock draws them. */
export function MascotLineupItem() {
  const skin = useSkin();
  return (
    <ShowcaseCompare
      itemId="mascots"
      testID="ShowcaseMascots"
      preview={
        <skin.Stack gap="sm">
          {MASCOTS.map((rig) => (
            <skin.Stack key={rig.id} gap="xs" testID={`ShowcaseMascots-${rig.id}`}>
              <skin.Text variant="strong">{rig.name}</skin.Text>
              <MascotStrip mascot={rig.id} poses={MASCOT_POSES} size={52} gap={4} testID={`ShowcaseMascots-${rig.id}-Strip`} />
            </skin.Stack>
          ))}
        </skin.Stack>
      }
    />
  );
}

function MascotPosesItem({ id }: { id: string }) {
  const skin = useSkin();
  const rig = MASCOTS.find((entry) => entry.id === id)!;
  return (
    <ShowcaseCompare
      itemId={`mascot-${id}`}
      testID={`ShowcaseMascot-${id}`}
      preview={
        <skin.Stack gap="sm">
          <skin.Text variant="muted">{rig.blurb}</skin.Text>
          {[MASCOT_POSES.slice(0, 3), MASCOT_POSES.slice(3)].map((row) => (
            <skin.Stack key={row[0]} gap="xs">
              <MascotStrip mascot={id} poses={row} size={96} gap={12} testID={`ShowcaseMascot-${id}-${row[0]}`} />
              <skin.Row gap="sm">
                {row.map((pose) => (
                  <View key={pose} style={{ width: 96, alignItems: 'center' }}>
                    <skin.Text variant="small">{POSE_LABELS[pose]}</skin.Text>
                  </View>
                ))}
              </skin.Row>
            </skin.Stack>
          ))}
        </skin.Stack>
      }
    />
  );
}

export const MASCOT_POSE_ITEMS = MASCOTS.map((rig) => ({
  id: `mascot-${rig.id}`,
  title: rig.name,
  Component: () => <MascotPosesItem id={rig.id} />,
}));
