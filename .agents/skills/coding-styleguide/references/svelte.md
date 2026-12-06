# Svelte

Applies to the NeoCloud console (`crates/neocloud/console`). The TypeScript reference applies to the script blocks
and `.svelte.ts` modules.

## Components

- Components sit in the atomic layers under `src/lib/components` (`atoms < molecules < organisms < templates`); a
  component imports components only from strictly lower layers.
- Reuse before adding: the console's shadcn-svelte components under `src/lib/components/ui`. Add a new one only when
  none fits.
- A component is composition: props in, callbacks out, markup and styles. It holds only view-local state (open,
  hovered, focused, a draft input).

## State apart from composition

- State and behaviour live in `.svelte.ts` modules as rune-based classes or functions, with no markup and no DOM.
  Whatever they need from outside (the API client, a clock) arrives through the constructor as a narrow interface, so
  a test or a story builds one with fakes.
- Logic that needs no reactivity is a plain `.ts` module with unit tests next to it.
- Prefer `$derived` to an `$effect` that writes state. Keep `$effect` for reaching outward (the DOM, a subscription, a
  timer) and return its cleanup. Use `$state.raw` for a value that is replaced whole rather than edited.
- A component that is hard to render without a server or a network has state in it that belongs in a `.svelte.ts`
  module. Move it rather than mocking around it.

## Storybook

- Stories sit next to the component as `Name.stories.svelte` (Svelte CSF, `defineMeta`).
- Cover the states a person can meet, one story each: empty, loading, populated, failed, disabled, and the longest
  content the layout must survive.
- Feed stories through props and fake dependencies only. No story reaches a running node, the network or real time.

Reference: [Svelte runes](https://svelte.dev/docs/svelte/what-are-runes).
