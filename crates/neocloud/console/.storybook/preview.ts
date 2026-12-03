import type { Preview } from "@storybook/svelte-vite";
import { withThemeByClassName } from "@storybook/addon-themes";
import "../src/app.css";

// The console puts `dark` on <html>; the theme switch does the same in the preview frame.
const preview: Preview = {
  parameters: {
    layout: "padded",
    controls: { expanded: true, matchers: { color: /(background|color)$/i } },
    backgrounds: { disable: true },
    a11y: { test: "todo" },
    options: { storySort: { order: ["Pages", "Templates", "Organisms", "Molecules", "Atoms"] } },
  },
  decorators: [
    withThemeByClassName({ themes: { Light: "", Dark: "dark" }, defaultTheme: "Light" }),
  ],
};

export default preview;
