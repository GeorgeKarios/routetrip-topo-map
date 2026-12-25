# Third-party notices

Original RouteTrip code is MIT. The RouteTrip Topo style JSON, colour tokens and texture design data and images encoded by `src/patterns.ts` are CC BY 4.0. Its drawing and rasterization code is MIT. See [LICENSE](LICENSE) and [LICENSE-STYLE](LICENSE-STYLE). Map data, fonts and third-party libraries keep their licences below.

## Map data and design

| Component | Licence and official source | Use and required credit |
| --- | --- | --- |
| OpenStreetMap | [ODbL 1.0 and attribution requirements](https://www.openstreetmap.org/copyright) | Vector map data and optional trail grades. Keep `© OpenStreetMap contributors` linked to the copyright page. This repository does not redistribute an OSM database. |
| OpenMapTiles | [Official licence](https://github.com/openmaptiles/openmaptiles/blob/master/LICENSE.md), BSD-3-Clause code and CC BY 4.0 design | Vector tile schema. Keep the visible linked `© OpenMapTiles` credit. The retained notice is [licenses/openmaptiles-LICENSE.md](licenses/openmaptiles-LICENSE.md). |
| OpenFreeMap | [Official project licence and third-party list](https://github.com/hyperknot/openfreemap/blob/main/LICENSE.md) and [official attribution instructions](https://github.com/hyperknot/openfreemap#attribution) | Hosted vector tiles and glyphs. OpenFreeMap asks for the OpenMapTiles and OSM credits, and recommends its own credit. RouteTrip keeps all three. No hosted Liberty, Bright or Positron style or sprite is copied into this repository. |
| Mapzen Terrarium elevation on AWS | [Official Joerd data attribution](https://github.com/tilezen/joerd/blob/master/docs/attribution.md) and [source details](https://github.com/tilezen/joerd/blob/master/docs/data-sources.md) | Used for hillshade, terrain and client-generated contours. The data combines providers with different licences. The on-map elevation credit links to the full provider attribution, also retained in [licenses/elevation-attribution.md](licenses/elevation-attribution.md). These data are not relicensed by this project. |
| Noto Sans | [Official SIL OFL 1.1](https://github.com/notofonts/latin-greek-cyrillic/blob/main/OFL.txt) | Regular, Bold and Italic glyphs are requested from OpenFreeMap. Fonts remain OFL, with [the notice retained](licenses/noto-OFL.txt). No font files or external sprites are redistributed here. |

The RouteTrip layer template and colours are its own map design. Its procedural texture file explicitly identifies its symbols as original shapes. No attribution or provenance statement indicating copied Liberty or Bright layers was found in the copied material. OpenMapTiles' separate schema and design attribution is retained. The demo's map images are rendered with the above data, so static screenshots carry the same credits.

Map design credit, in addition to the data credits:

```html
RouteTrip Topo © <a href="https://github.com/GeorgeKarios/routetrip-topo-map">George Karios</a>
```

## Browser libraries

| Package | Official licence source | Retained notice |
| --- | --- | --- |
| `maplibre-gl` 6.17.0 | [Pinned official LICENSE.txt](https://github.com/maplibre/maplibre-gl-js/blob/v6.17.0/LICENSE.txt), BSD-3-Clause with bundled MIT notices | [Full notice](licenses/maplibre-gl-LICENSE.txt) |
| `maplibre-contour` 0.1.1 | [Pinned official LICENSE](https://github.com/onthegomap/maplibre-contour/blob/v0.1.1/LICENSE), BSD-3-Clause with ISC d3-contour and MIT vt-pbf notices | [Full notice](licenses/maplibre-contour-LICENSE) |
| `@maplibre/maplibre-gl-style-spec` 26.9.0 | [Official LICENSE.txt](https://github.com/maplibre/maplibre-style-spec/blob/main/LICENSE.txt), BSD-3-Clause and bundled MIT notices | [Full notice](licenses/style-spec-LICENSE.txt) |
| `@playwright/test` 1.65.1 | [Pinned official Apache-2.0 licence](https://github.com/microsoft/playwright/blob/v1.65.1/LICENSE) | [Full notice](licenses/playwright-LICENSE) |
| `typescript` 6.0.3 | [Pinned official Apache-2.0 licence](https://github.com/microsoft/TypeScript/blob/v6.0.3/LICENSE.txt) | [Full notice](licenses/TypeScript-LICENSE.txt) |
| `vite` 8.3.7 | [Official MIT licence](https://github.com/vitejs/vite/blob/main/LICENSE) | [Full notice](licenses/vite-LICENSE) |
| `vitest` 5.1.0 | [Pinned official MIT licence](https://github.com/vitest-dev/vitest/blob/v5.1.0/LICENSE) | [Full notice](licenses/vitest-LICENSE) |

## Optional detail server

The server aggregates and clips outdoor lines from OpenFreeMap's OpenMapTiles data. Its tiles keep the OSM data licence and the OpenMapTiles attribution requirements. Its original implementation is MIT.

| Direct dependency | Official licence source | Retained notice |
| --- | --- | --- |
| `axum` 0.8.9 | [Pinned MIT licence](https://github.com/tokio-rs/axum/blob/axum-v0.8.9/axum/LICENSE) | [Full notice](licenses/axum-LICENSE) |
| `tokio` 1.54.1 | [Pinned MIT licence](https://github.com/tokio-rs/tokio/blob/tokio-1.54.1/LICENSE) | [Full notice](licenses/tokio-LICENSE) |
| `reqwest` 0.13.5 | [Pinned MIT](https://github.com/seanmonstar/reqwest/blob/v0.13.5/LICENSE-MIT) or [Apache-2.0](https://github.com/seanmonstar/reqwest/blob/v0.13.5/LICENSE-APACHE) | [MIT](licenses/reqwest-LICENSE-MIT) and [Apache-2.0](licenses/reqwest-LICENSE-APACHE) |
| `serde_json` 1.0.154 | [Pinned MIT](https://github.com/serde-rs/json/blob/v1.0.154/LICENSE-MIT) or [Apache-2.0](https://github.com/serde-rs/json/blob/v1.0.154/LICENSE-APACHE) | [MIT](licenses/serde-json-LICENSE-MIT) and [Apache-2.0](licenses/serde-json-LICENSE-APACHE) |

The test-only `futures-util` 0.3.34 is MIT or Apache-2.0, verified at the [official pinned source](https://github.com/rust-lang/futures-rs/tree/0.3.34). Both [MIT](licenses/futures-LICENSE-MIT) and [Apache-2.0](licenses/futures-LICENSE-APACHE) notices are retained.

## Transitive dependency notices

The installed official npm package distributions provide the notices consolidated in [licenses/npm-dependencies.txt](licenses/npm-dependencies.txt). [licenses/npm-inventory.json](licenses/npm-inventory.json) records the package names, versions, declared licences and upstream repository URLs. This includes runtime and build/test dependencies. The two distributions without a licence file, `murmurhash-js` and the Rolldown Linux native binding, are covered by notices fetched from [MurmurHash's official README](https://github.com/mikolalysenko/murmurhash-js#license-mit) and [Rolldown's official MIT licence](https://github.com/rolldown/rolldown/blob/main/LICENSE).

The npm dependency licences are MIT, ISC, BSD-2-Clause, BSD-3-Clause, Apache-2.0, MIT OR Apache-2.0 and MPL-2.0. MPL-2.0 applies to the Lightning CSS build tool and its native binding. Those components retain MPL-2.0, and do not change the licence of the RouteTrip source or generated CSS. No Lightning CSS source is copied or modified.

The official crates.io package distributions pinned by `server/Cargo.lock` supply the Rust notices in [licenses/cargo-dependencies.txt](licenses/cargo-dependencies.txt), with names, versions, declared licences and official repository URLs in [licenses/cargo-inventory.json](licenses/cargo-inventory.json). The inventory includes optional platform packages, even when they are not built on Linux. Supplementary MIT/Apache notices for JNI and the Android platform verifier came from their official repositories because their crate archives lack top-level licence files. `r-efi` supplies its licence in its `AUTHORS` file, whose licence and copyright sections are retained. The permissive MIT option is available for dependencies that also offer LGPL. The inventory includes Unicode-3.0 and CDLA-Permissive-2.0 data licences and the notices for bundled cryptography components; these retain their own terms.

The dependency lockfiles identify the transitive packages. Installed packages and Rust crates include their own licences. Preserve those notices when redistributing dependencies or compiled bundles. This repository's licences do not replace them.
