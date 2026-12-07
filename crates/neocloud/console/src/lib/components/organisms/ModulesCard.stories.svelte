<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import ModulesCard from "./ModulesCard.svelte";
  import { allGranted, grantHistory, noneGranted, somePending } from "$lib/data/mocks/fixtures";
  import { availableGroups, effectiveGranted, listedModules, moduleGroups, pendingModules } from "$lib/data/grants";
  import type { Grants } from "$lib/types";

  const props = (g: Grants) => {
    const on = effectiveGranted(g.granted, {});
    const groups = moduleGroups(g.offered, g.declared, on);
    return { listed: listedModules(groups), available: availableGroups(groups), pending: pendingModules(g.declared, on) };
  };
  const quiet = { ...allGranted, declared: [] };

  /** The modules the app has, with remove controls, the zero-trust line, the grant-requested action, and Add module. */
  const { Story } = defineMeta({
    title: "Organisms/ModulesCard",
    component: ModulesCard,
    parameters: { layout: "fullscreen" },
    args: { app: "notes", history: grantHistory, ...props(allGranted), ongrant: () => {}, onrevoke: () => {}, ongrantrequested: () => {} },
    render: padded,
  });
  type Args = Parameters<typeof ModulesCard>[1];
</script>

{#snippet padded(args: Args)}<div class="max-w-3xl p-4"><ModulesCard {...args} /></div>{/snippet}

<Story name="All requested granted" />
<Story name="Some granted" args={props({ ...quiet, granted: ["neocloud:http", "neocloud:kv", "@neoc/json"] })} />
<Story name="Requested pending" args={props(somePending)} />
<Story name="None" args={props({ ...noneGranted, declared: [] })} />
<Story name="Saving" args={{ ...props(somePending), busy: true }} />
<Story name="No history yet" args={{ history: [] }} />
<Story name="Confirming a removal" args={{ removing: props(allGranted).listed[1] }} />
<Story name="Add dialog open" args={{ dialogOpen: true }} />
<Story name="Add dialog searching" args={{ dialogOpen: true, query: "queue" }} />
<Story name="Add dialog no results" args={{ dialogOpen: true, query: "zzz" }} />
