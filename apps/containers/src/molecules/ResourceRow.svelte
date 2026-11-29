<!-- @molecule ResourceRow — one image, volume or network in a list: its name, a line or two about it, which containers use it, and what can be done to it: one action is a button at its end, several are rows that open under it -->
<script module lang="ts">
  /** What can be done to the row's thing. */
  export interface RowAction {
    /** What it does, as a screen reader says it: `Remove nginx:1.27`. */
    label: string
    /** What it is called when it is a row of its own: `Remove Image`. */
    title: string
    icon: string
    testid: string
    destructive?: boolean
    disabled?: boolean
    onclick: () => void
  }
</script>

<script lang="ts">
  interface Props {
    name: string
    /** Lines about it, under its name. */
    lines: readonly string[]
    /** Which containers use it, in words. */
    note: string
    /** Nothing uses it: the note is muted. */
    unused?: boolean
    actions?: readonly RowAction[]
    /** The row's test id; its note's follows from it (`-note`), and the button that opens its actions (`-actions`). */
    testid: string
  }

  let { name, lines, note, unused = false, actions = [], testid }: Props = $props()

  // more than one action is more than one control: they open under the row, as rows of their own
  let open = $state(false)
  const one = $derived(actions.length === 1 ? actions[0] : undefined)
</script>

<!-- the row's children are written with no space between them: a space would stand in for its text -->
<ui-row data-testid={testid}>
  <span class="text"
    ><span class="name">{name}</span>{#each lines as line, i (i)}<span class="about">{line}</span>{/each}<span class="about" class:unused data-testid="{testid}-note">{note}</span></span
  >{#if one}<!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <ui-button
      slot="trailing"
      variant="plain"
      square
      hit
      disabled={one.disabled ?? false}
      label={one.label}
      onclick={one.onclick}
      data-testid={one.testid}
    >
      <ui-icon slot="icon" name={one.icon}></ui-icon>
    </ui-button>{:else if actions.length > 1}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <ui-button
      slot="trailing"
      variant="plain"
      square
      toggle
      pressed={open}
      hit
      label="Actions for {name}"
      onclick={() => (open = !open)}
      data-testid="{testid}-actions"
    >
      <ui-icon slot="icon" name="ellipsis"></ui-icon>
    </ui-button>{/if}
</ui-row>
{#if open}
  {#each actions as action (action.testid)}
    <ui-row
      heading={action.title}
      label="{action.title}, {name}"
      action
      destructive={action.destructive ?? false}
      tappable
      disabled={action.disabled ?? false}
      onpress={action.onclick}
      data-testid={action.testid}
    ></ui-row>
  {/each}
{/if}

<style>
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .name {
    font: var(--type-body);
    letter-spacing: var(--tracking-body);
    color: var(--label);
    overflow-wrap: anywhere;
  }
  .about {
    font: var(--type-subheadline);
    letter-spacing: var(--tracking-subheadline);
    color: var(--label-secondary);
    overflow-wrap: anywhere;
  }
</style>
