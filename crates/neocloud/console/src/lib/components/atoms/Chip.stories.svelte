<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import { IconCode, IconKey, IconLock } from "@tabler/icons-svelte-runes";
  import Chip from "./Chip.svelte";

  /** A small grey pill with an icon: one fact about a project. */
  const { Story } = defineMeta({ title: "Atoms/Chip", component: Chip });
</script>

<Story name="Default">
  {#snippet template()}<Chip>{#snippet icon()}<IconCode />{/snippet}6 modules</Chip>{/snippet}
</Story>

<Story name="Row of chips">
  {#snippet template()}
    <div class="flex flex-wrap gap-1.5">
      <Chip>{#snippet icon()}<IconCode />{/snippet}6 modules</Chip>
      <Chip>{#snippet icon()}<IconKey />{/snippet}128 KV</Chip>
      <Chip>{#snippet icon()}<IconLock />{/snippet}3 vars · 2 secrets</Chip>
    </div>
  {/snippet}
</Story>
