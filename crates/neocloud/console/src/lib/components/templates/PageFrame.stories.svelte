<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import PageFrame from "./PageFrame.svelte";
  import { Button } from "$lib/components/ui/button";

  /** The frame every project page shares: a title row, then the page's error, notice and content. */
  const { Story } = defineMeta({ title: "Templates/PageFrame", component: PageFrame, parameters: { layout: "fullscreen" } });
</script>

<Story name="Title and description">
  {#snippet template()}<PageFrame title="Deployments" description="Every revision is kept.">Content</PageFrame>{/snippet}
</Story>
<Story name="With actions">
  {#snippet template()}
    <PageFrame title="Code" description="Edit and deploy.">
      {#snippet actions()}<Button data-testid="story-discard" variant="outline">Discard</Button><Button data-testid="story-deploy">Deploy</Button>{/snippet}
      Content
    </PageFrame>
  {/snippet}
</Story>
<Story name="Description as a snippet">
  {#snippet template()}
    <PageFrame title="notes">
      {#snippet description()}Live as <span class="font-mono">9f3a21c7b8d4</span>.{/snippet}
      Content
    </PageFrame>
  {/snippet}
</Story>
<Story name="With an error">
  {#snippet template()}<PageFrame title="Queues" error="Postgres is unreachable">Content</PageFrame>{/snippet}
</Story>
<Story name="With a notice">
  {#snippet template()}<PageFrame title="Queues" notice="Sent message 42 to thumbs.">Content</PageFrame>{/snippet}
</Story>
