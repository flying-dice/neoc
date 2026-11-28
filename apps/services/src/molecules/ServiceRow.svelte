<!-- @molecule ServiceRow — one service in a list: how it is doing in words and a mark, its name and what it is for; a tap looks at it (starting and stopping are the detail's buttons, as an option holds no control) -->
<script lang="ts">
  type Service = VosApp.Services.Service
  import StatusDot from '../atoms/StatusDot.svelte'
  import { stateLabel, toneOf } from '../lib/format'

  interface Props {
    service: Service
    /** It is the one looked at. */
    selected?: boolean
    /** A call is in flight for it: a spinner shows at its end. */
    busy?: boolean
    /** Look at it. */
    onopen: () => void
  }

  let { service, selected = false, busy = false, onopen }: Props = $props()

  const id = $derived(`services-item-${service.label}`)
</script>

<!-- no space between the slotted children and no content in the default slot: a space would stand in for the row's own text -->
<ui-row
  heading={service.label}
  subheading="{stateLabel(service.state)}{service.description ? ` · ${service.description}` : ''}"
  {selected}
  onpress={onopen}
  data-testid={id}
><span slot="leading"><StatusDot tone={toneOf(service.state)} label={stateLabel(service.state)} inverse={selected} /></span>{#if busy}<span class="act" slot="trailing"><ui-spinner label="Working on {service.label}" data-testid="{id}-busy"></ui-spinner></span>{/if}</ui-row>

<style>
  /* the spinner takes the room a button would */
  .act {
    flex: none;
    width: 44px;
    height: 44px;
    display: grid;
    place-items: center;
  }
</style>
