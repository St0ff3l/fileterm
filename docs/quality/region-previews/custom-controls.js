/* global document, location, Option */
// 区域、标题、截图、GPUI 局部、构造位置、可选的 Tauri 局部。裁剪范围为百分比 [左, 上, 宽, 高]。
const customControls = [
  [
    '终端与文件',
    '窗口菜单',
    'custom-terminal',
    [0, 0, 15, 5],
    [['Button', 'chrome/menubar.rs:218', '文件、视图和窗口']]
  ],
  ['终端与文件', '终端搜索', 'custom-search', [69, 8, 31, 8], [['Input', 'ui/terminal/search.rs:145', '终端查找框']]],
  [
    '终端与文件',
    '命令输入栏',
    'custom-terminal',
    [20, 68, 78, 5.5],
    [
      ['Textarea', 'session/dock/mod.rs:486', '多行命令'],
      ['Button', 'session/dock/mod.rs:406', '历史与选项'],
      ['Button', 'session/dock/mod.rs:392', '快捷操作'],
      ['Button', 'session/dock/mod.rs:568', '收起文件面板']
    ],
    [20, 68, 78, 6],
    'workspace-ready'
  ],
  [
    '终端与文件',
    '命令选项 · 发送范围',
    'custom-scope',
    [65, 48, 31, 28],
    [
      ['Button', 'session/dock/panels.rs:113', '当前会话'],
      ['Popover', 'session/dock/panels.rs:235', '会话选择浮层'],
      ['Button', 'session/dock/panels.rs:245', '范围选项']
    ]
  ],
  [
    '终端与文件',
    'SFTP 能力详情',
    'workspace-sftp',
    [58, 59, 27, 33],
    [['Popover', 'session/files/capabilities.rs:96', '远程文件协议浮层']],
    [58, 59, 27, 33]
  ],
  [
    '终端与文件',
    '任务状态栏',
    'custom-transfer',
    [81, 94, 19, 6],
    [['Button', 'session/transfer_strip.rs:223', '传输任务入口']]
  ],
  [
    '连接管理',
    '连接管理器 · 搜索',
    'connection-manager',
    [39, 0, 26, 7.5],
    [['Input', 'manager.rs:662', '连接搜索']],
    [39, 0, 26, 7.5]
  ],
  [
    '连接管理',
    '连接编辑器 · 分区',
    'custom-tags',
    [0, 5, 22, 28],
    [['Button', 'editor/view.rs:124', '左侧导航']],
    [0, 5, 22, 30],
    'connection-editor'
  ],
  [
    '连接管理',
    '连接编辑器 · 标签',
    'custom-tags',
    [24, 18, 74, 6],
    [
      ['Input', 'editor/tags.rs:151', '标签输入'],
      ['Button', 'editor/tags.rs:123', '移除标签']
    ]
  ],
  [
    '连接管理',
    '连接编辑器 · 低资源模式',
    'custom-tags',
    [24, 55, 59, 4],
    [
      ['Button', 'editor/fields.rs:584', '复选项'],
      ['Button', 'editor/view.rs:598', '低资源模式说明']
    ],
    [24, 20, 59, 4.5],
    'connection-editor'
  ],
  [
    '连接管理',
    '连接编辑器 · 自动重连',
    'custom-reconnect',
    [24, 6, 74, 27],
    [['Button', 'editor/preferences.rs:129', '重连策略']]
  ],
  [
    '编辑与 AI',
    '命令编辑器',
    'command-editor',
    [2, 37, 96, 53],
    [
      ['Textarea', 'commands/editor.rs:150', '命令内容'],
      ['Button', 'commands/editor.rs:307', '插入动态参数']
    ],
    [2, 37, 96, 53]
  ],
  [
    '编辑与 AI',
    '命令面板 · 选择会话',
    'workspace-send-scope',
    [75, 62, 25, 25],
    [['Popover', 'commands/center/targets.rs:194', '发送目标浮层']],
    [75, 60, 25, 25]
  ],
  [
    '编辑与 AI',
    '文件编辑器 · 正文',
    'file-editor',
    [0, 0, 65, 37],
    [['Editor', 'file_editor/view.rs:253', '代码编辑器与行号']],
    [0, 0, 65, 37]
  ],
  [
    '编辑与 AI',
    '文件编辑器 · 状态栏',
    'file-editor',
    [65, 93, 35, 7],
    [['Button', 'file_editor/controls.rs:356', '换行符、编码与语言']],
    [65, 93, 35, 7]
  ],
  [
    '编辑与 AI',
    '敏感输入 · JSON 凭据',
    'sensitive-input',
    [4, 56, 92, 30],
    [['Textarea', 'prompts.rs:332', '多行凭据']],
    [4, 56, 92, 30]
  ],
  [
    '编辑与 AI',
    'AI 对话历史',
    'copilot-history',
    [2, 16, 96, 8],
    [['Input', 'session/copilot/history.rs:316', '搜索本地对话']],
    [2, 16, 96, 8]
  ],
  [
    '编辑与 AI',
    'AI 对话输入栏',
    'ai-composer',
    [0, 75, 100, 22],
    [['Textarea', 'session/copilot/panel.rs:341', '消息草稿']],
    [0, 75, 100, 22],
    'copilot-chat'
  ],
  [
    '远程桌面',
    '分辨率与缩放',
    'custom-desktop-display',
    [28, 7, 25, 64],
    [['Popover', 'session/desktop/toolbar/resolution.rs:83', '显示设置浮层']]
  ],
  [
    '远程桌面',
    '发送文本',
    'custom-desktop-type-text',
    [28, 87, 44, 13],
    [['Input', 'session/desktop/text.rs:152', '远程文本输入']]
  ],
  [
    '远程桌面',
    '剪贴板',
    'custom-desktop-clipboard',
    [65, 7, 25, 30],
    [['Popover', 'session/desktop/toolbar/clipboard_menu.rs:206', '剪贴板浮层']]
  ],
  [
    '远程桌面',
    '音频',
    'custom-desktop-audio',
    [66, 7, 22, 19],
    [
      ['Popover', 'session/desktop/toolbar/volume.rs:94', '音频浮层'],
      ['Slider', 'session/desktop/toolbar/volume.rs:142', '音量滑块']
    ]
  ],
  [
    '远程桌面',
    '共享目录',
    'custom-desktop-shares',
    [54, 7, 31, 31],
    [['Popover', 'session/desktop/shares.rs:139', '文件夹共享浮层']]
  ],
  [
    '远程桌面',
    '性能统计',
    'custom-desktop-stats',
    [56, 7, 27, 37],
    [['Popover', 'session/desktop/stats.rs:156', '连接统计浮层']]
  ],
  [
    '远程桌面',
    '会话控制',
    'custom-desktop-settings',
    [67, 7, 25, 43],
    [['Popover', 'session/desktop/toolbar.rs:498', '工具栏设置浮层']]
  ],
  ['设置与安全', '主题颜色', 'custom-color', [21, 30, 78, 42], [['Input', 'settings/colors.rs:271', '十六进制色值']]],
  [
    '设置与安全',
    '工作模式',
    'custom-mode',
    [21, 14, 78, 43],
    [['Radio', 'settings/workspace.rs:156', '工作模式单选卡片']]
  ],
  [
    '设置与安全',
    'MCP / CLI · 授权策略',
    'custom-policy',
    [21, 23, 77, 12],
    [['Radio', 'settings/agent.rs:271', '审批策略单选卡片']],
    [24, 31, 74, 14],
    'settings-agent'
  ],
  [
    '设置与安全',
    '锁屏',
    'custom-lock',
    [33, 0, 34, 100],
    [['Input', 'lock_screen.rs:231', '解锁密码']],
    [0, 0, 100, 100]
  ]
]

const fileFields = [
  [
    '终端与文件',
    '文件路径 · 聚焦',
    'workspace-path-focus',
    [17, 77.5, 24, 4.5],
    [['FileField', 'session/files/toolbar.rs:370', '路径编辑框']],
    [17, 77.5, 24, 4.5]
  ],
  [
    '终端与文件',
    '文件筛选 · 聚焦',
    'workspace-filter-focus',
    [41, 81, 58.5, 4],
    [['FileField', 'session/files/toolbar.rs:502', '筛选和匹配模式']],
    [41, 81, 58.5, 4]
  ],
  [
    '终端与文件',
    '双栏传输 · 地址栏',
    'custom-transfer',
    [1, 14, 48.5, 9],
    [['FileField', 'session/files/transfer/view.rs:269', '传输路径']]
  ]
]
const query = new URLSearchParams(location.search)
const shared = query.get('shared') === 'files'
const scenes = shared ? fileFields : customControls
if (shared) {
  document.title = 'FileTerm · 文件区公共控件'
  document.querySelector('h1').textContent = '文件区公共控件'
  document.querySelector('.intro').textContent = 'FileField 共用路径和筛选框的边框、焦点和禁用样式。点击局部查看原图。'
  document.querySelector('#switch-gallery').textContent = 'GPUI 自定义控件'
}
const state = { client: 'gpui', theme: 'dark', shape: 'pill' }
const main = document.querySelector('main')
const area = document.querySelector('#area')
const kind = document.querySelector('#kind')
const search = document.querySelector('input')
search.value = query.get('q') ?? ''
const entries = scenes.flatMap((scene) => scene[4])
for (const group of new Set(scenes.map((scene) => scene[0]))) area.add(new Option(group, group))
for (const type of new Set(entries.map((row) => row[0]))) {
  const count = entries.filter((row) => row[0] === type).length
  kind.add(new Option(type + ' · ' + count, type))
}

function preview(client, id, [x, y, w, h], title) {
  const variant = state.theme + (state.shape === 'classic' ? '-classic' : '')
  const native = client === 'GPUI'
  const path =
    (id.startsWith('custom-') ? 'custom/' + (native ? 'gpui/' : 'tauri/') : native ? 'gpui/' : '') +
    variant +
    '/' +
    id +
    '.png'
  const figure = document.createElement('figure')
  figure.innerHTML =
    '<figcaption></figcaption><a class="stage" target="_blank" rel="noreferrer"><span class="crop"><img></span></a>'
  figure.querySelector('figcaption').textContent = client
  figure.querySelector('a').href = path
  const img = figure.querySelector('img')
  const crop = img.parentElement
  img.onerror = () => {
    crop.textContent = '无法载入 ' + path
  }
  img.alt = title + ' · ' + client + ' 原图'
  img.style.width = 10000 / w + '%'
  img.style.left = (-100 * x) / w + '%'
  img.style.top = (-100 * y) / h + '%'
  img.onload = () => {
    crop.style.aspectRatio = (img.naturalWidth * w) / (img.naturalHeight * h)
    crop.style.maxWidth = (img.naturalWidth * w) / 100 / (native ? 1.25 : 1) + 'px'
  }
  img.src = path
  return figure
}

function render() {
  const pairs = state.client === 'compare'
  document.body.classList.toggle('light-mode', state.theme === 'light')
  main.classList.toggle('pairs', pairs)
  document.querySelectorAll('nav a').forEach((link) => {
    const params = new URLSearchParams(state)
    if (link.id === 'switch-gallery' && !shared) params.set('shared', 'files')
    link.search = params
  })
  for (const key of Object.keys(state)) {
    document
      .querySelectorAll('button[data-' + key + ']')
      .forEach((b) => b.setAttribute('aria-pressed', String(b.dataset[key] === state[key])))
  }
  main.replaceChildren()
  const term = search.value.trim().toLowerCase()
  let count = 0
  for (const [group, title, id, rect, rows, tauri, reference = id] of scenes) {
    if ((pairs && !tauri) || (area.value && group !== area.value)) continue
    const matches = rows.filter(
      (row) =>
        (!kind.value || kind.value === row[0]) && [group, title, id, ...row].join(' ').toLowerCase().includes(term)
    )
    if (!matches.length) continue
    count += matches.length
    const card = document.createElement('article')
    card.className = 'preview-card'
    card.innerHTML = '<h2><span></span></h2>'
    card.querySelector('span').textContent = group
    card.querySelector('h2').append(title)
    if (pairs) card.append(preview('Tauri', reference, tauri, title))
    card.append(preview('GPUI', id, rect, title))
    const list = document.createElement('ul')
    for (const [type, position, name] of matches) {
      const row = document.createElement('li')
      row.innerHTML = '<code></code><a target="_blank" rel="noreferrer"></a>'
      row.querySelector('code').textContent = type
      const link = row.querySelector('a')
      link.before(name)
      link.textContent = position
      link.href = '../../../apps/gpui/src/' + position.replace(':', '#L')
      list.append(row)
    }
    card.append(list)
    main.append(card)
  }
  document.querySelector('#count').textContent =
    count + ' / ' + entries.length + ' 处 · ' + main.childElementCount + ' 组'
  if (!count) main.textContent = '没有匹配的控件，请调整筛选条件。'
}

for (const key of Object.keys(state)) {
  document.querySelectorAll('button[data-' + key + ']').forEach((button) => {
    if (query.get(key) === button.dataset[key]) state[key] = button.dataset[key]
    button.onclick = () => {
      state[key] = button.dataset[key]
      render()
    }
  })
}
for (const control of [area, kind, search]) control.addEventListener('input', render)
render()
