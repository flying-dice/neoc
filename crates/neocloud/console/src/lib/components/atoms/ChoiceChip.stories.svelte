<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import ChoiceChip from "./ChoiceChip.svelte";

  /** One option of a radio group, drawn as a small bordered pill. */
  const { Story } = defineMeta({ title: "Atoms/ChoiceChip", component: ChoiceChip });
</script>

<Story name="States">
  {#snippet template()}
    <div class="flex gap-2" role="radiogroup" aria-label="Example">
      <ChoiceChip selected={true} onclick={() => {}}>selected</ChoiceChip>
      <ChoiceChip selected={false} onclick={() => {}}>not selected</ChoiceChip>
      <ChoiceChip selected={false} mono onclick={() => {}}>mono</ChoiceChip>
    </div>
  {/snippet}
</Story>
