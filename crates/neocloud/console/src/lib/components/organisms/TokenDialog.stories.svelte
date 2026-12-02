<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import TokenDialog from "./TokenDialog.svelte";

  /** The control API's bearer token; it opens by itself when the API answers 401. */
  const { Story } = defineMeta({
    title: "Organisms/TokenDialog",
    component: TokenDialog,
    args: { token: "", onopenchange: () => {}, onsave: () => {}, onforget: () => {} },
  });
</script>

<Story name="Closed (the key button)" args={{ open: false }} />
<Story name="Asked for a token" args={{ open: true }} />
<Story name="With a saved token" args={{ open: true, token: "dev-token" }} />
