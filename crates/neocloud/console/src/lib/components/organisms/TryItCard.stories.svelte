<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import TryItCard from "./TryItCard.svelte";
  import { invokeResult } from "$lib/data/mocks/fixtures";

  /** Send a request to the live revision and read the answer. */
  const { Story } = defineMeta({ title: "Organisms/TryItCard", component: TryItCard, args: { onsend: () => {} } });
</script>

<Story name="Ready" />
<Story name="POST with a body" args={{ method: "POST", path: "/api/notes", body: '{"title": "hello"}' }} />
<Story name="A JSON answer" args={{ result: invokeResult }} />
<Story name="An error answer" args={{ result: { ...invokeResult, status: 500, node: "node-b", ms: 41, headers: { "content-type": "text/plain" }, body: "handler failed" } }} />
<Story name="Request failed" args={{ failure: "no live revision" }} />
