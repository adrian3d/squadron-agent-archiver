const $ = (id) => document.getElementById(id)
const el = (tag, text, attrs = {}) => Object.assign(document.createElement(tag), { textContent: text ?? '' }, attrs)
const when = (secs) => (secs ? new Date(secs * 1000).toLocaleString('fr-FR', { dateStyle: 'short', timeStyle: 'short' }) : 'jamais')
const CATEGORIES = [
  ['new', 'À faire'],
  ['indeterminate', 'En cours'],
  ['done', 'Terminé'],
]
const same = (a) => (b) => a.toLowerCase() === b.toLowerCase()

const stateClass = (tag) => (!tag.status ? 'lost' : ['new', 'indeterminate', 'done'].includes(tag.category) ? tag.category : 'new')

function stateOf(tag) {
  const text = (tag.status ?? 'introuvable sur Jira') + (tag.waiting ? ' · archivage en attente' : '')
  return el('span', text, { className: `state ${stateClass(tag)}` })
}

// Squadron opens an https link in the browser since 0.73.0.
function ticketLink(key, url) {
  return url ? el('a', key, { className: 'key', href: url, title: 'Ouvrir dans Jira' }) : el('code', key)
}

function agentCell(id, name, hint) {
  const cell = el('td')
  if (!id) return Object.assign(cell, { textContent: name })
  const button = el('button', name, { className: 'agent', title: hint })
  button.onclick = () => squadron.send({ type: 'show', agent: id })
  cell.append(button)
  return cell
}

function link(text, onclick) {
  const button = el('button', text, { className: 'link' })
  button.onclick = onclick
  return button
}

function chips(list) {
  const box = el('div', '', { className: 'chips' })
  if (!list.length) box.append(el('span', 'Aucun statut : jamais archivé.', { className: 'muted' }))
  box.append(...list.map((name) => el('span', name, { className: 'chip' })))
  return box
}

function card(title, actions, exception) {
  const box = el('div', '', { className: `rule${exception ? ' exception' : ''}` })
  const head = el('div', '', { className: 'head' })
  const name = el('b', title)
  if (exception) name.append(el('span', 'exception', { className: 'badge' }))
  const right = el('div', '', { className: 'actions' })
  right.append(...actions.filter(Boolean))
  head.append(name, right)
  box.append(head)
  return box
}

function renderSites(sites) {
  const box = $('sites')
  box.replaceChildren()
  const line = (text, label, account) => {
    const row = el('p', '', { className: 'row' })
    const open = el('button', label, { className: 'primary' })
    open.onclick = () => squadron.send({ type: 'account', account })
    row.append(el('span', text), open)
    box.append(row)
  }
  if (!sites.length) line('Aucun site Jira : l’extension ne peut lire aucun ticket.', 'Ajouter un site Jira')
  for (const s of sites.filter((s) => s.refused)) line(`⚠ ${s.site} refuse l’e-mail ou le jeton.`, 'Corriger', s.id)
}

/** `checked` is the list being edited, changed in place. */
function statusEditor({ statuses, checked, onSave, onCancel, onReload }) {
  const box = el('div')
  const loaded = statuses ?? []
  const known = (category) => loaded.filter((s) => s.category === category).map((s) => s.name)
  const others = [
    ...loaded.filter((s) => !CATEGORIES.some(([key]) => key === s.category)).map((s) => s.name),
    ...checked.filter((n) => !loaded.some((s) => same(n)(s.name))),
  ]
  const groups = [...CATEGORIES.map(([key, label]) => [key, label, known(key)]), ['', 'Autres', others]]
  const columns = el('div', '', { className: 'columns' })
  for (const [key, label, names] of groups.filter(([, , names]) => names.length)) {
    const column = el('div', '', { className: `column ${key || 'new'}` })
    column.append(el('h3', label))
    for (const name of names) {
      const input = el('input', '', { type: 'checkbox', checked: checked.some(same(name)) })
      input.onchange = () => {
        checked.splice(0, checked.length, ...checked.filter((n) => !same(n)(name)))
        if (input.checked) checked.push(name)
      }
      const row = el('label')
      row.append(input, name)
      column.append(row)
    }
    columns.append(column)
  }
  if (!loaded.length && !others.length) columns.append(el('span', 'Chargement des statuts depuis Jira…', { className: 'muted' }))
  const save = el('button', 'Enregistrer', { className: 'primary' })
  save.onclick = onSave
  const cancel = el('button', 'Annuler')
  cancel.onclick = onCancel
  const actions = el('div', '', { className: 'row' })
  actions.append(save, cancel, link('Recharger les statuts depuis Jira', onReload))
  box.append(columns, actions)
  return box
}
