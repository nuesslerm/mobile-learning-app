import { ExplanationOffset, ExplanationText } from './ExplanationText';
import { Icon, PlacedText } from '@lib/skin/ui';
import { useScreen } from './useScreen';
import { createContext, useContext, useState } from 'react';
import { Platform, Pressable, ScrollView, StyleSheet, View, type ViewProps, useWindowDimensions } from 'react-native';
import Svg, { Path } from 'react-native-svg';
import Formula from './Formula';
import type { Explanation } from '../domain/answer';
import { exampleRow, nestingExample, basinExample, formulaKey, gridExample, illustration, labelledPath, notation } from '../domain/presentation';
import { branchingExample } from '../domain/answer';

export const OpenDiagram = createContext<{ open: () => void; width: number } | undefined>(undefined);

const visualInset = 32;

function Visual({ open, ...props }: ViewProps & { open?: () => void }) {
  const expand = useContext(OpenDiagram);
  const onPress = open ?? expand?.open;
  if (!onPress) return <View {...props} />;
  return (
    <Pressable
      testID={open ? 'ReaderEquation' : 'ReaderOpenDiagram'}
      accessibilityRole="button"
      accessibilityLabel={props.accessibilityLabel}
      accessibilityHint={open ? 'Shows the formula and symbol meanings' : 'Opens the full explanation'}
      onPress={onPress}
      style={({ pressed }) => [styles.visual, pressed && styles.pressed]}
    >
      <View pointerEvents="none" style={styles.visualBody}>
        <View style={styles.visualContent}>
          <View {...props} accessible={false} />
        </View>
        <Icon name="maximize-2" size={14} color="#84e6d1" />
      </View>
    </Pressable>
  );
}

function Ownership({ owner, field }: { owner: string; field: string }) {
  const name = (id: string) => id.replace(/([a-z0-9])([A-Z])/g, '$1\u200b$2');
  return (
    <View accessible accessibilityLabel={owner + ' has ' + field} style={styles.edge}>
      <PlacedText style={[styles.node, styles.type]}>{name(owner)}</PlacedText>
      <View style={styles.relationship}>
        <PlacedText style={styles.label}>has</PlacedText>
        <PlacedText style={styles.arrow}>→</PlacedText>
      </View>
      <PlacedText style={[styles.node, styles.type, styles.result]}>{name(field)}</PlacedText>
    </View>
  );
}

type ExampleContext = { walkthrough?: Explanation['walkthrough'] };

function Diagram({ rows, design, walkthrough }: { rows: string[][]; design?: boolean } & ExampleContext) {
  return (
    <Visual testID="ReaderDiagram" style={styles.diagramRows}>
      {rows.map((row, j) => {
        if (design && row.length === 2) return <Ownership key={j} owner={row[0]} field={row[1]} />;
        const { indexed, result } = exampleRow(row, walkthrough);
        return (
          <View key={j} style={styles.wrapping}>
            {indexed && <PlacedText style={styles.label}>index:value</PlacedText>}
            {row.map((node, n) => (
              <View key={n} style={[styles.edge, styles.segment]}>
                {!indexed && n > 0 && <PlacedText style={styles.arrow}>→</PlacedText>}
                <PlacedText
                  style={[styles.node, n === result && styles.result]}
                  accessibilityLabel={indexed && n === result ? 'Returned ' + node : undefined}
                >
                  {node}
                </PlacedText>
              </View>
            ))}
          </View>
        );
      })}
    </Visual>
  );
}

type Equation = NonNullable<Explanation['formula']>;

export function MathBlock({
  equation,
  symbols,
  onMeasured,
  compact,
  termsOnly,
}: {
  equation: Equation;
  compact?: boolean;
  termsOnly?: boolean;
  symbols?: Explanation['symbols'];
  onMeasured?: () => void;
}) {
  const offset = useContext(ExplanationOffset);
  const path = labelledPath(equation.expression);
  if (path && !symbols?.length) {
    return (
      <View style={styles.edge} accessible accessibilityLabel={notation('$' + equation.expression + '$')}>
        <PlacedText style={styles.node}>{path.stops[0]}</PlacedText>
        {path.labels.map((label, index) => (
          <View key={index} style={[styles.edge, { flex: Math.max(5, label.length) }]}>
            <View style={styles.connection}>
              <PlacedText style={styles.price}>{label}</PlacedText>
              <View style={styles.shaft}>
                <View style={styles.point} />
              </View>
            </View>
            <PlacedText style={[styles.node, index === path.labels.length - 1 && styles.result]}>
              {path.stops[index + 1]}
            </PlacedText>
          </View>
        ))}
      </View>
    );
  }
  return (
    <View style={styles.equation}>
      <Formula
        offset={offset}
        onMeasured={onMeasured}
        expression={equation.expression}
        fallback={notation('$' + equation.expression + '$')}
        symbols={symbols?.map((term) => ({
          ...term,
          label: notation('$' + term.expression + '$'),
        }))}
        termsOnly={termsOnly}
        compact={compact}
      />
    </View>
  );
}

export function EquationButton({ equation, open }: { equation: Equation; open: () => void }) {
  return (
    <>
      {equation.cue && <Cue text={equation.cue} />}
      <Visual open={open} accessibilityLabel={'Explain this formula, ' + notation('$' + equation.expression + '$')}>
        <MathBlock equation={equation} />
      </Visual>
      {equation.after && <Cue text={equation.after} />}
    </>
  );
}

function DepthChart({ data }: { data: NonNullable<ReturnType<typeof nestingExample>> }) {
  const { traces, limit } = data;
  const maximum = Math.max(1, ...traces.flatMap((trace) => trace.depths));
  return (
    <Visual testID="ReaderDepthChart" style={styles.depthChart}>
      <PlacedText style={styles.label}>Open brackets · limit {limit}</PlacedText>
      {traces.map(({ brackets, depths, over }, row) => (
        <View
          key={row}
          style={styles.depthRow}
          accessible
          accessibilityLabel={brackets + ', depths ' + depths.join(', ') +
            (over ? ', over limit at step ' + depths.length + ', return -1' : ', peak ' + Math.max(...depths))}
        >
          <View style={styles.depthBars}>
            {brackets.split('').map((mark, i) => {
              const value = depths[i];
              const color = value > limit ? '#ffae83' : '#84e6d1';
              return (
                <View key={i} style={styles.depthCell}>
                  {value !== undefined && (
                    <>
                      <PlacedText style={[styles.depthNumber, { color }]}>{value}</PlacedText>
                      <View style={[styles.depthBar, { height: 2 + 19 * value / maximum, backgroundColor: color }]} />
                    </>
                  )}
                  <PlacedText style={{ color: value === undefined ? '#8a97aa' : '#eef3fa' }}>{mark}</PlacedText>
                </View>
              );
            })}
          </View>
          <PlacedText style={[styles.depthResult, { color: over ? '#ffae83' : '#84e6d1' }]}>
            {over ? 'Over at ' + depths.length + ' → −1' : 'Peak ' + Math.max(...depths)}
          </PlacedText>
        </View>
      ))}
    </Visual>
  );
}

function WorkedExample({ lesson, inset }: { lesson: Explanation; inset: number }) {
  if (lesson.choices) {
    return (
      <Visual testID="ReaderChoices" style={styles.choices}>
        {lesson.guide && <PlacedText style={styles.label}>{lesson.guide.heading}</PlacedText>}
        {lesson.choices.map(([choice, effect], i) => (
          <View key={i} style={styles.edge}>
            <PlacedText style={[styles.node, styles.choice]}>{choice}</PlacedText>
            <PlacedText style={styles.arrow}>→</PlacedText>
            <PlacedText style={[styles.node, styles.choice, styles.result]}>{effect}</PlacedText>
          </View>
        ))}
      </Visual>
    );
  }
  const nesting = nestingExample(lesson.examples);
  if (nesting) return <DepthChart data={nesting} />;
  const example = lesson.exampleFormula;
  if (!example)
    return lesson.examples.length ? (
      <Examples lines={lesson.examples} walkthrough={lesson.walkthrough} inset={inset} design={lesson.cost.startsWith('Design trade-off:')} />
    ) : null;
  return (
    <View style={styles.worked}>
      {!!example.cue && <ExplanationText style={styles.example}>{example.cue}</ExplanationText>}
      <Visual accessibilityLabel={notation('$' + example.expression + '$')}>
        <MathBlock equation={example} />
      </Visual>
      {!!example.after && <ExplanationText style={styles.example}>{example.after}</ExplanationText>}
    </View>
  );
}

type DetailProps = { lesson: Explanation; close: () => void };

function DetailFrame({
  id,
  button,
  close,
  children,
}: {
  id?: string;
  button: string;
  close: () => void;
  children: React.ReactNode;
}) {
  const safe = useScreen();
  return (
    <View
      testID={id}
      accessibilityViewIsModal
      style={[
        styles.detail,
        {
          paddingLeft: safe.left,
          paddingRight: safe.right,
          paddingTop: 10,
          paddingBottom: safe.bottom,
        },
      ]}
    >
      {children}
      <Pressable accessibilityRole="button" testID={button} onPress={close} style={styles.close}>
        <PlacedText style={styles.closeLabel}>Done</PlacedText>
      </Pressable>
    </View>
  );
}

// A native formula first mounts at a provisional height. Wait for its actual scroll extent.
function useDetailMeasurement(equation?: Equation, terms?: Explanation['symbols']) {
  const [measured, setMeasured] = useState(false);
  const ready = measured || Platform.OS === 'web' || !equation || (!terms?.length && !!labelledPath(equation.expression));
  return { ready, onMeasured: () => setMeasured(true) };
}

export function DesignAnswer({ text, compact = false }: { text: string; compact?: boolean }) {
  const [first, ...rest] = text.split('\n');
  if (!/^(?:• )?(?:const \w+ = )?new [\w.]+\(/.test(first)) return <Cue text={text} />;
  return (
    <View style={styles.steps}>
      <ExplanationText style={styles.call}>{first.replace(/^• /, '')}</ExplanationText>
      {!compact && <Cue text={rest.join('\n')} />}
    </View>
  );
}

function detailCue(lesson: DetailProps['lesson']) {
  return lesson.formula ? lesson.formula.cue || lesson.reading || lesson.takeaway : lesson.answer;
}

export function ExplanationDetail({ lesson, close }: DetailProps) {
  const safe = useScreen();
  const formula = lesson.formula;
  const detail = useDetailMeasurement(formula, lesson.symbols);
  const cue = detailCue(lesson);
  const mathFirst = formula && !lesson.diagram;
  const wide = formula?.expression.includes('\\begin{cases}');
  const steps = (
    <View style={styles.steps}>
      {lesson.walkthrough.map((line, i) => (
        <ExplanationText key={i} style={styles.answer}>
          {line}
        </ExplanationText>
      ))}
      <ExplanationText style={styles.answer}>{lesson.cost}</ExplanationText>
    </View>
  );
  return (
    <DetailFrame id={detail.ready ? 'ReaderFullExplanation' : undefined} button="ReaderCloseExplanation" close={close}>
      <ScrollView testID="ReaderFullBody" style={styles.body}>
        {wide && formula && <MathBlock equation={formula} />}
        <View style={styles.lesson}>
          <View style={[styles.columnText, styles.compactColumn]}>
            {lesson.choices ? <DesignAnswer text={cue} /> : <Cue text={cue} />}
            <WorkedExample lesson={lesson} inset={safe.left + 16} />
            {formula?.after && <Cue text={formula.after} />}
            {lesson.takeaway !== cue && <ExplanationText style={styles.meaning}>{lesson.takeaway}</ExplanationText>}
            {mathFirst && steps}
          </View>
          <View testID="ReaderFullEnd" style={[styles.columnText, styles.compactColumn]}>
            {lesson.guide && (
              <>
                <ExplanationText style={styles.answer}>{lesson.guide.description}</ExplanationText>
                {lesson.guide.alternative && (
                  <>
                    <PlacedText style={styles.label}>Name string alone → classic script</PlacedText>
                    <ExplanationText style={styles.call}>{lesson.guide.alternative}</ExplanationText>
                  </>
                )}
                {lesson.guide.module && <ExplanationText style={styles.answer}>{lesson.guide.module}</ExplanationText>}
                {lesson.guide.credentials && <ExplanationText style={styles.answer}>{lesson.guide.credentials}</ExplanationText>}
              </>
            )}
            {!mathFirst && steps}
            {lesson.reading && lesson.reading !== cue && <ExplanationText style={styles.answer}>{lesson.reading}</ExplanationText>}
            {formula && <MathBlock termsOnly={wide} onMeasured={detail.onMeasured} equation={formula} symbols={formulaKey(formula.expression, lesson.symbols)} />}
          </View>
        </View>
      </ScrollView>
    </DetailFrame>
  );
}

export function FormulaDetail({ lesson, close }: DetailProps) {
  const safe = useScreen();
  const equation = lesson.formula ?? lesson.exampleFormula;
  const detail = useDetailMeasurement(equation, lesson.symbols);
  const wide = equation?.expression.includes('\\begin{cases}');
  if (!equation) return null;
  return (
    <DetailFrame id={detail.ready ? 'ReaderFormulaDetail' : undefined} button="ReaderCloseFormula" close={close}>
      <ExplanationText style={styles.headingText}>How to read this formula</ExplanationText>
      <ScrollView testID="ReaderFormulaBody" style={styles.body}>
        {wide && <MathBlock equation={equation} />}
        <View style={styles.lesson}>
          <View style={styles.columnText}>
            <ExplanationText style={styles.meaning}>{lesson.reading || lesson.takeaway || equation.cue}</ExplanationText>
            <WorkedExample lesson={lesson} inset={safe.left} />
            {!lesson.reading &&
              lesson.walkthrough.map((line, i) => (
                <ExplanationText key={i} style={styles.answer}>
                  {line}
                </ExplanationText>
              ))}
          </View>
          <View testID="ReaderFormulaTerms" style={styles.columnText}>
            <MathBlock termsOnly={wide} onMeasured={detail.onMeasured} equation={equation} symbols={formulaKey(equation.expression, lesson.symbols)} />
          </View>
        </View>
      </ScrollView>
    </DetailFrame>
  );
}

export function AnswerCue({ lesson, inset, open }: { lesson: Explanation; inset: number; open: () => void }) {
  if (lesson.choices || lesson.diagram) {
    return <WorkedExample lesson={lesson} inset={inset} />;
  }
  return (
    <>
      {lesson.formula ? <EquationButton equation={lesson.formula} open={open} /> : <Cue text={lesson.answer} />}
      {lesson.exampleFormula && !lesson.formula ? (
        <EquationButton equation={lesson.exampleFormula} open={open} />
      ) : (
        <WorkedExample lesson={lesson} inset={inset} />
      )}
    </>
  );
}

function Cue({ text }: { text: string }) {
  return illustration(text).map((part, i) => {
    if (typeof part !== 'string') return <Diagram key={i} rows={part} />;
    return part
      .split('\n')
      .filter(Boolean)
      .map((line, j) => {
        const key = i + '-' + j;
        const nodes = line.split(/\s+→\s+/);
        if (nodes.length > 1 && nodes.length <= 4 && nodes.every((label) => label.length <= 16)) {
          return <Diagram key={key} rows={[nodes]} />;
        }
        return (
          <ExplanationText key={key} style={styles.answer}>
            {line}
          </ExplanationText>
        );
      });
  });
}

function Prose({ text, walkthrough }: { text: string } & ExampleContext) {
  return text.split(/\n{2,}/).map((paragraph, i) => {
    const nodes = paragraph.replace(/^Illustration[:. ]*\s*/i, '').split(/\s*(?:→|->)\s*/);
    if (
      nodes.length > 1 &&
      nodes.length <= 5 &&
      nodes.every((node) => node && node.length <= 18 && !node.includes('\n'))
    ) {
      return (
        <View key={i} style={styles.diagramRows}>
          {/^Illustration/i.test(paragraph) && <PlacedText style={styles.label}>Illustration</PlacedText>}
          <Diagram rows={[nodes]} walkthrough={walkthrough} />
        </View>
      );
    }
    const rows = paragraph.split('\n').map((line) => line.split('  ·  '));
    if (rows.length < 2 || rows[0].length < 2 || rows.some((row) => row.length !== rows[0].length)) {
      return (
        <ExplanationText key={i} style={styles.example}>
          {paragraph}
        </ExplanationText>
      );
    }
    return (
      <Visual key={i} testID="ReaderTable">
        {rows.map((row, index) => (
          <View key={index} style={styles.tableRow}>
            {row.map((cell, column) => (
              <ExplanationText key={column} style={[styles.cell, index === 0 && styles.heading]}>
                {cell}
              </ExplanationText>
            ))}
          </View>
        ))}
      </Visual>
    );
  });
}

function Basin({
  data,
}: {
  data: NonNullable<ReturnType<typeof basinExample>>;
}) {
  const { heights, level, floor, depth } = data;
  const result = depth + (depth === 1 ? ' unit of water' : ' units of water');
  return (
    <Visual
      testID="ReaderBasin"
      accessible
      accessibilityLabel={
        'Bar heights ' +
        heights.join(', ') +
        '. Lower wall ' +
        level +
        ' minus middle bar ' +
        floor +
        ' leaves ' +
        result
      }
      style={styles.basin}
    >
      <View style={styles.columns}>
        {heights.map((height, i) => (
          <View key={i} style={styles.bar}>
            {i === 1 && <View style={[styles.water, { height: depth * 16 }]} />}
            {height > 0 && (
              <View style={[styles.earth, { height: height * 16 }]} />
            )}
            <ExplanationText style={styles.answer}>{height}</ExplanationText>
          </View>
        ))}
      </View>
      <View style={styles.gridKey}>
        <PlacedText style={styles.label}>Lower wall − middle bar</PlacedText>
        <ExplanationText style={styles.answer}>
          {level} − {floor} = {depth}
        </ExplanationText>
        <PlacedText style={styles.depth}>{result}</PlacedText>
      </View>
    </Visual>
  );
}

export function Examples({
  lines, inset, design, walkthrough,
}: { lines: readonly string[]; inset: number; design?: boolean } & ExampleContext) {
  const grid = lines.length === 1 && gridExample(lines[0]);
  const columns = branchingExample(lines);
  const { width, fontScale } = useWindowDimensions();
  const pane = useContext(OpenDiagram);
  const available = (pane?.width ?? width / 2) - 19 - inset - (pane ? visualInset : 0);
  const basin = lines.length === 1 && basinExample(lines[0]);
  if (basin) return <Basin data={basin} />;
  if (grid) {
    const cells = grid.rows.flat();
    const peak = Math.max(1, ...cells.map(Number).filter(Number.isFinite));
    const description = grid.rows
      .map((row) => row.map((cell) => (cell === '.' ? 'blocked' : cell === '∞' ? 'unreachable' : cell)).join(', '))
      .join('. Next row: ');
    const outcome = cells.includes('∞') ? '∞ unreachable' : 'Last arrival';
    return (
      <Visual
        testID="ReaderGrid"
        style={styles.edge}
        accessible
        accessibilityLabel={description + '. Result: ' + grid.result}
      >
        <View style={styles.grid}>
          {grid.rows.map((row, i) => (
            <View key={i} style={styles.tiles}>
              {row.map((cell, j) => (
                <PlacedText
                  key={j}
                  style={[
                    styles.tile,
                    cell === '∞'
                      ? styles.unreachable
                      : cell !== '.' && {
                          backgroundColor:
                            'rgba(64,204,182,' + (0.18 + (0.42 * Math.max(0, Number(cell))) / peak) + ')',
                        },
                  ]}
                >
                  {cell === '.' ? '' : cell}
                </PlacedText>
              ))}
            </View>
          ))}
        </View>
        <PlacedText style={styles.arrow}>→</PlacedText>
        <View style={styles.gridKey}>
          {grid.illustration && <PlacedText style={styles.label}>Illustration</PlacedText>}
          {grid.wave && (
            <>
              <PlacedText style={styles.label}>0 = start{cells.includes('.') ? ' · blank = blocked' : ''}</PlacedText>
              <PlacedText style={styles.label}>Numbers show minutes</PlacedText>
              <PlacedText style={styles.label}>{outcome}</PlacedText>
            </>
          )}
          <PlacedText style={[styles.node, styles.result]}>{grid.result}</PlacedText>
        </View>
      </Visual>
    );
  }
  const chip = 56;
  if (!columns || available < columns.length * (chip + 12) || fontScale > 1.1) {
    return (
      <View style={styles.examples}>
        {lines
          .flatMap(illustration)
          .map((part, i) =>
            typeof part === 'string' ? (
              <Prose key={i} text={part} walkthrough={walkthrough} />
            ) : (
              <Diagram key={i} rows={part} design={design} walkthrough={walkthrough} />
            )
          )}
      </View>
    );
  }
  const stride = (available - chip) / (columns.length - 1);
  const y = (index: number, row: number) => (columns[index].length === 1 ? 51 : 26 + row * 50);
  const edges = columns
    .slice(1)
    .map((next, i) =>
      Array.from(
        { length: Math.max(columns[i].length, next.length) },
        (_, row) => `M${chip / 2 + i * stride} ${y(i, row)} L${chip / 2 + (i + 1) * stride} ${y(i + 1, row)}`
      ).join(' ')
    );
  return (
    <Visual testID="ReaderPaths" accessible accessibilityLabel={lines.join('. ')} style={styles.diagram}>
      <Svg width="100%" height={102} style={StyleSheet.absoluteFill} pointerEvents="none">
        <Path d={edges.join(' ')} stroke="#7e98b6" strokeWidth={2} fill="none" />
      </Svg>
      {columns.map((column, i) => (
        <View key={i} style={styles.column}>
          {column.map((word) => (
            <PlacedText
              key={word}
              style={[styles.word, column.length > 1 ? styles.branch : i === columns.length - 1 && styles.end]}
            >
              {word}
            </PlacedText>
          ))}
        </View>
      ))}
    </Visual>
  );
}

const styles = StyleSheet.create({
  depthChart: { gap: 5 },
  depthRow: { flexDirection: 'row', alignItems: 'center', gap: 10 },
  depthBars: { flex: 1, flexDirection: 'row', alignItems: 'flex-end' },
  depthCell: { flex: 1, alignItems: 'center', maxWidth: 32, gap: 1 },
  depthNumber: { fontSize: 12, fontWeight: '600' },
  depthBar: { width: '78%', borderRadius: 3 },
  depthResult: { width: '35%', fontSize: 14, fontWeight: '600' },
  answer: { color: '#f1f5fc', fontSize: 15, lineHeight: 20 },
  basin: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 14,
    padding: 8,
    backgroundColor: '#202e42',
    borderRadius: 8,
  },
  columns: { flexDirection: 'row', alignItems: 'flex-end' },
  bar: { width: 30, alignItems: 'center' },
  water: {
    width: 30,
    backgroundColor: '#479ff4',
    borderTopWidth: 2,
    borderTopColor: '#a3e3ff',
  },
  earth: {
    width: 30,
    backgroundColor: '#eaba79',
    borderWidth: 1,
    borderColor: '#202e42',
  },
  depth: { color: '#91d9ff', fontSize: 15, fontWeight: '600' },
  grid: { gap: 2 },
  call: {
    fontFamily: Platform.OS === 'ios' ? 'Menlo' : 'monospace',
    fontSize: 14,
    lineHeight: 18,
    backgroundColor: '#101824',
    color: '#b8eeff',
    padding: 8,
    borderRadius: 6,
  },
  choices: { gap: 5 },
  choice: { flex: 1, textAlign: 'center', fontSize: 14 },
  gridKey: { flexShrink: 1, alignItems: 'flex-start', gap: 2 },
  unreachable: { color: '#ffd390', backgroundColor: '#594027' },
  tiles: { flexDirection: 'row', gap: 2 },
  tile: {
    backgroundColor: '#283143',
    width: 25,
    lineHeight: 22,
    textAlign: 'center',
    color: '#ffffff',
    fontSize: 13,
    borderRadius: 4,
  },
  connection: { flex: 1, gap: 5, paddingBottom: 9 },
  price: {
    textAlign: 'center',
    fontSize: 14,
    lineHeight: 18,
    color: '#f1f5fc',
  },
  shaft: { height: 2, backgroundColor: '#84e6d1', marginHorizontal: 2 },
  point: {
    position: 'absolute',
    top: -3,
    right: 0,
    width: 8,
    height: 8,
    borderTopWidth: 2,
    borderRightWidth: 2,
    borderColor: '#84e6d1',
    transform: [{ rotate: '45deg' }],
  },
  equation: { minHeight: 40 },
  visual: {
    justifyContent: 'center',
    minHeight: 44,
    backgroundColor: '#84e6d109',
    borderColor: '#84e6d13d',
    borderWidth: 1,
    borderRadius: 9,
    paddingHorizontal: 6,
  },
  visualContent: { flex: 1, minWidth: 0 },
  visualBody: { flexDirection: 'row', alignItems: 'center', gap: 4 },
  pressed: { backgroundColor: '#84e6d126' },
  detail: { ...StyleSheet.absoluteFill, backgroundColor: '#151d2b' },
  body: { flex: 1 },
  worked: { gap: 4, paddingVertical: 4 },
  headingText: { color: '#98efdc', fontSize: 17, fontWeight: '600' },
  close: {
    alignSelf: 'flex-end',
    paddingHorizontal: 22,
    minHeight: 44,
    justifyContent: 'center',
    borderRadius: 22,
    backgroundColor: '#98efdc',
  },
  closeLabel: { color: '#112c30', fontSize: 16, fontWeight: '700' },
  lesson: { flexDirection: 'row', gap: 24, paddingTop: 12, paddingBottom: 8 },
  compactColumn: { gap: 8 },
  steps: { gap: 3 },
  columnText: { flex: 1, gap: 14, minWidth: 0 },
  meaning: { fontSize: 18, lineHeight: 25, color: '#f1f5fc' },
  segment: { maxWidth: '100%' },
  wrapping: {
    flexDirection: 'row',
    alignItems: 'center',
    flexWrap: 'wrap',
    gap: 5,
  },
  tableRow: { flexDirection: 'row' },
  cell: {
    flex: 1,
    minWidth: 0,
    color: '#ffd390',
    paddingVertical: 3,
    paddingHorizontal: 6,
    fontSize: 13,
    lineHeight: 17,
  },
  heading: { color: '#b6c8df', backgroundColor: '#283951', fontWeight: '600' },
  diagramRows: { gap: 5 },
  type: {
    flex: 1,
    minWidth: 0,
    textAlign: 'center',
    fontSize: 14,
    lineHeight: 18,
  },
  relationship: { alignItems: 'center' },
  edge: { flexDirection: 'row', alignItems: 'center', gap: 5 },
  arrow: { fontSize: 17, color: '#84e6d1' },
  label: { color: '#b6c8df', fontSize: 13 },
  result: { backgroundColor: '#1e413e', color: '#a5f5df', fontWeight: '600' },
  node: {
    flexShrink: 1,
    backgroundColor: '#283951',
    color: '#eaf2ff',
    borderRadius: 6,
    paddingVertical: 5,
    paddingHorizontal: 8,
  },
  examples: {
    backgroundColor: '#202d40',
    padding: 10,
    borderRadius: 9,
    gap: 6,
  },
  example: {
    color: '#ffd390',
    fontSize: 15,
    lineHeight: 20,
    fontWeight: '500',
  },
  diagram: {
    height: 104,
    flexDirection: 'row',
    justifyContent: 'space-between',
    borderTopWidth: StyleSheet.hairlineWidth,
    borderBottomWidth: StyleSheet.hairlineWidth,
    borderColor: '#40516a',
  },
  column: { justifyContent: 'center', gap: 14 },
  word: {
    width: 56,
    lineHeight: 36,
    textAlign: 'center',
    fontFamily: Platform.OS === 'ios' ? 'Menlo' : 'monospace',
    fontSize: 16,
    backgroundColor: '#31405a',
    color: '#e5edf8',
    borderRadius: 9,
    overflow: 'hidden',
  },
  branch: { backgroundColor: '#41362c', color: '#ffd390' },
  end: { backgroundColor: '#1e413e', color: '#84e6d1' },
});
