<script lang="ts">
  import { App, f7, f7ready } from 'framework7-svelte'
  import { Todos, type TodosEvents, type TodosRpc } from './lib/todos.svelte'
  import TodosPage from './pages/TodosPage.svelte'

  // The composition root: the one place the state meets the real backend (the app's private methods on the bus, the
  // global `RPC`), the host's events and appearance, and Framework7.
  const rpc: TodosRpc = {
    board: () => RPC.send_request('todos', '_board'),
    addList: (params) => RPC.send_request('todos', '_add_list', params),
    removeList: (params) => RPC.send_request('todos', '_remove_list', params),
    add: (params) => RPC.send_request('todos', '_add', params),
    update: (params) => RPC.send_request('todos', '_update', params),
    toggle: (params) => RPC.send_request('todos', '_toggle', params),
    remove: (params) => RPC.send_request('todos', '_remove', params)
  }
  const events: TodosEvents = {
    on: (name, fn) => (name === 'todos_changed' ? RPC.on_notification('todos', 'todos_changed', fn) : vos.host.on(name, fn))
  }
  const todos = new Todos(rpc, events)

  // The page follows the host's appearance (the bridge's `vos.host.theme`, and each change of the host context), and
  // Framework7's dark mode is its `dark` class on this frame's own <html>.
  const dark = (): boolean => vos.host.theme === 'dark'
  // solid modals and bars, as the design draws them (no blur through the toast, alert and menu)
  const params = { name: 'Todos', theme: 'ios', darkMode: dark(), iosTranslucentModals: false, iosTranslucentBars: false, touch: { tapHold: false } }

  f7ready(() => {
    vos.host.on_context(() => f7.setDarkMode(dark()))
  })
</script>

<App {...params} class="todos-app">
  <TodosPage {todos} />
</App>

<style>
  /*
   * The app's colours, on its own root (Framework7 mounts every page and modal inside it), as the design's tokens have
   * them: the vos tint and red, which hold 4.5:1 for text in both appearances where iOS's #007aff and #ff3b30 do not on
   * white, the grouped background under every column with rows on the grouped-row fill, and the secondary label.
   * Framework7's own `dark` class on this frame's <html> switches them.
   */
  :global(.todos-app) {
    --f7-theme-color: #0066cc;
    --f7-theme-color-rgb: 0, 102, 204;
    --f7-theme-color-shade: #0055aa;
    --f7-theme-color-tint: #1a80e6;
    --todos-red: #d70015;
    /* a chosen row or card: white on it holds 4.5:1 */
    --todos-selection: #0066cc;
    --todos-label: #000;
    --todos-label2: rgba(60, 60, 67, 0.75);
    --todos-label3: rgba(60, 60, 67, 0.3);
    --todos-hairline: rgba(60, 60, 67, 0.29);
    --todos-grouped: #f2f2f7;
    --todos-row: #fff;
    --todos-elevated: #fff;
    --todos-fill3: rgba(118, 118, 128, 0.12);
    --f7-text-color: var(--todos-label);
    --f7-list-item-text-text-color: var(--todos-label2);
    --f7-list-item-after-text-color: var(--todos-label2);
    --f7-list-item-footer-text-color: var(--todos-label2);
    --f7-block-footer-text-color: var(--todos-label2);
    --f7-block-title-text-color: var(--todos-label2);
    --f7-list-chevron-icon-color: var(--todos-label3);
    --f7-input-placeholder-color: var(--todos-label2);
    /* the surfaces and bars (Framework7's variables, not new rules): bars 50 points high on the grouped background */
    --f7-page-bg-color: var(--todos-grouped);
    --f7-list-strong-bg-color: var(--todos-row);
    --f7-bars-bg-color: var(--todos-grouped);
    --f7-bars-bg-color-rgb: 242, 242, 247;
    --f7-bars-translucent-opacity: 1;
    --f7-bars-border-color: var(--todos-hairline);
    --f7-navbar-height: 50px;
    --f7-navbar-title-font-size: 17px;
    --f7-navbar-large-title-font-size: 34px;
    --f7-navbar-large-title-padding-left: 24px;
    --f7-navbar-large-title-height: 41px;
    --f7-navbar-large-title-line-height: 41px;
    --f7-navbar-large-title-padding-vertical: 0px;
    --f7-navbar-large-title-letter-spacing: 0.01em;
    --f7-list-item-border-color: var(--todos-hairline);
    --f7-list-border-color: transparent;
    --f7-list-inset-border-radius: 10px;
    --f7-list-font-size: 17px;
    --f7-list-item-title-font-size: 17px;
    --f7-list-item-after-font-size: 17px;
    --f7-list-item-padding-horizontal: 16px;
    --f7-toggle-active-color: #34c759;
    --f7-dialog-bg-color: var(--todos-elevated);
    --f7-dialog-width: 270px;
    --f7-popover-bg-color: var(--todos-elevated);
    --f7-calendar-today-text-color: var(--f7-theme-color);
    --f7-calendar-selected-bg-color: var(--todos-selection);
  }
  :global(html.dark .todos-app) {
    --f7-theme-color: #409cff;
    --f7-theme-color-rgb: 64, 156, 255;
    --f7-theme-color-shade: #1a88ff;
    --f7-theme-color-tint: #66b0ff;
    --todos-red: #ff6961;
    --todos-selection: #2d6db3;
    --todos-label: #fff;
    --todos-label2: rgba(235, 235, 245, 0.6);
    --todos-label3: rgba(235, 235, 245, 0.3);
    --todos-hairline: rgba(84, 84, 88, 0.6);
    --todos-grouped: #1c1c1e;
    --todos-row: #2c2c2e;
    --todos-elevated: #1c1c1e;
    --todos-fill3: rgba(118, 118, 128, 0.24);
    --f7-bars-bg-color-rgb: 28, 28, 30;
    --f7-toggle-active-color: #30d158;
  }
  :global(.todos-app .color-red) {
    --f7-theme-color: var(--todos-red);
  }
  /* Framework7 draws a row's chevron from an icon font's ligature: drawn, not read out ("chevron_right" in the name) */
  :global(.todos-app .list .item-link .item-inner::before) {
    content: var(--f7-list-chevron-icon-right) / '';
  }
  /* visible focus for the keyboard (Framework7 takes the outline off links and fields) */
  :global(.todos-app :is(a, button, input, [tabindex]):focus-visible) {
    outline: 2px solid var(--f7-theme-color);
    outline-offset: -2px;
  }
</style>
