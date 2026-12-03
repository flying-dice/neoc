<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import Projects from "./Projects.svelte";
  import { mockBefore } from "$lib/data/mocks/mockApi";

  /** The projects page: nodes, projects, and the two add forms. Rendered on the fake control API: no network. */
  const { Story } = defineMeta({ title: "Pages/Projects", component: Projects, parameters: { layout: "fullscreen" } });
</script>

<Story name="Ready" beforeEach={mockBefore("ready")} />
<Story name="Empty" beforeEach={mockBefore("empty")} />
<Story name="Loading" beforeEach={mockBefore("loading")} />
<Story name="Error" beforeEach={mockBefore("error")} />
<Story name="Bad response" beforeEach={mockBefore("malformed")} />
