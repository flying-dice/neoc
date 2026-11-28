<script module lang="ts">
  import { defineMeta } from '@storybook/addon-svelte-csf'
  import { expect, fn } from 'storybook/test'
  type Item = VosApp.Keychain.Item
  import ItemList from './ItemList.svelte'
  import { ITEMS } from '../lib/fakeApi'
  
  interface Args {
    items: readonly Item[]
    password: (item: Item) => string | null
    problem: (item: Item) => string | null
    busy: (item: Item) => boolean
    oncompose: () => void
    onreveal: (item: Item) => void
    onhide: (item: Item) => void
    onremove: (item: Item) => void
  }

  const onreveal = fn<(item: Item) => void>()
  const onremove = fn<(item: Item) => void>()
  const oncompose = fn<() => void>()

  // the items as the app has them: no password among them
  const LISTED: readonly Item[] = ITEMS.map(({ id, service, account }) => ({ id, service, account }))

  /** The items of the keychain the app shows under the large title, with the way to add one. */
  const { Story } = defineMeta({
    title: 'Organisms/ItemList',
    component: ItemList,
    tags: ['autodocs'],
    args: {
      items: LISTED,
      password: () => null,
      problem: () => null,
      busy: () => false,
      oncompose,
      onreveal,
      onhide: fn(),
      onremove
    },
    argTypes: { password: { control: false }, problem: { control: false }, busy: { control: false } },
    beforeEach: () => {
      onreveal.mockClear()
      onremove.mockClear()
      oncompose.mockClear()
    },
    render: template
  })
</script>

{#snippet template(args: Args)}
  <div style="width:560px;height:620px;background:var(--bg);color:var(--label);font:var(--type-body)">
    <ItemList {...args} />
  </div>
{/snippet}

<Story
  name="A home lab"
  play={async ({ canvas, userEvent }) => {
    await expect(canvas.getByTestId('keychain-items-summary')).toHaveTextContent('3 items')
    // the details are shut: one button at the end of each row
    await expect(canvas.queryByTestId('keychain-item-3-reveal')).toBeNull()
    await userEvent.click(canvas.getByTestId('keychain-item-3-details'))
    await userEvent.click(canvas.getByTestId('keychain-item-3-reveal'))
    await expect(onreveal).toHaveBeenCalledWith(LISTED[2])
    await userEvent.click(canvas.getByTestId('keychain-item-2-details'))
    await userEvent.click(canvas.getByTestId('keychain-item-2-remove'))
    await expect(onremove).toHaveBeenCalledWith(LISTED[1])
    await userEvent.click(canvas.getByTestId('keychain-add'))
    await expect(oncompose).toHaveBeenCalledTimes(1)
  }}
/>

<Story
  name="No items"
  args={{ items: [] }}
  play={async ({ canvas, userEvent }) => {
    await expect(canvas.getByTestId('keychain-empty')).toBeVisible()
    await userEvent.click(canvas.getByTestId('keychain-add'))
    await expect(oncompose).toHaveBeenCalledTimes(1)
  }}
/>

<!-- One password is shown, one could not be, and the keychain is being asked for a third. -->
<Story
  name="Shown, gone and asked for"
  args={{
    password: (item: Item) => (item.id === 1 ? 'correct horse battery staple' : null),
    problem: (item: Item) => (item.id === 2 ? 'The keychain no longer has this item.' : null),
    busy: (item: Item) => item.id === 3
  }}
  play={async ({ canvas, userEvent }) => {
    for (const id of [1, 2, 3]) await userEvent.click(canvas.getByTestId(`keychain-item-${id}-details`))
    await expect(canvas.getByTestId('keychain-item-1-password')).toHaveTextContent('correct horse battery staple')
    await expect(canvas.getByTestId('keychain-item-2-problem')).toBeVisible()
    await expect(canvas.getByTestId('keychain-item-3-busy')).toBeVisible()
  }}
/>
