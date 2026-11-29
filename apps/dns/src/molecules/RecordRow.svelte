<!-- @molecule RecordRow — one record in the list: the name (with every name under it, when it answers for those too), the address it answers with, and the button that deletes it -->
<script lang="ts">
  type DnsRecord = VosApp.Dns.Record

  interface Props {
    record: DnsRecord
    /** A call is in flight for it: the button gives way to a spinner. */
    busy?: boolean
    /** Nothing can be removed just now (another change is in flight). */
    disabled?: boolean
    onremove: () => void
  }

  let { record, busy = false, disabled = false, onremove }: Props = $props()

  const id = $derived(`dns-record-${record.id}`)
</script>

<ui-row heading={record.subdomains ? `${record.name} and *.${record.name}` : record.name} subheading={record.address} data-testid={id}>
  <span class="act" slot="trailing">
    {#if busy}
      <ui-spinner label="Deleting {record.name}" data-testid="{id}-busy"></ui-spinner>
    {:else}
      <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <ui-button
        variant="plain"
        square
        destructive
        hit
        {disabled}
        title="Delete {record.name} at {record.address}"
        label="Delete {record.name} at {record.address}"
        onclick={onremove}
        data-testid="{id}-remove"
      >
        <ui-icon slot="icon" name="trash"></ui-icon>
      </ui-button>
    {/if}
  </span>
</ui-row>

<style>
  /* the button and the spinner that stands in for it take the same room */
  .act {
    flex: none;
    width: 44px;
    height: 44px;
    display: grid;
    place-items: center;
  }
</style>
