import { SizableText, XStack, YStack, styled } from '@lib/tamagui-design-system/primitives';

// The skin's layout as styled() variants: a screen imports these statically, so Tamagui's compiler can flatten each box.
// Kept apart from the other entries on purpose: the compiler evaluates this module at build time, and it must load nothing else.
// The steps are the design system's space tokens 1 to 5; a number is points a screen computed (a safe-area inset).
const layout = {
  variants: {
    gap: { none: { gap: 0 }, xs: { gap: '1' }, sm: { gap: '2' }, md: { gap: '3' }, lg: { gap: '4' }, xl: { gap: '5' }, ':number': (value: number) => ({ gap: value }) },
    padding: { none: { p: 0 }, xs: { p: '1' }, sm: { p: '2' }, md: { p: '3' }, lg: { p: '4' }, xl: { p: '5' }, ':number': (value: number) => ({ p: value }) },
    paddingX: { none: { px: 0 }, xs: { px: '1' }, sm: { px: '2' }, md: { px: '3' }, lg: { px: '4' }, xl: { px: '5' }, ':number': (value: number) => ({ px: value }) },
    paddingY: { none: { py: 0 }, xs: { py: '1' }, sm: { py: '2' }, md: { py: '3' }, lg: { py: '4' }, xl: { py: '5' }, ':number': (value: number) => ({ py: value }) },
    paddingTop: { none: { pt: 0 }, xs: { pt: '1' }, sm: { pt: '2' }, md: { pt: '3' }, lg: { pt: '4' }, xl: { pt: '5' }, ':number': (value: number) => ({ pt: value }) },
    paddingBottom: { none: { pb: 0 }, xs: { pb: '1' }, sm: { pb: '2' }, md: { pb: '3' }, lg: { pb: '4' }, xl: { pb: '5' }, ':number': (value: number) => ({ pb: value }) },
    marginX: { none: { mx: 0 }, xs: { mx: '1' }, sm: { mx: '2' }, md: { mx: '3' }, lg: { mx: '4' }, xl: { mx: '5' }, ':number': (value: number) => ({ mx: value }) },
    marginTop: { none: { mt: 0 }, xs: { mt: '1' }, sm: { mt: '2' }, md: { mt: '3' }, lg: { mt: '4' }, xl: { mt: '5' }, ':number': (value: number) => ({ mt: value }) },
    marginBottom: { none: { mb: 0 }, xs: { mb: '1' }, sm: { mb: '2' }, md: { mb: '3' }, lg: { mb: '4' }, xl: { mb: '5' }, ':number': (value: number) => ({ mb: value }) },
    align: { start: { items: 'flex-start' }, center: { items: 'center' }, end: { items: 'flex-end' }, stretch: { items: 'stretch' } },
    // `fill` and `distribute`, not `grow` and `justify`: those two are shorthands of the design system, and a shorthand wins over a variant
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
    tone: { default: {}, muted: { color: 'color11' }, onAccent: { color: 'white' }, danger: { color: 'red10' } },
    caps: { true: { textTransform: 'uppercase', letterSpacing: 0.5 } },
    dimmed: { true: { opacity: 0.85 } },
    grow: { true: { flex: 1 } },
    marginX: { none: { mx: 0 }, xs: { mx: '1' }, sm: { mx: '2' }, md: { mx: '3' }, lg: { mx: '4' }, xl: { mx: '5' }, ':number': (value: number) => ({ mx: value }) },
    marginTop: { none: { mt: 0 }, xs: { mt: '1' }, sm: { mt: '2' }, md: { mt: '3' }, lg: { mt: '4' }, xl: { mt: '5' }, ':number': (value: number) => ({ mt: value }) },
    marginBottom: { none: { mb: 0 }, xs: { mb: '1' }, sm: { mb: '2' }, md: { mb: '3' }, lg: { mb: '4' }, xl: { mb: '5' }, ':number': (value: number) => ({ mb: value }) },
  },
  defaultVariants: { variant: 'body' },
} as const);
