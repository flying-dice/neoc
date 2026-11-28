<!-- @organism ContainerList — the containers that are shown, each with the button that starts or stops it, and the button that makes a new one; for a Compose stack, also where it came from and the buttons that act on all of it -->
<script lang="ts">
  type Container = VosApp.Containers.Container
  type Stack = VosApp.Containers.Stack
  import ContainerRow from '../molecules/ContainerRow.svelte'
  import SectionBar from '../molecules/SectionBar.svelte'
  import type { Action } from '../lib/containers.svelte'
  import { runningSummary } from '../lib/format'

  interface Props {
    /** The name of what is shown. */
    title: string
    containers: readonly Container[]
    /** The stack that is shown, when one is: it can be acted on as a whole. */
    stack?: Stack
    /** A call is in flight for the stack. */
    stackBusy?: boolean
    /** Whether a call is in flight for a container. */
    busy: (container: Container) => boolean
    /** Show the way back to the stacks (a window too narrow for both). */
    back?: boolean
    onopen: (container: Container) => void
    /** Stop a container that is going, start one that is not. */
    ontoggle: (container: Container) => void
    onstack?: (stack: Stack, action: Action) => void
    onback?: () => void
    /** Make a new container: the form. */
    onnew?: () => void
  }

  let { title, containers, stack, stackBusy = false, busy, back = false, onopen, ontoggle, onstack, onback, onnew }: Props = $props()

  // taking a stack down removes its containers: the name of the stack the person has been asked about
  let asking = $state<string | null>(null)
  const confirming = $derived(stack !== undefined && asking === stack.name)
</script>

<section class="list" aria-label={title}>
  <SectionBar
    {title}
    summary={runningSummary(containers)}
    detail={stack?.folder || undefined}
    {back}
    backName="Stacks"
    backLabel="Back to the stacks"
    {onback}
  >
    {#if onnew}
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <ui-button variant="plain" square hit label="New container" onclick={onnew} data-testid="containers-new">
        <ui-icon slot="icon" name="plus"></ui-icon>
      </ui-button>
    {/if}
  </SectionBar>
  {#if stack}
    <div class="actions" data-testid="containers-stack-actions">
      {#if stackBusy}
        <ui-spinner label="Working on {stack.name}" data-testid="containers-stack-busy"></ui-spinner>
      {/if}
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <ui-button
        variant="gray"
        size="small"
        hit
        disabled={stackBusy || stack.running === stack.total}
        onclick={() => onstack?.(stack, 'start')}
        data-testid="containers-stack-start"
      >
        <ui-icon slot="icon" name="play"></ui-icon>
        Start
      </ui-button>
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <ui-button
        variant="gray"
        size="small"
        hit
        disabled={stackBusy || stack.running === 0}
        onclick={() => onstack?.(stack, 'stop')}
        data-testid="containers-stack-stop"
      >
        <ui-icon slot="icon" name="stop"></ui-icon>
        Stop
      </ui-button>
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <ui-button variant="gray" size="small" hit disabled={stackBusy} onclick={() => onstack?.(stack, 'restart')} data-testid="containers-stack-restart">
        Restart
      </ui-button>
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <ui-button
        class="remove"
        variant="plain"
        size="small"
        destructive
        hit
        disabled={stackBusy || confirming}
        onclick={() => (asking = stack.name)}
        data-testid="containers-stack-remove"
      >
        Remove
      </ui-button>
    </div>
    {#if confirming}
      <ui-alert
        open
        destructive
        action-label="Remove"
        heading="Remove “{stack.name}”?"
        message="Its containers and networks are removed, running or not. Its volumes stay."
        data-testid="containers-stack-confirm"
        oncancel={() => (asking = null)}
        onconfirm={() => {
          asking = null
          onstack?.(stack, 'remove')
        }}
      ></ui-alert>
    {/if}
  {/if}
  <div class="scroll">
    {#if containers.length > 0}
      <ui-list variant="plain" label={title} data-testid="containers-items">
        <ui-section>
          {#each containers as container (container.id)}
            <ContainerRow {container} busy={busy(container)} onopen={() => onopen(container)} ontoggle={() => ontoggle(container)} />
          {/each}
        </ui-section>
      </ui-list>
    {:else}
      <ui-empty-state
        icon="rectangle.stack"
        heading="No Containers"
        message="Docker has none yet. Make one with the + button, or with docker run or docker compose up."
        data-testid="containers-empty"
      ></ui-empty-state>
    {/if}
  </div>
</section>

<style>
  .list {
    box-sizing: border-box;
    min-width: 0;
    height: 100%;
    /* the top clears the window's grabber, which the shell draws over the frame */
    padding-top: 28px;
    display: flex;
    flex-direction: column;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    padding: 0 16px 8px;
  }
  .actions :global(.remove) {
    margin-inline-start: auto;
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    --list-inset: 16px;
    /* a control the focus scrolls into view keeps its ring inside the box */
    scroll-padding: 16px;
  }
</style>
