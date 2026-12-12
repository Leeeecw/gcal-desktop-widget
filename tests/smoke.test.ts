import { expect, it } from 'vitest'
import f from './fixtures/ipc.json'
import type {
  AuthState,
  AppErrorKind,
  CalendarEvent,
} from '../src/types/calendar'
it('keeps IPC enum casing and omits absent fields', () => {
  const statuses: AuthState['status'][] = [
    'needs_credentials',
    'signed_out',
    'signed_in',
    'expired',
  ]
  const kinds: AppErrorKind[] = [
    'auth_expired',
    'offline',
    'rate_limited',
    'invalid_credentials',
    'api_error',
  ]
  expect(f.statuses).toEqual(statuses)
  expect(f.errors).toEqual(kinds)
  const sample: CalendarEvent = f.event
  expect(sample.startDate).toBe('2026-12-12')
  expect(sample).not.toHaveProperty('endTime')
})
