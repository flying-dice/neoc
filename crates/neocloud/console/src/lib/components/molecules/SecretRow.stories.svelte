<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import SecretRow from "./SecretRow.svelte";

  /** A secret's name and a delete button. */
  const { Story } = defineMeta({
    title: "Molecules/SecretRow",
    component: SecretRow,
    args: { name: "API_KEY", ondelete: () => {} },
    render: list,
  });
</script>

{#snippet list(args: { name: string; disabled?: boolean; ondelete: () => void })}
  <ul class="w-80"><SecretRow {...args} /></ul>
{/snippet}

<Story name="Default" />
<Story name="Disabled while busy" args={{ disabled: true }} />
