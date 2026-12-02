<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import CardGrid from "./CardGrid.svelte";

  /** Cards side by side on wide screens. */
  const { Story } = defineMeta({ title: "Templates/CardGrid", component: CardGrid, parameters: { layout: "fullscreen" } });
</script>

<Story name="Two columns">
  {#snippet template()}
    <div class="p-4"><CardGrid><div class="rounded-xl border p-6">One</div><div class="rounded-xl border p-6">Two</div></CardGrid></div>
  {/snippet}
</Story>
<Story name="Three columns (first spans two)">
  {#snippet template()}
    <div class="p-4"><CardGrid columns={3}><div class="rounded-xl border p-6 xl:col-span-2">One (wide)</div><div class="rounded-xl border p-6">Two</div></CardGrid></div>
  {/snippet}
</Story>
