<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import StatusDot from "./StatusDot.svelte";

  /** The small coloured dot before a status word. */
  const { Story } = defineMeta({
    title: "Atoms/StatusDot",
    component: StatusDot,
    argTypes: { tone: { control: "select", options: ["ok", "idle", "danger", "onDanger", "error", "info", "warn", "busy"] } },
  });
</script>

<Story name="Ok" args={{ tone: "ok" }} />
<Story name="Every tone">
  {#snippet template()}
    <div class="flex items-center gap-3 text-sm">
      {#each ["ok", "idle", "danger", "error", "info", "warn", "busy"] as const as tone (tone)}
        <span class="flex items-center gap-1.5"><StatusDot {tone} />{tone}</span>
      {/each}
    </div>
  {/snippet}
</Story>
