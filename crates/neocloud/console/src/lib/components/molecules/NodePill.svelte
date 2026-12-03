<script lang="ts">
  import { IconServer2 } from "@tabler/icons-svelte-runes";
  import { mib, plural } from "$lib/format";
  import type { NodeView } from "$lib/types";

  /** A node on the dark hero banner: its health, its name, what it has loaded. Links to the cluster page. */
  let { node, href, testid = "node-pill" }: { node: NodeView; href: string; testid?: string } = $props();
</script>

<a data-testid={testid} data-healthy={node.healthy} {href} class="flex items-center gap-2 rounded-lg border border-white/10 bg-white/5 px-3 py-1.5 text-xs backdrop-blur transition hover:bg-white/10">
  <span class="size-2 rounded-full {node.healthy ? 'bg-emerald-400 shadow-[0_0_8px_var(--color-emerald-400)]' : 'bg-red-400'}"></span>
  <IconServer2 class="size-3.5 text-white/60" />
  <span class="font-medium">{node.name}</span>
  <span class="text-white/60">{plural(node.apps.length, "app")} loaded · {mib(node.memory_bytes)}</span>
</a>
