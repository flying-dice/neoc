<script module lang="ts">
  import { defineMeta } from '@storybook/addon-svelte-csf'
  import { expect, fn } from 'storybook/test'
  import SiteForm from './SiteForm.svelte'
  import type { SiteField } from '../lib/format'
  import type { SiteDraft } from '../lib/pages.svelte'

  interface Args {
    draft: SiteDraft
    adding: boolean
    sharedPort: number
    ready: boolean
    refused: string | null
    refusedField: SiteField | null
    busy: boolean
    ondraft: (change: Partial<SiteDraft>) => void
    onsave: () => void
    oncancel: () => void
    onremove: () => void
  }

  const ondraft = fn<(change: Partial<SiteDraft>) => void>()
  const onsave = fn<() => void>()
  const oncancel = fn<() => void>()
  const onremove = fn<() => void>()
  const typed: SiteDraft = { name: 'Blog', folder: '/Users/me/Sites/blog', port: '8081', hostnames: 'blog.home' }

  /** A site as it is typed, in a sheet. Nothing is saved until it has a name, a folder, and a port or a hostname. */
  const { Story } = defineMeta({
    title: 'Molecules/SiteForm',
    component: SiteForm,
    tags: ['autodocs'],
    args: {
      draft: { name: '', folder: '', port: '', hostnames: '' },
      adding: true,
      sharedPort: 80,
      ready: false,
      refused: null,
      refusedField: null,
      busy: false,
      ondraft,
      onsave,
      oncancel,
      onremove
    },
    beforeEach: () => {
      ondraft.mockClear()
      onsave.mockClear()
      oncancel.mockClear()
      onremove.mockClear()
    },
    render: template
  })
</script>

{#snippet template(args: Args)}
  <div style="width:560px;height:520px;background:var(--bg-elevated);color:var(--label);font:var(--type-body)">
    <SiteForm {...args} />
  </div>
{/snippet}

<Story
  name="A new site, empty"
  play={async ({ canvas, userEvent }) => {
    await expect(canvas.getByTestId('pages-site-save')).toBeDisabled()
    await expect(canvas.getByTestId('pages-site-save')).toHaveTextContent('Add')
    await userEvent.click(canvas.getByTestId('pages-site-cancel'))
    await expect(oncancel).toHaveBeenCalledTimes(1)
  }}
/>

<Story
  name="A new site, typed"
  args={{ draft: typed, ready: true }}
  play={async ({ canvas, userEvent }) => {
    await expect(canvas.getByTestId('pages-site-save')).toHaveTextContent('Add')
    await userEvent.click(canvas.getByTestId('pages-site-save'))
    await expect(onsave).toHaveBeenCalledTimes(1)
  }}
/>

<!-- A name and a folder are not enough: there must be a way to reach the site. -->
<Story
  name="No port and no hostname"
  args={{ draft: { ...typed, port: '', hostnames: '' } }}
  play={async ({ canvas }) => {
    await expect(canvas.getByTestId('pages-site-save')).toBeDisabled()
    await expect(canvas.getByTestId('pages-site-form')).toHaveProperty('footerTone', 'note')
  }}
/>

<!-- A port that is none is said in the footer as it is typed, and the port is marked. -->
<Story
  name="A port that is none"
  args={{ draft: { ...typed, port: '99999' } }}
  play={async ({ canvas }) => {
    await expect(canvas.getByTestId('pages-site-form')).toHaveProperty('footerTone', 'error')
    await expect(canvas.getByTestId('pages-site-form')).toHaveProperty('footer', 'The port is a number from 1 to 65535, like 8081.')
    await expect(canvas.getByTestId('pages-site-port')).toHaveProperty('invalid', true)
    await expect(canvas.getByTestId('pages-site-name')).toHaveProperty('invalid', false)
    await expect(canvas.getByTestId('pages-site-save')).toBeDisabled()
  }}
/>

<!-- What only the backend knows lands in the same footer, on the field it names. -->
<Story
  name="Refused by the backend"
  args={{ draft: { ...typed, folder: 'blog' }, ready: true, refused: 'The folder must be a full path, like /Users/me/Sites/blog.', refusedField: 'folder' }}
  play={async ({ canvas }) => {
    await expect(canvas.getByTestId('pages-site-form')).toHaveProperty('footerTone', 'error')
    await expect(canvas.getByTestId('pages-site-folder')).toHaveProperty('invalid', true)
    await expect(canvas.getByTestId('pages-site-port')).toHaveProperty('invalid', false)
  }}
/>

<Story
  name="Changing a site"
  args={{ draft: typed, adding: false, sharedPort: 8080, ready: true }}
  play={async ({ canvas, userEvent }) => {
    await expect(canvas.getByTestId('pages-site-save')).toHaveTextContent('Save')
    await userEvent.click(canvas.getByTestId('pages-site-remove'))
    await expect(onremove).toHaveBeenCalledTimes(1)
  }}
/>

<Story name="While a change is in flight" args={{ draft: typed, adding: false, ready: true, busy: true }} />
