// The textures RouteTrip Topo names as "rt-<kind>:#RRGGBB" (optionally "@0.6" for the opacity) and its road-number
// plate "rt-plate:#fill:#edge", drawn here on demand at pixel ratio 2, so the styles need no sprite sheet. Our own
// shapes: nothing is copied from OpenStreetMap's or anyone's symbols.
import type { StyleImageMetadata } from "maplibre-gl";

type Stroke = [x0: number, y0: number, x1: number, y1: number];
interface Texture { size: [number, number]; /** Half the pen's width. */ pen: number; strokes: Stroke[] }

/** A line through the points. */
const path = (...p: [number, number][]): Stroke[] => p.slice(1).map((b, i) => [...p[i], ...b]);
const conifer = (x: number, y: number) => [...path([x - 5, y + 3], [x, y - 8], [x + 5, y + 3], [x - 5, y + 3]), ...path([x, y + 3], [x, y + 7])];
const roundTree = (x: number, y: number) => [
  ...path(...[...Array(11).keys()].map((i): [number, number] => [x + 4.6 * Math.cos(i * Math.PI / 5), y - 2 + 4.6 * Math.sin(i * Math.PI / 5)])),
  ...path([x, y + 3], [x, y + 7]),
];
const tuft = (x: number, y: number) => [...path([x, y + 3], [x, y - 4]), ...path([x - 1, y + 3], [x - 5, y - 2]), ...path([x + 1, y + 3], [x + 5, y - 2])];
const dot = (x: number, y: number): Stroke => [x, y, x, y];

const TEXTURES: Record<string, Texture> = {
  dots: { size: [16, 16], pen: 1, strokes: [dot(3.5, 3.5), dot(11.5, 11.5)] }, // rock and scree
  tree: { size: [72, 72], pen: 1, strokes: [...conifer(18, 18), ...roundTree(54, 54)] },
  scrub: { size: [60, 60], pen: 1, strokes: [...tuft(15, 15), ...tuft(45, 45)] },
  orchard: { size: [28, 28], pen: 2, strokes: [dot(7, 7), dot(21, 21)] }, // trees in rows
  vine: { size: [24, 16], pen: 1, strokes: [[4, 4, 14, 4], [16, 12, 26, 12]] },
  wet: { size: [36, 18], pen: 1, strokes: [[4, 5, 18, 5], [22, 14, 34, 14]] }, // marsh, and lakes that dry out
  hatch: { size: [20, 20], pen: 1.2, strokes: [[0, 20, 20, 0]] }, // zones
};

export interface PatternImage { width: number; height: number; data: Uint8Array; options?: Partial<StyleImageMetadata> }
const rgb = (hex: string) => [0, 2, 4].map((i) => parseInt(hex.slice(i, i + 2), 16));
const cover = (outside: number) => Math.min(1, Math.max(0, 0.5 - outside));

/** The image a style names, or null for a name that isn't ours. */
export function patternImage(id: string): PatternImage | null {
  const plate = /^rt-plate:#([0-9a-f]{6}):#([0-9a-f]{6})$/i.exec(id);
  if (plate) return plateImage(rgb(plate[1]), rgb(plate[2]));
  const m = /^rt-(\w+):#([0-9a-f]{6})(?:@(0?\.\d+|1))?$/i.exec(id);
  if (!m || !Object.hasOwn(TEXTURES, m[1])) return null;
  const { size: [w, h], pen, strokes } = TEXTURES[m[1]], ink = rgb(m[2]), opacity = Number(m[3] ?? 1);
  const data = new Uint8Array(w * h * 4);
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    let near = Infinity;
    // Every stroke also from the tiles around, so nothing is cut where two tiles meet.
    for (const [x0, y0, x1, y1] of strokes) for (const ox of [-w, 0, w]) for (const oy of [-h, 0, h]) {
      const px = x + 0.5 - x0 - ox, py = y + 0.5 - y0 - oy, dx = x1 - x0, dy = y1 - y0, len = dx * dx + dy * dy;
      const at = len ? Math.min(1, Math.max(0, (px * dx + py * dy) / len)) : 0;
      near = Math.min(near, Math.hypot(px - at * dx, py - at * dy));
    }
    const alpha = Math.round(255 * opacity * cover(near - pen));
    if (alpha) data.set([...ink, alpha], (y * w + x) * 4);
  }
  return { width: w, height: h, data };
}

/** A rounded plate with a thin edge; its corners keep their shape while the middle stretches around the number. */
function plateImage(fill: number[], edge: number[]): PatternImage {
  const w = 36, h = 28, r = 7, data = new Uint8Array(w * h * 4);
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    const qx = Math.abs(x + 0.5 - w / 2) - (w / 2 - 1 - r), qy = Math.abs(y + 0.5 - h / 2) - (h / 2 - 1 - r);
    const outside = Math.hypot(Math.max(qx, 0), Math.max(qy, 0)) + Math.min(Math.max(qx, qy), 0) - r;
    const alpha = Math.round(255 * cover(outside)), k = 0.6 * cover(-outside - 1.5); // k: how much of the edge colour
    if (alpha) data.set([...fill.map((c, i) => Math.round(c + (edge[i] - c) * k)), alpha], (y * w + x) * 4);
  }
  return { width: w, height: h, data, options: { stretchX: [[10, 26]], stretchY: [[10, 18]], content: [4, 3, 32, 25] } };
}
