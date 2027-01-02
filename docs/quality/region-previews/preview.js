/* global document, location, Image */
const query = new URLSearchParams(location.search)
const state = {
  client: ['gpui', 'compare'].includes(query.get('client')) ? query.get('client') : 'tauri',
  theme: query.get('theme') === 'light' ? 'light' : 'dark',
  shape: query.get('shape') === 'classic' ? 'classic' : 'pill'
}

const controls = document.querySelector('#radius-examples')
const search = document.querySelector('#preview-search')
if (search) search.value = query.get('q') ?? ''
const cards = document.querySelectorAll('[data-preview-id]')
const samples = [
  ['proxy-profile', '文本输入、下拉框和操作按钮'],
  ['command-editor', '命令编辑器和参数按钮'],
  ['settings', '外观与主题'],
  ['settings-security', '会话安全'],
  ['settings-updates', '应用更新'],
  ['settings-update-route-remove', '更新线路 · 移除确认'],
  ['settings-sync', '配置同步'],
  ['settings-agent', 'MCP / CLI 和设置副标签'],
  ['connection-editor', '连接对象分段控件'],
  ['profile-jump-route', '跳板机 · 重排路径'],
  ['profile-jump-full', '跳板机 · 无剩余候选'],
  ['profile-interface-import', 'SSH · 导入 Windows 网卡绑定'],
  ['close-confirm-danger-hover', '危险操作悬停']
]

// Crop coordinates use the Tauri logical viewport, shared by the 125% GPUI captures.
const radiusGroups = [
  ['表单与设置控件', samples],
  [
    '远程桌面与隧道提示 · 4px',
    [
      ['desktop-rdp-status-refused', '远程桌面 · 拒绝连接'],
      ['desktop-rdp-status-disconnected', '远程桌面 · 已断开'],
      ['desktop-rdp-status-certificate', '远程桌面 · 证书错误'],
      ['desktop-rdp-status-display', '远程桌面 · 显示错误'],
      ['tunnel-profile', '隧道配置 · 转发与独立运行说明']
    ]
  ],
  [
    '搜索与工具栏',
    [
      ['manage-command-search', '命令管理器 · 搜索'],
      ['manage-connection-search', '连接管理器 · 搜索'],
      ['workspace-filter-focus', '文件过滤 · 聚焦'],
      ['workspace-find-empty', '终端查找 · 空值'],
      ['workspace-find-hit', '终端查找 · 匹配'],
      ['workspace-find-miss', '终端查找 · 无匹配'],
      ['workspace-find-regex', '终端查找 · 正则']
    ]
  ],
  [
    '数字、密码与备注',
    [
      ['workspace-file-mode', '文件面板 · 模式选择'],
      ['file-permissions', '文件权限 · 数字输入'],
      ['profile-ssh', 'SSH · 端口'],
      ['auth-serial-manual', '串口 · 手动设置'],
      ['auth-serial-pacing', '串口 · 发送间隔'],
      ['session-command-param-empty', '命令参数 · 空值'],
      ['session-command-param-focus', '命令参数 · 聚焦'],
      ['session-command-param-clear', '命令参数 · 清空'],
      ['session-command-param-many', '命令参数 · 多字段'],
      ['connection-network', '连接配置 · 网络选项'],
      ['security-lock-focused', '会话锁定 · 密码聚焦'],
      ['auth-ssh-reveal', 'SSH · 显示密码'],
      ['auth-ssh-clear', 'SSH · 标记清除'],
      ['auth-ssh-undo', 'SSH · 撤销清除'],
      ['auth-ssh-keynote', 'SSH · 私钥备注']
    ]
  ],
  [
    '提示与反馈',
    [
      ['settings-security-actions', '远程备份密码 · 使用说明'],
      ['home-keys-duplicate', '密钥管理器 · 重复导入'],
      ['settings-agent-full', 'MCP / CLI · 完全访问警告'],
      ['security-lock-invalid', '会话锁定 · 密码错误'],
      ['profile-alias-auth', 'SSH 配置 · 多行认证说明'],
      ['profile-ftp-auth', 'FTP · 协议说明'],
      ['auth-ssh-legacy', '私钥路径 · 带操作按钮'],
      ['home-proxy-failed', '代理与隧道 · 运行失败'],
      ['auth-vnc-proxy', '网络与代理 · 信息提示条 · 4px', [860, 205, 54, 638, 58]],
      ['file-editor-failure', '文件编辑器 · 保存失败 · 4px', [1200, 0, 44, 1200, 66]],
      ['ssh-login-missing-password', 'SSH 登录 · 密码必填 · 4px', [704, 45, 600, 614, 70]]
    ]
  ],
  [
    '连接与传输反馈',
    [
      ['connection-test-error', '连接测试 · 错误气泡 · 8px'],
      ['connection-saved', '连接配置 · 保存成功'],
      ['ssh-login-duplicate', '私钥导入 · 重复文件提示 · 4px'],
      ['home-proxy-saved', '代理分配 · 保存成功'],
      ['settings-ai-testing', 'AI 服务 · 测试中'],
      ['version-svn-cli-failed', 'SVN · 安装失败与重试'],
      ['tasks-warning', '传输任务 · 警告']
    ]
  ],
  [
    '弹窗与二级确认',
    [
      ['manage-connection-failure', '连接管理器 · 删除失败'],
      ['manage-command-failure', '命令管理器 · 删除失败'],
      ['file-editor-discard', '放弃未保存的更改 · 取消按钮焦点环'],
      ['ssh-login-only', 'SSH 登录 · 密码输入'],
      ['ssh-login-import-error', '私钥导入子窗 · 错误提示'],
      ['session-tunnel-delete-failure', '隧道删除 · 确认失败'],
      ['file-conflict', '文件冲突']
    ]
  ],
  [
    '菜单与浮层',
    [
      ['workspace-file-menu', '文件右键菜单'],
      ['home-keys-menu', '密钥右键菜单'],
      ['settings-file-icons-open', '文件图标下拉菜单'],
      ['workspace-process-tip', '进程悬停详情']
    ]
  ],
  [
    '状态标记与交互',
    [
      ['file-editor-dirty', '文件编辑器 · 未保存标记'],
      ['manage-connection-hover', '连接列表 · 行悬停'],
      ['home-approval-checked', '操作审批 · 勾选'],
      ['ssh-login-busy', 'SSH 登录 · 禁用与加载'],
      ['version-git-conflict', 'Git · 冲突状态']
    ]
  ]
]

function updateRadiusExamples(url) {
  radiusGroups.forEach(([group, entries], index) => {
    let details = controls.querySelectorAll('details')[index]
    if (!details) {
      details = document.createElement('details')
      const summary = document.createElement('summary')
      summary.textContent = group + ' · ' + entries.length
      details.append(summary)
      controls.append(details)
    }
    entries.forEach(([id, title, crop], i) => {
      let article = details.querySelectorAll('article')[i]
      if (!article) {
        article = document.createElement('article')
        const heading = document.createElement('h2')
        heading.textContent = title
        article.append(heading)
        if (crop) {
          const [source, x, y, width, height] = crop
          article.className = 'detail'
          article.style.setProperty('--crop', width + ' / ' + height)
          article.style.setProperty('--zoom', (source / width) * 100 + '%')
          article.style.setProperty('--x', (-x / width) * 100 + '%')
          article.style.setProperty('--y', (-y / height) * 100 + '%')
        }
        details.append(article)
      }
      showImages(article, id, title, url)
      if (crop) {
        article.querySelectorAll('a > img').forEach((img) => {
          const frame = document.createElement('span')
          img.replaceWith(frame)
          frame.append(img)
        })
      }
    })
  })
}

// The Tauri captures are at 100%, the GPUI captures at 125%.
function fitPair(container) {
  const images = [...container.querySelectorAll('a img')]
  if (images.length !== 2 || images.some((img) => !img.complete || !img.naturalWidth)) return
  const width = Math.max(images[0].naturalWidth, images[1].naturalWidth / 1.25)
  const height = Math.max(images[0].naturalHeight, images[1].naturalHeight / 1.25)
  images.forEach((img, i) => {
    const logicalWidth = img.naturalWidth / (i ? 1.25 : 1)
    img.style.setProperty('--pair-width', (logicalWidth / width) * 100 + '%')
    img.style.setProperty('--pair-ratio', logicalWidth / height)
  })
}

function showImages(container, id, title, url) {
  const compare = state.client === 'compare'
  const gallery = id === 'form-control-radius'
  const links = container.querySelectorAll('a')
  if (!compare) links[1]?.remove()
  const clients = compare ? ['tauri', 'gpui'] : [state.client]
  clients.forEach((client, index) => {
    const native = client === 'gpui'
    const link = links[index] ?? document.createElement('a')
    if (!links[index]) {
      link.className = 'preview-image-link'
      link.target = '_blank'
      link.rel = 'noreferrer'
      link.append(new Image())
      container.querySelector(index ? 'a' : 'h2').after(link)
    }
    link.dataset.client = native ? 'GPUI' : 'Tauri'
    const img = link.querySelector('img')
    const folder = (native ? 'gpui/' : '') + state.theme + (state.shape === 'classic' ? '-classic/' : '/')
    // Compare the same sidebar width and model selection as the native composer.
    const scene = compare && !native && id === 'ai-composer' ? 'copilot-chat' : id
    const path = folder + (gallery && (native || compare) ? samples[0][0] : scene) + '.png'
    link.href = gallery && (native || compare) ? 'form-control-radius.html?' + url : path
    img.loading = 'lazy'
    img.onload = compare ? () => fitPair(container) : null
    if (img.getAttribute('src') !== path) img.src = path
    img.alt = title + ' · ' + link.dataset.client
  })
  if (compare) fitPair(container)
}

function updatePreview() {
  const compare = state.client === 'compare'
  document.body.classList.toggle('comparing', compare)
  const label = [
    compare ? '左右对比' : state.client === 'gpui' ? 'GPUI' : 'Tauri',
    state.theme === 'dark' ? '深色' : '浅色',
    state.shape === 'classic' ? '经典小圆角' : '胶囊圆角'
  ].join(' · ')
  const url = new URLSearchParams(state)
  document.documentElement.dataset.theme = state.theme
  document.documentElement.dataset.buttonShape = state.shape
  document.body.classList.toggle('light-mode', state.theme === 'light')
  document.querySelectorAll('[data-other]').forEach((link) => {
    link.search = url
  })
  for (const key of Object.keys(state)) {
    document.querySelectorAll('[data-' + key + '-option]').forEach((button) => {
      button.setAttribute('aria-pressed', String(button.dataset[key + 'Option'] === state[key]))
    })
  }
  if (controls) return updateRadiusExamples(url)
  let count = 0
  const term = search.value.trim().toLowerCase()
  for (const card of cards) {
    const id = card.dataset.previewId
    const title = card.querySelector('h2').textContent
    card.hidden = !(id + ' ' + title).toLowerCase().includes(term)
    showImages(card, id, title, url)
    let description = label
    if (id === 'form-control-radius' && state.client !== 'tauri') description += ' · 以代理表单为例，点击查看整组控件'
    if (id === 'workspace-connecting' && state.client !== 'gpui')
      description += ' · Tauri 使用工作区刷新状态保持加载遮罩'
    card.querySelector('.preview-meta').textContent = description
    if (!card.hidden) count++
  }
  document.querySelector('#preview-status').textContent = label + ' · ' + count + '/' + cards.length + ' 组'
}

for (const key of Object.keys(state)) {
  document.querySelectorAll('[data-' + key + '-option]').forEach((button) => {
    button.addEventListener('click', () => {
      state[key] = button.dataset[key + 'Option']
      updatePreview()
    })
  })
}
search?.addEventListener('input', updatePreview)
updatePreview()
