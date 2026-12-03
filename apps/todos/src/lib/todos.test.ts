import { describe, expect, test } from 'bun:test'
import { REMINDERS, createFailingBackend, createFakeBackend, todo, type FakeBackend } from './fakeApi'
import { Todos, type TodosOptions } from './todos.svelte'
import { listView, smart } from './views'

const TODAY = '2026-06-09'
const NOW = (): Date => new Date(2026, 5, 9, 9, 41)
const WORK = { id: 2, name: 'Work', color: 'red' } as const

/** A window on a fake backend, loaded and listening. */
async function opened(backend: FakeBackend = createFakeBackend(), options: TodosOptions = {}): Promise<Todos> {
  const todos = new Todos(backend.rpc, backend.events, { now: NOW, ...options })
  todos.listen()
  await todos.load()
  return todos
}

/** Wait until `done()` holds (an event is answered by a read of the board). */
async function until(done: () => boolean): Promise<void> {
  for (let i = 0; i < 200 && !done(); i++) await Bun.sleep(2)
  expect(done()).toBe(true)
}

const titles = (todos: Todos): string[] => todos.todos.map((t) => t.title)

async function type(todos: Todos, title: string): Promise<void> {
  todos.draft = title
  await todos.add()
}

describe('a window that has just opened', () => {
  test('shows Today, empty, with the one list a new board has; a stack starts on the Lists', async () => {
    const todos = await opened()
    expect(todos.loaded).toBe(true)
    expect(todos.lists).toEqual([REMINDERS])
    expect(todos.view).toEqual(smart('today'))
    expect(todos.title).toBe('Today')
    expect(todos.todos).toEqual([])
    expect(todos.today).toBe(TODAY)
    expect(todos.failure).toBeNull()
    expect(todos.column).toBe('lists')
    expect(todos.addable).toBe(true)
    expect(todos.emptyMessage).toBe('Nothing here yet. Add a todo in a list, or give one a day or a flag.')
  })

  test('counts what each list holds', async () => {
    const todos = await opened(
      createFakeBackend({
        lists: [REMINDERS, WORK],
        todos: [todo(1, 'Milk', { due: TODAY }), todo(2, 'Report', { list: 2, flagged: true }), todo(3, 'Old', { done: true })]
      })
    )
    expect(todos.counts).toEqual({ today: 1, scheduled: 1, all: 2, flagged: 1, completed: 1 })
    expect(todos.remaining.get(1)).toBe(1)
    expect(todos.remaining.get(2)).toBe(1)
  })

  test('Today goes by day, overdue first', async () => {
    const todos = await opened(createFakeBackend({ todos: [todo(1, 'Today', { due: TODAY }), todo(2, 'Overdue', { due: '2026-06-01' })] }))
    expect(titles(todos)).toEqual(['Overdue', 'Today'])
  })
})

describe('adding a todo', () => {
  test('in a list: it goes in that list, with nothing set, and the field is emptied', async () => {
    const todos = await opened(createFakeBackend({ lists: [REMINDERS, WORK] }))
    todos.choose(listView(2))
    expect(todos.target?.name).toBe('Work')
    await type(todos, '  Write the report  ')
    expect(todos.draft).toBe('')
    expect(todos.todos).toEqual([todo(1, 'Write the report', { list: 2 })])
    expect(todos.title).toBe('Work')
    expect(todos.mixed).toBe(false)
  })

  test('in Today: it goes in the first list and is due today', async () => {
    const todos = await opened(createFakeBackend({ lists: [REMINDERS, WORK] }))
    expect(todos.target?.name).toBe('Reminders')
    await type(todos, 'Milk')
    expect(todos.todos).toEqual([todo(1, 'Milk', { due: TODAY })])
  })

  test('in Flagged: it is flagged', async () => {
    const todos = await opened()
    todos.choose(smart('flagged'))
    await type(todos, 'Passport')
    expect(todos.todos).toEqual([todo(1, 'Passport', { flagged: true })])
  })

  test('nothing is added from a blank field; Add is unavailable', async () => {
    const todos = await opened()
    todos.draft = '   '
    expect(todos.canAdd).toBe(false)
    await todos.add()
    todos.choose(smart('all'))
    expect(todos.todos).toEqual([])
    expect(todos.failure).toBeNull()
  })

  test('a title of 500 characters is accepted; a longer one is refused with a sentence', async () => {
    const todos = await opened()
    todos.choose(smart('all'))
    todos.draft = 'x'.repeat(501)
    expect(todos.draftError).toBe('Use 500 characters or fewer.')
    expect(todos.canAdd).toBe(false)
    await todos.add()
    expect(todos.todos).toEqual([])
    await type(todos, 'x'.repeat(500))
    expect(todos.todos).toHaveLength(1)
  })

  test('nothing can be added among the completed todos', async () => {
    const todos = await opened()
    todos.choose(smart('completed'))
    expect(todos.addable).toBe(false)
    expect(todos.emptyMessage).toBe('Nothing has been completed yet.')
    await type(todos, 'Milk')
    expect(todos.draft).toBe('Milk')
    expect(todos.counts.all).toBe(0)
  })

  test('with no lists there is no field, and the window says why', async () => {
    const todos = await opened(createFakeBackend({ lists: [] }))
    expect(todos.addable).toBe(false)
    expect(todos.emptyMessage).toBe('Add a list to keep todos in.')
  })
})

describe('a todo', () => {
  const started = (): Promise<Todos> =>
    opened(createFakeBackend({ todos: [todo(1, 'Milk'), todo(2, 'Bread')] })).then((todos) => {
      todos.choose(listView(1))
      return todos
    })

  test('ticked off, it leaves its list for Completed; ticked again, it is back in its place', async () => {
    const todos = await started()
    await todos.toggle(todos.todos[0]!)
    expect(titles(todos)).toEqual(['Bread'])
    todos.choose(smart('completed'))
    expect(titles(todos)).toEqual(['Milk'])
    await todos.toggle(todos.todos[0]!)
    expect(todos.todos).toEqual([])
    todos.choose(listView(1))
    expect(titles(todos)).toEqual(['Milk', 'Bread'])
  })

  test('ticked off while open, its details close', async () => {
    const todos = await started()
    todos.open(todos.todos[0]!)
    expect(todos.todo?.title).toBe('Milk')
    expect(todos.column).toBe('detail')
    await todos.toggle(todos.todos[0]!)
    expect(todos.todo).toBeNull()
  })

  test('the most recently completed is first among the completed', async () => {
    const todos = await started()
    await todos.toggle(todos.todos[0]!)
    await todos.toggle(todos.todos[0]!)
    todos.choose(smart('completed'))
    expect(titles(todos)).toEqual(['Bread', 'Milk'])
  })

  test('is flagged and unflagged; unflagged in Flagged, its details close', async () => {
    const todos = await started()
    await todos.setFlag(todos.todos[0]!, true)
    expect(todos.counts.flagged).toBe(1)
    todos.choose(smart('flagged'))
    todos.open(todos.todos[0]!)
    await todos.setFlag(todos.todos[0]!, false)
    expect(todos.counts.flagged).toBe(0)
    expect(todos.todo).toBeNull()
  })

  test('is renamed; a blank title, a too-long one and the same title change nothing', async () => {
    const todos = await started()
    await todos.rename(todos.todos[0]!, ' Oat milk ')
    expect(titles(todos)).toEqual(['Oat milk', 'Bread'])
    expect(await todos.rename(todos.todos[0]!, '   ')).toBe(false)
    expect(await todos.rename(todos.todos[0]!, 'x'.repeat(501))).toBe(false)
    expect(await todos.rename(todos.todos[0]!, 'Oat milk')).toBe(false)
    expect(titles(todos)).toEqual(['Oat milk', 'Bread'])
    expect(todos.failure).toBeNull()
  })

  test('is given notes (2,000 at most)', async () => {
    const todos = await started()
    await todos.annotate(todos.todos[0]!, 'The blue carton')
    expect(todos.todos[0]?.notes).toBe('The blue carton')
    expect(await todos.annotate(todos.todos[0]!, 'x'.repeat(2001))).toBe(false)
    expect(todos.todos[0]?.notes).toBe('The blue carton')
  })

  test('the Due sheet: Save keeps the chosen day, Cancel keeps nothing, and Clear Date takes it away', async () => {
    const todos = await started()
    todos.openDue(todos.todos[0]!)
    expect(todos.dueDraft).toEqual({ todo: 1, value: '' })
    todos.dueDraft!.value = '2026-06-10'
    todos.cancelDue()
    expect(todos.todos[0]?.due).toBe('')
    todos.openDue(todos.todos[0]!)
    todos.dueDraft!.value = TODAY
    await todos.saveDue()
    expect(todos.dueDraft).toBeNull()
    expect(todos.todos[0]?.due).toBe(TODAY)
    expect(todos.counts.today).toBe(1)
    todos.openDue(todos.todos[0]!)
    todos.dueDraft!.value = ''
    await todos.saveDue()
    expect(todos.counts.today).toBe(0)
  })

  test('its day moved out of Today closes its details', async () => {
    const todos = await opened(createFakeBackend({ todos: [todo(1, 'Milk', { due: TODAY })] }))
    todos.choose(smart('today'))
    todos.open(todos.todos[0]!)
    todos.openDue(todos.todos[0]!)
    todos.dueDraft!.value = '2026-06-12'
    await todos.saveDue()
    expect(todos.todo).toBeNull()
  })

  test('a day the backend refuses keeps the sheet open, with the reason, and nothing changes', async () => {
    const todos = await started()
    todos.openDue(todos.todos[0]!)
    todos.dueDraft!.value = 'soon'
    await todos.saveDue()
    expect(todos.failure).toBe('A day is written like 2026-06-09.')
    expect(todos.dueDraft).not.toBeNull()
    expect(todos.todos[0]?.due).toBe('')
  })

  test('its details close when another list is shown; back goes from the details to the todos to the Lists', async () => {
    const todos = await started()
    todos.open(todos.todos[1]!)
    expect(todos.selected).toBe(2)
    todos.back()
    expect(todos.column).toBe('todos')
    todos.back()
    expect(todos.column).toBe('lists')
    todos.choose(smart('all'))
    expect(todos.selected).toBeNull()
    expect(todos.column).toBe('todos')
  })
})

describe('deleting a todo', () => {
  const started = (undoMs = 10_000): Promise<{ todos: Todos; backend: FakeBackend }> => {
    const backend = createFakeBackend({ lists: [REMINDERS, WORK], todos: [todo(1, 'Milk', { notes: 'Blue', flagged: true }), todo(2, 'Bread'), todo(3, 'Report', { list: 2 })] })
    return opened(backend, { undoMs }).then((todos) => {
      todos.choose(smart('all'))
      return { todos, backend }
    })
  }
  const onBoard = async (backend: FakeBackend): Promise<string[]> => (await backend.rpc.board()).todos.map((t) => t.title)

  test('it goes at once, its details close, and Undo is offered and announced', async () => {
    const { todos, backend } = await started()
    todos.open(todos.todos[0]!)
    todos.remove(todos.todos[0]!)
    expect(titles(todos)).toEqual(['Bread', 'Report'])
    expect(todos.counts.flagged).toBe(0)
    expect(todos.todo).toBeNull()
    expect(todos.column).toBe('todos')
    expect(todos.pending?.title).toBe('Milk')
    expect(todos.announcement).toBe('Deleted “Milk”. Undo available.')
    // the backend is told only when Undo is no longer offered
    expect(await onBoard(backend)).toContain('Milk')
  })

  test('Undo puts it back where it was, with its notes and flag', async () => {
    const { todos, backend } = await started()
    todos.remove(todos.todos[0]!)
    todos.undo()
    expect(todos.todos[0]).toEqual(todo(1, 'Milk', { notes: 'Blue', flagged: true }))
    expect(titles(todos)).toEqual(['Milk', 'Bread', 'Report'])
    expect(todos.pending).toBeNull()
    await Bun.sleep(5)
    expect(await onBoard(backend)).toContain('Milk')
  })

  test('when the offer runs out, the todo is deleted', async () => {
    const { todos, backend } = await started(20)
    todos.remove(todos.todos[0]!)
    await until(() => todos.pending === null)
    await Bun.sleep(5)
    expect(await onBoard(backend)).not.toContain('Milk')
    expect(titles(todos)).toEqual(['Bread', 'Report'])
  })

  test('the offer is kept while it is held, and runs on after', async () => {
    const { todos } = await started(20)
    todos.remove(todos.todos[0]!)
    todos.hold(true)
    await Bun.sleep(40)
    expect(todos.pending?.title).toBe('Milk')
    todos.hold(false)
    await until(() => todos.pending === null)
  })

  test('deleting another todo ends the first offer', async () => {
    const { todos, backend } = await started()
    todos.remove(todos.todos[0]!)
    todos.remove(todos.todos[0]!)
    expect(todos.pending?.title).toBe('Bread')
    await Bun.sleep(5)
    expect(await onBoard(backend)).not.toContain('Milk')
  })

  test('the offer goes when its own list is deleted, and stays when another is', async () => {
    const { todos } = await started()
    todos.remove(todos.todos.find((t) => t.title === 'Report')!)
    todos.choose(listView(1))
    todos.askDeleteList()
    await todos.confirmDeleteList()
    expect(todos.pending?.title).toBe('Report')
    todos.choose(listView(2))
    todos.askDeleteList()
    expect(todos.deleting).toBeNull()
  })

  test('a refused delete brings the todo back, with the reason', async () => {
    const backend = createFakeBackend({ todos: [todo(1, 'Milk')] })
    const todos = new Todos({ ...backend.rpc, remove: () => Promise.reject(new Error('Connection lost')) }, backend.events, { now: NOW })
    await todos.load()
    todos.choose(smart('all'))
    todos.remove(todos.todos[0]!)
    await todos.flush()
    expect(todos.failure).toBe('Connection lost')
    expect(titles(todos)).toEqual(['Milk'])
  })
})

describe('lists', () => {
  test('a new list takes the next colour, any can be chosen, and the new list is shown', async () => {
    const todos = await opened()
    todos.openListForm()
    expect(todos.listForm).toEqual({ name: '', color: 'red' })
    expect(todos.listFormCanSave).toBe(false)
    todos.listForm!.name = ' Work '
    todos.listForm!.color = 'green'
    expect(todos.listFormCanSave).toBe(true)
    await todos.commitList()
    expect(todos.listForm).toBeNull()
    expect(todos.lists).toEqual([REMINDERS, { id: 2, name: 'Work', color: 'green' }])
    expect(todos.view).toEqual(listView(2))
    expect(todos.title).toBe('Work')
    expect(todos.column).toBe('todos')
  })

  test('a name already used in any case, or over 60 characters, is refused with a sentence', async () => {
    const todos = await opened()
    todos.openListForm()
    todos.listForm!.name = 'reminders'
    expect(todos.listFormError).toBe('There is a list named “Reminders” already. Choose another name.')
    expect(todos.listFormCanSave).toBe(false)
    todos.listForm!.name = 'x'.repeat(61)
    expect(todos.listFormError).toBe('Use 60 characters or fewer.')
    await todos.commitList()
    expect(todos.lists).toEqual([REMINDERS])
    todos.listForm!.name = 'x'.repeat(60)
    expect(todos.listFormError).toBeNull()
  })

  test('the colours go round: after seven lists, blue again', async () => {
    const lists = ['blue', 'red', 'orange', 'yellow', 'green', 'purple', 'brown'].map((color, i) => ({ id: i + 1, name: `L${i}`, color }) as VosApp.Todos.List)
    const todos = await opened(createFakeBackend({ lists }))
    expect(todos.nextColor).toBe('blue')
  })

  test('deleting the list that is shown asks, then deletes its todos and shows All', async () => {
    const todos = await opened(createFakeBackend({ lists: [REMINDERS, WORK], todos: [todo(1, 'Milk'), todo(2, 'Report', { list: 2 })] }))
    todos.choose(listView(2))
    expect(todos.canDeleteList).toBe(true)
    todos.askDeleteList()
    expect(todos.deleting).toBe(2)
    expect(todos.holds(2)).toBe(1)
    await todos.confirmDeleteList()
    expect(todos.lists).toEqual([REMINDERS])
    expect(todos.view).toEqual(smart('all'))
    expect(titles(todos)).toEqual(['Milk'])
    expect(todos.column).toBe('todos')
  })

  test('Delete List is offered only inside a list, and not for the last one', async () => {
    const todos = await opened()
    expect(todos.canDeleteList).toBe(false)
    todos.choose(listView(1))
    expect(todos.canDeleteList).toBe(false)
    todos.askDeleteList()
    expect(todos.deleting).toBeNull()
  })

  test('a smart list says which list a todo is in', async () => {
    const todos = await opened(createFakeBackend({ lists: [REMINDERS, WORK], todos: [todo(1, 'Report', { list: 2 })] }))
    todos.choose(smart('all'))
    expect(todos.mixed).toBe(true)
    expect(todos.listName(todos.todos[0]!)).toBe('Work')
  })
})

describe('changes from outside the window', () => {
  test('an agent adds a todo: the window reads the board again', async () => {
    const backend = createFakeBackend()
    const todos = await opened(backend)
    todos.choose(smart('all'))
    await backend.rpc.add({ list: 1, title: 'From the agent' })
    expect(todos.todos).toEqual([])
    backend.emit('todos_changed')
    await until(() => todos.todos.length === 1)
    expect(titles(todos)).toEqual(['From the agent'])
  })

  test('an agent completes the open todo: its details close', async () => {
    const backend = createFakeBackend({ todos: [todo(1, 'Milk')] })
    const todos = await opened(backend)
    todos.choose(smart('all'))
    todos.open(todos.todos[0]!)
    await backend.rpc.toggle({ todo: 1 })
    backend.emit('todos_changed')
    await until(() => todos.todo === null)
  })

  test('the host connection comes back: the board is read again', async () => {
    const backend = createFakeBackend()
    const todos = await opened(backend)
    todos.choose(smart('all'))
    await backend.rpc.add({ list: 1, title: 'While away' })
    backend.emit('host:reconnected')
    await until(() => todos.todos.length === 1)
  })

  test('the list that is shown was deleted elsewhere: the window goes on to All', async () => {
    const backend = createFakeBackend({ lists: [REMINDERS, WORK] })
    const todos = await opened(backend)
    todos.choose(listView(2))
    await backend.rpc.removeList({ list: 2 })
    backend.emit('todos_changed')
    await until(() => todos.view.kind === 'smart')
    expect(todos.view).toEqual(smart('all'))
  })

  test('after `listen` is stopped, events are not heard', async () => {
    const backend = createFakeBackend()
    const todos = new Todos(backend.rpc, backend.events, { now: NOW })
    const stop = todos.listen()
    await todos.load()
    stop()
    await backend.rpc.add({ list: 1, title: 'Unheard', due: TODAY })
    backend.emit('todos_changed')
    await Bun.sleep(10)
    expect(todos.todos).toEqual([])
  })

  test('the local day changing moves Today on, with the window open', async () => {
    let now = new Date(2026, 5, 9, 23, 59)
    const backend = createFakeBackend({ todos: [todo(1, 'Tomorrow', { due: '2026-06-10' })] })
    const todos = new Todos(backend.rpc, backend.events, { now: () => now })
    await todos.load()
    expect(todos.todos).toEqual([])
    now = new Date(2026, 5, 10, 0, 1)
    todos.tick()
    expect(todos.today).toBe('2026-06-10')
    expect(titles(todos)).toEqual(['Tomorrow'])
  })
})

describe('a backend that cannot be reached', () => {
  test('the first read says why and shows nothing', async () => {
    const todos = await opened(createFailingBackend('The host is not answering'))
    expect(todos.loadFailure).toBe('The host is not answering')
    expect(todos.failure).toBeNull()
    expect(todos.loaded).toBe(false)
    expect(todos.lists).toEqual([])
    expect(todos.addable).toBe(false)
  })

  test('a todo that could not be added stays in the field, with the reason in the banner', async () => {
    const backend = createFakeBackend()
    const todos = new Todos({ ...backend.rpc, add: () => Promise.reject(new Error('Connection lost')) }, backend.events, { now: NOW })
    await todos.load()
    await type(todos, 'Milk')
    expect(todos.draft).toBe('Milk')
    expect(todos.failure).toBe('Connection lost')
    expect(todos.announcement).toBe('Connection lost')
  })

  test('a list that could not be added keeps the sheet and what was typed', async () => {
    const backend = createFakeBackend()
    const todos = new Todos({ ...backend.rpc, addList: () => Promise.reject(new Error('Connection lost')) }, backend.events, { now: NOW })
    await todos.load()
    todos.openListForm()
    todos.listForm!.name = 'Work'
    await todos.commitList()
    expect(todos.listForm?.name).toBe('Work')
    expect(todos.failure).toBe('Connection lost')
  })

  test('Retry clears the banner and reads again; another list clears it too', async () => {
    const backend = createFakeBackend()
    let down = true
    const todos = new Todos({ ...backend.rpc, board: () => (down ? Promise.reject('offline') : backend.rpc.board()) }, backend.events, { now: NOW })
    await todos.load()
    expect(todos.loadFailure).toBe('offline')
    down = false
    await todos.retry()
    expect(todos.loadFailure).toBeNull()
    expect(todos.loaded).toBe(true)
    down = true
    await todos.load()
    expect(todos.failure).toBe('offline')
    todos.choose(smart('all'))
    expect(todos.failure).toBeNull()
  })
})
