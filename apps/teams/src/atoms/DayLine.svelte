<!-- @atom DayLine — the line between two days of a channel's messages, with the day's name on it: Today, Yesterday, or the date -->
<script lang="ts">
  interface Props {
    label: string
  }

  let { label }: Props = $props()
</script>

<h2 class="day"><span>{label}</span></h2>

<style>
  .day {
    display: flex;
    align-items: center;
    gap: 12px;
    margin: 16px 16px 4px;
    font: var(--type-footnote);
    font-weight: 600;
    color: var(--label-secondary);
  }
  .day::before,
  .day::after {
    content: '';
    flex: 1;
    border-top: 1px solid var(--separator);
  }
</style>
