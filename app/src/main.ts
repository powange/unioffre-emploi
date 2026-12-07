import { mount } from "svelte";
import App from "./App.svelte";
import "./styles.css";
// Appliqué avant le premier affichage, pour éviter un flash clair.
import "./lib/theme.svelte";

const app = mount(App, { target: document.getElementById("app")! });

export default app;
