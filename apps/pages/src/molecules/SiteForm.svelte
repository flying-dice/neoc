<!-- @molecule SiteForm — a site as it is typed, a new one or one being changed, as a sheet of iPadOS is: Cancel, the title and Add (or Save) in its bar, then a row each for what it is called, the folder its files are in, a port of its own and the hostnames it answers to, and what is wrong with them in the footer under the rows; a site being changed has Remove Site under them. Save cannot be pressed until there is something right to save, Escape is Cancel, and the first field has the focus when it opens -->
<script lang="ts">
  import { onMount } from 'svelte'
  import { portProblem, type SiteField } from '../lib/format'
  import type { SiteDraft } from '../lib/pages.svelte'

  interface Props {
    /** What is typed so far. */
    draft: SiteDraft
    /** A new site is typed, not one of the list. */
    adding?: boolean
    /** The port the sites with hostnames share, for the words under the rows. */
    sharedPort: number
    /** A site can be sent: what it needs is typed, and nothing in it is wrong. */
    ready: boolean
    /** The backend's word on the site that was sent and not saved. */
    refused?: string | null
    /** The field of the site the refusal is about, when its words say. */
    refusedField?: SiteField | null
    /** A call is in flight: nothing is saved until it is answered. */
    busy?: boolean
    ondraft: (change: Partial<SiteDraft>) => void
    onsave: () => void
    /** Cancel, or Escape: the page leaves the form, or asks first when something was changed. */
    oncancel: () => void
    /** Stop hosting the site being changed. */
    onremove: () => void
  }

  let { draft, adding = false, sharedPort, ready, refused = null, refusedField = null, busy = false, ondraft, onsave, oncancel, onremove }: Props = $props()

  const valueOf = (e: Event): string => (e.currentTarget as unknown as { value: string }).value

  // The port is a few digits: what is wrong with it is said as it is typed. Then what the backend refused, in the same footer.
  const portSaid = $derived(portProblem(draft.port))
  const problem = $derived(portSaid ?? refused)
  const invalid = (field: SiteField): boolean => (field === 'port' && portSaid !== null) || (portSaid === null && refused !== null && refusedField === field)
  const describe = (field: SiteField): string | undefined => (invalid(field) ? (problem ?? undefined) : undefined)
  const note = $derived(
    `A site is on a port of its own, like 8081, or answers to hostnames, apart by commas, or both. Hostnames are asked for on port ${sharedPort} and must lead to this machine. The folder is read, and nothing in it is changed.`
  )

  // the focus goes into the form when it opens: to its first field, once the kit has drawn it
  let first = $state<(HTMLElement & { updateComplete: Promise<unknown> }) | undefined>()
  onMount(async () => {
    await first?.updateComplete
    first?.shadowRoot?.querySelector('input')?.focus()
  })
</script>

<!-- Escape is Cancel while the focus is in the form (a modal's own Escape, the sheet's, is not in it) -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<form
  class="site"
  novalidate
  aria-label={adding ? 'New Site' : 'Edit Site'}
  data-testid="pages-form"
  onkeydown={(e) => {
    if (e.key === 'Escape' && !e.isComposing && !e.defaultPrevented) {
      e.preventDefault()
      oncancel()
    }
  }}
  onsubmit={(e) => {
    e.preventDefault()
    if (ready && !busy) onsave()
  }}
>
  <header class="bar">
    <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <ui-button id="pages-cancel" variant="plain" bar hit disabled={busy} onclick={oncancel} data-testid="pages-site-cancel">Cancel</ui-button>
    <h1>{adding ? 'New Site' : 'Edit Site'}</h1>
    <span class="end">
      {#if busy}<ui-spinner label="Saving the site" data-testid="pages-site-busy"></ui-spinner>{/if}
      <ui-button type="submit" variant="plain" bar confirm hit disabled={!ready} data-testid="pages-site-save">{adding ? 'Add' : 'Save'}</ui-button>
    </span>
  </header>
  <div class="fields">
    <ui-list variant="inset" label="The site">
      <ui-section footer={problem ?? note} footer-tone={problem ? 'error' : 'note'} data-testid="pages-site-form">
        <ui-row>
          <span class="key">Name</span>
          <ui-text-field
            variant="bare"
            label="Name"
            description={describe('name')}
            placeholder="Blog"
            autocomplete="off"
            enterkeyhint="next"
            maxlength={80}
            invalid={invalid('name')}
            bind:this={first}
            value={draft.name}
            oninput={(e) => ondraft({ name: valueOf(e) })}
            data-testid="pages-site-name"
          ></ui-text-field>
        </ui-row>
        <ui-row>
          <span class="key">Folder</span>
          <ui-text-field
            variant="bare"
            label="Folder"
            description={describe('folder')}
            placeholder="/Users/me/Sites/blog"
            autocomplete="off"
            autocapitalize="off"
            spellcheck="false"
            enterkeyhint="next"
            maxlength={1024}
            invalid={invalid('folder')}
            value={draft.folder}
            oninput={(e) => ondraft({ folder: valueOf(e) })}
            data-testid="pages-site-folder"
          ></ui-text-field>
        </ui-row>
        <ui-row>
          <span class="key">Port</span>
          <ui-text-field
            variant="bare"
            label="Port"
            description={describe('port')}
            placeholder="None"
            inputmode="numeric"
            autocomplete="off"
            enterkeyhint="next"
            maxlength={5}
            invalid={invalid('port')}
            value={draft.port}
            oninput={(e) => ondraft({ port: valueOf(e) })}
            data-testid="pages-site-port"
          ></ui-text-field>
        </ui-row>
        <ui-row>
          <span class="key">Hostnames</span>
          <ui-text-field
            variant="bare"
            label="Hostnames"
            description={describe('hostnames')}
            placeholder="blog.home"
            inputmode="url"
            autocomplete="off"
            autocapitalize="off"
            spellcheck="false"
            enterkeyhint="done"
            maxlength={600}
            invalid={invalid('hostnames')}
            value={draft.hostnames}
            oninput={(e) => ondraft({ hostnames: valueOf(e) })}
            data-testid="pages-site-hostnames"
          ></ui-text-field>
        </ui-row>
      </ui-section>
    </ui-list>
    {#if !adding}
      <ui-list variant="inset" label="Remove">
        <ui-section footer="The site is no longer served. Its folder is not touched.">
          <ui-row heading="Remove Site" tappable destructive disabled={busy} onpress={onremove} data-testid="pages-site-remove"></ui-row>
        </ui-section>
      </ui-list>
    {/if}
  </div>
</form>

<style>
  .site {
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
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  ui-row {
    --row-gap: 12px;
  }
  .key {
    flex: none;
    width: 6.5em;
  }
  ui-text-field {
    flex: 1;
    min-width: 0;
  }
</style>
