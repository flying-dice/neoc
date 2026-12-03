<script lang="ts">
  import { projectHref } from "$lib/links";
  import { time } from "$lib/format";
  import type { Revision } from "$lib/types";

  /** The sentence under the project's name: which revision is live, and the release it came from. Inline content. */
  let { app, active, sourceLocation, loading = false }: {
    app: string;
    active?: Revision;
    /** Where the app's releases are, when it has a source. */
    sourceLocation?: string;
    loading?: boolean;
  } = $props();
</script>

{#if active}
  <span data-testid="overview-summary">Live as <span data-testid="overview-live-revision" class="font-mono">{active.id}</span> ({active.label}), deployed {time(active.created_at)}.
  {#if active.release && sourceLocation}
    Installed from <a data-testid="overview-source-link" class="underline" href={projectHref(app, "releases")}>{sourceLocation}</a>: release
    <span data-testid="overview-release-tag" class="font-mono">{active.release.tag}</span>{#if active.release.asset}, archive <span class="font-mono">{active.release.asset}</span>{/if}.
  {/if}</span>
{:else if !loading}
  <span data-testid="overview-not-deployed">Not deployed yet. Deploy it with <code>neocloud deploy</code> or open the code editor.</span>
{/if}
