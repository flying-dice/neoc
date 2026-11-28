<!-- @organism RecordList — the names the server answers for, each with the button that deletes it, and the way to add one (a form that is a sheet, which the page opens) -->
<script lang="ts">
  type DnsRecord = VosApp.Dns.Record
  import RecordRow from '../molecules/RecordRow.svelte'
  import { recordsSummary } from '../lib/format'

  interface Props {
    records: readonly DnsRecord[]
    /** A change is in flight: the server is being made again. */
    working?: boolean
    /** Whether a call is in flight for a record. */
    removing: (record: DnsRecord) => boolean
    /** Open the form that adds a name. */
    oncompose: () => void
    onremove: (record: DnsRecord) => void
  }

  let { records, working = false, removing, oncompose, onremove }: Props = $props()

  let section: HTMLElement | undefined

  /** Put the focus on the control with this test id (the one that opened the form, or the neighbour of a deleted name), or on Add Name when it is gone. */
  export function focusOn(testid: string): void {
    const find = (id: string): HTMLElement | null | undefined => section?.querySelector<HTMLElement>(`[data-testid="${id}"]`)
    const target = find(testid) ?? find('dns-add')
    if (target && 'focusRow' in target) (target as HTMLElement & { focusRow(): void }).focusRow()
    else target?.shadowRoot?.querySelector('button')?.focus()
  }
</script>

<section class="records" aria-label="Names" bind:this={section}>
  {#if records.length > 0}
    <p class="summary" data-testid="dns-records-summary">{recordsSummary(records.length)}</p>
    <ui-list variant="inset" label="Names" data-testid="dns-records">
      <ui-section>
        {#each records as record (record.id)}
          <RecordRow {record} busy={removing(record)} disabled={working} onremove={() => onremove(record)} />
        {/each}
        <ui-row heading="Add Name…" action tappable onpress={oncompose} data-testid="dns-add"></ui-row>
      </ui-section>
    </ui-list>
  {:else}
    <ui-empty-state
      icon="network"
      heading="No Names"
      message="Give a machine of your network a name, like nas.home, and the server answers with its address."
      data-testid="dns-empty"
    >
      <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <ui-button slot="action" variant="filled" hit onclick={oncompose} data-testid="dns-add">Add Name…</ui-button>
    </ui-empty-state>
  {/if}
</section>

<style>
  .records {
    box-sizing: border-box;
    height: 100%;
    overflow-y: auto;
    --list-inset: 16px;
    padding: 4px 0 16px;
    /* a control the focus scrolls into view keeps its ring inside the box */
    scroll-padding: 16px;
  }
  .summary {
    margin: 0;
    padding: 4px 16px 8px;
    font: var(--type-footnote);
    letter-spacing: var(--tracking-footnote);
    color: var(--label-secondary);
  }
</style>
