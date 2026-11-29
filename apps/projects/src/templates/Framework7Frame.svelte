<!-- @template Framework7Frame — the Framework7 app every screen of Projects is drawn in: its iOS theme in the app's tint, the window's light or dark, and room at the top for the window's grabber -->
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
  :global(.projects-frame) {
    /* a form sheet's size is measured against the window, not the screen */
    container-type: size;
    --f7-popup-tablet-width: min(630px, 100cqw);
    --f7-popup-tablet-height: min(630px, 100cqh);
    /* the top clears the window's grabber, which the shell draws over the frame */
    --f7-safe-area-top: 28px;
    /* secondary text as dark as it must be to be read (4.5:1 on a list and on the page), and a red that is too */
    --f7-block-footer-text-color: rgba(0, 0, 0, 0.6);
    --f7-block-header-text-color: rgba(0, 0, 0, 0.6);
    --f7-card-footer-text-color: rgba(0, 0, 0, 0.6);
    --f7-list-item-after-text-color: rgba(0, 0, 0, 0.6);
    --f7-list-item-footer-text-color: rgba(0, 0, 0, 0.6);
    --f7-list-item-text-text-color: rgba(0, 0, 0, 0.6);
    --f7-actions-label-text-color: rgba(0, 0, 0, 0.6);
    --f7-input-error-text-color: #d70015;
    /* the project that is shown is marked with the tint behind it; its words keep their own colours */
    --f7-menu-list-item-selected-text-color: var(--f7-text-color);
    --f7-menu-list-item-selected-bg-color: rgba(var(--f7-theme-color-rgb), 0.15);
  }
  :global(.dark .projects-frame) {
    --f7-block-footer-text-color: rgba(255, 255, 255, 0.6);
    --f7-block-header-text-color: rgba(255, 255, 255, 0.6);
    --f7-card-footer-text-color: rgba(255, 255, 255, 0.6);
    --f7-list-item-after-text-color: rgba(255, 255, 255, 0.6);
    --f7-list-item-footer-text-color: rgba(255, 255, 255, 0.6);
    --f7-list-item-text-text-color: rgba(255, 255, 255, 0.6);
    --f7-actions-label-text-color: rgba(255, 255, 255, 0.6);
    --f7-input-error-text-color: #ff6961;
    --f7-menu-list-item-selected-text-color: var(--f7-text-color);
    --f7-menu-list-item-selected-bg-color: rgba(var(--f7-theme-color-rgb), 0.25);
  }
  /* in dark, the tint is lifted until its words can be read on the dark backgrounds (4.5:1) */
  :global(.ios.dark .projects-frame) {
    --f7-theme-color: #7d7aff;
    --f7-theme-color-rgb: 125, 122, 255;
    --f7-theme-color-shade: #5d5aff;
    --f7-theme-color-tint: #9d9bff;
    /* a filled button keeps iOS's indigo, which white words can be read on */
    --f7-button-fill-bg-color: #5e5ce6;
  }
  /* red, for what deletes, as dark (or, in dark, as light) as its words need */
  :global(.ios .projects-frame .color-red) {
    --f7-theme-color: #d70015;
    --f7-theme-color-rgb: 215, 0, 21;
  }
  :global(.ios.dark .projects-frame .color-red) {
    --f7-theme-color: #ff6961;
    --f7-theme-color-rgb: 255, 105, 97;
  }
  /* a form sheet sits in the middle of the window, away from the grabber */
  @media (min-width: 630px) and (min-height: 630px) {
    :global(.projects-frame .popup) {
      --f7-safe-area-top: 0px;
    }
  }
  /* Framework7 takes the outline off links and fields: the keyboard's focus is drawn again */
  :global(.projects-frame :focus-visible) {
    outline: 2px solid var(--f7-theme-color);
    outline-offset: -2px;
    border-radius: 6px;
  }
</style>
