<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import DashboardPage from "./DashboardPage.svelte";

  /** A page of stacked sections with no title row. */
  const { Story } = defineMeta({ title: "Templates/DashboardPage", component: DashboardPage, parameters: { layout: "fullscreen" } });
</script>

<Story name="Stacked sections">
  {#snippet template()}
    <DashboardPage>
      <div class="rounded-xl border p-6">Section one</div>
      <div class="rounded-xl border p-6">Section two</div>
    </DashboardPage>
  {/snippet}
</Story>
