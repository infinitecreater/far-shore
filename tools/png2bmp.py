"""把 ImageGen 生成的 PNG 图标转成 GDI 可直接加载的 24-bit BMP。
纯 Python 标准库实现（本机无 PIL）：解析 PNG -> 反 filter -> 裁掉水印 -> 缩放 -> 写 BMP。
用法: python tools/png2bmp.py
"""
import os
import struct
import zlib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
RAW = os.path.join(ROOT, "assets", "icons", "raw")
OUT = os.path.join(ROOT, "assets", "icons")

# 生成顺序 -> 游戏功能页
MAP = [
    ("13-15-20", "overview"),
    ("13-15-37", "farm"),
    ("13-15-53", "ranch"),
    ("13-16-13", "industry"),
    ("13-16-38", "bio"),
    ("13-16-55", "inventory"),
    ("13-17-12", "log"),
]
ICON_PX = 64  # 输出尺寸


def paeth(a, b, c):
    p = a + b - c
    pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
    if pa <= pb and pa <= pc:
        return a
    if pb <= pc:
        return b
    return c


def decode_png(path):
    d = open(path, "rb").read()
    assert d[:8] == b"\x89PNG\r\n\x1a\n", "not png"
    pos, idat, w = 8, b"", 0
    h = 0
    bitd = ctype = 0
    while pos + 8 <= len(d):
        ln = struct.unpack_from(">I", d, pos)[0]
        typ = d[pos + 4:pos + 8]
        body = d[pos + 8:pos + 8 + ln]
        if typ == b"IHDR":
            w, h, bitd, ctype = struct.unpack_from(">IIBB", body, 0)
        elif typ == b"IDAT":
            idat += body
        elif typ == b"IEND":
            break
        pos += 12 + ln
    assert bitd == 8 and ctype in (2, 6), f"unsupported png bitd={bitd} ctype={ctype}"
    bpp = 4 if ctype == 6 else 3
    raw = zlib.decompress(idat)
    stride = w * bpp
    rows, prev, p = [], bytearray(stride), 0
    for _ in range(h):
        ft = raw[p]
        p += 1
        line = bytearray(raw[p:p + stride])
        p += stride
        for i in range(stride):
            a = line[i - bpp] if i >= bpp else 0
            b = prev[i]
            c = prev[i - bpp] if i >= bpp else 0
            if ft == 1:
                line[i] = (line[i] + a) & 0xFF
            elif ft == 2:
                line[i] = (line[i] + b) & 0xFF
            elif ft == 3:
                line[i] = (line[i] + (a + b) // 2) & 0xFF
            elif ft == 4:
                line[i] = (line[i] + paeth(a, b, c)) & 0xFF
        rows.append(line)
        prev = line
    return w, h, bpp, rows


def crop_scale(w, h, bpp, rows, size):
    """裁掉底部 ~11% 的水印，取正中正方形，缩放到 size×size。"""
    ch = int(h * 0.88)
    side = min(w, ch)
    x0 = (w - side) // 2
    y0 = 0
    out = bytearray(size * size * 3)
    for oy in range(size):
        sy = y0 + side * oy // size
        for ox in range(size):
            sx = x0 + side * ox // size
            si = sx * bpp
            di = (oy * size + ox) * 3
            # RGB (忽略 alpha，图标背景本就不透明)
            out[di] = rows[sy][si + 2]      # R
            out[di + 1] = rows[sy][si + 1]  # G
            out[di + 2] = rows[sy][si]      # B
    return out


def write_bmp(path, size, rgb):
    """标准 24-bit BMP（底向上，正 height），GDI LoadImageW 兼容。"""
    row = size * 3
    pad = (-row) % 4
    pix = bytearray()
    for y in range(size - 1, -1, -1):  # 底向上：最后一行先写
        pix += rgb[y * row:(y + 1) * row]
        pix += b"\x00" * pad
    fsz = 54 + len(pix)
    hdr = b"BM" + struct.pack("<IHHI", fsz, 0, 0, 54)
    dib = struct.pack("<IiiHHIIiiII", 40, size, size, 1, 24, 0, len(pix), 0, 0, 0, 0)
    open(path, "wb").write(hdr + dib + pix)


def main():
    files = sorted(f for f in os.listdir(RAW) if f.endswith(".png"))
    os.makedirs(OUT, exist_ok=True)
    for stamp, name in MAP:
        match = [f for f in files if stamp in f]
        if not match:
            print("MISS", stamp)
            continue
        w, h, bpp, rows = decode_png(os.path.join(RAW, match[0]))
        rgb = crop_scale(w, h, bpp, rows, ICON_PX)
        dst = os.path.join(OUT, name + ".bmp")
        write_bmp(dst, ICON_PX, rgb)
        print(f"{name:10s} <- {match[0]}  ({w}x{h} -> {ICON_PX}x{ICON_PX})")


if __name__ == "__main__":
    main()
