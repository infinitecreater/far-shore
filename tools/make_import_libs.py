#!/usr/bin/env python3
"""从系统 DLL 的 PE 导出表生成 .def 与 .lib（供 rust-lld 使用）。
环境无 Windows SDK，但系统 DLL 齐全；lld 可用 /def: 生成 import lib。
仅本地构建辅助，不参与游戏逻辑。"""
import os
import struct
import subprocess
import sys

SYS = r"C:\Windows\System32"
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "implibs")
DLLS = ["kernel32", "ntdll", "userenv", "ws2_32", "dbghelp", "synchronization",
        "msvcrt", "advapi32", "shell32", "ole32", "bcrypt", "crypt32",
        "kernelbase", "ucrtbase", "vcruntime140",
        "user32", "gdi32", "winmm", "msimg32", "imm32", "bcryptprimitives"]


def pe_exports(path):
    with open(path, "rb") as f:
        data = f.read()
    if data[:2] != b"MZ":
        return []
    e_lfanew = struct.unpack_from("<I", data, 0x3C)[0]
    if data[e_lfanew:e_lfanew + 4] != b"PE\0\0":
        return []
    coff = e_lfanew + 4
    num_sections = struct.unpack_from("<H", data, coff + 2)[0]
    opt_size = struct.unpack_from("<H", data, coff + 16)[0]
    opt = coff + 20
    magic = struct.unpack_from("<H", data, opt)[0]
    if magic == 0x20B:  # PE32+
        exp_rva = struct.unpack_from("<I", data, opt + 112)[0]
    else:
        exp_rva = struct.unpack_from("<I", data, opt + 96)[0]
    if exp_rva == 0:
        return []
    sections = []
    sec = opt + opt_size
    for _ in range(num_sections):
        name = data[sec:sec + 8].rstrip(b"\0").decode("ascii", "ignore")
        vsize, vaddr, rawsize, rawptr = struct.unpack_from("<IIII", data, sec + 8)
        sections.append((name, vaddr, vsize, rawptr, rawsize))
        sec += 40

    def rva_to_off(rva):
        for _, vaddr, vsize, rawptr, rawsize in sections:
            if vaddr <= rva < vaddr + max(vsize, rawsize):
                return rawptr + (rva - vaddr)
        return None

    off = rva_to_off(exp_rva)
    if off is None:
        return []
    characteristics, timestamp, maj, minr, name_rva, base, nfunc, nnames = struct.unpack_from(
        "<IIHHIIII", data, off)
    names_off = rva_to_off(struct.unpack_from("<I", data, off + 32)[0])
    if names_off is None:
        return []
    names = []
    for i in range(nnames):
        nrva = struct.unpack_from("<I", data, names_off + i * 4)[0]
        noff = rva_to_off(nrva)
        if noff is None:
            continue
        end = data.find(b"\0", noff)
        try:
            names.append(data[noff:end].decode("ascii"))
        except UnicodeDecodeError:
            pass
    return names


def find_lld():
    home = os.path.expanduser("~")
    base = os.path.join(home, ".rustup", "toolchains")
    for d in os.listdir(base):
        candidate = os.path.join(
            base, d, "lib", "rustlib", "x86_64-pc-windows-msvc", "bin", "rust-lld.exe")
        if os.path.exists(candidate):
            return candidate
    raise RuntimeError("rust-lld.exe not found")


def main():
    os.makedirs(OUT, exist_ok=True)
    lld = find_lld()
    total = 0
    for dll in DLLS:
        path = os.path.join(SYS, dll + ".dll")
        if not os.path.exists(path):
            print(f"skip {dll}: no dll", file=sys.stderr)
            continue
        names = pe_exports(path)
        defpath = os.path.join(OUT, dll + ".def")
        with open(defpath, "w", encoding="ascii") as f:
            f.write(f"LIBRARY {dll}.dll\nEXPORTS\n")
            for n in names:
                # 处理含特殊字符的导出名（用引号）
                if all(c.isalnum() or c in "_?@$" for c in n):
                    f.write(f"    {n}\n")
                else:
                    f.write(f'    "{n}"\n')
        libpath = os.path.join(OUT, dll + ".lib")
        subprocess.run([lld, "-flavor", "link", f"/def:{defpath}",
                        f"/out:{libpath}", "/machine:x64"], check=True)
        total += len(names)
        print(f"{dll}: {len(names)} exports -> {libpath}")
    print(f"TOTAL exports: {total}")


if __name__ == "__main__":
    main()
