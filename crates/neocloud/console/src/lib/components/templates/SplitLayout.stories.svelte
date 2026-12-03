<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import SplitLayout from "./SplitLayout.svelte";

  /** A narrow list beside a wide main area. */
  const { Story } = defineMeta({ title: "Templates/SplitLayout", component: SplitLayout, parameters: { layout: "fullscreen" } });
</script>

<Story name="Wide sidebar, tall">
  {#snippet template()}
    <div class="p-4">
      <SplitLayout tall>
        {#snippet sidebar()}<div class="rounded-lg border p-3 text-sm">Files</div>{/snippet}
        <div class="rounded-lg border p-3 text-sm">Editor</div>
      </SplitLayout>
    </div>
  {/snippet}
</Story>
<Story name="Narrow sidebar">
  {#snippet template()}
    <div class="p-4">
      <SplitLayout width="14rem">
        {#snippet sidebar()}<div class="rounded-lg border p-3 text-sm">Tables</div>{/snippet}
        <div class="rounded-lg border p-3 text-sm">Console</div>
      </SplitLayout>
    </div>
  {/snippet}
</Story>
