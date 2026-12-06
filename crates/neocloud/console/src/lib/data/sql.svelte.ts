import { api, apiPath } from "./client";
import { useTask } from "./task.svelte";
import type { Row, SqlTable } from "$lib/types";

const TABLES = "select c.relname as name, (xpath('/row/n/text()', query_to_xml(format('select count(*) as n from %I', c.relname), false, true, '')))[1]::text::bigint as rows from pg_class c join pg_namespace n on n.oid = c.relnamespace where n.nspname = current_schema() and c.relkind = 'r' order by 1";

/** The SQL page: the app's tables, and running statements as the app's role. */
export function sqlData(app: () => string) {
  const state = $state({
    tables: [] as SqlTable[],
    statement: "select now()",
    rows: null as Row[] | null,
    affected: null as number | null,
    ms: 0,
  });

  const task = useTask();

  async function loadTables() {
    try {
      const result = await api<{ rows: SqlTable[] | null }>(apiPath`/api/apps/${app()}/sql`, { method: "POST", json: { sql: TABLES } }, {});
      state.tables = Array.isArray(result.rows) ? result.rows : [];
    } catch { state.tables = []; }
  }
  $effect(() => { void app(); void loadTables(); });

  async function run() {
    const started = performance.now();
    await task.run(async () => {
      const result = await api<{ rows?: Row[] | null; rows_affected?: number }>(apiPath`/api/apps/${app()}/sql`, { method: "POST", json: { sql: state.statement } }, {});
      state.rows = result.rows === undefined ? null : Array.isArray(result.rows) ? result.rows : [];
      state.affected = result.rows_affected ?? null;
      state.ms = Math.round(performance.now() - started);
      await loadTables();
    });
  }
  return {
    state,
    run,
    get busy() { return task.busy; },
    get failure() { return task.failure; },
    open(name: string) {
      state.statement = `select * from "${name.replaceAll('"', '""')}" limit 100`;
      void run();
    },
  };
}
