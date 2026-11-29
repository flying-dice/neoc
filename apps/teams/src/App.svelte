<script lang="ts">
  import { Teams, type TeamsEvents, type TeamsMembers, type TeamsRpc } from './lib/teams.svelte'
  import TeamsPage from './pages/TeamsPage.svelte'

  // The composition root: the one place the state meets the real backend (the app's private methods on the bus, the
  // global `RPC`), the host's events and its members.
  const rpc: TeamsRpc = {
    channels: () => RPC.send_request('teams', '_channels'),
    create: (params) => RPC.send_request('teams', '_create_channel', params),
    rename: (params) => RPC.send_request('teams', '_rename_channel', params),
    archive: (params) => RPC.send_request('teams', '_archive_channel', params),
    open: (params) => RPC.send_request('teams', '_open', params),
    read: (params) => RPC.send_request('teams', '_read', params),
    send: (params) => RPC.send_request('teams', '_send', params),
    addPeople: (params) => RPC.send_request('teams', '_add_people', params),
    addAgent: (params) => RPC.send_request('teams', '_add_agent', params),
    removeAgent: (params) => RPC.send_request('teams', '_remove_agent', params),
    retry: (params) => RPC.send_request('teams', '_retry', params),
    stop: (params) => RPC.send_request('teams', '_stop', params)
  }
  // the app's notifications come from the bus, the host's events (`host:...`) from the host
  const events: TeamsEvents = {
    on: (name, fn) => {
      const heard = fn as (data: unknown) => void
      switch (name) {
        case 'posted':
          return RPC.on_notification('teams', '_posted', heard)
        case 'piece':
          return RPC.on_notification('teams', '_piece', heard)
        case 'changed':
          return RPC.on_notification('teams', '_changed', heard)
        case 'activity':
          return RPC.on_notification('teams', '_activity', heard)
        default:
          return vos.host.on(name, heard)
      }
    }
  }
  const members: TeamsMembers = {
    me: () => vos.members.me(),
    list: () => vos.members.list(),
    onChange: (fn) => vos.members.on_change(() => fn()),
    warn: (message, fields) => vos.tracing.warn(message, fields)
  }
  const teams = new Teams(rpc, events, members)
</script>

<TeamsPage {teams} onlink={(url) => void vos.host.open_link(url).catch(() => {})} />
