<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import FileEditor from "./FileEditor.svelte";
  import { bundle } from "$lib/data/mocks/fixtures";

  /** One file's text in a plain editor. */
  const { Story } = defineMeta({
    title: "Organisms/FileEditor",
    component: FileEditor,
    args: { isEntry: false, dirty: false, onedit: () => {}, ondeploy: () => {} },
    render: tall,
  });
  type Args = Parameters<typeof FileEditor>[1];
</script>

{#snippet tall(args: Args)}<div class="flex h-[30rem] w-[40rem] flex-col"><FileEditor {...args} /></div>{/snippet}

<Story name="Entry module" args={{ selected: "main.luau", content: bundle.files["main.luau"], isEntry: true }} />
<Story name="Edited" args={{ selected: "notes.luau", content: bundle.files["notes.luau"], dirty: true }} />
<Story name="Nothing picked" args={{ selected: undefined, content: undefined }} />
