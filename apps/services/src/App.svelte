<script lang="ts">
  import { App, f7, f7ready } from 'framework7-svelte'
  import { Services, type ServicesEvents, type ServicesRpc } from './lib/services.svelte'
  import ServicesPage from './pages/ServicesPage.svelte'

  // The composition root: the one place the state meets the real backend (the app's private methods on the bus, the
  // global `RPC`), the host's events and appearance, and Framework7.
  const rpc: ServicesRpc = {
    overview: () => RPC.send_request('services', '_overview'),
    start: (params) => RPC.send_request('services', '_start', params),
    stop: (params) => RPC.send_request('services', '_stop', params),
    restart: (params) => RPC.send_request('services', '_restart', params),
    configure: (params) => RPC.send_request('services', '_configure', params),
    register: (params) => RPC.send_request('services', '_register', params),
    unregister: (params) => RPC.send_request('services', '_unregister', params)
  }
  const events: ServicesEvents = { on: (name, fn) => vos.host.on(name, fn) }
  const services = new Services(rpc, events)

  // The page follows the host's appearance (the bridge's `vos.host.theme`, and each change of the host context), and
  // Framework7's dark mode is its `dark` class on this frame's own <html>.
  const dark = (): boolean => vos.host.theme === 'dark'
  const params = { name: 'Services', theme: 'ios', darkMode: dark(), touch: { tapHold: false } }

  f7ready(() => {
    vos.host.on_context(() => f7.setDarkMode(dark()))
  })
</script>

<App {...params} class="services-app">
  <ServicesPage {services} />
</App>

<style>
  /*
   * The app's colours, on its own root (Framework7 mounts every page and modal inside it): the design's tokens
   * (prototype `Tok`), which hold 4.5:1 for text in both appearances where iOS's #007aff and #ff3b30 do not on white.
   * Framework7's own `dark` class on this frame's <html> switches them.
   */
  :global(.services-app) {
    --f7-theme-color: #0066cc;
    --f7-theme-color-rgb: 0, 102, 204;
    --f7-theme-color-shade: #0055aa;
    --f7-theme-color-tint: #1a80e6;
    --services-red: #d70015;
    /*
     * Framework7 resolves these from the theme colour on <html>, outside this root: set here so alerts, action sheets
     * and the search's links take the app's colour too
     */
    --f7-dialog-button-text-color: var(--f7-theme-color);
    --f7-actions-button-text-color: var(--f7-theme-color);
    --f7-searchbar-link-color: var(--f7-theme-color);
    /* a chosen row: white on it holds 4.5:1 */
    --services-selection: #0066cc;
    --f7-menu-list-item-selected-bg-color: var(--services-selection);
    --f7-menu-list-item-selected-text-color: #fff;
    /* secondary text (the design's label2: 60 60 67 at 75%) and tertiary (30%) */
    --services-label2: rgba(60, 60, 67, 0.75);
    --services-label3: rgba(60, 60, 67, 0.3);
    --f7-list-item-text-text-color: var(--services-label2);
    --f7-list-item-after-text-color: var(--services-label2);
    --f7-list-item-footer-text-color: var(--services-label2);
    --f7-block-footer-text-color: var(--services-label2);
    --f7-list-chevron-icon-color: var(--services-label3);
    /*
     * The design's surfaces and bars (Framework7's variables, not new rules): the grouped background under every
     * column, bars 50 points high on that same background with no hairline, rows on the grouped-row fill.
     */
    --f7-page-bg-color: #f2f2f7;
    --f7-list-strong-bg-color: #fff;
    --f7-bars-bg-color: #f2f2f7;
    --f7-bars-bg-color-rgb: 242, 242, 247;
    --f7-bars-translucent-opacity: 1;
    --f7-navbar-height: 50px;
    --f7-navbar-title-font-size: 17px;
    --f7-navbar-large-title-padding-left: 24px;
    --f7-navbar-large-title-height: 44px;
    --f7-navbar-large-title-padding-vertical: 4px;
    --f7-block-footer-font-size: 13px;
    --services-hairline: rgba(60, 60, 67, 0.29);
    --f7-list-item-border-color: var(--services-hairline);
    /* the search field's fill (fill-quaternary over the grouped background) and the menus' and alerts' surface */
    --services-search-fill: rgba(116, 116, 128, 0.08);
    --services-elevated: #fff;
    /* the system green of a switch that is on (the standard control's own colour) */
    --f7-toggle-active-color: #34c759;
    /* the state tiles and status dots (decision 003: the word says it, the colour repeats it) */
    --services-tile-green: #34c759;
    --services-tile-gray: #8e8e93;
    --services-tile-red: #ff3b30;
    --services-tile-orange: #ff9500;
    --services-tile-indigo: #5856d6;
    --services-tile-teal: #30b0c7;
    --services-mark-green: #1f7a35;
    --services-mark-gray: #6e6e73;
    --services-mark-red: #d70015;
    --services-mark-orange: #b25000;
    --services-mark-indigo: #5856d6;
    --services-mark-teal: #1b7f93;
    /* the glyph on each tile: white or black, whichever holds the higher contrast (prototype `Tok.glyph`) */
    --services-glyph-green: #000;
    --services-glyph-gray: #000;
    --services-glyph-red: #000;
    --services-glyph-orange: #000;
    --services-glyph-indigo: #fff;
    --services-glyph-teal: #000;
  }
  :global(html.dark .services-app) {
    --f7-theme-color: #409cff;
    --f7-theme-color-rgb: 64, 156, 255;
    --f7-theme-color-shade: #1a88ff;
    --f7-theme-color-tint: #66b0ff;
    --services-red: #ff6961;
    --services-selection: #2d6db3;
    --services-label2: rgba(235, 235, 245, 0.6);
    --services-label3: rgba(235, 235, 245, 0.3);
    --f7-page-bg-color: #1c1c1e;
    --f7-list-strong-bg-color: #2c2c2e;
    --f7-bars-bg-color: #1c1c1e;
    --f7-bars-bg-color-rgb: 28, 28, 30;
    --services-hairline: rgba(84, 84, 88, 0.6);
    --services-search-fill: rgba(118, 118, 128, 0.18);
    --services-elevated: #1c1c1e;
    --f7-toggle-active-color: #30d158;
    --services-tile-green: #30d158;
    --services-tile-gray: #98989d;
    --services-tile-red: #ff453a;
    --services-tile-orange: #ff9f0a;
    --services-tile-indigo: #5e5ce6;
    --services-tile-teal: #40c8e0;
    --services-mark-green: #30d158;
    --services-mark-gray: #98989d;
    --services-mark-red: #ff6961;
    --services-mark-orange: #ff9f0a;
    --services-mark-indigo: #8e8cf5;
    --services-mark-teal: #40c8e0;
  }
  :global(.services-app .color-red) {
    --f7-theme-color: var(--services-red);
  }
  /* visible focus for the keyboard (Framework7 takes the outline off links and fields) */
  :global(.services-app :is(a, button, [tabindex]):focus-visible) {
    outline: 2px solid var(--f7-theme-color);
    outline-offset: -2px;
  }
</style>
