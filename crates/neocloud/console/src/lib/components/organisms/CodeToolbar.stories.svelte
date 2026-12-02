<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import CodeToolbar from "./CodeToolbar.svelte";

  /** The code page's header controls. */
  const { Story } = defineMeta({
    title: "Organisms/CodeToolbar",
    component: CodeToolbar,
    args: { dirty: false, changed: 0, busy: false, ondiscard: () => {}, ondeploy: () => {} },
    render: row,
  });
  type Args = Parameters<typeof CodeToolbar>[1];
</script>

{#snippet row(args: Args)}<div class="flex flex-wrap items-center gap-2"><CodeToolbar {...args} /></div>{/snippet}

<Story name="Clean" />
<Story name="With changes" args={{ dirty: true, changed: 3, label: "fix the title" }} />
<Story name="One change" args={{ dirty: true, changed: 1 }} />
<Story name="Deploying" args={{ dirty: true, changed: 2, busy: true }} />
