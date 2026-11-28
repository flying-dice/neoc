<!-- @atom Sheet — a sheet over the window, as iPadOS shows a form: modal (the window behind is dimmed and inert, the focus stays in it), and closed by Escape or a press on the dimmed window around it; a narrow window shows it across its whole width -->
<script lang="ts">
  import type { Snippet } from 'svelte'

  interface Props {
    /** The id of the sheet's title, which names it. */
    labelledby: string
    /** Its test id. */
    testid: string
    /** Escape, or a press around it: the sheet is to close. */
    onclose: () => void
    children: Snippet
  }

  let { labelledby, testid, onclose, children }: Props = $props()

  let dialog = $state<HTMLDialogElement>()

  $effect(() => {
    dialog?.showModal()
    return () => dialog?.close()
  })
</script>

<!-- a press on the dimmed window around the sheet closes it, as Escape does -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<dialog
  bind:this={dialog}
  class="sheet"
  aria-labelledby={labelledby}
  onclick={(e) => {
    if (e.target === dialog) onclose()
  }}
  oncancel={(e) => {
    e.preventDefault()
    onclose()
  }}
  data-testid={testid}
>
  {@render children()}
</dialog>

<style>
  .sheet {
    box-sizing: border-box;
    width: min(480px, calc(100vw - 32px));
    max-height: min(620px, calc(100vh - 48px));
    padding: 0;
    border: 0;
    border-radius: var(--radius-xl);
    background: var(--bg-grouped);
    color: var(--label);
    box-shadow: var(--shadow-popover);
    overflow: auto;
  }
  .sheet::backdrop {
    background: var(--dimming);
  }
  @media (max-width: 520px) {
    .sheet {
      width: 100vw;
      max-width: 100vw;
      max-height: calc(100vh - 24px);
      margin: auto 0 0;
      border-radius: var(--radius-xl) var(--radius-xl) 0 0;
    }
  }
</style>
