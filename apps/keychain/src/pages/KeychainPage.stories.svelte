<script module lang="ts">
  import { defineMeta } from '@storybook/addon-svelte-csf'
  import { expect, waitFor } from 'storybook/test'
  import { alertButton, alertDialog } from '@vos/storybook/kit'
  import AppWindow from '@vos/storybook/AppWindow.svelte'
  import pkg from '../../package.json'
  import KeychainPage from './KeychainPage.svelte'
  import { NO_KEYCHAIN, createFailingBackend, createFakeBackend, type FakeBackend } from '../lib/fakeApi'
  import { Keychain } from '../lib/keychain.svelte'

  // the window the app asks for (package.json), and the smallest it allows
  const app = pkg.vos

  /** A choice of an action sheet: the sheet draws its choices in its shadow root, so the canvas never finds them by id. */
  function sheetChoice(canvas: { getByTestId(id: string): HTMLElement }, sheet: string, value: string): HTMLElement {
    return canvas.getByTestId(sheet).shadowRoot!.querySelector<HTMLElement>(`[data-testid="${sheet}-${value}"]`)!
  }

  interface Args {
    width: number
    height: number
    /** The backend the story's window talks to: a fake in the page, never a host or a real keychain. A function, so each story has its own. */
    backend: () => FakeBackend
  }

  /** The Keychain app in its window, on a fake backend: every state a person can bring it to. */
  const { Story } = defineMeta({
    title: 'Pages/Keychain',
    component: KeychainPage,
    tags: ['app'],
    args: { width: app.window.w, height: app.window.h, backend: () => createFakeBackend() },
    argTypes: { backend: { control: false } },
    render: template
  })

  type Canvas = { getByTestId(id: string): HTMLElement; queryByTestId(id: string): HTMLElement | null }
  /** The kit's controls hold the real one in their shadow tree. */
  const inner = (canvas: Canvas, id: string, selector: string): HTMLElement => canvas.getByTestId(id).shadowRoot!.querySelector<HTMLElement>(selector)!
  const appears = (canvas: Canvas, id: string): Promise<void> => waitFor(() => expect(canvas.getByTestId(id)).toBeVisible())
  const gone = (canvas: Canvas, id: string): Promise<void> => waitFor(() => expect(canvas.queryByTestId(id)).toBeNull())
  /** Open the details of an item. */
  const open = (canvas: Canvas, userEvent: { click(el: Element): Promise<void> }, id: number): Promise<void> =>
    userEvent.click(canvas.getByTestId(`keychain-item-${id}-details`))
  /** Type an item into the form. */
  async function typeItem(canvas: Canvas, userEvent: { type(el: Element, text: string): Promise<void> }, service: string, account: string, password: string): Promise<void> {
    await appears(canvas, 'keychain-new-service')
    await userEvent.type(inner(canvas, 'keychain-new-service', 'input'), service)
    await userEvent.type(inner(canvas, 'keychain-new-account', 'input'), account)
    if (password) await userEvent.type(inner(canvas, 'keychain-new-password', 'input'), password)
  }
  const says = (canvas: Canvas, id: string, text: string): Promise<void> =>
    waitFor(() => expect(canvas.getByTestId(id)).toHaveTextContent(text))

  /** A keychain in which another program keeps a password the app does not show. */
  const withGit = (): FakeBackend => {
    const backend = createFakeBackend()
    backend.outside('github.com', 'ada', 'made by git')
    return backend
  }
</script>

{#snippet template(args: Args)}
  <!-- one state per story, as each window has one -->
  {@const backend = args.backend()}
  {@const keychain = new Keychain(backend.rpc, backend.events)}
  <AppWindow title={app.title} width={args.width} height={args.height} minWidth={app.window.minW} minHeight={app.window.minH}>
    <KeychainPage {keychain} />
  </AppWindow>
{/snippet}

<!-- A home lab: three items, and no password in sight. -->
<Story
  name="A home lab"
  play={async ({ canvas }) => {
    await says(canvas, 'keychain-items-summary', '3 items')
    await appears(canvas, 'keychain-item-3')
    await expect(canvas.queryByTestId('keychain-item-3-password')).toBeNull()
  }}
/>

<Story name="In the smallest window" args={{ width: app.window.minW, height: app.window.minH }} />

<!-- Add Item… opens the form as a sheet; an item is typed and added: it is in the list, and the form has closed. -->
<Story
  name="Adding an item"
  tags={['play-only']}
  play={async ({ canvas, userEvent }) => {
    await appears(canvas, 'keychain-add')
    await userEvent.click(canvas.getByTestId('keychain-add'))
    await typeItem(canvas, userEvent, 'nas.home', 'ada', 'a new secret')
    await userEvent.click(canvas.getByTestId('keychain-new-add'))
    await says(canvas, 'keychain-items-summary', '4 items')
    await waitFor(() => expect(canvas.getByTestId('keychain-item-4')).toHaveProperty('heading', 'nas.home'))
    await gone(canvas, 'keychain-new-service')
  }}
/>

<!-- The form is open, with something typed: the sheet's Cancel would ask first. -->
<Story
  name="Typing an item"
  play={async ({ canvas, userEvent }) => {
    await appears(canvas, 'keychain-add')
    await userEvent.click(canvas.getByTestId('keychain-add'))
    await typeItem(canvas, userEvent, 'nas.home', 'ada', 'a new secret')
    await waitFor(() => expect(canvas.getByTestId('keychain-new-add')).toHaveProperty('disabled', false))
  }}
/>

<!-- Cancel with something typed asks first; Keep Editing keeps it, Discard Changes throws it away. -->
<Story
  name="Cancelling with something typed"
  tags={['keep-focus']}
  play={async ({ canvas, userEvent }) => {
    await appears(canvas, 'keychain-add')
    await userEvent.click(canvas.getByTestId('keychain-add'))
    await typeItem(canvas, userEvent, 'nas.home', 'ada', '')
    await userEvent.click(canvas.getByTestId('keychain-new-cancel'))
    await waitFor(() => expect(canvas.getByTestId('keychain-discard')).toHaveProperty('open', true))
  }}
/>

<Story
  name="Leaving the form"
  tags={['play-only']}
  play={async ({ canvas, userEvent }) => {
    // nothing typed: Cancel leaves at once, and the focus is back on Add Item
    await appears(canvas, 'keychain-add')
    await userEvent.click(canvas.getByTestId('keychain-add'))
    await appears(canvas, 'keychain-new-cancel')
    await userEvent.click(canvas.getByTestId('keychain-new-cancel'))
    await appears(canvas, 'keychain-add')
    // something typed: Escape asks, Keep Editing keeps what was typed
    await userEvent.click(canvas.getByTestId('keychain-add'))
    await typeItem(canvas, userEvent, 'nas.home', 'ada', '')
    await userEvent.keyboard('{Escape}')
    await waitFor(() => expect(canvas.getByTestId('keychain-discard')).toHaveProperty('open', true))
    await userEvent.click(sheetChoice(canvas, 'keychain-discard', 'keep'))
    await waitFor(() => expect(canvas.getByTestId('keychain-discard')).toHaveProperty('open', false))
    await expect(canvas.getByTestId('keychain-new-service')).toHaveProperty('value', 'nas.home')
    // Discard Changes leaves, and the next form opens empty
    await userEvent.click(canvas.getByTestId('keychain-new-cancel'))
    await waitFor(() => expect(canvas.getByTestId('keychain-discard')).toHaveProperty('open', true))
    await userEvent.click(sheetChoice(canvas, 'keychain-discard', 'discard'))
    await appears(canvas, 'keychain-add')
    await userEvent.click(canvas.getByTestId('keychain-add'))
    await expect(canvas.getByTestId('keychain-new-service')).toHaveProperty('value', '')
  }}
/>

<!-- A password is shown when it is asked for, in the item's details, and hidden again. -->
<Story
  name="Showing a password"
  play={async ({ canvas, userEvent }) => {
    await appears(canvas, 'keychain-item-3-details')
    await open(canvas, userEvent, 3)
    await appears(canvas, 'keychain-item-3-reveal')
    await userEvent.click(canvas.getByTestId('keychain-item-3-reveal'))
    await says(canvas, 'keychain-item-3-password', 'tr0ub4dor&3')
  }}
/>

<Story
  name="Hiding a password"
  tags={['play-only']}
  play={async ({ canvas, userEvent }) => {
    await appears(canvas, 'keychain-item-3-details')
    await open(canvas, userEvent, 3)
    await appears(canvas, 'keychain-item-3-reveal')
    await userEvent.click(canvas.getByTestId('keychain-item-3-reveal'))
    await appears(canvas, 'keychain-item-3-hide')
    await userEvent.click(canvas.getByTestId('keychain-item-3-hide'))
    await gone(canvas, 'keychain-item-3-password')
    // shutting the details forgets a password that is shown
    await userEvent.click(canvas.getByTestId('keychain-item-3-reveal'))
    await appears(canvas, 'keychain-item-3-password')
    await open(canvas, userEvent, 3)
    await gone(canvas, 'keychain-item-3-password')
    await open(canvas, userEvent, 3)
    await appears(canvas, 'keychain-item-3-reveal')
  }}
/>

<!-- Deleting asks first: the keychain does not give a password back. -->
<Story
  name="Asked before deleting"
  tags={['keep-focus']}
  play={async ({ canvas, userEvent }) => {
    await appears(canvas, 'keychain-item-3-details')
    await open(canvas, userEvent, 3)
    await appears(canvas, 'keychain-item-3-remove')
    await userEvent.click(canvas.getByTestId('keychain-item-3-remove'))
    // the kit's alert holds its words in its shadow tree
    const alert = (): Element | null => alertDialog(canvas.getByTestId('keychain-confirm'))
    await waitFor(() => expect(alert()).toHaveTextContent('Delete “router.home”?'))
    await expect(alert()).toHaveTextContent('The password of “admin” is deleted from the keychain of this machine.')
  }}
/>

<Story
  name="Deleting an item"
  tags={['play-only']}
  play={async ({ canvas, userEvent }) => {
    await appears(canvas, 'keychain-item-3-details')
    await open(canvas, userEvent, 3)
    await appears(canvas, 'keychain-item-3-remove')
    await userEvent.click(canvas.getByTestId('keychain-item-3-remove'))
    await appears(canvas, 'keychain-confirm')
    await userEvent.click(alertButton(canvas.getByTestId('keychain-confirm'), 'cancel'))
    await gone(canvas, 'keychain-confirm')
    await says(canvas, 'keychain-items-summary', '3 items')
    await userEvent.click(canvas.getByTestId('keychain-item-3-remove'))
    await appears(canvas, 'keychain-confirm')
    await userEvent.click(alertButton(canvas.getByTestId('keychain-confirm'), 'action'))
    await gone(canvas, 'keychain-item-3')
    await says(canvas, 'keychain-items-summary', '2 items')
  }}
/>

<!-- A password another program keeps is not replaced: the form's footer says so, and the window has no banner for it. -->
<Story
  name="The keychain has it already"
  args={{ backend: withGit }}
  play={async ({ canvas, userEvent }) => {
    await appears(canvas, 'keychain-add')
    await userEvent.click(canvas.getByTestId('keychain-add'))
    await typeItem(canvas, userEvent, 'github.com', 'ada', 'a slip')
    await userEvent.click(canvas.getByTestId('keychain-new-add'))
    await waitFor(() => expect(canvas.getByTestId('keychain-new-form')).toHaveProperty('footerTone', 'error'))
    await expect(canvas.getByTestId('keychain-new-form')).toHaveProperty(
      'footer',
      'The keychain has a password for this service and account already. Leave the password empty to show it here.'
    )
    await expect(canvas.queryByTestId('keychain-failure')).toBeNull()
  }}
/>

<Story
  name="No items yet"
  args={{ backend: () => createFakeBackend({ items: [] }) }}
  play={async ({ canvas }) => {
    await appears(canvas, 'keychain-empty')
    await appears(canvas, 'keychain-add')
  }}
/>

<!-- A machine with no keychain (a Linux box with no Secret Service): the window says why, and offers nothing to type into. -->
<Story
  name="No keychain"
  args={{ backend: () => createFakeBackend({ problem: NO_KEYCHAIN }) }}
  play={async ({ canvas }) => {
    await appears(canvas, 'keychain-unavailable')
    await expect(canvas.queryByTestId('keychain-add')).toBeNull()
  }}
/>

<Story
  name="The host is not answering"
  args={{ backend: () => createFailingBackend('The host is not answering.') }}
  play={async ({ canvas }) => {
    await says(canvas, 'keychain-failure', 'The host is not answering.')
    await expect(canvas.getByTestId('keychain-retry')).toBeVisible()
  }}
/>
