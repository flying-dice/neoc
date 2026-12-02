<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import AppAvatar from "./AppAvatar.svelte";

  /** The gradient tile with a project's first letter. */
  const { Story } = defineMeta({ title: "Atoms/AppAvatar", component: AppAvatar, args: { name: "notes" } });
</script>

<Story name="Small" args={{ size: "sm" }} />
<Story name="Large" args={{ size: "lg" }} />
