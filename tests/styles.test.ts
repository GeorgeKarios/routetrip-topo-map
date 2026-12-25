import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import { featureFilter, validateStyleMin } from "@maplibre/maplibre-gl-style-spec";
import type { FilterSpecification, LayerSpecification, StyleSpecification } from "maplibre-gl";
import { describe, expect, it } from "vitest";
import { patternImage } from "../src/patterns";

const root = fileURLToPath(new URL("../", import.meta.url));
const load = (tone: "light" | "dark") => JSON.parse(readFileSync(`${root}styles/topo-${tone}.json`, "utf8")) as StyleSpecification;
const light = load("light"), dark = load("dark");
const layer = (s: StyleSpecification, id: string) => s.layers.find((l) => l.id === id) as LayerSpecification & { paint?: Record<string, unknown>; layout?: Record<string, unknown>; source?: string };
const luminance = (hex: string) => {
  const c = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((v) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
  return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
};
const contrast = (a: string, b: string) => { const [x, y] = [luminance(a), luminance(b)].sort((p, q) => q - p); return (x + 0.05) / (y + 0.05); };
const hsl = (hex: string) => {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);
  const max = Math.max(r, g, b), min = Math.min(r, g, b), delta = max - min;
  const l = (max + min) / 2;
  let h = 0;
  if (delta) h = max === r ? ((g - b) / delta) % 6 : max === g ? (b - r) / delta + 2 : (r - g) / delta + 4;
  h = h * 60 < 0 ? h * 60 + 360 : h * 60;
  const s = delta === 0 ? 0 : delta / (1 - Math.abs(2 * l - 1));
  return { h, s: s * 100, l: l * 100 };
};

describe("RouteTrip Topo styles", () => {
  it("are valid MapLibre styles", () => {
    expect(validateStyleMin(light)).toEqual([]);
    expect(validateStyleMin(dark)).toEqual([]);
  });
  it("have contours, graded trails and rock in both themes", () => {
    for (const s of [light, dark]) for (const id of ["contour-line", "contour-index", "contour-label", "trail-t1", "trail-t2", "trail-t4", "landcover-rock"])
      expect(layer(s, id), `${s.name} ${id}`).toBeTruthy();
  });
  it("have a layer for each landcover class, subclass group and park fill", () => {
    for (const s of [light, dark]) for (const id of [
      "landcover-farmland", "landcover-grass", "landcover-forest", "landcover-wetland", "landcover-sand",
      "landcover-rock", "landcover-ice", "landcover-park", "landcover-scrub", "landcover-orchard", "park-fill", "park-outline",
    ]) expect(layer(s, id), `${s.name} ${id}`).toBeTruthy();
  });
  it("give labels a halo of their own in each theme", () => {
    const halo = (s: StyleSpecification) => layer(s, "place-label").paint!["text-halo-color"];
    expect(halo(light)).not.toEqual(halo(dark));
  });
  it("keep dark greens and water vivid: HSL S >= 30 % and L >= 15 %", () => {
    const tokens = JSON.parse(readFileSync(`${root}styles/tokens.json`, "utf8")) as Record<string, { dark: string }>;
    for (const name of ["forest", "grass", "water"]) {
      const color = hsl(tokens[name].dark);
      expect(color.s, `${name} saturation`).toBeGreaterThanOrEqual(30);
      expect(color.l, `${name} lightness`).toBeGreaterThanOrEqual(15);
    }
  });
  it("keep trails 3:1 and labels 4.5:1 on greens and water", () => {
    const tokens = JSON.parse(readFileSync(`${root}styles/tokens.json`, "utf8")) as Record<string, { light: string; dark: string }>;
    for (const tone of ["light", "dark"] as const) {
      for (const name of ["forest", "grass", "park", "scrub", "orchard", "wetland", "water"]) {
        const fill = tokens[name][tone];
        expect(contrast(tokens.trailPath[tone], fill), `${tone} trail vs ${name}`).toBeGreaterThanOrEqual(3);
        expect(contrast(tokens.label[tone], fill), `${tone} label vs ${name}`).toBeGreaterThanOrEqual(4.5);
      }
    }
  });
  it("draw labels with at least 4.5:1 contrast against their halo", () => {
    const lum = (hex: string) => {
      const c = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((v) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
      return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    };
    const ratio = (a: string, b: string) => { const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p); return (x + 0.05) / (y + 0.05); };
    for (const s of [light, dark]) for (const l of s.layers.filter((x) => x.type === "symbol")) {
      const p = (l as unknown as { paint: Record<string, string> }).paint;
      expect(ratio(p["text-color"], p["text-halo-color"]), `${s.name} ${l.id}`).toBeGreaterThanOrEqual(4.5);
    }
  });
  it("shape the ground from several directions, strongly but with shadows short of black", () => {
    expect(layer(light, "hillshade").paint).toMatchObject({ "hillshade-method": "multidirectional", "hillshade-exaggeration": 0.62 });
    expect(layer(dark, "hillshade").paint).toMatchObject({ "hillshade-method": "multidirectional", "hillshade-exaggeration": 0.7 });
    for (const s of [light, dark]) expect(Number(/([\d.]+)\)$/.exec(layer(s, "hillshade").paint!["hillshade-shadow-color"] as string)![1])).toBeLessThan(0.85);
  });
  it("ask maplibre-contour for the contour intervals (z11 50/250, z12–13 20/100, z14+ 10/50)", () => {
    const url = (light.sources.contours as { tiles: string[] }).tiles[0];
    expect(url.startsWith("dem-contour://{z}/{x}/{y}?")).toBe(true);
    const q = new URLSearchParams(url.split("?")[1]);
    expect(q.get("thresholds")).toBe("11*50*250~12*20*100~13*20*100~14*10*50");
    expect(q.get("contourLayer")).toBe("contours");
  });
  it("take trail grades from an optional overlay (OpenFreeMap's tiles carry no sac_scale)", () => {
    for (const id of ["trail-t1", "trail-t2", "trail-t4"]) expect(layer(light, id).source).toBe("trails");
    expect(light.sources.trails).toMatchObject({ type: "geojson" });
  });
  it("credit OpenStreetMap, OpenMapTiles and the elevation source", () => {
    const attr = Object.values(light.sources).map((s) => (s as { attribution?: string }).attribution ?? "").join(" ");
    for (const who of ["OpenStreetMap", "OpenMapTiles", "OpenFreeMap", "Mapzen"]) expect(attr).toContain(who);
  });
  it("refuse a token with no value for a theme, and an inherited name", () => {
    const dir = mkdtempSync(`${tmpdir()}/rt-tokens-`);
    const tokens = JSON.parse(readFileSync(`${root}styles/tokens.json`, "utf8"));
    const run = (t: unknown) => { writeFileSync(`${dir}/tokens.json`, JSON.stringify(t)); execFileSync("node", [`${root}scripts/build-style.mjs`, "--check", "--tokens", `${dir}/tokens.json`], { stdio: "pipe" }); };
    expect(() => run(tokens)).not.toThrow();
    expect(() => run({ ...tokens, land: { light: "#F4F1E8" } })).toThrow(/land.*dark/);
    expect(() => run({ ...tokens, label: undefined })).toThrow(/unknown token \$label/);
  });
  it("match what the generator writes (run `npm run styles` after changing tokens or the template)", () => {
    expect(() => execFileSync("node", [`${root}scripts/build-style.mjs`, "--check"], { stdio: "pipe" })).not.toThrow();
  });
});


describe("patternImage (textures and the road-number plate the topo styles name, drawn on demand)", () => {
  const KINDS = ["dots", "tree", "scrub", "orchard", "vine", "wet", "hatch"];
  const pixels = (id: string) => {
    const img = patternImage(id)!;
    expect(img.data, id).toHaveLength(img.width * img.height * 4);
    return { ...img, at: (x: number, y: number) => [...img.data.slice((y * img.width + x) * 4, (y * img.width + x) * 4 + 4)] };
  };
  it("draws each texture in the colour in its name, on a clear ground", () => {
    for (const kind of KINDS) {
      const { width, height, at } = pixels(`rt-${kind}:#9D958C`);
      const px = [...Array(width * height).keys()].map((i) => at(i % width, Math.floor(i / width)));
      const ink = px.filter((p) => p[3] > 0);
      expect(px.length - ink.length, `${kind} clear`).toBeGreaterThan(px.length / 3);
      expect(ink.length, `${kind} ink`).toBeGreaterThan(0);
      for (const p of ink) expect(p.slice(0, 3), kind).toEqual([0x9d, 0x95, 0x8c]);
      expect(Math.max(...ink.map((p) => p[3])), kind).toBe(255);
    }
  });
  it("draws no two kinds alike, and lighter when the name says so", () => {
    expect(new Set(KINDS.map((k) => patternImage(`rt-${k}:#000000`)!.data.join())).size).toBe(KINDS.length);
    expect(Math.max(...patternImage("rt-tree:#000000@0.5")!.data)).toBe(128);
  });
  it("tiles the hatch without a break: each row is the one above moved one pixel, across the edge too", () => {
    const { width: w, height: h, at } = pixels("rt-hatch:#000000");
    for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) expect(at(x, y)[3]).toBe(at((x + 1) % w, (y + h - 1) % h)[3]);
  });
  it("draws a road-number plate that stretches in the middle only", () => {
    const { width: w, height: h, at, options } = pixels("rt-plate:#2A2C30:#CFCAC0");
    expect(at(0, 0)[3]).toBe(0);
    expect(at(w / 2, h / 2)).toEqual([0x2a, 0x2c, 0x30, 255]);
    const [[x0, x1]] = options!.stretchX!, [[y0, y1]] = options!.stretchY!;
    for (const [a, b, size] of [[x0, x1, w], [y0, y1, h]]) { expect(a).toBeGreaterThan(6); expect(b).toBeLessThan(size - 6); }
    expect(options!.content).toHaveLength(4);
  });
  it("knows every image the styles name, and no others", () => {
    const named = [light, dark].flatMap((s) => s.layers.flatMap((l) => [(l as { paint?: Record<string, unknown> }).paint?.["fill-pattern"], (l as { layout?: Record<string, unknown> }).layout?.["icon-image"]]).filter(Boolean)) as string[];
    expect(named.length).toBeGreaterThan(0);
    for (const id of named) expect(patternImage(id), id).not.toBeNull();
    for (const id of ["rt-dots:red", "rt-cloud:#000000", "rt-tree:#000000@2", "wetland_bg_11"]) expect(patternImage(id), id).toBeNull();
  });
});


describe("RouteTrip Topo land and line design", () => {
  type Tokens = Record<string, { light: string; dark: string }>;
  const tokens = JSON.parse(readFileSync(`${root}styles/tokens.json`, "utf8")) as Tokens;
  const TONES = ["light", "dark"] as const, LAND = ["land", "farmland", "grass", "forest", "park", "scrub", "orchard", "wetland", "sand", "rock", "residential"];
  const at = (s: StyleSpecification, id: string) => { const i = s.layers.findIndex((l) => l.id === id); expect(i, id).toBeGreaterThanOrEqual(0); return i; };
  /** Whether a filter lets a line with these properties through (MapLibre's own evaluator). */
  const draws = (s: StyleSpecification, id: string, p: Record<string, unknown>, zoom = 14) =>
    featureFilter((layer(s, id) as unknown as { filter: FilterSpecification }).filter, "layers[0].filter").filter({ zoom } as never, { type: 2, properties: p } as never);
  const WAYS: [string, Record<string, unknown>][] = [
    ["cycleway", { class: "path", subclass: "cycleway" }], ["paved cycle path", { class: "path", subclass: "path", bicycle: "designated", surface: "paved" }],
    ["gravel path signed for bikes", { class: "path", subclass: "path", bicycle: "designated", surface: "unpaved" }], ["path", { class: "path", subclass: "path" }],
    ["bridleway", { class: "path", subclass: "bridleway" }], ["footway", { class: "path", subclass: "footway" }], ["dirt footway", { class: "path", subclass: "footway", surface: "unpaved" }], ["steps", { class: "path", subclass: "steps" }],
  ];

  it("draws tracks, paths, cycleways and streams from the optional detail tiles below z14 and from the map's own from z14, alike", () => {
    for (const s of [light, dark]) {
      expect(s.sources.detail).toMatchObject({ type: "vector", tiles: ["/tiles/detail/v1/{z}/{x}/{y}.pbf"], minzoom: 12, maxzoom: 13 });
      for (const id of ["road-track", "trail-path", "cycleway", "stream"]) for (const part of ["", "-casing"]) {
        if (id === "stream" && part) continue;
        const near = layer(s, id + part) as LayerSpecification & { source: string }, far = layer(s, `${id}${part}-far`) as typeof near;
        expect([near.source, near.minzoom, near.maxzoom], id).toEqual(["openmaptiles", 14, undefined]);
        expect([far.source, far.minzoom, far.maxzoom], id).toEqual(["detail", 12, 14]);
        expect(far.paint).toEqual(near.paint);
        expect((far as { "source-layer"?: string })["source-layer"]).toBe((near as { "source-layer"?: string })["source-layer"]);
      }
    }
  });
  it("draws green only for real cycle paths, and every other path once", () => {
    for (const [name, p] of WAYS) {
      const green = name === "cycleway" || name === "paved cycle path";
      expect(draws(light, "cycleway", p), name).toBe(green);
      expect(draws(light, "trail-path", p), name).toBe(!green);
    }
    // Overviews leave out town pavements and steps, but not dirt ones.
    expect(WAYS.filter(([, p]) => draws(light, "trail-path-far", p)).map(([n]) => n)).toEqual(["gravel path signed for bikes", "path", "bridleway", "dirt footway"]);
    expect(WAYS.filter(([, p]) => draws(light, "trail-path-far", p, 12)).map(([n]) => n), "park walks would be dots over a town").toEqual(["gravel path signed for bikes", "path", "bridleway"]);
    for (const p of [{ class: "track" }, { class: "minor" }, { class: "path", subclass: "pedestrian" }]) expect(draws(light, "cycleway", p) || draws(light, "trail-path", p)).toBe(false);
  });
  it("makes farm tracks and trails stand out on every green: red-brown, 3:1 or more", () => {
    for (const tone of TONES) for (const way of ["track", "trailPath"]) {
      const { s } = hsl(tokens[way][tone]), hue = hsl(tokens[way][tone]).h;
      expect(s, `${tone} ${way}`).toBeGreaterThan(50);
      expect(hue, `${tone} ${way}`).toBeGreaterThan(5); expect(hue).toBeLessThan(25);
      for (const green of ["forest", "grass", "park", "scrub", "orchard"]) expect(contrast(tokens[way][tone], tokens[green][tone]), `${tone} ${way} on ${green}`).toBeGreaterThanOrEqual(3);
    }
  });
  it("tells the kinds of land apart by lightness or by texture, never by hue alone", () => {
    const texture: Record<string, string | undefined> = { forest: "tree", scrub: "scrub", orchard: "orchard", wetland: "wet", rock: "dots" };
    const L = (hex: string) => { const y = luminance(hex); return y > 0.008856 ? 116 * Math.cbrt(y) - 16 : 903.3 * y; };
    const main = ["farmland", "forest", "scrub", "grass", "orchard", "wetland", "rock", "residential"];
    for (const tone of TONES) for (const a of main) for (const b of main) if (a < b && texture[a] === texture[b])
      expect(Math.abs(L(tokens[a][tone]) - L(tokens[b][tone])), `${tone} ${a} and ${b}`).toBeGreaterThanOrEqual(2);
    for (const [land, kind] of Object.entries(texture)) for (const s of [light, dark]) expect(layer(s, `landcover-${land}-texture`).paint!["fill-pattern"], land).toMatch(new RegExp(`^rt-${kind}:`));
  });

  it("draws tracks and trails at full strength: 3:1 would not survive see-through lines", () => {
    for (const s of [light, dark]) for (const id of ["road-track", "road-track-far", "trail-path", "trail-path-far"]) expect(layer(s, id).paint!["line-opacity"], id).toBeUndefined();
  });
  it("edges the Buffer Zone in Cyprus only: other countries' third-level borders are ordinary regions", () => {
    for (const s of [light, dark]) {
      const f = (layer(s, "zone-edge") as unknown as { filter: unknown[] }).filter;
      const within = f.find((x) => Array.isArray(x) && x[0] === "within") as [string, { coordinates: number[][][] }] | undefined;
      const [lngs, lats] = [0, 1].map((i) => within![1].coordinates[0].map((c) => c[i]));
      expect([Math.min(...lngs) > 31.5, Math.max(...lngs) < 35.5, Math.min(...lats) > 34, Math.max(...lats) < 36]).toEqual([true, true, true, true]);
      expect(Math.min(...lngs) < 32.5 && Math.max(...lngs) > 34).toBe(true);
    }
  });
  it("tints the UN Buffer Zone and other closed land yellow to orange, away from the route's orange", () => {
    for (const tone of TONES) { const h = hsl(tokens.zone[tone]).h; expect(h).toBeGreaterThanOrEqual(35); expect(h).toBeLessThanOrEqual(50); }
    for (const s of [light, dark]) {
      expect(draws(s, "zone-fill", { class: "military" })).toBe(true);
      expect(draws(s, "zone-fill", { class: "residential" })).toBe(false);
      expect(layer(s, "zone-hatch").paint!["fill-pattern"]).toMatch(/^rt-hatch:/);
      expect(layer(s, "zone-edge").paint!["line-dasharray"]).toBeTruthy(); // never a solid line, like a road or the route
      const points = (s.sources.zones as { data: GeoJSON.FeatureCollection }).data.features;
      expect(points.map((f) => f.properties!.name)).toEqual(["UN Buffer Zone", "UN Buffer Zone"]);
    }
  });
  it("fills towns from built-up land only (suburb outlines have false edges)", () => {
    expect(draws(light, "landuse-residential", { class: "residential" })).toBe(true);
    for (const c of ["suburb", "neighbourhood", "military"]) expect(draws(light, "landuse-residential", { class: c })).toBe(false);
  });
  it("adds peaks by rank as you zoom in", () => {
    const seen = (zoom: number) => [1, 2, 3, 4, 5].filter((rank) => featureFilter((layer(light, "peak-label") as unknown as { filter: FilterSpecification }).filter, "layers[0].filter").filter({ zoom } as never, { type: 1, properties: { class: "peak", rank } } as never));
    expect([seen(11), seen(12), seen(13), seen(14)]).toEqual([[1], [1, 2], [1, 2, 3], [1, 2, 3, 4, 5]]);
  });
  it("names lakes, rivers, protected areas and roads", () => {
    for (const s of [light, dark]) for (const [id, src] of [["water-label", "water_name"], ["waterway-label", "waterway"], ["park-label", "park"], ["road-ref", "transportation_name"], ["zone-label", undefined]] as const)
      expect((layer(s, id) as { "source-layer"?: string })["source-layer"], id).toBe(src);
  });
  it("stacks land, ground shape, water (flat, no sea-floor shading), contours, zones, ways, then names", () => {
    for (const s of [light, dark]) {
      const order = ["background", "landcover-forest", "landuse-residential", "landcover-forest-texture", "hillshade", "water", "contour-line", "zone-fill", "building", "road-track-far", "road-track", "road-minor", "road-major", "trail-path", "cycleway", "trail-t1", "trail-t4", "contour-label", "place-label"];
      const seen = order.map((id) => at(s, id));
      expect(seen).toEqual([...seen].sort((a, b) => a - b));
    }
  });

});
