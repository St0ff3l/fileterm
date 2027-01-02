import { execFileSync } from 'node:child_process'
import assert from 'node:assert/strict'
import { readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { format } from 'prettier'

const root = fileURLToPath(new URL('../../../', import.meta.url))
const report = join(root, 'docs/quality/gpui-control-inventory.md')
const shared = [
  'action_button',
  'panel_button',
  'icon_button',
  'close_button',
  'form_input',
  'embedded_input',
  'embedded_textarea',
  'form_textarea',
  'compact_input',
  'selection::radio_card',
  'FileField::path',
  'FileField::filter',
  'menu_item',
  'select::form_field',
  'select::field',
  'select',
  'confirm::action',
  'confirm::dialog_button',
  'SelectionControl::new',
  'Segments',
  'Toggle'
]
const direct = [
  'Button',
  'Input',
  'Textarea',
  'Select',
  'Checkbox',
  'Radio',
  'Switch',
  'Slider',
  'Popover',
  'Tooltip',
  'Menu',
  'Tree',
  'Editor',
  'NumberInput',
  'DropdownMenu',
  'Dialog',
  'List',
  'Tab',
  'TabBar',
  'Scrollbar',
  'PopupMenu'
].map((n) => n + '::new')
const controls = new Set([...shared, ...direct])
const structs = new Set(['Segments', 'Toggle'])

// Mask literals and nested comments without changing line numbers or UTF-16 offsets.
function mask(source) {
  const token = /\/\/[^\n]*|\/\*|(?:br|cr|r)(#*)"[\s\S]*?"\1|"(?:\\[\s\S]|[^"\\])*"|'(?:\\.|[^'\\\n])'/g
  let out = '',
    start = 0
  for (let m; (m = token.exec(source));) {
    if (m[0] === '/*') {
      const delimiter = /\/\*|\*\//g
      delimiter.lastIndex = token.lastIndex
      let depth = 1
      while (depth) {
        const next = delimiter.exec(source)
        if (!next) {
          delimiter.lastIndex = source.length
          break
        }
        depth += next[0] === '/*' ? 1 : -1
      }
      token.lastIndex = delimiter.lastIndex
    }
    out += source.slice(start, m.index) + source.slice(m.index, token.lastIndex).replace(/[^\n]/g, ' ')
    start = token.lastIndex
  }
  return out + source.slice(start)
}

// Only block a literal passed directly to a theme-controlled property.
// Palette values, shadows, syntax colors and user data require context.
function classify(row, code, pos, open) {
  if (row.type === '直接构造') return { level: '复核', reason: '确认是否已有适用的公共控件' }
  if (row.type !== '样式命中') return { level: '正常', reason: row.type }
  if (/^(gap|p|px|py|pl|pr|pt|pb)$/.test(row.control)) return { level: '正常', reason: '布局间距' }
  if (row.file === 'ui/theme.rs' || row.file.startsWith('ui/theme/')) return { level: '正常', reason: '主题定义' }
  if (/^(rgb|rgba|hsl|hsla)$/.test(row.control)) {
    const property = /\.(bg|text_color|border_color|foreground|background)\s*\(\s*(?:\w+\s*::\s*)*$/.exec(
      code.slice(Math.max(0, pos - 150), pos)
    )
    const literal = /^\s*(0x[\da-f_]+|[\d._]+(?:\s*,\s*[\d._]+)*)\s*,?\s*\)\s*(?:\.\s*into\s*\(\s*\)\s*)?,?\s*\)/i.exec(
      code.slice(open + 1, open + 150)
    )
    if (property && literal)
      return {
        level: '违规',
        reason: '控件颜色直接使用字面量，请改用主题语义色',
        signature: property[1] + '(' + row.control + '(' + literal[1].replace(/\s/g, '') + '))'
      }
    return { level: '复核', reason: '核对颜色用途和主题切换' }
  }
  return { level: '复核', reason: row.control === 'rounded' ? '核对圆角偏好' : '核对字号与缩放' }
}

function scan(file, source) {
  const code = mask(source)
  const rows = []
  const internal = /^ui(?:\.rs$|\/(?:components\/|(?:select|selection|toggle|segmented|confirm|file_field)\.rs$))/.test(
    file
  )
  const aliases = new Map()
  for (const m of code.matchAll(/\buse\s+[^;]+;/g)) {
    for (const [, name, alias] of m[0].matchAll(/\b(\w+)\s+as\s+(\w+)/g)) aliases.set(alias, name)
  }
  const tokens = code.matchAll(/#\s*\[\s*(?:cfg\s*\(\s*test\s*\)|(?:gpui(?:_kit)?::)?test)\s*\]|\b\w+|::|[{}();.,]/g)
  let depth = 0,
    skip = null,
    line = 1,
    offset = 0
  const prev = []
  for (const m of tokens) {
    const t = m[0]
    if (t.startsWith('#') && skip === null) skip = depth
    if (t === '{') depth++
    if (t === '}') depth--
    if (skip !== null) {
      if ((t === '}' || t === ';') && depth === skip) skip = null
      prev.length = 0
      continue
    }
    if (t === '(' || t === '{') {
      const [last, operator, receiver] = prev
      const op = operator?.value,
        owner = receiver?.value
      if (!last) continue
      const resolve = (n) => aliases.get(n) ?? n
      const name = op === '.' ? last.value : resolve(last.value)
      const pair = op === '::' ? resolve(owner) + '::' + name : ''
      const id = controls.has(pair) ? pair : name
      let type
      if (
        controls.has(id) &&
        structs.has(id) === (t === '{') &&
        !['fn', 'struct', 'impl', 'for', 'enum', 'trait'].includes(op) &&
        !(op === '.' && name === 'select') &&
        !(id === 'select' && file === 'ui/segmented.rs') &&
        !(id === 'Toggle' && file === 'ui/toggle.rs' && owner === 'Control')
      ) {
        type = internal ? '公共层内部' : direct.includes(id) ? '直接构造' : '公共调用'
      } else if (
        t === '(' &&
        !internal &&
        op !== 'fn' &&
        ((/^(rgb|rgba|hsl|hsla|text)$/.test(name) && /^\s*(?:0x|\d)/.test(code.slice(m.index + 1, m.index + 40))) ||
          (/^(text_size|rounded|gap|p|px|py|pl|pr|pt|pb)$/.test(name) &&
            op === '.' &&
            /^\s*(?:(?:px|unit|rems?)\s*\(\s*)?\d/.test(code.slice(m.index + 1, m.index + 40))))
      ) {
        type = '样式命中'
      }
      if (type) {
        const pos = (pair === id ? receiver : last).index
        while (offset < pos) if (code[offset++] === '\n') line++
        const row = { file, line, type, control: id }
        rows.push({ ...row, ...classify(row, code, pos, m.index) })
      }
    }
    prev.unshift({ value: t, index: m.index })
    prev.length = Math.min(4, prev.length)
  }
  return rows
}

function addedViolations(rows, previous) {
  const seen = new Map()
  for (const r of previous) if (r.signature) seen.set(r.signature, (seen.get(r.signature) ?? 0) + 1)
  return rows.filter((r) => {
    if (!r.signature) return false
    const n = seen.get(r.signature) ?? 0
    if (!n) return true
    seen.set(r.signature, n - 1)
    return false
  })
}

function checkNew(rows, base) {
  const git = (...args) => execFileSync('git', args, { cwd: root, encoding: 'utf8' })
  const commit = git('rev-parse', '--verify', '--end-of-options', base + '^{commit}').trim()
  const files = new Set(git('ls-tree', '-r', '--name-only', '-z', commit, '--', 'apps/gpui/src').split('\0'))
  const violations = rows.filter((r) => r.level === '违规')
  const added = []
  for (const file of new Set(violations.map((r) => r.file))) {
    const path = 'apps/gpui/src/' + file
    const old = files.has(path) ? scan(file, git('show', commit + ':' + path)) : []
    added.push(
      ...addedViolations(
        violations.filter((r) => r.file === file),
        old
      )
    )
  }
  for (const r of added) printFinding(r)
  console.log('GPUI 新增违规 ' + added.length + '，基线 ' + commit.slice(0, 10))
  if (added.length) process.exitCode = 1
}

function printFinding(r) {
  console.log('apps/gpui/src/' + r.file + ':' + r.line, r.level, r.signature ?? r.control, r.reason)
}

function selfTest() {
  const rows = scan(
    'settings/page.rs',
    [
      'use component::Button as Btn;',
      'fn action_button() { p.action_button(1); Btn::new(2); }',
      '/* /* Toggle { */ Input::new() */ // Checkbox::new()',
      'let s=r##"Button::new() " Toggle {"##; let c=\'\u007b\';',
      '#[cfg(test)] mod tests { fn f(){ Button::new(1); } }',
      'ui::select::field(',
      ' &s,p).child(SelectionControl::new(3)); self.select();',
      'struct Toggle { } impl Toggle { } let x=Toggle { id:1 };',
      'div().text_size(px(12.)).bg(rgb(0x123456));',
      '#[gpui::test] fn other(){ Input::new(1); }',
      'form_input(&state);',
      'ui::embedded_input(&state);',
      'selection::radio_card(id);'
    ].join('\n')
  )
  assert.deepEqual(
    rows.map((x) => [x.line, x.control]),
    [
      [2, 'action_button'],
      [2, 'Button::new'],
      [6, 'select::field'],
      [7, 'SelectionControl::new'],
      [8, 'Toggle'],
      [9, 'text_size'],
      [9, 'rgb'],
      [11, 'form_input'],
      [12, 'embedded_input'],
      [13, 'selection::radio_card']
    ]
  )
  assert.equal(rows[6].level, '违规')
  assert.equal(rows[1].level, '复核')
  const fixture = 'b.bg( gpui_kit::rgb(0x123456).into() )'
  const inspect = (s) => scan('settings/page.rs', s)
  assert.deepEqual(
    inspect('b.gap(unit(8.)).rounded(unit(4.)).text_color(p.text)').map((r) => r.level),
    ['正常', '复核']
  )
  assert.equal(scan('ui/theme.rs', fixture)[0].level, '正常')
  assert.equal(inspect('b.bg(rgb(0xff & color))')[0].level, '复核')
  assert.equal(addedViolations(inspect('\n' + fixture), rows).length, 0)
  assert.equal(addedViolations(inspect(fixture + ';' + fixture), rows).length, 1)
  assert.equal(addedViolations(inspect(fixture.replace('123456', '112233')), rows).length, 1)
  assert.equal(inspect('b.border_color(\nrgba(0x111111ff))')[0].level, '违规')
  assert.equal(rows[1].type, '直接构造')
  assert.equal(rows[5].type, '样式命中')
  assert.equal(scan('ui/terminal/search.rs', 'p.icon_button(id)')[0].type, '公共调用')
  assert.equal(scan('ui/file_field.rs', 'Input::new(state)')[0].type, '公共层内部')
  assert.deepEqual(
    scan('session/files/toolbar.rs', 'FileField::path(); FileField::filter()').map((row) => row.type),
    ['公共调用', '公共调用']
  )
  assert.equal(scan('ui/select.rs', 'Select::new(state)')[0].type, '公共层内部')
}

function inventory() {
  const dir = join(root, 'apps/gpui/src')
  return readdirSync(dir, { recursive: true })
    .map((f) => f.replaceAll('\\', '/'))
    .sort()
    .filter(
      (f) => f.endsWith('.rs') && !/(^|\/)(tests?|regression|fixtures?|test_support)(\/|\.rs$)|_tests\.rs$/.test(f)
    )
    .flatMap((file) => scan(file, readFileSync(join(dir, file), 'utf8')))
}

const kinds = ['公共调用', '直接构造', '公共层内部', '样式命中']
function counts(rows) {
  return kinds.map((k) => rows.filter((r) => r.type === k).length)
}
async function markdown(rows) {
  const lines = [
    '# GPUI 控件清单',
    '',
    '从仓库根目录运行 `node apps/gpui/scripts/control-inventory.mjs --write` 更新本页，使用 `--check` 检查漂移，`--self-test` 自测。无参数输出逐项位置，`--json` 输出相对 apps/gpui/src 的文件、行号、分类和符号。',
    '',
    '运行 `node apps/gpui/scripts/control-inventory.mjs --audit` 查看分级和逐项原因。正常项含公共封装、主题定义及普通布局间距。基础构造器、显式字号、圆角和其他颜色列入人工复核。只有业务层直接给背景、文字、边框或前景属性传入 RGB/HSL 系列颜色字面量才判违规。重复造控件需要结合行为判断。',
    '',
    '运行 `node apps/gpui/scripts/control-inventory.mjs --check-new` 对比工作区和 HEAD，也可以在命令末尾指定基准提交。按文件、属性、颜色表达式和次数比较，忽略行号和空白变化。移到其他文件算新增。仅新增违规导致检查失败，更新清单不会重置基准。',
    '',
    '统计 Rust 源码中的静态调用点。公共调用统计业务代码对已登记封装的使用，直接构造统计基础控件构造器。ui.rs、ui/components/ 和公共文件输入、选择、分段、开关及确认控件实现单列为公共层内部。样式命中包含部分显式颜色、字号、间距和圆角字面量，需结合控件用途判断。',
    '',
    '扫描器跳过常见测试、注释与字符串，按词法识别常见导入别名。没有类型推断和宏展开，同名符号、间接封装、条件编译与动态生成的控件需要人工核实。次数不代表屏幕控件数量或合规率。',
    '',
    '## 按等级统计',
    '',
    ...['违规', '复核', '正常'].map(
      (level) => '- ' + level + ' ' + rows.filter((r) => r.level === level).length + ' 处'
    ),
    '',
    '## 按模块统计',
    '',
    '|模块|' + kinds.join('|') + '|',
    '|---|---:|---:|---:|---:|'
  ]
  const module = (r) => r.file.split('/')[0].replace(/\.rs$/, '')
  for (const name of [...new Set(rows.map(module))].sort())
    lines.push('|' + name + '|' + counts(rows.filter((r) => module(r) === name)).join('|') + '|')
  lines.push(
    '|总计|' + counts(rows).join('|') + '|',
    '',
    '## 按符号统计',
    '',
    '|符号|' + kinds.join('|') + '|',
    '|---|---:|---:|---:|---:|'
  )
  for (const name of [...new Set(rows.map((r) => r.control))].sort())
    lines.push('|`' + name + '`|' + counts(rows.filter((r) => r.control === name)).join('|') + '|')
  return format(lines.join('\n'), { parser: 'markdown', endOfLine: 'lf' })
}

const args = process.argv.slice(2)
const [mode, base = 'HEAD'] = args
if (
  args.length > (mode === '--check-new' ? 2 : 1) ||
  (mode && !['--check', '--write', '--self-test', '--json', '--audit', '--check-new'].includes(mode))
)
  throw Error('Use --audit, --check-new [base], --check, --write, --self-test or --json')
selfTest()
if (mode === '--self-test') console.log('GPUI inventory self-test passed')
else {
  const rows = inventory()
  if (!rows.length) throw Error('No GPUI controls found')
  if (mode === '--write') writeFileSync(report, await markdown(rows))
  else if (mode === '--check')
    assert.ok(
      readFileSync(report, 'utf8').replaceAll('\r\n', '\n') === (await markdown(rows)),
      'GPUI inventory changed. Run node apps/gpui/scripts/control-inventory.mjs --write'
    )
  else if (mode === '--audit') {
    for (const level of ['违规', '复核', '正常']) {
      const matches = rows.filter((r) => r.level === level)
      if (level !== '正常') for (const row of matches) printFinding(row)
      console.log(level, matches.length)
    }
  } else if (mode === '--check-new') checkNew(rows, base)
  else if (mode === '--json') console.log(JSON.stringify(rows))
  else for (const r of rows) console.log('apps/gpui/src/' + r.file + ':' + r.line, r.type, r.control)
}
