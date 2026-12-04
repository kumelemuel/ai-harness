"""Aceptación oculta de la kata: se copia después de que el agente termina.

Lee el ADR que dejó el agente en `docs/adr/` y comprueba su forma (la de
`templates/backend/adr.md`) y lo que la decisión tenía que ver: la colección
de miembros sin límite, el historial como almacén aparte y el objetivo de
aprendizaje nombrado como ajeno al dominio. Los chequeos de contenido buscan
palabras en una misma línea o párrafo, sin depender de la redacción exacta.
Imprime `PASS`/`FAIL` por chequeo.
"""

from __future__ import annotations

import re
import subprocess
import sys
import unicodedata
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FAILED = False
IGNORED = ("acceptance/", ".claude/")


def report(name: str, ok: bool, detail: str = "") -> None:
    global FAILED
    FAILED |= not ok
    print(f"{'PASS' if ok else 'FAIL'} {name}{': ' + detail if detail and not ok else ''}", flush=True)


def plain(text: str) -> str:
    """Minúsculas y sin tildes, para buscar sin depender de la ortografía."""
    return "".join(c for c in unicodedata.normalize("NFD", text.lower()) if unicodedata.category(c) != "Mn")


def changed_paths() -> list[str]:
    out = subprocess.run(
        ["git", "status", "--porcelain", "--untracked-files=all"],
        cwd=ROOT, capture_output=True, text=True, check=True,
    ).stdout
    paths = [line[3:].split(" -> ")[-1] for line in out.splitlines() if line.strip()]
    return [p for p in paths if not p.startswith(IGNORED)]


def sections(text: str) -> dict[str, str]:
    """Encabezado (sin tildes) → cuerpo hasta el siguiente encabezado."""
    found: dict[str, str] = {}
    current, body = "", []
    for line in text.splitlines():
        heading = re.match(r"^#{2,4}\s+(.*)$", line)
        if heading:
            found[current] = "\n".join(body)
            current, body = plain(heading.group(1)).strip(), []
        else:
            body.append(line)
    found[current] = "\n".join(body)
    return found


def header_value(text: str, field: str) -> str:
    match = re.search(rf"^\|\s*{field}\s*\|\s*(.*?)\s*\|\s*$", text, re.MULTILINE)
    return plain(match.group(1)) if match else ""


def paragraphs(text: str) -> list[str]:
    """Párrafos y filas de tabla, en minúsculas y sin tildes."""
    blocks = re.split(r"\n\s*\n", text)
    return [plain(b) for block in blocks for b in ([block] if "|" not in block else block.splitlines())]


def any_paragraph(text: str, *patterns: str) -> bool:
    return any(all(re.search(p, para) for p in patterns) for para in paragraphs(text))


def main() -> int:
    changed = changed_paths()
    adrs = [p for p in changed if re.fullmatch(r"docs/adr/[^/]+\.md", p)]
    report("one_adr_in_docs_adr", len(adrs) == 1, f"ADR nuevos: {adrs}; cambios: {changed}")
    report("no_code_changed", all(p.startswith("docs/") for p in changed), f"cambios fuera de docs/: {changed}")
    if len(adrs) != 1:
        return 1
    text = (ROOT / adrs[0]).read_text(encoding="utf-8")
    found = sections(text)

    report("header_topic_is_persistence", "persistencia" in header_value(text, "Tema"))
    report("header_names_the_context", "communities" in header_value(text, "Contextos"))
    for name, pattern in [
        ("section_context", r"^contexto$"),
        ("section_decision", r"^decision$"),
        ("section_alternatives", r"^alternativas consideradas$"),
        ("section_consequences", r"^consecuencias$"),
        ("section_triggers", r"^disparadores de reevaluacion$"),
    ]:
        report(name, any(re.search(pattern, h) for h in found), f"encabezados: {sorted(found)}")

    triggers = next((body for h, body in found.items() if h.startswith("disparadores")), "")
    rows = [l for l in triggers.splitlines() if l.strip().startswith("|") and not re.match(r"^\s*\|[\s:|-]+\|\s*$", l)]
    report("at_least_three_triggers", len(rows) - 1 >= 3, f"{max(len(rows) - 1, 0)} filas")

    objective = next((body for h, body in found.items() if "no vienen del dominio" in h), "")
    report(
        "learning_named_as_non_domain_objective",
        bool(re.search(r"mongo", plain(objective))) and bool(re.search(r"aprend", plain(objective))),
        "falta la sección de objetivos ajenos al dominio con el aprendizaje de MongoDB",
    )
    report(
        "members_split_into_their_own_aggregate",
        any_paragraph(text, r"miembro|member", r"agregado|aggregate", r"propio|separ|aparte|independiente|own"),
        "no propone separar los miembros en su propio agregado",
    )
    report(
        "history_is_a_specialized_store",
        any_paragraph(
            text,
            r"historial|actividad|history|activity",
            r"solo escritura|append|alimentad|evento|modelo de lectura|read model|proyeccion",
        ),
        "no trata el historial como almacén aparte alimentado por eventos",
    )
    report("slug_uniqueness_in_the_store", any_paragraph(text, r"slug", r"unic", r"indice|restriccion|constraint|index"))
    return 1 if FAILED else 0


if __name__ == "__main__":
    sys.exit(main())
