import { Logger } from '@lib/logging';
import { useSyncExternalStore } from 'react';
import { View } from 'react-native';

import type { MascotStripProps } from '../../mascot/MascotCanvas';
import { MASCOT_POSES, MASCOT_STYLES, type MascotPose, type MascotStyle } from '../../mascot/rig';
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
  celebrating: 'Celebrating',
  thinking: 'Thinking',
  sleepy: 'Sleepy',
  oops: 'Oops',
  peeking: 'Peeking',
  landing: 'Landing',
  leaning: 'Leaning',
};

const STYLE_LABELS: Record<MascotStyle, string> = { vector: 'Vector', rendered: 'Rendered' };

/** The poses in rows that fit a phone: five a row in the lineup, three a row at the large size. */
const rows = (size: number) => Array.from({ length: Math.ceil(MASCOT_POSES.length / size) }, (_, i) => MASCOT_POSES.slice(i * size, i * size + size));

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
              {rows(5).map((row, i) => (
                <MascotStrip key={row[0]} mascot={rig.id} poses={row} size={52} gap={4} testID={i === 0 ? `ShowcaseMascots-${rig.id}-Strip` : `ShowcaseMascots-${rig.id}-Strip-${i}`} />
              ))}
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
          {MASCOT_STYLES.map((look) => (
            <skin.Stack key={look} gap="xs">
              <skin.Text variant="strong">{STYLE_LABELS[look]}</skin.Text>
              {rows(3).map((row) => (
                <skin.Stack key={row[0]} gap="xs">
                  <MascotStrip mascot={id} poses={row} look={look} size={96} gap={12} testID={`ShowcaseMascot-${id}-${look}-${row[0]}`} />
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
