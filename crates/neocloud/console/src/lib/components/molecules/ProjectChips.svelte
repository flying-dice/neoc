<script lang="ts">
  import { IconClock, IconCode, IconHistory, IconKey, IconLock, IconStack2, IconTable, IconWorld } from "@tabler/icons-svelte-runes";
  import Chip from "../atoms/Chip.svelte";
  import { plural } from "$lib/format";
  import type { Project } from "$lib/types";

  /** What a project holds, as small chips: modules, assets, data, queues, crons, variables, revisions. */
  let { project }: { project: Project } = $props();
</script>

<div class="flex min-h-14 flex-wrap content-start gap-1.5">
  {#if project.modules > 0}<Chip>{#snippet icon()}<IconCode />{/snippet}{plural(project.modules, "module")}</Chip>{/if}
  {#if project.assets > 0}<Chip>{#snippet icon()}<IconWorld />{/snippet}{plural(project.assets, "asset")}</Chip>{/if}
  {#if project.kv > 0}<Chip>{#snippet icon()}<IconKey />{/snippet}{project.kv} KV</Chip>{/if}
  {#if project.tables > 0}<Chip>{#snippet icon()}<IconTable />{/snippet}{plural(project.tables, "table")}</Chip>{/if}
  {#if project.queues.length > 0}<Chip>{#snippet icon()}<IconStack2 />{/snippet}{project.queues.join(", ")}</Chip>{/if}
  {#if project.crons.length > 0}<Chip>{#snippet icon()}<IconClock />{/snippet}{project.crons.length} cron</Chip>{/if}
  {#if project.vars + project.secrets > 0}<Chip>{#snippet icon()}<IconLock />{/snippet}{project.vars} vars · {project.secrets} secrets</Chip>{/if}
  {#if project.revisions > 1}<Chip>{#snippet icon()}<IconHistory />{/snippet}{plural(project.revisions, "revision")}</Chip>{/if}
</div>
