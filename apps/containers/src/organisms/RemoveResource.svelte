<!-- @organism RemoveResource — the question before an image, a volume or a network is removed: what it is, which containers use it and what Docker does about them (an image only when forced, a volume not while one uses it), and why it was refused -->
<script lang="ts">
  import type { Dropping } from '../lib/resources.svelte'
  import { listed } from '../lib/format'
  import FormSheet from '../molecules/FormSheet.svelte'

  interface Props {
    removal: Dropping
    onremove: () => void
    oncancel: () => void
  }

  let { removal = $bindable(), onremove, oncancel }: Props = $props()

  const used = $derived(removal.users.length > 0)
  const they = $derived(listed(removal.users))
  // what goes with it, and what Docker does about the containers that use it
  const about = $derived.by((): string => {
    if (removal.kind === 'image') {
      return used
        ? `Made from it: ${they}. Docker removes an image a container was made from only when it is forced, and never one a running container was made from.`
        : 'Its names and its layers go. Docker pulls it again when a container needs it.'
    }
    if (removal.kind === 'volume') {
      return used
        ? `${they} ${removal.users.length === 1 ? 'uses' : 'use'} it: Docker removes a volume only once no container uses it, running or not.`
        : 'The data in it is deleted with it. This cannot be undone.'
    }
    return used
      ? `On it: ${they}. Docker removes a network only once no running container is on it.`
      : 'No container is on it. Removing it cannot be undone.'
  })
  // an image a container was made from waits for force; a volume a container uses cannot be removed at all
  const blocked = $derived(removal.kind === 'volume' && used)
  const ready = $derived(!removal.busy && !blocked && (removal.kind !== 'image' || !used || removal.force))
  const noun = $derived(removal.kind === 'image' ? 'Image' : removal.kind === 'volume' ? 'Volume' : 'Network')
</script>

<FormSheet
  label="Remove {removal.name}"
  testid="containers-remove-resource"
  title="Remove {removal.name}?"
  saving={removal.busy}
  {oncancel}
>
  {#if removal.failure}
    <ui-banner tone="error" data-testid="containers-remove-resource-failure">{removal.failure}</ui-banner>
  {/if}
  <ui-list variant="inset" label="What goes">
    <ui-section header={noun} footer={about} data-testid="containers-remove-resource-about">
      <ui-row heading={removal.name} subheading={removal.about} value={used ? `${removal.users.length} using it` : 'Unused'}></ui-row>
    </ui-section>
    {#if removal.kind === 'image' && used}
      <ui-section footer="Its names go, and the image with them; the containers made from it stay, by its id.">
        <ui-row heading="Remove it though containers were made from it">
          <ui-toggle
            slot="trailing"
            label="Remove it though containers were made from it"
            checked={removal.force}
            disabled={removal.busy}
            onchange={(e) => (removal.force = e.detail.checked)}
            data-testid="containers-remove-resource-force"
          ></ui-toggle>
        </ui-row>
      </ui-section>
    {/if}
    <ui-section>
      <ui-row
        heading={removal.kind === 'volume' ? `Delete ${removal.name} and its data` : `Remove ${removal.name}`}
        destructive
        tappable
        disabled={!ready}
        onpress={onremove}
        data-testid="containers-remove-resource-confirm"
      ></ui-row>
    </ui-section>
  </ui-list>
</FormSheet>
