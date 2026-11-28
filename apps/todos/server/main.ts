// The Todos app's backend: lists of things to do, in the app's own database (store.ts). Every call that changes
// something answers with the whole board as it now stands, so the window that asked draws what the backend has.
//
// The page's methods are private (`_board`, `_add_list`, ...). An agent can do what a person does most: read the todos
// (`list_todos`), add one (`add_todo`) and tick one off (`complete_todo`). A tool that changed something tells the open
// windows with the `todos_changed` notification, and they read the board again.
//
// It is written in TypeScript: the build compiles it to the Luau the host runs (`vos()` in vite.config.ts), against the
// types the plugin writes (`types/vos.backend.d.ts`): the global `RPC` serves and sends on the bus, and a method, params
// or result that the contract (openrpc.json) does not have is a type error.
//
// A todo keeps who added it and who completed it by member id (a person or an agent). The page looks the ids up itself
// (`vos.members`); a tool gives an agent each one with its name.
import { members } from 'vos:app'
import * as store from './store'

/** The board as it now stands, unless the change was refused: then the call fails with why. */
const answer = (ctx: vos_app_Context, problem: string | undefined): todos_Board => (problem === undefined ? store.board() : ctx.fail(problem))

/** Who made a call, as the member to keep: the person or the agent. Another app is no member: nothing is kept for it. */
const memberOf = (ctx: vos_app_Context): string | undefined => (ctx.actor.kind === 'app' ? undefined : ctx.actor.id)

/** A member id a todo keeps, as an agent reads it: with the member's name, kind and state; undefined for nobody. */
function who(directory: Map<string, vos_app_Member>, id: string | undefined): todos_Who | undefined {
  if (id === undefined) return undefined
  const member = directory.get(id)
  if (member === undefined) return { id, state: 'unknown' }
  return { id, name: member.name, kind: member.kind, state: member.state }
}

RPC.on_request('_board', () => store.board())

RPC.on_request('_add_list', (params, ctx) => answer(ctx, store.addList(params.name, params.color)))

RPC.on_request('_remove_list', (params, ctx) => answer(ctx, store.removeList(params.list)))

RPC.on_request('_add', (params, ctx) => {
  const added = store.add(params.list, params.title, { due: params.due, flagged: params.flagged }, memberOf(ctx))
  return answer(ctx, 'problem' in added ? added.problem : undefined)
})

RPC.on_request('_update', (params, ctx) =>
  answer(ctx, store.update(params.todo, { title: params.title, notes: params.notes, due: params.due, flagged: params.flagged }))
)

RPC.on_request('_toggle', (params, ctx) => {
  const todo = store.todo(params.todo)
  if (todo === undefined) return ctx.fail('There is no such todo.')
  return answer(ctx, store.complete(todo.id, !todo.done, memberOf(ctx)))
})

RPC.on_request('_remove', (params, ctx) => answer(ctx, store.remove(params.todo)))

RPC.on_request('list_todos', (params, ctx) => {
  const names = new Map(store.lists().map((list) => [list.id, list.name]))
  let only: number | undefined
  if (params.list !== undefined) {
    const list = store.listNamed(params.list)
    if (list === undefined) return ctx.fail(`There is no list called ${params.list}.`)
    only = list.id
  }
  const found = params.completed ? store.completed() : store.open()
  const directory = new Map(members.list().map((member) => [member.id, member]))
  // a todo as an agent reads it: its list by name, and who added and completed it with their names
  const todos = found
    .filter((todo) => only === undefined || todo.list === only)
    .map((todo) => ({
      id: todo.id,
      title: todo.title,
      list: names.get(todo.list) ?? '',
      notes: todo.notes,
      due: todo.due,
      flagged: todo.flagged,
      done: todo.done,
      added_by: who(directory, todo.added_by),
      completed_by: who(directory, todo.completed_by)
    }))
  return { todos }
})

RPC.on_request('add_todo', (params, ctx) => {
  const list = params.list !== undefined ? store.listNamed(params.list) : store.lists()[0]
  if (list === undefined) return ctx.fail(`There is no list called ${params.list ?? ''}.`)
  const added = store.add(list.id, params.title, { notes: params.notes, due: params.due, flagged: params.flagged }, memberOf(ctx))
  if ('problem' in added) return ctx.fail(added.problem)
  RPC.send_notification('todos_changed')
  return { id: added.id, list: list.name }
})

RPC.on_request('complete_todo', (params, ctx) => {
  const todo = store.todo(params.id)
  if (todo === undefined) return ctx.fail('There is no such todo.')
  const problem = store.complete(todo.id, true, memberOf(ctx))
  if (problem !== undefined) return ctx.fail(problem)
  RPC.send_notification('todos_changed')
  return { id: todo.id, title: todo.title, done: true }
})
