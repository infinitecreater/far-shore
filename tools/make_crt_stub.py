#!/usr/bin/env python3
"""生成最小 COFF 对象：
  crtstart.obj     - EXE: mainCRTStartup -> main -> ExitProcess
  crtstart_dll.obj - DLL: _DllMainCRTStartup -> TRUE
并提供 _tls_index 与 MSVC type_info vftable 桩（本环境无 MSVC CRT 静态库）。"""
import os
import struct

HERE = os.path.dirname(os.path.abspath(__file__))


def build(out_name, text, syms, nreloc, relocs):
    sections = [(".text", text, 0x60000020), (".data", b"\0" * 16, 0xC0000040)]
    nsect = len(sections)
    text_hdr = 20 + 40 * nsect
    data_hdr = text_hdr + len(text)
    data_align = (data_hdr + 3) & ~3
    reloc_ptr = data_align + 16
    sym_ptr = reloc_ptr + nreloc * 10

    strtab = b""
    name_off = {}
    for name, _, _, _, _ in syms:
        name_off[name] = 4 + len(strtab)
        strtab += name.encode("ascii") + b"\0"
    strtab = struct.pack("<I", 4 + len(strtab)) + strtab

    symtab = b""
    for name, sect, val, typ, stor in syms:
        symtab += struct.pack("<II", 0, name_off[name])
        symtab += struct.pack("<IhHBB", val, sect, typ, stor, 0)

    def section(name, size, raw_ptr, rp, nr, chars):
        return (name.ljust(8, b"\0")[:8] +
                struct.pack("<IIIIIIHHI", 0, 0, size, raw_ptr, rp, 0, nr, 0, chars))

    hdr = struct.pack("<HHIIIHH", 0x8664, nsect, 0, sym_ptr, len(syms), 0, 0)
    secs = b"".join(section(n.encode(), s, p,
                       reloc_ptr if n == ".text" else 0,
                       nreloc if n == ".text" else 0, c)
                    for (n, s, p, c) in
                    [(".text", len(text), text_hdr, 0x60000020),
                     (".data", 16, data_align, 0xC0000040)])
    pad1 = b"\0" * (data_align - data_hdr)
    pad2 = b"\0" * (reloc_ptr - (data_align + 16))
    data = (hdr + secs + text + pad1 + b"\0" * 16 + pad2 + relocs + symtab + strtab)

    out = os.path.join(HERE, out_name)
    with open(out, "wb") as f:
        f.write(data)
    print(f"wrote {out} ({len(data)} bytes)")


COMMON = [
    ("_tls_index", 2, 0, 0x00, 2),
    ("??_7type_info@@6B@", 2, 4, 0x00, 2),
]

# EXE: sub rsp,40; call main; mov ecx,eax; call ExitProcess; ret
EXE_TEXT = bytes([
    0x48, 0x83, 0xEC, 0x28,
    0xE8, 0, 0, 0, 0,
    0x89, 0xC1,
    0xE8, 0, 0, 0, 0,
    0xC3,
])
EXE_SYMS = [
    ("mainCRTStartup", 1, 0, 0x20, 2),
    ("main",           0, 0, 0x00, 2),
    ("ExitProcess",    0, 0, 0x00, 2),
] + COMMON
EXE_RELOCS = struct.pack("<IIH", 5, 1, 4) + struct.pack("<IIH", 12, 2, 4)
build("crtstart.obj", EXE_TEXT, EXE_SYMS, 2, EXE_RELOCS)

# DLL: mov eax,1; ret  (DllMain returns TRUE)
DLL_TEXT = bytes([0xB8, 0x01, 0x00, 0x00, 0x00, 0xC3])
DLL_SYMS = [("_DllMainCRTStartup", 1, 0, 0x20, 2)] + COMMON
build("crtstart_dll.obj", DLL_TEXT, DLL_SYMS, 0, b"")
