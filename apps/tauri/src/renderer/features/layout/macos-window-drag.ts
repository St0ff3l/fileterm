import { PhysicalPosition, type Window as DesktopWindow } from '@tauri-apps/api/window'

export function dragMacWindow(desktopWindow: DesktopWindow, start: MouseEvent) {
  const scale = window.devicePixelRatio || 1
  let origin: PhysicalPosition | undefined
  let pointer = start
  let lastPointer = start
  let frame = 0
  let dragging = false

  function move() {
    frame = 0
    if (!origin || (pointer.screenX === lastPointer.screenX && pointer.screenY === lastPointer.screenY)) return
    lastPointer = pointer
    const x = origin.x + Math.round((pointer.screenX - start.screenX) * scale)
    const y = origin.y + Math.round((pointer.screenY - start.screenY) * scale)
    void desktopWindow.setPosition(new PhysicalPosition(x, y)).catch(() => undefined)
  }

  function track(event: MouseEvent) {
    if (!dragging) {
      if (Math.hypot(event.screenX - start.screenX, event.screenY - start.screenY) < 3) return
      dragging = true
    }
    pointer = event
    if (!frame) frame = requestAnimationFrame(move)
  }

  function stop() {
    cancelAnimationFrame(frame)
    move()
    window.removeEventListener('mousemove', track)
    window.removeEventListener('mouseup', stop)
    window.removeEventListener('blur', stop)
  }

  window.addEventListener('mousemove', track)
  window.addEventListener('mouseup', stop)
  window.addEventListener('blur', stop)
  void desktopWindow
    .outerPosition()
    .then((position) => {
      origin = position
      if (!frame) move()
    })
    .catch(stop)
}
