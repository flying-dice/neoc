<script lang="ts">
  import Failure from "../atoms/Failure.svelte";
  import { Skeleton } from "$lib/components/ui/skeleton";
  import LogoMark from "../atoms/LogoMark.svelte";
  import Wordmark from "../atoms/Wordmark.svelte";
  import NodePill from "../molecules/NodePill.svelte";
  import { clusterHref } from "$lib/links";
  import type { NodeView } from "$lib/types";

  /** The dark banner on the projects page: the mark, what NeoCloud is, and the cluster's nodes. */
  let { nodes, error }: {
    /** undefined while the cluster is loading. */
    nodes?: NodeView[];
    error?: string;
  } = $props();
</script>

<section data-testid="hero-banner" class="relative overflow-hidden rounded-2xl border border-white/10 bg-gradient-to-br from-[#241a5c] via-[#150f33] to-[#0a0820] p-6 text-white shadow-lg lg:p-8">
  <div class="pointer-events-none absolute -top-24 -right-16 size-96 rounded-full bg-fuchsia-600/25 blur-3xl"></div>
  <div class="pointer-events-none absolute -bottom-32 left-1/3 size-80 rounded-full bg-orange-500/15 blur-3xl"></div>
  <div class="relative flex flex-wrap items-center gap-6">
    <LogoMark testid="hero-banner-mark" class="size-20 drop-shadow-[0_0_24px_rgba(255,154,60,0.45)]" />
    <div class="min-w-0 flex-1 space-y-2">
      <h1 data-testid="hero-banner-title"><Wordmark class="text-3xl lg:text-4xl" /></h1>
      <p class="max-w-xl text-sm text-white/70">
        Hot-deploy Luau apps onto the neoc VM, then see everything they hold: code, revisions, key-value and SQL data, queues and logs.
      </p>
    </div>
  </div>
  <div class="relative mt-6 flex flex-wrap gap-2">
    {#if error}<Failure testid="hero-banner-error" error="Cluster unavailable: {error}" variant="onDark" />{/if}
    {#if !nodes && !error}
      {#each [0, 1, 2] as i (i)}<Skeleton data-testid="hero-banner-loading" class="h-9 w-44 bg-white/10" />{/each}
    {/if}
    {#each nodes ?? [] as node (node.name)}
      <NodePill {node} href={clusterHref} testid="node-pill-{node.name}" />
    {/each}
  </div>
</section>
