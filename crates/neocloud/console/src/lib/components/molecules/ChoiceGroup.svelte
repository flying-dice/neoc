<script lang="ts" module>
  export type Choice = { value: string; label: string; icon?: string };
</script>

<script lang="ts">
  import ChoiceChip from "../atoms/ChoiceChip.svelte";
  import SourceIcon from "../atoms/SourceIcon.svelte";

  /** A radio group of pills: pick one of a few values. `icon` names a release host (github, gitlab). */
  let { choices, value, label, onchange, mono = false, gap = "gap-1.5", chipClass = "", testid = "choice-group" }: {
    choices: Choice[];
    value: string;
    label: string;
    onchange: (value: string) => void;
    mono?: boolean;
    gap?: string;
    chipClass?: string;
    testid?: string;
  } = $props();
</script>

<div data-testid={testid} class="flex flex-wrap {gap}" role="radiogroup" aria-label={label}>
  {#each choices as choice (choice.value)}
    <ChoiceChip selected={value === choice.value} {mono} class={chipClass} testid="{testid}-{choice.value}" onclick={() => onchange(choice.value)}>
      {#if choice.icon}<SourceIcon kind={choice.icon} class="size-3.5" />{/if}{choice.label}
    </ChoiceChip>
  {/each}
</div>
