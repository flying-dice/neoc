<!-- @organism NetworkForm — the form a network is made in: its name and driver, its subnet and gateway, whether it is internal or attachable, its labels, and why the backend refused it -->
<script lang="ts">
  import EntryRow from '../molecules/EntryRow.svelte'
  import FormSheet from '../molecules/FormSheet.svelte'
  import { watching } from '../lib/changed'
  import type { NetworkDraft, ObjectForm } from '../lib/resources.svelte'
  import { blankEntry } from '../lib/spec'

  interface Props {
    form: ObjectForm<NetworkDraft>
    savable: boolean
    onsave: () => void
    oncancel: () => void
  }

  let { form = $bindable(), savable, onsave, oncancel }: Props = $props()

  const valueOf = (e: Event): string => (e.currentTarget as unknown as { value: string }).value
  const saving = $derived(form.saving)
  const changed = watching(() => form.draft)
  const DRIVERS = [
    { value: 'bridge', label: 'bridge' },
    { value: 'overlay', label: 'overlay' },
    { value: 'macvlan', label: 'macvlan' },
    { value: 'ipvlan', label: 'ipvlan' }
  ]
</script>

<FormSheet
  label="New Network"
  testid="containers-network-form"
  title="New Network"
  confirm="Create"
  {savable}
  {saving}
  changed={changed()}
  {onsave}
  {oncancel}
>
  {#if form.failure}
    <ui-banner tone="error" data-testid="containers-network-form-failure">{form.failure}</ui-banner>
  {/if}
  <ui-list variant="inset" label="The network">
    <ui-section header="Network" footer="bridge joins containers on this machine; overlay, those of a swarm; macvlan and ipvlan put them on the machine’s own network.">
      <ui-row>
        <span class="key">Name</span>
        <ui-text-field
          label="Name"
          placeholder="backend"
          autocapitalize="off"
          autocomplete="off"
          maxlength={128}
          variant="bare"
          disabled={saving}
          value={form.draft.name}
          oninput={(e: Event) => (form.draft.name = valueOf(e))}
          data-testid="containers-network-form-name"
        ></ui-text-field>
      </ui-row>
      <ui-row>
        <span class="key">Driver</span>
        <ui-picker
          label="Driver"
          options={DRIVERS}
          value={form.draft.driver}
          variant="bare"
          disabled={saving}
          onchange={(e) => (form.draft.driver = e.detail.value)}
          data-testid="containers-network-form-driver"
        ></ui-picker>
      </ui-row>
    </ui-section>
    <ui-section header="Addresses" footer="Empty for addresses Docker chooses. A gateway is an address in the subnet.">
      <ui-row>
        <span class="key">Subnet</span>
        <ui-text-field
          class="mono"
          label="Subnet"
          placeholder="172.30.0.0/16"
          autocapitalize="off"
          autocomplete="off"
          maxlength={64}
          variant="bare"
          disabled={saving}
          value={form.draft.subnet}
          oninput={(e: Event) => (form.draft.subnet = valueOf(e))}
          data-testid="containers-network-form-subnet"
        ></ui-text-field>
      </ui-row>
      <ui-row>
        <span class="key">Gateway</span>
        <ui-text-field
          class="mono"
          label="Gateway"
          placeholder="172.30.0.1"
          autocapitalize="off"
          autocomplete="off"
          maxlength={64}
          variant="bare"
          disabled={saving}
          value={form.draft.gateway}
          oninput={(e: Event) => (form.draft.gateway = valueOf(e))}
          data-testid="containers-network-form-gateway"
        ></ui-text-field>
      </ui-row>
    </ui-section>
    <ui-section footer="An internal network’s containers reach each other, and not the world. An attachable one can be joined by a container started by hand, as a swarm’s can.">
      <ui-row heading="Internal">
        <ui-toggle
          slot="trailing"
          label="Internal"
          checked={form.draft.internal}
          disabled={saving}
          onchange={(e) => (form.draft.internal = e.detail.checked)}
          data-testid="containers-network-form-internal"
        ></ui-toggle>
      </ui-row>
      <ui-row heading="Attachable">
        <ui-toggle
          slot="trailing"
          label="Attachable"
          checked={form.draft.attachable}
          disabled={saving}
          onchange={(e) => (form.draft.attachable = e.detail.checked)}
          data-testid="containers-network-form-attachable"
        ></ui-toggle>
      </ui-row>
    </ui-section>
    <ui-section header="Labels" data-testid="containers-network-form-labels">
      {#each form.draft.labels as entry, i (entry.key)}
        <EntryRow
          bind:entry={form.draft.labels[i]!}
          kind="Label"
          placeholder="com.example.key"
          disabled={saving}
          testid="containers-network-form-label-{i}"
          onremove={() => (form.draft.labels = form.draft.labels.filter((e) => e.key !== entry.key))}
        />
      {/each}
      <ui-row
        heading="Add Label"
        action
        tappable
        disabled={saving}
        onpress={() => form.draft.labels.push(blankEntry())}
        data-testid="containers-network-form-add-label"
      ></ui-row>
    </ui-section>
  </ui-list>
</FormSheet>

<style>
  .mono {
    font-family: var(--font-mono);
  }
  ui-row {
    --row-gap: 12px;
  }
  .key {
    flex: none;
    width: 5em;
  }
  ui-text-field,
  ui-picker {
    flex: 1;
    min-width: 0;
  }
</style>
