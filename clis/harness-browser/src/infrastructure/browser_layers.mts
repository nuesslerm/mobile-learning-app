// A page script: `wf browser layers` strips its types with Node and calls readLayers in the app's page.
type LayersSpec = { id: string; page?: true } | { member: string } | { screen: true };
interface Paint {
  hex: string;
  alpha: number;
}
interface Side {
  width: number;
  color: Paint;
}
interface Font {
  family: string;
  size: number;
  weight: number;
  italic: boolean;
  lineHeight: number | null;
  letterSpacing: number;
  tabular?: boolean;
}
interface FlexLayout {
  direction: string;
  gap: number;
  padding: number[];
  justify: string;
  align: string;
  wrap: boolean;
}
interface Box {
  x: number;
  y: number;
  width: number;
  height: number;
}
interface Layer extends Box {
  type: string;
  name: string;
  id?: string;
  label?: string;
  role?: string;
  fill?: Paint;
  backgroundImage?: string;
  border?: Record<'top' | 'right' | 'bottom' | 'left', Side | null>;
  radius?: number[];
  opacity?: number;
  shadow?: string;
  backdropFilter?: string;
  clip?: boolean;
  absolute?: boolean;
  held?: string;
  grow?: number;
  alignSelf?: string;
  layout?: FlexLayout;
  characters?: string;
  lines?: number;
  brokenAsShown?: boolean;
  font?: Font;
  align?: string;
  decoration?: string;
  truncated?: boolean;
  placeholder?: boolean;
  field?: boolean;
  svg?: string;
  src?: string;
  pixels?: string;
  unread?: string;
  components?: string[];
  children?: Layer[];
}
interface Edges {
  left: number;
  top: number;
  width: number;
  height: number;
}
type LayersRead = { error: string } | { screen: { width: number; height: number; dpr: number }; origin: { x: number; y: number }; backdrop: Paint | null; layers: number; root: Layer | null };

export async function readLayers(spec: LayersSpec): Promise<LayersRead> {
  const marked = (name: string, value: string) => Array.from(document.querySelectorAll(`[${name}]`)).find((e) => e.getAttribute(name) === value);
  const drawn = (e: Element | undefined): Element | undefined => (e && getComputedStyle(e).display === 'contents' ? drawn(e.firstElementChild ?? undefined) : e);
  const find = (): { root?: Element; asked: string; called: string } => {
    if ('screen' in spec) return { root: document.body, asked: 'screen', called: 'screen' };
    if ('id' in spec) return { root: marked('data-testid', spec.id), asked: spec.id, called: `element with the test id ${spec.id}` };
    return { root: drawn(marked('data-ds-root', spec.member)), asked: spec.member, called: `drawn root of the member ${spec.member}` };
  };
  const { root, asked, called } = find();
  if (!root) return { error: `no ${called}` };
  const whole = 'screen' in spec;
  const paged = whole || ('id' in spec && spec.page === true);
  // What a page draws outside the tree the element is in: an open dialog or sheet, each a child of the body.
  const outside = paged ? Array.from(document.body.children).filter((el) => !el.contains(root) && !root.contains(el)) : [];
  const LIMIT = 2000;
  // A screen is what it shows: what is scrolled out of it is left out.
  const offScreen = (r: Edges) => whole && (r.left >= innerWidth || r.top >= innerHeight || r.left + r.width <= 0 || r.top + r.height <= 0);
  let count = 0;
  // With the page, the element's box is the screen: what is drawn outside its tree is fixed to that.
  const boxOf = (el: Element): Edges => (el === root && paged ? { left: 0, top: 0, width: innerWidth, height: innerHeight } : el.getBoundingClientRect());
  const origin = boxOf(root);
  const round = (n: number) => Math.round(n * 100) / 100;
  const px = (value: string) => round(parseFloat(value) || 0);
  const box = (r: Edges): Box => ({ x: round(r.left - origin.left), y: round(r.top - origin.top), width: round(r.width), height: round(r.height) });
  const hex = (n: number) => Math.round(n).toString(16).padStart(2, '0');
  const probe = document.createElement('canvas').getContext('2d', { willReadFrequently: true });
  // Colors come back as rgb() in the common case; any other notation is painted once and read back.
  const color = (value: string): Paint | null => {
    if (!value || value === 'transparent') return null;
    const m = /^rgba?\(\s*([\d.]+)[,\s]+([\d.]+)[,\s]+([\d.]+)(?:\s*[,/]\s*([\d.]+%?))?\s*\)$/.exec(value);
    let rgba: number[];
    if (m) {
      const a = m[4] === undefined ? 1 : m[4].endsWith('%') ? parseFloat(m[4]) / 100 : parseFloat(m[4]);
      rgba = [parseFloat(m[1]), parseFloat(m[2]), parseFloat(m[3]), a];
    } else if (probe) {
      probe.clearRect(0, 0, 1, 1);
      probe.fillStyle = '#000';
      probe.fillStyle = value;
      probe.fillRect(0, 0, 1, 1);
      const d = probe.getImageData(0, 0, 1, 1).data;
      rgba = [d[0], d[1], d[2], d[3] / 255];
    } else {
      return null;
    }
    if (rgba[3] === 0) return null;
    return { hex: `#${hex(rgba[0])}${hex(rgba[1])}${hex(rgba[2])}`, alpha: round(rgba[3]) };
  };
  const side = (cs: CSSStyleDeclaration, name: string): Side | null => {
    const width = px(cs.getPropertyValue(`border-${name}-width`));
    const paint = color(cs.getPropertyValue(`border-${name}-color`));
    return width > 0 && cs.getPropertyValue(`border-${name}-style`) !== 'none' && paint ? { width, color: paint } : null;
  };
  // An outline right at the box's edge looks like a shadow that only spreads; the browser's own focus ring has the style `auto`.
  const ring = (cs: CSSStyleDeclaration) =>
    cs.outlineStyle === 'solid' && px(cs.outlineWidth) > 0 && px(cs.outlineOffset) === 0 ? `${cs.outlineColor} 0px 0px 0px ${cs.outlineWidth}` : 'none';
  const clips = (overflow: string) => ['hidden', 'clip', 'scroll', 'auto'].includes(overflow);
  const paint = (cs: CSSStyleDeclaration, out: Layer) => {
    const fill = color(cs.backgroundColor);
    if (fill) out.fill = fill;
    if (cs.backgroundImage !== 'none') out.backgroundImage = cs.backgroundImage;
    const border = { top: side(cs, 'top'), right: side(cs, 'right'), bottom: side(cs, 'bottom'), left: side(cs, 'left') };
    if (border.top || border.right || border.bottom || border.left) out.border = border;
    const limit = Math.min(out.width, out.height) / 2;
    const radius = ['top-left', 'top-right', 'bottom-right', 'bottom-left'].map((corner) =>
      round(Math.min(px(cs.getPropertyValue(`border-${corner}-radius`)), limit))
    );
    if (radius.some((r) => r > 0)) out.radius = radius;
    if (Number(cs.opacity) < 1) out.opacity = round(Number(cs.opacity));
    const shadows = [cs.boxShadow, ring(cs)].filter((one) => one !== 'none');
    if (shadows.length) out.shadow = shadows.join(', ');
    const blur = cs.getPropertyValue('backdrop-filter') || cs.getPropertyValue('-webkit-backdrop-filter');
    if (blur && blur !== 'none') out.backdropFilter = blur;
    if (clips(cs.overflowX) || clips(cs.overflowY)) out.clip = true;
  };
  const layout = (el: Element, cs: CSSStyleDeclaration, out: Layer) => {
    if (cs.position === 'absolute' || cs.position === 'fixed') {
      out.absolute = true;
      // The computed map keeps `auto` where the style names no edge; getComputedStyle answers a length either way.
      const placed = el.computedStyleMap();
      const held = ['top', 'right', 'bottom', 'left'].filter((edge) => String(placed.get(edge)) !== 'auto');
      if (held.length) out.held = held.map((edge) => edge[0]).join('');
    }
    if (Number(cs.flexGrow) > 0) out.grow = Number(cs.flexGrow);
    if (cs.alignSelf !== 'auto') out.alignSelf = cs.alignSelf;
    if (!cs.display.includes('flex')) return;
    const row = cs.flexDirection.startsWith('row');
    out.layout = {
      direction: cs.flexDirection,
      gap: px(row ? cs.columnGap : cs.rowGap),
      padding: [px(cs.paddingTop), px(cs.paddingRight), px(cs.paddingBottom), px(cs.paddingLeft)],
      justify: cs.justifyContent,
      align: cs.alignItems,
      wrap: cs.flexWrap !== 'nowrap',
    };
  };
  const font = (cs: CSSStyleDeclaration): Font => ({
    family: cs.fontFamily.split(',')[0].trim().replace(/^["']|["']$/g, ''),
    size: px(cs.fontSize),
    weight: Number(cs.fontWeight) || 400,
    italic: cs.fontStyle === 'italic',
    lineHeight: cs.lineHeight === 'normal' ? null : px(cs.lineHeight),
    letterSpacing: cs.letterSpacing === 'normal' ? 0 : px(cs.letterSpacing),
    ...(cs.fontVariantNumeric.includes('tabular-nums') ? { tabular: true } : {}),
  });
  const transform = (text: string, cs: CSSStyleDeclaration) =>
    cs.textTransform === 'uppercase' ? text.toUpperCase() : cs.textTransform === 'lowercase' ? text.toLowerCase() : text;
  const textLayer = (characters: string, rect: Edges, lines: number, cs: CSSStyleDeclaration, paintColor: string, el: Element): Layer => {
    count += 1;
    const out: Layer = { type: 'text', name: characters.slice(0, 40), ...box(rect), characters, lines, font: font(cs), align: cs.textAlign };
    const fill = color(paintColor);
    if (fill) out.fill = fill;
    if (cs.textDecorationLine && cs.textDecorationLine !== 'none') out.decoration = cs.textDecorationLine;
    // The range of a cut text measures all of its words: the box is what the page leaves of them.
    if (cs.textOverflow === 'ellipsis' && el.scrollWidth > el.clientWidth) {
      out.truncated = true;
      const end = el.getBoundingClientRect().right - px(cs.borderRightWidth) - px(cs.paddingRight);
      out.width = round(Math.max(0, Math.min(rect.width, end - rect.left)));
    }
    return out;
  };
  // Code keeps its spaces and line breaks (`white-space: pre` and its kin); other text shows a run of them as one space.
  const keepsSpaces = (cs: CSSStyleDeclaration) => ['pre', 'pre-wrap', 'break-spaces'].includes(cs.whiteSpace) || ['preserve', 'break-spaces'].includes(cs.getPropertyValue('white-space-collapse'));
  const said = (text: string, cs: CSSStyleDeclaration) => transform(keepsSpaces(cs) && text.trim() ? text.replace(/\r\n?/g, '\n').trimEnd() : text.replace(/\s+/g, ' ').trim(), cs);
  // Where the shown characters of a text start and end in it: the spaces that end a text show nothing and take no part
  // in its box, nor do those that start one unless the page keeps them.
  const shown = (text: string, cs: CSSStyleDeclaration): [number, number] => [keepsSpaces(cs) ? 0 : text.length - text.trimStart().length, text.trimEnd().length];
  // The boxes a line break cuts something into, one a line.
  const rows = (rects: Iterable<DOMRect>): Edges[] => {
    const lines = new Map<number, { left: number; top: number; right: number; bottom: number }>();
    for (const r of rects) {
      if (r.width === 0 || r.height === 0) continue;
      const line = lines.get(Math.round(r.top));
      if (line) [line.left, line.right, line.bottom] = [Math.min(line.left, r.left), Math.max(line.right, r.right), Math.max(line.bottom, r.bottom)];
      else lines.set(Math.round(r.top), { left: r.left, top: r.top, right: r.right, bottom: r.bottom });
    }
    return Array.from(lines.values(), (line) => ({ left: line.left, top: line.top, width: line.right - line.left, height: line.bottom - line.top }));
  };
  // An inline box with a fill or a border that a line break cuts is painted a line at a time; else nothing.
  const broken = (el: Element, cs: CSSStyleDeclaration): Edges[] => {
    const painted = color(cs.backgroundColor) || ['top', 'right', 'bottom', 'left'].some((name) => side(cs, name));
    const lines = cs.display === 'inline' && painted ? rows(el.getClientRects()) : [];
    return lines.length > 1 ? lines : [];
  };
  // The words of each line of a text, with the line's own box.
  const linesOf = (node: Node, range: Range, cs: CSSStyleDeclaration, el: Element): Layer[] => {
    const text = node.nodeValue ?? '';
    const spans: { from: number; to: number; top: number }[] = [];
    const kept = keepsSpaces(cs);
    for (let at = 0; at < text.length; at += 1) {
      if (kept ? /[\r\n]/.test(text[at]) : /\s/.test(text[at])) continue;
      range.setStart(node, at);
      range.setEnd(node, at + 1);
      const top = Math.round(range.getBoundingClientRect().top);
      const last = spans[spans.length - 1];
      if (last?.top === top) last.to = at + 1;
      else spans.push({ from: at, to: at + 1, top });
    }
    return spans.flatMap(({ from, to }) => {
      const end = from + text.slice(from, to).trimEnd().length;
      if (end === from) return [];
      range.setStart(node, from);
      range.setEnd(node, end);
      return [textLayer(said(text.slice(from, end), cs), range.getBoundingClientRect(), 1, cs, cs.color, el)];
    });
  };
  const textOf = (node: Node, el: Element, cs: CSSStyleDeclaration, ink = cs.color): Layer[] => {
    const characters = said(node.nodeValue ?? '', cs);
    if (!characters) return [];
    const range = document.createRange();
    const [from, to] = shown(node.nodeValue ?? '', cs);
    range.setStart(node, from);
    range.setEnd(node, to);
    const rect = range.getBoundingClientRect();
    if (rect.width === 0 || rect.height === 0 || offScreen(rect)) return [];
    const lines = rows(range.getClientRects());
    // A run that starts part-way along a line is no box of wrapped text: the canvas would start it at the line's edge.
    const startsWithin = ['start', 'left'].includes(cs.textAlign) && lines.slice(1).some((line) => line.left < lines[0].left - 0.5);
    if (lines.length > 1 && (startsWithin || broken(el, cs).length)) return linesOf(node, range, cs, el);
    const text = textLayer(characters, rect, lines.length, cs, ink, el);
    // A screen stays as large as it is, so its text breaks where the page broke it.
    const shownAs = whole && lines.length > 1 && !text.truncated ? linesOf(node, range, cs, el) : [];
    return [shownAs.length === lines.length ? { ...text, characters: shownAs.map((line) => line.characters).join('\n'), brokenAsShown: true } : text];
  };
  // A field of one of these types shows no text; a password shows a dot for each character.
  const TEXTLESS = ['checkbox', 'radio', 'range', 'color', 'file', 'hidden', 'image'];
  const fieldText = (el: HTMLInputElement | HTMLTextAreaElement, cs: CSSStyleDeclaration): Layer | null => {
    if (TEXTLESS.includes(el.type)) return null;
    const placeholder = !el.value && Boolean(el.placeholder);
    const characters = el.type === 'password' ? '\u2022'.repeat(el.value.length) || el.placeholder : el.value || el.placeholder;
    if (!characters) return null;
    const r = el.getBoundingClientRect();
    const inner = {
      left: r.left + px(cs.borderLeftWidth) + px(cs.paddingLeft),
      top: r.top + px(cs.borderTopWidth) + px(cs.paddingTop),
      width: r.width - px(cs.borderLeftWidth) - px(cs.borderRightWidth) - px(cs.paddingLeft) - px(cs.paddingRight),
      height: r.height - px(cs.borderTopWidth) - px(cs.borderBottomWidth) - px(cs.paddingTop) - px(cs.paddingBottom),
    };
    // A text area starts its text at the top on its own line height; a one-line field centres one line in its box.
    const held = el.tagName === 'TEXTAREA' && cs.lineHeight !== 'normal' ? Math.max(1, Math.round(inner.height / px(cs.lineHeight))) : 1;
    const out = textLayer(characters, inner, held, cs, placeholder ? getComputedStyle(el, '::placeholder').color : cs.color, el);
    out.field = true;
    if (placeholder) out.placeholder = true;
    return out;
  };
  const DASH_STEP = 0.5;
  const SVG_PLACE = ['x', 'y', 'width', 'height', 'x1', 'y1', 'x2', 'y2', 'cx', 'cy', 'r', 'rx', 'ry'];
  const SVG_PAINT = ['fill', 'stroke', 'stroke-width', 'stroke-linecap', 'stroke-linejoin', 'opacity', 'fill-opacity', 'stroke-opacity'];
  // A canvas draws no dash offset, so a dashed stroke is written as the lines of the dashes that show.
  const dashes = (node: Element, cs: CSSStyleDeclaration): string | null => {
    const lengths = cs.strokeDasharray.split(/[\s,]+/).map(parseFloat).filter((length) => length >= 0);
    if (!(node instanceof SVGGeometryElement) || !lengths.some((length) => length > 0)) return null;
    const pattern = lengths.length % 2 ? [...lengths, ...lengths] : lengths;
    const [whole, period] = [node.getTotalLength(), pattern.reduce((sum, length) => sum + length, 0)];
    const lines: string[] = [];
    let from = -((((parseFloat(cs.strokeDashoffset) || 0) % period) + period) % period);
    for (let at = 0; from < whole; at += 1) {
      const to = from + pattern[at % pattern.length];
      const [start, end] = [Math.max(from, 0), Math.min(to, whole)];
      if (at % 2 === 0 && end > start) {
        const steps = Math.max(1, Math.ceil((end - start) / DASH_STEP));
        const points = Array.from({ length: steps + 1 }, (_, step) => node.getPointAtLength(start + ((end - start) * step) / steps));
        lines.push(points.map((point, step) => `${step ? 'L' : 'M'}${Math.round(point.x * 100) / 100} ${Math.round(point.y * 100) / 100}`).join(''));
      }
      from = to;
    }
    return lines.join('');
  };
  type Spot = [number, number];
  const SVG = 'http://www.w3.org/2000/svg';
  const fixedStroke = (cs: CSSStyleDeclaration) => cs.getPropertyValue('vector-effect') === 'non-scaling-stroke';
  // The corners of a shape in its own units, and whether it closes; a curve is walked along in steps `scale` makes fine.
  const corners = (node: SVGGeometryElement, scale: number): [{ x: number; y: number }[], boolean] => {
    if (node instanceof SVGLineElement) {
      const [x1, y1, x2, y2] = [node.x1, node.y1, node.x2, node.y2].map((end) => end.baseVal.value);
      return [[{ x: x1, y: y1 }, { x: x2, y: y2 }], false];
    }
    if (node instanceof SVGPolylineElement || node instanceof SVGPolygonElement) {
      return [Array.from({ length: node.points.numberOfItems }, (_, at) => node.points.getItem(at)), node instanceof SVGPolygonElement];
    }
    if (node instanceof SVGRectElement && !node.rx.baseVal.value && !node.ry.baseVal.value) {
      const [x, y, width, height] = [node.x, node.y, node.width, node.height].map((part) => part.baseVal.value);
      return [[{ x, y }, { x: x + width, y }, { x: x + width, y: y + height }, { x, y: y + height }], true];
    }
    const whole = node.getTotalLength();
    const steps = Math.max(1, Math.ceil((whole * scale) / DASH_STEP));
    return [Array.from({ length: steps + 1 }, (_, step) => node.getPointAtLength((whole * step) / steps)), false];
  };
  // The parts of a line of points that a dash pattern shows.
  const cut = (points: Spot[], pattern: number[], offset: number): Spot[][] => {
    const period = pattern.reduce((sum, length) => sum + length, 0);
    const shown: Spot[][] = [];
    let [at, left, skip] = [0, pattern[0], ((offset % period) + period) % period];
    while (skip >= left && skip > 0) [skip, at, left] = [skip - left, at + 1, pattern[(at + 1) % pattern.length]];
    left -= skip;
    let run: Spot[] | null = at % 2 === 0 ? [points[0]] : null;
    for (let next = 1; next < points.length; next += 1) {
      const to = points[next];
      let from = points[next - 1];
      let length = Math.hypot(to[0] - from[0], to[1] - from[1]);
      // A dash that ends where the line does is whole: no sliver of the next one follows it.
      while (length > left + 0.005) {
        const turn: Spot = [from[0] + ((to[0] - from[0]) * left) / length, from[1] + ((to[1] - from[1]) * left) / length];
        if (run) shown.push([...run, turn]);
        [run, length, from, at] = [run ? null : [turn], length - left, turn, at + 1];
        left = pattern[at % pattern.length];
      }
      left -= length;
      run?.push(to);
    }
    if (run && run.length > 1) shown.push(run);
    return shown;
  };
  const traced = (runs: Spot[][], closed: boolean) =>
    runs.map((run) => run.map(([x, y], at) => `${at ? 'L' : 'M'}${round(x)} ${round(y)}`).join('') + (closed ? 'Z' : '')).join('');
  // A canvas scales a stroke with its drawing, so a drawing stretched unevenly, or one whose strokes keep their width
  // whatever its scale, is written in the page's own pixels: each shape as the path of where its corners fall.
  const flatMarkup = (el: Element, box: { width: number; height: number }, lifted: Element[]) => {
    const edge = el.getBoundingClientRect();
    const copy = el.cloneNode(true) as Element;
    for (const name of ['preserveAspectRatio', 'x', 'y']) copy.removeAttribute(name);
    copy.setAttribute('width', String(box.width));
    copy.setAttribute('height', String(box.height));
    copy.setAttribute('viewBox', `0 0 ${round(box.width)} ${round(box.height)}`);
    const from = [el, ...Array.from(el.querySelectorAll('*'))];
    const to = [copy, ...Array.from(copy.querySelectorAll('*'))];
    from.forEach((node, i) => {
      const cs = getComputedStyle(node);
      for (const name of SVG_PAINT) to[i].setAttribute(name, cs.getPropertyValue(name));
      for (const name of ['class', 'style', 'transform', 'vector-effect']) to[i].removeAttribute(name);
      const lens = node instanceof SVGGeometryElement ? node.getScreenCTM() : null;
      if (!(node instanceof SVGGeometryElement) || !lens) return;
      const grown = fixedStroke(cs) ? 1 : Math.sqrt(Math.abs(lens.a * lens.d - lens.b * lens.c));
      const [at, closed] = corners(node, Math.max(Math.hypot(lens.a, lens.b), Math.hypot(lens.c, lens.d)));
      const points = at.map(({ x, y }): Spot => [lens.a * x + lens.c * y + lens.e - edge.left, lens.b * x + lens.d * y + lens.f - edge.top]);
      const lengths = cs.strokeDasharray.split(/[\s,]+/).map((length) => parseFloat(length) * grown).filter((length) => length >= 0);
      const dashed = cs.stroke !== 'none' && lengths.some((length) => length > 0);
      const path = (d: string, paints: Record<string, string>) => {
        const shape = document.createElementNS(SVG, 'path');
        for (const name of SVG_PAINT) shape.setAttribute(name, paints[name] ?? to[i].getAttribute(name) ?? '');
        shape.setAttribute('stroke-width', String(round(px(cs.strokeWidth) * grown)));
        shape.setAttribute('d', d);
        to[i].before(shape);
      };
      // A line holds no room to fill, whatever fill it names.
      const filled = cs.fill !== 'none' && !(node instanceof SVGLineElement);
      if (!dashed || filled) path(traced([points], closed), { ...(dashed ? { stroke: 'none' } : {}), ...(filled ? {} : { fill: 'none' }) });
      if (dashed) {
        const outline = closed ? [...points, points[0]] : points;
        path(traced(cut(outline, lengths.length % 2 ? [...lengths, ...lengths] : lengths, (parseFloat(cs.strokeDashoffset) || 0) * grown), false), { fill: 'none' });
      }
      to[i].remove();
    });
    for (const text of lifted) to[from.indexOf(text)].remove();
    return new XMLSerializer().serializeToString(copy);
  };
  const svgMarkup = (el: Element, box: { width: number; height: number }, lifted: Element[]) => {
    const lens = el instanceof SVGGraphicsElement ? el.getScreenCTM() : null;
    const uneven = lens !== null && Math.abs(Math.abs(lens.a) - Math.abs(lens.d)) > 0.001 * Math.abs(lens.a);
    if (uneven || Array.from(el.querySelectorAll('*')).some((node) => fixedStroke(getComputedStyle(node)))) return flatMarkup(el, box, lifted);
    const copy = el.cloneNode(true) as Element;
    // A share of the page's box means nothing off the page: such a size is written as the box's own.
    for (const side of ['width', 'height'] as const) if (copy.getAttribute(side)?.endsWith('%')) copy.setAttribute(side, String(box[side]));
    const from = [el, ...Array.from(el.querySelectorAll('*'))];
    const to = [copy, ...Array.from(copy.querySelectorAll('*'))];
    from.forEach((node, i) => {
      const cs = getComputedStyle(node);
      for (const name of SVG_PAINT) to[i].setAttribute(name, cs.getPropertyValue(name));
      to[i].removeAttribute('class');
      to[i].removeAttribute('style');
      // A place given as a share of the drawing is written as the length it comes to there.
      for (const name of i ? SVG_PLACE : []) {
        const length = (node as unknown as Record<string, { baseVal?: { value: number } } | undefined>)[name]?.baseVal;
        if (length && to[i].getAttribute(name)?.endsWith('%')) to[i].setAttribute(name, String(round(length.value)));
      }
      const shown = dashes(node, cs);
      if (shown === null) return;
      const line = document.createElementNS('http://www.w3.org/2000/svg', 'path');
      for (const name of [...SVG_PAINT, 'transform']) if (to[i].hasAttribute(name)) line.setAttribute(name, to[i].getAttribute(name) ?? '');
      line.setAttribute('d', shown);
      line.setAttribute('fill', 'none');
      to[i].setAttribute('stroke', 'none');
      to[i].after(line);
      if (cs.fill === 'none') to[i].remove();
    });
    for (const text of lifted) to[from.indexOf(text)].remove();
    return new XMLSerializer().serializeToString(copy);
  };
  const hidden = (cs: CSSStyleDeclaration) => cs.display === 'none' || cs.visibility === 'hidden' || Number(cs.opacity) === 0;
  const filled = (part: Element) => {
    const cs = getComputedStyle(part);
    return !hidden(cs) && cs.fill !== 'none' && color(cs.fill) !== null;
  };
  // The words a drawing sets upright at their own size are text like any other; turned or scaled ones stay in its markup.
  const wordsOf = (el: Element): { lifted: Element[]; words: Layer[] } => {
    const lifted = Array.from(el.querySelectorAll('text')).filter((text) => {
      const lens = text.getScreenCTM();
      const plain = lens !== null && [lens.a - 1, lens.b, lens.c, lens.d - 1].every((part) => Math.abs(part) < 0.001);
      return plain && [text, ...Array.from(text.querySelectorAll('*'))].every(filled);
    });
    const words = lifted.flatMap((text) => {
      const walker = document.createTreeWalker(text, NodeFilter.SHOW_TEXT);
      const found: Layer[] = [];
      for (let node = walker.nextNode(); node; node = walker.nextNode()) {
        const holder = node.parentElement ?? text;
        const cs = getComputedStyle(holder);
        found.push(...textOf(node, holder, cs, cs.fill));
      }
      return found;
    });
    return { lifted, words };
  };
  const vector = (address: string): SVGSVGElement | null => {
    const [, coding, data] = /^data:image\/svg\+xml([^,]*),(.*)$/s.exec(address) ?? [];
    if (data === undefined) return null;
    const markup = coding.endsWith(';base64') ? atob(data) : decodeURIComponent(data.replace(/%(?![\da-f]{2})/gi, '%25'));
    const drawing = new DOMParser().parseFromString(markup, 'image/svg+xml').documentElement;
    return drawing instanceof SVGSVGElement ? drawing : null;
  };
  const sizeOf = ({ viewBox, width, height }: SVGSVGElement) => (viewBox.baseVal?.width ? viewBox.baseVal : { width: width.baseVal.value, height: height.baseVal.value });
  /** The drawing in the middle of a frame, as large as fits; null where the page crops or stretches it. */
  const fitted = (drawing: SVGSVGElement, frame: Edges, fit: string): Layer | null => {
    const { width, height } = sizeOf(drawing);
    const scale = Math.min(frame.width / width, frame.height / height);
    const place = { left: frame.left + (frame.width - width * scale) / 2, top: frame.top + (frame.height - height * scale) / 2, width: width * scale, height: height * scale };
    const sameShape = Math.abs(place.width - frame.width) < 1 && Math.abs(place.height - frame.height) < 1;
    if (!(scale > 0) || !(fit === 'contain' || (fit === 'fill' && sameShape))) return null;
    if (!drawing.hasAttribute('viewBox')) drawing.setAttribute('viewBox', `0 0 ${width} ${height}`);
    drawing.setAttribute('width', String(round(place.width)));
    drawing.setAttribute('height', String(round(place.height)));
    return { type: 'svg', name: 'picture', ...box(place), svg: svgMarkup(drawing, place, []) };
  };
  // A vector picture shown whole is written as the drawing it holds; any other picture stays an image or a background.
  const pictureOf = (el: Element, cs: CSSStyleDeclaration): Layer | null => {
    const image = el instanceof HTMLImageElement ? el : null;
    const drawing = vector(image ? image.currentSrc || image.src : cs.backgroundImage.replace(/^url\("(.*)"\)$/s, '$1').replace(/\\(.)/g, '$1'));
    if (!drawing) return null;
    // Only what is in the page has computed paints and a size.
    document.body.append(drawing);
    const picture = fitted(drawing, el.getBoundingClientRect(), image ? cs.objectFit : cs.backgroundSize);
    drawing.remove();
    return picture;
  };
  // A `display: contents` element has no box: its children count as the parent's, and a root marker on it names them.
  const collect = (el: Element, cs: CSSStyleDeclaration, names: string[], into: Layer[]) => {
    for (const node of Array.from(el.childNodes)) {
      const inner = node instanceof Element ? getComputedStyle(node) : null;
      if (node instanceof Element && inner?.display === 'contents') {
        const name = node.getAttribute('data-ds-root');
        collect(node, inner, name ? [...names, name] : names, into);
        continue;
      }
      const held = node instanceof Element ? pieces(node) : node.nodeType === Node.TEXT_NODE ? textOf(node, el, cs) : [];
      for (const child of held) {
        if (names.length) child.components = names;
        into.push(child);
      }
    }
  };
  const named = (el: Element, tag: string, isRoot: boolean): Layer => {
    const [testId, label, role] = ['data-testid', 'aria-label', 'role'].map((name) => el.getAttribute(name));
    const out: Layer = { type: 'frame', name: isRoot ? asked : testId || label || tag, ...box(boxOf(el)) };
    if (testId && !isRoot) out.id = testId;
    if (label && label !== out.name) out.label = label;
    if (role) out.role = role;
    return out;
  };
  // How large a picture is drawn in a box, as a share of its own size; undefined for a fit the page script does not know.
  const scaled = (fit: string, across: number, down: number): [number, number] | undefined => {
    if (fit === 'cover') return [Math.max(across, down), Math.max(across, down)];
    if (fit === 'contain') return [Math.min(across, down), Math.min(across, down)];
    return fit === 'fill' || fit === '100% 100%' ? [across, down] : undefined;
  };
  const loaded = async (address: string): Promise<HTMLImageElement> => {
    const image = new Image();
    image.crossOrigin = 'anonymous';
    image.src = address;
    await image.decode();
    return image;
  };
  const forgets = (canvas: HTMLCanvasElement): boolean => {
    if (canvas.getContext('2d')) return false;
    const drawn = canvas.getContext('webgl2') ?? canvas.getContext('webgl');
    return drawn?.getContextAttributes()?.preserveDrawingBuffer === false;
  };
  const drawnSize = (source: HTMLImageElement | HTMLVideoElement | HTMLCanvasElement): [number, number] => {
    if (source instanceof HTMLImageElement) return [source.naturalWidth, source.naturalHeight];
    return source instanceof HTMLVideoElement ? [source.videoWidth, source.videoHeight] : [source.width, source.height];
  };
  // What a box shows that only a picture can, as a PNG of the box's size: a screenshot would hold what stands on it too.
  const pixelsOf = async (el: Element, cs: CSSStyleDeclaration, { width, height }: { width: number; height: number }): Promise<string> => {
    const own = el instanceof HTMLCanvasElement ? el : null;
    if (own && forgets(own)) throw new Error('a WebGL canvas forgets its pixels: open the session with --keep-drawings');
    const image = el instanceof HTMLImageElement ? el : null;
    const film = el instanceof HTMLVideoElement ? el : null;
    const source = own ?? film ?? (await loaded(image ? image.currentSrc || image.src : cs.backgroundImage.slice(5, -2)));
    const [wide, tall] = drawnSize(source);
    const background = !(own ?? film ?? image);
    const fit = background ? cs.backgroundSize : cs.objectFit;
    const scale = scaled(fit, width / wide, height / tall);
    const at = (background ? cs.backgroundPosition : cs.objectPosition).split(' ').map((part) => (part.endsWith('%') ? parseFloat(part) / 100 : NaN));
    if (!scale || at.length !== 2 || at.some(Number.isNaN)) throw new Error(`a picture placed by ${fit} at ${at.join(' ')}`);
    const sheet = document.createElement('canvas');
    [sheet.width, sheet.height] = [width, height].map((side) => Math.max(1, Math.round(side * devicePixelRatio)));
    const pen = sheet.getContext('2d');
    if (!pen) throw new Error('the page gives no canvas to draw on');
    pen.imageSmoothingQuality = 'high';
    pen.scale(devicePixelRatio, devicePixelRatio);
    const [broad, high] = [wide * scale[0], tall * scale[1]];
    pen.drawImage(source, (width - broad) * at[0], (height - high) * at[1], broad, high);
    return sheet.toDataURL('image/png').replace(/^[^,]*,/, '');
  };
  // A page inside the page is read by this same function where it runs; one of another origin gives no access.
  const inside = async (el: HTMLIFrameElement, out: Layer): Promise<void> => {
    const page = el.contentDocument && (el.contentWindow as (Window & typeof globalThis) | null);
    if (!page) throw new Error('a page of another origin');
    const read: LayersRead = await page.eval(`(${readLayers.toString()})({ screen: true })`);
    if ('error' in read) throw new Error(read.error);
    if (!read.root) return;
    const [right, down] = [out.x + el.clientLeft, out.y + el.clientTop];
    const moved = (one: Layer): Layer => ({ ...one, x: round(one.x + right), y: round(one.y + down), ...(one.children && { children: one.children.map(moved) }) });
    count += read.layers;
    Object.assign(out, { type: 'frame', clip: true, children: [{ ...moved(read.root), ...(read.backdrop && { fill: read.root.fill ?? read.backdrop }) }] });
  };
  const loading: Promise<void>[] = [];
  const pictured = (out: Layer, el: Element, cs: CSSStyleDeclaration): Layer => {
    if (!whole || !(['image', 'canvas', 'video', 'iframe'].includes(out.type) || out.backgroundImage?.startsWith('url("'))) return out;
    const read = el instanceof HTMLIFrameElement ? inside(el, out) : pixelsOf(el, cs, out).then((pixels) => void (out.pixels = pixels));
    loading.push(read.catch((error) => void (out.unread = String(error))));
    return out;
  };
  // What is one layer whatever it holds; undefined for a box whose children are layers of their own.
  const leaf = (el: Element, cs: CSSStyleDeclaration, tag: string, out: Layer): Layer | undefined => {
    const picture = pictureOf(el, cs);
    if (picture) {
      count += 1;
      const { backgroundImage: _drawn, ...frame } = out;
      return { ...frame, children: [picture, ...childrenOf(el, cs)] };
    }
    if (el instanceof HTMLImageElement) return { ...out, type: 'image', src: el.currentSrc || el.src };
    return tag === 'canvas' || tag === 'video' || tag === 'iframe' ? { ...out, type: tag } : undefined;
  };
  const childrenOf = (el: Element, cs: CSSStyleDeclaration): Layer[] => {
    if (el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement) {
      const text = fieldText(el, cs);
      return text ? [text] : [];
    }
    const children: Layer[] = [];
    collect(el, cs, [], children);
    return children;
  };
  const layer = (el: Element, isRoot: boolean): Layer | null => {
    if (count >= LIMIT) return null;
    const cs = getComputedStyle(el);
    if (hidden(cs)) return null;
    const tag = el.tagName.toLowerCase();
    const out = named(el, tag, isRoot);
    if (tag === 'svg') {
      const edge = el.getBoundingClientRect();
      const { width, height } = edge;
      if (width === 0 || height === 0 || offScreen(edge)) return null;
      count += 1;
      const { lifted, words } = wordsOf(el);
      const svg = svgMarkup(el, { width, height }, lifted);
      if (!words.length) return { ...out, type: 'svg', svg };
      count += 1;
      const { x, y } = out;
      return { ...out, children: [{ type: 'svg', name: 'svg', x, y, width: out.width, height: out.height, svg }, ...words] };
    }
    paint(cs, out);
    layout(el, cs, out);
    const gone = !isRoot && offScreen(el.getBoundingClientRect());
    const single = gone ? undefined : leaf(el, cs, tag, out);
    if (single) {
      count += 1;
      return pictured(single, el, cs);
    }
    const children = childrenOf(el, cs);
    const painted = out.fill || out.backgroundImage || out.border || out.shadow || out.backdropFilter;
    if (!isRoot && (gone || !painted) && children.length === 0) return null;
    count += 1;
    if (children.length) out.children = children;
    return pictured(out, el, cs);
  };
  // A painted inline box a line break cuts, as one box a line: each holds what lies on its line, the first keeps the
  // start's corners and edge, the last the end's.
  const pieces = (el: Element): Layer[] => {
    const whole = layer(el, false);
    const lines = whole?.type === 'frame' ? broken(el, getComputedStyle(el)) : [];
    if (!whole || lines.length === 0) return whole ? [whole] : [];
    count += lines.length - 1;
    return lines.map((line, at) => {
      const [first, last] = [at === 0, at === lines.length - 1];
      const piece: Layer = { ...whole, ...box(line) };
      const limit = Math.min(piece.width, piece.height) / 2;
      if (whole.radius) piece.radius = whole.radius.map((r, corner) => ((corner === 0 || corner === 3 ? first : last) ? round(Math.min(r, limit)) : 0));
      if (whole.border) piece.border = { ...whole.border, left: first ? whole.border.left : null, right: last ? whole.border.right : null };
      const held = (whole.children ?? []).filter((child) => child.y + child.height / 2 >= piece.y && child.y + child.height / 2 < piece.y + piece.height);
      if (held.length) piece.children = held;
      else delete piece.children;
      return piece;
    });
  };
  const tree = layer(root, true);
  const beside = tree ? outside.flatMap(pieces) : [];
  if (tree && beside.length) tree.children = [...(tree.children ?? []), ...beside];
  if (count >= LIMIT) return { error: `the ${called} holds more than ${LIMIT} layers` };
  await Promise.all(loading);
  const edge = boxOf(root);
  // elementsFromPoint skips what takes no pointer events, so the search is by box: the last opaque one in document order.
  const behind = (): Paint | null => {
    const corner = { x: Math.max(edge.left - 1, 0), y: Math.max(edge.top - 1, 0) };
    let backdrop: Paint | null = null;
    for (const e of document.querySelectorAll('*')) {
      if (root.contains(e) || outside.some((one) => one.contains(e)) || !e.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true })) continue;
      const r = e.getBoundingClientRect();
      if (corner.x < r.left || corner.x >= r.right || corner.y < r.top || corner.y >= r.bottom) continue;
      const paint = color(getComputedStyle(e).backgroundColor);
      if (paint?.alpha === 1) backdrop = paint;
    }
    // The body's colour paints the whole canvas even where the body's own box does not reach.
    return backdrop ?? [document.body, document.documentElement].map((e) => color(getComputedStyle(e).backgroundColor)).find((paint) => paint?.alpha === 1) ?? null;
  };
  return { screen: { width: innerWidth, height: innerHeight, dpr: devicePixelRatio }, origin: { x: round(edge.left), y: round(edge.top) }, backdrop: behind(), layers: count, root: tree };
}
