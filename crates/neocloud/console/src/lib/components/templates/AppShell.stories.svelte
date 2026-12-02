<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import AppShell from "./AppShell.svelte";
  import AppSidebar from "../organisms/AppSidebar.svelte";
  import SiteHeader from "../organisms/SiteHeader.svelte";
  import PageFrame from "./PageFrame.svelte";

  /** The console's frame: sidebar, header and the page. */
  const { Story } = defineMeta({ title: "Templates/AppShell", component: AppShell, parameters: { layout: "fullscreen" } });
  const route = { page: "project", app: "notes", section: "logs" } as const;
</script>

<Story name="A project page">
  {#snippet template()}
    <div style="min-height: 36rem; display: flex">
      <AppShell>
        {#snippet sidebar()}<AppSidebar {route} revision="9f3a21c7b8d4" />{/snippet}
        {#snippet header()}<SiteHeader {route} status="2/3 nodes ready" healthy={2} unreachable={false} />{/snippet}
        <PageFrame title="Logs" description="A page in the shell.">Content.</PageFrame>
      </AppShell>
    </div>
  {/snippet}
</Story>
