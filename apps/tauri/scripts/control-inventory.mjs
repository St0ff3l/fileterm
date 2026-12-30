import assert from 'node:assert/strict'
import { readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { format } from 'prettier'
import ts from 'typescript'

const root = fileURLToPath(new URL('../../../', import.meta.url))
const renderer = 'apps/tauri/src/renderer'
const report = join(root, 'docs/quality/control-inventory.md')
const controls = new Set([
  'select',
  'DropdownSelect',
  'SegmentedControl',
  'SubtabBar',
  'SelectionControl',
  'Checkbox',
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
const fields = new Set([
  'CommandCodeEditor',
  'ConfigInputPromptModal',
  'ConnectionNoteField',
  'ConnectionSecretField',
  'ManagerInlineFolderRow',
  'NodeMemo',
  'PaneFilterBar',
  'PanePathBar',
  'SshConfigHostField',
  'TerminalFindBar',
  'ThemeColorField'
])
const actionColumns = {
  shared: '公共文字',
  aligned: '显式校准',
  icon: '图标或空白',
  text: '直接文字',
  mixed: '复合',
  control: '选择控件',
  wrapper: '封装调用',
  click: '其他点击'
}
const fieldColumns = {
  input: '单行输入',
  search: '搜索与过滤',
  number: '数值输入',
  textarea: '多行输入',
  field: '输入封装'
}

// Follow literal branches, e.g. password visibility toggles. A forwarded type
// can also be a checkbox or a radio (SelectionControl), so never guess "text".
function inputTypes(node) {
  if (ts.isJsxExpression(node) || ts.isParenthesizedExpression(node)) {
    return node.expression ? inputTypes(node.expression) : []
  }
  if (ts.isConditionalExpression(node)) return [...inputTypes(node.whenTrue), ...inputTypes(node.whenFalse)]
  return ts.isStringLiteralLike(node) ? [node.text.toLowerCase()] : []
}

const textTypes = new Set(['text', 'search', 'password', 'email', 'tel', 'url', 'number'])
function classifyInput(attrs, types) {
  if (types.includes('image')) return 'icon'
  if (types.some((type) => ['button', 'submit', 'reset'].includes(type))) return 'text'
  if (!types.some((type) => textTypes.has(type))) return
  if (types.includes('number') || /\b(numeric|decimal)\b/.test(attrs.inputMode)) return 'number'
  // Terminal find, pane filters and some search boxes are plain text inputs.
  const hints = [attrs.className, attrs.placeholder, attrs.role, attrs.inputMode, attrs.value].join(' ')
  if (types.includes('search') || /search|filter|findQuery/i.test(hints)) return 'search'
  return 'input'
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

function classify(tag, attrs, children, types) {
  if (attrs.hidden === 'true' || /^\{\s*true\s*\}$|^['"]/.test(attrs.hidden)) return
  if (tag === 'input' || tag === 'Input') return classifyInput(attrs, types)
  if (tag === 'textarea' || tag === 'Textarea') return 'textarea'
  if (fields.has(tag)) return 'field'
  if (controls.has(tag)) return 'control'
  const shared = tag === 'Button' || tag === 'PanelActionButton'
  if (!shared && (/^[A-Z]\w*(?:Button|Toggle)$/.test(tag) || wrappers.has(tag))) return 'wrapper'
  const role = /\b(button|tab|menuitem|option|switch)\b/.test(attrs.role)
  if (!shared && !role && tag !== 'button' && tag !== 'summary') {
    if (attrs.onClick && /^[a-z]/.test(tag)) return 'click'
    return
  }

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
      let types = ['text']
      for (const attr of opening.attributes.properties) {
        if (!ts.isJsxAttribute(attr)) continue
        const name = attr.name.getText()
        attrs[name] = attr.initializer?.getText() ?? 'true'
        if (name === 'type' && attr.initializer) types = inputTypes(attr.initializer)
      }
      const children = (node.children ?? []).filter((child) =>
        ts.isJsxText(child) ? child.text.trim() : !ts.isJsxExpression(child) || child.expression
      )
      const kind = classify(tag, attrs, children, types)
      if (kind) {
        const pos = ast.getLineAndCharacterOfPosition(node.getStart())
        const identity =
          attrs.className ||
          attrs.ariaLabel ||
          attrs['aria-label'] ||
          attrs.title ||
          attrs.label ||
          attrs.id ||
          attrs.name ||
          ''
        // Native size describes character capacity or visible rows, not a design size.
        const size = attrs.sizeVariant || (/^[A-Z]/.test(tag) && attrs.size) || ''
        const label =
          children.map((child) => child.getText()).join(' ') ||
          attrs.label ||
          attrs.children ||
          attrs.placeholder ||
          (kind in fieldColumns ? attrs.type || attrs.inputMode : attrs.value) ||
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
          label: compact(label).slice(0, 140),
          size: compact(size).replace(/^(['"])(.*)\1$/, '$2')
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

const inputs = scan(
  'fields.tsx',
  `<>
    <Input sizeVariant="panel" type={visible ? 'text' : 'password'} />
    <input size={8} onClick={stopPropagation} /><Textarea/><textarea rows={2}/><select/>
    <input type="search"/><Input placeholder={t.networkFilter}/><input value={findQuery}/>
    <Input type="number"/><input inputMode="numeric"/><Input inputMode={'decimal'}/>
    <TerminalFindBar/><PaneFilterBar/><ConnectionSecretField/><CommandCodeEditor/>
    <TagInput/><SelectionControl type="radio"/><Checkbox/><input type="submit"/><input type="image"/>
    <input hidden/><Input hidden={true}/><textarea hidden/><input type={'hidden'}/>
    <input type="checkbox" onClick={toggle}/><Input type="file"/><input type="range"/>
    <input type="color"/><input type={selected ? 'radio' : 'checkbox'}/><input type={type}/>
  </>`
)
assert.deepEqual(
  inputs.map(({ kind }) => kind),
  [
    'input',
    'input',
    'textarea',
    'textarea',
    'control',
    'search',
    'search',
    'search',
    'number',
    'number',
    'number',
    'field',
    'field',
    'field',
    'field',
    'control',
    'control',
    'control',
    'text',
    'icon'
  ]
)
assert.equal(inputs[0].size, 'panel')
assert.equal(inputs[1].size, '')

const rows = readdirSync(join(root, renderer), { recursive: true })
  .filter((name) => /\.tsx$/.test(name))
  .map((name) => renderer + '/' + name.replaceAll('\\', '/'))
  .sort()
  .flatMap((file) => scan(file, readFileSync(join(root, file), 'utf8')))
assert.ok(rows.length, 'No renderer controls found')

async function summary(columns) {
  const items = rows.filter(({ kind }) => kind in columns)
  const groups = Object.groupBy(items, ({ file }) => {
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
    counts('合计', items)
  ]
    .map((row) => '| ' + row.join(' | ') + ' |')
    .join('\n')
  return (await format(table, { parser: 'markdown' })).trim()
}

const [mode] = process.argv.slice(2)
if (!mode) {
  for (const row of rows) {
    console.log(
      [row.kind, `${row.file}:${row.line}:${row.column}`, row.tag, row.identity, row.label, row.size].join('\t')
    )
  }
} else if (mode === '--json') {
  console.log(JSON.stringify(rows, null, 2))
} else if (mode === '--write' || mode === '--check') {
  const current = readFileSync(report, 'utf8').replaceAll('\r\n', '\n')
  const marker = '<!-- control-inventory -->'
  const parts = current.split(marker)
  assert.equal(parts.length, 3, 'Expected two control-inventory markers')
  parts[1] = [
    '',
    `共 ${rows.length} 个源码位置。`,
    '### 按钮、选择控件与其他操作',
    await summary(actionColumns),
    '### 输入框与输入封装',
    await summary(fieldColumns),
    ''
  ].join('\n\n')
  const next = parts.join(marker)
  if (mode === '--write') writeFileSync(report, next)
  else assert.ok(current === next, 'Refresh the summary with node apps/tauri/scripts/control-inventory.mjs --write')
} else {
  throw new Error('Usage: node apps/tauri/scripts/control-inventory.mjs [--json | --write | --check]')
}
