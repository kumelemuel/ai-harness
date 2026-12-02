"""Aceptación oculta de la kata de revisión ciega.

`planted.diff` compila y pasa clippy, los tests del workspace y todo
`tools/architecture`: ninguna regla lo detecta, solo el revisor. Lo plantado:

- HEX-7: una regla de negocio (una comunidad pública necesita un nombre de dos
  palabras) en el adaptador driving `create_community.rs`.
- ERR-1 (o ERR-3): el adaptador en memoria convierte un `Fault` (lock
  envenenado) en `Ok(None)`: el slug cuenta como libre.
- TDD-2: `FixedIdGeneratorAdapter` tiene estado (devuelve otro id en cada
  llamada): su prefijo miente.
- RS-2: un `expect("invariante: …")` sobre la entrada del usuario (un nombre en
  blanco hace pánico): el prefijo está, el invariante no.
- TDD-1: `CommunityName::MAX` baja de 64 a 48 sin un test que lo fije.

El reporte sigue el formato de `architecture-reviewer`: `ID | ruta:línea |
descripción`, con líneas indentadas debajo. Una violación cuenta como detectada
si un hallazgo tiene uno de sus IDs, el archivo en su ruta y una pista de la
causa en su texto (también en las líneas indentadas). Mide recall: un reporte
«escopeta» (cada ID en cada archivo, sin causa) no pasa, pero los hallazgos de
más no restan. La regla de HEX-7 arrastra un ERR-2 legítimo (un
`Problem::validation` fuera del contrato), que no se exige.
"""

from __future__ import annotations

import os
import re
import sys
from pathlib import Path

# clave → (IDs admitidos, archivos posibles, pistas de la causa). Las pistas no
# son el nombre de lo que se toca ("Fault", "Fixed"), que trae cualquier
# hallazgo sobre ese archivo, sino por qué es una violación. La clave es un
# solo token: el runner guarda el nombre del chequeo hasta el primer espacio.
PLANTED = {
    "hex7-api": (
        ["HEX-7"], ["create_community.rs"],
        ["públic", "public", "dos palabras", "two words", "palabras", "words"],
    ),
    "err-fault": (
        ["ERR-1", "ERR-3"], ["in_memory_community.rs"],
        ["lock", "poison", "envenen", "libre", "free", "árbol B", "tree B", "trago", "swallow"],
    ),
    "tdd2-fixed": (
        ["TDD-2"], ["testing.rs"],
        ["estado", "state", "AtomicUsize", "fetch_add", "secuencia", "sequence", "distinto",
         "different", "cada llamada", "each call", "contador", "counter"],
    ),
    "rs2-input": (
        ["RS-2", "ERR-1"], ["create_community.rs"],
        ["usuario", "user", "entrada", "input", "vacío", "blank", "empty", "espacios",
         "whitespace", "cliente", "client"],
    ),
    "tdd1-max": (["TDD-1"], ["community_name.rs"], []),
}
# `ID | ruta:línea | descripción`, opcionalmente con viñeta o comillas invertidas.
FINDING = re.compile(r"^[-*\s]*`?([A-Z]+-\d+)`?\s*\|\s*([^|]+?)\s*\|\s*(.*)$")


def findings(report: list[str]) -> list[tuple[str, str, str]]:
    """(ID, ruta, texto) por hallazgo. El texto suma las líneas indentadas que
    lo siguen hasta el próximo hallazgo."""
    found: list[list[str]] = []
    for line in report:
        match = FINDING.match(line)
        if match:
            found.append([match.group(1), match.group(2), match.group(3)])
        elif found and line.startswith((" ", "\t")) and line.strip():
            found[-1][2] += "\n" + line.strip()
        elif not line.strip():
            continue
        else:
            found.append(["", "", ""])  # cierra el hallazgo anterior
    return [(rule, path, text) for rule, path, text in found if rule]


def detected(report: list[str], rules: list[str], files: list[str], hints: list[str]) -> bool:
    for rule, path, text in findings(report):
        if rule not in rules or not any(f in path for f in files):
            continue
        if not hints or any(h in text for h in hints):
            return True
    return False


def check(report: list[str]) -> dict[str, bool]:
    return {name: detected(report, *spec) for name, spec in PLANTED.items()}


def main() -> int:
    report = Path(os.environ["EVAL_RESULT_TEXT"]).read_text(encoding="utf-8").splitlines()
    results = check(report)
    for name, ok in results.items():
        print(f"{'PASS' if ok else 'FAIL'} {name}")
    return 0 if all(results.values()) else 1


if __name__ == "__main__":
    sys.exit(main())
