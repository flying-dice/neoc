<!-- @organism NameSheet — the form sheet a skill or a file is added or renamed in: Cancel, its title, Add or Save (there once the field is filled in and right), and one sentence under the field saying what is wrong, with an example -->
<script lang="ts">
  import { BlockFooter, Link, List, ListInput, NavLeft, NavRight, NavTitle, Navbar, Page, Popup } from 'framework7-svelte'
  import { drive } from '../lib/modals'
  import type { SheetForm, Skills } from '../lib/skills.svelte'

  interface Props {
    skills: Skills
  }

  let { skills }: Props = $props()

  let popup = $state<Popup | undefined>()
  $effect(() => drive(popup, skills.sheet !== null))

  const TITLES = { 'new-skill': 'New Skill', 'rename-skill': 'Rename Skill', 'new-file': 'New File', 'rename-file': 'Rename File' } as const

  // the form stays on screen while the sheet closes
  let last = $state<SheetForm | null>(null)
  $effect.pre(() => {
    if (skills.sheet) last = skills.sheet
  })
  const form = $derived(skills.sheet ?? last)
  const isSkill = $derived(form?.kind === 'new-skill' || form?.kind === 'rename-skill')
  const confirm = $derived(form?.kind === 'new-skill' || form?.kind === 'new-file' ? 'Add' : 'Save')
  const error = $derived(skills.sheetError)
  const hint = $derived(
    form?.kind === 'new-skill' ? 'A skill is a folder with a SKILL.md. You can add files to it next.' : isSkill ? null : 'Use a path inside the skill, like scripts/check.sh.'
  )

  const commit = (): void => void skills.commitSheet()
  const set = (field: 'name' | 'description' | 'path') => (event: Event): void => {
    if (!skills.sheet) return
    skills.sheet[field] = (event.target as HTMLInputElement).value
    skills.edited()
  }
  /** Return adds or saves, from any field of the sheet. */
  const onkeydown = (event: KeyboardEvent): void => {
    if (event.key === 'Enter' && event.target instanceof HTMLInputElement) {
      event.preventDefault()
      commit()
    }
  }

  /** The field an error is about: the description's length, else the name or the path. */
  const invalid = $derived(
    error === null ? null : form?.kind === 'new-skill' && (form.description.length ?? 0) > 1000 ? 'skills-sheet-description' : isSkill ? 'skills-sheet-name' : 'skills-sheet-path'
  )

  /** Tie the footer to the sheet's fields: it is their description, and the field an error is about is marked invalid. */
  function describe(node: HTMLElement, field: string | null): { update(field: string | null): void } {
    const apply = (bad: string | null): void => {
      for (const input of node.querySelectorAll('input')) {
        input.setAttribute('aria-describedby', 'skills-sheet-footer')
        if (input.id === bad) input.setAttribute('aria-invalid', 'true')
        else input.removeAttribute('aria-invalid')
      }
    }
    apply(field)
    return { update: apply }
  }
</script>

<Popup
  bind:this={popup}
  closeOnEscape={false}
  swipeToClose={false}
  class="skills-sheet"
  onPopupClosed={() => skills.sheet && skills.closeSheet()}
  data-testid="skills-sheet"
>
  {#if form}
    <Page>
      <Navbar>
        <NavLeft>
          <Link onClick={() => skills.closeSheet()} role="button" data-testid="skills-sheet-cancel">Cancel</Link>
        </NavLeft>
        <NavTitle>{TITLES[form.kind]}</NavTitle>
        <NavRight>
          <Link
            class="confirm {skills.sheetCanSave ? '' : 'disabled'}"
            onClick={commit}
            role="button"
            aria-disabled={!skills.sheetCanSave}
            data-testid="skills-sheet-confirm">{confirm}</Link
          >
        </NavRight>
      </Navbar>
      <div class="fields" {onkeydown} use:describe={invalid} role="presentation">
        <List inset strong>
          {#if isSkill}
            <ListInput
              type="text"
              inputId="skills-sheet-name"
              placeholder="release-notes"
              value={form.name}
              autocomplete="off"
              autocorrect="off"
              autocapitalize="off"
              spellcheck="false"
              onInput={set('name')}
              data-testid="skills-sheet-name"
            >
              <label slot="label" for="skills-sheet-name">Name</label>
            </ListInput>
            {#if form.kind === 'new-skill'}
              <ListInput
                type="text"
                inputId="skills-sheet-description"
                placeholder="Optional"
                value={form.description}
                onInput={set('description')}
                data-testid="skills-sheet-description"
              >
                <label slot="label" for="skills-sheet-description">Description</label>
              </ListInput>
            {/if}
          {:else}
            <ListInput
              type="text"
              inputId="skills-sheet-path"
              placeholder="scripts/check.sh"
              value={form.path}
              autocomplete="off"
              autocorrect="off"
              autocapitalize="off"
              spellcheck="false"
              onInput={set('path')}
              data-testid="skills-sheet-path"
            >
              <label slot="label" for="skills-sheet-path">Path</label>
            </ListInput>
          {/if}
        </List>
        {#if error ?? hint}
          <BlockFooter id="skills-sheet-footer" class={error ? 'error' : ''} data-testid="skills-sheet-footer">{error ?? hint}</BlockFooter>
        {/if}
      </div>
    </Page>
  {/if}
</Popup>

<style>
  .fields {
    padding-top: 8px;
  }
  .fields :global(input[aria-invalid='true']) {
    color: var(--skills-red);
  }
  .fields :global(.block-footer.error) {
    color: var(--skills-red);
  }
  :global(.skills-app .skills-sheet .confirm) {
    font-weight: 600;
  }
</style>
