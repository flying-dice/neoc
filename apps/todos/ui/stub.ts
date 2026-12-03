// The host's bridge for the headless UI checks: the globals `RPC` and `vos` over the fake backend, with the design's
// lists and todos (prototype `sampleLists`/`sampleTodos`) and its day fixed at 30 November 2026.
// `?state=empty|nolists|loadfail|fail|wide|slow`, `?theme=dark`, `?today=2026-11-30` (the default).
import { createFailingBackend, createFakeBackend, todo, type FakeBackend } from '../src/lib/fakeApi'

type List = VosApp.Todos.List
type Todo = VosApp.Todos.Todo

const params = new URLSearchParams(location.search)

// the design's day: the page reads the clock through `new Date()` and `Date.now()`
const TODAY = params.get('today') ?? '2026-11-30'
{
  const [y, m, d] = TODAY.split('-').map(Number)
  const fixed = new Date(y!, m! - 1, d!, 9, 41).getTime()
  const Real = Date
  class FixedDate extends Real {
    constructor(...args: ConstructorParameters<typeof Date> | []) {
      if (args.length === 0) super(fixed)
      else super(...(args as ConstructorParameters<typeof Date>))
    }
    static override now(): number {
      return fixed
    }
  }
  globalThis.Date = FixedDate as DateConstructor
}

const LISTS: List[] = [
  { id: 1, name: 'Reminders', color: 'blue' },
  { id: 2, name: 'Groceries', color: 'green' },
  { id: 3, name: 'Work', color: 'orange' },
  { id: 4, name: 'Trip', color: 'purple' }
]
const TODOS: Todo[] = [
  todo(1, 'Call the dentist', { notes: 'Ask about the Thursday slot', due: TODAY, flagged: true }),
  todo(2, 'Renew passport', { notes: 'The form is on the hall shelf', due: '2026-11-27' }),
  todo(3, 'Milk', { list: 2, due: TODAY }),
  todo(4, 'Oat flakes', { list: 2 }),
  todo(5, 'Bin bags', { list: 2, due: '2026-12-01' }),
  todo(6, 'Send the Q4 report', { list: 3, notes: 'Include the churn chart and the revised forecast', due: '2026-12-03', flagged: true }),
  todo(7, 'Review Maya’s pull request', { list: 3, due: TODAY }),
  todo(8, 'Book the train to Leeds', { list: 4, notes: 'Off-peak, window seat', due: '2026-12-12' }),
  todo(9, 'Pack the camera charger', { list: 4, flagged: true }),
  todo(12, 'Plan Monday stand-up', { list: 3 }),
  // completed, the most recently completed first
  todo(11, 'Pay the electricity bill', { done: true }),
  todo(10, 'Water the ferns', { done: true })
]

/** Content that stresses width (`?state=wide`): long titles, long notes with a long URL, long list names. */
const LONG_WORD = 'Supercalifragilisticexpialidocious'.repeat(5)
const LONG_URL = `https://example.com/a/very/long/path/${'segment-'.repeat(24)}end?query=${'x'.repeat(60)}`
const WIDE_LISTS: List[] = [
  { id: 1, name: `A list with a very long name ${'n'.repeat(30)}`.slice(0, 60), color: 'blue' },
  { id: 2, name: 'L'.repeat(60), color: 'red' },
  { id: 3, name: 'Work', color: 'orange' }
]
const WIDE_TODOS: Todo[] = [
  todo(1, `Draft the long-form proposal for the Leeds office move, including the budget, the timeline, the risks and a plan for telling the team ${LONG_WORD}`, {
    notes: `See ${LONG_URL} and ${LONG_WORD} before the meeting`,
    due: TODAY,
    flagged: true
  }),
  todo(2, LONG_WORD, { list: 2, notes: LONG_URL, due: '2026-11-27', flagged: true }),
  todo(3, 'Short one', { list: 3, due: '2026-12-01' }),
  todo(4, `${LONG_WORD} done`, { list: 2, done: true })
]

const state = params.get('state')
const backend: FakeBackend =
  state === 'loadfail'
    ? createFailingBackend('The host didn’t answer. Check that it is running, then try again.')
    : createFakeBackend(
        state === 'empty'
          ? { lists: LISTS, todos: [] }
          : state === 'nolists'
            ? { lists: [], todos: [] }
            : state === 'wide'
              ? { lists: WIDE_LISTS, todos: WIDE_TODOS }
              : { lists: LISTS, todos: TODOS }
      )

// `?state=fail` (or `&fail` beside another state): the board reads, every change is refused as a host that went away would
const refuse = (): Promise<never> => Promise.reject(new Error('The host didn’t answer, so your change wasn’t saved.'))
// `?state=slow`: the first read never answers (the loading state)
const never = (): Promise<never> => new Promise(() => {})
const changes = state === 'fail' || params.has('fail')
const rpc = backend.rpc
const methods: Record<string, (p: never) => Promise<unknown>> = {
  _board: () => (state === 'slow' ? never() : rpc.board()),
  _add_list: (p) => (changes ? refuse() : rpc.addList(p)),
  _remove_list: (p) => (changes ? refuse() : rpc.removeList(p)),
  _add: (p) => (changes ? refuse() : rpc.add(p)),
  _update: (p) => (changes ? refuse() : rpc.update(p)),
  _toggle: (p) => (changes ? refuse() : rpc.toggle(p)),
  _remove: (p) => (changes ? refuse() : rpc.remove(p))
}
const theme = params.get('theme') === 'dark' ? 'dark' : 'light'
const g = globalThis as Record<string, unknown>
g.RPC = {
  send_request: (_app: string, method: string, p: never) => methods[method]!(p),
  on_notification: (_app: string, name: 'todos_changed', fn: () => void) => backend.events.on(name, fn)
}
g.vos = {
  host: { theme, on: backend.events.on, on_context: () => () => {}, open_link: async () => {} },
  tracing: { warn: (...a: unknown[]) => console.warn('tracing.warn', ...a) }
}
/** For a check that plays an agent: `window.__todos.emit('todos_changed')`. */
g.__todos = backend
