<!-- @molecule ContainerRow — one container in a list: how it is doing, its name, image and Docker's words for it, its published ports, and the button that starts or stops it; a tap on the rest looks at it -->
<script lang="ts">
  type Container = VosApp.Containers.Container
  import { StateDot } from '@vos/docker'
  import { imageLabel, isUp, stateLabel, toneOf } from '../lib/format'

  interface Props {
    container: Container
    /** A call is in flight for it: the button gives way to a spinner. */
    busy?: boolean
    /** Look at it. */
    onopen: () => void
    /** Stop it when it is going, start it when it is not. */
    ontoggle: () => void
  }

  let { container, busy = false, onopen, ontoggle }: Props = $props()

  const id = $derived(`containers-item-${container.name}`)
  const up = $derived(isUp(container))
</script>

<!-- the row's children are written with no space between them: a space would stand in for its text -->
<ui-row
  tappable
  label={[container.name, `${imageLabel(container.image)} · ${container.status || stateLabel(container.state)}`, ...(container.ports.length > 0 ? [container.ports.join(', ')] : [])].join(' ')}
  onpress={onopen}
  data-testid={id}
>
  <span slot="leading"><StateDot tone={toneOf(container.state)} label={stateLabel(container.state)} /></span><span class="text"
    ><span class="name">{container.name}</span><span class="about">{imageLabel(container.image)} · {container.status || stateLabel(container.state)}</span>{#if container.ports.length > 0}<span class="about" data-testid="{id}-ports">{container.ports.join(', ')}</span>{/if}</span
  >{#if busy}<ui-spinner slot="trailing" label="Working on {container.name}" data-testid="{id}-busy"></ui-spinner>{:else}<!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <ui-button
      slot="trailing"
      variant="plain"
      square
      hit
      label="{up ? 'Stop' : 'Start'} {container.name}"
      onclick={ontoggle}
      data-testid="{id}-{up ? 'stop' : 'start'}"
    >
      <ui-icon slot="icon" name={up ? 'stop' : 'play'}></ui-icon>
    </ui-button>{/if}
</ui-row>

<style>
  /* the row's own text is under its tap: the tap goes through to the row */
  .text {
    pointer-events: none;
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .name {
    font: var(--type-body);
    letter-spacing: var(--tracking-body);
    color: var(--label);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .about {
    font: var(--type-subheadline);
    letter-spacing: var(--tracking-subheadline);
    color: var(--label-secondary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
