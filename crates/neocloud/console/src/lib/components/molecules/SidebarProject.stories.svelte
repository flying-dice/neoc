<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import SidebarProject from "./SidebarProject.svelte";

  /** The sidebar's card for the open project. */
  const { Story } = defineMeta({ title: "Molecules/SidebarProject", component: SidebarProject, args: { name: "notes" }, render: narrow });
</script>

{#snippet narrow(args: { name: string; revision?: string | null })}
  <div class="w-64"><SidebarProject {...args} /></div>
{/snippet}

<Story name="Deployed" args={{ revision: "9f3a21c7b8d4" }} />
<Story name="Not deployed" args={{ revision: null }} />
