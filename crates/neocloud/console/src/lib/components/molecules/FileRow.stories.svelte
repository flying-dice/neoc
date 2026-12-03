<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import FileRow from "./FileRow.svelte";

  /** A file in the editor's list. */
  const { Story } = defineMeta({
    title: "Molecules/FileRow",
    component: FileRow,
    args: { onselect: () => {}, onremove: () => {}, selected: false, changed: false, removable: true },
    render: list,
  });
</script>

{#snippet list(args: { name: string; selected: boolean; changed: boolean; removable: boolean; onselect: () => void; onremove: () => void })}
  <ul class="w-64 text-sm"><FileRow {...args} /></ul>
{/snippet}

<Story name="Module" args={{ name: "notes.luau" }} />
<Story name="Selected entry" args={{ name: "main.luau", selected: true, removable: false }} />
<Story name="Static file, changed" args={{ name: "public/app.css", changed: true }} />
