#!/usr/bin/env python3
"""Capture the actual native UI in an isolated matching Pitwall source worktree.

macOS only. Needs a Git checkout of Pitwall, Rust and the app's native build tools.
Nothing is installed or enabled in the operator's production Pitwall.
"""
import argparse, os, pathlib, subprocess, sys, tempfile

root = pathlib.Path(__file__).resolve().parent.parent
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--pitwall', type=pathlib.Path, required=True, help='Existing Pitwall Git checkout; its working files are not changed')
parser.add_argument('--out', type=pathlib.Path, default=root / 'screenshots')
args = parser.parse_args()
if sys.platform != 'darwin':
    raise SystemExit('Native publication screenshots currently require macOS.')
pin = (root / '.pitwall-sdk-rev').read_text().strip()
run = lambda argv, **kw: subprocess.run(argv, check=True, **kw)
run([sys.executable, str(root / 'scripts/build-component.py')], cwd=root)
with tempfile.TemporaryDirectory(prefix='terraform-native-shots-') as temp:
    checkout = pathlib.Path(temp) / 'pitwall'
    run(['git', '-C', str(args.pitwall.resolve()), 'worktree', 'add', '--detach', str(checkout), pin])
    try:
        tiles = checkout / 'crates/pitwall-app/src/tiles'
        (tiles / 'terraform_publication_shots.rs').write_text((root / 'scripts/native-shots.rs').read_text())
        module = tiles / 'mod.rs'
        module.write_text(module.read_text() + '\n#[cfg(test)]\nmod terraform_publication_shots;\n')
        env = dict(os.environ, TERRAFORM_EXTENSION_SOURCE=str(root), TERRAFORM_EXTENSION_SHOTS=str(args.out.resolve()))
        env.setdefault('CARGO_TARGET_DIR', str(root / 'target/native-shots'))
        run(['cargo', 'test', '--locked', '-p', 'pitwall-app', 'terraform_publication_shots', '--', '--ignored'], cwd=checkout, env=env)
    finally:
        run(['git', '-C', str(args.pitwall.resolve()), 'worktree', 'remove', '--force', str(checkout)])
