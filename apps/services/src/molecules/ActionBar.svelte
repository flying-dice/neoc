<!-- @molecule ActionBar — a service's actions in one row of medium buttons (glyph and label side by side; glyph only, 44 wide, when the labels do not fit), the destructive one red and last -->
<script lang="ts" module>
  export interface Action {
    glyph: string
    title: string
    danger?: boolean
    onaction: () => void
    testid: string
  }
</script>

<script lang="ts">
  import Glyph from '../atoms/Glyph.svelte'
  import { Button } from 'framework7-svelte'

  interface Props {
    actions: readonly Action[]
    /** Every action is off (a change is in flight). */
    disabled: boolean
  }

  let { actions, disabled }: Props = $props()
</script>

<div class="bar" role="group" aria-label="Actions">
  {#each actions as action (action.testid)}
    <Button
      type="button"
      class="action"
      color={action.danger ? 'red' : undefined}
      {disabled}
      aria-disabled={disabled}
      aria-label={action.title}
      title={action.title}
      onClick={() => {
        // Framework7's `disabled` is a class: the keyboard can still press the button
        if (!disabled) action.onaction()
      }}
      data-testid={action.testid}
    >
      <Glyph name={action.glyph} size={15} /><span class="label">{action.title}</span>
    </Button>
  {/each}
</div>

<style>
  .bar {
    container-type: inline-size;
    display: flex;
    gap: 6px;
    min-width: 0;
    --f7-button-height: 34px;
    --f7-button-font-size: 13px;
    --f7-button-font-weight: 400;
    --f7-button-text-transform: none;
    --f7-button-border-radius: 8px;
    --f7-button-padding-horizontal: 8px;
    --f7-button-bg-color: var(--f7-list-strong-bg-color);
  }
  .bar :global(.action) {
    flex: none;
    width: auto;
    gap: 5px;
  }
  /* the hit area is 44 high (A11Y-01): 5 above and below the 34-point drawing */
  .bar :global(.action)::after {
    content: '';
    position: absolute;
    inset: -5px 0;
  }
  .bar .label {
    margin-left: 0;
    white-space: nowrap;
  }
  /* the labels do not fit: glyphs only, 44 wide; the names stay for assistive technology and the pointer */
  @container (max-width: 300px) {
    .bar {
      gap: 10px;
    }
    .bar :global(.action) {
      min-width: 44px;
      padding: 0;
    }
    .label {
      display: none;
    }
  }
</style>
