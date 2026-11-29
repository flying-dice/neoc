<!-- @molecule SectionBar — the top of a list of the sidebar's: the way back to the sidebar in a narrow window and the buttons that act on the whole list in a bar, then its name as a large title with a summary under it -->
<script lang="ts">
  import type { Snippet } from 'svelte'

  interface Props {
    title: string
    summary: string
    /** Something of the list set apart after the summary (the folder of a stack), shown as it is. */
    detail?: string
    /** Show the way back to the sidebar (a window too narrow for both). */
    back?: boolean
    /** The word on the way back: where it goes. */
    backName?: string
    /** What it is called for a screen reader. */
    backLabel?: string
    onback?: () => void
    /** The buttons at the end of the bar. */
    children?: Snippet
  }

  let { title, summary, detail, back = false, backName = 'Back', backLabel = 'Back to the sidebar', onback, children }: Props = $props()
</script>

<header class="head">
  <div class="top">
    <div class="lead">
      {#if back}
        <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
        <ui-button variant="plain" bar hit label={backLabel} onclick={onback} data-testid="containers-back">
          <ui-icon slot="icon" name="chevron.left"></ui-icon>
          {backName}
        </ui-button>
      {/if}
    </div>
    <div class="trail">{@render children?.()}</div>
  </div>
  <h1 class="ios-large-title" data-testid="containers-title">{title}</h1>
  <p class="summary" data-testid="containers-summary">{summary}{#if detail}{' · '}<span class="detail">{detail}</span>{/if}</p>
</header>

<style>
  .head {
    padding: 0 16px 8px;
  }
  /* a bar item draws 4px inside its box: 12 + 4 keeps its text 16 from the edge */
  .top {
    min-height: 44px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    margin: 0 -4px;
  }
  .trail {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  h1 {
    margin: 0;
    overflow-wrap: anywhere;
  }
  .summary {
    margin: 0;
    font: var(--type-subheadline);
    letter-spacing: var(--tracking-subheadline);
    color: var(--label-secondary);
    overflow-wrap: anywhere;
  }
  .detail {
    font-family: var(--font-mono);
  }
</style>
