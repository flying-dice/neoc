import type { StorybookConfig } from "@storybook/svelte-vite";

/** The console's Storybook: every atom, molecule, organism, template and page, in light and dark. Stories are Svelte CSF next to the code. */
const config: StorybookConfig = {
  stories: ["../src/**/*.stories.svelte"],
  addons: ["@storybook/addon-svelte-csf", "@storybook/addon-docs", "@storybook/addon-a11y", "@storybook/addon-themes"],
  framework: { name: "@storybook/svelte-vite", options: {} },
  core: {
    disableTelemetry: true,
    builder: { name: "@storybook/builder-vite", options: { viteConfigPath: ".storybook/vite.config.ts" } },
  },
};

export default config;
