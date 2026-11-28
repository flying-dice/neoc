/**
 * Where the end-to-end host lives. One host serves every spec: a fresh data directory under test-results/,
 * the built client, a test registry, a port that is not the default (7400, see scripts/ports.ts), so it never
 * collides with a host a person has running.
 */
import { readFileSync } from 'node:fs'
import { join, resolve, sep } from 'node:path'
import { parseApp, type AppMeta } from '../../packages/vite-plugin/src/app'
import { HOST_PORT } from '../../scripts/ports'

export const ROOT = resolve(import.meta.dirname, '../..')
export const PORT = HOST_PORT
/** `127.0.0.1`, not `localhost`: the session cookie is host-only, so every URL must use the same name. */
export const ORIGIN = `http://127.0.0.1:${PORT}`
/**
 * The host's own folder. With `VOS_PORT_BASE` set (a second run beside another, on ports of its own: scripts/ports.ts) it
 * is a folder of its own too, so one run's start never removes the data directory under the other's host.
 */
export const DIR = join(ROOT, process.env.VOS_PORT_BASE ? `test-results/host-${process.env.VOS_PORT_BASE}` : 'test-results/host')
export const DATA = join(DIR, 'data')
export const CONFIG = join(DIR, 'vos.toml')
/**
 * Where the Files journeys make the directories they browse on "This Computer" (the host could go anywhere on the disk; the
 * journeys go only here, by path): inside the run's own folder, which the next run removes.
 */
export const FILES_DIR = join(DIR, 'files')
export const REGISTRY = join(DIR, 'registry/registry.json')
/**
 * The apps of `apps/` the host installs at start (e2e/host/start.ts). The rest of `apps/`
 * is built into the test registry but installed by nobody (`app1` and `app2` are the examples of an app that depends on another).
 */
export const INSTALLED_REPO_APPS = ['calculator', 'agents', 'todos', 'notes', 'notebooks', 'containers', 'dns', 'keychain', 'services', 'pages', 'processes', 'projects', 'skills', 'teams', 'terminal'] as const
/** The framework fixtures (e2e/apps): a task list with a Svelte client and one with a React client, installed at start. */
export const FIXTURE_APPS = ['tasks-svelte', 'tasks-react'] as const
export type FixtureApp = (typeof FIXTURE_APPS)[number]
/**
 * The apps of e2e/apps that are built like the fixtures but not installed at start, and kept out of the registry so Discover
 * does not offer them: the Ticker (background work, `e2e/background.journeys.spec.ts`), the Notifier (a sender of
 * notifications, `e2e/notifications.journeys.spec.ts`), and the Journal at 0.1.0 and its next version, 0.2.0
 * (`journal-next`, the same app id), which the update journey installs and updates to (`e2e/updates.journeys.spec.ts`).
 * Their specs install them from their app refs.
 */
export const HIDDEN_APPS = ['ticker', 'notifier', 'journal', 'journal-next'] as const
/** The app of e2e/apps the test registry offers and nothing installs at start: the Discover journeys install and remove it. */
export const REGISTRY_APPS = ['memos'] as const

/**
 * A path with `/` between its parts, whatever the platform: what a `file://` URL and a TOML string hold (in a TOML basic
 * string a `\` starts an escape, so a Windows path written as it is would not be read back). Windows takes `/` in a path.
 */
export const portable = (path: string): string => path.split(sep).join('/')
/**
 * The `file://` URL of a path, as the host reads one: `file://` and the path after it (`crates/vos-fetch`), so
 * `file:///x/y` on Unix and `file://C:/x/y` on Windows.
 */
export const fileUrl = (path: string): string => `file://${portable(path)}`

/**
 * What an app is (its id, version, title, icon), from its `package.json`, read with the plugin's own parser as
 * `scripts/build-apps.ts` reads it: `dir` is the app's folder, relative to the repository (`apps/calculator`, `e2e/apps/memos`).
 */
export const appMeta = (dir: string): AppMeta => parseApp(readFileSync(join(ROOT, dir, 'package.json'), 'utf8'), `${dir}/package.json`)

/** The app ref of an app of e2e/apps, built under `folder` of the host's directory (e2e/host/start.ts) at its package's version. */
const appRef = (folder: 'fixtures' | 'registry', dir: string): string => {
  const { id, version } = appMeta(`e2e/apps/${dir}`)
  return fileUrl(join(DIR, folder, id, version, 'app-ref.json'))
}

/** The app ref a fixture is installed from: built outside the registry (e2e/host/start.ts), so Discover never offers it. */
export const fixtureAppRef = (id: FixtureApp): string => appRef('fixtures', id)
export const TICKER_APP_REF = appRef('fixtures', 'ticker')
export const NOTIFIER_APP_REF = appRef('fixtures', 'notifier')
/** The Journal at 0.1.0, and at 0.2.0: the update journey installs the first and publishes the second in the test registry. */
export const JOURNAL_APP_REF = appRef('fixtures', 'journal')
export const JOURNAL_NEXT_APP_REF = appRef('fixtures', 'journal-next')
/** Telemetry, as the test registry lists it (a repo app, built with the others): its journeys install and remove it. */
export const TELEMETRY_APP_REF = fileUrl(join(DIR, 'registry', 'telemetry', appMeta('apps/telemetry').version, 'app-ref.json'))
/** Memos, as the test registry lists it: what the Discover journeys paste to add an app by URL. */
export const MEMOS_APP_REF = appRef('registry', 'memos')
/**
 * Where the specs write the screenshots they take (`capture` of e2e/fixtures.ts): pictures of what a run drew, to look at.
 * Nothing compares them with anything, and the folder is git-ignored with the rest of test-results. A run on ports of
 * its own (`VOS_PORT_BASE`) has a folder of its own, like its host.
 */
export const SCREENSHOTS = join(ROOT, process.env.VOS_PORT_BASE ? `test-results/screenshots-${process.env.VOS_PORT_BASE}` : 'test-results/screenshots')
/** The paired browser the specs share (a Playwright storage state). */
export const STATE = join(DIR, 'paired.json')
/**
 * The host cargo builds: under the checkout's `target/`, or under `CARGO_TARGET_DIR` when the person keeps cargo's output
 * elsewhere (cargo reads the same variable, so the build of e2e/host/start.ts lands there); `vos.exe` on Windows.
 */
export const HOST_BIN = join(
  resolve(ROOT, process.env.CARGO_TARGET_DIR || 'target'),
  'debug',
  process.platform === 'win32' ? 'vos.exe' : 'vos'
)
