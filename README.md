# RouteTrip Topo

RouteTrip Topo is the official open-source topographic map of **[RouteTrip](https://www.routetrip.dev)**, created and designed by **[George Karios](https://github.com/GeorgeKarios)**. The map’s official home is **[routetrip.dev](https://routetrip.dev)** (also **[www.routetrip.dev](https://www.routetrip.dev)**).

George created the map for RouteTrip’s journey-planning tool to make terrain, paths and outdoor landscapes easier to understand while planning trips. Its distinct colours, textures and elevation contours support exploring and planning outdoor activity legs within a wider journey. This repository makes that map available independently so other people and projects can use and adapt it.

A standalone topographic map for [MapLibre GL JS](https://maplibre.org/), with light and dark themes, textured land cover, hillshade, contours and distinct outdoor paths. Clone this repository to explore the map without the RouteTrip application or an API key.

| Light | Dark |
| --- | --- |
| ![RouteTrip Topo light theme with terrain, contours and paths](screenshots/light.png) | ![RouteTrip Topo dark theme with terrain, contours and paths](screenshots/dark.png) |

## Run the demo

Use Node.js **22.12 or newer** and npm.

```sh
git clone https://github.com/GeorgeKarios/routetrip-topo-map.git
cd routetrip-topo-map
npm ci
npm run dev
```

Open the local address printed by Vite. Choose **Light** or **Dark**, then explore Matterhorn or Troodos. The demo needs internet access for public vector tiles, fonts and elevation tiles. No account or keys are required.

```sh
npm test
npm run build
npm run preview
```

The build checks TypeScript, regenerates both styles and writes the demo to `dist/`. The preview command serves that production build locally.

## How it fits together

```mermaid
flowchart LR
  T[Colour tokens] --> G[Style generator]
  J[Layer template] --> G
  G --> S[Light and dark style JSON]
  S --> M[MapLibre map]
  P[Procedural textures] --> M
  V[OpenFreeMap vector tiles and fonts] --> M
  E[Terrarium elevation tiles] --> C[Client contour generation]
  E --> M
  C --> M
  D[Optional detail tile server] -.-> M
  R[Optional trail grade GeoJSON] -.-> M
```

The map works without either optional input. Standard OpenFreeMap paths remain visible at their normal zoom levels. The optional [detail server](server/README.md) adds tracks, paths and waterways at zooms 12 and 13 by merging public zoom-14 tiles.

## Use it in another MapLibre map

The integration is source-based. Copy `src/style.ts`, `src/patterns.ts` and the `styles/` directory into your project, preserving their relative paths. Install `maplibre-gl` and `maplibre-contour` using the versions in [package.json](package.json), and bundle with Vite or another tool configured for TypeScript, JSON and worker asset URL imports.

With those files at the same paths as this repository:

```ts
import * as maplibregl from "maplibre-gl";
import "maplibre-gl/dist/maplibre-gl.css";
import {
  createStyle,
  registerContours,
  registerTextures,
} from "./src/style";

registerContours(); // Once, before constructing the map.

const map = new maplibregl.Map({
  container: "map",
  style: createStyle("light"),
  center: [7.659, 45.978],
  zoom: 12.5,
});
registerTextures(map); // Once for each map instance.

// Change theme while keeping the map's current view.
map.setStyle(createStyle("dark"));
```

Give the `map` container a height. Keep MapLibre's attribution control visible. The generated JSON uses a contour protocol and procedural image names, so register both helpers when using it. The style helper also configures the MapLibre worker asset URL for the bundler.

### Optional detail and trail grades

Follow the [detail server instructions](server/README.md), then open the demo with `?detail=http://localhost:8787`. In your integration, pass the server origin to the helper:

```ts
const style = createStyle("light", {
  detailServer: "http://localhost:8787",
});
```

Use HTTPS for the server when your map is served over HTTPS. Failed optional tile requests do not prevent the base map from rendering.

You can also pass a GeoJSON `FeatureCollection` through `createStyle(theme, { trails })`. Trail lines use a numeric `sac` property from 1 to 6 for the SAC hiking difficulty scale. No trail service is contacted by default, and this repository supplies no regional trail-grade database. Preserve the data provider's licence and attribution when adding your own data.

## Attribution

Show this credit alongside the OpenStreetMap, OpenMapTiles, OpenFreeMap and elevation credits:

```html
RouteTrip Topo © <a href="https://github.com/GeorgeKarios/routetrip-topo-map">George Karios</a>
```

The credit is embedded in the vector source attribution in both generated themes, so MapLibre displays it by default. Keep it visible when adapting the style and indicate design changes as required by CC BY 4.0.

Created by [George Karios on GitHub](https://github.com/GeorgeKarios) · [kariosg.threedevbros.cy](https://kariosg.threedevbros.cy).

Map data comes from [OpenStreetMap contributors](https://www.openstreetmap.org/copyright), using the [OpenMapTiles schema](https://openmaptiles.org/) and [OpenFreeMap hosting](https://openfreemap.org/). Hillshade and contours use [Mapzen Terrarium elevation on AWS](https://github.com/tilezen/joerd/blob/master/docs/attribution.md). The full component licences, font terms and elevation provider credits are recorded in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

## Licence and contributions

- Original program code is [MIT](LICENSE).
- The map design, style JSON, colours and procedural textures are [CC BY 4.0](LICENSE-STYLE). This covers `styles/` and the texture design data in `src/patterns.ts`; its drawing and rasterization code remains MIT.
- Third-party libraries, fonts and map data retain their own licences and notices.

See [CONTRIBUTING.md](CONTRIBUTING.md) for generation, verification and contribution guidance. Coding agents should also read [AGENTS.md](AGENTS.md).
