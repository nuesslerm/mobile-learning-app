import { useSkinTheme } from '@lib/skin';
import { PlacedText } from '@lib/skin/ui';
import { useState } from 'react';
import { StyleSheet, View, type LayoutChangeEvent } from 'react-native';

import { guideBaseFontSize, guideFontSize } from '../domain/guideSize';
import { TAMIL_FONT_FAMILY } from '../domain/font';
import { useTamilFont } from '../state/useTamilFont';

/** Wide enough that the measuring copy of a word never wraps. */
const MEASURE_WIDTH = 10_000;

type GuideGlyphProps = {
  glyph: string;
  /** The pad, in pixels. */
  width: number;
  height: number;
  /** How much of the pad's shorter side the glyph takes. */
  scale: number;
  testID: string;
};

/**
 * The faint letter or word under the ink, shrunk to the pad's width when a
 * long word would run past it: a hidden copy at full size gives its width.
 */
export function GuideGlyph({
  glyph,
  width,
  height,
  scale,
  testID,
}: GuideGlyphProps): React.ReactElement {
  const { colors } = useSkinTheme();
  const [natural, setNatural] = useState(0);
  const fontReady = useTamilFont();
  const base = guideBaseFontSize({ width, height }, scale);
  const fontSize = guideFontSize({ width, height }, scale, natural);

  return (
    <View pointerEvents="none" style={[StyleSheet.absoluteFill, styles.centred]} testID={`${testID}Guide`}>
      {/* never the platform's font, even for a frame: a trace started then would follow the wrong shape */}
      {fontReady ? (
        <>
          <View aria-hidden style={styles.measure}>
            <View style={styles.natural} onLayout={(event: LayoutChangeEvent) => setNatural(event.nativeEvent.layout.width)} testID={`${testID}GuideMeasure`}>
              <PlacedText style={{ fontFamily: TAMIL_FONT_FAMILY, fontSize: base, lineHeight: base * 1.1 }}>{glyph}</PlacedText>
            </View>
          </View>
          <PlacedText
            style={{ fontFamily: TAMIL_FONT_FAMILY, fontSize, lineHeight: fontSize * 1.1, textAlign: 'center', color: colors.textPrimary, opacity: 0.16 }}
            testID={`${testID}GuideGlyph`}
          >
            {glyph}
          </PlacedText>
        </>
      ) : null}
    </View>
  );
}

const styles = StyleSheet.create({
  centred: { alignItems: 'center', justifyContent: 'center' },
  measure: { position: 'absolute', top: 0, left: 0, width: MEASURE_WIDTH, opacity: 0 },
  natural: { alignSelf: 'flex-start' },
});
