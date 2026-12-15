import type {
  CompactHeaderProps,
  CompactIconButtonProps,
  CompactTabsProps,
  DenseActionRowProps,
  FloatingBarProps,
  FloatingSurfaceProps,
  ScreenHeaderProps,
  ScreenScrollProps,
  SearchPillProps, CollapsingHeaderProps, ScreenHeaderAction, GlassFillProps } from '@lib/skin';
import { GlassControlBackground, supportsGlassControl } from '@lib/tamagui-design-system/atoms/glass-control-background';
import { CollapsingHeader as DesignCollapsingHeader } from '@lib/tamagui-design-system/organisms/collapsing-header';
import {
  CompactHeader as DesignCompactHeader,
  CompactIconButton as DesignCompactIconButton,
  CompactTabs as DesignCompactTabs,
  DenseActionRow as DesignDenseActionRow,
  FloatingBar as DesignFloatingBar,
  FloatingSurface as DesignFloatingSurface,
  ScreenHeader as DesignScreenHeader,
  type ScreenHeaderAction as DesignScreenHeaderAction,
  SearchPill as DesignSearchPill,
  useScrollUnder,
} from '@lib/tamagui-design-system';
import { ScrollView } from 'react-native';

import { glyph, INK } from '../controls/icon';

// The contract names a platform symbol as text; the design system's bar checks it against the symbols it knows.
export const designAction = (action: ScreenHeaderAction): DesignScreenHeaderAction => ({
  ...action,
  icon: glyph(action.icon),
  // eslint-disable-next-line no-restricted-syntax -- a symbol name the screen wrote, which the native bar draws or ignores
  sfSymbol: action.sfSymbol as DesignScreenHeaderAction['sfSymbol'],
});

export function ScreenHeader(props: ScreenHeaderProps) {
  return <DesignScreenHeader glass={props.glass} transparent={props.overContent} title={props.title} subtitle={props.subtitle} leading={props.leading} onBack={props.onBack} backAccessibilityLabel={props.backAccessibilityLabel} actions={props.actions?.map(designAction)} placement={props.placement} testID={props.testID} />;
}

export function ScreenScroll(props: ScreenScrollProps) {
  const scrollUnder = useScrollUnder(Boolean(props.underHeader));
  return (
    <ScrollView {...scrollUnder} testID={props.testID} contentContainerStyle={SCREEN_SCROLL}>
      {props.children}
    </ScrollView>
  );
}
const SCREEN_SCROLL = { paddingVertical: 16, gap: 12 };

export function CompactHeader(props: CompactHeaderProps) {
  return (
    <DesignCompactHeader
      title={props.title}
      onClose={props.onClose}
      {...(props.closeIcon ? { closeIcon: glyph(props.closeIcon) } : {})}
      closeLabel={props.closeLabel}
      leading={props.leading}
      trailing={props.trailing}
    />
  );
}

export function CompactIconButton(props: CompactIconButtonProps) {
  return (
    <DesignCompactIconButton
      icon={glyph(props.icon)}
      label={props.label}
      onPress={props.onPress}
      {...(props.tone ? { color: INK[props.tone] } : {})}
      filled={props.filled}
      emphasis={props.emphasis}
      disabled={props.disabled}
      testID={props.testID}
    />
  );
}

export function CompactTabs(props: CompactTabsProps) {
  return <DesignCompactTabs items={props.items} value={props.value} onChange={props.onChange} testID={props.testID} />;
}

export function DenseActionRow(props: DenseActionRowProps) {
  return (
    <DesignDenseActionRow trailing={props.trailing} onPress={props.onPress} label={props.label} density={props.density} testID={props.testID}>
      {props.children}
    </DesignDenseActionRow>
  );
}

export function FloatingBar(props: FloatingBarProps) {
  return (
    <DesignFloatingBar bottom={props.bottom} style={props.style} testID={props.testID}>
      {props.children}
    </DesignFloatingBar>
  );
}

// the surface takes a style, which reads no tokens: the spacing scale in points
const POINTS = { none: 0, xs: 4, sm: 8, md: 12, lg: 16, xl: 20 } as const;

export function FloatingSurface(props: FloatingSurfaceProps) {
  const padding = typeof props.padding === 'string' ? POINTS[props.padding] : props.padding;
  return (
    <DesignFloatingSurface tone={props.tone} glass={props.glass} testID={props.testID} style={[padding === undefined ? null : { padding }, props.style]}>
      {props.children}
    </DesignFloatingSurface>
  );
}

export function SearchPill(props: SearchPillProps) {
  return (
    <DesignSearchPill
      value={props.value}
      onChangeText={props.onChangeText}
      onSubmit={props.onSubmit}
      onCancel={props.onCancel}
      onFocus={props.onFocus}
      inputRef={props.inputRef}
      placeholder={props.placeholder}
      testID={props.testID}
    />
  );
}

export function CollapsingHeader(props: CollapsingHeaderProps) {
  return (
    <DesignCollapsingHeader
      expanded={props.expanded}
      compact={props.compact}
      contentContainerStyle={props.bottomPadding === undefined ? undefined : { paddingBottom: props.bottomPadding }}
      testID={props.testID}
      scrollViewTestID={props.scrollViewTestID}
    >
      {props.children}
    </DesignCollapsingHeader>
  );
}

export function GlassFill(props: GlassFillProps) {
  return supportsGlassControl() ? <GlassControlBackground interactive={props.interactive} /> : null;
}
