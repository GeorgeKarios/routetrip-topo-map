import { describe, expect, it } from "vitest";
import { readFileSync } from "node:fs";
import { createStyle } from "../src/style";
const credit = 'RouteTrip Topo © <a href="https://github.com/GeorgeKarios/routetrip-topo-map">George Karios</a>';
describe.each(["light", "dark"] as const)("standalone %s", (theme) => {
  it("embeds the designer credit in the source attribution", () => {
    const style = JSON.parse(readFileSync(new URL(`../styles/topo-${theme}.json`, import.meta.url), "utf8"));
    expect(style.sources.openmaptiles.attribution).toContain(credit);
    const all = Object.values(style.sources).map((s) => (s as { attribution?: string }).attribution).join(" ");
    for (const required of ["OpenStreetMap", "OpenMapTiles", "OpenFreeMap", "Mapzen"]) expect(all).toContain(required);
  });
  it("works without optional detail and trail grade services", () => {
    const style = createStyle(theme);
    expect(style.sources.detail).toBeUndefined();
    expect(style.layers.some((l) => "source" in l && l.source === "detail")).toBe(false);
    expect(style.sources.trails).toMatchObject({ type: "geojson", data: { features: [] } });
  });
  it("can opt into a separate detail server", () => {
    expect(createStyle(theme, { detailServer: "http://localhost:8787" }).sources.detail).toMatchObject({ tiles: ["http://localhost:8787/tiles/detail/v1/{z}/{x}/{y}.pbf"] });
    expect(createStyle(theme).sources.detail).toBeUndefined();
  });
});
