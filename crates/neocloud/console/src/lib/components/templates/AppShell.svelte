<script lang="ts">
  import type { Snippet } from "svelte";
  import * as Sidebar from "$lib/components/ui/sidebar";

  /** The console's frame: the sidebar, the header over the page, and the page below it. */
  let { sidebar, header, children, testid = "app-shell" }: { sidebar: Snippet; header: Snippet; children: Snippet; testid?: string } = $props();
</script>

<Sidebar.Provider style="--sidebar-width: calc(var(--spacing) * 68); --header-height: calc(var(--spacing) * 12);">
  {@render sidebar()}
  <Sidebar.Inset>
    {@render header()}
    <div data-testid="{testid}-main" class="@container/main flex flex-1 flex-col">
      {@render children()}
    </div>
  </Sidebar.Inset>
</Sidebar.Provider>
