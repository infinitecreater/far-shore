"""模拟鼠标悬停在标签上，截图验证 hover 重绘是否有渲染错误。"""
import ctypes, time, os, subprocess
from ctypes import wintypes

u = ctypes.windll.user32

class RECT(ctypes.Structure):
    _fields_ = [("left", wintypes.LONG), ("top", wintypes.LONG),
                ("right", wintypes.LONG), ("bottom", wintypes.LONG)]

CB = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
found = []
def cb(hwnd, _):
    n = u.GetWindowTextLengthW(hwnd)
    if n:
        buf = ctypes.create_unicode_buffer(n + 1)
        u.GetWindowTextW(hwnd, buf, n + 1)
        if "FAR SHORE" in buf.value:
            found.append(hwnd)
    return True
u.EnumWindows(CB(cb), 0)
if not found:
    print("window not found"); raise SystemExit
hwnd = found[0]
r = RECT(); u.GetWindowRect(hwnd, ctypes.byref(r))
print(f"window rect L={r.left} T={r.top} R={r.right} B={r.bottom}")

# 依次把鼠标移到几个标签中央（相对窗口客户区）。标签: x=24+i*118, y=TOP_H+4=80, w=112,h=34
# 屏幕坐标 = 窗口左上角 + 客户区偏移(标题栏约 31px)
def move_and_shot(cx, cy, name):
    sx, sy = r.left + cx, r.top + cy + 31
    u.SetCursorPos(sx, sy)
    time.sleep(0.4)
    subprocess.run(["python", os.path.join(os.path.dirname(__file__), "screenshot.py")], check=False)
    dst = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "out", name)
    src = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "out", "game-screenshot.bmp")
    if os.path.exists(src):
        os.replace(src, dst)
    print(f"hover at ({cx},{cy}) -> {name}")

# 总览标签(i=0) x≈24+56=80, y≈80+17=97; 农业(i=1) x≈198
move_and_shot(80, 97, "hover-overview.bmp")
move_and_shot(198, 97, "hover-farm.bmp")
# 移出窗口
u.SetCursorPos(r.right + 50, r.bottom + 50)
time.sleep(0.3)
