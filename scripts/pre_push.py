#!/usr/bin/env python3
"""Pre-push del harness: bloquea el push si la suite del verificador o el
verificador fallan. Lo invoca `scripts/hooks/pre-push`; se activa una vez por
clon con `git config core.hooksPath scripts/hooks`.

No corre `check_harness.py --base main`: en una rama, "Sin publicar" es válido
y eso lo exige el CI antes del merge. Tampoco el CI de las plantillas (cargo,
npm), que es más lento y ya corre en el PR.

Solo biblioteca estándar (Python 3.11+).
"""

from __future__ import annotations

import subprocess
import sys
from collections.abc import Callable
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

CHECKS: list[tuple[str, list[str]]] = [
    ("suite del verificador", [sys.executable, "-B", "-m", "unittest", "discover", "-s", "scripts/tests"]),
    ("verificador", [sys.executable, "-B", "scripts/check_harness.py"]),
]


def run_checks(checks: list[tuple[str, list[str]]], out: Callable[[str], None] = print) -> int:
    for name, command in checks:
        result = subprocess.run(command, cwd=ROOT, capture_output=True, text=True)
        if result.returncode != 0:
            tail = "\n".join((result.stdout + result.stderr).strip().splitlines()[-20:])
            out(f"pre-push bloqueado: falla «{name}» ({' '.join(command[1:])})\n{tail}")
            return 1
    return 0


if __name__ == "__main__":
    sys.exit(run_checks(CHECKS, out=lambda line: print(line, file=sys.stderr)))
