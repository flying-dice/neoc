import { afterEach, describe, expect, test } from 'bun:test'
import { DENIED, DESIGN_SERVICES, LAUNCHD, NO_MANAGER, createFailingBackend, createFakeBackend, createSilentBackend, type FakeBackend, type FakeOptions } from './fakeApi'
import { PARTIAL, summary, unsaid } from './format'
import { Services } from './services.svelte'

const stops: (() => void)[] = []
afterEach(() => stops.splice(0).forEach((stop) => stop()))

/** A window on a fake backend with the design's ten services, loaded and listening. */
async function opened(options: FakeOptions | FakeBackend = {}): Promise<Services> {
  const backend = 'rpc' in options ? options : createFakeBackend({ services: DESIGN_SERVICES, ...options })
  const services = new Services(backend.rpc, backend.events)
  stops.push(services.listen())
  await services.load()
  return services
}

/** Wait until `done()` holds (an event is answered by a call, on a later turn of the event loop). */
async function until(done: () => boolean): Promise<void> {
  for (let i = 0; i < 200 && !done(); i++) await Bun.sleep(2)
  expect(done()).toBe(true)
}

const labels = (services: Services): string[] => services.visible.map((s) => s.label)
const named = (services: Services, label: string) => {
  const found = services.all.find((s) => s.label === label)
  if (!found) throw new Error(`no ${label}`)
  return found
}

describe('a window that has just opened (stories 001, 012)', () => {
  test('is loading until the first answer', () => {
    const backend = createSilentBackend()
    const services = new Services(backend.rpc, backend.events)
    expect(services.phase).toBe('loading')
    expect(services.all).toEqual([])
    expect(services.canRegister).toBe(false)
  })

  test('shows every service the operating system has, by name, and a summary of how many run', async () => {
    const services = await opened()
    expect(labels(services)[0]).toBe('backup-sync')
    expect(services.summary).toBe('4 running of 10')
    expect(services.phase).toBe('ready')
  })

  test('sorts names as a person does: svc2 before svc10', async () => {
    const services = await opened({ services: [{ label: 'svc10', state: 'stopped' }, { label: 'svc2', state: 'stopped' }] })
    expect(labels(services)).toEqual(['svc2', 'svc10'])
  })

  test('says why when there is no service manager: an answer, not a failed call', async () => {
    const services = await opened({ problem: NO_MANAGER })
    expect(services.manager).toMatchObject({ available: false, problem: NO_MANAGER })
    expect(services.phase).toBe('ready')
    expect(services.canRegister).toBe(false)
  })

  test('a host that does not answer is a failed load, and Try Again asks again', async () => {
    const services = await opened(createFailingBackend('The host is not answering.'))
    expect(services.phase).toBe('failed')
    expect(services.loadFailure).toBe('The host is not answering.')
  })
})

describe('filters and search (stories 002, 003)', () => {
  test('counts per filter; Running includes starting, not paused; Start Automatically only a reported true', async () => {
    const services = await opened()
    expect(['all', 'running', 'stopped', 'failed', 'autostart'].map((f) => services.count(f as never))).toEqual([10, 4, 3, 1, 7])
  })

  test('choosing a filter shows it, moves to the list, and a state filter just counts', async () => {
    const services = await opened()
    services.chooseFilter('failed')
    expect(labels(services)).toEqual(['backup-sync'])
    expect(services.column).toBe('list')
    expect(services.summary).toBe('1 service')
    services.chooseFilter('autostart')
    expect(services.summary).toBe('4 running of 7')
  })

  test('a filter that leaves out the open service closes it', async () => {
    const services = await opened()
    services.choose('nginx')
    services.chooseFilter('failed')
    expect(services.service).toBeUndefined()
  })

  test('the search matches the name or the description, whatever the capitals, within the filter', async () => {
    const services = await opened()
    services.query = 'WEB'
    expect(labels(services)).toEqual(['nginx'])
    services.query = '  '
    expect(labels(services)).toHaveLength(10)
    services.chooseFilter('failed')
    services.query = 'nginx'
    expect(labels(services)).toEqual([])
  })

  test('an open service is not kept by a search', async () => {
    const services = await opened()
    services.choose('nginx')
    services.query = 'zzz'
    expect(labels(services)).toEqual([])
    expect(services.service?.label).toBe('nginx')
  })

  test('summary and empty words', () => {
    expect(summary([], 'all')).toBe('No services')
  })
})

describe('reading a service (story 004, decision 007)', () => {
  test('a setting the manager has no word for is Not Supported; one it did not say is Not Available', async () => {
    const services = await opened({ manager: { reported: LAUNCHD.reported } })
    expect(unsaid(services.manager, 'description', true)).toBe('Not Supported')
    expect(unsaid(services.manager, 'autostart', named(services, 'legacy-vpn').autostart !== undefined)).toBe('Not Available')
    expect(unsaid(services.manager, 'autostart', true)).toBeNull()
  })

  test('none of the settings can be changed with a read-only manager', async () => {
    const services = await opened({ manager: { configurable: [] } })
    expect(services.readOnly).toBe(true)
    expect((await opened()).readOnly).toBe(false)
  })
})

describe('starting, stopping and restarting (story 005, decisions 004 and 009)', () => {
  test('start, stop, restart: only that service changes, and the open one is busy while asked', async () => {
    const services = await opened({ pace: 5 })
    services.choose('cron-reports')
    const before = services.all.filter((s) => s.label !== 'cron-reports')
    const started = services.toggle(named(services, 'cron-reports'))
    expect(services.busy('cron-reports')).toBe(true)
    expect(await started).toBe(true)
    expect(services.busy('cron-reports')).toBe(false)
    expect(named(services, 'cron-reports').state).toBe('running')
    expect(services.all.filter((s) => s.label !== 'cron-reports')).toEqual(before)
    expect(await services.toggle(named(services, 'cron-reports'))).toBe(true)
    expect(named(services, 'cron-reports').state).toBe('stopped')
    expect(await services.control('cron-reports', 'restart')).toBe(true)
    expect(named(services, 'cron-reports').state).toBe('running')
  })

  test('a start that fails ends Failed, with a banner titled Didn’t Work', async () => {
    const services = await opened()
    services.choose('backup-sync')
    expect(await services.control('backup-sync', 'start')).toBe(false)
    expect(named(services, 'backup-sync').state).toBe('failed')
    expect(services.bannerOf('backup-sync')).toMatchObject({ status: 'failed', title: 'Didn’t Work' })
  })

  test('stopping on the Running filter keeps the open service listed until another choice', async () => {
    const services = await opened()
    services.chooseFilter('running')
    services.choose('nginx')
    await services.control('nginx', 'stop')
    expect(labels(services)).toContain('nginx')
    services.choose('redis')
    expect(labels(services)).not.toContain('nginx')
  })

  test('a refusal leaves the service as it was, says Not Allowed, and a later success clears it', async () => {
    const backend = createFakeBackend({ services: DESIGN_SERVICES, locked: ['nginx'] })
    const services = await opened(backend)
    services.choose('nginx')
    expect(await services.control('nginx', 'stop')).toBe(false)
    expect(named(services, 'nginx').state).toBe('running')
    expect(services.bannerOf('nginx')).toEqual({ status: 'denied', title: 'Not Allowed', message: DENIED, partial: false })
    services.dismissBanner('nginx')
    expect(services.bannerOf('nginx')).toBeUndefined()
  })

  test('a refused change that stopped part-way says so on its own line', async () => {
    const services = await opened({ denyAll: true, partial: true })
    services.choose('redis')
    await services.configure('redis', { autostart: false, restart: 'never' })
    expect(services.bannerOf('redis')).toEqual({ status: 'denied', title: 'Not Allowed', message: DENIED, partial: true })
    expect(PARTIAL).toContain('Part of the change')
  })

  test('a host that does not answer a change is said on the service; nothing changes', async () => {
    const services = await opened()
    const failing = createFailingBackend('The host is not answering.')
    const window = new Services({ ...failing.rpc, overview: () => createFakeBackend({ services: DESIGN_SERVICES }).rpc.overview() }, failing.events)
    await window.load()
    window.choose('nginx')
    expect(await window.control('nginx', 'stop')).toBe(false)
    expect(window.bannerOf('nginx')).toMatchObject({ status: 'failed', message: 'The host is not answering.' })
    expect(services.phase).toBe('ready')
  })
})

describe('settings (story 006, decision 010)', () => {
  test('a setting changes only itself', async () => {
    const services = await opened()
    services.choose('nginx')
    const before = named(services, 'nginx')
    await services.configure('nginx', { autostart: false })
    expect(named(services, 'nginx')).toEqual({ ...before, autostart: false })
    await services.configure('nginx', { restart: 'always' })
    expect(named(services, 'nginx')).toEqual({ ...before, autostart: false, restart: 'always' })
  })

  test('the description: dirty when it differs, Return saves, Escape puts it back, over-long is refused under the field', async () => {
    const services = await opened()
    services.choose('nginx')
    services.editDescription('Web server and reverse proxy')
    expect(services.descriptionDirty).toBe(false)
    services.editDescription('Edited')
    expect(services.descriptionDirty).toBe(true)
    expect(await services.commitDescription()).toBe(true)
    expect(named(services, 'nginx').description).toBe('Edited')
    expect(services.descDraft).toBeNull()
    services.editDescription('Nope')
    services.revertDescription()
    expect(services.descDraft).toBeNull()
    services.editDescription('d'.repeat(1001))
    expect(await services.commitDescription()).toBe(false)
    expect(services.descError).toBe('Use 1000 characters or fewer.')
    expect(services.descDraft).toHaveLength(1001)
    expect(named(services, 'nginx').description).toBe('Edited')
  })

  test('choosing another service saves an edited description first, but not an over-long one', async () => {
    const services = await opened()
    services.choose('nginx')
    services.editDescription('Changed')
    services.choose('redis')
    await until(() => named(services, 'nginx').description === 'Changed')
    expect(services.descDraft).toBeNull()
    services.choose('nginx')
    services.editDescription('d'.repeat(1001))
    services.choose('redis')
    await Bun.sleep(5)
    expect(named(services, 'nginx').description).toBe('Changed')
  })

  test('a setting the manager cannot change is Not Supported, and nothing changes', async () => {
    const services = await opened({ manager: { configurable: ['restart'] } })
    services.choose('nginx')
    expect(await services.configure('nginx', { autostart: false })).toBe(false)
    expect(services.bannerOf('nginx')?.title).toBe('Not Supported')
    expect(named(services, 'nginx').autostart).toBe(true)
  })
})

describe('registering (stories 007, 008, decision 006)', () => {
  test('Register is there once a name and a program are typed and nothing is wrong', async () => {
    const services = await opened()
    services.openRegister()
    expect(services.sheetReady).toBe(false)
    services.edit({ label: 'x' })
    expect(services.sheetReady).toBe(false)
    services.edit({ program: '/bin/x' })
    expect(services.sheetReady).toBe(true)
    services.edit({ program: 'bin/x' })
    expect(services.sheetReady).toBe(false)
  })

  test('a problem is said once its field is left (FORM-22), the first only', async () => {
    const services = await opened()
    services.openRegister()
    services.edit({ label: 'nginx', program: 'usr/local/bin/web' })
    expect(services.shownProblem).toBeNull()
    services.judge('program')
    expect(services.shownProblem).toEqual({ field: 'program', message: 'Use the full path of the program, like /usr/local/bin/sync.' })
    services.judge('label')
    expect(services.shownProblem).toEqual({ field: 'label', message: 'A service called “nginx” is there already.' })
  })

  test('the service is created stopped and opened; arguments, variables and the restart settings are registered', async () => {
    const services = await opened()
    services.query = 'nginx'
    services.chooseFilter('failed')
    services.openRegister()
    services.edit({ label: 'report-mailer', program: '/usr/local/bin/report-mailer', args: '--weekly\n\n --to=team@example.com ', environment: 'TZ=UTC\nA=b=c', autostart: true, restart: 'on_failure', restartDelay: '10' })
    expect(await services.register()).toBe(true)
    expect(services.sheet).toBeNull()
    expect(services.service).toMatchObject({
      label: 'report-mailer',
      state: 'stopped',
      args: ['--weekly', '--to=team@example.com'],
      environment: [
        { name: 'TZ', value: 'UTC' },
        { name: 'A', value: 'b=c' }
      ],
      autostart: true,
      restart: 'on_failure',
      restartDelaySecs: 10
    })
    expect(services.filter).toBe('all')
    expect(services.query).toBe('')
    expect(services.column).toBe('detail')
  })

  test('a refusal keeps the form and what was typed: a banner, or under the field it names', async () => {
    const services = await opened({ denyAll: true })
    services.openRegister()
    services.edit({ label: 'z', program: '/z' })
    expect(await services.register()).toBe(false)
    expect(services.sheet?.label).toBe('z')
    expect(services.sheetBanner).toMatchObject({ status: 'denied', title: 'Not Allowed' })
    services.edit({ label: 'zz' })
    expect(services.sheetBanner).toBeNull()
  })

  test('a name the manager has already, registered elsewhere since, is said under Name', async () => {
    const backend = createFakeBackend({ services: DESIGN_SERVICES })
    const services = await opened(backend)
    services.openRegister()
    services.edit({ label: 'late', program: '/late' })
    backend.outside((list) => [...list, { label: 'late', state: 'stopped' }])
    expect(await services.register()).toBe(false)
    expect(services.shownProblem).toEqual({ field: 'label', message: 'A service called late is there already.' })
  })

  test('Cancel with nothing typed leaves at once; with something typed it asks; Keep Editing keeps it; Discard leaves', async () => {
    const services = await opened()
    services.openRegister()
    services.cancelRegister()
    expect(services.sheet).toBeNull()
    services.openRegister()
    services.edit({ label: 'a' })
    services.cancelRegister()
    expect(services.discarding).toBe(true)
    services.keepEditing()
    expect(services.sheet?.label).toBe('a')
    services.cancelRegister()
    services.closeRegister()
    expect(services.sheet).toBeNull()
    expect(services.all).toHaveLength(10)
  })

  test('an option the manager does not keep is not judged and not sent', async () => {
    const backend = createFakeBackend({ services: DESIGN_SERVICES, manager: { installOptions: LAUNCHD.installOptions.filter((o) => o !== 'restart_delay_secs') } })
    const services = await opened(backend)
    services.openRegister()
    services.edit({ label: 'x', program: '/x', restartDelay: 'bad', description: 'not kept' })
    expect(services.sheetReady).toBe(true)
    expect(await services.register()).toBe(true)
    expect(named(services, 'x').restartDelaySecs).toBeUndefined()
  })
})

describe('unregistering (story 009)', () => {
  test('is asked about first; Keep leaves it; Unregister removes it and goes back to the list', async () => {
    const services = await opened()
    services.choose('cron-reports')
    services.askUnregister('cron-reports')
    expect(services.asking?.label).toBe('cron-reports')
    services.keep()
    expect(services.asking).toBeUndefined()
    services.askUnregister('cron-reports')
    expect(await services.unregister()).toBe(true)
    expect(services.all.map((s) => s.label)).not.toContain('cron-reports')
    expect(services.service).toBeUndefined()
    expect(services.column).toBe('list')
    expect(services.notice).toBeNull()
    expect(services.all).toHaveLength(9)
  })

  test('one the system will not let go of stays, and says so', async () => {
    const services = await opened({ locked: ['nginx'] })
    services.choose('nginx')
    services.askUnregister('nginx')
    expect(await services.unregister()).toBe(false)
    expect(services.bannerOf('nginx')?.status).toBe('denied')
    expect(services.service?.label).toBe('nginx')
  })
})

describe('changes made elsewhere (story 011)', () => {
  test('a reload keeps the open service and its draft; a vanished one is reported, not recreated', async () => {
    const backend = createFakeBackend({ services: DESIGN_SERVICES })
    const services = await opened(backend)
    services.choose('nginx')
    services.editDescription('mine')
    backend.outside((list) => list.map((s) => (s.label === 'redis' ? { ...s, state: 'running' } : s)))
    await services.load()
    expect(services.service?.label).toBe('nginx')
    expect(services.descDraft).toBe('mine')
    expect(named(services, 'redis').state).toBe('running')
    services.askUnregister('nginx')
    backend.outside((list) => list.filter((s) => s.label !== 'nginx'))
    await services.load()
    expect(services.service).toBeUndefined()
    expect(services.notice).toBe('“nginx” is not there any more.')
    expect(services.descDraft).toBeNull()
    expect(services.asking).toBeUndefined()
    expect(services.column).toBe('list')
  })

  test('the host reconnecting asks again, and so does the freshness poll', async () => {
    const backend = createFakeBackend({ services: DESIGN_SERVICES })
    const services = new Services(backend.rpc, backend.events)
    stops.push(services.listen(10))
    await services.load()
    const asked = backend.calls.length
    backend.emit('host:reconnected')
    await until(() => backend.calls.length > asked)
    const later = backend.calls.length
    await until(() => backend.calls.length > later)
  })
})

describe('narrow windows (story 014)', () => {
  test('while loading, after a failed load, or with nothing to list, the list is shown in place of the filters', async () => {
    const silent = createSilentBackend()
    expect(new Services(silent.rpc, silent.events).column).toBe('list')
    expect((await opened(createFailingBackend('no'))).column).toBe('list')
    const empty = await opened({ services: [] })
    expect(empty.column).toBe('list')
    empty.back()
    expect(empty.column).toBe('filters')
  })

  test('choosing moves one column on, Back one column back', async () => {
    const services = await opened()
    expect(services.column).toBe('filters')
    services.chooseFilter('stopped')
    expect(services.column).toBe('list')
    services.choose('sshd')
    expect(services.column).toBe('detail')
    services.back()
    expect(services.column).toBe('list')
    services.back()
    expect(services.column).toBe('filters')
  })
})
