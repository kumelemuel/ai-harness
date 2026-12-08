#!/usr/bin/env python3
"""Crea el tag de una versión solo sobre el merge commit verificado de su PR.

Uso:
  python3 scripts/release.py <número de PR> [--dry-run]

Pasos. Si cualquiera falla, se detiene sin crear ni subir nada:
  1. El PR está mergeado y apunta a `main`.
  2. Su merge commit es un merge (dos padres) y está en `origin/main`.
  3. El CI de ese commit tiene al menos un check, y todos terminaron en
     `success`, `skipped` o `neutral`.
  4. La primera sección del CHANGELOG en ese commit es una versión
     (`## X.Y.Z — AAAA-MM-DD`), no "Sin publicar".
  5. El tag `vX.Y.Z` no existe ni local ni en `origin`.
  6. Crea el tag anotado sobre el SHA del merge commit (no sobre HEAD),
     comprueba que apunta ahí (si no, lo borra) y lo sube.

Solo biblioteca estándar (Python 3.11+), igual que el verificador.
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from collections.abc import Callable

OK_CONCLUSIONS = {"success", "skipped", "neutral"}
VERSION_HEADING = re.compile(r"^##\s+(\d+\.\d+\.\d+(?:[-.][\w.]+)?)\s+—\s+\d{4}-\d{2}-\d{2}\s*$")


class CommandFailed(Exception):
    def __init__(self, args: tuple[str, ...], stderr: str) -> None:
        super().__init__(f"{' '.join(args)}: {stderr.strip()}")
        self.args_ = args


class Stop(Exception):
    """Un paso no se cumple: el release se detiene sin crear nada."""


Runner = Callable[..., str]


def _runner(program: str) -> Runner:
    def run(*args: str) -> str:
        result = subprocess.run([program, *args], capture_output=True, text=True)
        if result.returncode != 0:
            raise CommandFailed(args, result.stderr)
        return result.stdout.strip()

    return run


def version_of(changelog: str) -> tuple[str, str]:
    """Versión y línea de plugins de la primera sección del CHANGELOG."""
    heading = next((line for line in changelog.splitlines() if line.startswith("## ")), None)
    match = VERSION_HEADING.match(heading or "")
    if not match:
        raise Stop(f"la primera sección del CHANGELOG está sin versión: {heading!r}")
    section = changelog.split(heading, 1)[1].split("\n## ", 1)[0]
    # El párrafo de `Plugins:` puede ocupar varios renglones: hasta la línea vacía.
    paragraph = next((p for p in section.split("\n\n") if p.strip().startswith("Plugins:")), "")
    plugins = " ".join(paragraph.split()).removeprefix("Plugins:").strip()
    return match.group(1), plugins.replace("`", "")


def release(
    pr: int,
    *,
    gh: Runner,
    git: Runner,
    out: Callable[[str], None] = print,
    dry_run: bool = False,
) -> int:
    try:
        info = json.loads(gh("pr", "view", str(pr), "--json", "state,baseRefName,mergeCommit,number"))
        if info.get("state") != "MERGED" or not info.get("mergeCommit"):
            raise Stop(f"el PR #{pr} no está mergeado (estado {info.get('state')})")
        if info.get("baseRefName") != "main":
            raise Stop(f"el PR #{pr} no apunta a main ({info.get('baseRefName')})")
        sha = info["mergeCommit"]["oid"]

        git("fetch", "--quiet", "origin", "main", "--tags")
        if len(git("rev-list", "--parents", "-n", "1", sha).split()) < 3:
            raise Stop(f"{sha[:7]} no es un merge commit")
        try:
            git("merge-base", "--is-ancestor", sha, "origin/main")
        except CommandFailed:
            raise Stop(f"{sha[:7]} no está en origin/main") from None

        repo = gh("repo", "view", "--json", "nameWithOwner", "-q", ".nameWithOwner")
        runs = json.loads(gh("api", f"repos/{repo}/commits/{sha}/check-runs"))["check_runs"]
        if not runs:
            raise Stop(f"{sha[:7]} está sin CI: ningún check")
        bad = [
            f"{r['name']} ({r['status']}, {r.get('conclusion')})"
            for r in runs
            if r["status"] != "completed" or r.get("conclusion") not in OK_CONCLUSIONS
        ]
        if bad:
            raise Stop(f"el CI de {sha[:7]} no está en verde: {', '.join(bad)}")

        version, plugins = version_of(git("show", f"{sha}:CHANGELOG.md"))
        tag = f"v{version}"
        try:
            git("rev-parse", "-q", "--verify", f"refs/tags/{tag}")
            raise Stop(f"el tag {tag} ya existe en local")
        except CommandFailed:
            pass
        if git("ls-remote", "--tags", "origin", f"refs/tags/{tag}"):
            raise Stop(f"el tag {tag} ya existe en origin")

        message = f"{version}: {plugins}" if plugins else version
        if dry_run:
            out(f"dry-run: crearía {tag} sobre {sha[:7]} ({message})")
            return 0

        git("tag", "-a", tag, "-m", message, sha)
        pointed = git("rev-parse", f"{tag}^{{commit}}")
        if pointed != sha:
            git("tag", "-d", tag)
            raise Stop(f"{tag} no apunta al merge commit ({pointed[:7]} ≠ {sha[:7]}): borrado")
        git("push", "origin", f"refs/tags/{tag}")
        out(f"{tag} creado sobre {sha[:7]} y subido ({message})")
        return 0
    except (Stop, CommandFailed) as stop:
        out(f"release detenido: {stop}")
        return 1


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("pr", type=int)
    parser.add_argument("--dry-run", action="store_true")
    args = parser.parse_args()
    return release(args.pr, gh=_runner("gh"), git=_runner("git"), dry_run=args.dry_run)


if __name__ == "__main__":
    sys.exit(main())
