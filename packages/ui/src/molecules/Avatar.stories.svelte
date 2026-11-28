<script module lang="ts">
  import { defineMeta } from '@storybook/addon-svelte-csf'
  import { expect } from 'storybook/test'
  import Avatar from './Avatar.svelte'

  const { Story } = defineMeta({
    title: 'Molecules/Avatar',
    component: Avatar,
    tags: ['autodocs'],
    parameters: { layout: 'padded' },
    args: { name: 'Ada Lovelace', size: 44, agent: false }
  })

  /** A picture a member can have: a sun over the sea, 24 pixels across. */
  const PICTURE =
    'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAABgAAAAYCAIAAABvFaqvAAAARUlEQVR42mOIOvGLKohh1CDqGPT/DANFBgH1YyKSDcJqCh6zhopBeEzBZdaICyNy0hFD1X+CCKifsDJiDCIKjRo0kg0CANYoHLfSsIESAAAAAElFTkSuQmCC'

  const row = 'display:flex;flex-wrap:wrap;align-items:center;gap:12px'
</script>

<!-- A person without a picture: their initials on the colour of their name. -->
<Story name="Initials" />

<!-- The forms side by side: a person is a circle, an agent a rounded square. -->
<Story
  name="People and agents"
  asChild
  parameters={{ controls: { disable: true } }}
  play={async ({ canvas }) => {
    await expect(canvas.getByRole('img', { name: 'Ada Lovelace' })).toHaveAttribute('data-initials', 'AL')
    await expect(canvas.getByRole('img', { name: 'Grace Hopper' }).tagName).toBe('IMG')
    const person = canvas.getByRole('img', { name: 'Ada Lovelace' })
    const agent = canvas.getByRole('img', { name: 'Coder' })
    await expect(getComputedStyle(person).borderRadius).toBe('50%')
    await expect(getComputedStyle(agent).borderRadius).not.toBe('50%')
  }}
>
  <div style={row}>
    <Avatar name="Ada Lovelace" size={44} />
    <Avatar name="Grace Hopper" avatar={PICTURE} size={44} />
    <Avatar name="Linus" avatar="#ffd60a" size={44} />
    <Avatar name="Coder" avatar="sparkles" agent size={44} />
    <Avatar name="Writer" avatar={PICTURE} agent size={44} />
    <Avatar name="Scripted agent" avatar="indigo" agent size={44} />
  </div>
</Story>

<!-- Every palette colour a name can be given, with its initials: they read in light and dark. -->
<Story name="Every colour" asChild parameters={{ controls: { disable: true } }}>
  <div style={row}>
    {#each ['blue', 'red', 'green', 'orange', 'yellow', 'purple', 'pink', 'indigo', 'teal', 'mint', 'cyan', 'brown'] as tint (tint)}
      <Avatar name="{tint} member" avatar={tint} size={36} />
    {/each}
  </div>
</Story>

<!-- The sizes the shell uses: a list row, the profile, the top of Settings. -->
<Story name="Sizes" asChild parameters={{ controls: { disable: true } }}>
  <div style={row}>
    {#each [24, 32, 44, 64] as size (size)}
      <Avatar name="Ada Lovelace" {size} />
      <Avatar name="Coder" agent {size} />
    {/each}
  </div>
</Story>
