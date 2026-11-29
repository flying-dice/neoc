<script module lang="ts">
  import { defineMeta } from '@storybook/addon-svelte-csf'
  import { Page as F7Page, View } from 'framework7-svelte'
  import { expect, fn } from 'storybook/test'
  import PageList from './PageList.svelte'
  import Framework7Frame from '../templates/Framework7Frame.svelte'
  type Page = VosApp.Projects.Page
  import { tree, type Leaf } from '../lib/catalog'
  import { PAGES } from '../lib/samples'

  interface Args {
    pages: readonly Leaf[]
    draft: string
    onopen: (page: Page) => void
    ondraft: (text: string) => void
    onadd: () => void
  }

  const pages = tree(PAGES.filter((p) => p.project === 1))
  const onopen = fn<(page: Page) => void>()
  const ondraft = fn<(text: string) => void>()
  const onadd = fn<() => void>()

  /** A project's pages, each followed by the pages under it. */
  const { Story } = defineMeta({
    title: 'Organisms/PageList',
    component: PageList,
    tags: ['autodocs'],
    args: { pages, draft: '', onopen, ondraft, onadd },
    render: template
  })
</script>

{#snippet template(args: Args)}
  <div style="width:640px;height:460px">
    <Framework7Frame>
      <View init={false}>
        <F7Page noNavbar>
          <PageList {...args} />
        </F7Page>
      </View>
    </Framework7Frame>
  </div>
{/snippet}

<Story
  name="With pages"
  play={async ({ canvas, userEvent }) => {
    const row = canvas.getByTestId('projects-page-row-2')
    await expect(row.querySelector('.item-footer')).toHaveTextContent('In Design')
    await userEvent.click(row.querySelector('a')!)
    await expect(onopen).toHaveBeenCalledWith(PAGES[1])
  }}
/>

<Story
  name="Empty"
  args={{ pages: [] }}
  play={async ({ canvas }) => {
    await expect(canvas.getByTestId('projects-pages-empty')).toBeVisible()
  }}
/>
