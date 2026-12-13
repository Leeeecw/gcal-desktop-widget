// @vitest-environment jsdom
/// <reference types="vite/client" />
import { beforeEach, it, expect, vi } from 'vitest'
import markup from '../index.html?raw'
import { formatLocalDate } from '../src/calendar/grid'
import f from './fixtures/ipc.json'

const bridge = vi.hoisted(() => ({
  live: vi.fn(),
  cache: vi.fn(),
  edit: vi.fn(),
  add: vi.fn(),
  auth: vi.fn(),
  login: vi.fn(),
  prefs: vi.fn(),
  remove: vi.fn(),
  save: vi.fn(),
  pick: vi.fn(),
  importFile: vi.fn(),
  logout: vi.fn(),
  checkUpdate: vi.fn(),
  installUpdate: vi.fn(),
}))
vi.mock('../src/api/bridge', () => ({ api: bridge, native: true, on: vi.fn() }))
const date = formatLocalDate(new Date()).slice(0, 7) + '-15'
const event = { ...f.event, startDate: date, endDate: date }
const get = (selector: string) =>
  document.querySelector<HTMLButtonElement>(selector)!
const tick = () => new Promise<void>((resolve) => setTimeout(resolve, 12))
const offline = { kind: 'offline', message: '연결 오류' }
beforeEach(async () => {
  vi.resetModules()
  localStorage.clear()
  vi.resetAllMocks()
  document.body.innerHTML = new DOMParser().parseFromString(
    markup,
    'text/html',
  ).body.innerHTML
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true
  }
  HTMLDialogElement.prototype.close = function () {
    this.open = false
  }
  Object.defineProperty(document, 'fonts', {
    configurable: true,
    value: { ready: Promise.resolve() },
  })
  vi.stubGlobal(
    'ResizeObserver',
    class {
      observe() {}
    },
  )
  vi.stubGlobal('requestAnimationFrame', () => 1)
  vi.stubGlobal('cancelAnimationFrame', () => {})
  bridge.prefs.mockResolvedValue({ locked: false })
  bridge.auth.mockResolvedValue(f.authState)
  bridge.cache.mockResolvedValue(null)
  bridge.live.mockResolvedValue([event])
  bridge.checkUpdate.mockResolvedValue(null)
})
const day = '[data-date="' + date + '"]'
function doubleClick(selector: string) {
  get(selector).dispatchEvent(
    new MouseEvent('dblclick', { bubbles: true, detail: 2 }),
  )
}
async function openDay() {
  await import('../src/main')
  await tick()
  doubleClick(day)
}
async function edit() {
  await openDay()
  doubleClick('.entry')
  get('input[name=title]').value = '수정 중'
}
it('protects a pending edit from Escape and accidental cancellation', async () => {
  let fail!: (e: unknown) => void
  bridge.edit.mockImplementation(
    () =>
      new Promise((_, reject) => {
        fail = reject
      }),
  )
  await edit()
  get('#save').click()
  const blocked = get('#cancel').disabled && get('input[name=title]').disabled
  get('dialog').dispatchEvent(new Event('cancel', { cancelable: true }))
  fail({ kind: 'api_error', message: '다시 시도하세요' })
  await tick()
  expect(blocked).toBe(true)
  expect(get('dialog[open]')).toBeTruthy()
  expect(get('input[name=title]').value).toBe('수정 중')
  expect(get('#info').textContent).toContain('다시 시도')
  expect(get('#cancel').disabled).toBe(false)
})
it('preserves the draft but prevents repeat writes after network failure', async () => {
  await edit()
  bridge.edit.mockRejectedValue(offline)
  get('#save').click()
  await tick()
  get('#save').click()
  await tick()
  expect(bridge.edit).toHaveBeenCalledTimes(1)
  expect(get('#save').disabled).toBe(true)
  expect(get('input[name=title]').value).toBe('수정 중')
})
it('disables an open editor on a failed background read, then recovers', async () => {
  await edit()
  bridge.live.mockRejectedValueOnce(offline)
  get('#refresh').click()
  await tick()
  expect(get('#delete').disabled).toBe(true)
  expect(get('#save').disabled).toBe(true)
  get('#refresh').click()
  await tick()
  expect(get('#save').disabled).toBe(false)
  expect(get('input[name=title]').value).toBe('수정 중')
})
it('replaces an open cached day list before enabling edits', async () => {
  let resolve!: (items: unknown[]) => void
  bridge.live.mockImplementationOnce(
    () =>
      new Promise((r) => {
        resolve = r
      }),
  )
  bridge.cache.mockResolvedValue([event])
  await openDay()
  expect(get('.entry').textContent).toContain(event.title)
  resolve([{ ...event, title: '최신 제목' }])
  await tick()
  expect(get('.entry').textContent).toContain('최신 제목')
  doubleClick('.entry')
  expect(get('input[name=title]').value).toBe('최신 제목')
})
it('routes invalid client credentials to the configuration dialog', async () => {
  bridge.live.mockRejectedValue({
    kind: 'invalid_credentials',
    message: '설정을 확인하세요.',
  })
  await import('../src/main')
  await tick()
  get('#action').click()
  expect(get('dialog[open] #forget')).toBeTruthy()
})
it('keeps lunar dates and holidays visible when signed out, including spillover days', async () => {
  bridge.auth.mockResolvedValue({ status: 'signed_out' })
  await import('../src/main')
  await tick()
  const { MonthView } = await import('../src/ui/monthView')
  const view = new MonthView(vi.fn(), vi.fn())
  view.render(2026, 12, [])
  expect(get('[data-date="2026-12-25"] .holiday-name')?.textContent).toBe(
    '성탄절',
  )
  expect(get('[data-date="2027-01-01"]')?.title).toContain('신정')
  expect(get('[data-date="2026-12-25"]')?.getAttribute('aria-label')).toContain(
    '음력',
  )
  expect(get('.bar')).toBeFalsy()
  expect(get('#action').textContent).toBe('Google로 로그인')
})
it('starts login from the tray even if a previous attempt timed out', async () => {
  bridge.auth.mockResolvedValue({ status: 'signed_out' })
  bridge.login.mockRejectedValue({
    kind: 'api_error',
    message: '로그인 시간이 지났습니다.',
  })
  const { on } = await import('../src/api/bridge')
  await import('../src/main')
  await tick()
  const login = vi
    .mocked(on)
    .mock.calls.find(([event]) => event === 'login')?.[1]
  expect(login).toBeTypeOf('function')
  login?.(undefined)
  await tick()
  expect(get('#action').textContent).toBe('다시 로그인')
  get('#action').click()
  await tick()
  expect(bridge.login).toHaveBeenCalledTimes(2)
})

it('requires two mouse clicks on dates and list entries, keeping the keyboard usable', async () => {
  await import('../src/main')
  await tick()
  get(day).click()
  expect(get('dialog[open]')).toBeNull()
  doubleClick(day)
  get('.entry').click()
  expect(get('dialog[open] .entry')).toBeTruthy()
  get('.entry').dispatchEvent(
    new KeyboardEvent('keydown', {
      key: 'Enter',
      bubbles: true,
      cancelable: true,
    }),
  )
  expect(get('input[name=title]').value).toBe(event.title)
})
it('previews a year without requesting events until a month is picked', async () => {
  await import('../src/main')
  await tick()
  const calls = bridge.live.mock.calls.length
  const y = Number(date.slice(0, 4))
  get('#monthPicker').click()
  expect(get('#monthPicker').hasAttribute('data-tauri-drag-region')).toBe(false)
  expect(document.querySelectorAll('[data-month]')).toHaveLength(12)
  get('#nextYear').click()
  expect(bridge.live).toHaveBeenCalledTimes(calls)
  get('[data-month="3"]').click()
  await tick()
  expect(get('dialog[open]')).toBeNull()
  expect(get('#monthPicker').textContent).toContain(y + 1 + '년 3월')
  expect(bridge.live).toHaveBeenCalledTimes(calls + 1)
  expect(get('[data-date="' + (y + 1) + '-03-01"]')).toBeTruthy()
})
it('persists the background alone, including full transparency and zero transparency', async () => {
  for (const transparency of [100, 0]) {
    await import('../src/main')
    await tick()
    get('#appearance').click()
    const slider = get('#transparency')
    slider.value = String(transparency)
    slider.dispatchEvent(new Event('input', { bubbles: true }))
    expect(get('#app').style.getPropertyValue('--panel-alpha')).toBe(
      String(1 - transparency / 100),
    )
    expect(get('#app').style.opacity).toBe('')
    get('#cancel').click()
    get('#app').removeAttribute('style')
    vi.resetModules()
    await import('../src/main')
    await tick()
    expect(get('#app').style.getPropertyValue('--panel-alpha')).toBe(
      String(1 - transparency / 100),
    )
    vi.resetModules()
  }
})
it('selects a Google color on create and includes it in the request', async () => {
  await import('../src/main')
  await tick()
  get('#add').click()
  get('input[name=title]').value = '출장'
  expect(document.querySelectorAll('input[name=colorId]')).toHaveLength(12)
  get('input[name=colorId][value="3"]').click()
  get('#save').click()
  await tick()
  expect(bridge.add).toHaveBeenCalledWith(
    f.authState.sessionId,
    expect.objectContaining({ title: '출장', colorId: '3' }),
  )
})
it.each([
  ['11', '5'],
  ['11', ''],
  ['123', '123'],
])(
  'edits %s → %s via the day list, sending only the change',
  async (from, to) => {
    bridge.live.mockResolvedValue([{ ...event, colorId: from }])
    await openDay()
    expect(get('.entry').style.getPropertyValue('--event')).toBeTruthy()
    doubleClick('.entry')
    expect(get('input[name=colorId]:checked').value).toBe(from)
    get('input[name=colorId][value="' + to + '"]').click()
    if (from === to) get('input[name=title]').value = '수정'
    get('#save').click()
    await tick()
    expect(bridge.edit).toHaveBeenCalledWith(
      f.authState.sessionId,
      event.id,
      from === to ? { title: '수정' } : { colorId: to || null },
    )
  },
)
it('dismisses generic warnings while signed out instead of looping into login', async () => {
  bridge.auth.mockResolvedValue({ status: 'signed_out' })
  const { on } = await import('../src/api/bridge')
  await import('../src/main')
  await tick()
  const warning = vi
    .mocked(on)
    .mock.calls.find(([name]) => name === 'warning')?.[1]
  expect(warning).toBeTypeOf('function')
  warning?.('자동 실행 설정을 저장할 수 없습니다.')
  expect(get('#action').textContent).toBe('닫기')
  get('#action').click()
  expect(get('#action').textContent).toBe('Google로 로그인')
  expect(bridge.login).not.toHaveBeenCalled()
})
it('routes invalid_credentials login failure to the setup dialog', async () => {
  bridge.auth.mockResolvedValue({ status: 'signed_out' })
  bridge.login.mockRejectedValue({
    kind: 'invalid_credentials',
    message: '데스크톱 앱 인증 정보를 확인해 주세요.',
  })
  await import('../src/main')
  await tick()
  get('#action').click()
  await tick()
  expect(get('#action').textContent).toBe('설정')
  get('#action').click()
  expect(get('dialog[open] #forget')).toBeTruthy()
})
it('preserves calendar cell DOM and keyboard focus when a refresh returns unchanged events', async () => {
  await import('../src/main')
  await tick()
  const cell = get(day)
  cell.focus()
  expect(document.activeElement).toBe(cell)
  get('#refresh').click()
  await tick()
  expect(get(day)).toBe(cell)
  expect(document.activeElement).toBe(cell)
})
it('updates the today highlight after midnight even when signed out', async () => {
  vi.useFakeTimers()
  try {
    vi.setSystemTime(new Date(2026, 11, 13, 23, 59, 30))
    bridge.auth.mockResolvedValue({ status: 'signed_out' })
    await import('../src/main')
    await vi.advanceTimersByTimeAsync(20)
    expect(get('[data-date="2026-12-13"]').classList.contains('now')).toBe(true)
    await vi.advanceTimersByTimeAsync(60_000)
    expect(get('[data-date="2026-12-13"]').classList.contains('now')).toBe(false)
    expect(get('[data-date="2026-12-14"]').classList.contains('now')).toBe(true)
  } finally {
    vi.useRealTimers()
  }
})
it('locks the setup dialog while saving credentials and reconciles auth state', async () => {
  let resolve!: (a: unknown) => void
  bridge.auth.mockResolvedValue({ status: 'needs_credentials' })
  bridge.save.mockImplementation(
    () =>
      new Promise((r) => {
        resolve = r
      }),
  )
  await import('../src/main')
  await tick()
  expect(get('dialog[open]')).toBeTruthy()
  ;(document.getElementById('client') as HTMLInputElement).value =
    '123-example.apps.googleusercontent.com'
  ;(document.getElementById('secret') as HTMLInputElement).value = 'secret'
  get('details form button[type="submit"]').click()
  const blocked = get('#cancel').disabled && get('#pick').disabled
  get('dialog').dispatchEvent(new Event('cancel', { cancelable: true }))
  const stayedOpen = !!get('dialog[open]')
  resolve({ status: 'signed_out' })
  await tick()
  expect(blocked).toBe(true)
  expect(stayedOpen).toBe(true)
  expect(bridge.save).toHaveBeenCalledWith(
    '123-example.apps.googleusercontent.com',
    'secret',
  )
  expect(get('#login').hidden).toBe(false)
})
it('imports a JSON credential file and requires two clicks to reset credentials', async () => {
  bridge.auth.mockResolvedValue({ status: 'needs_credentials' })
  bridge.pick.mockResolvedValue('C:\\client_secret.json')
  bridge.importFile.mockResolvedValue({ status: 'signed_out' })
  bridge.logout.mockResolvedValue({ status: 'needs_credentials' })
  await import('../src/main')
  await tick()
  get('#pick').click()
  await tick()
  expect(bridge.importFile).toHaveBeenCalledWith('C:\\client_secret.json')
  expect(get('#forget').hidden).toBe(false)
  get('#forget').click()
  expect(get('#forget').textContent).toBe('초기화 확인')
  expect(bridge.logout).not.toHaveBeenCalled()
  get('#forget').click()
  await tick()
  expect(bridge.logout).toHaveBeenCalledWith(true)
})
it('silently ignores startup update check failure without showing an error banner', async () => {
  bridge.checkUpdate.mockRejectedValue(offline)
  await import('../src/main')
  await tick()
  expect(bridge.checkUpdate).toHaveBeenCalledTimes(1)
  expect(get('aside').hidden).toBe(true)
})
it('shows update banner below higher-priority errors and installs with progress on click', async () => {
  bridge.checkUpdate.mockResolvedValue({
    version: '0.2.0',
    currentVersion: '0.1.2',
  })
  bridge.live.mockRejectedValueOnce(offline)
  let finishInstall!: () => void
  bridge.installUpdate.mockImplementation(
    () =>
      new Promise<void>((r) => {
        finishInstall = r
      }),
  )
  const { on } = await import('../src/api/bridge')
  await import('../src/main')
  await tick()
  expect(get('aside').hidden).toBe(false)
  expect(get('aside span').textContent).toContain('오프라인')
  expect(get('#action').textContent).toBe('재시도')
  get('#refresh').click()
  await tick()
  expect(get('aside').hidden).toBe(false)
  expect(get('aside span').textContent).toContain('v0.2.0')
  expect(get('#action').textContent).toBe('업데이트')
  get('#action').click()
  expect(bridge.installUpdate).toHaveBeenCalledTimes(1)
  expect(get('#action').hidden).toBe(true)
  const onProgress = vi
    .mocked(on)
    .mock.calls.find(([name]) => name === 'update-progress')?.[1]
  expect(onProgress).toBeTypeOf('function')
  onProgress?.({ downloaded: 50, total: 100, percent: 50 })
  expect(get('aside span').textContent).toContain('50%')
  expect(get('#action').hidden).toBe(true)
  finishInstall()
  await tick()
})
it('reports latest version and errors on manual tray check', async () => {
  const { on } = await import('../src/api/bridge')
  await import('../src/main')
  await tick()
  const onCheck = vi
    .mocked(on)
    .mock.calls.find(([name]) => name === 'check-update')?.[1]
  expect(onCheck).toBeTypeOf('function')
  onCheck?.(undefined)
  await tick()
  expect(get('aside').hidden).toBe(false)
  expect(get('aside span').textContent).toContain('최신 버전')
  expect(get('#action').textContent).toBe('닫기')
  get('#action').click()
  expect(get('aside').hidden).toBe(true)
  bridge.checkUpdate.mockRejectedValueOnce({
    kind: 'api_error',
    message: '업데이트 확인 실패',
  })
  onCheck?.(undefined)
  await tick()
  expect(get('aside').hidden).toBe(false)
  expect(get('aside span').textContent).toContain('업데이트 확인 실패')
  expect(get('#action').textContent).toBe('닫기')
  get('#action').click()
  expect(get('aside').hidden).toBe(true)
})
it('blocks update installation while an event save is pending and recovers on install failure', async () => {
  bridge.checkUpdate.mockResolvedValue({
    version: '0.2.0',
    currentVersion: '0.1.2',
  })
  let resolveEdit!: (v: unknown) => void
  bridge.edit.mockImplementation(
    () =>
      new Promise((r) => {
        resolveEdit = r
      }),
  )
  await edit()
  get('#save').click()
  get('#action').click()
  expect(bridge.installUpdate).not.toHaveBeenCalled()
  resolveEdit({ ...event, title: '수정 중' })
  await tick()
  bridge.installUpdate.mockRejectedValueOnce({
    kind: 'api_error',
    message: '설치 오류',
  })
  get('#action').click()
  await tick()
  expect(bridge.installUpdate).toHaveBeenCalledTimes(1)
  expect(get('aside span').textContent).toContain('설치 오류')
  expect(get('#action').textContent).toBe('닫기')
  get('#action').click()
  expect(get('aside span').textContent).toContain('v0.2.0')
  expect(get('#action').textContent).toBe('업데이트')
})
it('promotes an in-flight startup update check when the user manually checks from the tray', async () => {
  let resolveCheck!: (v: unknown) => void
  bridge.checkUpdate.mockImplementation(
    () =>
      new Promise((r) => {
        resolveCheck = r
      }),
  )
  const { on } = await import('../src/api/bridge')
  await import('../src/main')
  await tick()
  const triggerCheck = vi
    .mocked(on)
    .mock.calls.find(([name]) => name === 'check-update')?.[1]
  expect(triggerCheck).toBeTypeOf('function')
  triggerCheck?.(undefined)
  resolveCheck(null)
  await tick()
  expect(bridge.checkUpdate).toHaveBeenCalledTimes(1)
  expect(get('aside').hidden).toBe(false)
  expect(get('aside span').textContent).toContain('최신 버전')
})
