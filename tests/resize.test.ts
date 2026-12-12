import { expect, it, vi } from 'vitest'
import { beginResize, directions } from '../src/ui/resize'
const resize = vi.hoisted(() => vi.fn())
vi.mock('@tauri-apps/api/core', () => ({ isTauri: () => true }))
vi.mock('@tauri-apps/api/window', () => ({
  getCurrentWindow: () => ({ startResizeDragging: resize }),
}))
it('dispatches the eight native drags only for an unlocked primary pointer', async () => {
  const e = {
    button: 0,
    isPrimary: true,
    preventDefault: vi.fn(),
    stopPropagation: vi.fn(),
  } as unknown as PointerEvent
  for (const dir of directions) {
    await beginResize(e, dir, true, false)
    await beginResize(e, dir, false, true)
    await beginResize(
      { ...e, isPrimary: false } as PointerEvent,
      dir,
      false,
      false,
    )
    await beginResize({ ...e, button: 2 } as PointerEvent, dir, false, false)
    await beginResize(e, dir, false, false)
  }
  expect(resize.mock.calls).toEqual(directions.map((d) => [d]))
  expect(resize).toHaveBeenCalledTimes(8)
})
