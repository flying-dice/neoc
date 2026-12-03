// The host's bridge for the headless UI checks: the globals `RPC` and `vos` over the fake backend, with the design's ten
// services. `?theme=dark`; `?state=` picks a designed state: empty, nomanager, loading, loadfail, wide (content that
// stresses width), readonly, unsupported, nokeep, deny (every change refused), partial (refused part-way), slow (a
// change takes a while, to see the busy state). `&deny` refuses every change in any state.
import { DESIGN_SERVICES, SYSTEMD, createFailingBackend, createFakeBackend, createSilentBackend, type FakeBackend } from '../src/lib/fakeApi'

type Service = VosApp.Services.Service

const LONG_WORD = 'supercalifragilisticexpialidocious'.repeat(5)
const LONG_PATH = `/opt/${'very-long-folder-name/'.repeat(8)}${'binary'.repeat(12)}`
/** Services whose content stresses width (`?state=wide`): every kind of long thing a service can hold. */
const wide: Service[] = [
  {
    label: `wide-${'n'.repeat(180)}`,
    description: `A description with ${LONG_WORD} in it and https://example.com/${'segment-'.repeat(20)}end`,
    state: 'running',
    stateDetail: `Up for ${LONG_WORD}`,
    autostart: true,
    program: LONG_PATH,
    args: [`--config=${LONG_PATH}.conf`, `--${'flag'.repeat(40)}`, 'short'],
    workingDirectory: `/var/lib/${'deep/'.repeat(30)}end`,
    environment: [{ name: `VARIABLE_${'X'.repeat(60)}`, value: 'v'.repeat(200) }],
    restart: 'on_failure',
    restartDelaySecs: 86400,
    user: `user-${'u'.repeat(80)}`,
    path: `/etc/systemd/system/${'unit-'.repeat(30)}.service`
  },
  ...DESIGN_SERVICES
]

const params = new URLSearchParams(location.search)
const state = params.get('state')
const backend: FakeBackend =
  state === 'loadfail'
    ? createFailingBackend('The host didn’t answer. Check that it is running, then try again.')
    : state === 'loading'
      ? createSilentBackend()
      : state === 'nomanager'
        ? createFakeBackend({ problem: 'This machine has no service manager the app can use.' })
        : createFakeBackend({
            services: state === 'empty' ? [] : state === 'wide' ? wide : DESIGN_SERVICES,
            denyAll: state === 'deny' || state === 'partial' || params.has('deny'),
            partial: state === 'partial',
            pace: state === 'slow' ? 1500 : 0,
            manager:
              state === 'readonly'
                ? { kind: 'launchd', configurable: [] }
                : state === 'unsupported'
                  ? { reported: SYSTEMD.reported.filter((r) => r !== 'restart' && r !== 'user') }
                  : state === 'nokeep'
                    ? { installOptions: SYSTEMD.installOptions.filter((o) => o !== 'restart_delay_secs') }
                    : {}
          })
const methods: Record<string, (p: never) => Promise<unknown>> = {
  _overview: () => backend.rpc.overview(),
  _start: (p) => backend.rpc.start(p),
  _stop: (p) => backend.rpc.stop(p),
  _restart: (p) => backend.rpc.restart(p),
  _configure: (p) => backend.rpc.configure(p),
  _register: (p) => backend.rpc.register(p),
  _unregister: (p) => backend.rpc.unregister(p)
}
const theme = params.get('theme') === 'dark' ? 'dark' : 'light'
const g = globalThis as Record<string, unknown>
g.RPC = { send_request: (_app: string, method: string, p: never) => methods[method]!(p) }
g.vos = {
  host: { theme, on: backend.events.on, on_context: () => () => {}, open_link: async () => {} },
  tracing: { warn: (...a: unknown[]) => console.warn('tracing.warn', ...a) }
}
