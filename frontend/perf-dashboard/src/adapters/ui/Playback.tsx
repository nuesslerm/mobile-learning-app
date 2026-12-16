import { Pressable, StyleSheet, Text, View } from "react-native";
import { WINDOW } from "../../core/series";
import { Card } from "./Card";
import { colors } from "./theme";

interface Props {
  length: number;
  cursor: number | null;
  playing: boolean;
  speed: number;
  onPlay: () => void;
  onPause: () => void;
  onSpeed: (speed: number) => void;
  onScrub: (index: number) => void;
}

const SPEEDS = [0.5, 1, 2, 4];

/** Scrub the recorded window second by second or play it back; the cursor drives the charts, the waterfall and the at-cursor card. */
export function Playback({ length, cursor, playing, speed, onPlay, onPause, onSpeed, onScrub }: Props) {
  if (length === 0) return null;
  const offset = WINDOW - length;
  return (
    <Card title="Playback">
      <View style={styles.row}>
        <Pressable accessibilityLabel={playing ? "Pause" : "Play"} onPress={playing ? onPause : onPlay} style={styles.button}>
          <Text style={styles.text}>{playing ? "Pause" : "Play"}</Text>
        </Pressable>
        {SPEEDS.map((s) => (
          <Pressable key={s} accessibilityLabel={`Speed ${s}x`} onPress={() => onSpeed(s)} style={[styles.button, s === speed ? styles.on : null]}>
            <Text style={styles.text}>{s}×</Text>
          </Pressable>
        ))}
        <Text style={styles.at}>{cursor === null ? "—" : `${cursor + 1} / ${length} s`}</Text>
      </View>
      <View style={styles.track}>
        {Array.from({ length: WINDOW }, (_, i) => (
          <Pressable key={i} accessibilityLabel={`Scrub to second ${i - offset + 1}`} disabled={i < offset} onPress={() => onScrub(i - offset)} style={[styles.slot, cursor !== null && i - offset <= cursor && i >= offset ? styles.done : null, cursor === i - offset ? styles.head : null]} />
        ))}
      </View>
    </Card>
  );
}

const styles = StyleSheet.create({
  row: { flexDirection: "row", alignItems: "center", gap: 6, marginBottom: 10 },
  button: { borderColor: colors.line, borderWidth: 1, borderRadius: 6, paddingVertical: 5, paddingHorizontal: 10 },
  on: { borderColor: colors.info },
  text: { color: colors.text, fontSize: 13 },
  at: { color: colors.muted, fontSize: 12, marginLeft: "auto" },
  track: { flexDirection: "row", height: 18, gap: 1 },
  slot: { flex: 1, backgroundColor: colors.line, borderRadius: 1 },
  done: { backgroundColor: "#2a4a63" },
  head: { backgroundColor: colors.info },
});
