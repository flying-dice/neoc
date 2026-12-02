<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import WebhookCard from "./WebhookCard.svelte";
  import { webhook } from "$lib/data/mocks/fixtures";

  /** The app's secret webhook URL. */
  const { Story } = defineMeta({
    title: "Organisms/WebhookCard",
    component: WebhookCard,
    args: { webhook },
    render: narrow,
  });
  type Args = Parameters<typeof WebhookCard>[1];
</script>

{#snippet narrow(args: Args)}<div class="w-[36rem]"><WebhookCard {...args} /></div>{/snippet}

<Story name="With help" />
<Story name="No help text" args={{ webhook: { ...webhook, help: null } }} />
