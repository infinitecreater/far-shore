#!/usr/bin/env python3
"""用 ctypes + GDI 截取游戏窗口，保存为 BMP（无需 Pillow）。"""
import ctypes
from ctypes import wintypes
import struct, sys, os

u = ctypes.windll.user32
g = ctypes.windll.gdi32

class RECT(ctypes.Structure):
    _fields_ = [("left", wintypes.LONG), ("top", wintypes.LONG),
                ("right", wintypes.LONG), ("bottom", wintypes.LONG)]

def find_window(title_part):
    found = []
    CB = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    def cb(hwnd, _):
        n = u.GetWindowTextLengthW(hwnd)
        if n:
            buf = ctypes.create_unicode_buffer(n + 1)
            u.GetWindowTextW(hwnd, buf, n + 1)
            if title_part in buf.value:
                found.append((hwnd, buf.value))
        return True
    u.EnumWindows(CB(cb), 0)
    return found

def save_bmp(hdc, w, h, path):
    # DIB section
    bmi = ctypes.create_string_buffer(40)
    struct.pack_into("<IiiHHIIiiII", bmi, 0, 40, w, h, 1, 24, 0, 0, 0, 0, 0, 0)
    bits = ctypes.c_void_p()
    hbmp = g.CreateDIBSection(hdc, bmi, 0, ctypes.byref(bits), None, 0)
    memdc = g.CreateCompatibleDC(hdc)
    old = g.SelectObject(memdc, hbmp)
    g.BitBlt(memdc, 0, 0, w, h, hdc, 0, 0, 0x00CC0020)
    # read pixels bottom-up
    stride = ((w * 3 + 3) // 4) * 4
    buf = ctypes.create_string_buffer(stride * h)
    ctypes.memmove(buf, bits, stride * h)
    g.SelectObject(memdc, old)
    g.DeleteDC(memdc)
    g.DeleteObject(hbmp)
    # BMP file
    hdr = b"BM" + struct.pack("<IHHI", 14 + 40 + len(buf), 0, 0, 14 + 40)
    dib = struct.pack("<IiiHHIIiiII", 40, w, h, 1, 24, 0, len(buf), 0, 0, 0, 0)
    with open(path, "wb") as f:
        f.write(hdr + dib + buf.raw)
    return path

def main():
    wins = find_window("FAR SHORE")
    if not wins:
        print("window not found"); return
    hwnd, title = wins[0]
    r = RECT(); u.GetWindowRect(hwnd, ctypes.byref(r))
    w, h = r.right - r.left, r.bottom - r.top
    print(f"window: {title} {w}x{h}")
    # 用 PrintWindow 抓纯窗口内容（GetWindowDC 会包含重叠的其他窗口）
    screen_dc = u.GetDC(0)
    memdc = g.CreateCompatibleDC(screen_dc)
    bmi = ctypes.create_string_buffer(40)
    struct.pack_into("<IiiHHIIiiII", bmi, 0, 40, w, h, 1, 24, 0, 0, 0, 0, 0, 0)
    bits = ctypes.c_void_p()
    hbmp = g.CreateDIBSection(screen_dc, bmi, 0, ctypes.byref(bits), None, 0)
    old = g.SelectObject(memdc, hbmp)
    ok = u.PrintWindow(hwnd, memdc, 0)
    print(f"PrintWindow ok={ok}")
    # 提取像素（底向上）
    stride = ((w * 3 + 3) // 4) * 4
    buf = ctypes.create_string_buffer(stride * h)
    ctypes.memmove(buf, bits, stride * h)
    g.SelectObject(memdc, old)
    g.DeleteObject(hbmp)
    g.DeleteDC(memdc)
    u.ReleaseDC(0, screen_dc)
    # 写 BMP（DIB 本身是底向上，用正高度）
    hdr = b"BM" + struct.pack("<IHHI", 14 + 40 + len(buf), 0, 0, 14 + 40)
    dib = struct.pack("<IiiHHIIiiII", 40, w, h, 1, 24, 0, len(buf), 0, 0, 0, 0)
    out = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "out", "game-screenshot.bmp")
    os.makedirs(os.path.dirname(out), exist_ok=True)
    with open(out, "wb") as f:
        f.write(hdr + dib + buf.raw)
    print(f"saved: {out}")

if __name__ == "__main__":
    main()
