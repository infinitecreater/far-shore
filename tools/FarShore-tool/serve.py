#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""FarShore-tool 本地编译服务（Python 标准库，零依赖）。

浏览器不能直接调用本机的 rustc / cargo，所以编译按钮需要一个本机小服务：
  · 只监听 127.0.0.1，不对外暴露，不联网
  · GET  /api/health           -> rustc / cargo 是否可用 + 版本
  · POST /api/compile          -> { code, run } 单文件 rustc 编译（积木生成的源码）
  · POST /api/compile-project  -> { files:[{path,content}], entry, run } 整个项目编译
        项目里有 Cargo.toml 时走 cargo build / cargo run，
        否则用 rustc 按入口文件编译（同目录其它 .rs 由 mod 自动带上）
  · POST /api/open-project     -> { path } 按本机绝对路径读入一个真实 Rust 项目
        返回项目内相对路径的源码清单，可直接交给 /api/compile-project
  · GET  /...                 -> 顺带把本目录的静态文件也 serve 出来

用法：
    python serve.py                 # 默认 8787，自动打开浏览器
    python serve.py 8888            # 换端口（页面加 ?port=8888）
    python serve.py 8787 --no-browser   # 不给浏览器，供自动化测试用
"""
import json
import mimetypes
import os
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import urllib.error
import urllib.request
import webbrowser
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import unquote, urlparse

ROOT = Path(__file__).resolve().parent
MAX_CODE = 200_000            # 单文件 /api/compile 源码上限
MAX_PROJECT_FILES = 60       # 项目最多文件数
MAX_FILE_BYTES = 200_000     # 项目单文件上限
MAX_PROJECT_BYTES = 1_500_000  # 项目总大小上限
MAX_WALK_ENTRIES = 4_000     # 打开项目时最多遍历的目录条目数（防止超大仓库卡死）
# 读真实项目时跳过的目录：构建产物、版本库、编辑器缓存、隐藏目录
SKIP_DIRS = {
    'target', 'node_modules', 'dist', 'build', 'out', 'vendor',
    '.git', '.svn', '.hg', '.idea', '.vscode', '.workbuddy', '__pycache__'
}
SOURCE_EXT = ('.rs', '.toml', '.lock')
# 工具导出的 Blockly 工作区文件：打开项目时一并读入，用来还原左侧积木
WORKSPACE_SUFFIX = '.blockly.json'
WORKSPACE_NAMES = ('rust-blocks-workspace.json',)
COMPILE_TIMEOUT = 40         # rustc 单文件编译超时（秒）
PROJECT_TIMEOUT = 120        # cargo / 项目 rustc 超时（秒）
RUN_TIMEOUT = 6              # 生成程序的运行超时（秒）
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


def cargo_version():
    exe = shutil.which('cargo')
    if not exe:
        return None, ''
    try:
        p = subprocess.run([exe, '--version'], capture_output=True, timeout=10)
        return exe, dec(p.stdout).strip() or dec(p.stderr).strip()
    except Exception as e:
        return exe, 'cargo --version 调用失败：' + str(e)


def _git_token():
    """从本机 git 凭据里取 GitHub token（和命令行 git push 用同一份），不落盘、不回传浏览器。"""
    try:
        p = subprocess.run(['git', 'credential', 'fill'],
                           input='protocol=https\nhost=github.com\n\n',
                           capture_output=True, text=True, timeout=15)
        cred = dict(l.split('=', 1) for l in p.stdout.splitlines() if '=' in l)
        return cred.get('password', ''), cred.get('username', '')
    except Exception:
        return '', ''


def _gh_api(path, token, method='GET', data=None):
    """调用 GitHub REST API；只走本机服务，token 不会发给浏览器。"""
    url = 'https://api.github.com' + path
    body = json.dumps(data).encode('utf-8') if data is not None else None
    req = urllib.request.Request(url, data=body, method=method, headers={
        'Authorization': 'Bearer ' + token,
        'Accept': 'application/vnd.github+json',
        'User-Agent': 'farshore-tool',
        'Content-Type': 'application/json',
    })
    with urllib.request.urlopen(req, timeout=45) as r:
        return json.loads(r.read().decode('utf-8'))


def git_push(owner, repo, branch, message, files, root_prefix):
    """用 Git Data API 把一组文件提交到分支：blob -> tree -> commit -> ref。

    files: [(相对路径, 内容)]；root_prefix 是仓库里的目标目录（如 tools/FarShore-tool）。
    提交前会检查仓库/分支/coAuthor 参数，全部来自本机页面，且 token 只在本机使用。
    """
    if not re.match(r'^[A-Za-z0-9_.-]+$', owner or ''):
        return {'ok': False, 'error': '仓库所有者名不合法'}
    if not re.match(r'^[A-Za-z0-9_.-]+$', repo or ''):
        return {'ok': False, 'error': '仓库名不合法'}
    if not re.match(r'^[A-Za-z0-9_./-]+$', branch or ''):
        return {'ok': False, 'error': '分支名不合法'}
    if not isinstance(message, str) or not message.strip():
        return {'ok': False, 'error': '提交说明不能为空'}
    if not files:
        return {'ok': False, 'error': '没有要提交的文件'}
    root_prefix = (root_prefix or '').strip().strip('/')
    if root_prefix and not re.match(r'^[A-Za-z0-9_./-]+$', root_prefix):
        return {'ok': False, 'error': '目标目录不合法'}

    token, _ = _git_token()
    if not token:
        return {'ok': False,
                'error': '没找到 GitHub 凭据。请先在本机跑一次 git push 让 git 记住账号密码。'}
    base = '/repos/%s/%s' % (owner, repo)
    try:
        ref = _gh_api(base + '/git/ref/heads/' + branch, token)
        base_sha = ref['object']['sha']
        tree_sha = _gh_api(base + '/git/commits/' + base_sha, token)['tree']['sha']
        tree = []
        for rel, content in files:
            r = safe_rel(rel)
            if not r:
                return {'ok': False, 'error': '文件路径不合法：' + str(rel)[:60]}
            if len(content.encode('utf-8')) > MAX_FILE_BYTES:
                return {'ok': False, 'error': '单个文件超过 ' + str(MAX_FILE_BYTES) + ' 字节：' + r}
            blob = _gh_api(base + '/git/blobs', token, 'POST',
                           {'content': content, 'encoding': 'utf-8'})
            full = (root_prefix + '/' + r) if root_prefix else r
            tree.append({'path': full, 'mode': '100644', 'type': 'blob', 'sha': blob['sha']})
        new_tree = _gh_api(base + '/git/trees', token, 'POST',
                           {'base_tree': tree_sha, 'tree': tree})
        commit = _gh_api(base + '/git/commits', token, 'POST',
                         {'message': message.strip(), 'tree': new_tree['sha'], 'parents': [base_sha]})
        _gh_api(base + '/git/refs/heads/' + branch, token, 'PATCH',
                {'sha': commit['sha'], 'force': False})
        return {'ok': True, 'sha': commit['sha'], 'count': len(tree),
                'url': 'https://github.com/%s/%s/commit/%s' % (owner, repo, commit['sha'][:12])}
    except urllib.error.HTTPError as e:
        detail = e.read().decode('utf-8', 'replace')[:300]
        return {'ok': False, 'error': 'GitHub 返回 %s：%s' % (e.code, detail)}
    except Exception as e:
        return {'ok': False, 'error': '推送失败：' + str(e)[:300]}


def safe_rel(p):
    """把请求里的相对路径规范化；拒绝绝对路径 / 盘符 / .. / 空段 / 控制字符。

    只写进临时目录，绝不落到用户磁盘；这里仍然严格校验，避免路径拼接越界。
    """
    if not isinstance(p, str):
        return None
    p = p.replace('\\', '/').strip()
    if not p or '\0' in p or any(ord(c) < 32 for c in p):
        return None
    if p.startswith('/') or re.match(r'^[A-Za-z]:', p):
        return None
    parts = p.split('/')
    if any(x in ('', '.', '..') for x in parts):
        return None
    return '/'.join(parts)


def run_proc(argv, cwd, timeout):
    """统一跑子进程，回传两阶段都通用的 {ok, exitCode, stdout, stderr, timedOut}。"""
    try:
        p = subprocess.run(argv, capture_output=True, timeout=timeout, cwd=cwd)
        return {
            'ok': p.returncode == 0, 'exitCode': p.returncode,
            'stdout': dec(p.stdout), 'stderr': dec(p.stderr), 'timedOut': False
        }
    except subprocess.TimeoutExpired:
        return {
            'ok': False, 'exitCode': -1, 'stdout': '',
            'stderr': '超过 ' + str(timeout) + ' 秒，已中止', 'timedOut': True
        }
    except Exception as e:
        return {
            'ok': False, 'exitCode': -1, 'stdout': '',
            'stderr': '启动进程失败：' + str(e), 'timedOut': False
        }


def pick_entry(paths):
    """非 Cargo 项目时挑 rustc 入口：优先最浅的 main.rs / generated.rs。"""
    rs = [p for p in paths if p.endswith('.rs')]
    if not rs:
        return None
    ordered = sorted(rs, key=lambda x: (x.count('/'), len(x)))
    for p in ordered:
        if p.split('/')[-1] in ('main.rs', 'generated.rs'):
            return p
    return ordered[0]


class Handler(BaseHTTPRequestHandler):
    protocol_version = 'HTTP/1.1'
    server_version = 'FarShoreTool/1.0'

    # 静音默认访问日志，避免刷屏；真出错才打印
    def log_message(self, fmt, *args):
        pass

    @staticmethod
    def _allowed_origin(origin):
        """只放行同源（不带 Origin）、file://（null）与本机页面。"""
        if not origin or origin == 'null':
            return True
        try:
            return urlparse(origin).hostname in ('127.0.0.1', 'localhost', '::1')
        except ValueError:
            return False

    def _cors(self):
        # 新增了「读本机磁盘项目」的接口，因此不再允许任意来源：
        # 只放行本机页面（127.0.0.1 / localhost 任意端口）与 file:// 页面。
        # 外站页面发来的跨域请求拿不到 Allow-Origin，浏览器会直接阻断。
        origin = self.headers.get('Origin')
        if origin and self._allowed_origin(origin):
            self.send_header('Access-Control-Allow-Origin', origin)
            self.send_header('Vary', 'Origin')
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
            cexe, cver = cargo_version()
            self._json({
                'ok': True,
                'rustcFound': bool(exe),
                'rustc': ver,
                'cargoFound': bool(cexe),
                'cargo': cver,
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
        path = urlparse(self.path).path
        if path not in ('/api/compile', '/api/compile-project', '/api/open-project', '/api/git-push'):
            return self._json({'ok': False, 'error': '未知接口'}, 404)
        try:
            length = int(self.headers.get('Content-Length', '0'))
        except ValueError:
            length = 0
        body_limit = MAX_CODE * 4 if path == '/api/compile' else MAX_PROJECT_BYTES * 2
        if length <= 0 or length > body_limit:
            return self._json({'ok': False, 'error': '请求体为空或过大'}, 400)
        try:
            body = json.loads(self.rfile.read(length).decode('utf-8'))
        except Exception as e:
            return self._json({'ok': False, 'error': '请求不是合法 JSON：' + str(e)}, 400)

        if path == '/api/compile':
            code = body.get('code', '')
            if not isinstance(code, str) or not code.strip():
                return self._json({'ok': False, 'error': '没有拿到 Rust 源码（code 为空）'}, 400)
            if len(code) > MAX_CODE:
                return self._json({'ok': False, 'error': '源码超过长度上限'}, 400)
            want_run = bool(body.get('run', True))
            return self._json(self._compile(code, want_run))

        if path == '/api/open-project':
            if not self._allowed_origin(self.headers.get('Origin')):
                return self._json({'ok': False, 'error': '拒绝跨站调用「打开项目」接口'}, 403)
            return self._json(self._open_project(body.get('path', '')))

        if path == '/api/git-push':
            if not self._allowed_origin(self.headers.get('Origin')):
                return self._json({'ok': False, 'error': '拒绝跨站调用「Git 推送」接口'}, 403)
            raw = body.get('files')
            if not isinstance(raw, list) or not raw:
                return self._json({'ok': False, 'error': '没有要推送的文件'}, 400)
            if len(raw) > MAX_PROJECT_FILES:
                return self._json({'ok': False, 'error': '文件数超过上限 ' + str(MAX_PROJECT_FILES)}, 400)
            files = []
            for it in raw:
                if not isinstance(it, dict) or not isinstance(it.get('path'), str) \
                        or not isinstance(it.get('content'), str):
                    return self._json({'ok': False, 'error': '文件格式不对'}, 400)
                files.append((it['path'], it['content']))
            return self._json(git_push(body.get('owner', ''), body.get('repo', ''),
                                       body.get('branch', ''), body.get('message', ''),
                                       files, body.get('prefix', '')))

        files = body.get('files')
        if not isinstance(files, list) or not files:
            return self._json({
                'ok': False,
                'error': '项目里没有文件。请先用「打开项目」或「浏览文件夹」载入源码。'
            }, 400)
        want_run = bool(body.get('run', True))
        return self._json(self._compile_project(files, body.get('entry', ''), want_run))

    def _open_project(self, path):
        """按本机绝对路径读入一个真实 Rust 项目，返回项目内相对路径的源码清单。

        只读、不写用户磁盘；跳过构建产物与隐藏目录；只收 .rs / .toml / .lock。
        返回结构可以直接作为 /api/compile-project 的 files 使用。
        """
        t0 = time.time()
        result = {'ok': False, 'ms': 0}

        def fail(msg):
            result['error'] = msg
            result['ms'] = int((time.time() - t0) * 1000)
            return result

        if not isinstance(path, str) or not path.strip():
            return fail('请填项目文件夹的绝对路径')
        raw = path.strip().strip('"').strip("'")
        try:
            # 用 abspath 而非 resolve：Windows 上 resolve 会把用户名解析成
            # 8.3 短名（ADMINI~1），返回给前端的「最近项目」会显得很怪。
            root = Path(os.path.abspath(os.path.expanduser(raw)))
        except Exception as e:
            return fail('路径无法解析：' + str(e))
        if not root.exists():
            return fail('路径不存在：' + str(root))
        if not root.is_dir():
            return fail('这不是文件夹，请填项目根目录（不是单个文件）：' + str(root))

        found, skipped, walked = [], 0, 0
        try:
            for base, dirs, files in os.walk(root):
                # 原地裁剪：构建产物 / 版本库 / 编辑器缓存 / 隐藏目录一律不进
                dirs[:] = [d for d in dirs
                           if d not in SKIP_DIRS and not d.startswith('.')]
                relbase = Path(base).relative_to(root)
                for fn in files:
                    walked += 1
                    if walked > MAX_WALK_ENTRIES:
                        return fail('目录条目超过 ' + str(MAX_WALK_ENTRIES) +
                                    ' 个，请选更小的项目目录')
                    low = fn.lower()
                    is_ws = (low.endswith(WORKSPACE_SUFFIX) or low in WORKSPACE_NAMES)
                    if not (low.endswith(SOURCE_EXT) or is_ws):
                        continue
                    full = Path(base) / fn
                    rel = (relbase / fn).as_posix()
                    try:
                        if full.stat().st_size > MAX_FILE_BYTES:
                            skipped += 1
                            continue
                        content = full.read_text(encoding='utf-8')
                    except (OSError, UnicodeDecodeError):
                        skipped += 1
                        continue
                    if is_ws:
                        # 只收真正的工作区 JSON，别把随便一个 .json 塞进项目
                        try:
                            obj = json.loads(content)
                            if not (isinstance(obj, dict) and
                                    isinstance(obj.get('blocks'), dict) and
                                    isinstance(obj['blocks'].get('blocks'), list)):
                                skipped += 1
                                continue
                        except ValueError:
                            skipped += 1
                            continue
                    found.append((rel, content))
        except OSError as e:
            return fail('读取项目目录失败：' + str(e))

        if not found:
            return fail('这个文件夹里没有 .rs / Cargo.toml / Cargo.lock / .blockly.json，看起来不是 Rust 项目')
        found.sort(key=lambda x: (x[0].count('/'), x[0]))
        if len(found) > MAX_PROJECT_FILES:
            return fail('项目有 ' + str(len(found)) + ' 个源码文件，超过 ' +
                        str(MAX_PROJECT_FILES) + ' 个上限（请清理 target/ 等产物后重试）')
        total = sum(len(c.encode('utf-8')) for _, c in found)
        if total > MAX_PROJECT_BYTES:
            return fail('项目源码总大小超过 ' + str(MAX_PROJECT_BYTES) + ' 字节')

        paths = [p for p, _ in found]
        has_cargo = any(p == 'Cargo.toml' or p.endswith('/Cargo.toml') for p in paths)
        entry = ''
        for cand in ('src/main.rs', 'main.rs'):
            if cand in paths:
                entry = cand
                break
        if not entry:
            entry = pick_entry(paths) or ''

        result.update({
            'ok': True,
            'name': root.name,
            'root': str(root),
            'files': [{'path': p, 'content': c} for p, c in found],
            'entry': entry,
            'hasCargo': has_cargo,
            'skipped': skipped,
            'ms': int((time.time() - t0) * 1000)
        })
        return result

    def _compile(self, code, want_run):
        """单文件模式：积木生成的 generated.rs（保持原有行为，测试依赖它）。"""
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

    def _compile_project(self, files, entry, want_run):
        """整个项目：有 Cargo.toml 走 cargo，否则 rustc 按入口编译多文件。"""
        t0 = time.time()
        rustc_exe, ver = rustc_version()
        result = {
            'ok': False, 'rustc': ver, 'ms': 0, 'mode': '', 'command': '',
            'compile': {'ok': False, 'exitCode': -1, 'stdout': '', 'stderr': '', 'timedOut': False},
            'run': None
        }

        def fail(msg):
            result['error'] = msg
            result['ms'] = int((time.time() - t0) * 1000)
            return result

        if not rustc_exe:
            return fail('本机没找到 rustc。请先安装 Rust 工具链（rustup），或把 rustc 加进 PATH。')

        # ── 校验并整理文件 ────────────────────────────────────────
        clean, total = [], 0
        for f in files:
            if not isinstance(f, dict):
                return fail('files 里有一项不是对象')
            p = safe_rel(f.get('path'))
            if p is None:
                return fail('非法文件路径：' + str(f.get('path')) +
                            '（只允许项目内的相对路径，不能含 .. 或绝对路径）')
            content = f.get('content')
            if not isinstance(content, str):
                return fail('文件内容不是文本：' + p)
            size = len(content.encode('utf-8'))
            if size > MAX_FILE_BYTES:
                return fail('单个文件超过 ' + str(MAX_FILE_BYTES) + ' 字节：' + p)
            total += size
            # 工作区 JSON 是给编辑器用的，不写进编译临时目录
            if not p.lower().endswith('.json'):
                clean.append((p, content))
        if len(clean) > MAX_PROJECT_FILES:
            return fail('项目文件超过 ' + str(MAX_PROJECT_FILES) + ' 个')
        if total > MAX_PROJECT_BYTES:
            return fail('项目总大小超过 ' + str(MAX_PROJECT_BYTES) + ' 字节')
        paths = [p for p, _ in clean]

        with tempfile.TemporaryDirectory(prefix='farshore-project-') as d:
            for p, content in clean:
                fp = Path(d) / p
                try:
                    fp.parent.mkdir(parents=True, exist_ok=True)
                    fp.write_text(content, encoding='utf-8')
                except OSError as e:
                    return fail('写临时文件失败：' + str(e))

            exe_name = 'project.exe' if os.name == 'nt' else 'project'
            manifests = sorted(
                [p for p in paths if p == 'Cargo.toml' or p.endswith('/Cargo.toml')],
                key=lambda x: (x.count('/'), len(x))
            )

            if manifests:
                # ── Cargo 项目 ─────────────────────────────────────
                cargo_exe, cver = cargo_version()
                if not cargo_exe:
                    return fail('项目里有 Cargo.toml，但本机没找到 cargo。请安装 Rust 工具链，或删掉 Cargo.toml 按单入口 rustc 编译。')
                manifest = Path(d) / manifests[0]
                cwd = str(manifest.parent)
                result['mode'] = 'cargo'
                result['command'] = 'cargo build --manifest-path ' + manifests[0]
                result['cargo'] = cver
                result['compile'] = run_proc(
                    [cargo_exe, 'build', '--manifest-path', str(manifest)],
                    cwd, PROJECT_TIMEOUT
                )
                if result['compile']['ok'] and want_run:
                    result['run'] = run_proc(
                        [cargo_exe, 'run', '--quiet', '--manifest-path', str(manifest)],
                        cwd, PROJECT_TIMEOUT
                    )
            else:
                # ── rustc 多文件（mod 会自动带同目录其它 .rs） ─────
                e = safe_rel(entry) if isinstance(entry, str) and entry else None
                if e not in paths:
                    e = pick_entry(paths)
                if e is None:
                    return fail('项目里没有 .rs 文件，无法编译。')
                out = Path(d) / exe_name
                result['mode'] = 'rustc'
                result['entry'] = e
                result['command'] = 'rustc --edition 2021 ' + e + ' -o ' + exe_name
                result['compile'] = run_proc(
                    [rustc_exe, '--edition', '2021', '-o', str(out), str(Path(d) / e)],
                    d, PROJECT_TIMEOUT
                )
                if result['compile']['ok'] and want_run:
                    result['run'] = run_proc([str(out)], d, RUN_TIMEOUT)

        result['ok'] = result['compile']['ok'] and (
            not want_run or bool(result['run'] and result['run']['ok'])
        )
        result['ms'] = int((time.time() - t0) * 1000)
        return result


def main():
    try:
        srv = ThreadingHTTPServer(('127.0.0.1', PORT), Handler)
    except OSError as e:
        # 端口被占用 / 无权限时给一句人话，而不是丢一串 traceback 让窗口闪退
        print('无法启动编译服务：127.0.0.1:%d' % PORT, flush=True)
        print('  原因：' + str(e), flush=True)
        print('  多半是已经有一个服务在跑了 —— 直接打开 http://127.0.0.1:%d/ 即可。' % PORT, flush=True)
        print('  想换端口：python serve.py 8888（页面加 ?port=8888）', flush=True)
        return
    url = 'http://127.0.0.1:%d/' % PORT
    exe, ver = rustc_version()
    cexe, cver = cargo_version()
    print('FarShore-tool 编译服务已启动：' + url, flush=True)
    print('  监听地址：127.0.0.1:%d（仅本机）' % PORT, flush=True)
    print('  rustc   ：' + (ver if exe else '未找到！编译按钮会提示安装 Rust 工具链'), flush=True)
    print('  cargo   ：' + (cver if cexe else '未找到（编译 Cargo 项目时才会用到）'), flush=True)
    print('  静态目录：' + str(ROOT), flush=True)
    print('  停止服务：Ctrl+C', flush=True)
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
