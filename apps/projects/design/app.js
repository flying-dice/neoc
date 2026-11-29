/* Projects, designed as a plain Framework7 app: its router, its master-detail view, its pages, lists, sheets and
   action sheets, written as Framework7 router components ($h). See README.md for what each screen is for and why. */

const WIDE = 700
const isWide = (app) => app.width >= WIDE

/* ── helpers ─────────────────────────────────────────────────────────── */

const columnOf = (issues, project, status) =>
  issues.filter((i) => i.project === project && i.status === status).sort((a, b) => WEIGHT[a.priority] - WEIGHT[b.priority] || a.id - b.id)
const metaOf = (i) => [i.key, typeOf(i.type).label, ...(i.priority === 'medium' ? [] : [priorityOf(i.priority).label])].join(' · ')
const edited = () => 'Edited today at 09:41'

/** Ask before something is lost: an action sheet (a popover over the button on a wide window). */
function ask(app, target, { title, action, onConfirm }) {
  app.actions
    .create({
      targetEl: target,
      buttons: [
        [
          { text: title, label: true },
          { text: action, color: 'red', onClick: onConfirm }
        ],
        [{ text: 'Cancel', bold: true }]
      ]
    })
    .open()
}

/* ── the master: projects ────────────────────────────────────────────── */

const ProjectsPage = (props, { $h, $f7, $store, $update, $onMounted, $onBeforeUnmount, $f7route }) => {
  const projects = $store.getters.projects
  const issues = $store.getters.issues
  let shown = null
  const follow = (route) => {
    // a sheet opening over the screen is a route too, and leaves the selection as it was
    if (route.route?.popup) return
    shown = route.params.key ?? null
    $update()
  }
  $onMounted(() => $f7.on('routeChange', follow))
  $onBeforeUnmount(() => $f7.off('routeChange', follow))
  const open = (p) => issues.value.filter((i) => i.project === p.id && i.status !== 'done').length

  return () => $h`
    <div class="page">
      <div class="navbar navbar-large">
        <div class="navbar-bg"></div>
        <div class="navbar-inner">
          <div class="title">Projects</div>
          <div class="right">
            <a href="/new-project/" class="link icon-only" aria-label="New Project"><i class="icon f7-icons">plus</i></a>
          </div>
          <div class="title-large"><div class="title-large-text">Projects</div></div>
        </div>
      </div>
      <div class="page-content">
        ${projects.value.length === 0
          ? $h`<div class="block text-align-center"><p>No projects yet.</p></div>`
          : $h`
            <div class="list menu-list">
              <ul>
                ${projects.value.map(
                  (p) => $h`
                    <li>
                      <a href="/projects/${p.key}/" data-reload-detail="true" class="item-link ${shown === p.key ? 'item-selected' : ''}">
                        <div class="item-content">
                          <div class="item-media"><i class="icon f7-icons ${shown === p.key ? '' : 'color-' + p.color}">rectangle_stack_fill</i></div>
                          <div class="item-inner">
                            <div class="item-title">${p.name}</div>
                            <div class="item-after">${open(p)}</div>
                          </div>
                        </div>
                      </a>
                    </li>`
                )}
              </ul>
            </div>`}
      </div>
    </div>`
}

/* ── a wide window with no project yet ───────────────────────────────── */

const WelcomePage = (props, { $h, $f7route }) => () => $h`
  <div class="page">
    <div class="navbar"><div class="navbar-bg"></div><div class="navbar-inner"></div></div>
    <div class="page-content">
      <div class="block-title block-title-large">No Projects</div>
      <div class="block">
        <p>A project keeps issues on a board and pages of writing beside them.</p>
        <a href="/new-project/" class="button button-fill button-round button-large">New Project</a>
      </div>
    </div>
  </div>`

/* ── a project: its board, its issues, its pages ─────────────────────── */

const ProjectPage = (props, { $h, $f7, $f7router, $f7route, $store, $update }) => {
  const projects = $store.getters.projects
  const issues = $store.getters.issues
  const pages = $store.getters.pages
  let tab = $f7route.query.tab ?? 'board'
  const project = () => projects.value.find((p) => p.key === $f7route.params.key)

  // Framework7 switches the tabs (its tab links and tabs); the screen only follows which one is shown, for +
  const shown = (t) => () => {
    tab = t
    $update()
  }
  const TABS = [
    ['board', 'Board', 'rectangle_split_3x1_fill'],
    ['issues', 'Issues', 'list_bullet'],
    ['pages', 'Pages', 'doc_text_fill']
  ]
  const add = (status) => $f7router.navigate(tab === 'pages' ? `/projects/${$f7route.params.key}/new-page/` : `/projects/${$f7route.params.key}/new-issue/${status ? `?status=${status}` : ''}`)
  const more = (e) => {
    const p = project()
    ask($f7, e.target.closest('a'), {
      title: `Delete “${p.name}”? Its issues and its pages are deleted with it.`,
      action: 'Delete Project',
      onConfirm: () => {
        $store.dispatch('removeProject', p.id)
        const next = projects.value[0]
        if (isWide($f7)) $f7router.navigate(next ? `/projects/${next.key}/` : '/welcome/', { reloadDetail: true })
        else $f7router.back('/', { force: true })
      }
    })
  }
  const issueCard = (i, next) => $h`
    <div class="card">
      <a href="/projects/${$f7route.params.key}/issues/${i.id}/?from=Board" class="card-header">${i.title}</a>
      <div class="card-footer">
        <span><i class="icon f7-icons color-${typeOf(i.type).color}" style="font-size: 18px">${typeOf(i.type).icon}</i> ${metaOf(i)}</span>
        ${next
          ? $h`<a href="#" class="link icon-only" aria-label="Move ${i.key} to ${next.label}" title="Move to ${next.label}" @click=${() => $store.dispatch('updateIssue', { id: i.id, status: next.value })}><i class="icon f7-icons" style="font-size: 22px">arrow_right_circle</i></a>`
          : ''}
      </div>
    </div>`
  const issueRow = (i, next, from) => $h`
    <li class="swipeout">
      <div class="swipeout-content">
        <a href="/projects/${$f7route.params.key}/issues/${i.id}/?from=${from}" class="item-link item-content">
          <div class="item-media"><i class="icon f7-icons color-${typeOf(i.type).color}">${typeOf(i.type).icon}</i></div>
          <div class="item-inner">
            <div class="item-title-row">
              <div class="item-title">${i.title}</div>
              ${from === 'Issues' ? $h`<div class="item-after">${statusOf(i.status).label}</div>` : ''}
            </div>
            <div class="item-subtitle">${metaOf(i)}</div>
          </div>
        </a>
      </div>
      ${next
        ? $h`<div class="swipeout-actions-left">
            <a href="#" class="swipeout-close color-blue" @click=${() => $store.dispatch('updateIssue', { id: i.id, status: next.value })}>${next.label}</a>
          </div>`
        : ''}
      <div class="swipeout-actions-right">
        <a href="#" class="swipeout-close color-red" @click=${() => $store.dispatch('removeIssue', i.id)}>Delete</a>
      </div>
    </li>`

  return () => {
    const p = project()
    if (!p) return $h`<div class="page"></div>`
    const mine = issues.value.filter((i) => i.project === p.id)
    const leaves = tree(pages.value.filter((x) => x.project === p.id))
    const id = (t) => `tab-${t}-${p.key}`
    return $h`
      <div class="page">
        <div class="navbar">
          <div class="navbar-bg"></div>
          <div class="navbar-inner sliding">
            ${isWide($f7) ? '' : $h`<div class="left"><a href="#" class="link back" aria-label="Projects"><i class="icon icon-back"></i></a></div>`}
            <div class="title">${p.name}<span class="subtitle">${p.key}</span></div>
            <div class="right">
              <a href="#" class="link icon-only" aria-label=${tab === 'pages' ? 'New Page' : 'New Issue'} @click=${() => add()}><i class="icon f7-icons">plus</i></a>
              <a href="#" class="link icon-only" aria-label="More" @click=${more}><i class="icon f7-icons">ellipsis_circle</i></a>
            </div>
          </div>
        </div>
        <div class="toolbar tabbar tabbar-icons toolbar-bottom">
          <div class="toolbar-inner">
            <div class="toolbar-pane">
              ${TABS.map(
                ([t, label, icon]) => $h`
                  <a href="#${id(t)}" class="tab-link ${tab === t ? 'tab-link-active' : ''}">
                    <i class="icon f7-icons">${icon}</i>
                    <span class="tabbar-label">${label}</span>
                  </a>`
              )}
            </div>
          </div>
        </div>
        <div class="tabs">
          <div id=${id('board')} class="page-content tab ${tab === 'board' ? 'tab-active' : ''}" @tab:show=${shown('board')}>
            <div class="board-area"><div class="board">
              ${STATUSES.map((s, at) => {
                const column = columnOf(mine, p.id, s.value)
                return $h`
                  <div class="board-column">
                    <div class="block-title">${s.label} <span class="badge">${column.length}</span></div>
                    ${column.map((i) => issueCard(i, STATUSES[at + 1]))}
                    <div class="block"><a href="#" class="button" @click=${() => add(s.value)}><i class="icon f7-icons">plus</i> New Issue</a></div>
                  </div>`
              })}
            </div></div>
          </div>
          <div id=${id('issues')} class="page-content tab ${tab === 'issues' ? 'tab-active' : ''}" @tab:show=${shown('issues')}>
            <div class="list list-strong inset list-dividers-ios media-list">
              <ul>
                ${mine.map((i) => issueRow(i, null, 'Issues'))}
                <li><a href="#" class="list-button" @click=${() => add()}>New Issue</a></li>
              </ul>
            </div>
          </div>
          <div id=${id('pages')} class="page-content tab ${tab === 'pages' ? 'tab-active' : ''}" @tab:show=${shown('pages')}>
            <div class="list list-strong inset list-dividers-ios">
              <ul>
                ${leaves.map(
                  (l) => $h`
                    <li>
                      <a href="/projects/${p.key}/pages/${l.page.id}/" class="item-link item-content">
                        <div class="item-media"><i class="icon f7-icons ${l.depth ? 'color-gray' : 'color-orange'}">doc_text</i></div>
                        <div class="item-inner">
                          <div class="item-title">
                            ${l.page.title}
                            ${l.depth ? $h`<div class="item-footer">In ${l.path.join(' › ')}</div>` : ''}
                          </div>
                        </div>
                      </a>
                    </li>`
                )}
                <li><a href="#" class="list-button" @click=${() => add()}>New Page</a></li>
              </ul>
            </div>
          </div>
        </div>
      </div>`
  }
}

/* ── an issue ─────────────────────────────────────────────────────────── */

const IssuePage = (props, { $h, $f7, $f7router, $f7route, $store }) => {
  const issues = $store.getters.issues
  const issue = () => issues.value.find((i) => i.id === Number($f7route.params.id))
  const from = $f7route.query.from ?? 'Board'
  const update = (changes) => $store.dispatch('updateIssue', { id: Number($f7route.params.id), ...changes })
  const more = (e) => {
    const i = issue()
    ask($f7, e.target.closest('a'), {
      title: `Delete “${i.title}”? It cannot be brought back.`,
      action: 'Delete Issue',
      onConfirm: () => {
        $store.dispatch('removeIssue', i.id)
        $f7router.back()
      }
    })
  }
  const choice = (name, label, options, value) => $h`
    <li>
      <a class="item-link smart-select smart-select-init" data-open-in="popover" data-close-on-select="true">
        <select name=${name} @change=${(e) => update({ [name]: e.target.value })}>
          ${options.map((o) => $h`<option value=${o.value} selected=${o.value === value}>${o.label}</option>`)}
        </select>
        <div class="item-content"><div class="item-inner"><div class="item-title">${label}</div></div></div>
      </a>
    </li>`

  return () => {
    const i = issue()
    if (!i) return $h`<div class="page"></div>`
    return $h`
      <div class="page">
        <div class="navbar">
          <div class="navbar-bg"></div>
          <div class="navbar-inner">
            <div class="left"><a href="#" class="link back" aria-label=${from}><i class="icon icon-back"></i></a></div>
            <div class="title">${i.key}</div>
            <div class="right">
              <a href="#" class="link icon-only" aria-label="More" @click=${more}><i class="icon f7-icons">ellipsis_circle</i></a>
            </div>
          </div>
        </div>
        <div class="page-content">
          <div class="list list-strong inset">
            <ul>
              <li class="item-content item-input">
                <div class="item-inner">
                  <div class="item-input-wrap">
                    <input type="text" value=${i.title} placeholder="Title" @change=${(e) => e.target.value.trim() && update({ title: e.target.value.trim() })} />
                  </div>
                </div>
              </li>
            </ul>
          </div>
          <div class="list list-strong inset list-dividers">
            <ul>
              ${choice('status', 'Status', STATUSES, i.status)}
              ${choice('type', 'Type', TYPES, i.type)}
              ${choice('priority', 'Priority', PRIORITIES, i.priority)}
            </ul>
          </div>
          <div class="block-title">Description</div>
          <div class="list list-strong inset">
            <ul>
              <li class="item-content item-input">
                <div class="item-inner">
                  <div class="item-input-wrap">
                    <textarea class="resizable" placeholder="What is known about it" @change=${(e) => update({ description: e.target.value })}>${i.description}</textarea>
                  </div>
                </div>
              </li>
            </ul>
          </div>
          <div class="block-footer">${edited()}</div>
        </div>
      </div>`
  }
}

/* ── a page of writing ───────────────────────────────────────────────── */

const PagePage = (props, { $h, $f7, $f7router, $f7route, $store }) => {
  const pages = $store.getters.pages
  const leaf = () => tree(pages.value.filter((x) => x.project === pages.value.find((y) => y.id === Number($f7route.params.id))?.project)).find((l) => l.page.id === Number($f7route.params.id))
  const more = (e) => {
    const l = leaf()
    const under = pages.value.some((x) => x.parent === l.page.id)
    ask($f7, e.target.closest('a'), {
      title: `Delete “${l.page.title}”? ${under ? 'The pages under it are deleted with it.' : 'It cannot be brought back.'}`,
      action: 'Delete Page',
      onConfirm: () => {
        $store.dispatch('removePage', l.page.id)
        $f7router.back()
      }
    })
  }

  return () => {
    const l = leaf()
    if (!l) return $h`<div class="page"></div>`
    const subpages = pages.value.filter((x) => x.parent === l.page.id)
    return $h`
      <div class="page">
        <div class="navbar">
          <div class="navbar-bg"></div>
          <div class="navbar-inner">
            <div class="left"><a href="#" class="link back" aria-label=${l.path.at(-1) ?? 'Pages'}><i class="icon icon-back"></i></a></div>
            <div class="title">${l.page.title}</div>
            <div class="right">
              <a href="/projects/${$f7route.params.key}/pages/${l.page.id}/edit/" class="link">Edit</a>
              <a href="#" class="link icon-only" aria-label="More" @click=${more}><i class="icon f7-icons">ellipsis_circle</i></a>
            </div>
          </div>
        </div>
        <div class="page-content">
          ${l.depth ? $h`<div class="block-header">${l.path.join(' › ')}</div>` : ''}
          <div class="block-title block-title-large">${l.page.title}</div>
          <div class="block-footer">${edited()}</div>
          <div class="block">
            ${l.page.body.trim() ? $h`<p class="page-text">${l.page.body}</p>` : $h`<p>Nothing is written here yet.</p>`}
          </div>
          <div class="block-title">Pages Under It</div>
          <div class="list list-strong inset list-dividers">
            <ul>
              ${subpages.map(
                (s) => $h`
                  <li>
                    <a href="/projects/${$f7route.params.key}/pages/${s.id}/" class="item-link item-content">
                      <div class="item-media"><i class="icon f7-icons color-gray">doc_text</i></div>
                      <div class="item-inner"><div class="item-title">${s.title}</div></div>
                    </a>
                  </li>`
              )}
              <li><a href="/projects/${$f7route.params.key}/new-page/?parent=${l.page.id}" class="list-button">New Page Under It</a></li>
            </ul>
          </div>
        </div>
      </div>`
  }
}

/* ── sheets ──────────────────────────────────────────────────────────── */

/** A form sheet: Cancel, its title and its confirming button in the bar; Cancel with something typed asks first. */
function sheet($h, { title, confirm, ready, onCancel, onConfirm, body }) {
  return $h`
    <div class="popup">
      <div class="view">
        <div class="page">
          <div class="navbar">
            <div class="navbar-bg"></div>
            <div class="navbar-inner">
              <div class="left"><a href="#" class="link" @click=${onCancel}>Cancel</a></div>
              <div class="title">${title}</div>
              <div class="right"><a href="#" class="link ${ready ? '' : 'disabled'}" @click=${onConfirm}>${confirm}</a></div>
            </div>
          </div>
          <div class="page-content">${body}</div>
        </div>
      </div>
    </div>`
}

/** Leave a sheet: at once when nothing was typed, or after asking. */
function leave($f7, dirty, target) {
  if (!dirty) return $f7.popup.close()
  $f7.actions
    .create({
      targetEl: target,
      buttons: [
        [
          { text: 'You have unsaved changes.', label: true },
          { text: 'Discard Changes', color: 'red', onClick: () => $f7.popup.close() }
        ],
        [{ text: 'Keep Editing', bold: true }]
      ]
    })
    .open()
}

const suggestKey = (name) => {
  const words = name.toUpperCase().match(/[A-Z0-9]+/g) ?? []
  return (words.length > 1 ? words.map((w) => w[0]).join('') : (words[0] ?? '').slice(0, 3)).replace(/^[0-9]+/, '').slice(0, 5)
}

const NewProjectSheet = (props, { $h, $f7, $store, $update, $f7route }) => {
  let name = ''
  let key = ''
  let keyed = false
  const valid = () => name.trim() !== '' && /^[A-Z][A-Z0-9]{1,4}$/.test(key)
  const taken = () => $store.getters.projects.value.some((p) => p.key === key)
  const add = () => {
    if (!valid() || taken()) return
    const project = $store.dispatch('addProject', { name: name.trim(), key })
    $f7.popup.close()
    Promise.resolve(project).then(() => $f7.views.main.router.navigate(`/projects/${key}/`, { reloadDetail: true }))
  }
  return () =>
    sheet($h, {
      title: 'New Project',
      confirm: 'Add',
      ready: valid() && !taken(),
      onCancel: (e) => leave($f7, name !== '' || key !== '', e.target),
      onConfirm: add,
      body: $h`
        <div class="list list-strong inset list-dividers">
          <ul>
            <li class="item-content item-input">
              <div class="item-inner">
                <div class="item-title item-label">Name</div>
                <div class="item-input-wrap">
                  <input type="text" placeholder="Website" autofocus value=${name} @input=${(e) => {
                    name = e.target.value
                    if (!keyed) key = suggestKey(name)
                    $update()
                  }} />
                </div>
              </div>
            </li>
            <li class="item-content item-input ${taken() ? 'item-input-invalid' : ''}">
              <div class="item-inner">
                <div class="item-title item-label">Key</div>
                <div class="item-input-wrap">
                  <input type="text" placeholder="WEB" maxlength="5" value=${key} @input=${(e) => {
                    key = e.target.value.toUpperCase()
                    keyed = true
                    $update()
                  }} />
                </div>
              </div>
            </li>
          </ul>
        </div>
        <div class="block-footer">
          ${taken() ? `Another project has the key ${key}.` : `Its issues are numbered under the key: ${key || 'WEB'}-1, ${key || 'WEB'}-2.`}
        </div>`
    })
}

const NewIssueSheet = (props, { $h, $f7, $store, $update, $f7route }) => {
  const project = () => $store.getters.projects.value.find((p) => p.key === $f7route.params.key)
  let title = ''
  let type = 'task'
  let priority = 'medium'
  let status = $f7route.query.status ?? 'todo'
  const add = () => {
    if (!title.trim()) return
    $store.dispatch('addIssue', { project: project().id, title: title.trim(), type, priority, status })
    $f7.popup.close()
  }
  const segmented = (label, options, value, set) => $h`
    <div class="block-title">${label}</div>
    <div class="block">
      <div class="segmented segmented-strong segmented-round">
        ${options.map((o) => $h`<a href="#" class="button ${o.value === value ? 'button-active' : ''}" @click=${() => (set(o.value), $update())}>${o.label}</a>`)}
        <span class="segmented-highlight"></span>
      </div>
    </div>`
  return () =>
    sheet($h, {
      title: 'New Issue',
      confirm: 'Add',
      ready: title.trim() !== '',
      onCancel: (e) => leave($f7, title !== '', e.target),
      onConfirm: add,
      body: $h`
        <div class="list list-strong inset">
          <ul>
            <li class="item-content item-input">
              <div class="item-inner">
                <div class="item-input-wrap">
                  <input type="text" placeholder="Title" autofocus value=${title} @input=${(e) => ((title = e.target.value), $update())} @keydown=${(e) => e.key === 'Enter' && add()} />
                </div>
              </div>
            </li>
          </ul>
        </div>
        ${segmented('Type', TYPES, type, (v) => (type = v))}
        ${segmented('Priority', PRIORITIES, priority, (v) => (priority = v))}
        ${segmented('Column', STATUSES, status, (v) => (status = v))}`
    })
}

const NewPageSheet = (props, { $h, $f7, $store, $update, $f7route }) => {
  const project = () => $store.getters.projects.value.find((p) => p.key === $f7route.params.key)
  const parent = Number($f7route.query.parent ?? 0)
  let title = ''
  const add = () => {
    if (!title.trim()) return
    const id = $store.dispatch('addPage', { project: project().id, title: title.trim(), parent })
    $f7.popup.close()
    Promise.resolve(id).then((page) => $f7.views.main.router.navigate(`/projects/${$f7route.params.key}/pages/${page}/`))
  }
  return () =>
    sheet($h, {
      title: parent ? 'New Page Under It' : 'New Page',
      confirm: 'Add',
      ready: title.trim() !== '',
      onCancel: (e) => leave($f7, title !== '', e.target),
      onConfirm: add,
      body: $h`
        <div class="list list-strong inset">
          <ul>
            <li class="item-content item-input">
              <div class="item-inner">
                <div class="item-input-wrap">
                  <input type="text" placeholder="Title" autofocus value=${title} @input=${(e) => ((title = e.target.value), $update())} @keydown=${(e) => e.key === 'Enter' && add()} />
                </div>
              </div>
            </li>
          </ul>
        </div>`
    })
}

const EditPageSheet = (props, { $h, $f7, $store, $update, $f7route }) => {
  const page = $store.getters.pages.value.find((p) => p.id === Number($f7route.params.id))
  let title = page.title
  let body = page.body
  const save = () => {
    if (!title.trim()) return
    $store.dispatch('savePage', { id: page.id, title: title.trim(), body })
    $f7.popup.close()
  }
  return () =>
    sheet($h, {
      title: 'Edit Page',
      confirm: 'Done',
      ready: title.trim() !== '',
      onCancel: (e) => leave($f7, title !== page.title || body !== page.body, e.target),
      onConfirm: save,
      body: $h`
        <div class="list list-strong inset list-dividers">
          <ul>
            <li class="item-content item-input">
              <div class="item-inner">
                <div class="item-input-wrap">
                  <input type="text" placeholder="Title" value=${title} @input=${(e) => ((title = e.target.value), $update())} />
                </div>
              </div>
            </li>
            <li class="item-content item-input">
              <div class="item-inner">
                <div class="item-input-wrap">
                  <textarea class="resizable" placeholder="Start writing" @input=${(e) => ((body = e.target.value), $update())}>${body}</textarea>
                </div>
              </div>
            </li>
          </ul>
        </div>`
    })
}

/* ── the app ─────────────────────────────────────────────────────────── */

const routes = [
  {
    path: '/',
    component: ProjectsPage,
    master: true,
    detailRoutes: [
      { path: '/welcome/', component: WelcomePage },
      { path: '/projects/:key/', component: ProjectPage },
      { path: '/projects/:key/issues/:id/', component: IssuePage },
      { path: '/projects/:key/pages/:id/', component: PagePage }
    ]
  },
  { path: '/new-project/', popup: { component: NewProjectSheet } },
  { path: '/projects/:key/new-issue/', popup: { component: NewIssueSheet } },
  { path: '/projects/:key/new-page/', popup: { component: NewPageSheet } },
  { path: '/projects/:key/pages/:id/edit/', popup: { component: EditPageSheet } }
]

// ?theme=dark|light and ?url=<route> let the design be opened at any screen (for pictures and for review)
const query = new URLSearchParams(location.search)

// In a sandboxed frame (an app's window, an artifact), reading navigator.serviceWorker throws; Framework7 reads it as it
// starts, so it is read as there being none.
try {
  void navigator.serviceWorker
} catch {
  Object.defineProperty(navigator, 'serviceWorker', { value: undefined, configurable: true })
}

// Light or dark: ?theme, else the page's data-theme (set by whatever frames it), else the system's. Framework7 reads
// the `dark` class on the page.
const root = document.documentElement
const system = matchMedia('(prefers-color-scheme: dark)')
const followTheme = () => {
  const theme = query.get('theme') ?? root.dataset.theme
  root.classList.toggle('dark', theme === 'dark' || (theme !== 'light' && system.matches))
}
followTheme()
new MutationObserver(followTheme).observe(root, { attributes: true, attributeFilter: ['data-theme'] })
system.addEventListener('change', followTheme)

const app = new Framework7({
  el: '#app',
  name: 'Projects',
  theme: 'ios',
  store,
  routes,
  view: { masterDetailBreakpoint: WIDE },
  popup: { closeOnEscape: true },
  actions: { closeOnEscape: true },
  swipeout: { removeElements: false }
})

// a wide window shows the first project beside the list, as an iPad's split view does; a narrow one starts at the list
const first = store.getters.projects.value[0]
const start = query.get('url') ?? (isWide(app) ? (first ? `/projects/${first.key}/` : '/welcome/') : null)
app.on('pageInit', function opened(page) {
  if (page.route.path !== '/') return
  app.off('pageInit', opened)
  // `|` chains steps: a project, then an issue in it, then a sheet over it
  if (start) start.split('|').forEach((step, at) => setTimeout(() => app.views.main.router.navigate(step, { animate: false }), at * 350))
})
app.views.create('.view-main', { url: '/' })
