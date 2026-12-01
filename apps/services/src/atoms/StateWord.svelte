<!-- @atom StateWord — a state in words with a dot in its colour (decision 003: the word carries the meaning, the dot repeats it) -->
<script lang="ts">
  import { stateLabel, toneOf } from '../lib/format'

  interface Props {
    state: VosApp.Services.State
    /** The text after the word (`Running · Up 3 days` in a header). */
    detail?: string
  }

  let { state, detail }: Props = $props()
</script>

<span class="state"
  ><span class="dot" style:--dot="var(--services-mark-{toneOf(state)})" aria-hidden="true"></span><span class="word"
    >{stateLabel(state)}{detail ? ` · ${detail}` : ''}</span
  ></span
>

<style>
  .state {
    display: inline-flex;
    align-items: baseline;
    gap: 6px;
    min-width: 0;
  }
  .dot {
    flex: none;
    width: 9px;
    height: 9px;
    border-radius: 50%;
    background-color: var(--dot);
    align-self: center;
  }
  .word {
    min-width: 0;
    overflow-wrap: anywhere;
  }
</style>
