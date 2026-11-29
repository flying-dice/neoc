/**
 * What the Projects app's stories run in. The app is drawn with Framework7's Svelte components, which bring their own
 * sheet (`src/lib/framework7.ts`, through `src/templates/Framework7Frame.svelte`): every story renders inside that frame,
 * and the page story inside an AppWindow too. The shared preview gives the light/dark switch (`data-theme`, which the
 * frame follows) and `app.css` a canvas that is the window's background.
 *
 * There is no bridge and no bus (`RPC`): only the composition root (`src/App.svelte`) meets it, and no story renders
 * that. Stories build the state with a fake backend (`src/lib/fakeApi.ts`).
 */
import preview from '@vos/storybook/preview'
import '@vos/storybook/app.css'

export default preview
