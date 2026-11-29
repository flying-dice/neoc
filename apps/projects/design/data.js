/* The design's workspace: the same projects, issues and pages as the app's samples, in a Framework7 store, so every
   screen can be tried with real-looking content. Nothing here talks to a backend. */

const SAMPLE = {
  projects: [
    { id: 1, key: 'WEB', name: 'Website', color: 'blue' },
    { id: 2, key: 'APP', name: 'Mobile App', color: 'purple' }
  ],
  issues: [
    { id: 1, project: 1, key: 'WEB-1', title: 'Write the home page', type: 'story', priority: 'medium', status: 'todo', description: '' },
    { id: 2, project: 1, key: 'WEB-2', title: 'Fix the footer links', type: 'bug', priority: 'high', status: 'todo', description: 'They go nowhere on the pricing page.' },
    { id: 3, project: 1, key: 'WEB-3', title: 'Pick the colours', type: 'task', priority: 'medium', status: 'doing', description: '' },
    { id: 4, project: 1, key: 'WEB-4', title: 'Compress the images', type: 'task', priority: 'low', status: 'todo', description: '' },
    { id: 5, project: 1, key: 'WEB-5', title: 'Register the domain', type: 'task', priority: 'medium', status: 'done', description: '' },
    { id: 6, project: 2, key: 'APP-1', title: 'Sign in with a passkey', type: 'story', priority: 'high', status: 'todo', description: '' }
  ],
  pages: [
    { id: 1, project: 1, parent: 0, title: 'Design', body: 'How the site should look and read.\n\nCalm, plain, and quick to load. Every page says one thing.' },
    { id: 2, project: 1, parent: 1, title: 'Colours', body: 'One accent, the rest greys.' },
    { id: 3, project: 1, parent: 1, title: 'Type', body: '' }
  ]
}

const STATUSES = [
  { value: 'todo', label: 'To Do' },
  { value: 'doing', label: 'In Progress' },
  { value: 'done', label: 'Done' }
]
const TYPES = [
  { value: 'task', label: 'Task', icon: 'checkmark_circle', color: 'blue' },
  { value: 'bug', label: 'Bug', icon: 'ant', color: 'orange' },
  { value: 'story', label: 'Story', icon: 'bookmark', color: 'purple' }
]
const PRIORITIES = [
  { value: 'low', label: 'Low' },
  { value: 'medium', label: 'Medium' },
  { value: 'high', label: 'High' }
]
const COLORS = ['blue', 'purple', 'orange', 'green', 'pink', 'teal', 'deeppurple', 'red']

const statusOf = (v) => STATUSES.find((s) => s.value === v) ?? STATUSES[0]
const typeOf = (v) => TYPES.find((t) => t.value === v) ?? TYPES[0]
const priorityOf = (v) => PRIORITIES.find((p) => p.value === v) ?? PRIORITIES[1]
const WEIGHT = { high: 0, medium: 1, low: 2 }

/** A project's pages in reading order: each followed by the pages under it, with the path of titles above it. */
function tree(pages) {
  const out = []
  const walk = (parent, path) => {
    for (const page of pages.filter((p) => p.parent === parent).sort((a, b) => a.title.localeCompare(b.title))) {
      out.push({ page, depth: path.length, path })
      walk(page.id, [...path, page.title])
    }
  }
  walk(0, [])
  return out
}

const store = Framework7.createStore({
  state: structuredClone(SAMPLE),
  getters: {
    projects: ({ state }) => state.projects,
    issues: ({ state }) => state.issues,
    pages: ({ state }) => state.pages
  },
  actions: {
    addProject({ state }, { name, key }) {
      const id = Math.max(0, ...state.projects.map((p) => p.id)) + 1
      const project = { id, key, name, color: COLORS[(id - 1) % COLORS.length] }
      state.projects = [...state.projects, project]
      return project
    },
    removeProject({ state }, id) {
      state.projects = state.projects.filter((p) => p.id !== id)
      state.issues = state.issues.filter((i) => i.project !== id)
      state.pages = state.pages.filter((p) => p.project !== id)
    },
    addIssue({ state }, { project, title, type = 'task', priority = 'medium', status = 'todo' }) {
      const p = state.projects.find((x) => x.id === project)
      const n = Math.max(0, ...state.issues.filter((i) => i.project === project).map((i) => Number(i.key.split('-')[1]))) + 1
      const id = Math.max(0, ...state.issues.map((i) => i.id)) + 1
      state.issues = [...state.issues, { id, project, key: `${p.key}-${n}`, title, type, priority, status, description: '' }]
    },
    updateIssue({ state }, { id, ...changes }) {
      state.issues = state.issues.map((i) => (i.id === id ? { ...i, ...changes } : i))
    },
    removeIssue({ state }, id) {
      state.issues = state.issues.filter((i) => i.id !== id)
    },
    addPage({ state }, { project, title, parent = 0 }) {
      const id = Math.max(0, ...state.pages.map((p) => p.id)) + 1
      state.pages = [...state.pages, { id, project, parent, title, body: '' }]
      return id
    },
    savePage({ state }, { id, title, body }) {
      state.pages = state.pages.map((p) => (p.id === id ? { ...p, title, body } : p))
    },
    removePage({ state }, id) {
      const gone = new Set([id])
      let grew = true
      while (grew) {
        grew = false
        for (const p of state.pages) if (!gone.has(p.id) && gone.has(p.parent)) (gone.add(p.id), (grew = true))
      }
      state.pages = state.pages.filter((p) => !gone.has(p.id))
    }
  }
})
