/**
 * What the Projects app's stories run in: Framework7 and nothing of the shell's styling. The app's page loads no vos
 * sheet (its build leaves the kit out: `vos({ kit: false })`), so neither does its Storybook: not the shared preview's
 * `@vos/ui/styles.css` (the shell's tokens, fonts and base styles) nor the frame's sheet. Every story renders inside
 * `src/templates/Framework7Frame.svelte`, which brings Framework7's own sheet (`src/lib/framework7.ts`).
 *
 * What it keeps of the shared preview: the light/dark switch (the `theme` global, set as `data-theme` on the page, which
 * the frame follows, as it follows the host's in a window) and a11y checks set to fail.
 *
 * There is no bridge and no bus (`RPC`): only the composition root (`src/App.svelte`) meets it, and no story renders
 * that. Stories build the state with a fake backend (`src/lib/fakeApi.ts`).
 */
import type { Preview } from '@storybook/svelte-vite'
import { withThemeByDataAttribute } from '@storybook/addon-themes'

const preview: Preview = {
  parameters: {
    layout: 'centered',
    controls: { expanded: true },
    backgrounds: { disable: true },
    a11y: { test: 'error' },
    options: { storySort: { order: ['Pages', 'Organisms', 'Molecules', 'Templates'] } }
  },
  decorators: [
    withThemeByDataAttribute({
      themes: { Light: 'light', Dark: 'dark' },
      defaultTheme: 'Light',
      attributeName: 'data-theme'
    })
  ]
}

export default preview
