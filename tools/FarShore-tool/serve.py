#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""FarShore-tool 本地编译服务（Python 标准库，零依赖）。

浏览器不能直接调用本机的 rustc，所以「编译」按钮需要一个本机小服务：
  · 只监听 127.0.0.1，不对外暴露，不联网
  · GET  /api/health    -> rustc 是否可用 + 版本
  · POST /api/compile   -> { code, run } 调 rustc 编译，可选运行，返回 stdout/stderr
  · GET  /...           -> 顺带把本目录的静态文件也 serve 出来（这样直接用 http 打开工具）

用法：
    python serve.py                 # 默认 8787，自动打开浏览器
    python serve.py 8888            # 换端口（页面加 ?port=8888）
    python serve.py 8787 --no-browser   # 不给浏览器，供自动化测试用
"""
import json
import mimetypes
import os
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import webbrowser
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import unquote, urlparse

ROOT = Path(__file__).resolve().parent
MAX_CODE = 200_000          # 防止误传巨型内容
COMPILE_TIMEOUT = 40        # rustc 超时（秒）
RUN_TIMEOUT = 6             # 生成程序的运行超时（秒）
NO_BROWSER = '--no-browser' in sys.argv


def _port():
    for a in sys.argv[1:]:
        if a.isdigit():
            return int(a)
    try:
        return int(os.environ.get('FARSHORE_PORT', '8787'))
    except ValueError:
        return 8787


PORT = _port()


def dec(b):
    """子进程输出按 UTF-8 解码（Rust println! 输出的是 UTF-8 字节）。"""
    if b is None:
        return ''
    if isinstance(b, str):
        return b
    try:
        return b.decode('utf-8')
    except UnicodeDecodeError:
        return b.decode('utf-8', errors='replace')


def rustc_version():
    exe = shutil.which('rustc')
    if not exe:
        return None, ''
    try:
        p = subprocess.run([exe, '--version'], capture_output=True, timeout=8)
        return exe, dec(p.stdout).strip() or dec(p.stderr).strip()
    except Exception as e:
        return exe, 'rustc --version 调用失败：' + str(e)


class Handler(BaseHTTPRequestHandler):
    protocol_version = 'HTTP/1.1'
    server_version = 'FarShoreTool/1.0'

    # 静音默认访问日志，避免刷屏；真出错才打印
    def log_message(self, fmt, *args):
        pass

    def _cors(self):
        self.send_header('Access-Control-Allow-Origin', '*')
        self.send_header('Access-Control-Allow-Methods', 'GET, POST, OPTIONS')
        self.send_header('Access-Control-Allow-Headers', 'Content-Type')
        self.send_header('Cache-Control', 'no-store')

    def _json(self, obj, code=200):
        data = json.dumps(obj, ensure_ascii=False).encode('utf-8')
        self.send_response(code)
        self.send_header('Content-Type', 'application/json; charset=utf-8')
        self.send_header('Content-Length', str(len(data)))
        self._cors()
        self.end_headers()
        self.wfile.write(data)

    def _bytes(self, data, ctype, code=200):
        self.send_response(code)
        self.send_header('Content-Type', ctype)
        self.send_header('Content-Length', str(len(data)))
        self._cors()
        self.end_headers()
        self.wfile.write(data)

    def do_OPTIONS(self):
        self.send_response(204)
        self.send_header('Content-Length', '0')
        self._cors()
        self.end_headers()

    def do_GET(self):
        path = urlparse(self.path).path
        if path == '/api/health':
            exe, ver = rustc_version()
            self._json({
                'ok': True,
                'rustcFound': bool(exe),
                'rustc': ver,
                'port': PORT,
                'python': sys.version.split()[0]
            })
            return
        self._static(path)

    def _static(self, path):
        rel = unquote(path.lstrip('/')) or 'index.html'
        # 阻止目录穿越 / 读取隐藏目录
        if any(part.startswith('.') for part in Path(rel).parts):
            return self._bytes(b'forbidden', 'text/plain; charset=utf-8', 403)
        target = (ROOT / rel).resolve()
        root = ROOT.resolve()
        if not (target == root or root in target.parents):
            return self._bytes(b'forbidden', 'text/plain; charset=utf-8', 403)
        if not target.is_file():
            return self._bytes(b'not found', 'text/plain; charset=utf-8', 404)
        ctype = mimetypes.guess_type(target.name)[0] or 'application/octet-stream'
        if ctype.startswith('text/') or ctype in ('application/javascript', 'application/json'):
            ctype += '; charset=utf-8'
        try:
            self._bytes(target.read_bytes(), ctype)
        except OSError as e:
            self._bytes(('读取失败：' + str(e)).encode('utf-8'),
                        'text/plain; charset=utf-8', 500)

    def do_POST(self):
        if urlparse(self.path).path != '/api/compile':
            return self._json({'ok': False, 'error': '未知接口'}, 404)
        try:
            length = int(self.headers.get('Content-Length', '0'))
        except ValueError:
            length = 0
        if length <= 0 or length > MAX_CODE * 4:
            return self._json({'ok': False, 'error': '请求体为空或过大'}, 400)
        try:
            body = json.loads(self.rfile.read(length).decode('utf-8'))
        except Exception as e:
            return self._json({'ok': False, 'error': '请求不是合法 JSON：' + str(e)}, 400)

        code = body.get('code', '')
        if not isinstance(code, str) or not code.strip():
            return self._json({'ok': False, 'error': '没有拿到 Rust 源码（code 为空）'}, 400)
        if len(code) > MAX_CODE:
            return self._json({'ok': False, 'error': '源码超过长度上限'}, 400)
        want_run = bool(body.get('run', True))
        self._json(self._compile(code, want_run))

    def _compile(self, code, want_run):
        t0 = time.time()
        exe, ver = rustc_version()
        if not exe:
            return {
                'ok': False, 'error': '本机没找到 rustc。请先安装 Rust 工具链（rustup），或把 rustc 加进 PATH。',
                'rustc': ver, 'ms': int((time.time() - t0) * 1000),
                'compile': {'ok': False, 'exitCode': -1, 'stdout': '', 'stderr': 'rustc not found'},
                'run': None
            }

        exe_name = 'generated.exe' if os.name == 'nt' else 'generated'
        result = {
            'ok': False, 'rustc': ver, 'ms': 0,
            'compile': {'ok': False, 'exitCode': -1, 'stdout': '', 'stderr': '', 'timedOut': False},
            'run': None
        }
        with tempfile.TemporaryDirectory(prefix='farshore-compile-') as d:
            src = Path(d) / 'generated.rs'
            out = Path(d) / exe_name
            try:
                src.write_text(code, encoding='utf-8')
            except OSError as e:
                result['compile']['stderr'] = '写临时源码失败：' + str(e)
                result['ms'] = int((time.time() - t0) * 1000)
                return result

            # ① 编译
            try:
                p = subprocess.run(
                    [exe, '--edition', '2021', '-o', str(out), str(src)],
                    capture_output=True, timeout=COMPILE_TIMEOUT, cwd=d
                )
                c = result['compile']
                c['exitCode'] = p.returncode
                c['stdout'] = dec(p.stdout)
                c['stderr'] = dec(p.stderr)
                c['ok'] = (p.returncode == 0)
            except subprocess.TimeoutExpired:
                c = result['compile']
                c['timedOut'] = True
                c['stderr'] = '编译超过 ' + str(COMPILE_TIMEOUT) + ' 秒，已中止'
            except Exception as e:
                result['compile']['stderr'] = '启动 rustc 失败：' + str(e)

            # ② 运行（可选，且必须编译通过）
            if result['compile']['ok'] and want_run:
                r = {'ok': False, 'exitCode': -1, 'stdout': '', 'stderr': '', 'timedOut': False}
                result['run'] = r
                try:
                    p2 = subprocess.run([str(out)], capture_output=True,
                                        timeout=RUN_TIMEOUT, cwd=d)
                    r['exitCode'] = p2.returncode
                    r['stdout'] = dec(p2.stdout)
                    r['stderr'] = dec(p2.stderr)
                    r['ok'] = (p2.returncode == 0)
                except subprocess.TimeoutExpired:
                    r['timedOut'] = True
                    r['stderr'] = '程序运行超过 ' + str(RUN_TIMEOUT) + ' 秒，已中止'
                except Exception as e:
                    r['stderr'] = '启动程序失败：' + str(e)

        result['ok'] = result['compile']['ok'] and (not want_run or bool(result['run'] and result['run']['ok']))
        result['ms'] = int((time.time() - t0) * 1000)
        return result


def main():
    srv = ThreadingHTTPServer(('127.0.0.1', PORT), Handler)
    url = 'http://127.0.0.1:%d/' % PORT
    exe, ver = rustc_version()
    print('FarShore-tool 编译服务已启动：' + url)
    print('  监听地址：127.0.0.1:%d（仅本机）' % PORT)
    print('  rustc   ：' + (ver if exe else '未找到！编译按钮会提示安装 Rust 工具链'))
    print('  静态目录：' + str(ROOT))
    print('  停止服务：Ctrl+C')
    if not NO_BROWSER:
        threading.Timer(0.5, lambda: webbrowser.open(url)).start()
    try:
        srv.serve_forever()
    except KeyboardInterrupt:
        print('\n已停止。')
    finally:
        srv.server_close()


if __name__ == '__main__':
    main()
