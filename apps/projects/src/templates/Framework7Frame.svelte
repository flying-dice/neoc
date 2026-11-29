<!-- @template Framework7Frame — the Framework7 app every screen of Projects is drawn in: its iOS theme, as it comes, in the app's tint, the window's light or dark, and room at the top for the window's grabber -->
<script lang="ts">
  import { App } from 'framework7-svelte'
  import type { Snippet } from 'svelte'
  import { TINT, followTheme } from '../lib/framework7'

  interface Props {
    children: Snippet
  }

  let { children }: Props = $props()

  $effect(() => followTheme())
</script>

<App class="projects-frame" name="Projects" theme="ios" colors={{ primary: TINT }}>
  {@render children()}
</App>

<style>
  /* Framework7's own styles, untouched. The one thing a vos window adds: the shell draws the window's grabber over the
     top of the frame, so the bars start below it, as they would below an iPad's status bar. */
  :global(.projects-frame) {
    --f7-safe-area-top: 28px;
  }
  @media (min-width: 630px) and (min-height: 630px) {
    :global(.projects-frame .popup) {
      --f7-safe-area-top: 0px;
    }
  }
</style>
