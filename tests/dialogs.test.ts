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
  auth: vi.fn(),
  prefs: vi.fn(),
  remove: vi.fn(),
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
})
async function openDay() {
  await import('../src/main')
  await tick()
  get('[title="' + date + '"]').click()
}
async function edit() {
  await openDay()
  get('.entry').click()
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
  get('.entry').click()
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
