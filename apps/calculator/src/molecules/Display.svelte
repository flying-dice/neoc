<!-- @molecule Display — the number on the calculator and the caption over it; a long number shrinks to fit -->
<script lang="ts">
  interface Props {
    /** The number, as the backend formatted it. */
    display: string
    /** The sum so far, or the reason for an error; empty takes the same room. */
    caption: string
  }

  let { display, caption }: Props = $props()

  // The number steps down the type ramp until it fits the column, as the iPadOS display does: Display 64, Large Title 34,
  // Title 1 28, Title 2 22, Title 3 20, then Body 17; never a size in between. Only if Body does not fit is it cut.
  const STEPS = ['display', 'large-title', 'title1', 'title2', 'title3', 'body'] as const

  let el: HTMLElement | undefined = $state()
  let width = $state(0) // the column's width: a window resize steps the number again

  $effect(() => {
    void display
    void width
    if (!el) return
    const node = el
    const fit = (): void => {
      for (const step of STEPS) {
        node.style.font = `var(--type-${step})`
        node.style.letterSpacing = `var(--tracking-${step})`
        if (node.scrollWidth <= node.clientWidth) return
      }
    }
    fit()
    // the face may load after the first measure
    void document.fonts?.ready.then(fit)
  })
</script>

<p class="caption" data-testid="calculator-caption">{caption}</p>
<p
  bind:this={el}
  bind:clientWidth={width}
  class="display ios-display"
  aria-label="Result {display}"
  aria-live="polite"
  data-testid="calculator-display"
>
  {display}
</p>

<style>
  .caption {
    margin: 0;
    min-height: 1.4em;
    font: var(--type-body);
    letter-spacing: var(--tracking-body);
    color: var(--label-secondary);
    text-align: end;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .display {
    margin: 0;
    text-align: end;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    font-variant-numeric: tabular-nums;
  }
</style>
