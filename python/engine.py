"""Python 3 lifecycle for a single active location."""
import Core
import Tanita2

location = None
cursor = None
buttons = ()


def on_init(parent_hwnd=None):
    global location
    if location is not None:
        raise RuntimeError("location already active")
    location = Tanita2.Location()
    Core.timer.reset()
    return location


def on_frame(dt, just_redraw, cursor_position, mouse_buttons):
    global cursor, buttons
    if location is None:
        raise RuntimeError("engine not initialized")
    cursor, buttons = cursor_position, tuple(mouse_buttons)
    if not just_redraw:
        Tanita2.session.begin_frame()
        Core.timer.update(dt)
        location.on_update(dt)
        Tanita2.session.advance(dt)


def on_keypress(keycode):
    return Core.messages.send_all("KeyPress", keycode)


def on_cleanup():
    global location
    if location is not None:
        location._release()
        location = None
    Core.messages.clear()
    Core.timer.reset()


def on_reload():
    on_cleanup()
    return on_init()
