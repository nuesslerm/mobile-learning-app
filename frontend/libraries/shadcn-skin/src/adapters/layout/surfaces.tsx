import type { AdmonitionProps, CardContentProps, CardHeaderProps, CardProps, InsetGroupProps, ListItemProps, StatTileProps } from '@lib/skin';
import { Children, Fragment } from 'react';
import { Pressable, StyleSheet, Text, View } from 'react-native';

import { shadcnPalettes, shadcnRadii, useShadcnScheme } from '../theme/palette';
import { Icon, space } from './layout';

// a status color at 12 percent, as two hex digits after it: the wash behind something that color speaks for
export const WASH = '1f';

const LOOK = {
  card: (c: { bgBase: string; borderSubtle: string }) => ({ backgroundColor: c.bgBase, borderWidth: 1, borderColor: c.borderSubtle }),
  group: (c: { bgBase: string; borderSubtle: string }) => ({ backgroundColor: c.bgBase, borderWidth: 1, borderColor: c.borderSubtle, borderRadius: 10 }),
  rowRadius: 8,
  note: (c: { bgBase: string; borderSubtle: string }, ink: string) => ({ backgroundColor: c.bgBase, borderWidth: 1, borderColor: ink, borderRadius: 8 }),
};

function useColors() {
  return shadcnPalettes[useShadcnScheme()];
}

export function Card(props: CardProps) {
  const colors = useColors();
  const tone = props.tone ?? 'default';
  const surface = { default: LOOK.card(colors), accent: LOOK.card(colors), danger: { backgroundColor: colors.statusRed + WASH }, warning: { backgroundColor: colors.statusAmber + WASH } }[tone];
  return (
    <View testID={props.testID} style={[styles.card, surface, { gap: space(props.gap) ?? 8 }, tone === 'accent' && { borderWidth: 1, borderColor: colors.accentBlue }]}>
      {props.children}
    </View>
  );
}

export function CardHeader(props: CardHeaderProps) {
  return <View style={styles.cardHeader}>{props.children}</View>;
}

export function CardContent(props: CardContentProps) {
  return <View style={{ gap: space(props.gap) ?? 8 }}>{props.children}</View>;
}

export function ListItem(props: ListItemProps) {
  const colors = useColors();
  const look = (pressed: boolean) => [
    styles.row,
    props.variant !== 'grouped' && LOOK.card(colors),
    props.variant !== 'grouped' && { borderRadius: LOOK.rowRadius },
    (pressed || props.selected) && { backgroundColor: colors.translucentFill },
    props.disabled && styles.disabled,
  ];
  const content = (
    <>
      <View style={styles.rowBody}>{props.children}</View>
      {props.showChevron ? <Icon name="chevron-right" size={16} tone="muted" /> : null}
    </>
  );
  if (!props.onPress)
    return (
      <View testID={props.testID} style={look(false)}>
        {content}
      </View>
    );
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={props.accessibilityLabel}
      accessibilityState={{ selected: !!props.selected, disabled: !!props.disabled }}
      disabled={props.disabled}
      onPress={props.onPress}
      testID={props.testID}
      style={({ pressed }) => look(pressed)}
    >
      {content}
    </Pressable>
  );
}

export function InsetGroup(props: InsetGroupProps) {
  const colors = useColors();
  const solid = props.surface !== 'transparent';
  return (
    <View testID={props.testID} style={[styles.group, solid && LOOK.group(colors), props.inset !== false && styles.inset]}>
      {Children.toArray(props.children).map((row, index) => (
        <Fragment key={index}>
          {index > 0 ? <View style={{ height: StyleSheet.hairlineWidth, marginLeft: props.separatorInset ?? 16, backgroundColor: colors.borderSubtle }} /> : null}
          {row}
        </Fragment>
      ))}
    </View>
  );
}

export function StatTile(props: StatTileProps) {
  const colors = useColors();
  return (
    <View testID="StatTile-Root" style={[styles.tile, LOOK.card(colors), { borderWidth: 1, borderColor: colors.borderSubtle }]}>
      <Icon name={props.icon} size={18} tone="accent" />
      <Text style={[styles.tileValue, { color: colors.textPrimary }]}>{props.value}</Text>
      <Text style={[styles.tileLabel, { color: colors.textMuted }]}>{props.label}</Text>
    </View>
  );
}

export function Admonition(props: AdmonitionProps) {
  const colors = useColors();
  const ink = { info: colors.accentBlue, success: colors.statusGreen, warning: colors.statusAmber, error: colors.statusRed }[props.variant];
  return (
    <View testID={props.testID} accessibilityRole={props.variant === 'error' ? 'alert' : undefined} style={[styles.note, LOOK.note(colors, ink)]}>
      {props.title ? <Text style={[styles.noteTitle, { color: colors.textPrimary }]}>{props.title}</Text> : null}
      {typeof props.children === 'string' ? <Text style={[styles.noteBody, { color: colors.textSecondary }]}>{props.children}</Text> : props.children}
    </View>
  );
}

const styles = StyleSheet.create({
  card: { padding: 14, borderRadius: shadcnRadii.surface },
  cardHeader: { gap: 2 },
  row: { flexDirection: 'row', alignItems: 'center', minHeight: 48, paddingHorizontal: 16, paddingVertical: 10 },
  rowBody: { flex: 1, gap: 2 },
  disabled: { opacity: 0.5 },
  group: { overflow: 'hidden' },
  inset: { marginHorizontal: 16 },
  tile: { flex: 1, gap: 4, padding: 14, borderRadius: shadcnRadii.surface },
  tileValue: { fontSize: 24, fontWeight: '700' },
  tileLabel: { fontSize: 13 },
  note: { gap: 4, padding: 12 },
  noteTitle: { fontSize: 15, fontWeight: '600' },
  noteBody: { fontSize: 14, lineHeight: 20 },
});
