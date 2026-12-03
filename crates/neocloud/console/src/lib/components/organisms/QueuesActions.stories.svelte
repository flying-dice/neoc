<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import QueuesActions from "./QueuesActions.svelte";

  /** The queues page's header: which adapter carries the queues. */
  const { Story } = defineMeta({ title: "Organisms/QueuesActions", component: QueuesActions });
</script>

<Story name="Postgres" args={{ adapter: "postgres" }} />
<Story name="Not known yet" args={{ adapter: undefined }} />
