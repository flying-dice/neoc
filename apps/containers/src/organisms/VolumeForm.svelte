<!-- @organism VolumeForm — the sheet a volume is made in: its name, the driver that keeps it and its labels, and why the backend refused it -->
<script lang="ts">
  import EntryRow from '../molecules/EntryRow.svelte'
  import FormSheet from '../molecules/FormSheet.svelte'
  import { watching } from '../lib/changed'
  import type { ObjectForm, VolumeDraft } from '../lib/resources.svelte'
  import { blankEntry } from '../lib/spec'

  interface Props {
    form: ObjectForm<VolumeDraft>
    savable: boolean
    onsave: () => void
    oncancel: () => void
  }

  let { form = $bindable(), savable, onsave, oncancel }: Props = $props()

  const valueOf = (e: Event): string => (e.currentTarget as unknown as { value: string }).value
  const saving = $derived(form.saving)
  const changed = watching(() => form.draft)
</script>

<FormSheet
  label="New Volume"
  testid="containers-volume-form"
  title="New Volume"
  confirm="Create"
  {savable}
  {saving}
  changed={changed()}
  {onsave}
  {oncancel}
>
  {#if form.failure}
    <ui-banner tone="error" data-testid="containers-volume-form-failure">{form.failure}</ui-banner>
  {/if}
  <ui-list variant="inset" label="The volume">
    <ui-section header="Volume" footer="Without a name, Docker makes one up. Docker’s own driver, local, keeps the data on the machine Docker runs on.">
      <ui-row>
        <span class="key">Name</span>
        <ui-text-field
          label="Name"
          placeholder="Optional"
          autocapitalize="off"
          autocomplete="off"
          maxlength={128}
          variant="bare"
          disabled={saving}
          value={form.draft.name}
          oninput={(e: Event) => (form.draft.name = valueOf(e))}
          data-testid="containers-volume-form-name"
        ></ui-text-field>
      </ui-row>
      <ui-row>
        <span class="key">Driver</span>
        <ui-text-field
          label="Driver"
          placeholder="local"
          autocapitalize="off"
          autocomplete="off"
          maxlength={128}
          variant="bare"
          disabled={saving}
          value={form.draft.driver}
          oninput={(e: Event) => (form.draft.driver = valueOf(e))}
          data-testid="containers-volume-form-driver"
        ></ui-text-field>
      </ui-row>
    </ui-section>
    <ui-section header="Labels" data-testid="containers-volume-form-labels">
      {#each form.draft.labels as entry, i (entry.key)}
        <EntryRow
          bind:entry={form.draft.labels[i]!}
          kind="Label"
          placeholder="com.example.key"
          disabled={saving}
          testid="containers-volume-form-label-{i}"
          onremove={() => (form.draft.labels = form.draft.labels.filter((e) => e.key !== entry.key))}
        />
      {/each}
      <ui-row
        heading="Add Label"
        action
        tappable
        disabled={saving}
        onpress={() => form.draft.labels.push(blankEntry())}
        data-testid="containers-volume-form-add-label"
      ></ui-row>
    </ui-section>
  </ui-list>
</FormSheet>

<style>
  ui-row {
    --row-gap: 12px;
  }
  .key {
    flex: none;
    width: 5em;
  }
  ui-text-field {
    flex: 1;
    min-width: 0;
  }
</style>
