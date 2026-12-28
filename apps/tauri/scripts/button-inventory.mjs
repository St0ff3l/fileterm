import assert from 'node:assert/strict'
import { readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { format } from 'prettier'
import ts from 'typescript'

const root = fileURLToPath(new URL('../../../', import.meta.url))
const renderer = 'apps/tauri/src/renderer'
const report = join(root, 'docs/quality/button-inventory.md')
const controls = new Set([
  'select',
  'DropdownSelect',
  'SegmentedControl',
  'SubtabBar',
  'SelectionControl',
  'SegmentRadio',
  'RadioCardGroup',
  'ToggleSwitch',
  'TransferSidebarSettingControl',
  'ManagerSortHeader',
  'TagInput'
])
const wrappers = new Set([
  'MenuAction',
  'SidebarUpdateHint',
  'ConfirmActionDialog',
  'SensitiveInputDialog',
  'SettingsDisclosureSummary'
])
const columns = {
  shared: '公共文字',
  aligned: '显式校准',
  icon: '图标或空白',
  text: '直接文字',
  mixed: '复合',
  control: '选择控件',
  wrapper: '封装调用',
  click: '其他点击'
}

function hasAlignedLabel(node) {
  if (ts.isJsxElement(node) || ts.isJsxSelfClosingElement(node)) {
    const tag = (node.openingElement ?? node).tagName.getText()
    if (['AlignedLabel', 'SidebarAlignedLabel', 'StableButtonLabel', 'StableButtonContent'].includes(tag)) return true
    if (tag === 'button' || tag === 'Button') return false
    return node.children?.some(hasAlignedLabel)
  }
  return ts.forEachChild(node, hasAlignedLabel)
}

function classify(tag, attrs, children) {
  if (controls.has(tag)) return 'control'
  const shared = tag === 'Button' || tag === 'PanelActionButton'
  if (!shared && (/^[A-Z]\w*(?:Button|Toggle)$/.test(tag) || wrappers.has(tag))) return 'wrapper'
  const role = /\b(button|tab|menuitem|option|switch)\b/.test(attrs.role)
  const input = tag === 'input' && /\b(button|submit|reset|image)\b/.test(attrs.type)
  if (!shared && !role && !input && tag !== 'button' && tag !== 'summary') {
    if (attrs.onClick && /^[a-z]/.test(tag)) return 'click'
    return
  }

  if (input) return attrs.type.includes('image') ? 'icon' : 'text'
  if (!children.length) {
    if (attrs.children) return 'mixed'
    return shared && !attrs.icon ? 'mixed' : 'icon'
  }
  if (children.some(hasAlignedLabel)) return 'aligned'
  if (children.length !== 1) return 'mixed'
  const child = children[0]
  if (ts.isJsxElement(child) || ts.isJsxSelfClosingElement(child)) {
    const name = (child.openingElement ?? child).tagName.getText()
    return ['AppIcon', 'MaterialIcon', 'svg'].includes(name) ? 'icon' : 'mixed'
  }
  if (ts.isJsxFragment(child) || /<[A-Za-z>]/.test(child.getText()) || child.expression?.getText() === 'children')
    return 'mixed'
  return shared ? 'shared' : 'text'
}

const compact = (s) => s.replace(/\s+/g, ' ').trim()
function scan(file, source) {
  const ast = ts.createSourceFile(file, source, ts.ScriptTarget.Latest, true, ts.ScriptKind.TSX)
  const rows = []
  function visit(node) {
    if (ts.isJsxElement(node) || ts.isJsxSelfClosingElement(node)) {
      const opening = node.openingElement ?? node
      const tag = opening.tagName.getText()
      const attrs = {}
      for (const attr of opening.attributes.properties) {
        if (ts.isJsxAttribute(attr)) attrs[attr.name.getText()] = attr.initializer?.getText() ?? 'true'
      }
      const children = (node.children ?? []).filter((child) =>
        ts.isJsxText(child) ? child.text.trim() : !ts.isJsxExpression(child) || child.expression
      )
      const kind = classify(tag, attrs, children)
      if (kind) {
        const pos = ast.getLineAndCharacterOfPosition(node.getStart())
        const identity = attrs.className || attrs.ariaLabel || attrs['aria-label'] || attrs.title || attrs.label || ''
        const label =
          children.map((child) => child.getText()).join(' ') ||
          attrs.label ||
          attrs.children ||
          attrs.value ||
          attrs.options ||
          attrs.icon ||
          attrs.onClick ||
          ''
        rows.push({
          file,
          line: pos.line + 1,
          column: pos.character + 1,
          tag,
          kind,
          identity: compact(identity).slice(0, 90),
          label: compact(label).slice(0, 140)
        })
      }
    }
    ts.forEachChild(node, visit)
  }
  visit(ast)
  return rows
}

// Catch accidental under-counting of nested controls, conditional roles and generic JSX.
const sample = scan(
  'sample.tsx',
  `<>
  <Button icon={<AppIcon/>}>{t.save}</Button><button><MaterialIcon/></button>
  <div role={active ? 'button' : undefined}><button>Run</button><small>2</small></div>
  <button><AlignedLabel>{t.run}</AlignedLabel></button><DropdownSelect<string> options={opts}/>
  <CloseButton/><span onClick={choose}>Sort</span>{/* <button>ignored</button> */}
</>`
)
assert.deepEqual(
  sample.map((row) => row.kind),
  ['shared', 'icon', 'mixed', 'text', 'aligned', 'control', 'wrapper', 'click']
)

const rows = readdirSync(join(root, renderer), { recursive: true })
  .filter((name) => /\.tsx$/.test(name))
  .map((name) => renderer + '/' + name.replaceAll('\\', '/'))
  .sort()
  .flatMap((file) => scan(file, readFileSync(join(root, file), 'utf8')))
assert.ok(rows.length, 'No renderer buttons found')

async function summary() {
  const groups = Object.groupBy(rows, ({ file }) => {
    const [folder, feature] = file.slice(renderer.length + 1).split('/')
    return folder === 'features' ? feature : folder
  })
  const counts = (name, group) => [
    name,
    ...Object.keys(columns).map((kind) => group.filter((row) => row.kind === kind).length),
    group.length
  ]
  const table = [
    ['目录', ...Object.values(columns), '合计'],
    ['---', ...Object.keys(columns).map(() => '---:'), '---:'],
    ...Object.entries(groups).map(([name, group]) => counts(name, group)),
    counts('合计', rows)
  ]
    .map((row) => '| ' + row.join(' | ') + ' |')
    .join('\n')
  return (await format(table, { parser: 'markdown' })).trim()
}

const [mode] = process.argv.slice(2)
if (!mode) {
  for (const row of rows) {
    console.log([row.kind, `${row.file}:${row.line}:${row.column}`, row.tag, row.identity, row.label].join('\t'))
  }
} else if (mode === '--json') {
  console.log(JSON.stringify(rows, null, 2))
} else if (mode === '--write' || mode === '--check') {
  const current = readFileSync(report, 'utf8').replaceAll('\r\n', '\n')
  const marker = '<!-- button-inventory -->'
  const parts = current.split(marker)
  assert.equal(parts.length, 3, 'Expected two button-inventory markers')
  parts[1] = '\n\n' + (await summary()) + '\n\n'
  const next = parts.join(marker)
  if (mode === '--write') writeFileSync(report, next)
  else assert.ok(current === next, 'Refresh the summary with node apps/tauri/scripts/button-inventory.mjs --write')
} else {
  throw new Error('Usage: node apps/tauri/scripts/button-inventory.mjs [--json | --write | --check]')
}
