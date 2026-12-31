// A page script: `wf browser layers` strips its types with Node and calls readLayers in the app's page.
type LayersSpec = { id: string } | { member: string };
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
  font?: Font;
  align?: string;
  decoration?: string;
  truncated?: boolean;
  placeholder?: boolean;
  field?: boolean;
  svg?: string;
  src?: string;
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

export function readLayers(spec: LayersSpec): LayersRead {
  const marked = (name: string, value: string) => Array.from(document.querySelectorAll(`[${name}]`)).find((e) => e.getAttribute(name) === value);
  const drawn = (e: Element | undefined): Element | undefined => (e && getComputedStyle(e).display === 'contents' ? drawn(e.firstElementChild ?? undefined) : e);
  const root = 'id' in spec ? marked('data-testid', spec.id) : drawn(marked('data-ds-root', spec.member));
  if (!root) return { error: 'id' in spec ? `no element with the test id ${spec.id}` : `no drawn root of the member ${spec.member}` };
  const [asked, called] = 'id' in spec ? [spec.id, `the element with the test id ${spec.id}`] : [spec.member, `the member ${spec.member}`];
  const LIMIT = 2000;
  let count = 0;
  const origin = root.getBoundingClientRect();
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
    if (cs.boxShadow !== 'none') out.shadow = cs.boxShadow;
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
    if (cs.textOverflow === 'ellipsis' && el.scrollWidth > el.clientWidth) out.truncated = true;
    return out;
  };
  const textOf = (node: Node, el: Element, cs: CSSStyleDeclaration): Layer | null => {
    const characters = transform((node.nodeValue ?? '').replace(/\s+/g, ' ').trim(), cs);
    if (!characters) return null;
    const range = document.createRange();
    range.selectNodeContents(node);
    const rect = range.getBoundingClientRect();
    if (rect.width === 0 || rect.height === 0) return null;
    const tops = new Set(Array.from(range.getClientRects()).map((r) => Math.round(r.top)));
    return textLayer(characters, rect, tops.size, cs, cs.color, el);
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
  const svgMarkup = (el: Element, box: { width: number; height: number }) => {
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
    return new XMLSerializer().serializeToString(copy);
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
      const child = node instanceof Element ? layer(node, false) : node.nodeType === Node.TEXT_NODE ? textOf(node, el, cs) : null;
      if (!child) continue;
      if (names.length) child.components = names;
      into.push(child);
    }
  };
  const hidden = (cs: CSSStyleDeclaration) => cs.display === 'none' || cs.visibility === 'hidden' || Number(cs.opacity) === 0;
  const named = (el: Element, tag: string, isRoot: boolean): Layer => {
    const [testId, label, role] = ['data-testid', 'aria-label', 'role'].map((name) => el.getAttribute(name));
    const out: Layer = { type: 'frame', name: isRoot ? asked : testId || label || tag, ...box(el.getBoundingClientRect()) };
    if (testId && !isRoot) out.id = testId;
    if (label && label !== out.name) out.label = label;
    if (role) out.role = role;
    return out;
  };
  // What is one layer whatever it holds; undefined for a box whose children are layers of their own.
  const leaf = (el: Element, tag: string, out: Layer): Layer | undefined => {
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
      const { width, height } = el.getBoundingClientRect();
      if (width === 0 || height === 0) return null;
      count += 1;
      return { ...out, type: 'svg', svg: svgMarkup(el, { width, height }) };
    }
    paint(cs, out);
    layout(el, cs, out);
    const whole = leaf(el, tag, out);
    if (whole) {
      count += 1;
      return whole;
    }
    const children = childrenOf(el, cs);
    const painted = out.fill || out.backgroundImage || out.border || out.shadow || out.backdropFilter;
    if (!isRoot && !painted && children.length === 0) return null;
    count += 1;
    if (children.length) out.children = children;
    return out;
  };
  const tree = layer(root, true);
  if (count >= LIMIT) return { error: `${called} holds more than ${LIMIT} layers` };
  const edge = root.getBoundingClientRect();
  // elementsFromPoint skips what takes no pointer events, so the search is by box: the last opaque one in document order.
  const corner = { x: Math.max(edge.left - 1, 0), y: Math.max(edge.top - 1, 0) };
  let backdrop: Paint | null = null;
  for (const e of document.querySelectorAll('*')) {
    if (root.contains(e) || !e.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true })) continue;
    const r = e.getBoundingClientRect();
    if (corner.x < r.left || corner.x >= r.right || corner.y < r.top || corner.y >= r.bottom) continue;
    const paint = color(getComputedStyle(e).backgroundColor);
    if (paint?.alpha === 1) backdrop = paint;
  }
  // The body's colour paints the whole canvas even where the body's own box does not reach.
  backdrop ??= [document.body, document.documentElement].map((e) => color(getComputedStyle(e).backgroundColor)).find((paint) => paint?.alpha === 1) ?? null;
  return { screen: { width: innerWidth, height: innerHeight, dpr: devicePixelRatio }, origin: { x: round(edge.left), y: round(edge.top) }, backdrop, layers: count, root: tree };
}
