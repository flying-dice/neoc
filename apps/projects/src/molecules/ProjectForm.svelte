<!-- @molecule ProjectForm — a new project as it is typed, in a form sheet: Cancel, New Project and Add in its bar, then a field each for its name and the key its issues are numbered under, and what is wrong with them in the footer under the fields; Add cannot be pressed until there is something right to add, Escape is Cancel, and the name has the focus when it opens -->
<script lang="ts">
  import { BlockFooter, Link, List, ListInput, Navbar, NavLeft, NavRight, NavTitle, Page, Popup, Preloader, View } from 'framework7-svelte'
  import { animate, focusOn } from '../lib/framework7'
  import type { Problems, ProjectDraft } from '../lib/projects.svelte'

  interface Props {
    /** The sheet is up. */
    open: boolean
    /** What is typed so far. */
    draft: ProjectDraft
    /** What is wrong with each field as it is typed. */
    problems: Problems<'name' | 'key'>
    /** There is a name and a key, and nothing wrong with either. */
    ready: boolean
    /** The backend's word on the project that was sent and not added (another project has the key). */
    refused?: string | null
    /** A call is in flight: nothing more is added until it is answered. */
    busy?: boolean
    ondraft: (change: Partial<ProjectDraft>) => void
    onadd: () => void
    /** Cancel, or Escape: the page leaves the form, or asks first when something was typed. */
    oncancel: () => void
  }

  let { open, draft, problems, ready, refused = null, busy = false, ondraft, onadd, oncancel }: Props = $props()

  const valueOf = (e: Event): string => (e.target as HTMLInputElement).value

  // A field says what is wrong with it once the person has left it, not while they are still typing; from then on it
  // follows what is typed.
  let left = $state({ name: false, key: false })
  const nameProblem = $derived(left.name ? problems.name : null)
  const keyProblem = $derived(left.key ? problems.key : null)
  // one footer for the fields: the first thing that is wrong, top to bottom, then what the backend refused
  const problem = $derived(nameProblem ?? keyProblem ?? refused)
  const example = $derived(draft.key.trim() === '' ? 'WEB' : draft.key.trim())

  function submit(): void {
    // Return in a field: what is wrong is said now
    left = { name: true, key: true }
    if (ready && !busy) onadd()
  }
</script>

<!-- Escape is Cancel while the sheet is open (a question's own Escape is its own) -->
<Popup
  opened={open}
  animate={animate()}
  closeByBackdropClick={false}
  closeOnEscape={false}
  swipeToClose={false}
  role="dialog"
  aria-modal="true"
  aria-label="New Project"
  onpopupopen={() => (left = { name: false, key: false })}
  onpopupopened={() => focusOn(document, 'projects-form-name')}
  onkeydown={(e: KeyboardEvent) => {
    if (open && e.key === 'Escape' && !e.isComposing && !e.defaultPrevented) {
      e.preventDefault()
      // the question it may open listens for Escape on the page: this one is not its answer
      e.stopPropagation()
      oncancel()
    }
  }}
  data-testid="projects-starting"
>
  <View init={false}>
    <Page>
      {#snippet fixedContent()}
        <Navbar>
          <NavLeft>
            <Link onclick={oncancel} data-testid="projects-form-cancel">Cancel</Link>
          </NavLeft>
          <NavTitle>New Project</NavTitle>
          <NavRight>
            {#if busy}<Preloader size={18} role="status" aria-label="Adding the project" data-testid="projects-form-busy" />{/if}
            <Link class="confirm" disabled={!ready || busy} aria-disabled={!ready || busy} onclick={submit} data-testid="projects-form-add">Add</Link>
          </NavRight>
        </Navbar>
      {/snippet}
      <List
        inset
        strong
        dividers
        form
        onsubmit={(e?: SubmitEvent) => {
          e?.preventDefault()
          submit()
        }}
        onkeydown={(e: KeyboardEvent) => {
          // Return in either field adds, as a form's own button would
          if (e.key !== 'Enter' || e.isComposing || !(e.target instanceof HTMLInputElement)) return
          e.preventDefault()
          submit()
        }}
      >
        <ListInput
          type="text"
          inputId="projects-form-name-input"
          placeholder="Website"
          autocomplete="off"
          autocapitalize="words"
          enterkeyhint="next"
          maxlength={60}
          errorMessageForce={nameProblem !== null}
          value={draft.name}
          oninput={(e?: Event) => ondraft({ name: valueOf(e!) })}
          onblur={() => (left.name = true)}
          data-testid="projects-form-name"
        >
          {#snippet label()}<label for="projects-form-name-input">Name</label>{/snippet}
        </ListInput>
        <ListInput
          type="text"
          inputId="projects-form-key-input"
          placeholder="WEB"
          autocomplete="off"
          autocapitalize="off"
          enterkeyhint="done"
          maxlength={5}
          errorMessageForce={keyProblem !== null || (nameProblem === null && refused !== null)}
          value={draft.key}
          oninput={(e?: Event) => ondraft({ key: valueOf(e!) })}
          onblur={() => (left.key = true)}
          data-testid="projects-form-key"
        >
          {#snippet label()}<label for="projects-form-key-input">Key</label>{/snippet}
        </ListInput>
      </List>
      <BlockFooter class={problem ? 'problem' : 'note'} aria-live="polite" data-testid="projects-form">
        {problem ?? `Its issues are numbered under the key: ${example}-1, ${example}-2.`}
      </BlockFooter>
    </Page>
  </View>
</Popup>

<style>
  :global(.block-footer.problem) {
    color: var(--f7-input-error-text-color, #ff3b30);
  }
</style>
