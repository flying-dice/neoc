<!-- @molecule ErrorBanner — what a change that did not work ended in, on the service it was about or above the form: titled by what happened, the reason, whether part of it may have been made, and Dismiss -->
<script lang="ts">
  import Glyph from '../atoms/Glyph.svelte'
  import { PARTIAL } from '../lib/format'
  import type { Banner } from '../lib/services.svelte'

  interface Props {
    banner: Banner
    ondismiss: () => void
    testid: string
  }

  let { banner, ondismiss, testid }: Props = $props()
</script>

<div class="banner" role="alert" data-status={banner.status} data-testid={testid}>
  <span class="mark"><Glyph name="exclamationmark_triangle_fill" size={18} /></span>
  <div class="text">
    <strong class="title">{banner.title}</strong>
    <span class="message">{banner.message}</span>
    {#if banner.partial}<span class="partial">{PARTIAL}</span>{/if}
  </div>
  <button type="button" class="dismiss" aria-label="Dismiss" onclick={ondismiss} data-testid="{testid}-dismiss">
    <Glyph name="xmark" size={15} />
  </button>
</div>

<style>
  .banner {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    padding: 8px 4px 8px 14px;
    border-radius: 14px;
    background: var(--f7-list-strong-bg-color);
    min-width: 0;
  }
  .mark {
    flex: none;
    display: inline-flex;
    padding-top: 9px;
    color: var(--services-red);
  }
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding-top: 6px;
    padding-bottom: 6px;
    overflow-wrap: anywhere;
  }
  .title {
    font-size: 17px;
    line-height: 22px;
    font-weight: 600;
    color: var(--f7-text-color);
  }
  .message {
    font-size: 15px;
    line-height: 20px;
    color: var(--f7-text-color);
  }
  .partial {
    font-size: 15px;
    line-height: 20px;
    color: var(--services-label2);
  }
  .dismiss {
    flex: none;
    width: 44px;
    height: 44px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border: 0;
    padding: 0;
    background: none;
    color: var(--services-label2);
    cursor: pointer;
    border-radius: 8px;
  }
</style>
