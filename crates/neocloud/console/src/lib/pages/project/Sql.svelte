<script lang="ts">
  import { IconPlayerPlay, IconTable } from "@tabler/icons-svelte-runes";
  import { Badge } from "$lib/components/ui/badge";
  import { Button } from "$lib/components/ui/button";
  import * as Table from "$lib/components/ui/table";
  import Page from "$lib/components/app/Page.svelte";
  import Surface from "$lib/components/app/Surface.svelte";
  import Failure from "$lib/components/app/Failure.svelte";
  import Empty from "$lib/components/app/Empty.svelte";
  import { api, message } from "$lib/api";

  let { app }: { app: string } = $props();
  type Row = Record<string, unknown>;

  let tables = $state<{ name: string; rows: number }[]>([]);
  let statement = $state("select now()");
  let rows = $state<Row[] | null>(null);
  let affected = $state<number | null>(null);
  let failure = $state<string>();
  let busy = $state(false);
  let ms = $state(0);

  async function loadTables() {
    try {
      const result = await api<{ rows: { name: string; rows: number }[] | null }>(`/api/apps/${app}/sql`, {
        method: "POST",
        json: { sql: "select c.relname as name, (xpath('/row/n/text()', query_to_xml(format('select count(*) as n from %I', c.relname), false, true, '')))[1]::text::bigint as rows from pg_class c join pg_namespace n on n.oid = c.relnamespace where n.nspname = current_schema() and c.relkind = 'r' order by 1" },
      });
      tables = result.rows ?? [];
    } catch { tables = []; }
  }
  $effect(() => { void app; void loadTables(); });

  async function run(sql = statement) {
    busy = true;
    failure = undefined;
    const started = performance.now();
    try {
      const result = await api<{ rows?: Row[] | null; rows_affected?: number }>(`/api/apps/${app}/sql`, { method: "POST", json: { sql } });
      rows = result.rows === undefined ? null : (result.rows ?? []);
      affected = result.rows_affected ?? null;
      ms = Math.round(performance.now() - started);
      await loadTables();
    } catch (e) {
      failure = message(e);
    } finally {
      busy = false;
    }
  }
  function open(name: string) {
    statement = `select * from ${name} limit 100`;
    void run();
  }
  const columns = $derived(rows && rows.length ? Object.keys(rows[0]!) : []);
  const cell = (value: unknown) => (value === null ? "null" : typeof value === "object" ? JSON.stringify(value) : String(value));
</script>

<Page title="SQL" description="The app's own Postgres schema, queried as the app's role (it can't see other apps or the platform). ⌘↵ runs.">
  <div class="grid flex-1 gap-4 lg:grid-cols-[14rem_1fr]">
    <Surface class="p-1">
      <p class="px-2 py-1.5 text-xs font-medium text-muted-foreground">Tables</p>
      {#each tables as table (table.name)}
        <button type="button" class="flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-left text-sm hover:bg-muted" onclick={() => open(table.name)}>
          <IconTable class="size-4 text-muted-foreground" /><span class="truncate font-mono text-xs">{table.name}</span>
          <span class="ml-auto text-[10px] text-muted-foreground">{table.rows}</span>
        </button>
      {/each}
      {#if tables.length === 0}<p class="px-2 py-1.5 text-xs text-muted-foreground">No tables yet.</p>{/if}
    </Surface>
    <div class="flex min-w-0 flex-col gap-3">
      <Surface>
        <textarea bind:value={statement} spellcheck="false" aria-label="SQL"
          onkeydown={(e) => { if ((e.metaKey || e.ctrlKey) && e.key === "Enter") { e.preventDefault(); void run(); } }}
          class="block min-h-32 w-full resize-y bg-transparent p-3 font-mono text-[13px] outline-none"></textarea>
        <div class="flex items-center gap-2 border-t px-3 py-2">
          <Button size="sm" disabled={busy} onclick={() => run()}><IconPlayerPlay /> Run</Button>
          {#if rows}<Badge variant="secondary">{rows.length} row{rows.length === 1 ? "" : "s"}</Badge>{/if}
          {#if affected !== null}<Badge variant="secondary">{affected} affected</Badge>{/if}
          {#if ms}<span class="text-xs text-muted-foreground">{ms} ms</span>{/if}
        </div>
      </Surface>
      <Failure error={failure} />
      {#if rows}
        <Surface class="overflow-auto">
          {#if rows.length === 0}
            <Empty>No rows.</Empty>
          {:else}
            <Table.Root>
              <Table.Header><Table.Row>{#each columns as column (column)}<Table.Head class="font-mono text-xs">{column}</Table.Head>{/each}</Table.Row></Table.Header>
              <Table.Body>
                {#each rows as row, i (i)}
                  <Table.Row>{#each columns as column (column)}<Table.Cell class="max-w-80 truncate font-mono text-xs">{cell(row[column])}</Table.Cell>{/each}</Table.Row>
                {/each}
              </Table.Body>
            </Table.Root>
          {/if}
        </Surface>
      {/if}
    </div>
  </div>
</Page>
