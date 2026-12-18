const tauriInvoke = window.__TAURI__?.core?.invoke
const query = new URLSearchParams(window.location.search)
const stayOnLauncher = query.get('qd') === 'launcher'

const elements = {
  headline: document.querySelector('#headline'),
  message: document.querySelector('#message'),
  startBtn: document.querySelector('#startBtn'),
  stopBtn: document.querySelector('#stopBtn'),
  restartBtn: document.querySelector('#restartBtn'),
  logsBtn: document.querySelector('#logsBtn'),
  desktopTitlebar: document.querySelector('#desktopTitlebar'),
  switchMenuBtn: document.querySelector('#switchMenuBtn'),
  applyBtn: document.querySelector('#applyBtn'),
  contextMenu: document.querySelector('#switchContextMenu'),
  notice: document.querySelector('#launcherNotice'),
  noticeTitle: document.querySelector('#noticeTitle'),
  noticeText: document.querySelector('#noticeText'),
  noticeOkBtn: document.querySelector('#noticeOkBtn'),
  errorBox: document.querySelector('#errorBox'),
  signalCard: document.querySelector('.signal-card'),
  signalGlyph: document.querySelector('#signalGlyph'),
  signalLabel: document.querySelector('#signalLabel'),
  projectPath: document.querySelector('#projectPath'),
  updatedAt: document.querySelector('#updatedAt')
}

let latestStatus = null
let navigating = false
let pollInFlight = false

const operationLabels = {
  idle: '服务已停止',
  starting_docker: '正在启动 Docker Desktop',
  starting_services: '正在启动 QuantDinger',
  waiting_ready: '等待容器与 Web 服务就绪',
  restarting: '正在重启 QuantDinger',
  stopping: '正在安全停止服务',
  error: '操作未完成'
}

function sendDesktopMessage(action, extra) {
  try {
    const webview = window.chrome && window.chrome.webview
    if (!webview || typeof webview.postMessage !== 'function') return false
    webview.postMessage(JSON.stringify({ __qdDesktop: 1, action, ...(extra || {}) }))
    return true
  } catch (_) {
    return false
  }
}

function setError(message) {
  if (!message) {
    elements.errorBox.hidden = true
    elements.errorBox.textContent = ''
    return
  }
  elements.errorBox.hidden = false
  elements.errorBox.textContent = message
}

function showNotice(title, message) {
  elements.noticeTitle.textContent = title
  elements.noticeText.textContent = message
  elements.notice.hidden = false
  elements.noticeOkBtn.focus()
}

function closeNotice() {
  elements.notice.hidden = true
}

function setCard(key, kind, pill, detail) {
  const card = document.querySelector(`[data-key="${key}"]`)
  if (!card) return
  card.classList.remove('is-good', 'is-warn', 'is-bad')
  if (kind) card.classList.add(`is-${kind}`)
  card.querySelector('[data-role="pill"]').textContent = pill
  card.querySelector('[data-role="detail"]').textContent = detail
}

function setBusy(busy) {
  elements.startBtn.disabled = busy || !latestStatus || latestStatus.ready
  elements.stopBtn.disabled = busy || !latestStatus || !latestStatus.dockerRunning
  elements.restartBtn.disabled = busy || !latestStatus || !latestStatus.dockerRunning
  elements.logsBtn.disabled = false
}

function enterQuantDinger(status) {
  if (navigating) return
  navigating = true
  elements.message.textContent = 'Web 与 API 健康，正在加载原有 QuantDinger 界面…'
  elements.applyBtn.disabled = true
  window.location.assign(status.webUrl || 'http://127.0.0.1:8888')
}

function render(status) {
  latestStatus = status
  const busy = Boolean(status.busy)
  const hasError = status.operation === 'error'

  elements.headline.textContent = status.ready
    ? 'QuantDinger 已就绪'
    : operationLabels[status.operation] || '正在检查本地服务'
  elements.message.textContent = status.ready && stayOnLauncher && !busy
    ? '服务已就绪，点击标题栏“应用”进入 QuantDinger。'
    : (status.message || '读取 Docker Desktop 与 QuantDinger 的实际运行状态…')
  elements.projectPath.textContent = status.projectDir || 'D:\\Project\\QuantDinger'
  elements.updatedAt.textContent = status.updatedAt
    ? `检查于 ${new Date(status.updatedAt).toLocaleTimeString('zh-CN', { hour12: false })}`
    : '尚未更新'

  elements.signalCard.classList.remove('is-ready', 'is-busy', 'is-error')
  if (hasError) {
    elements.signalCard.classList.add('is-error')
    elements.signalGlyph.textContent = '!'
    elements.signalLabel.textContent = '需要处理'
  } else if (busy) {
    elements.signalCard.classList.add('is-busy')
    elements.signalGlyph.textContent = '···'
    elements.signalLabel.textContent = '正在准备本地环境'
  } else if (status.ready) {
    elements.signalCard.classList.add('is-ready')
    elements.signalGlyph.textContent = '✓'
    elements.signalLabel.textContent = stayOnLauncher ? '服务已就绪' : '正在进入 QuantDinger'
  } else {
    elements.signalGlyph.textContent = 'QD'
    elements.signalLabel.textContent = '本地服务待启动'
  }

  setCard(
    'docker',
    status.dockerRunning ? 'good' : 'warn',
    status.dockerRunning ? '运行中' : '未运行',
    status.dockerRunning ? 'Docker Desktop 已就绪' : '点击“启动服务”可自动启动'
  )
  setCard(
    'engine',
    status.engineRunning ? 'good' : 'warn',
    status.engineRunning ? '运行中' : '等待',
    status.engineVersion ? `Engine ${status.engineVersion}` : '将轮询到 Docker 引擎可用'
  )
  setCard(
    'compose',
    status.composeReady ? 'good' : 'warn',
    status.composeReady ? '健康' : status.runningServices > 0 ? '启动中' : '未运行',
    `${status.healthyServices} / ${status.expectedServices} 个常驻服务健康`
  )
  setCard(
    'web',
    status.ready ? 'good' : status.apiHealthy || status.webHealthy ? 'warn' : 'warn',
    status.ready ? '可访问' : '等待',
    `Web ${status.webHealthy ? '正常' : '未就绪'} · API ${status.apiHealthy ? '正常' : '未就绪'}`
  )

  setBusy(busy)
  if (hasError && status.lastError) setError(status.lastError)
  else if (!busy) setError('')

  if (status.ready && !busy && !stayOnLauncher && !navigating) {
    enterQuantDinger(status)
  }
}

async function poll() {
  if (!tauriInvoke || pollInFlight) return
  pollInFlight = true
  try {
    const status = await tauriInvoke('get_status')
    render(status)
  } catch (error) {
    setError(`无法读取桌面服务状态：${String(error)}`)
  } finally {
    pollInFlight = false
  }
}

async function runOperation(command, button) {
  if (!tauriInvoke) return
  setError('')
  button.disabled = true
  try {
    const status = await tauriInvoke(command)
    render(status)
  } catch (error) {
    setError(String(error))
    await poll()
  }
}

function openSwitchMenu() {
  const rect = elements.switchMenuBtn.getBoundingClientRect()
  elements.contextMenu.style.left = `${Math.max(8, Math.round(rect.left))}px`
  elements.contextMenu.style.top = `${Math.round(rect.bottom + 5)}px`
  elements.contextMenu.hidden = false
}

function closeSwitchMenu() {
  elements.contextMenu.hidden = true
}

async function applyToQuantDinger() {
  closeSwitchMenu()
  let status = latestStatus
  // A ready status is already refreshed every second. Navigate immediately so
  // clicking “应用” has no command round-trip or extra loading frame.
  if (status?.ready && !status.busy) {
    enterQuantDinger(status)
    return
  }
  elements.applyBtn.disabled = true
  if (tauriInvoke) {
    try {
      status = await tauriInvoke('get_status')
      latestStatus = status
    } catch (error) {
      elements.applyBtn.disabled = false
      showNotice('暂时无法确认状态', `请稍后重试：${String(error)}`)
      return
    }
  }
  elements.applyBtn.disabled = false
  if (status?.ready) {
    enterQuantDinger(status)
    return
  }
  if (status?.busy) {
    showNotice('服务正在启动', '请等待服务启动完成，然后再次点击“应用”。')
    return
  }
  showNotice('请先启动服务', 'QuantDinger 尚未运行，请先点击“启动服务”。')
}

elements.startBtn.addEventListener('click', () => runOperation('start_services', elements.startBtn))
elements.stopBtn.addEventListener('click', () => runOperation('stop_services', elements.stopBtn))
elements.restartBtn.addEventListener('click', () => runOperation('restart_services', elements.restartBtn))
elements.logsBtn.addEventListener('click', async () => {
  if (!tauriInvoke) return
  try {
    await tauriInvoke('open_logs_folder')
  } catch (error) {
    setError(`无法打开日志目录：${String(error)}`)
  }
})

elements.desktopTitlebar.addEventListener('mousedown', event => {
  if (event.button === 0 && !event.target.closest('button')) {
    sendDesktopMessage('drag')
  }
})
elements.desktopTitlebar.addEventListener('dblclick', event => {
  if (!event.target.closest('button')) sendDesktopMessage('maximize')
})
document.querySelectorAll('[data-window-action]').forEach(button => {
  button.addEventListener('click', () => sendDesktopMessage(button.dataset.windowAction))
})
elements.switchMenuBtn.addEventListener('click', () => closeSwitchMenu())
elements.switchMenuBtn.addEventListener('contextmenu', event => {
  event.preventDefault()
  event.stopPropagation()
  openSwitchMenu()
})
elements.applyBtn.addEventListener('click', applyToQuantDinger)
elements.contextMenu.addEventListener('click', event => {
  const action = event.target.closest('button')?.dataset.action
  if (!action) return
  closeSwitchMenu()
  sendDesktopMessage(action)
})
elements.noticeOkBtn.addEventListener('click', closeNotice)
elements.notice.addEventListener('click', event => {
  if (event.target === elements.notice) closeNotice()
})
document.addEventListener('pointerdown', event => {
  if (!elements.contextMenu.hidden
    && !elements.contextMenu.contains(event.target)
    && !elements.switchMenuBtn.contains(event.target)) {
    closeSwitchMenu()
  }
}, true)
document.addEventListener('keydown', event => {
  if (event.key === 'Escape') {
    closeSwitchMenu()
    closeNotice()
  }
})
window.addEventListener('blur', closeSwitchMenu)
window.addEventListener('resize', closeSwitchMenu)
window.addEventListener('scroll', closeSwitchMenu, true)

// The launcher is always light and asks the native title bar to use the same theme.
sendDesktopMessage('theme', { theme: 'light' })

if (!tauriInvoke) {
  elements.headline.textContent = '桌面桥接未就绪'
  setError('请通过安装后的 QuantDinger 桌面应用运行；开发模式下请先执行 Tauri 构建。')
} else {
  poll()
  window.setInterval(poll, 1000)
}
