<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import EnvVarsCard from "./EnvVarsCard.svelte";
  import { bundle } from "$lib/data/mocks/fixtures";
  const vars = Object.entries(bundle.vars);

  /** The revision's variables. */
  const { Story } = defineMeta({
    title: "Organisms/EnvVarsCard",
    component: EnvVarsCard,
    args: { dirty: false, busy: false, canSave: true, onedit: () => {}, onremove: () => {}, onadd: () => {}, onsave: () => {} },
    render: narrow,
  });
  type Args = Parameters<typeof EnvVarsCard>[1];
</script>

{#snippet narrow(args: Args)}<div class="w-[36rem]"><EnvVarsCard {...args} /></div>{/snippet}

<Story name="Variables" args={{ vars }} />
<Story name="Unsaved changes" args={{ vars: [...vars.slice(0, 1), ["", ""]], dirty: true }} />
<Story name="None" args={{ vars: [] }} />
<Story name="Saving" args={{ vars: vars.slice(0, 1), dirty: true, busy: true }} />
