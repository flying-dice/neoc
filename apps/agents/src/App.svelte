<script lang="ts">
  import { Agents, type AgentsEvents, type AgentsMembers, type AgentsRpc } from './lib/agents.svelte'
  import AgentsPage from './pages/AgentsPage.svelte'

  // The composition root: the one place the state meets the real backend (the app's private methods on the bus, the
  // global `RPC`), the host's events and its members.
  const rpc: AgentsRpc = {
    agents: () => RPC.send_request('agents', '_agents'),
    addAgent: (params) => RPC.send_request('agents', '_add_agent', params),
    updateAgent: (params) => RPC.send_request('agents', '_update_agent', params),
    removeAgent: (params) => RPC.send_request('agents', '_remove_agent', params),
    engine: () => RPC.send_request('agents', '_engine'),
    connect: (params) => RPC.send_request('agents', '_connect', params),
    secrets: () => RPC.send_request('agents', '_secrets'),
    skills: () => RPC.send_request('agents', '_skills'),
    images: () => RPC.send_request('agents', '_images'),
    chats: () => RPC.send_request('agents', '_chats'),
    open: (params) => RPC.send_request('agents', '_open', params),
    readItem: (params) => RPC.send_request('agents', '_read_item', params),
    earlier: (params) => RPC.send_request('agents', '_earlier', params),
    send: (params) => RPC.send_request('agents', '_send', params),
    answer: (params) => RPC.send_request('agents', '_answer', params),
    stop: (params) => RPC.send_request('agents', '_stop', params),
    removeChat: (params) => RPC.send_request('agents', '_remove_chat', params)
  }
  // the app's notifications come from the bus, the host's events (`host:...`) from the host
  const events: AgentsEvents = {
    on: (name, fn) => {
      switch (name) {
        case 'item':
          return RPC.on_notification('agents', '_item', fn)
        case 'piece':
          return RPC.on_notification('agents', '_piece', fn)
        case 'item_changed':
          return RPC.on_notification('agents', '_item_changed', fn)
        case 'turn':
          return RPC.on_notification('agents', '_turn', fn)
        default:
          return vos.host.on(name, fn)
      }
    }
  }
  const members: AgentsMembers = {
    list: () => vos.members.list(),
    onChange: (fn) => vos.members.on_change(() => fn()),
    warn: (message, fields) => vos.tracing.warn(message, fields)
  }
  const agents = new Agents(rpc, events, members)
</script>

<AgentsPage {agents} onlink={(url) => void vos.host.open_link(url).catch(() => {})} />
