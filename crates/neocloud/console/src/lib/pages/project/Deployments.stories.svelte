<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import Deployments from "./Deployments.svelte";
  import { mockBefore } from "$lib/data/mocks/mockApi";

  /** The project Deployments page. Rendered on the fake control API: no network. */
  const { Story } = defineMeta({ title: "Pages/Project/Deployments", component: Deployments, parameters: { layout: "fullscreen" }, args: { app: "notes" } });
</script>

<Story name="Ready" beforeEach={mockBefore("ready")} />
<Story name="Rollback held for approval" beforeEach={mockBefore("held-rollback")} />
<Story name="Empty" beforeEach={mockBefore("empty")} />
<Story name="Loading" beforeEach={mockBefore("loading")} />
<Story name="Error" beforeEach={mockBefore("error")} />
<Story name="Bad response" beforeEach={mockBefore("malformed")} />
