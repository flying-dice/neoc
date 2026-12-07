<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import GrantRequestedNotice from "./GrantRequestedNotice.svelte";

  /** The declared modules an app is not granted, with the action that grants them. */
  const { Story } = defineMeta({
    title: "Organisms/GrantRequestedNotice",
    component: GrantRequestedNotice,
    args: { pending: ["neocloud:kv"], ongrant: () => {} },
    render: narrow,
  });
  type Args = Parameters<typeof GrantRequestedNotice>[1];
</script>

{#snippet narrow(args: Args)}<div class="w-[40rem]"><GrantRequestedNotice {...args} /></div>{/snippet}

<Story name="One module" />
<Story name="Several modules" args={{ pending: ["neocloud:kv", "neocloud:sql", "@neoc/http", "@neoc/websocket"] }} />
<Story name="After a deploy" args={{ pending: ["neocloud:kv", "@neoc/http"], message: "Deployed, but the app declares modules it has not been granted. Requiring one fails until you grant it." }} />
<Story name="Granting" args={{ busy: true }} />
