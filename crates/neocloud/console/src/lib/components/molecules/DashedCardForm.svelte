<script lang="ts">
  import type { Snippet } from "svelte";
  import Failure from "../atoms/Failure.svelte";

  /** The dashed "add something" card: a title, the fields, and the failure of the last try under them. */
  let { title, icon, failure, onsubmit, children }: {
    title: string;
    icon: Snippet;
    failure?: string;
    onsubmit: (event: SubmitEvent) => void;
    children: Snippet;
  } = $props();
</script>

<form {onsubmit} class="flex flex-col justify-center gap-3 rounded-xl border-2 border-dashed p-4 text-sm transition hover:border-primary/50">
  <div class="flex items-center gap-2 font-medium">{@render icon()} {title}</div>
  {@render children()}
  <Failure error={failure} variant="inline" />
</form>
