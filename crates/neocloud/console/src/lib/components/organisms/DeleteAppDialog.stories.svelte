<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import DeleteAppDialog from "./DeleteAppDialog.svelte";

  /** The confirmation before an app is deleted: names the app and what goes, and asks for its name. */
  const { Story } = defineMeta({
    title: "Organisms/DeleteAppDialog",
    component: DeleteAppDialog,
    parameters: { layout: "fullscreen" },
    args: { open: true, app: "notes", onconfirm: () => {} },
  });
</script>

<Story name="Confirming" />
<Story name="Deleting" args={{ busy: true }} />
<Story name="Failed" args={{ failure: "no app notes" }} />
<Story name="Refused while others bind it" args={{ blocked: "notes can't be deleted while other apps bind what it shares (desktop binds the KV namespace registry): deploy them without the binding, or delete with force" }} />
