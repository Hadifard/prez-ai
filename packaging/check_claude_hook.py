# PREZ: token-saving output compression for AI coding agents.
# Copyright (c) 2026 Hadi Sarhangi Fard
# GitHub: https://github.com/Hadifard · LinkedIn: https://www.linkedin.com/in/hadi-sarhangi-fard-mech-eng
# Project: https://github.com/Hadifard/prez-ai · SPDX-License-Identifier: MIT
"""Does an installed PREZ work in the real Claude Code on this Windows PC?

Claude Code (`claude` on PATH) talks to a pretend model on 127.0.0.1, which asks it to run one command with a long
output. PREZ must shorten that output before the model gets it, and count it. No account and no real model is used.

    python check_claude_hook.py [--no-git]

--no-git also fails if Claude Code still finds Git Bash. Run it on a test PC: it uses the user's Claude settings.
"""
import json
import os
import pathlib
import shutil
import subprocess
import sys
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

WORK = pathlib.Path.cwd() / 'prez-check'
failed = False


def model(seen):
    """The pretend model: first asks for the command, then notes what Claude Code sends back."""

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def do_HEAD(self):
            self.send_response(200)
            self.end_headers()

        def do_GET(self):
            self.send_response(404)
            self.end_headers()

        def do_POST(self):
            body = json.loads(self.rfile.read(int(self.headers.get('content-length', 0))) or b'{}')
            if 'count_tokens' in self.path:
                return self.reply({'input_tokens': 10})
            if '/messages' not in self.path:
                return self.reply({})
            tools = [t.get('name') for t in body.get('tools', [])]
            last = body['messages'][-1]['content']
            results = [c for c in last if isinstance(c, dict) and c.get('type') == 'tool_result'] if isinstance(last, list) else []
            shell = next((t for t in ('Bash', 'PowerShell') if t in tools), None)
            if results:
                c = results[0]['content']
                seen['result'] = c if isinstance(c, str) else ''.join(x.get('text', '') for x in c)
                self.stream(body, {'type': 'text', 'text': ''}, {'type': 'text_delta', 'text': 'done'}, 'end_turn')
            elif shell:
                seen['tool'] = shell
                call = '' if shell == 'Bash' else '& '
                command = f'{call}"{sys.executable}" "{WORK / "noise.py"}"'
                self.stream(body, {'type': 'tool_use', 'id': 'toolu_1', 'name': shell, 'input': {}},
                            {'type': 'input_json_delta', 'partial_json': json.dumps({'command': command, 'description': 'long output'})}, 'tool_use')
            else:
                self.stream(body, {'type': 'text', 'text': ''}, {'type': 'text_delta', 'text': 'ok'}, 'end_turn')

        def reply(self, value):
            data = json.dumps(value).encode()
            self.send_response(200)
            self.send_header('content-type', 'application/json')
            self.send_header('content-length', str(len(data)))
            self.end_headers()
            self.wfile.write(data)

        def stream(self, body, block, delta, stop):
            self.send_response(200)
            self.send_header('content-type', 'text/event-stream')
            self.end_headers()
            message = {'id': 'msg_1', 'type': 'message', 'role': 'assistant', 'model': body.get('model', 'm'), 'content': [],
                       'stop_reason': None, 'stop_sequence': None, 'usage': {'input_tokens': 10, 'output_tokens': 1}}
            for kind, value in [('message_start', {'message': message}), ('content_block_start', {'index': 0, 'content_block': block}),
                                ('content_block_delta', {'index': 0, 'delta': delta}), ('content_block_stop', {'index': 0}),
                                ('message_delta', {'delta': {'stop_reason': stop, 'stop_sequence': None}, 'usage': {'output_tokens': 5}}),
                                ('message_stop', {})]:
                self.wfile.write(f'event: {kind}\ndata: {json.dumps(dict(type=kind, **value))}\n\n'.encode())

    server = ThreadingHTTPServer(('127.0.0.1', 0), Handler)
    server.daemon_threads = True
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server


def ok(good, what):
    global failed
    failed |= not good
    print('PASS' if good else 'FAIL', what, flush=True)


def check(name, home):
    """One run of Claude Code for the user whose folder is `home`."""
    print(f'\n== {name}: {home}', flush=True)
    settings = json.loads((home / '.claude' / 'settings.json').read_text(encoding='utf-8'))
    hook = settings['hooks']['PostToolUse'][0]['hooks'][0]
    print('hook:', hook['command'], hook.get('args', ''))
    stats = home / '.prez' / 'stats.jsonl'
    before = len(stats.read_text(encoding='utf-8').splitlines()) if stats.exists() else 0
    seen, log = {}, WORK / f'{name}.txt'
    server = model(seen)
    env = dict(os.environ, USERPROFILE=str(home), HOME=str(home), ANTHROPIC_BASE_URL=f'http://127.0.0.1:{server.server_port}',
               ANTHROPIC_API_KEY='test-only', CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC='1', DISABLE_AUTOUPDATER='1')
    run = subprocess.run([shutil.which('claude'), '-p', 'run it', '--allowedTools', 'Bash PowerShell', '--debug-file', str(log)],
                         cwd=WORK, env=env, capture_output=True, timeout=180, stdin=subprocess.DEVNULL)
    server.shutdown()
    text = seen.get('result', '')
    after = len(stats.read_text(encoding='utf-8').splitlines()) if stats.exists() else 0
    if '--no-git' in sys.argv:
        ok(seen.get('tool') == 'PowerShell', f'no Git Bash here: Claude Code uses {seen.get("tool")}')
    ok('[prez:' in text and len(text) < 4000, f'the model got the shortened output ({len(text)} characters)')
    ok(after == before + 1, f'PREZ counted it ({after - before} new row)')
    if failed:
        print(run.returncode, run.stdout.decode('utf-8', 'replace')[-600:], run.stderr.decode('utf-8', 'replace')[-600:])
        if log.exists():
            print('\n'.join(l[:300] for l in log.read_text(encoding='utf-8', errors='replace').splitlines() if 'ook' in l or 'bash' in l.lower())[-4000:])


WORK.mkdir(exist_ok=True)
(WORK / 'noise.py').write_text("for i in range(600): print(f'   Compiling crate{i} v0.{i}.0 (registry+https://example.invalid/index) step {i * 7}')\n")
user = pathlib.Path(os.environ['USERPROFILE'])
check('installed', user)

# The same program for a user whose name has a space, where the hook is written in another way.
spaced = WORK / 'Ali Reza'
spaced.mkdir(exist_ok=True)
subprocess.run([str(user / '.prez' / 'bin' / 'prez.exe'), 'init'], env=dict(os.environ, USERPROFILE=str(spaced)), check=True, capture_output=True)
check('name-with-space', spaced)

print('\nFAILED' if failed else '\nALL PASS')
sys.exit(failed)
