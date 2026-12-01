<!-- @organism RegisterSheet — the New Service form sheet: Cancel, its title, Register (there once a name and a program are typed and nothing is wrong); Service, Environment and Startup groups whose one-sentence footers become the first problem; a banner when the manager refused; and the question before what is typed is discarded -->
<script lang="ts">
  import { Actions, ActionsButton, ActionsGroup, ActionsLabel, BlockFooter, BlockTitle, Button, Link, List, ListItem, NavLeft, NavRight, NavTitle, Navbar, Page, Popover, Popup, Segmented } from 'framework7-svelte'
  import ErrorBanner from '../molecules/ErrorBanner.svelte'
  import { drive } from '../lib/modals'
  import { RESTARTS, restartLabel } from '../lib/format'
  import type { Draft, Field, Services } from '../lib/services.svelte'

  interface Props {
    services: Services
    /** One column: the discard question is an action sheet, not a popover. */
    compact: boolean
  }

  let { services, compact }: Props = $props()

  let popup = $state<Popup | undefined>()
  let discardPopover = $state<Popover | undefined>()
  let discardSheet = $state<Actions | undefined>()
  $effect(() => drive(popup, services.sheet !== null))
  $effect(() => {
    if (compact) drive(discardSheet, services.discarding)
    else drive(discardPopover, services.discarding, '.services-register-cancel')
  })

  // the form stays on screen while the sheet closes
  let last = $state<Draft | null>(null)
  $effect.pre(() => {
    if (services.sheet) last = services.sheet
  })
  const form = $derived(services.sheet ?? last)
  const problem = $derived(services.shownProblem)

  /** A group's footer: the problem when it is about one of the group's fields, else its help. */
  const footerOf = (fields: readonly Field[], help: string | null): { text: string; error: boolean } | null =>
    problem && fields.includes(problem.field) ? { text: problem.message, error: true } : help ? { text: help, error: false } : null
  const serviceFooter = $derived(footerOf(['label', 'program', 'args', 'description'], 'The program is started with the full path and one argument per line.'))
  const environmentFooter = $derived(footerOf(['workingDirectory', 'environment'], 'One variable per line, as NAME=value.'))
  const startupFooter = $derived(footerOf(['restartDelay'], services.keeps('restart_delay_secs') ? null : 'This service manager doesn’t keep a restart delay.'))
  const FOOTERS: Readonly<Record<Field, string>> = {
    label: 'services-form-service-footer',
    program: 'services-form-service-footer',
    args: 'services-form-service-footer',
    description: 'services-form-service-footer',
    workingDirectory: 'services-form-environment-footer',
    environment: 'services-form-environment-footer',
    restartDelay: 'services-form-startup-footer'
  }

  const set = (field: keyof Draft) => (event: Event): void => {
    services.edit({ [field]: (event.currentTarget as HTMLInputElement | HTMLTextAreaElement).value })
  }
  const register = (): void => void services.register()
  /** Return in a one-line field registers; in a list of lines it starts a new line (⌘Return registers from anywhere). */
  function onkeydown(event: KeyboardEvent): void {
    if (event.key !== 'Enter' || event.isComposing) return
    const multiline = event.target instanceof HTMLTextAreaElement
    if (multiline && !(event.metaKey || event.ctrlKey)) return
    if (event.target instanceof HTMLInputElement || multiline) {
      event.preventDefault()
      register()
    }
  }
  const IDENTIFIER = { autocomplete: 'off', autocorrect: 'off', autocapitalize: 'off', spellcheck: false } as const
</script>

{#snippet line(field: Field, key: keyof Draft, label: string, placeholder: string, option: string | null, mono: boolean, suffix?: string)}
  {@const kept = option === null || services.keeps(option)}
  <li>
    <div class="item-content">
      <div class="item-inner line">
        <label class="label" for="services-form-{key}">{label}</label>
        {#if kept}
          <input
            id="services-form-{key}"
            type="text"
            class:mono
            {placeholder}
            value={form ? String(form[key]) : ''}
            inputmode={key === 'restartDelay' ? 'numeric' : undefined}
            aria-invalid={problem?.field === field ? 'true' : undefined}
            aria-describedby={FOOTERS[field]}
            {...IDENTIFIER}
            oninput={set(key)}
            onblur={() => services.judge(field)}
            data-testid="services-form-{key}"
          />
          {#if suffix}<span class="suffix" aria-hidden="true">{suffix}</span>{/if}
        {:else}
          <span class="unsupported" id="services-form-{key}">Not Supported</span>
        {/if}
      </div>
    </div>
  </li>
{/snippet}

{#snippet block(field: Field, key: keyof Draft, label: string, placeholder: string, option: string)}
  <li>
    <div class="item-content">
      <div class="item-inner stack">
        <label class="label" for="services-form-{key}">{label}</label>
        {#if services.keeps(option)}
          <textarea
            id="services-form-{key}"
            class="mono"
            rows="2"
            {placeholder}
            value={form ? String(form[key]) : ''}
            aria-invalid={problem?.field === field ? 'true' : undefined}
            aria-describedby={FOOTERS[field]}
            {...IDENTIFIER}
            oninput={set(key)}
            onblur={() => services.judge(field)}
            data-testid="services-form-{key}"
          ></textarea>
        {:else}
          <span class="unsupported" id="services-form-{key}">Not Supported</span>
        {/if}
      </div>
    </div>
  </li>
{/snippet}

{#snippet foot(id: string, footer: { text: string; error: boolean } | null)}
  {#if footer}
    <BlockFooter {id} class={footer.error ? 'error' : ''} data-testid={id}>{footer.text}</BlockFooter>
  {/if}
{/snippet}

<Popup
  bind:this={popup}
  closeOnEscape={false}
  closeByBackdropClick={false}
  swipeToClose={false}
  class="services-sheet"
  onPopupClosed={() => services.sheet && services.closeRegister()}
  data-testid="services-form"
>
  {#if form}
    <Page>
      <Navbar outline={false}>
        <NavLeft>
          <Link class="services-register-cancel" onClick={() => services.cancelRegister()} role="button" data-testid="services-form-cancel">Cancel</Link>
        </NavLeft>
        <NavTitle>New Service</NavTitle>
        <NavRight>
          <Link
            class="confirm {services.sheetReady ? '' : 'disabled'}"
            onClick={register}
            role="button"
            aria-disabled={!services.sheetReady}
            data-testid="services-form-register">Register</Link
          >
        </NavRight>
      </Navbar>
      <div class="fields" {onkeydown} role="presentation">
        {#if services.sheetBanner}
          <ErrorBanner banner={services.sheetBanner} ondismiss={() => services.dismissSheetBanner()} testid="services-form-banner" />
        {/if}
        <section aria-labelledby="services-form-service-title">
          <BlockTitle id="services-form-service-title">Service</BlockTitle>
          <List inset strong dividersIos>
            {@render line('label', 'label', 'Name', 'report-mailer', null, false)}
            {@render line('program', 'program', 'Program', '/usr/local/bin/report-mailer', null, true)}
            {@render block('args', 'args', 'Arguments', 'One per line', 'args')}
            {@render line('description', 'description', 'Description', 'Optional', 'description', false)}
          </List>
          {@render foot('services-form-service-footer', serviceFooter)}
        </section>
        <section aria-labelledby="services-form-environment-title">
          <BlockTitle id="services-form-environment-title">Environment</BlockTitle>
          <List inset strong dividersIos>
            {@render line('workingDirectory', 'workingDirectory', 'Working Directory', 'Optional', 'working_directory', true)}
            {@render block('environment', 'environment', 'Variables', 'NAME=value', 'environment')}
          </List>
          {@render foot('services-form-environment-footer', environmentFooter)}
        </section>
        <section aria-labelledby="services-form-startup-title">
          <BlockTitle id="services-form-startup-title">Startup</BlockTitle>
          <List inset strong dividersIos>
            <li>
              <div class="item-content">
                <div class="item-inner line">
                  <span class="label" id="services-form-autostart-label">Start Automatically</span>
                  {#if services.keeps('autostart')}
                    <label class="toggle">
                      <input
                        type="checkbox"
                        checked={form.autostart}
                        aria-labelledby="services-form-autostart-label"
                        onchange={(event) => services.edit({ autostart: event.currentTarget.checked })}
                        data-testid="services-form-autostart"
                      />
                      <span class="toggle-icon"></span>
                    </label>
                  {:else}
                    <span class="unsupported">Not Supported</span>
                  {/if}
                </div>
              </div>
            </li>
            <li>
              <div class="item-content">
                <div class="item-inner stack restart">
                  <span class="label" id="services-form-restart-label">Restart</span>
                  {#if services.keeps('restart')}
                    <Segmented strong tag="div" role="radiogroup" aria-labelledby="services-form-restart-label">
                      {#each RESTARTS as restart (restart)}
                        <Button
                          type="button"
                          role="radio"
                          active={form.restart === restart}
                          aria-checked={form.restart === restart}
                          onClick={() => services.edit({ restart })}
                          data-testid="services-form-restart-{restart}">{restartLabel(restart)}</Button
                        >
                      {/each}
                    </Segmented>
                  {:else}
                    <span class="unsupported">Not Supported</span>
                  {/if}
                </div>
              </div>
            </li>
            {@render line('restartDelay', 'restartDelay', 'Restart Delay', '0', 'restart_delay_secs', false, 'seconds')}
          </List>
          {@render foot('services-form-startup-footer', startupFooter)}
        </section>
      </div>
    </Page>
  {/if}
</Popup>

<!-- Discard Changes or Keep Editing: a popover under Cancel when wide (outside or Escape keeps editing), an action sheet when narrow -->
{#if compact}
  <Actions bind:this={discardSheet} closeOnEscape onActionsClosed={() => services.keepEditing()} data-testid="services-discard">
    <ActionsGroup>
      <ActionsLabel>You have unsaved changes.</ActionsLabel>
      <ActionsButton color="red" onClick={() => services.closeRegister()} data-testid="services-discard-discard">Discard Changes</ActionsButton>
    </ActionsGroup>
    <ActionsGroup>
      <ActionsButton strong onClick={() => services.keepEditing()} data-testid="services-discard-keep">Keep Editing</ActionsButton>
    </ActionsGroup>
  </Actions>
{:else}
  <Popover
    bind:this={discardPopover}
    containerEl=".services-app"
    backdrop={false}
    closeOnEscape
    class="services-discard"
    onPopoverClosed={() => services.keepEditing()}
    aria-label="You have unsaved changes."
    data-testid="services-discard"
  >
    <p class="question actions-label">You have unsaved changes.</p>
    <List>
      <ListItem link noChevron title="Discard Changes" class="danger" onClick={() => services.closeRegister()} data-testid="services-discard-discard" />
    </List>
  </Popover>
{/if}

<style>
  .fields {
    padding: 8px 16px 24px;
    display: flex;
    flex-direction: column;
    gap: 24px;
    min-width: 0;
    --f7-block-title-font-size: 13px;
    --f7-block-title-font-weight: 400;
    --f7-block-title-line-height: 18px;
    --f7-block-title-text-color: var(--services-label2);
  }
  .fields > :global(*) {
    min-width: 0;
  }
  .fields :global(.list),
  .fields :global(.block-title),
  .fields :global(.block-footer) {
    margin-left: 0;
    margin-right: 0;
  }
  .fields :global(.list) {
    margin-top: 0;
    margin-bottom: 0;
  }
  .fields :global(.list.inset) {
    --f7-list-inset-side-margin: 0px;
  }
  .fields :global(.block-title) {
    margin: 0 16px 8px;
    text-transform: uppercase;
  }
  .fields :global(.list + .block-footer) {
    margin: 8px 0 0;
  }
  .fields :global(.block-footer.error) {
    color: var(--services-red);
  }
  .line {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 44px;
    padding-top: 0;
    padding-bottom: 0;
  }
  .stack {
    display: flex;
    flex-direction: column;
    align-items: stretch;
    gap: 4px;
    padding-top: 10px;
    padding-bottom: 10px;
  }
  .restart {
    gap: 8px;
    padding-top: 8px;
    padding-bottom: 8px;
  }
  /* the label column of the form: as wide as its longest label, Working Directory */
  .line .label {
    flex: none;
    width: 152px;
  }
  .label {
    font-size: 17px;
    line-height: 22px;
    color: var(--f7-text-color);
  }
  .fields input,
  .fields textarea {
    flex: 1;
    min-width: 0;
    width: 100%;
    box-sizing: border-box;
    margin: 0;
    padding: 0;
    border: 0;
    background: none;
    font: inherit;
    font-size: 17px;
    line-height: 22px;
    color: var(--f7-text-color);
  }
  .fields input {
    height: 44px;
    text-overflow: ellipsis;
  }
  .fields textarea {
    resize: none;
    min-height: 36px;
    field-sizing: content;
    max-height: 120px;
  }
  .fields .mono {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 13px;
    line-height: 18px;
  }
  input::placeholder,
  textarea::placeholder {
    color: var(--services-label2);
    opacity: 1;
  }
  input[aria-invalid='true'],
  textarea[aria-invalid='true'] {
    color: var(--services-red);
  }
  input:focus-visible,
  textarea:focus-visible {
    outline: 2px solid var(--f7-theme-color);
    outline-offset: 2px;
    border-radius: 4px;
  }
  .suffix,
  .unsupported {
    flex: none;
    font-size: 17px;
    color: var(--services-label2);
    white-space: nowrap;
  }
  .unsupported {
    margin-left: auto;
  }
  .restart :global(.segmented) {
    width: 100%;
    --f7-button-text-transform: none;
  }
  /* a form sheet: 540 wide (less a 16-point margin each side on a narrow tablet), as tall as the window allows, corners of 14 */
  :global(.services-app .services-sheet) {
    --f7-popup-tablet-width: min(540px, calc(100vw - 32px));
    --f7-popup-tablet-height: min(720px, calc(100vh - 48px));
    --f7-popup-tablet-border-radius: 14px;
  }
  :global(.services-app .services-sheet .confirm) {
    font-weight: 600;
  }
  :global(.services-app .services-discard) {
    --f7-popover-width: 280px;
  }
  :global(.services-app .services-discard .question) {
    margin: 0;
    padding: 14px 16px;
    text-align: center;
    font-size: 13px;
    color: var(--services-label2);
    border-bottom: 0.5px solid var(--services-hairline);
  }
  :global(.services-app .services-discard .danger .item-title) {
    color: var(--services-red);
    width: 100%;
    text-align: center;
  }
</style>
