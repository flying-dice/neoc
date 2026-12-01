<!-- @molecule SmartCard — one smart list in the Lists column: its tile, its count large, its name; the open one filled with the tint, told as current. It reads "Today, 4 todos" -->
<script lang="ts">
  import IconTile from '../atoms/IconTile.svelte'
  import type { TileColor } from '../lib/tiles'

  interface Props {
    name: string
    icon: string
    tile: TileColor
    count: number
    /** The open list (never on a stack, where the card leads on). */
    selected: boolean
    onchoose: () => void
    testid: string
  }

  let { name, icon, tile, count, selected, onchoose, testid }: Props = $props()
</script>

<!-- the name comes first in the text (it is what the card is called), the count is drawn above it -->
<button type="button" class="card" class:selected aria-current={selected ? 'true' : undefined} onclick={onchoose} data-testid={testid}>
  <span class="tile"><IconTile color={tile} {icon} size={32} /></span>
  <span class="name" aria-hidden="true">{name}</span>
  <span class="count" aria-hidden="true">{count}</span>
  <span class="sr">{name}, {count} {count === 1 ? 'todo' : 'todos'}</span>
</button>

<style>
  .card {
    position: relative;
    display: grid;
    grid-template-columns: 32px minmax(0, 1fr);
    grid-template-areas:
      'tile count'
      'name name';
    row-gap: 6px;
    min-width: 0;
    min-height: 72px;
    padding: 12px;
    border: 0;
    border-radius: 10px;
    background: var(--todos-row);
    color: var(--todos-label);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .card:active {
    opacity: 0.7;
  }
  .card.selected {
    background: var(--todos-selection);
    color: #fff;
  }
  .tile {
    grid-area: tile;
    display: flex;
  }
  .count {
    grid-area: count;
    justify-self: end;
    font-size: 28px;
    line-height: 32px;
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }
  .name {
    grid-area: name;
    min-width: 0;
    font-size: 17px;
    line-height: 21px;
    font-weight: 600;
    color: var(--todos-label2);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .selected .name {
    color: #fff;
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
</style>
