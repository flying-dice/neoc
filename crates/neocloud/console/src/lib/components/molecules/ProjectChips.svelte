<script lang="ts">
  import { IconClock, IconCode, IconHistory, IconKey, IconLock, IconStack2, IconTable, IconWorld } from "@tabler/icons-svelte-runes";
  import Chip from "../atoms/Chip.svelte";
  import { plural } from "$lib/format";
  import type { Project } from "$lib/types";

  /** What a project holds, as small chips: modules, assets, data, queues, crons, variables, revisions. */
  let { project, testid = "project-chips" }: { project: Project; testid?: string } = $props();
</script>

<div data-testid={testid} class="flex min-h-14 flex-wrap content-start gap-1.5">
  {#if project.modules > 0}<Chip testid="{testid}-modules">{#snippet icon()}<IconCode />{/snippet}{plural(project.modules, "module")}</Chip>{/if}
  {#if project.assets > 0}<Chip testid="{testid}-assets">{#snippet icon()}<IconWorld />{/snippet}{plural(project.assets, "asset")}</Chip>{/if}
  {#if project.kv > 0}<Chip testid="{testid}-kv">{#snippet icon()}<IconKey />{/snippet}{project.kv} KV</Chip>{/if}
  {#if project.tables > 0}<Chip testid="{testid}-tables">{#snippet icon()}<IconTable />{/snippet}{plural(project.tables, "table")}</Chip>{/if}
  {#if project.queues.length > 0}<Chip testid="{testid}-queues">{#snippet icon()}<IconStack2 />{/snippet}{project.queues.join(", ")}</Chip>{/if}
  {#if project.crons.length > 0}<Chip testid="{testid}-crons">{#snippet icon()}<IconClock />{/snippet}{project.crons.length} cron</Chip>{/if}
  {#if project.vars + project.secrets > 0}<Chip testid="{testid}-vars">{#snippet icon()}<IconLock />{/snippet}{project.vars} vars · {project.secrets} secrets</Chip>{/if}
  {#if project.revisions > 1}<Chip testid="{testid}-revisions">{#snippet icon()}<IconHistory />{/snippet}{plural(project.revisions, "revision")}</Chip>{/if}
</div>
