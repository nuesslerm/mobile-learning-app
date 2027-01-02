import { SizableText, XStack, YStack, styled } from '@lib/tamagui-design-system/primitives';

// The skin's layout as styled() variants: a screen imports these statically, so Tamagui's compiler can flatten each box.
// Kept apart from the other entries on purpose: the compiler evaluates this module at build time, and it must load nothing else.
// The steps are the design system's space tokens 1 to 5, the numbers the other points the contract's `Space` allows: a variant drops a value it does not list.
// A variant named like a style prop names that prop in full: its shorthand expands back to the variant and the value is lost.
const layout = {
  variants: {
    gap: { none: { gap: 0 }, xs: { gap: '1' }, sm: { gap: '2' }, md: { gap: '3' }, lg: { gap: '4' }, xl: { gap: '5' }, 4: { gap: 4 }, 6: { gap: 6 }, 10: { gap: 10 }, 14: { gap: 14 }, 18: { gap: 18 }, 32: { gap: 32 } },
    padding: { none: { padding: 0 }, xs: { padding: '1' }, sm: { padding: '2' }, md: { padding: '3' }, lg: { padding: '4' }, xl: { padding: '5' }, 4: { padding: 4 }, 6: { padding: 6 }, 10: { padding: 10 }, 14: { padding: 14 }, 18: { padding: 18 }, 32: { padding: 32 } },
    paddingX: { none: { px: 0 }, xs: { px: '1' }, sm: { px: '2' }, md: { px: '3' }, lg: { px: '4' }, xl: { px: '5' }, 4: { px: 4 }, 6: { px: 6 }, 10: { px: 10 }, 14: { px: 14 }, 18: { px: 18 }, 32: { px: 32 } },
    paddingY: { none: { py: 0 }, xs: { py: '1' }, sm: { py: '2' }, md: { py: '3' }, lg: { py: '4' }, xl: { py: '5' }, 4: { py: 4 }, 6: { py: 6 }, 10: { py: 10 }, 14: { py: 14 }, 18: { py: 18 }, 32: { py: 32 } },
    paddingTop: { none: { paddingTop: 0 }, xs: { paddingTop: '1' }, sm: { paddingTop: '2' }, md: { paddingTop: '3' }, lg: { paddingTop: '4' }, xl: { paddingTop: '5' }, 4: { paddingTop: 4 }, 6: { paddingTop: 6 }, 10: { paddingTop: 10 }, 14: { paddingTop: 14 }, 18: { paddingTop: 18 }, 32: { paddingTop: 32 } },
    paddingBottom: { none: { paddingBottom: 0 }, xs: { paddingBottom: '1' }, sm: { paddingBottom: '2' }, md: { paddingBottom: '3' }, lg: { paddingBottom: '4' }, xl: { paddingBottom: '5' }, 4: { paddingBottom: 4 }, 6: { paddingBottom: 6 }, 10: { paddingBottom: 10 }, 14: { paddingBottom: 14 }, 18: { paddingBottom: 18 }, 32: { paddingBottom: 32 } },
    marginX: { none: { mx: 0 }, xs: { mx: '1' }, sm: { mx: '2' }, md: { mx: '3' }, lg: { mx: '4' }, xl: { mx: '5' }, 4: { mx: 4 }, 6: { mx: 6 }, 10: { mx: 10 }, 14: { mx: 14 }, 18: { mx: 18 }, 32: { mx: 32 } },
    marginTop: { none: { marginTop: 0 }, xs: { marginTop: '1' }, sm: { marginTop: '2' }, md: { marginTop: '3' }, lg: { marginTop: '4' }, xl: { marginTop: '5' }, 4: { marginTop: 4 }, 6: { marginTop: 6 }, 10: { marginTop: 10 }, 14: { marginTop: 14 }, 18: { marginTop: 18 }, 32: { marginTop: 32 } },
    marginBottom: { none: { marginBottom: 0 }, xs: { marginBottom: '1' }, sm: { marginBottom: '2' }, md: { marginBottom: '3' }, lg: { marginBottom: '4' }, xl: { marginBottom: '5' }, 4: { marginBottom: 4 }, 6: { marginBottom: 6 }, 10: { marginBottom: 10 }, 14: { marginBottom: 14 }, 18: { marginBottom: 18 }, 32: { marginBottom: 32 } },
    align: { start: { items: 'flex-start' }, center: { items: 'center' }, end: { items: 'flex-end' }, stretch: { items: 'stretch' } },
    // `distribute`, not `justify`: that is a shorthand of the design system, and a shorthand wins over a variant
    distribute: { start: { justify: 'flex-start' }, center: { justify: 'center' }, end: { justify: 'flex-end' }, between: { justify: 'space-between' } },
    fill: { true: { flex: 1 } },
    wrap: { true: { flexWrap: 'wrap' } },
    surface: { none: {}, base: { bg: 'background' }, group: { bg: 'color2' }, raised: { bg: 'color3' }, accent: { bg: 'blue9' }, onAccent: { bg: 'rgba(255,255,255,0.2)' }, done: { bg: 'green3' } },
    radius: { none: { rounded: 0 }, sm: { rounded: '2' }, md: { rounded: '4' }, lg: { rounded: '6' }, pill: { rounded: '10' } },
    bordered: { true: { borderWidth: 1, borderColor: 'border-color' } },
  },
} as const;

export const Row = styled(XStack, layout);
export const Stack = styled(YStack, layout);

// Static twin of the skin's Text (layout.tsx): a screen's <Text> flattens when its variants are styled() variants, not spreads.
export const Text = styled(SizableText, {
  color: 'color',
  variants: {
    variant: {
      body: { size: '5' },
      title: { size: '10', fontWeight: '700' },
      heading: { size: '8', fontWeight: '600' },
      large: { size: '6', fontWeight: '600' },
      small: { size: '3', fontWeight: '500' },
      muted: { size: '3', color: 'color11' },
      strong: { fontWeight: '600' },
      code: { size: '3', fontFamily: 'Menlo, Courier, monospace' },
    },
    tone: { default: {}, muted: { color: 'color11' }, onAccent: { color: 'white' }, onColor: { color: 'white' }, danger: { color: 'red10' } },
    caps: { true: { textTransform: 'uppercase', letterSpacing: 0.5 } },
    dimmed: { true: { opacity: 0.85 } },
    grow: { true: { flex: 1 } },
    marginX: { none: { mx: 0 }, xs: { mx: '1' }, sm: { mx: '2' }, md: { mx: '3' }, lg: { mx: '4' }, xl: { mx: '5' }, 4: { mx: 4 }, 6: { mx: 6 }, 10: { mx: 10 }, 14: { mx: 14 }, 18: { mx: 18 }, 32: { mx: 32 } },
    marginTop: { none: { marginTop: 0 }, xs: { marginTop: '1' }, sm: { marginTop: '2' }, md: { marginTop: '3' }, lg: { marginTop: '4' }, xl: { marginTop: '5' }, 4: { marginTop: 4 }, 6: { marginTop: 6 }, 10: { marginTop: 10 }, 14: { marginTop: 14 }, 18: { marginTop: 18 }, 32: { marginTop: 32 } },
    marginBottom: { none: { marginBottom: 0 }, xs: { marginBottom: '1' }, sm: { marginBottom: '2' }, md: { marginBottom: '3' }, lg: { marginBottom: '4' }, xl: { marginBottom: '5' }, 4: { marginBottom: 4 }, 6: { marginBottom: 6 }, 10: { marginBottom: 10 }, 14: { marginBottom: 14 }, 18: { marginBottom: 18 }, 32: { marginBottom: 32 } },
  },
  defaultVariants: { variant: 'body' },
} as const);
