/// <reference types="vite/client" />
// The browser preview with sample data exists only in development builds.
if (import.meta.env.DEV) await import("./lib/preview");
import "@fontsource-variable/inter";
import "@fontsource-variable/jetbrains-mono";
import { mount } from "svelte";
import "./app.css";
import App from "./App.svelte";

const app = mount(App, { target: document.getElementById("app")! });

export default app;
