import type { GlyphContour } from '../domain/glyphGeometry';
import type { CanvasSize, Point } from '../domain/strokes';

const ARROW = 11;

/** The glyph's rings as one path, scaled into the pad. */
export function outlinePath(
  contours: readonly GlyphContour[],
  size: CanvasSize
): string {
  return contours
    .map((contour) => {
      const points = contour.map(
        (point) =>
          `${(point.x * size.width).toFixed(1)} ${(point.y * size.height).toFixed(1)}`
      );
      return points.length > 0 ? `M ${points.join(' L ')} Z` : '';
    })
    .filter(Boolean)
    .join(' ');
}

/** A triangle at `tip`, pointing the way the stroke was travelling. */
export function arrowPoints(from: Point, tip: Point): string {
  const angle = Math.atan2(tip.y - from.y, tip.x - from.x);
  const corner = (offset: number): string => {
    const a = angle + offset;
    return `${tip.x - Math.cos(a) * ARROW},${tip.y - Math.sin(a) * ARROW}`;
  };
  return `${tip.x},${tip.y} ${corner(0.5)} ${corner(-0.5)}`;
}
