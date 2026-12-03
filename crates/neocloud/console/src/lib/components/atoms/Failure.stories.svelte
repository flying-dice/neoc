<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import Failure from "./Failure.svelte";

  /** An error line in destructive colours. Renders nothing without an error. */
  const { Story } = defineMeta({ title: "Atoms/Failure", component: Failure });
</script>

<Story name="Error" args={{ error: "Postgres is unreachable: connection refused" }} />
<Story name="In a form (inline)" args={{ error: "401 from api.github.com: bad credentials", variant: "inline" }} />
<Story name="Over the dark banner" args={{ error: "Cluster unavailable: connection refused", variant: "onDark" }}>
  {#snippet template(args)}<div class="rounded-xl bg-[#150f33] p-4"><Failure {...args} /></div>{/snippet}
</Story>
<Story name="No error (renders nothing)" args={{ error: undefined }} />
