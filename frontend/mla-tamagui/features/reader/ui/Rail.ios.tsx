import {
  Button,
  Divider,
  GlassEffectContainer,
  Host,
  HStack,
  Image,
  Namespace,
  RNHostView,
  ScrollView,
  Spacer,
  Text,
  VStack,
  ZStack,
} from '@expo/ui/swift-ui';
import {
  Animation,
  accessibilityAddTraits,
  accessibilityIdentifier,
  accessibilityLabel,
  animation,
  background,
  buttonStyle,
  contentShape,
  fixedSize,
  font,
  foregroundStyle,
  frame,
  glassEffect,
  glassEffectId,
  multilineTextAlignment,
  padding,
  shapes,
} from '@expo/ui/swift-ui/modifiers';
import { useReducedMotion } from '@lib/skin/ui';
import {
  isGlassEffectAPIAvailable,
  isLiquidGlassAvailable,
} from 'expo-glass-effect';
import { Fragment, useId } from 'react';
import { useWindowDimensions } from 'react-native';
import Animated from 'react-native-reanimated';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import type { Setting } from '../domain/reading';
import { Glyph, actionLabel, type RailProps } from './Action';
import {
  controlsFor,
  choicesFor,
  quickLabel,
  quickValue,
  valueLabel,
} from './Settings';

const ink = '#F1F5FC';
const mint = '#84E6D1';
const secondary = '#C0CBD9';
const symbols: Partial<Record<Setting, Row['symbol']>> = {
  language: 'chevron.left.forwardslash.chevron.right',
  size: 'textformat.size',
  explanationSize: 'textformat.size',
  indent: 'increase.indent',
  density: 'text.bubble',
  length: 'text.alignleft',
  imports: 'shippingbox',
  columns: 'rectangle.split.2x1',
  split: 'arrow.turn.down.right',
  map: 'map',
} as const;

type Row = {
  id: string;
  title: string;
  value?: string;
  symbol?: React.ComponentProps<typeof Image>['systemName'];
  selected?: boolean;
  press: () => void;
};

function rows({
  quick,
  show,
  options,
  counts,
  change,
  capture,
}: RailProps): Row[] {
  if (!quick) return [];
  const { menu, field } = quick;
  if (menu === 'add')
    return (['new', 'fork', 'continue'] as const).map((mode) => ({
      id: 'ReaderMode-' + mode,
      title: mode === 'new' ? 'New problem' : mode === 'fork' ? 'New question' : 'Follow-up',
      symbol: mode === 'new' ? 'plus' : mode === 'fork' ? 'questionmark' : 'arrow.turn.down.right',
      press: () => {
        show();
        capture(mode);
      },
    }));
  if (!field)
    return controlsFor(menu).map((key) => ({
      id: 'Option-' + key,
      title: quickLabel(key),
      value: quickValue(key, options[key]),
      symbol: symbols[key],
      press: () => show({ menu, field: key }),
    }));
  return [
    {
      id: 'ReaderMenuBack',
      title: quickLabel(field),
      value: quickValue(field, options[field]),
      symbol: 'chevron.left',
      press: () => show({ menu }),
    },
    ...choicesFor(field, counts).map((value) => ({
      id: 'Value-' + field + '-' + value,
      title: valueLabel(field, value),
      selected: options[field] === value,
      press: () => {
        change({ ...options, [field]: value });
        show();
      },
    })),
  ];
}

/** The open menu's rows and panel, which scroll once they no longer fit. */
function menuSize(quick: RailProps['quick'], count: number, scale: number, width: number, available: number) {
  const add = quick?.menu === 'add';
  const compact = quick?.field === 'size' || quick?.field === 'explanationSize';
  const rowHeight = Math.max(44, Math.ceil((add ? 32 : compact ? 44 : 48) * scale));
  const menuInset = compact ? 2 : 8;
  const idealWidth = (add ? 280 : 298) * scale;
  const panelWidth = Math.min(width, Math.ceil(idealWidth));
  const menuHeight = rowHeight * count + menuInset * 2 + Math.max(0, count - 1);
  const overflow = menuHeight > available || panelWidth < idealWidth;
  return { add, rowHeight, menuInset, panelWidth, overflow, panelHeight: overflow ? available : menuHeight };
}

export function Rail(props: RailProps) {
  const { groups, quick, show } = props;
  const namespace = useId();
  const reduced = useReducedMotion();
  const insets = useSafeAreaInsets();
  const { width, height, fontScale } = useWindowDimensions();
  const glass = isGlassEffectAPIAvailable() && isLiquidGlassAvailable();
  const entries = rows(props);
  const scale = Math.max(1, fontScale);
  const available = height - Math.max(22, insets.bottom) - insets.top - 8;
  const { add, rowHeight, menuInset, panelWidth, overflow, panelHeight } = menuSize(
    quick,
    entries.length,
    scale,
    width - insets.left - insets.right - 20,
    available
  );
  // Keep the glass canvas anchored during morphs. Only the visible controls should intercept touches.
  const hostSize = quick
    ? {
        width: panelWidth,
        height: panelHeight,
      }
    : {
        width: 46,
        height:
          groups.flat().length * 44 +
          groups.length * 4 +
          (groups.length - 1) * 8,
      };
  const state = quick?.field ? 2 : quick ? 1 : 0;
  const surface = (id: string) =>
    glass
      ? [
          glassEffect({
            glass: {
              variant: 'regular',
              interactive: true,
              tint: quick ? '#11192570' : '#11192538',
            },
            shape: 'roundedRectangle',
            cornerRadius: 23,
          }),
          glassEffectId(id, namespace),
        ]
      : [background('#222C3C', shapes.roundedRectangle({ cornerRadius: 23 }))];
  const list = (
    <VStack spacing={0}>
      {entries.map(({ id, title, symbol, press, value, selected }, index) => (
        <Fragment key={id}>
          {index > 0 && (
            <Divider
              modifiers={[
                padding({ leading: 54, trailing: 10 }),
                frame({ width: panelWidth, height: 1 }),
              ]}
            />
          )}
          <Button
            onPress={press}
            modifiers={[
              buttonStyle('plain'),
              accessibilityIdentifier(id),
              accessibilityLabel(
                (symbol === 'chevron.left' ? 'Back, ' : '') +
                  title +
                  (value ? ', ' + value : '')
              ),
              ...(selected ? [accessibilityAddTraits(['isSelected'])] : []),
            ]}
          >
            <HStack
              spacing={10}
              modifiers={[
                padding({ horizontal: 16 }),
                frame({ width: panelWidth }),
                frame({ minHeight: rowHeight }),
                contentShape(shapes.rectangle()),
              ]}
            >
              <Image
                systemName={symbol ?? 'checkmark'}
                size={16 * scale}
                color={
                  add || selected ? mint : symbol ? secondary : '#00000000'
                }
                modifiers={[frame({ width: 20 * scale })]}
              />
              <VStack alignment="leading" spacing={1}>
                <Text
                  modifiers={[
                    font({
                      size: (add ? 16 : 15) * scale,
                      weight:
                        symbol === 'chevron.left' ? 'semibold' : 'regular',
                    }),
                    foregroundStyle(selected ? mint : ink),
                    multilineTextAlignment('leading'),
                    fixedSize({ horizontal: false, vertical: true }),
                  ]}
                >
                  {title}
                </Text>
                {value && (
                  <Text
                    modifiers={[
                      font({ size: 13 * scale }),
                      foregroundStyle(secondary),
                      multilineTextAlignment('leading'),
                      fixedSize({ horizontal: false, vertical: true }),
                    ]}
                  >
                    {value}
                  </Text>
                )}
              </VStack>
              <Spacer minLength={0} />
              {value && symbol !== 'chevron.left' && (
                <Image
                  systemName="chevron.right"
                  size={12 * scale}
                  color={secondary}
                />
              )}
            </HStack>
          </Button>
        </Fragment>
      ))}
    </VStack>
  );
  return (
    <Animated.View
      pointerEvents="box-none"
      style={{
        ...hostSize,
        overflow: 'hidden',
        transitionProperty: ['width', 'height'],
        transitionDuration: reduced ? 0 : 160,
        transitionDelay: reduced || quick ? 0 : 130,
      }}
    >
      <Host
        pointerEvents="box-none"
        style={{
          position: 'absolute',
          right: 0,
          bottom: 0,
          width: panelWidth,
          height: available,
        }}
        alignment="bottomTrailing"
        colorScheme="dark"
        ignoreSafeArea="all"
      >
        <Namespace id={namespace}>
          <GlassEffectContainer
            spacing={4}
            modifiers={
              reduced
                ? []
                : [
                    animation(
                      Animation.spring({ duration: 0.31, bounce: 0.08 }),
                      state
                    ),
                  ]
            }
          >
            <ZStack
              alignment="bottomTrailing"
              modifiers={[
                frame({
                  width: panelWidth,
                  height: available,
                  alignment: 'bottomTrailing',
                }),
              ]}
            >
              {quick ? (
                <VStack
                  key="panel"
                  spacing={0}
                  modifiers={[
                    padding({ vertical: menuInset }),
                    ...surface(quick.menu === 'add' ? '1' : '0'),
                  ]}
                >
                  {overflow ? (
                    <ScrollView
                      modifiers={[
                        frame({
                          width: panelWidth,
                          height: available - menuInset * 2,
                        }),
                      ]}
                    >
                      {list}
                    </ScrollView>
                  ) : (
                    list
                  )}
                </VStack>
              ) : (
                <VStack key="rail" spacing={8}>
                  {groups.map((items, index) => (
                    <VStack
                      key={items[0]?.id}
                      spacing={0}
                      modifiers={[
                        padding({ horizontal: 1, vertical: 2 }),
                        ...surface(String(index)),
                      ]}
                    >
                      {items.map((item) => (
                        <Button
                          key={item.id}
                          onPress={() =>
                            item.menu ? show({ menu: item.menu }) : item.press()
                          }
                          modifiers={[
                            accessibilityIdentifier(item.id),
                            accessibilityLabel(actionLabel(item)),
                            buttonStyle('plain'),
                            frame({ width: 44, height: 44 }),
                            ...(item.active
                              ? [accessibilityAddTraits(['isSelected'])]
                              : []),
                          ]}
                        >
                          <RNHostView matchContents>
                            <Glyph {...item} />
                          </RNHostView>
                        </Button>
                      ))}
                    </VStack>
                  ))}
                </VStack>
              )}
            </ZStack>
          </GlassEffectContainer>
        </Namespace>
      </Host>
    </Animated.View>
  );
}
