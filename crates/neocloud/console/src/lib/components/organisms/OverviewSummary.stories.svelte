<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import OverviewSummary from "./OverviewSummary.svelte";
  import { revisions } from "$lib/data/mocks/fixtures";

  /** The sentence under the project's name. */
  const { Story } = defineMeta({
    title: "Organisms/OverviewSummary",
    component: OverviewSummary,
    args: { app: "notes" },
    render: paragraph,
  });
  type Args = Parameters<typeof OverviewSummary>[1];
</script>

{#snippet paragraph(args: Args)}<p class="max-w-3xl text-sm text-muted-foreground"><OverviewSummary {...args} /></p>{/snippet}

<Story name="Live from a release" args={{ active: revisions[0]!, sourceLocation: "flying-dice/neocloud-notes" }} />
<Story name="Live, deployed by hand" args={{ active: revisions[1]! }} />
<Story name="Not deployed" args={{ active: undefined, loading: false }} />
<Story name="Loading" args={{ active: undefined, loading: true }} />
