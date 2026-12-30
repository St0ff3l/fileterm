/* global document, location, Image */
const query = new URLSearchParams(location.search)
const state = {
  client: query.get('client') === 'gpui' ? 'gpui' : 'tauri',
  theme: query.get('theme') === 'light' ? 'light' : 'dark',
  shape: query.get('shape') === 'classic' ? 'classic' : 'pill'
}

const gaps = {
  'backup-password': '备份密码目前在会话安全页内设置',
  'sensitive-input': '缺少多项敏感输入弹窗',
  'sensitive-input-single': '缺少单项敏感输入弹窗',
  'sudo-password': '通用 sudo 密码提示未覆盖，容器提权另有专用窗口',
  'file-conflict': '文件复制可选择覆盖或跳过，逐文件冲突窗口未覆盖',
  'error-dialog': '当前使用错误通知，缺少独立详情弹窗'
}

const controls = document.querySelector('#native-controls')
const search = document.querySelector('#preview-search')
const cards = document.querySelectorAll('[data-preview-id]')
const samples = [
  ['proxy-profile', '文本输入、下拉框和操作按钮'],
  ['command-editor', '命令编辑器和参数按钮'],
  ['settings', '外观与主题'],
  ['settings-security', '会话安全'],
  ['settings-updates', '应用更新'],
  ['settings-sync', '配置同步'],
  ['settings-agent', 'MCP / CLI 和设置副标签'],
  ['connection-editor', '连接对象分段控件'],
  ['close-confirm-danger-hover', '危险操作悬停']
]

function updatePreview() {
  const native = state.client === 'gpui'
  const suffix = state.shape === 'classic' ? '-classic' : ''
  const folder = (native ? 'gpui/' : '') + state.theme + suffix + '/'
  const label = [
    native ? 'GPUI' : 'Tauri',
    state.theme === 'dark' ? '深色' : '浅色',
    suffix ? '经典小圆角' : '胶囊圆角'
  ].join(' · ')
  const url = new URLSearchParams(state)
  document.documentElement.dataset.theme = state.theme
  document.documentElement.dataset.buttonShape = state.shape
  document.body.classList.toggle('light-mode', state.theme === 'light')
  document.querySelector('[data-other]').search = url
  for (const key of Object.keys(state)) {
    document.querySelectorAll('[data-' + key + '-option]').forEach((button) => {
      button.setAttribute('aria-pressed', String(button.dataset[key + 'Option'] === state[key]))
    })
  }
  if (controls) {
    document.querySelectorAll('main > section').forEach((section) => {
      section.hidden = native
    })
    controls.hidden = !native
    controls.replaceChildren()
    if (!native) return
    const note = document.createElement('p')
    note.className = 'description'
    note.textContent = '以下为 GPUI 原生窗口截图。点击图片查看原图，切回 Tauri 可操作原版示例。'
    controls.append(note)
    for (const [id, title] of samples) {
      const section = document.createElement('section')
      section.className = 'preview-section'
      const heading = document.createElement('h2')
      heading.textContent = title
      const link = document.createElement('a')
      link.href = folder + id + '.png'
      link.target = '_blank'
      link.rel = 'noreferrer'
      const image = new Image()
      image.loading = 'lazy'
      image.src = link.href
      image.alt = title + ' · ' + label
      link.append(image)
      section.append(heading, link)
      controls.append(section)
    }
    return
  }
  let count = 0
  const term = search.value.trim().toLowerCase()
  for (const card of cards) {
    const id = card.dataset.previewId
    const title = card.querySelector('h2').textContent
    const link = card.querySelector('a')
    const meta = card.querySelector('.preview-meta')
    const gap = native && gaps[id]
    card.hidden = !(id + ' ' + title + (gap ? ' 未覆盖 ' + gap : '')).toLowerCase().includes(term)
    link.hidden = Boolean(gap)
    meta.textContent = gap ? 'GPUI 未覆盖 · ' + gap : label
    if (gap) {
      link.removeAttribute('href')
      link.querySelector('img').removeAttribute('src')
      continue
    }
    if (!card.hidden) count++
    const gallery = native && id === 'form-control-radius'
    const path = folder + (gallery ? samples[0][0] : id) + '.png'
    link.href = gallery ? 'form-control-radius.html?' + url : path
    if (gallery) meta.textContent += ' · 点击查看整组控件'
    const image = link.querySelector('img')
    if (image.getAttribute('src') !== path) image.src = path
    image.alt = title + ' · ' + label
  }
  const total = [...cards].filter((card) => !card.hidden).length
  document.querySelector('#preview-status').textContent = label + ' · ' + count + '/' + total + ' 组有预览'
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
