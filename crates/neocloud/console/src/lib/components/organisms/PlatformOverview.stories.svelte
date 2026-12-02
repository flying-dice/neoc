<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import PlatformOverview from "./PlatformOverview.svelte";
  import { platform } from "$lib/data/mocks/fixtures";

  /** What the node is configured with: adapters, limits, security and modules. */
  const { Story } = defineMeta({
    title: "Organisms/PlatformOverview",
    component: PlatformOverview,
    parameters: { layout: "fullscreen" },
    render: stacked,
  });
</script>

{#snippet stacked(args: { platform: typeof platform })}
  <div class="flex flex-col gap-4 p-4"><PlatformOverview {...args} /></div>
{/snippet}

<Story name="Secured node" args={{ platform }} />
<Story name="Open node" args={{ platform: { ...platform, security: { api_token: false, secrets_encrypted: false } } }} />
