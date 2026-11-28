<script module lang="ts">
  import { defineMeta } from '@storybook/addon-svelte-csf'
  import { expect, fn } from 'storybook/test'
  type Site = VosApp.Pages.Site
  import SiteRow from './SiteRow.svelte'
  import { NO_FOLDER, SETTINGS, site } from '../lib/fakeApi'
  import { addressesOf, type Address } from '../lib/format'

  interface Args {
    site: Site
    addresses: readonly Address[]
    busy: boolean
    disabled: boolean
    onenable: (enabled: boolean) => void
    onopen: (url: string) => void
    onedit: () => void
  }

  const onenable = fn<(enabled: boolean) => void>()
  const onopen = fn<(url: string) => void>()
  const onedit = fn<() => void>()
  const blog = site(1, 'Blog', '/Users/me/Sites/blog', 8081, ['blog.home'])
  const reached = (one: Site): Address[] => addressesOf(one, SETTINGS, 'nas.local')

  /** One site: where its files are, and every address it is reached at. The switch is the one control at its end. */
  const { Story } = defineMeta({
    title: 'Molecules/SiteRow',
    component: SiteRow,
    tags: ['autodocs'],
    args: { site: blog, addresses: reached(blog), busy: false, disabled: false, onenable, onopen, onedit },
    beforeEach: () => {
      onenable.mockClear()
      onopen.mockClear()
      onedit.mockClear()
    },
    render: template
  })
</script>

{#snippet template(args: Args)}
  <div style="width:520px;background:var(--bg-elevated);color:var(--label);font:var(--type-body)">
    <ui-list variant="inset" label="Sites" style="--list-inset:16px">
      <ui-section>
        <SiteRow {...args} />
      </ui-section>
    </ui-list>
  </div>
{/snippet}

<Story
  name="A port and a name"
  play={async ({ canvas, userEvent }) => {
    await expect(canvas.getByTestId('pages-site-1-name')).toHaveTextContent('Blog')
    await expect(canvas.getByTestId('pages-site-1-open-0')).toHaveTextContent('nas.local:8081')
    await userEvent.click(canvas.getByTestId('pages-site-1-open-1'))
    await expect(onopen).toHaveBeenCalledWith('http://blog.home/')
    await expect(onedit, 'an address opens the site, not the row').not.toHaveBeenCalled()
    await userEvent.click(canvas.getByTestId('pages-site-1'))
    await expect(onedit).toHaveBeenCalledTimes(1)
    await userEvent.click(canvas.getByTestId('pages-site-1-enabled'))
    await expect(onenable).toHaveBeenCalledWith(false)
  }}
/>

<!-- A site that is off is not served: its addresses are words, not buttons. -->
<Story
  name="Off"
  args={{
    site: { ...blog, enabled: false },
    addresses: reached(blog)
  }}
  play={async ({ canvas }) => {
    await expect(canvas.queryByTestId('pages-site-1-open-0')).toBeNull()
    await expect(canvas.getByTestId('pages-site-1-address-0')).toHaveTextContent('nas.local:8081')
  }}
/>

<!-- On, and left out of the server: the folder is not there. -->
<Story
  name="The folder is not there"
  args={{ site: { ...blog, problem: NO_FOLDER } }}
  play={async ({ canvas }) => {
    await expect(canvas.getByTestId('pages-site-1-problem')).toHaveTextContent('Not served. The folder is not there.')
  }}
/>

<Story name="Being changed" args={{ busy: true }} />

<!-- A long name, a long path and many names are cut or wrapped, and the buttons stay. -->
<Story
  name="Long"
  args={{
    site: site(9, 'The Collected Notes of a Household That Writes Everything Down', `/Users/me/${'a-long-folder-name/'.repeat(6)}site`, 8099, [
      'notes.home',
      'www.notes.home',
      'everything-we-ever-wrote-down.notes.home'
    ]),
    addresses: reached(
      site(9, '', '', 8099, ['notes.home', 'www.notes.home', 'everything-we-ever-wrote-down.notes.home'])
    )
  }}
/>
