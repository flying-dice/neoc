import { mount } from "svelte";
import "./app.css";
import "./lib/data/settings.svelte"; // applies the saved theme before the first render
import App from "./App.svelte";

export default mount(App, { target: document.getElementById("app")! });
