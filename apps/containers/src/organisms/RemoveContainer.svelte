<!-- @organism RemoveContainer — the question before a container is removed: what goes with it (a running one only when forced, its anonymous volumes when asked), that Compose makes a stack's container again, and why Docker refused -->
<script lang="ts">
  import type { Removal } from '../lib/containers.svelte'
  import { imageLabel, isUp } from '../lib/format'
  import FormSheet from '../molecules/FormSheet.svelte'

  interface Props {
    removal: Removal
    onremove: () => void
    oncancel: () => void
  }

  let { removal = $bindable(), onremove, oncancel }: Props = $props()

  const container = $derived(removal.container)
  const up = $derived(isUp(container))
  // Docker removes a running container only when forced: the button waits for that choice
  const ready = $derived(!removal.busy && (!up || removal.force))
</script>

<FormSheet
  label="Remove {container.name}"
  testid="containers-remove"
  title="Remove {container.name}?"
  saving={removal.busy}
  {oncancel}
>
  {#if removal.failure}
    <ui-banner tone="error" data-testid="containers-remove-failure">{removal.failure}</ui-banner>
  {/if}
  <ui-list variant="inset" label="What goes with it">
    <ui-section
      header="Container"
      footer={container.stack
        ? `It is the ${container.service} service of the Compose stack ${container.stack}. Compose makes it again on the next docker compose up.`
        : 'Removing it cannot be undone. Its named volumes stay.'}
      data-testid="containers-remove-about"
    >
      <ui-row heading={container.name} subheading={imageLabel(container.image)} value={up ? 'Running' : 'Stopped'}></ui-row>
    </ui-section>
    {#if up}
      <ui-section footer="Docker removes a running container only when it is forced, and kills it first.">
        <ui-row heading="Remove it while it runs">
          <ui-toggle
            slot="trailing"
            label="Remove it while it runs"
            checked={removal.force}
            disabled={removal.busy}
            onchange={(e) => (removal.force = e.detail.checked)}
            data-testid="containers-remove-force"
          ></ui-toggle>
        </ui-row>
      </ui-section>
    {/if}
    <ui-section footer="The volumes Docker made for it alone, without a name. Named volumes always stay.">
      <ui-row heading="Remove its anonymous volumes">
        <ui-toggle
          slot="trailing"
          label="Remove its anonymous volumes"
          checked={removal.volumes}
          disabled={removal.busy}
          onchange={(e) => (removal.volumes = e.detail.checked)}
          data-testid="containers-remove-volumes"
        ></ui-toggle>
      </ui-row>
    </ui-section>
    <ui-section>
      <ui-row
        heading="Remove {container.name}"
        destructive
        tappable
        disabled={!ready}
        onpress={onremove}
        data-testid="containers-remove-confirm"
      ></ui-row>
    </ui-section>
  </ui-list>
</FormSheet>
