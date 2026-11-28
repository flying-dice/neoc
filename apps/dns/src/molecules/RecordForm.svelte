<!-- @molecule RecordForm — the next record as it is typed, as a sheet of iPadOS is: Cancel, New Name and Add in its bar, then a row each for the name, the address and whether every name under it answers too, and what is wrong with them in the footer under the rows; Add cannot be pressed until there is something right to add, Escape is Cancel, and the first field has the focus when it opens -->
<script lang="ts">
  import { onMount } from 'svelte'
  import type { Problems, RecordDraft } from '../lib/dns.svelte'

  interface Props {
    /** What is typed so far. */
    draft: RecordDraft
    /** What is wrong with each field as it is typed. */
    problems: Problems<'name' | 'address'>
    /** The backend's word on the record that was sent and not added (the name has that address already). */
    refused?: string | null
    /** A call is in flight: nothing more is added until it is answered. */
    busy?: boolean
    ondraft: (change: Partial<RecordDraft>) => void
    onadd: () => void
    /** Cancel, or Escape: the page leaves the form, or asks first when something was typed. */
    oncancel: () => void
  }

  let { draft, problems, refused = null, busy = false, ondraft, onadd, oncancel }: Props = $props()

  const valueOf = (e: Event): string => (e.currentTarget as unknown as { value: string }).value
  // there is something to add, and nothing wrong with it: only then can Add be pressed
  const ready = $derived(draft.name.trim() !== '' && draft.address.trim() !== '' && problems.name === null && problems.address === null)

  // A field says what is wrong with it once the person has left it, not while they are still typing the first half
  // of an address; from then on it follows what is typed.
  let left = $state({ name: false, address: false })
  $effect(() => {
    // the fields were emptied (the record was added): the next one starts quiet
    if (draft.name === '' && draft.address === '') left = { name: false, address: false }
  })
  const nameProblem = $derived(left.name ? problems.name : null)
  const addressProblem = $derived(left.address ? problems.address : null)
  // one footer for the rows: the first thing that is wrong, top to bottom, then what the backend refused
  const problem = $derived(nameProblem ?? addressProblem ?? refused)

  // the focus goes into the form when it opens: to its first field, once the kit has drawn it
  let first = $state<(HTMLElement & { updateComplete: Promise<unknown> }) | undefined>()
  const focusFirst = async (): Promise<void> => {
    await first?.updateComplete
    first?.shadowRoot?.querySelector('input')?.focus()
  }
  onMount(() => void focusFirst())
  // Add is dimmed while the server is made again, which drops the focus to the page: when the answer is a refusal
  // the form stays, and the focus goes back into it
  let wasBusy = false
  $effect(() => {
    if (wasBusy && !busy) void focusFirst()
    wasBusy = busy
  })
</script>

<!-- Escape is Cancel while the focus is in the form (a modal's own Escape, the sheet's, is not in it) -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<form
  class="record"
  novalidate
  aria-label="New Name"
  data-testid="dns-form"
  onkeydown={(e) => {
    if (e.key === 'Escape' && !e.isComposing && !e.defaultPrevented) {
      e.preventDefault()
      oncancel()
    }
  }}
  onsubmit={(e) => {
    e.preventDefault()
    // Return in a field: what is wrong is said now
    left = { name: true, address: true }
    if (ready && !busy) onadd()
  }}
>
  <header class="bar">
    <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <ui-button id="dns-cancel" variant="plain" bar hit onclick={oncancel} data-testid="dns-record-cancel">Cancel</ui-button>
    <h1>New Name</h1>
    <span class="end">
      {#if busy}<ui-spinner label="Adding the name" data-testid="dns-record-busy"></ui-spinner>{/if}
      <ui-button type="submit" variant="plain" bar confirm hit disabled={!ready || busy} data-testid="dns-record-add">Add</ui-button>
    </span>
  </header>
  <div class="fields">
  <ui-list variant="inset" label="A new name">
    <ui-section
      footer={problem ?? 'The server answers for the name with the address.'}
      footer-tone={problem ? 'error' : 'note'}
      data-testid="dns-record-form"
    >
      <ui-row>
        <span class="key">Name</span>
        <ui-text-field
          variant="bare"
          label="Name"
          description={nameProblem ?? undefined}
          placeholder="nas.home"
          inputmode="url"
          autocomplete="off"
          autocapitalize="off"
          enterkeyhint="next"
          maxlength={253}
          bind:this={first}
          invalid={nameProblem !== null}
          value={draft.name}
          oninput={(e) => ondraft({ name: valueOf(e) })}
          onfocusout={() => (left.name = true)}
          data-testid="dns-record-name"
        ></ui-text-field>
      </ui-row>
      <ui-row>
        <span class="key">Address</span>
        <ui-text-field
          variant="bare"
          label="Address"
          description={(addressProblem ?? refused) || undefined}
          placeholder="192.168.1.10"
          autocomplete="off"
          autocapitalize="off"
          enterkeyhint="done"
          maxlength={45}
          invalid={addressProblem !== null || (nameProblem === null && refused !== null)}
          value={draft.address}
          oninput={(e) => ondraft({ address: valueOf(e) })}
          onfocusout={() => (left.address = true)}
          data-testid="dns-record-address"
        ></ui-text-field>
      </ui-row>
      <ui-row heading="Every Name Under It" subheading={draft.name.trim() === '' ? undefined : `*.${draft.name.trim().toLowerCase()}`}>
        <ui-toggle
          slot="trailing"
          label="Every name under it answers too"
          checked={draft.subdomains}
          onchange={(e) => ondraft({ subdomains: e.detail.checked })}
          data-testid="dns-record-subdomains"
        ></ui-toggle>
      </ui-row>
    </ui-section>
  </ui-list>
  </div>
</form>

<style>
  .record {
    box-sizing: border-box;
    height: 100%;
    /* the top clears the window's grabber, which the shell draws over the frame */
    padding-top: 28px;
    display: flex;
    flex-direction: column;
  }
  .bar {
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    align-items: center;
    gap: 8px;
    /* a bar item draws 4px inside its box: 12 + 4 keeps its text 16 from the edge */
    padding: 0 12px 8px;
    border-bottom: 1px solid var(--separator);
  }
  .bar > ui-button:first-child {
    justify-self: start;
  }
  .end {
    justify-self: end;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  h1 {
    margin: 0;
    min-width: 0;
    font: var(--type-headline);
    letter-spacing: var(--tracking-body);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .fields {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    --list-inset: 16px;
    padding: 16px 0;
    /* a field the focus scrolls into view keeps its ring inside the box */
    scroll-padding: 16px;
  }
  ui-section {
    margin-bottom: 0;
  }
  ui-row {
    --row-gap: 12px;
  }
  .key {
    flex: none;
    width: 5.5em;
  }
  ui-text-field {
    flex: 1;
    min-width: 0;
  }
</style>
