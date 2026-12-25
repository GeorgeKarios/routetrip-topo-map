import * as maplibregl from "maplibre-gl";
import "maplibre-gl/dist/maplibre-gl.css";
import "./demo.css";
import { createStyle, registerContours, registerTextures, type Theme } from "./style";
const params = new URLSearchParams(location.search);
let theme: Theme = params.get("theme") === "dark" ? "dark" : "light";
registerContours();
const detailServer = params.get("detail") || undefined;
const map = new maplibregl.Map({ container: "map", style: createStyle(theme, { detailServer }), center: [7.659, 45.978], zoom: 12.5, maxPitch: 60, attributionControl: false });
map.addControl(new maplibregl.AttributionControl({ compact: false }), "bottom-right");
map.addControl(new maplibregl.NavigationControl(), "top-right");
map.addControl(new maplibregl.ScaleControl(), "bottom-left");
registerTextures(map);
const status = document.querySelector<HTMLElement>("#status")!;
const buttons = document.querySelectorAll<HTMLButtonElement>("[data-theme]");
function reflectTheme() { document.documentElement.dataset.theme = theme; buttons.forEach((button) => button.setAttribute("aria-pressed", String(button.dataset.theme === theme))); }
buttons.forEach((button) => button.addEventListener("click", () => {
  theme = button.dataset.theme as Theme; map.setStyle(createStyle(theme, { detailServer })); reflectTheme();
  const url = new URL(location.href); url.searchParams.set("theme", theme); history.replaceState(null, "", url);
}));
document.querySelector<HTMLSelectElement>("#place")!.addEventListener("change", (event) => {
  const value = (event.target as HTMLSelectElement).value;
  map.jumpTo(value === "troodos" ? { center: [32.875, 34.923], zoom: 12.5 } : { center: [7.659, 45.978], zoom: 12.5 });
});
map.on("error", () => { status.textContent = "Some map data could not load. Check your connection or optional detail server."; });
map.on("load", () => { if (!status.textContent) status.textContent = "Terrain, paths and contours • drag to explore"; });
reflectTheme();
Object.assign(window, { topoMap: map });
