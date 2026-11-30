<!--
  @template DesktopTemplate — the virtual-desktop layout: wallpaper, status bar,
  a free-form workspace (strip, windows, widgets, the Home Screen). Layout only — every region is a snippet filled by
  a page. `overlay` is a layer over all of it (the status bar too) for what the system presents: system search. It
  takes no presses itself; what is put in it does.
-->
<script lang="ts">
  import type { Snippet } from 'svelte'

  interface Props {
    statusBar: Snippet
    workspace: Snippet
    /** Drawn over everything else, in a box the size of the desktop. */
    overlay?: Snippet
    /** The status bar takes no room: the workspace starts at the top (what the bar still says is drawn over it). */
    statusBarHidden?: boolean
    /** Bound to the workspace size, for layout maths. */
    workspaceWidth?: number
    workspaceHeight?: number
  }

  let {
    statusBar,
    workspace,
    overlay,
    statusBarHidden = false,
    workspaceWidth = $bindable(0),
    workspaceHeight = $bindable(0)
  }: Props = $props()
</script>

<div class="desktop" class:no-status-bar={statusBarHidden}>
  <div class="status-bar">{@render statusBar()}</div>
  <main class="workspace" bind:clientWidth={workspaceWidth} bind:clientHeight={workspaceHeight}>
    {@render workspace()}
  </main>
  {#if overlay}<div class="overlay">{@render overlay()}</div>{/if}
</div>

<style>
  .desktop {
    --wallpaper-default:
      radial-gradient(120% 90% at 10% 0%, #6e8efb 0%, transparent 55%),
      radial-gradient(90% 80% at 100% 10%, #c471ed 0%, transparent 55%),
      radial-gradient(100% 90% at 80% 100%, #f7797d 0%, transparent 55%),
      radial-gradient(90% 90% at 0% 100%, #12c2e9 0%, transparent 60%), #2a2d6b;
    position: relative;
    width: 100%;
    height: 100%;
    /* `clip`, not `hidden`: a hidden box can still be scrolled by script, and focusing or scrolling into view something a
       window left past the edge would slide the whole desktop sideways under the status bar */
    overflow: clip;
    background: var(--wallpaper-default);
    background-size: cover;
    isolation: isolate;
  }
  .status-bar {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    z-index: 900;
    /* the safe areas: on a phone the desktop is drawn edge to edge, under the device's own status bar and home indicator */
    padding-top: calc(6px + env(safe-area-inset-top, 0px));
  }
  .workspace {
    position: absolute;
    /* down to the home indicator on a phone, which nothing of the desktop sits under */
    inset: calc(34px + env(safe-area-inset-top, 0px)) 0 env(safe-area-inset-bottom, 0px);
  }
  .no-status-bar .status-bar {
    pointer-events: none;
  }
  .no-status-bar .workspace {
    top: env(safe-area-inset-top, 0px);
  }
  .overlay {
    position: absolute;
    inset: 0;
    z-index: 12000; /* above the windows and Slide Over */
    pointer-events: none;
  }
</style>
