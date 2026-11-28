import { describe, expect, test } from 'bun:test'
import { HostError } from './channel'
import {
  createHostBridge,
  eventFor,
  isUpdateOf,
  jsonDepth,
  otherAppEventFor,
  MAX_ARGS_BYTES,
  PROTOCOL_VERSION,
  refuseArgs,
  routeToFrame,
  type HostBridge,
  type ToFrame
} from './hostBridge'
import { createCallGate, MAX_IN_FLIGHT_PER_FRAME } from './callGate'
import { contextChange, hostContextOf, type HostContext } from './hostContext'
import { baseServices, ServiceRegistry } from './hostServices'

const FRAME = { name: 'the frame window' }

const context = (over: Partial<HostContext> = {}): HostContext => ({
  ...hostContextOf({
    appearance: 'light',
    displayMode: 'inline',
    availableDisplayModes: ['inline', 'fullscreen']
  }),
  ...over
})

interface Rig {
  bridge: HostBridge
  posted: ToFrame[]
  calls: { method: string; params: Record<string, unknown> }[]
  events: {
    ready: number
    failed: string[]
    problems: string[]
    chords: { key: string; metaKey: boolean; ctrlKey: boolean }[]
  }
  opened: string[]
  flush(): Promise<unknown>
}

function rig(
  call: (method: string, params: Record<string, unknown>) => Promise<unknown> = async () => null,
  services?: (base: ServiceRegistry) => ServiceRegistry
): Rig {
  const posted: ToFrame[] = []
  const calls: { method: string; params: Record<string, unknown> }[] = []
  const events = {
    ready: 0,
    failed: [] as string[],
    problems: [] as string[],
    chords: [] as { key: string; metaKey: boolean; ctrlKey: boolean }[]
  }
  const opened: string[] = []
  let current = context()
  const base = baseServices({
    context: () => current,
    openLink: (url) => opened.push(url.href),
    setDisplayMode: (mode) => {
      current = { ...current, displayMode: mode }
      return mode
    }
  })
  const bridge = createHostBridge({
    appId: 'notes',
    frame: () => FRAME,
    post: (m) => posted.push(m),
    call: (method, params) => {
      calls.push({ method, params })
      return call(method, params)
    },
    services: services ? services(base) : base,
    context: () => current,
    onReady: () => events.ready++,
    onFailed: (m) => events.failed.push(m),
    onProblem: (m) => events.problems.push(m),
    onShortcut: (chord) => events.chords.push(chord)
  })
  const flush = (): Promise<unknown> => new Promise((r) => setTimeout(r, 0))
  return { bridge, posted, calls, events, opened, flush }
}

const request = (
  id: number | string,
  method: string,
  params?: unknown
): { jsonrpc: string; id: number | string; method: string; params?: unknown } => ({
  jsonrpc: '2.0',
  id,
  method,
  ...(params === undefined ? {} : { params })
})

/** A call of one of the frame's own app's methods, the way a page makes it: on the bus, `vos/request`. */
const bus = (id: number | string, method: string, params?: unknown): ReturnType<typeof request> =>
  request(id, 'vos/request', { app: 'notes', method, ...(params === undefined ? {} : { params }) })

describe('the handshake', () => {
  test('ui/initialize is answered with the host’s capabilities, info and context', async () => {
    const { bridge, posted, flush } = rig()
    bridge.receive({
      source: FRAME,
      data: request(1, 'ui/initialize', { protocolVersion: PROTOCOL_VERSION, appCapabilities: {} })
    })
    await flush()
    const reply = posted[0] as { id: number; result: Record<string, unknown> }
    expect(reply.id).toBe(1)
    expect(reply.result.protocolVersion).toBe(PROTOCOL_VERSION)
    expect(reply.result.hostInfo).toEqual({ name: 'vos', version: '1' })
    // the shell arranges windows, so it reports that it draws UI of its own
    expect(reply.result.hostCapabilities).toEqual({
      openLinks: {},
      experimental: { vos: { backend: {}, events: {}, ui: {} } }
    })
    expect(reply.result.hostContext).toMatchObject({
      theme: 'light',
      displayMode: 'inline',
      platform: 'web'
    })
  })

  test('without the app’s capabilities it is an invalid call', async () => {
    const { bridge, posted } = rig()
    bridge.receive({ source: FRAME, data: request(1, 'ui/initialize', { protocolVersion: '1' }) })
    expect(posted).toEqual([
      {
        jsonrpc: '2.0',
        id: 1,
        error: { code: -32602, message: 'ui/initialize needs protocolVersion and appCapabilities' }
      }
    ])
  })

  test('initialized and failed reach the page', () => {
    const { bridge, events } = rig()
    bridge.receive({
      source: FRAME,
      data: { jsonrpc: '2.0', method: 'ui/notifications/initialized', params: {} }
    })
    bridge.receive({
      source: FRAME,
      data: { jsonrpc: '2.0', method: 'vos/failed', params: { message: 'it threw' } }
    })
    bridge.receive({ source: FRAME, data: { jsonrpc: '2.0', method: 'vos/failed' } })
    expect(events.ready).toBe(1)
    expect(events.failed).toEqual(['it threw', 'The app could not start.'])
  })

  test('an error the page did not handle reaches the window, said plainly when the page said nothing', () => {
    const { bridge, events } = rig()
    bridge.receive({
      source: FRAME,
      data: { jsonrpc: '2.0', method: 'vos/error', params: { message: 'Method not found: _save' } }
    })
    bridge.receive({
      source: FRAME,
      data: { jsonrpc: '2.0', method: 'vos/error', params: { message: ' ' } }
    })
    bridge.receive({
      source: { other: true },
      data: { jsonrpc: '2.0', method: 'vos/error', params: { message: 'x' } }
    })
    expect(events.problems).toEqual(['Method not found: _save', 'Something went wrong.'])
  })

  test('a ping is answered', () => {
    const { bridge, posted } = rig()
    bridge.receive({ source: FRAME, data: request('p', 'ping') })
    expect(posted).toEqual([{ jsonrpc: '2.0', id: 'p', result: {} }])
  })
})

describe('requests to another app', () => {
  test('vos/request becomes an app.call for the app it names, and its answer comes back', async () => {
    const { bridge, posted, calls, flush } = rig(async () => ({ id: 1, text: 'milk' }))
    bridge.receive({
      source: FRAME,
      data: request(4, 'vos/request', { app: 'ledger', method: 'add', params: { text: 'milk' } })
    })
    await flush()
    expect(calls).toEqual([
      { method: 'app.call', params: { app: 'ledger', method: 'add', args: { text: 'milk' } } }
    ])
    expect(posted).toEqual([{ jsonrpc: '2.0', id: 4, result: { id: 1, text: 'milk' } }])
  })

  test('a vos/request without an app id or a method name is refused before the host hears of it', async () => {
    const { bridge, posted, calls, flush } = rig()
    bridge.receive({
      source: FRAME,
      data: request(1, 'vos/request', { app: 'Not An Id', method: 'add' })
    })
    bridge.receive({ source: FRAME, data: request(2, 'vos/request', { app: 'ledger' }) })
    bridge.receive({
      source: FRAME,
      data: request(3, 'vos/request', { app: 'ledger', method: 'ui/open-link' })
    })
    await flush()
    expect(calls).toEqual([])
    expect(posted.map((m) => (m as { error: { code: number } }).error.code)).toEqual([
      -32602, -32602, -32602
    ])
  })
})

describe('the page on the RPC bus', () => {
  test('handling, answering and notifying are forwarded to the host for the frame’s own app', async () => {
    const { bridge, calls, flush } = rig()
    bridge.receive({ source: FRAME, data: request(1, 'vos/handle', { method: '_client_confirm' }) })
    bridge.receive({ source: FRAME, data: request(2, 'vos/answer', { call: 7, result: true }) })
    bridge.receive({
      source: FRAME,
      data: request(3, 'vos/notify', { name: '_typing', params: { text: 'hi' } })
    })
    bridge.receive({
      source: FRAME,
      data: request(4, 'vos/unhandle', { method: '_client_confirm' })
    })
    await flush()
    expect(calls).toEqual([
      { method: 'app.handle', params: { app: 'notes', method: '_client_confirm' } },
      { method: 'app.answer', params: { call: 7, result: true } },
      { method: 'app.notify', params: { app: 'notes', name: '_typing', params: { text: 'hi' } } },
      { method: 'app.unhandle', params: { app: 'notes', method: '_client_confirm' } }
    ])
  })

  test('a request reaches the frame only for a method it serves, and its settling only once it was handed one', async () => {
    const { bridge, posted, calls, flush } = rig()
    bridge.receive({ source: FRAME, data: request(1, 'vos/handle', { method: '_client_confirm' }) })
    await flush()
    posted.length = 0
    calls.length = 0
    bridge.serve(5, '_client_confirm', { question: 'Sure?' })
    bridge.settled(5)
    bridge.settled(5)
    bridge.serve(6, 'other', {})
    await flush()
    expect(posted).toEqual([
      {
        jsonrpc: '2.0',
        method: 'vos/serve',
        params: { call: 5, method: '_client_confirm', params: { question: 'Sure?' } }
      },
      { jsonrpc: '2.0', method: 'vos/settled', params: { call: 5 } }
    ])
    // a method the frame does not serve is declined for it, which is no answer
    expect(calls).toEqual([
      {
        method: 'app.answer',
        params: { call: 6, error: { code: -32601, message: "notes's page no longer serves other" } }
      }
    ])
  })
})

describe('the members of the host (vos.members)', () => {
  const ada = {
    id: 'm1',
    kind: 'user',
    name: 'Ada',
    role: 'Owner',
    state: 'active',
    owner: true,
    createdAt: 1
  }
  const coder = {
    id: 'agents:coder',
    kind: 'agent',
    name: 'Coder',
    avatar: 'sparkles',
    role: '',
    state: 'active',
    owner: false,
    createdAt: 2,
    provider: 'agents'
  }
  const host = async (method: string): Promise<unknown> => {
    if (method === 'host.members.me') return { member: ada }
    if (method === 'host.members.list') return { members: [ada, coder] }
    throw new HostError(-32601, `method \`${method}\` not found`)
  }

  test('me, list and get are answered from host.members, as the person signed in', async () => {
    const { bridge, posted, calls, flush } = rig(host)
    bridge.receive({ source: FRAME, data: request(1, 'vos/members/me') })
    bridge.receive({ source: FRAME, data: request(2, 'vos/members/list') })
    bridge.receive({ source: FRAME, data: request(3, 'vos/members/get', { id: 'agents:coder' }) })
    bridge.receive({ source: FRAME, data: request(4, 'vos/members/get', { id: 'nobody' }) })
    await flush()
    expect(calls.map((c) => c.method)).toEqual([
      'host.members.me',
      'host.members.list',
      'host.members.list',
      'host.members.list'
    ])
    expect(posted).toEqual([
      { jsonrpc: '2.0', id: 1, result: { member: ada } },
      { jsonrpc: '2.0', id: 2, result: { members: [ada, coder] } },
      { jsonrpc: '2.0', id: 3, result: { member: coder } },
      { jsonrpc: '2.0', id: 4, result: { member: null } }
    ])
  })

  test('get without an id is refused before the host hears of it', async () => {
    const { bridge, posted, calls, flush } = rig(host)
    bridge.receive({ source: FRAME, data: request(1, 'vos/members/get', { id: 7 }) })
    await flush()
    expect(calls).toEqual([])
    expect((posted[0] as { error: { code: number } }).error.code).toBe(-32602)
  })

  test('what the host refuses comes back with its code, and an answer of another shape is an error', async () => {
    const refused = rig(async () => {
      throw new HostError(
        -32003,
        'this connection is not signed in as anyone: pair the device again'
      )
    })
    refused.bridge.receive({ source: FRAME, data: request(1, 'vos/members/me') })
    const odd = rig(async () => ({ members: [{ id: 'm1' }] }))
    odd.bridge.receive({ source: FRAME, data: request(2, 'vos/members/list') })
    await refused.flush()
    await odd.flush()
    expect(refused.posted).toEqual([
      {
        jsonrpc: '2.0',
        id: 1,
        error: {
          code: -32003,
          message: 'this connection is not signed in as anyone: pair the device again'
        }
      }
    ])
    expect((odd.posted[0] as { error: { message: string } }).error.message).toContain(
      'host.members.list'
    )
  })

  test('a change of a member reaches every frame as host:members.changed, with only its id', () => {
    const { bridge, posted } = rig()
    routeToFrame(bridge, 'notes', 'host.members.changed', { id: 'm2', extra: 'dropped' })
    routeToFrame(bridge, 'notes', 'host.members.changed', { id: 7 })
    expect(posted).toEqual([
      {
        jsonrpc: '2.0',
        method: 'vos/event',
        params: { name: 'host:members.changed', data: { id: 'm2' } }
      }
    ])
  })
})

describe('the app’s own calls', () => {
  test('a plain method name is refused: a page reaches its backend through the bus (vos/request)', async () => {
    const { bridge, posted, calls, flush } = rig(async () => ({ items: [1, 2] }))
    bridge.receive({ source: FRAME, data: request(7, 'list', { limit: 2 }) })
    await flush()
    expect(calls).toEqual([])
    expect(posted).toEqual([
      { jsonrpc: '2.0', id: 7, error: { code: -32601, message: 'This host does not offer list' } }
    ])
  })

  test('an app named in the message envelope is not read: vos/request names the app in its params only', async () => {
    const { bridge, calls, flush } = rig()
    bridge.receive({
      source: FRAME,
      data: {
        ...request(1, 'vos/request', { app: 'notes', method: 'list', params: {} }),
        app: 'agents'
      }
    })
    await flush()
    expect(calls.map((c) => c.params.app)).toEqual(['notes'])
  })

  test('a JSON-RPC error of the host comes back with its code, message and data', async () => {
    const { bridge, posted, flush } = rig(() =>
      Promise.reject(
        new HostError(-32602, 'Invalid params: params.title is required', { field: 'title' })
      )
    )
    bridge.receive({
      source: FRAME,
      data: request(3, 'vos/request', { app: 'notes', method: 'add', params: {} })
    })
    await flush()
    expect(posted).toEqual([
      {
        jsonrpc: '2.0',
        id: 3,
        error: {
          code: -32602,
          message: 'Invalid params: params.title is required',
          data: { field: 'title' }
        }
      }
    ])
  })

  test('any other failure is an internal error with its message', async () => {
    const { bridge, posted, flush } = rig(() => Promise.reject(new Error('socket closed')))
    bridge.receive({
      source: FRAME,
      data: request(4, 'vos/request', { app: 'notes', method: 'add', params: {} })
    })
    await flush()
    expect(posted).toEqual([
      { jsonrpc: '2.0', id: 4, error: { code: -32603, message: 'socket closed' } }
    ])
  })
})

describe('what the host does not offer is refused in words', () => {
  test('a method no service registered (a ui/ or vos/ one, or a plain name) answers "does not offer"', async () => {
    const { bridge, posted, calls } = rig()
    const names = [
      'ui/message',
      'ui/update-model-context',
      'vos/toast',
      'tools/call',
      'resources/read',
      'press'
    ]
    for (const name of names) {
      bridge.receive({ source: FRAME, data: request(name, name, {}) })
    }
    expect(calls).toEqual([])
    expect(posted.map((m) => (m as { error: { code: number; message: string } }).error)).toEqual(
      names.map((name) => ({ code: -32601, message: `This host does not offer ${name}` }))
    )
  })

  test('a page that cannot arrange windows (the standalone one) reports no UI and keeps the rest', async () => {
    const posted: ToFrame[] = []
    const bridge = createHostBridge({
      appId: 'notes',
      frame: () => FRAME,
      post: (m) => posted.push(m),
      call: async () => null,
      services: baseServices({
        context: () =>
          context({ displayMode: 'fullscreen', availableDisplayModes: ['fullscreen'] }),
        openLink: () => {}
      }),
      context: () => context({ displayMode: 'fullscreen', availableDisplayModes: ['fullscreen'] })
    })
    bridge.receive({
      source: FRAME,
      data: request(1, 'ui/initialize', { protocolVersion: '1', appCapabilities: {} })
    })
    const result = (posted[0] as { result: { hostCapabilities: unknown } }).result
    expect(result.hostCapabilities).toEqual({
      openLinks: {},
      experimental: { vos: { backend: {}, events: {} } }
    })
    bridge.receive({
      source: FRAME,
      data: request(2, 'ui/request-display-mode', { mode: 'inline' })
    })
    await new Promise((r) => setTimeout(r, 0))
    expect(posted[1]).toEqual({ jsonrpc: '2.0', id: 2, result: { mode: 'fullscreen' } })
  })

  test('a service only the shell registers is served there, and the page that lacks it says so in words', async () => {
    const shell = rig(undefined, (base) => base.register('vos/toast', () => ({ shown: true })))
    shell.bridge.receive({ source: FRAME, data: request(1, 'vos/toast', {}) })
    await shell.flush()
    expect(shell.posted).toEqual([{ jsonrpc: '2.0', id: 1, result: { shown: true } }])
    const wrapper = rig()
    wrapper.bridge.receive({ source: FRAME, data: request(1, 'vos/toast', {}) })
    expect(wrapper.posted).toEqual([
      {
        jsonrpc: '2.0',
        id: 1,
        error: { code: -32601, message: 'This host does not offer vos/toast' }
      }
    ])
  })

  test('a service registered once is the one both host pages serve', () => {
    const registry = new ServiceRegistry().register('vos/x', () => 1)
    expect(() => registry.register('vos/x', () => 2)).toThrow('registered twice')
  })
})

describe('the services both host pages offer', () => {
  test('ui/open-link opens an http(s) link and refuses anything else with the specification’s code', async () => {
    const { bridge, posted, opened, flush } = rig()
    bridge.receive({
      source: FRAME,
      data: request(1, 'ui/open-link', { url: 'https://example.com/a?b=1' })
    })
    bridge.receive({
      source: FRAME,
      data: request(2, 'ui/open-link', { url: 'javascript:alert(1)' })
    })
    bridge.receive({ source: FRAME, data: request(3, 'ui/open-link', { url: 'not a url' }) })
    bridge.receive({ source: FRAME, data: request(4, 'ui/open-link', {}) })
    await flush()
    expect(opened).toEqual(['https://example.com/a?b=1'])
    const codes = posted.map((m) => ('error' in m ? m.error.code : 0))
    expect(codes).toEqual([0, -32000, -32000, -32602])
  })

  test('ui/request-display-mode answers with the mode it ended in, and the current one when it cannot', async () => {
    const { bridge, posted, flush } = rig()
    bridge.receive({
      source: FRAME,
      data: request(1, 'ui/request-display-mode', { mode: 'fullscreen' })
    })
    bridge.receive({ source: FRAME, data: request(2, 'ui/request-display-mode', { mode: 'pip' }) })
    bridge.receive({
      source: FRAME,
      data: request(3, 'ui/request-display-mode', { mode: 'sideways' })
    })
    await flush()
    expect(posted[0]).toEqual({ jsonrpc: '2.0', id: 1, result: { mode: 'fullscreen' } })
    expect(posted[1]).toEqual({ jsonrpc: '2.0', id: 2, result: { mode: 'fullscreen' } }) // pip is not available: the current mode
    expect((posted[2] as { error: { code: number } }).error.code).toBe(-32602)
  })
})

describe('what comes from the page and what goes into the frame', () => {
  test('a message from another window is ignored', async () => {
    const { bridge, calls, posted, events, flush } = rig()
    bridge.receive({ source: { other: true }, data: bus(1, 'list', {}) })
    bridge.receive({
      source: { other: true },
      data: { jsonrpc: '2.0', method: 'ui/notifications/initialized' }
    })
    bridge.receive({ source: null, data: bus(1, 'list') })
    await flush()
    expect(calls).toEqual([])
    expect(posted).toEqual([])
    expect(events).toEqual({ ready: 0, failed: [], problems: [], chords: [] })
  })

  test('a call that cannot be read is answered, so the page’s promise settles', async () => {
    const { bridge, posted, calls, flush } = rig()
    bridge.receive({ source: FRAME, data: { jsonrpc: '2.0', id: 1, method: '' } })
    bridge.receive({ source: FRAME, data: { jsonrpc: '2.0', id: 2, method: 'x'.repeat(129) } })
    bridge.receive({ source: FRAME, data: { jsonrpc: '2.0', id: 3, method: 7 } })
    await flush()
    expect(calls).toEqual([])
    expect(posted).toEqual([
      {
        jsonrpc: '2.0',
        id: 1,
        error: { code: -32600, message: 'A method name is 1 to 128 characters' }
      },
      {
        jsonrpc: '2.0',
        id: 2,
        error: { code: -32600, message: 'A method name is 1 to 128 characters' }
      },
      {
        jsonrpc: '2.0',
        id: 3,
        error: { code: -32600, message: 'That is not a call: it needs a method name' }
      }
    ])
  })

  test('messages that are not calls at all are dropped', async () => {
    const { bridge, calls, posted, flush } = rig()
    for (const data of [
      null,
      'rpc',
      { t: 'rpc', id: 1, method: 'list' },
      { jsonrpc: '1.0', id: 1, method: 'list' },
      { jsonrpc: '2.0', id: 1 },
      { jsonrpc: '2.0', id: 1.5, method: 'list' },
      { jsonrpc: '2.0', id: -1, method: 7 }
    ])
      bridge.receive({ source: FRAME, data })
    await flush()
    expect(calls).toEqual([])
    expect(posted).toEqual([])
  })

  test('a call whose arguments are too big or too deep is refused before it reaches the connection', async () => {
    const { bridge, posted, calls, flush } = rig()
    bridge.receive({
      source: FRAME,
      data: bus(1, 'add', { title: 'x'.repeat(2 * 1024 * 1024) })
    })
    let deep: unknown = 1
    for (let i = 0; i < 150; i++) deep = [deep]
    bridge.receive({ source: FRAME, data: bus(2, 'add', deep) })
    const cyclic: Record<string, unknown> = {}
    cyclic.self = cyclic
    bridge.receive({ source: FRAME, data: bus(3, 'add', cyclic) })
    await flush()
    expect(calls, 'nothing reached the host connection').toEqual([])
    expect(posted.map((m) => (m as { error: { code: number; message: string } }).error)).toEqual([
      { code: -32602, message: expect.stringContaining('a call may carry at most 1,000,000') },
      { code: -32602, message: 'The arguments are nested more than 100 levels deep' },
      { code: -32602, message: expect.stringContaining('The arguments cannot be sent') }
    ])
  })

  test('arguments just under the limit go through', async () => {
    const { bridge, calls, flush } = rig()
    bridge.receive({
      source: FRAME,
      data: bus(1, 'add', { title: 'x'.repeat(MAX_ARGS_BYTES - 100) })
    })
    await flush()
    expect(calls.length).toBe(1)
  })

  test('events and context changes go into the frame in the specification’s notifications', () => {
    const { bridge, posted } = rig()
    bridge.event('tasks.changed', { n: 1 })
    bridge.contextChanged({ theme: 'dark' })
    bridge.contextChanged({})
    expect(posted).toEqual([
      {
        jsonrpc: '2.0',
        method: 'vos/event',
        params: { app: 'notes', own: true, name: 'tasks.changed', data: { n: 1 } }
      },
      { jsonrpc: '2.0', method: 'ui/notifications/host-context-changed', params: { theme: 'dark' } }
    ])
  })

  test("another app's public events reach the frame once it subscribed to that app, its private ones never", () => {
    const { bridge, posted } = rig()
    bridge.appEvent('ledger', 'added', { n: 1 })
    expect(posted, 'not subscribed: nothing').toEqual([])
    bridge.receive({
      source: FRAME,
      data: { jsonrpc: '2.0', method: 'vos/subscribe', params: { app: 'ledger' } }
    })
    bridge.receive({
      source: FRAME,
      data: { jsonrpc: '2.0', method: 'vos/subscribe', params: { app: 'Not An Id' } }
    })
    bridge.appEvent('ledger', 'added', { n: 2 })
    bridge.appEvent('ledger', '_tick', { n: 3 })
    bridge.appEvent('ledger', 'host:reconnected', null)
    bridge.appEvent('other', 'added', { n: 4 })
    expect(posted).toEqual([
      {
        jsonrpc: '2.0',
        method: 'vos/event',
        params: { app: 'ledger', name: 'added', data: { n: 2 } }
      }
    ])
  })

  test("otherAppEventFor: an app.event of another app than the frame's", () => {
    const params = { app: 'ledger', name: 'added', data: 1 }
    expect(otherAppEventFor('notes', 'app.event', params)).toEqual(params)
    expect(otherAppEventFor('ledger', 'app.event', params)).toBeNull()
    expect(otherAppEventFor('notes', 'app.installed', params)).toBeNull()
  })

  test("isUpdateOf: an app.updated of the frame's own app, and of no other", () => {
    expect(isUpdateOf('notes', 'app.updated', { app: 'notes' })).toBe(true)
    expect(isUpdateOf('notes', 'app.updated', { app: 'ledger' })).toBe(false)
    expect(isUpdateOf('notes', 'app.installed', { app: 'notes' })).toBe(false)
    expect(isUpdateOf('notes', 'app.updated', {})).toBe(false)
  })

  test('the first thing the page says, ui/initialize, is its hello, whether or not it was a good one', () => {
    let hellos = 0
    const bridge = createHostBridge({
      appId: 'notes',
      frame: () => FRAME,
      post: () => {},
      call: async () => null,
      services: baseServices({ context: () => context(), openLink: () => {} }),
      context: () => context(),
      onHello: () => hellos++
    })
    bridge.receive({
      source: FRAME,
      data: request(1, 'ui/initialize', { protocolVersion: '1', appCapabilities: {} })
    })
    bridge.receive({ source: FRAME, data: request(2, 'ui/initialize', { protocolVersion: '1' }) })
    bridge.receive({
      source: { other: true },
      data: request(3, 'ui/initialize', { protocolVersion: '1', appCapabilities: {} })
    })
    expect(hellos).toBe(2)
  })

  test('a burst of calls completes through the gate, never with more in flight than it allows', async () => {
    let now = 0
    let peak = 0
    const { bridge, posted } = rig(async () => {
      now += 1
      peak = Math.max(peak, now)
      await new Promise((r) => setTimeout(r, 1))
      now -= 1
      return 'ok'
    })
    for (let id = 0; id < 200; id++) bridge.receive({ source: FRAME, data: bus(id, 'echo', {}) })
    for (let i = 0; i < 200 && posted.length < 200; i++) await new Promise((r) => setTimeout(r, 5))
    expect(posted.length).toBe(200)
    expect(posted.every((m) => 'result' in m)).toBe(true)
    expect(peak).toBeLessThanOrEqual(MAX_IN_FLIGHT_PER_FRAME)
  })

  test('teardown asks the frame and settles on its answer, or after the wait', async () => {
    const { bridge, posted } = rig()
    const done = bridge.teardown('closed')
    const asked = posted[0] as { id: number; method: string; params: unknown }
    expect(asked).toMatchObject({
      jsonrpc: '2.0',
      method: 'ui/resource-teardown',
      params: { reason: 'closed' }
    })
    bridge.receive({ source: FRAME, data: { jsonrpc: '2.0', id: asked.id, result: {} } })
    await done
    const slow = rig().bridge.teardown('closed', 5)
    await slow
  })

  test('a disposed bridge neither acts nor answers', async () => {
    const { bridge, posted, calls, flush } = rig(
      () => new Promise((r) => setTimeout(() => r('late'), 20))
    )
    bridge.receive({ source: FRAME, data: bus(1, 'list') })
    await flush()
    bridge.dispose()
    bridge.receive({ source: FRAME, data: bus(2, 'list') })
    bridge.event('changed', null)
    await new Promise((r) => setTimeout(r, 40))
    expect(calls.length).toBe(1)
    expect(posted).toEqual([])
  })
})

describe('the host context', () => {
  test('comes from the appearance and the modes the page can show, with the browser’s locale and zone', () => {
    const c = hostContextOf({
      appearance: 'dark',
      displayMode: 'fullscreen',
      availableDisplayModes: ['fullscreen']
    })
    expect(c.theme).toBe('dark')
    expect(c.displayMode).toBe('fullscreen')
    expect(c.availableDisplayModes).toEqual(['fullscreen'])
    expect(c.platform).toBe('web')
    expect(c.timeZone.length).toBeGreaterThan(0)
    expect(c.locale.length).toBeGreaterThan(0)
  })

  test('a change is the fields that differ', () => {
    const before = context()
    expect(contextChange(before, { ...before, theme: 'dark' })).toEqual({ theme: 'dark' })
    expect(contextChange(before, before)).toEqual({})
    expect(
      contextChange(before, {
        ...before,
        availableDisplayModes: ['fullscreen'],
        displayMode: 'fullscreen'
      })
    ).toEqual({ availableDisplayModes: ['fullscreen'], displayMode: 'fullscreen' })
  })
})

describe('the arguments of a call', () => {
  test('are measured in bytes, not characters', () => {
    expect(refuseArgs({ t: 'é'.repeat(MAX_ARGS_BYTES / 2 + 10) })).toContain('bytes')
    expect(refuseArgs({ t: 'a'.repeat(1000) })).toBeNull()
    expect(refuseArgs(undefined)).toBeNull()
    expect(refuseArgs(null)).toBeNull()
  })
  test('depth counts open arrays and objects outside strings', () => {
    expect(jsonDepth('[[{"a":[1]}]]')).toBe(4)
    expect(jsonDepth('{"a":"[[[[ \\" ]]]]"}')).toBe(1)
    expect(jsonDepth('1')).toBe(0)
  })
})

describe('eventFor', () => {
  test('is the event of an app.event notification for this app', () => {
    expect(
      eventFor('notes', 'app.event', { app: 'notes', name: 'changed', data: { n: 1 } })
    ).toEqual({
      name: 'changed',
      data: { n: 1 }
    })
  })
  test('is nothing for another app, another notification or a malformed one', () => {
    expect(
      eventFor('notes', 'app.event', { app: 'agents', name: 'changed', data: null })
    ).toBeNull()
    expect(eventFor('notes', 'window.open', { app: 'notes', name: 'x', data: null })).toBeNull()
    expect(eventFor('notes', 'app.event', { app: 'notes' })).toBeNull()
  })

  test('a call refused because too many wait for the frame carries the host’s busy code (-32000), not the client’s timeout code', async () => {
    const posted: ToFrame[] = []
    const context = hostContextOf({
      appearance: 'light',
      displayMode: 'inline',
      availableDisplayModes: ['inline']
    })
    const bridge = createHostBridge({
      appId: 'notes',
      frame: () => FRAME,
      post: (m) => posted.push(m),
      call: () => new Promise(() => undefined), // the host never answers
      services: baseServices({
        context: () => context,
        openLink: () => undefined,
        setDisplayMode: (m) => m
      }),
      context: () => context,
      gate: createCallGate({ total: 1, perFrame: 1, maxWaiting: 1 })
    })
    for (const id of [1, 2, 3]) bridge.receive({ source: FRAME, data: bus(id, 'list', {}) })
    await new Promise((r) => setTimeout(r, 0))
    const refused = posted.filter((m) => 'error' in m)
    expect(refused).toHaveLength(1) // the first runs, the second waits, the third is refused
    expect(refused[0]).toMatchObject({ id: 3, error: { code: -32000 } })
  })
})

describe("the shell's shortcut pressed in the frame", () => {
  test('the search chord is passed on, and nothing else a page says is a key', () => {
    const { bridge, events } = rig()
    const say = (params: unknown): void =>
      bridge.receive({ source: FRAME, data: { jsonrpc: '2.0', method: 'vos/shortcut', params } })
    say({ key: 'k', metaKey: true, ctrlKey: false })
    say({ key: 'k', ctrlKey: 'yes' }) // not a boolean: not held
    say({ key: 'Enter', metaKey: true }) // any other key is not the shell's
    say(undefined)
    expect(events.chords).toEqual([
      { key: 'k', metaKey: true, ctrlKey: false },
      { key: 'k', metaKey: false, ctrlKey: false }
    ])
  })
})
