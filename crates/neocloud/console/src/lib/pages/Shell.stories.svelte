<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import Shell from "./Shell.svelte";
  import { type Scenario, mockBefore } from "$lib/data/mocks/mockApi";
  import { router } from "$lib/data/route.svelte";

  /** The console's shell wired to the route, the cluster and the settings: the page inside it is a placeholder. */
  const { Story } = defineMeta({ title: "Pages/Shell", component: Shell, parameters: { layout: "fullscreen" } });

  const at = (hash: string, scenario: Scenario = "ready") => () => {
    router.hash = hash;
    return mockBefore(scenario)();
  };
</script>

{#snippet inside()}<div class="p-6 text-sm text-muted-foreground">The page goes here.</div>{/snippet}

<Story name="Projects" beforeEach={at("#/")}>{#snippet template()}<div style="min-height: 32rem; display: flex"><Shell children={inside} /></div>{/snippet}</Story>
<Story name="A project" beforeEach={at("#/p/notes/kv")}>{#snippet template()}<div style="min-height: 40rem; display: flex"><Shell children={inside} /></div>{/snippet}</Story>
<Story name="Cluster unreachable" beforeEach={at("#/cluster", "error")}>{#snippet template()}<div style="min-height: 32rem; display: flex"><Shell children={inside} /></div>{/snippet}</Story>
<Story name="Connecting" beforeEach={at("#/", "loading")}>{#snippet template()}<div style="min-height: 32rem; display: flex"><Shell children={inside} /></div>{/snippet}</Story>
<Story name="Cluster answers with a bad response" beforeEach={at("#/cluster", "malformed")}>{#snippet template()}<div style="min-height: 32rem; display: flex"><Shell children={inside} /></div>{/snippet}</Story>
