<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import NameInput from "./NameInput.svelte";

  /** A name field that lowercases what is typed. */
  const { Story } = defineMeta({ title: "Molecules/NameInput", component: NameInput, args: { placeholder: "my-project", label: "Project name" } });
</script>

<Story name="Empty" />
<Story name="Filled" args={{ value: "notes" }} />
