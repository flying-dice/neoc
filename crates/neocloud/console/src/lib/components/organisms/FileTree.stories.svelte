<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import FileTree from "./FileTree.svelte";
  import { bundle } from "$lib/data/mocks/fixtures";
  const names = Object.keys(bundle.files);

  /** The app's files and a field to add one. */
  const { Story } = defineMeta({
    title: "Organisms/FileTree",
    component: FileTree,
    args: {
      names, selected: bundle.entry, entry: bundle.entry, changed: [],
      onselect: () => {}, onremove: () => {}, onadd: () => true,
    },
    render: narrow,
  });
  type Args = Parameters<typeof FileTree>[1];
</script>

{#snippet narrow(args: Args)}<div class="w-64"><FileTree {...args} /></div>{/snippet}

<Story name="Default" />
<Story name="With changed files" args={{ selected: "notes.luau", changed: ["notes.luau", "public/app.css"].filter((n) => n in bundle.files) }} />
<Story name="Only the entry" args={{ names: [bundle.entry] }} />
