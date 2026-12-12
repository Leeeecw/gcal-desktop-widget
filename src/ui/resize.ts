import { isTauri } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'

export const directions = [
  'North',
  'NorthEast',
  'East',
  'SouthEast',
  'South',
  'SouthWest',
  'West',
  'NorthWest',
] as const

export async function beginResize(
  event: PointerEvent,
  direction: (typeof directions)[number],
  locked: boolean,
  modalOpen: boolean,
): Promise<void> {
  if (
    locked ||
    modalOpen ||
    !event.isPrimary ||
    event.button !== 0 ||
    !isTauri()
  )
    return
  event.preventDefault()
  event.stopPropagation()
  await getCurrentWindow().startResizeDragging(direction)
}
export function bindResize(locked: () => boolean, failed: () => void) {
  directions.forEach((dir, i) => {
    const handle = document.createElement('div')
    handle.className = 'handle ' + dir
    handle.style.cursor = ['ns', 'nesw', 'ew', 'nwse'][i % 4] + '-resize'
    handle.addEventListener('pointerdown', (ev) => {
      void beginResize(
        ev,
        dir,
        locked(),
        !!document.querySelector('dialog[open]'),
      ).catch(failed)
    })
    document.body.append(handle)
  })
}
