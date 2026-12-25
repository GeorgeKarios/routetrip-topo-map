# Contributing to RouteTrip Topo

Changes should keep both themes usable, preserve visible credits and allow the demo to run without optional services. Reports with a location, zoom, theme and screenshot help reproduce map issues. Use public places and remove personal route or account information before sharing captures.

## Set up

Use Node.js 22.12 or newer.

```sh
npm ci
npm run dev
```

The frontend needs public map and elevation services, but no account or API keys. Rust is needed only for changes to the optional [detail server](server/README.md).

## Edit the design

Change colours in `styles/tokens.json` and layers in `styles/template.json`. Change procedural texture shapes in `src/patterns.ts`. Regenerate the two checked-in styles after editing the template or tokens:

```sh
npm run styles
```

Do not edit `styles/topo-light.json` or `styles/topo-dark.json` by hand. Keep generated output in the same contribution as its source changes.

`src/style.ts` registers contours and textures and configures optional sources. `src/main.ts` and `src/demo.css` belong to the demonstration page. The map design should remain usable independently of that page.

## Verify a change

```sh
node scripts/build-style.mjs --check
npm test
npm run build
```

The tests cover style validity, source attribution in both themes, contour settings, textures, line filters, contrast and operation without optional services. Add a regression test when changing those behaviours.

Open the demo in light and dark after a visual change. Check terrain, labels, textures and paths at several zooms, including 12–14. Confirm that attribution stays visible and the map still renders without a detail server or trail-grade data. When refreshing README screenshots, retain all map credits and describe the area shown in the image text.

For server work, also run:

```sh
cargo fmt --manifest-path server/Cargo.toml --check
cargo clippy --manifest-path server/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path server/Cargo.toml
```

Server tests use synthetic vector tiles and a local fake upstream. Avoid repeated downloads from public services when testing tile logic.

## Prepare a contribution

Keep changes focused and explain the resulting behaviour, relevant tests and any visual differences in the pull request. Include updated light and dark screenshots for design changes. Do not claim a browser or device check that you have not run.

Leave out secrets, `.env` files, personal activities, routes, photos, home locations and private service links. Use synthetic fixtures or openly licensed public data. Keep generated builds, dependency directories and local tile caches out of commits.

Check the official licence before introducing a dependency, icon, font, dataset or borrowed design. Preserve its required notice and update [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). Contributions must be compatible with the licence of the files they change. Program code is [MIT](LICENSE); `styles/` and the texture design data in `src/patterns.ts` are map design under [CC BY 4.0](LICENSE-STYLE). Keep the designer and data credits, and identify adaptations of the design.
