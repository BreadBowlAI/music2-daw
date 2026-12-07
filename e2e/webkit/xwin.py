#!/usr/bin/env python3
# In short: the WebKit suites' hand on an X display (minibrowser.mjs; e2e/README.md, "WebKit and
# Firefox"): it hides and shows a program's windows, and moves, clicks and types as a person would
# (XTest), on the invisible screen the suite started. No window manager runs there.
#   DISPLAY=:N python3 -I xwin.py hide <pid>        unmaps every top-level window of that program
#                                                   (by _NET_WM_PID) and prints their ids
#   DISPLAY=:N python3 -I xwin.py show <id>...      maps those windows again
#   DISPLAY=:N python3 -I xwin.py raise <pid>       puts that program's top-level windows above the rest
#   DISPLAY=:N python3 -I xwin.py move <x> <y>      moves the pointer there (screen px)
#   DISPLAY=:N python3 -I xwin.py click <x> <y>     moves there and clicks the first button
#   DISPLAY=:N python3 -I xwin.py key <keysym>      presses and lets go of a key (an X keysym: a, Return)
# A hidden GTK window is iconified for GTK when no window manager names _NET_WM_STATE_HIDDEN, so
# WebKit's page is hidden, as a minimised window's is.
import ctypes, ctypes.util, sys

x = ctypes.cdll.LoadLibrary(ctypes.util.find_library("X11"))
t = ctypes.cdll.LoadLibrary(ctypes.util.find_library("Xtst"))
D, W = ctypes.c_void_p, ctypes.c_ulong
x.XOpenDisplay.restype = D
x.XOpenDisplay.argtypes = [ctypes.c_char_p]
x.XDefaultRootWindow.restype = W
x.XDefaultRootWindow.argtypes = [D]
x.XQueryTree.argtypes = [D, W, ctypes.POINTER(W), ctypes.POINTER(W), ctypes.POINTER(ctypes.POINTER(W)), ctypes.POINTER(ctypes.c_uint)]
x.XInternAtom.restype = W
x.XInternAtom.argtypes = [D, ctypes.c_char_p, ctypes.c_int]
x.XGetWindowProperty.argtypes = [D, W, W, ctypes.c_long, ctypes.c_long, ctypes.c_int, W, ctypes.POINTER(W), ctypes.POINTER(ctypes.c_int), ctypes.POINTER(ctypes.c_ulong), ctypes.POINTER(ctypes.c_ulong), ctypes.POINTER(ctypes.c_void_p)]
x.XMapWindow.argtypes = [D, W]
x.XRaiseWindow.argtypes = [D, W]
x.XUnmapWindow.argtypes = [D, W]
x.XFlush.argtypes = [D]
x.XSync.argtypes = [D, ctypes.c_int]
x.XStringToKeysym.restype = W
x.XStringToKeysym.argtypes = [ctypes.c_char_p]
x.XKeysymToKeycode.restype = ctypes.c_ubyte
x.XKeysymToKeycode.argtypes = [D, W]
t.XTestFakeMotionEvent.argtypes = [D, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_ulong]
t.XTestFakeButtonEvent.argtypes = [D, ctypes.c_uint, ctypes.c_int, ctypes.c_ulong]
t.XTestFakeKeyEvent.argtypes = [D, ctypes.c_uint, ctypes.c_int, ctypes.c_ulong]


class Attrs(ctypes.Structure):
    _fields_ = [("x", ctypes.c_int), ("y", ctypes.c_int), ("width", ctypes.c_int), ("height", ctypes.c_int), ("border_width", ctypes.c_int), ("depth", ctypes.c_int), ("visual", ctypes.c_void_p), ("root", W), ("class_", ctypes.c_int), ("bit_gravity", ctypes.c_int), ("win_gravity", ctypes.c_int), ("backing_store", ctypes.c_int), ("backing_planes", ctypes.c_ulong), ("backing_pixel", ctypes.c_ulong), ("save_under", ctypes.c_int), ("colormap", W), ("map_installed", ctypes.c_int), ("map_state", ctypes.c_int), ("all_event_masks", ctypes.c_long), ("your_event_mask", ctypes.c_long), ("do_not_propagate_mask", ctypes.c_long), ("override_redirect", ctypes.c_int), ("screen", ctypes.c_void_p)]


x.XGetWindowAttributes.argtypes = [D, W, ctypes.POINTER(Attrs)]
d = x.XOpenDisplay(None)
if not d:
    sys.exit("xwin: no X display (set DISPLAY)")
cmd, args = sys.argv[1], sys.argv[2:]


def pid_of(w):
    atom = x.XInternAtom(d, b"_NET_WM_PID", 1)
    if not atom:
        return None
    typ, fmt, n, after, data = W(), ctypes.c_int(), ctypes.c_ulong(), ctypes.c_ulong(), ctypes.c_void_p()
    if x.XGetWindowProperty(d, w, atom, 0, 1, 0, 0, ctypes.byref(typ), ctypes.byref(fmt), ctypes.byref(n), ctypes.byref(after), ctypes.byref(data)) != 0 or not n.value or not data.value:
        return None
    return ctypes.cast(data, ctypes.POINTER(ctypes.c_ulong))[0]


def shown_of(pid):
    r, p, kids, n = W(), W(), ctypes.POINTER(W)(), ctypes.c_uint()
    x.XQueryTree(d, x.XDefaultRootWindow(d), ctypes.byref(r), ctypes.byref(p), ctypes.byref(kids), ctypes.byref(n))
    out = []
    for i in range(n.value):
        a = Attrs()
        x.XGetWindowAttributes(d, kids[i], ctypes.byref(a))
        if a.map_state == 2 and not a.override_redirect and pid_of(kids[i]) == pid:
            out.append(kids[i])
    return out


if cmd == "hide":
    hid = shown_of(int(args[0]))
    for w in hid:
        x.XUnmapWindow(d, w)
    print(" ".join(str(w) for w in hid))
elif cmd == "raise":
    for w in shown_of(int(args[0])):
        x.XRaiseWindow(d, w)
elif cmd == "show":
    for w in args:
        x.XMapWindow(d, int(w))
elif cmd in ("move", "click"):
    px, py = int(args[0]), int(args[1])
    t.XTestFakeMotionEvent(d, -1, px, py, 0)
    if cmd == "click":
        x.XSync(d, 0)
        t.XTestFakeButtonEvent(d, 1, 1, 10)
        t.XTestFakeButtonEvent(d, 1, 0, 30)
elif cmd == "key":
    code = x.XKeysymToKeycode(d, x.XStringToKeysym(args[0].encode()))
    if not code:
        sys.exit(f"xwin: no key for {args[0]}")
    t.XTestFakeKeyEvent(d, code, 1, 0)
    t.XTestFakeKeyEvent(d, code, 0, 30)
else:
    sys.exit(f"xwin: no command {cmd}")
x.XSync(d, 0)
