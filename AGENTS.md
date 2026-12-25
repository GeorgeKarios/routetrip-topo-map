# Guidance for coding agents

RouteTrip Topo is a standalone MapLibre topographic style and demo. Read [README.md](README.md) and [CONTRIBUTING.md](CONTRIBUTING.md) before making changes. Follow the user's current task and preserve existing work.

## Files and responsibilities

| Path | Responsibility |
| --- | --- |
| `styles/template.json` | Map sources, layer definitions and shared expressions |
| `styles/tokens.json` | Colours and values for light and dark |
| `styles/topo-light.json`, `styles/topo-dark.json` | Generated styles, updated through the build script |
| `scripts/build-style.mjs` | Deterministic style generation and stale-output check |
| `src/patterns.ts` | Procedural texture designs and image generation |
| `src/style.ts` | Reusable style helper, contour registration and optional source configuration |
| `src/main.ts`, `src/demo.css`, `index.html` | Demo page |
| `tests/` | Standalone style, texture, attribution and source regressions |
| `server/` | Optional Rust detail tile server and its tests |
| `licenses/`, `THIRD_PARTY_NOTICES.md` | Retained third-party terms and provenance |

## Commands

Use Node.js 22.12 or newer. From the repository root:

```sh
npm ci
npm run styles
node scripts/build-style.mjs --check
npm test
npm run build
npm run dev
```

For server changes:

```sh
cargo fmt --manifest-path server/Cargo.toml --check
cargo clippy --manifest-path server/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path server/Cargo.toml
```

Run checks appropriate to the change. Inspect both themes in a browser after visual changes. Report the commands run, their results and any environment limits.

## Design and integration requirements

- Generate both style JSON files from the template and tokens. Keep generated files in sync.
- Keep the map usable without the detail server or trail-grade input.
- Preserve the exact RouteTrip Topo designer credit and the OpenStreetMap, OpenMapTiles, OpenFreeMap and elevation credits. Keep attribution tests for light and dark.
- Register the contour protocol before map construction and procedural textures once per map. Keep reusable integration code separate from demo controls.
- Prefer synthetic data and fake upstreams for automated tests. Respect public tile services when checking live rendering.

## Privacy and licensing

Publish only material intended for this standalone map. Exclude secrets, environment files, private links, personal activities, routes, photos and home locations. Review outgoing files and changes for these before publication.

Original program code uses [MIT](LICENSE). Map design in `styles/` and texture design data in `src/patterns.ts` uses [CC BY 4.0](LICENSE-STYLE). Third-party materials retain their own terms. Verify new material at its official source and retain the required notices. Do not relicense third-party data or code as original work.

## Git and reporting

Commit and push only when authorized by the user. Preserve repository history, avoid force-pushing, and do not overwrite unrelated work. Use the user's approved Git identity and the project's existing commit conventions. Identify actual AI contributions accurately without inventing identities or credits.

Keep documentation aligned with the implementation. Describe the final change, verification and remaining limitations plainly. Do not present an unrun check as passing or a placeholder image as a rendered map screenshot.
