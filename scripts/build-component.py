#!/usr/bin/env python3
"""Copy the actual Cargo-reported component; never guess package/artifact names."""
import json, pathlib, shutil, subprocess, sys, tomllib
from build_env import environment
root = pathlib.Path(__file__).resolve().parent.parent
name = tomllib.loads((root / 'Cargo.toml').read_text())['package']['name']
env, forbidden = environment(root)
result = subprocess.run(['cargo', 'build', '--locked', '--release', '--target', 'wasm32-wasip2', '--message-format=json'], cwd=root, env=env, text=True, stdout=subprocess.PIPE)
outputs = []
for line in result.stdout.splitlines():
    message = json.loads(line)
    if message.get('reason') == 'compiler-message':
        sys.stderr.write(message['message'].get('rendered') or '')
    if message.get('reason') == 'compiler-artifact' and message['target']['name'] == name.replace('-', '_'):
        outputs.extend(p for p in message.get('filenames', []) if p.endswith('.wasm'))
if result.returncode:
    raise SystemExit(result.returncode)
if len(outputs) != 1:
    raise SystemExit('Expected one Cargo-reported component artifact; found ' + repr(outputs))
component = pathlib.Path(outputs[0])
raw = component.read_bytes()
if any(path in raw for path in forbidden):
    raise SystemExit('Component still contains a private source/cache/target build path; no artifact copied.')
shutil.copyfile(component, root / 'tile.wasm')
