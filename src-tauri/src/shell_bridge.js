(() => {
  'use strict'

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

  function isQuantDingerRemote() {
    return (location.protocol === 'http:' || location.protocol === 'https:')
      && (location.hostname === '127.0.0.1' || location.hostname === 'localhost')
      && location.port === '8888'
  }

  if (isQuantDingerRemote()) installRemoteShell()

  function installRemoteShell() {
    const STYLE_ID = 'qd-desktop-shell-style'
    const TITLEBAR_ID = 'qd-desktop-titlebar'
    const MENU_ID = 'qd-desktop-shell-menu'
    const RUN_DELETE_LAYER_ID = 'qd-run-delete-layer'
    const RUN_DELETE_DIALOG_ID = 'qd-run-delete-dialog'
    const RUN_DELETE_TOAST_ID = 'qd-run-delete-toast'
    const THEME_CACHE_KEY = '__qd_shell_theme_cache'
    let lastTheme = ''
    let observedWrapper = null
    let observedBody = false
    const multiTabSyncStates = new WeakMap()
    const runDeleteButtons = new Map()
    const observedRunDrawers = new WeakSet()
    let pendingRunDeleteId = null
    let runDeleteSyncTimer = 0
    let runDeleteRequestTimer = 0
    let runDeleteToastTimer = 0

    try {
      const cached = localStorage.getItem(THEME_CACHE_KEY)
      if (cached === 'dark' || cached === 'light') {
        lastTheme = cached
        document.documentElement.dataset.qdShellTheme = cached
      }
    } catch (_) {}

    function injectStyle() {
      if (document.getElementById(STYLE_ID)) return
      const style = document.createElement('style')
      style.id = STYLE_ID
      style.textContent = `
        :root {
          --qd-titlebar-bg: #f7f7f5;
          --qd-titlebar-fg: #283448;
          --qd-titlebar-muted: #354254;
          --qd-titlebar-hover: #e9ecef;
          --qd-titlebar-border: rgba(34,48,73,.09);
          --qd-shell-menu-bg: #ffffff;
          --qd-shell-menu-fg: #1f2937;
          --qd-shell-menu-border: #d9dee7;
          --qd-shell-menu-hover: #f1f5f9;
          --qd-shell-menu-shadow: 0 14px 38px rgba(21,33,55,.18);
        }
        html[data-qd-shell-theme="dark"] {
          --qd-titlebar-bg: #181a1f;
          --qd-titlebar-fg: #f1f5f9;
          --qd-titlebar-muted: #c9d2df;
          --qd-titlebar-hover: #2b3039;
          --qd-titlebar-border: rgba(255,255,255,.07);
          --qd-shell-menu-bg: #202630;
          --qd-shell-menu-fg: #f1f5f9;
          --qd-shell-menu-border: #3b4658;
          --qd-shell-menu-hover: #303a4b;
          --qd-shell-menu-shadow: 0 14px 38px rgba(0,0,0,.42);
        }
        html[data-qd-shell-theme="dark"],
        html[data-qd-shell-theme="dark"] body {
          background: #111418 !important;
        }
        #${TITLEBAR_ID} {
          position: fixed;
          inset: 0 0 auto 0;
          z-index: 2147483647;
          display: flex;
          align-items: center;
          width: 100%;
          height: 32px;
          color: var(--qd-titlebar-fg);
          font-family: "Segoe UI Variable", "Microsoft YaHei UI", "Segoe UI", sans-serif;
          font-size: 13px;
          line-height: 1;
          background: var(--qd-titlebar-bg);
          border-bottom: 1px solid var(--qd-titlebar-border);
          box-sizing: border-box;
          user-select: none;
        }
        #${TITLEBAR_ID} .qd-titlebar-brand {
          display: flex;
          flex: 0 0 auto;
          gap: 7px;
          align-items: center;
          height: 100%;
          padding-left: 10px;
          white-space: nowrap;
        }
        #${TITLEBAR_ID} .qd-titlebar-icon {
          display: block;
          width: 18px;
          height: 18px;
          border-radius: 4px;
        }
        #${TITLEBAR_ID} .qd-titlebar-menus {
          display: flex;
          flex: 0 0 auto;
          gap: 2px;
          align-items: center;
          height: 100%;
          margin-left: 22px;
        }
        #${TITLEBAR_ID} .qd-titlebar-menu-button {
          height: 28px;
          padding: 0 10px;
          color: var(--qd-titlebar-muted);
          font: 500 13px/1 "Segoe UI Variable", "Microsoft YaHei UI", "Segoe UI", sans-serif;
          cursor: pointer;
          border: 0;
          border-radius: 6px;
          background: transparent;
          transition: background .14s ease, color .14s ease;
          white-space: nowrap;
        }
        #${TITLEBAR_ID} .qd-titlebar-menu-button:hover,
        #${TITLEBAR_ID} .qd-titlebar-menu-button:focus-visible {
          color: var(--qd-titlebar-fg);
          background: var(--qd-titlebar-hover);
          outline: none;
        }
        #${TITLEBAR_ID} .qd-titlebar-spacer {
          flex: 1 1 auto;
          height: 100%;
        }
        #${TITLEBAR_ID} .qd-titlebar-controls {
          display: flex;
          flex: 0 0 auto;
          align-self: stretch;
        }
        #${TITLEBAR_ID} .qd-titlebar-control {
          display: grid;
          place-items: center;
          width: 46px;
          height: 32px;
          padding: 0;
          color: var(--qd-titlebar-fg);
          cursor: default;
          border: 0;
          background: transparent;
          transition: background .12s ease, color .12s ease;
        }
        #${TITLEBAR_ID} .qd-titlebar-control svg {
          display: block;
          width: 14px;
          height: 14px;
          overflow: visible;
          fill: none;
          stroke: currentColor;
          stroke-width: 1.15;
          stroke-linecap: round;
          stroke-linejoin: round;
        }
        #${TITLEBAR_ID} .qd-titlebar-control:hover {
          background: var(--qd-titlebar-hover);
        }
        #${TITLEBAR_ID} .qd-titlebar-control.qd-titlebar-close:hover {
          color: #ffffff;
          background: #d3364a;
        }
        #${TITLEBAR_ID} .qd-titlebar-control:focus-visible {
          outline: 2px solid #347bf1;
          outline-offset: -2px;
        }
        html,
        body {
          width: 100% !important;
          height: 100% !important;
          max-height: 100% !important;
          overflow: hidden !important;
          overscroll-behavior: none !important;
        }
        body {
          box-sizing: border-box !important;
          min-height: 100% !important;
        }
        #app {
          width: 100% !important;
          height: 100% !important;
          overflow: hidden !important;
        }
        /* Keep scrolling functional while removing the outer page scrollbar
           gutter from the QuantDinger layout in both light and dark themes. */
        html,
        body,
        .basic-layout-wrapper,
        .basic-layout-wrapper > .ant-layout,
        .basic-layout-wrapper .ant-pro-basicLayout,
        .basic-layout-wrapper .ant-layout-content,
        .basic-layout-wrapper .ant-pro-basicLayout-content,
        .basic-layout-wrapper .basic-route-view-shell {
          scrollbar-width: none !important;
          -ms-overflow-style: none !important;
        }
        html::-webkit-scrollbar,
        body::-webkit-scrollbar,
        #app::-webkit-scrollbar,
        .basic-layout-wrapper::-webkit-scrollbar,
        .basic-layout-wrapper > .ant-layout::-webkit-scrollbar,
        .basic-layout-wrapper .ant-pro-basicLayout::-webkit-scrollbar,
        .basic-layout-wrapper .ant-layout-content::-webkit-scrollbar,
        .basic-layout-wrapper .ant-pro-basicLayout-content::-webkit-scrollbar,
        .basic-layout-wrapper .basic-route-view-shell::-webkit-scrollbar {
          display: none !important;
          width: 0 !important;
          height: 0 !important;
        }
        .basic-layout-wrapper {
          height: calc(100vh - 32px) !important;
          min-height: 0 !important;
          transform: translateY(32px) !important;
          transform-origin: top left !important;
        }
        .basic-layout-wrapper > .ant-layout {
          height: calc(100vh - 32px) !important;
          min-height: 0 !important;
        }
        .basic-layout-wrapper .ant-pro-sider-menu-sider .ant-menu-item-selected {
          box-shadow: none !important;
        }
        /* Ant Design portals are attached to <body>, outside the translated
           QuantDinger layout. Keep them below the native desktop titlebar. */
        .ant-drawer {
          top: 32px !important;
          bottom: auto !important;
          height: calc(100vh - 32px) !important;
        }
        .ant-message {
          top: 48px !important;
        }
        /* The strategy editor's right border only duplicates the page edge
           and reads as a mismatched vertical seam on white backgrounds. */
        .strategy-ide-shell .code-section {
          border-right: none !important;
        }
        #${RUN_DELETE_LAYER_ID} {
          position: fixed;
          inset: 32px 0 0;
          z-index: 1002;
          display: none;
          pointer-events: none;
        }
        #${RUN_DELETE_LAYER_ID} .qd-run-delete-button {
          position: fixed;
          display: grid;
          place-items: center;
          width: 24px;
          height: 24px;
          padding: 0;
          color: #8b95a5;
          cursor: pointer;
          pointer-events: auto;
          border: 0;
          border-radius: 7px;
          background: transparent;
          opacity: .62;
          transition: color .14s ease, background .14s ease, opacity .14s ease;
        }
        #${RUN_DELETE_LAYER_ID} .qd-run-delete-button:hover,
        #${RUN_DELETE_LAYER_ID} .qd-run-delete-button:focus-visible {
          color: #d9364a;
          background: #fff0f2;
          opacity: 1;
          outline: none;
        }
        #${RUN_DELETE_LAYER_ID} .qd-run-delete-button svg {
          display: block;
          width: 12px;
          height: 12px;
          fill: none;
          stroke: currentColor;
          stroke-width: 1.7;
          stroke-linecap: round;
        }
        html[data-qd-shell-theme="dark"] #${RUN_DELETE_LAYER_ID} .qd-run-delete-button {
          color: #8f9aac;
        }
        html[data-qd-shell-theme="dark"] #${RUN_DELETE_LAYER_ID} .qd-run-delete-button:hover,
        html[data-qd-shell-theme="dark"] #${RUN_DELETE_LAYER_ID} .qd-run-delete-button:focus-visible {
          color: #ff7b88;
          background: rgba(217, 54, 74, .16);
        }
        .backtest-history-drawer .run-card__top {
          padding-right: 26px !important;
        }
        #${RUN_DELETE_DIALOG_ID} {
          position: fixed;
          inset: 32px 0 0;
          z-index: 2147483500;
          display: grid;
          place-items: center;
          padding: 20px;
          background: rgba(15, 23, 42, .34);
          backdrop-filter: blur(3px);
        }
        #${RUN_DELETE_DIALOG_ID}[hidden] {
          display: none;
        }
        #${RUN_DELETE_DIALOG_ID} .qd-run-delete-dialog-card {
          width: min(430px, calc(100vw - 40px));
          padding: 22px;
          color: #1d2939;
          font-family: "Segoe UI Variable", "Microsoft YaHei UI", "Segoe UI", sans-serif;
          border: 1px solid #dfe4ec;
          border-radius: 16px;
          background: #fff;
          box-shadow: 0 24px 68px rgba(15, 23, 42, .26);
        }
        #${RUN_DELETE_DIALOG_ID} .qd-run-delete-dialog-icon {
          display: grid;
          place-items: center;
          width: 38px;
          height: 38px;
          margin-bottom: 14px;
          color: #d9364a;
          font-size: 20px;
          font-weight: 750;
          border-radius: 11px;
          background: #fff0f2;
        }
        #${RUN_DELETE_DIALOG_ID} h3 {
          margin: 0 0 8px;
          color: #182230;
          font-size: 17px;
          font-weight: 680;
        }
        #${RUN_DELETE_DIALOG_ID} p {
          margin: 0;
          color: #667085;
          font-size: 13px;
          line-height: 1.65;
        }
        #${RUN_DELETE_DIALOG_ID} .qd-run-delete-error {
          margin-top: 12px;
          padding: 9px 11px;
          color: #b4233b;
          border: 1px solid #f3b8c3;
          border-radius: 9px;
          background: #fff3f5;
          word-break: break-word;
        }
        #${RUN_DELETE_DIALOG_ID} .qd-run-delete-actions {
          display: flex;
          justify-content: flex-end;
          gap: 9px;
          margin-top: 20px;
        }
        #${RUN_DELETE_DIALOG_ID} button {
          min-width: 82px;
          height: 36px;
          padding: 0 15px;
          font: 600 13px/1 "Segoe UI Variable", "Microsoft YaHei UI", "Segoe UI", sans-serif;
          cursor: pointer;
          border: 1px solid #d5dbe5;
          border-radius: 9px;
          background: #fff;
        }
        #${RUN_DELETE_DIALOG_ID} button:hover:not(:disabled) {
          border-color: #aeb9ca;
          background: #f7f9fc;
        }
        #${RUN_DELETE_DIALOG_ID} button.qd-run-delete-confirm {
          color: #fff;
          border-color: #d9364a;
          background: #d9364a;
        }
        #${RUN_DELETE_DIALOG_ID} button.qd-run-delete-confirm:hover:not(:disabled) {
          border-color: #bd2d40;
          background: #bd2d40;
        }
        #${RUN_DELETE_DIALOG_ID} button:disabled {
          cursor: wait;
          opacity: .58;
        }
        html[data-qd-shell-theme="dark"] #${RUN_DELETE_DIALOG_ID} .qd-run-delete-dialog-card {
          color: #e5e7eb;
          border-color: #394354;
          background: #202632;
          box-shadow: 0 24px 68px rgba(0, 0, 0, .54);
        }
        html[data-qd-shell-theme="dark"] #${RUN_DELETE_DIALOG_ID} h3 {
          color: #f3f5f8;
        }
        html[data-qd-shell-theme="dark"] #${RUN_DELETE_DIALOG_ID} p {
          color: #aab4c4;
        }
        html[data-qd-shell-theme="dark"] #${RUN_DELETE_DIALOG_ID} .qd-run-delete-dialog-icon {
          background: rgba(217, 54, 74, .17);
        }
        html[data-qd-shell-theme="dark"] #${RUN_DELETE_DIALOG_ID} button {
          color: #e5e7eb;
          border-color: #49556a;
          background: #2a3241;
        }
        #${RUN_DELETE_TOAST_ID} {
          position: fixed;
          top: 48px;
          right: 24px;
          z-index: 2147483400;
          max-width: min(420px, calc(100vw - 48px));
          padding: 11px 15px;
          color: #145c46;
          font: 600 13px/1.45 "Segoe UI Variable", "Microsoft YaHei UI", "Segoe UI", sans-serif;
          pointer-events: none;
          border: 1px solid #b7e2d3;
          border-radius: 11px;
          background: #edf9f4;
          box-shadow: 0 12px 36px rgba(15, 23, 42, .14);
        }
        #${RUN_DELETE_TOAST_ID}[hidden] {
          display: none;
        }
        html[data-qd-shell-theme="dark"] #${RUN_DELETE_TOAST_ID} {
          color: #a9f0d6;
          border-color: #2e6657;
          background: #17362f;
        }
        #${MENU_ID} {
          position: fixed;
          z-index: 2147483647;
          display: none;
          width: 198px;
          padding: 5px;
          color: var(--qd-shell-menu-fg);
          font-family: "Segoe UI Variable", "Microsoft YaHei UI", "Segoe UI", sans-serif;
          border: 1px solid var(--qd-shell-menu-border);
          border-radius: 9px;
          background: var(--qd-shell-menu-bg);
          box-shadow: var(--qd-shell-menu-shadow);
        }
        #${MENU_ID}.is-open {
          display: grid;
          gap: 2px;
        }
        #${MENU_ID} button {
          width: 100%;
          padding: 8px 10px;
          color: inherit;
          font: 500 13px/1.35 "Segoe UI Variable", "Microsoft YaHei UI", "Segoe UI", sans-serif;
          text-align: left;
          cursor: pointer;
          border: 0;
          border-radius: 6px;
          background: transparent;
        }
        #${MENU_ID} button:hover,
        #${MENU_ID} button:focus-visible {
          background: var(--qd-shell-menu-hover);
          outline: none;
        }
      `
      ;(document.head || document.documentElement).appendChild(style)
    }

    function titlebarIcon() {
      return `<svg class="qd-titlebar-icon" viewBox="0 0 64 64" aria-hidden="true">
        <rect width="64" height="64" rx="17" fill="#17233b"></rect>
        <path d="M15 42L25 31L33 37L48 20" fill="none" stroke="#4eddf4" stroke-width="7" stroke-linecap="round" stroke-linejoin="round"></path>
        <circle cx="48" cy="20" r="5" fill="#69efc0"></circle>
        <path d="M31 45C36 50 47 50 52 43" fill="none" stroke="#f2f6ff" stroke-width="5" stroke-linecap="round"></path>
      </svg>`
    }

    function ensureTitlebar() {
      injectStyle()
      if (!document.body) return
      if (document.getElementById(TITLEBAR_ID)) return

      const bar = document.createElement('header')
      bar.id = TITLEBAR_ID
      bar.innerHTML = `
        <div class="qd-titlebar-brand">${titlebarIcon()}<span>QuantDinger</span></div>
        <div class="qd-titlebar-menus" aria-label="QuantDinger 桌面控制">
          <button class="qd-titlebar-menu-button" type="button" data-qd-action="switch" title="桌面启动器">开关</button>
          <button class="qd-titlebar-menu-button" type="button" data-qd-action="apply" title="返回 QuantDinger">应用</button>
        </div>
        <div class="qd-titlebar-spacer"></div>
        <div class="qd-titlebar-controls">
          <button class="qd-titlebar-control" type="button" data-window-action="minimize" aria-label="最小化">
            <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3 8h10"></path></svg>
          </button>
          <button class="qd-titlebar-control" type="button" data-window-action="maximize" aria-label="最大化">
            <svg viewBox="0 0 16 16" aria-hidden="true"><rect x="3.5" y="3.5" width="9" height="9" rx=".5"></rect></svg>
          </button>
          <button class="qd-titlebar-control qd-titlebar-close" type="button" data-window-action="window_close" aria-label="关闭">
            <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3.5 3.5l9 9M12.5 3.5l-9 9"></path></svg>
          </button>
        </div>
      `
      bar.addEventListener('mousedown', event => {
        if (event.button === 0 && !event.target.closest('button')) sendDesktopMessage('drag')
      })
      bar.addEventListener('dblclick', event => {
        if (!event.target.closest('button')) sendDesktopMessage('maximize')
      })
      bar.addEventListener('click', event => {
        const windowAction = event.target.closest('[data-window-action]')?.dataset.windowAction
        if (windowAction) sendDesktopMessage(windowAction)
      })
      const switchButton = bar.querySelector('[data-qd-action="switch"]')
      switchButton.addEventListener('click', () => sendDesktopMessage('switch'))
      switchButton.addEventListener('contextmenu', event => {
        event.preventDefault()
        event.stopPropagation()
        openMenu(switchButton)
      })
      bar.querySelector('[data-qd-action="apply"]').addEventListener('click', event => {
        event.preventDefault()
      })
      document.body.appendChild(bar)
    }

    function ensureMenu() {
      if (!document.body || document.getElementById(MENU_ID)) return
      const menu = document.createElement('div')
      menu.id = MENU_ID
      menu.setAttribute('role', 'menu')
      const items = [
        ['status', '查看运行状态'],
        ['exit_keep', '退出应用（服务继续运行）'],
        ['exit_stop', '关闭服务并退出应用']
      ]
      for (const [action, label] of items) {
        const button = document.createElement('button')
        button.type = 'button'
        button.setAttribute('role', 'menuitem')
        button.dataset.qdAction = action
        button.textContent = label
        button.addEventListener('click', () => {
          closeMenu()
          sendDesktopMessage(action)
        })
        menu.appendChild(button)
      }
      menu.addEventListener('contextmenu', event => event.preventDefault())
      document.body.appendChild(menu)
    }

    function openMenu(anchor) {
      const menu = document.getElementById(MENU_ID)
      if (!menu) return
      const rect = anchor.getBoundingClientRect()
      menu.style.left = `${Math.max(8, Math.round(rect.left))}px`
      menu.style.top = `${Math.round(rect.bottom + 5)}px`
      menu.classList.add('is-open')
    }

    function closeMenu() {
      document.getElementById(MENU_ID)?.classList.remove('is-open')
    }

    document.addEventListener('pointerdown', event => {
      const menu = document.getElementById(MENU_ID)
      if (menu?.classList.contains('is-open') && !menu.contains(event.target)) closeMenu()
    }, true)
    window.addEventListener('blur', closeMenu)
    window.addEventListener('resize', closeMenu)
    document.addEventListener('scroll', closeMenu, true)
    document.addEventListener('keydown', event => {
      if (event.key === 'Escape') closeMenu()
    }, true)

    function detectTheme() {
      const wrapper = document.querySelector('.basic-layout-wrapper')
      const classText = [
        document.body?.className || '',
        wrapper?.className || ''
      ].join(' ')
      if (/(^|\s)(realdark|dark)(\s|$)/i.test(classText)) return 'dark'
      if (/(^|\s)light(\s|$)/i.test(classText)) return 'light'
      const background = getComputedStyle(document.body || document.documentElement).backgroundColor
      const match = background.match(/rgba?\((\d+),\s*(\d+),\s*(\d+)/i)
      if (match) {
        const luminance = Number(match[1]) * 0.2126 + Number(match[2]) * 0.7152 + Number(match[3]) * 0.0722
        return luminance < 128 ? 'dark' : 'light'
      }
      return 'light'
    }

    function reportTheme() {
      const theme = detectTheme()
      document.documentElement.dataset.qdShellTheme = theme
      try {
        localStorage.setItem(THEME_CACHE_KEY, theme)
      } catch (_) {}
      if (theme !== lastTheme) {
        lastTheme = theme
        sendDesktopMessage('theme', { theme })
      }
    }

    function observeThemeSources() {
      if (document.body && !observedBody) {
        observedBody = true
        new MutationObserver(reportTheme).observe(document.body, {
          attributes: true,
          attributeFilter: ['class']
        })
      }
      const wrapper = document.querySelector('.basic-layout-wrapper')
      if (wrapper && wrapper !== observedWrapper) {
        observedWrapper = wrapper
        new MutationObserver(reportTheme).observe(wrapper, { attributes: true, attributeFilter: ['class'] })
      }
    }

    function findLayoutVm(switchElement) {
      const host = document.querySelector('.basic-layout-wrapper')
      let vm = host && host.__vue__
      if (!vm && switchElement && switchElement.__vue__) vm = switchElement.__vue__
      while (vm) {
        if (vm.$store && vm.settings && typeof vm.handleSettingChange === 'function') return vm
        vm = vm.$parent
      }
      return null
    }

    function isMultiTabSwitch(element) {
      const item = element.closest('.ant-list-item, .ant-list-item-meta')
        || element.parentElement?.parentElement
      const text = String(item?.innerText || '').trim()
      return /多页签模式|多签页模式|多标签页模式|multi[\s-]?tab/i.test(text)
    }

    function syncMultiTabSwitch(element, checked) {
      if (!element) return
      if (element.classList.contains('ant-switch-checked') !== checked) {
        element.classList.toggle('ant-switch-checked', checked)
      }
      const ariaChecked = checked ? 'true' : 'false'
      if (element.getAttribute('aria-checked') !== ariaChecked) {
        element.setAttribute('aria-checked', ariaChecked)
      }
    }

    function keepMultiTabSwitchSynced(element, checked) {
      if (!element || !element.isConnected) return
      let state = multiTabSyncStates.get(element)
      if (!state) {
        state = { checked: false, observer: null }
        state.observer = new MutationObserver(() => {
          if (!element.isConnected) {
            state.observer.disconnect()
            multiTabSyncStates.delete(element)
            return
          }
          syncMultiTabSwitch(element, state.checked)
        })
        state.observer.observe(element, {
          attributes: true,
          attributeFilter: ['class', 'aria-checked']
        })
        multiTabSyncStates.set(element, state)
      }
      state.checked = checked
      syncMultiTabSwitch(element, checked)
    }

    function syncAllMultiTabSwitches() {
      const host = document.querySelector('.basic-layout-wrapper')
      let vm = host && host.__vue__
      while (vm && !(vm.$store && typeof vm.handleSettingChange === 'function')) vm = vm.$parent
      if (!vm) return
      const checked = vm.settings?.multiTab !== undefined
        ? Boolean(vm.settings.multiTab)
        : Boolean(vm.$store.state.app.multiTab)
      document.querySelectorAll('.ant-switch').forEach(element => {
        if (isMultiTabSwitch(element)) keepMultiTabSwitchSynced(element, checked)
      })
    }

    // QuantDinger 5.8.12 uses defaultChecked for this one preference switch.
    // Intercept only that switch, commit through the existing handler, and keep
    // its visual checked state synchronized with the actual tab state.
    document.addEventListener('click', event => {
      const target = event.target instanceof Element ? event.target.closest('.ant-switch') : null
      if (!target || !isMultiTabSwitch(target)) return
      const vm = findLayoutVm(target)
      if (!vm) return
      event.preventDefault()
      event.stopImmediatePropagation()
      const current = vm.settings?.multiTab !== undefined
        ? Boolean(vm.settings.multiTab)
        : Boolean(vm.$store.state.app.multiTab)
      const next = !current
      vm.handleSettingChange({ type: 'multiTab', value: next })
      keepMultiTabSwitchSynced(target, next)
      requestAnimationFrame(() => keepMultiTabSwitchSynced(target, next))
      setTimeout(() => keepMultiTabSwitchSynced(target, next), 80)
    }, true)

    function ensureRunDeleteLayer() {
      let layer = document.getElementById(RUN_DELETE_LAYER_ID)
      if (!layer && document.body) {
        layer = document.createElement('div')
        layer.id = RUN_DELETE_LAYER_ID
        layer.setAttribute('aria-hidden', 'true')
        document.body.appendChild(layer)
      }
      return layer
    }

    function ensureRunDeleteDialog() {
      let dialog = document.getElementById(RUN_DELETE_DIALOG_ID)
      if (dialog || !document.body) return dialog
      dialog = document.createElement('div')
      dialog.id = RUN_DELETE_DIALOG_ID
      dialog.hidden = true
      dialog.setAttribute('role', 'dialog')
      dialog.setAttribute('aria-modal', 'true')
      dialog.setAttribute('aria-labelledby', 'qd-run-delete-title')
      dialog.innerHTML = `
        <section class="qd-run-delete-dialog-card">
          <div class="qd-run-delete-dialog-icon" aria-hidden="true">!</div>
          <h3 id="qd-run-delete-title">删除回测记录？</h3>
          <p id="qd-run-delete-copy"></p>
          <p class="qd-run-delete-error" role="alert" hidden></p>
          <div class="qd-run-delete-actions">
            <button class="qd-run-delete-cancel" type="button">取消</button>
            <button class="qd-run-delete-confirm" type="button">删除记录</button>
          </div>
        </section>
      `
      dialog.querySelector('.qd-run-delete-cancel').addEventListener('click', () => {
        closeRunDeleteDialog()
      })
      dialog.querySelector('.qd-run-delete-confirm').addEventListener('click', () => {
        confirmRunDelete()
      })
      dialog.addEventListener('pointerdown', event => {
        if (event.target === dialog && dialog.dataset.busy !== '1') closeRunDeleteDialog()
      })
      document.body.appendChild(dialog)
      return dialog
    }

    function ensureRunDeleteToast() {
      let toast = document.getElementById(RUN_DELETE_TOAST_ID)
      if (!toast && document.body) {
        toast = document.createElement('div')
        toast.id = RUN_DELETE_TOAST_ID
        toast.hidden = true
        toast.setAttribute('role', 'status')
        document.body.appendChild(toast)
      }
      return toast
    }

    function setRunDeleteBusy(busy) {
      const dialog = document.getElementById(RUN_DELETE_DIALOG_ID)
      if (!dialog) return
      dialog.dataset.busy = busy ? '1' : '0'
      const cancel = dialog.querySelector('.qd-run-delete-cancel')
      const confirm = dialog.querySelector('.qd-run-delete-confirm')
      if (cancel) cancel.disabled = busy
      if (confirm) {
        confirm.disabled = busy
        confirm.textContent = busy ? '正在删除…' : '删除记录'
      }
    }

    function openRunDeleteDialog(runId) {
      if (!Number.isSafeInteger(runId) || runId < 1 || runId > 2147483647) return
      const dialog = ensureRunDeleteDialog()
      if (!dialog) return
      pendingRunDeleteId = runId
      dialog.querySelector('#qd-run-delete-title').textContent = `删除回测记录 #${runId}？`
      dialog.querySelector('#qd-run-delete-copy').textContent =
        '删除后将同时移除这条记录的权益曲线、成交明细和 AI 复盘，且无法恢复。策略源码和其他回测记录不会受到影响。'
      const error = dialog.querySelector('.qd-run-delete-error')
      error.hidden = true
      error.textContent = ''
      setRunDeleteBusy(false)
      dialog.hidden = false
      requestAnimationFrame(() => dialog.querySelector('.qd-run-delete-cancel')?.focus())
    }

    function closeRunDeleteDialog(force) {
      const dialog = document.getElementById(RUN_DELETE_DIALOG_ID)
      if (!dialog || (dialog.dataset.busy === '1' && !force)) return
      pendingRunDeleteId = null
      clearTimeout(runDeleteRequestTimer)
      runDeleteRequestTimer = 0
      dialog.hidden = true
      setRunDeleteBusy(false)
    }

    function showRunDeleteToast(message) {
      const toast = ensureRunDeleteToast()
      if (!toast) return
      toast.textContent = message
      toast.hidden = false
      clearTimeout(runDeleteToastTimer)
      runDeleteToastTimer = window.setTimeout(() => {
        toast.hidden = true
      }, 3400)
    }

    function confirmRunDelete() {
      if (pendingRunDeleteId === null) return
      const dialog = document.getElementById(RUN_DELETE_DIALOG_ID)
      const error = dialog?.querySelector('.qd-run-delete-error')
      if (error) {
        error.hidden = true
        error.textContent = ''
      }
      setRunDeleteBusy(true)
      const runId = pendingRunDeleteId
      if (!sendDesktopMessage('backtest_delete', { runId })) {
        setRunDeleteBusy(false)
        if (error) {
          error.textContent = '桌面桥接不可用，未执行删除。'
          error.hidden = false
        }
        return
      }
      clearTimeout(runDeleteRequestTimer)
      runDeleteRequestTimer = window.setTimeout(() => {
        if (pendingRunDeleteId !== runId) return
        setRunDeleteBusy(false)
        if (error) {
          error.textContent = '删除请求超时，请稍后刷新历史并确认记录是否仍然存在。'
          error.hidden = false
        }
      }, 35000)
    }

    function refreshBacktestHistoryDrawer() {
      const drawer = document.querySelector('.backtest-history-drawer.ant-drawer-open')
      if (!drawer) return false
      const buttons = [...drawer.querySelectorAll('.drawer-history-toolbar button')]
      const refresh = buttons.find(button => String(button.innerText || '').includes('刷新历史'))
      if (!refresh || refresh.disabled) return false
      refresh.click()
      return true
    }

    function handleBacktestDeleteResult(event) {
      const detail = event?.detail
      if (!detail || detail.runId !== pendingRunDeleteId) return
      clearTimeout(runDeleteRequestTimer)
      runDeleteRequestTimer = 0
      if (!detail.ok) {
        setRunDeleteBusy(false)
        const error = document.getElementById(RUN_DELETE_DIALOG_ID)?.querySelector('.qd-run-delete-error')
        if (error) {
          error.textContent = String(detail.message || '删除回测记录失败')
          error.hidden = false
        }
        return
      }
      const message = String(detail.message || `回测记录 #${detail.runId} 已删除`)
      closeRunDeleteDialog(true)
      showRunDeleteToast(message)
      if (!refreshBacktestHistoryDrawer()) {
        setTimeout(refreshBacktestHistoryDrawer, 260)
      }
      scheduleRunDeleteSync(0)
      setTimeout(() => scheduleRunDeleteSync(0), 650)
    }

    window.addEventListener('__qd-backtest-delete-result', handleBacktestDeleteResult)
    document.addEventListener('keydown', event => {
      if (event.key === 'Escape') closeRunDeleteDialog()
    }, true)

    function runIdFromCard(card) {
      const badge = card.querySelector('.run-card__top em')?.textContent || ''
      const match = badge.match(/#\s*(\d+)/)
      if (!match) return 0
      const runId = Number(match[1])
      return Number.isSafeInteger(runId) && runId > 0 && runId <= 2147483647 ? runId : 0
    }

    function observeRunDeleteDrawer(drawer) {
      if (!drawer || observedRunDrawers.has(drawer)) return
      observedRunDrawers.add(drawer)
      new MutationObserver(() => {
        scheduleRunDeleteSync(0)
        ;[120, 280].forEach(delay => setTimeout(() => scheduleRunDeleteSync(0), delay))
      }).observe(drawer, { attributes: true, attributeFilter: ['class'] })
    }

    function syncRunDeleteButtons() {
      runDeleteSyncTimer = 0
      const layer = ensureRunDeleteLayer()
      if (!layer) return
      const drawers = [...document.querySelectorAll('.backtest-history-drawer')]
      drawers.forEach(observeRunDeleteDrawer)
      const drawer = drawers.find(item => item.classList.contains('ant-drawer-open'))
      const list = drawer?.querySelector('.drawer-run-list')
      if (!list) {
        layer.style.display = 'none'
        runDeleteButtons.forEach(button => button.remove())
        runDeleteButtons.clear()
        return
      }
      const cards = [...list.querySelectorAll('.run-card')]
      const activeIds = new Set()
      for (const card of cards) {
        const runId = runIdFromCard(card)
        if (!runId) continue
        activeIds.add(runId)
        let button = runDeleteButtons.get(runId)
        if (!button) {
          button = document.createElement('button')
          button.type = 'button'
          button.className = 'qd-run-delete-button'
          button.dataset.qdRunId = String(runId)
          button.title = `删除回测记录 #${runId}`
          button.setAttribute('aria-label', `删除回测记录 #${runId}`)
          button.innerHTML = `<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3.2 3.2l9.6 9.6M12.8 3.2l-9.6 9.6"></path></svg>`
          button.addEventListener('click', event => {
            event.preventDefault()
            event.stopPropagation()
            openRunDeleteDialog(Number(button.dataset.qdRunId))
          })
          layer.appendChild(button)
          runDeleteButtons.set(runId, button)
        }
        const rect = card.getBoundingClientRect()
        const visible = rect.width > 1 && rect.bottom > 32 && rect.top < innerHeight
        button.style.display = visible ? 'grid' : 'none'
        button.style.top = `${Math.round(rect.top + 8)}px`
        button.style.left = `${Math.round(rect.right - 34)}px`
      }
      for (const [runId, button] of [...runDeleteButtons.entries()]) {
        if (activeIds.has(runId)) continue
        button.remove()
        runDeleteButtons.delete(runId)
      }
      layer.style.display = activeIds.size ? 'block' : 'none'
    }

    function scheduleRunDeleteSync(delay) {
      clearTimeout(runDeleteSyncTimer)
      runDeleteSyncTimer = window.setTimeout(syncRunDeleteButtons, delay || 0)
    }

    document.addEventListener('scroll', () => scheduleRunDeleteSync(16), true)
    window.addEventListener('resize', () => scheduleRunDeleteSync(16))

    function start() {
      ensureTitlebar()
      ensureMenu()
      window.scrollTo(0, 0)
      reportTheme()
      observeThemeSources()
      syncAllMultiTabSwitches()
      scheduleRunDeleteSync(0)
      let framePending = false
      let pendingSwitchSync = false
      let pendingBacktestSync = false
      new MutationObserver(mutations => {
        const needsShell = !document.getElementById(TITLEBAR_ID)
          || !document.getElementById(MENU_ID)
        const needsWrapper = !observedWrapper
        let needsSwitchSync = false
        let needsBacktestSync = false
        if (!needsShell && !needsWrapper) {
          search: for (const mutation of mutations) {
            for (const node of mutation.addedNodes) {
              if (node.nodeType !== 1) continue
              if (!needsSwitchSync
                && (node.matches?.('.ant-switch') || node.querySelector?.('.ant-switch'))) {
                needsSwitchSync = true
              }
              if (!needsBacktestSync
                && (node.matches?.('.run-card, .backtest-history-drawer')
                  || node.querySelector?.('.run-card, .backtest-history-drawer'))) {
                needsBacktestSync = true
              }
              if (needsSwitchSync && needsBacktestSync) break search
            }
          }
        }
        if (!needsShell && !needsWrapper && !needsSwitchSync && !needsBacktestSync) return
        pendingSwitchSync = pendingSwitchSync || needsSwitchSync
        pendingBacktestSync = pendingBacktestSync || needsBacktestSync
        if (framePending) return
        framePending = true
        requestAnimationFrame(() => {
          framePending = false
          const shouldSyncSwitches = pendingSwitchSync
            || !document.querySelector('.basic-layout-wrapper')
          const shouldSyncBacktest = pendingBacktestSync
          pendingSwitchSync = false
          pendingBacktestSync = false
          ensureTitlebar()
          ensureMenu()
          observeThemeSources()
          reportTheme()
          if (shouldSyncSwitches) syncAllMultiTabSwitches()
          if (shouldSyncBacktest) scheduleRunDeleteSync(0)
        })
      }).observe(document.documentElement, { childList: true, subtree: true })
    }

    if (document.readyState === 'loading') {
      document.addEventListener('DOMContentLoaded', start, { once: true })
      reportTheme()
    } else {
      start()
    }
  }
})();
