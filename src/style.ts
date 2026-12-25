import * as maplibregl from "maplibre-gl";
import workerUrl from "maplibre-gl/dist/maplibre-gl-worker.mjs?url";
import type { StyleSpecification } from "maplibre-gl";
import type { FeatureCollection } from "geojson";
import mlcontour from "maplibre-contour";
import light from "../styles/topo-light.json";
import dark from "../styles/topo-dark.json";
import { patternImage } from "./patterns";
// Give bundlers an explicit worker asset URL.
maplibregl.setWorkerUrl(workerUrl);
export type Theme = "light" | "dark";
export interface StyleOptions { detailServer?: string; trails?: FeatureCollection }
/** Register the DEM contour protocol once before constructing a MapLibre map. */
export function registerContours(): void {
  new mlcontour.DemSource({ url: "https://s3.amazonaws.com/elevation-tiles-prod/terrarium/{z}/{x}/{y}.png", encoding: "terrarium", maxzoom: 13, worker: true, id: "dem" }).setupMaplibre(maplibregl);
}
/** Register procedural textures on each map. Call once after constructing the map. */
export function registerTextures(map: maplibregl.Map): void {
  map.setMissingStyleImageResolver(async (id) => {
    const image = patternImage(id);
    if (image && !map.hasImage(id)) map.addImage(id, image, { pixelRatio: 2, ...image.options });
  });
}
/** A fresh style. Without an optional detail server, its layers are omitted. */
export function createStyle(theme: Theme, options: StyleOptions = {}): StyleSpecification {
  const style = structuredClone(theme === "dark" ? dark : light) as unknown as StyleSpecification;
  if (options.detailServer) (style.sources.detail as { tiles: string[] }).tiles = [`${new URL(options.detailServer).origin}/tiles/detail/v1/{z}/{x}/{y}.pbf`];
  else { style.layers = style.layers.filter((layer) => !("source" in layer && layer.source === "detail")); delete style.sources.detail; }
  if (options.trails) (style.sources.trails as { data: FeatureCollection }).data = options.trails;
  return style;
}
