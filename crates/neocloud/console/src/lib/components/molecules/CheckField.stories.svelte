<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import CheckField from "./CheckField.svelte";

  /** A checkbox with a title and a line of explanation. */
  const { Story } = defineMeta({
    title: "Molecules/CheckField",
    component: CheckField,
    args: { title: "Auto-deploy", hint: "The newest release goes live as soon as it is synced.", onchange: () => {} },
  });
</script>

<Story name="Checked" args={{ checked: true }} />
<Story name="Unchecked" args={{ checked: false }} />
<Story name="Disabled" args={{ checked: false, disabled: true }} />
