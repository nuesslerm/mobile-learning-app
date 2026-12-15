import { Logger } from '@lib/logging';
import { backTo } from '@lib/navigation';
import { Row, Stack } from '@lib/skin/layout';
import { Icon, InsetGroup, ListItem, ScreenHeader, ScreenScroll, Text } from '@lib/skin/ui';
import { availableMascotStyles, MASCOTS, MascotFigure, setMascotChoice, useMascotChoice, type MascotId, type MascotStyle } from '@lib/skin/mascot';

const STYLE_TITLES: Record<MascotStyle, string> = { vector: 'Vector', rendered: 'Rendered' };

/** Picks the mascot the agent's edge dock draws, from each set this build has; the dock follows the pick at once. */
export function MascotSettingsScreen() {
  const chosen = useMascotChoice();
  const styles = availableMascotStyles();

  return (
    <Stack fill surface="base" testID="MascotSettingsScreen">
      <ScreenHeader
        glass
        overContent
        testID="MascotSettingsScreenHeader"
        title="Mascot"
        onBack={() => {
          Logger.info('settings.mascot.back', { to: '/settings' });
          backTo('/settings');
        }}
      />
      <ScreenScroll underHeader testID="MascotSettingsScreen-ScrollView">
        <Text variant="muted" marginX="lg" testID="MascotSettingsScreen-Hint">
          The mascot at the screen edge opens the agent. Drag it to move it.
        </Text>
        {styles.map((style) => {
          const suffix = style === 'vector' ? '' : `-${style}`;
          return (
            <Stack key={style} gap="sm" testID={`MascotSettingsScreen-Set-${style}`}>
              {styles.length > 1 ? (
                <Text variant="muted" caps marginX="lg">
                  {STYLE_TITLES[style]}
                </Text>
              ) : null}
              <InsetGroup testID={`MascotSettingsScreen-Choices${suffix}`}>
                {MASCOTS.map((rig) => {
                  const picked = rig.id === chosen.id && style === chosen.style;
                  return (
                    <ListItem
                      key={rig.id}
                      variant="grouped"
                      selected={picked}
                      accessibilityLabel={`${rig.name}, ${STYLE_TITLES[style]}${picked ? ', chosen' : ''}`}
                      onPress={() => {
                        Logger.info('settings.mascot.changed', { from: `${chosen.style}:${chosen.id}`, to: `${style}:${rig.id}` });
                        setMascotChoice({ style, id: rig.id as MascotId });
                      }}
                      testID={`MascotSettingsScreen-Choice-${rig.id}${suffix}`}
                    >
                      <Row align="center" gap="md" fill testID={`MascotSettingsScreen-Choice-${rig.id}${suffix}-Content`}>
                        <MascotFigure mascot={rig.id} look={style} pose="waving" size={52} />
                        <Stack fill gap="xs">
                          <Text variant="strong">{rig.name}</Text>
                          <Text variant="muted">{rig.blurb}</Text>
                        </Stack>
                        {picked ? <Icon name="check" size={18} tone="accent" testID={`MascotSettingsScreen-Check-${rig.id}${suffix}`} /> : null}
                      </Row>
                    </ListItem>
                  );
                })}
              </InsetGroup>
            </Stack>
          );
        })}
      </ScreenScroll>
    </Stack>
  );
}
