import { it, expect, vi } from 'vitest'
import f from './fixtures/ipc.json'
import { SyncState, bannerFor, formatLocalTzOffset } from '../src/api/syncState'
import type {
  ApiErrorPayload,
  AuthState,
  CalendarEvent,
} from '../src/types/calendar'
const old = [f.event],
  fresh = [{ ...f.event, id: '2' }]
function deferred() {
  let finish!: (events: CalendarEvent[]) => void,
    fail!: (reason: unknown) => void
  const promise = new Promise<CalendarEvent[]>((a, b) => {
    finish = a
    fail = b
  })
  return { promise, finish, fail }
}
const signed = f.authState as AuthState
const dec = '2026-12',
  jan = '2027-01'
function setup() {
  const cache = deferred(),
    reads: ReturnType<typeof deferred>[] = []
  const reset = vi.fn()
  const changed = vi.fn()
  const sync = new SyncState(
    {
      cache: () => cache.promise,
      live: () => {
        const d = deferred()
        reads.push(d)
        return d.promise
      },
    },
    changed,
    reset,
  )
  sync.setAuth(signed)
  return { sync, reads, cache, reset, changed }
}
it('maps KST, EST, grant expiry and throttling', () => {
  for (const [n, s] of [
    [-540, '+09:00'],
    [300, '-05:00'],
  ] as const) {
    const d = new Date()
    d.getTimezoneOffset = () => n
    expect(formatLocalTzOffset(d)).toBe(s)
  }
  expect(bannerFor(f.expiredError as ApiErrorPayload)).toEqual({
    text: '로그인이 만료되었습니다 (7일 테스트 제한 또는 권한 취소).',
    actionLabel: '다시 로그인',
  })
  expect(bannerFor({ kind: 'rate_limited', message: '' }).text).toContain(
    '한도',
  )
})
it('ignores late results, errors, finally and cache even on return', async () => {
  const { sync, reads, cache } = setup()
  const a = sync.load(dec),
    b = sync.load(jan),
    c = sync.load(dec)
  reads[0].finish(old)
  reads[1].fail({ kind: 'offline' })
  await Promise.all([a, b])
  expect(sync.loading).toBe(true)
  expect(sync.events).toEqual([])
  expect(sync.issue).toBeNull()
  reads[2].finish([])
  await c
  cache.finish(old)
  await Promise.resolve()
  expect(sync.events).toEqual([])
  expect(sync.loading).toBe(false)
})
it('allows only matching offline events, scrubs UI on retirement and ignores A after B', async () => {
  const { sync, reads, cache, reset } = setup()
  const a = sync.load(dec)
  cache.finish(old)
  reads[0].fail({ kind: 'offline' })
  await a
  expect(sync.events).toEqual(old)
  expect(sync.readOnly).toBe(true)
  const late = sync.load(jan)
  expect(sync.events).toEqual([])
  sync.setAuth({ status: 'signed_out' })
  expect(reset).toHaveBeenCalled()
  sync.setAuth({ ...signed, sessionId: 'B' })
  const b = sync.load(jan)
  reads[2].finish(fresh)
  await b
  reads[1].finish(old)
  await late
  expect(sync.events).toEqual(fresh)
})
it('coalesces timers and refreshes the current month after save', async () => {
  const { sync, reads } = setup()
  const initial = sync.load(dec)
  reads[0].finish(old)
  await initial
  reads.shift()
  const first = sync.load(dec, 'timer')
  await sync.load(dec, 'timer')
  expect(reads.length).toBe(1)
  const op = deferred()
  const save = sync.write(() => op.promise)
  const second = sync.load(jan)
  op.finish([])
  await save
  expect(reads.length).toBe(3)
  reads[2].finish(fresh)
  reads[1].finish(old)
  reads[0].finish(old)
  await Promise.all([first, second])
  expect(sync.events).toEqual(fresh)
  expect(sync.month).toBe(jan)
})
it('notifies listeners to stop the spinner if a write cancels an in-flight load and then fails', async () => {
  const { sync, reads, changed } = setup()
  const initial = sync.load(dec)
  reads[0].finish(old)
  await initial
  const loadingAtChange: boolean[] = []
  changed.mockImplementation(() => loadingAtChange.push(sync.loading))
  const refresh = sync.load(dec, 'timer')
  expect(loadingAtChange.at(-1)).toBe(true)
  await expect(
    sync.write(() => Promise.reject({ kind: 'api_error', message: 'bad' })),
  ).rejects.toMatchObject({ kind: 'api_error' })
  reads[1].finish(old)
  await refresh
  expect(loadingAtChange.at(-1)).toBe(false)
})
