#!/usr/bin/env python3
"""Hooks de craft-backend (VER-1): lo que no se verifica se erosiona.

session-start  Al abrir la sesión: si `CRAFT_BACKEND_BASELINE_INIT=1` está
           activa, avisa al usuario y al agente que el trinquete está abierto.
pre-edit   Antes de editar `tools/architecture/baseline.txt`: bloquea la
           edición si agrega entradas o sube un conteo (la línea base solo
           se achica). En `tools/architecture/material-exempt.txt`, bloquea
           cualquier exención nueva, también con el trinquete abierto: las
           agrega el usuario a mano.
post-edit  Tras editar un .rs o Cargo.toml en un workspace Rust con
           `tools/architecture`: formatea el archivo y corre los tests de
           arquitectura. Si fallan, devuelve las violaciones al agente. Puede
           ser un estado intermedio de un cambio de varios archivos: el
           mensaje lo dice, y el control de Stop vuelve a correrlos si el
           cambio sigue sin commit.
stop       Antes de que el agente termine, si hay cambios Rust sin commit:
           tests de arquitectura y clippy -D warnings (solo crates que siguen
           la arquitectura), reportados juntos; con los dos en verde, cargo
           test --workspace. Si algo falla, no lo deja terminar.

Fuera de un workspace con `tools/architecture` no hace nada.

Variables de entorno:
  CRAFT_BACKEND_HOOKS=0       desactiva todos los hooks
  CRAFT_BACKEND_STOP_GATE=0   desactiva solo el hook de Stop
  CRAFT_BACKEND_BASELINE_INIT=1  permite agrandar baseline.txt (llenado inicial o
                                 sincronización); se lee al abrir la sesión
  CRAFT_BACKEND_HOOKS_LOG=…   ruta de un archivo donde registrar cada decisión

Códigos de salida (contrato de hooks de Claude Code):
  0  sin observaciones
  2  bloquea / devuelve stderr al agente
"""

from __future__ import annotations

import json
import os
import re
import subprocess
import sys
import time

if sys.version_info < (3, 11):
    # Entorno incompleto: avisar sin bloquear al agente (como con FileNotFoundError).
    print(
        "craft-backend: los hooks requieren Python 3.11 o superior; hay "
        + ".".join(map(str, sys.version_info[:3]))
        + ". Se omiten.",
        file=sys.stderr,
    )
    sys.exit(0)

import tomllib
from pathlib import Path

ARCH_PACKAGE = "architecture"
# Presupuesto del control de Stop, por debajo del timeout del hook (hooks.json).
STOP_BUDGET_SECONDS = 840
DEFAULT_EDITION = "2024"
MAX_FEEDBACK_LINES = 60


def read_input() -> dict:
    try:
        return json.load(sys.stdin)
    except (json.JSONDecodeError, ValueError):
        return {}


def workspace_root(start: Path) -> Path | None:
    """El `Cargo.toml` con `[workspace]` más cercano hacia arriba."""
    for directory in [start, *start.parents]:
        manifest = directory / "Cargo.toml"
        if manifest.is_file() and "[workspace]" in manifest.read_text(errors="ignore"):
            return directory
    return None


def has_architecture_tests(root: Path) -> bool:
    manifest = root / "tools" / ARCH_PACKAGE / "Cargo.toml"
    return manifest.is_file()


LAYER_DIRS = ("domain", "application", "infrastructure", "api")


def package_name(crate_dir: Path) -> str | None:
    manifest = crate_dir / "Cargo.toml"
    if not manifest.is_file():
        return None
    try:
        return tomllib.loads(manifest.read_text())["package"]["name"]
    except (tomllib.TOMLDecodeError, KeyError):
        return None


def rust_edition(root: Path) -> str:
    """La edición del workspace: `[workspace.package].edition` o, si el workspace no
    hereda la edición, `[package].edition` del manifiesto raíz. `DEFAULT_EDITION`
    si no declara ninguna o el manifiesto no parsea."""
    try:
        manifest = tomllib.loads((root / "Cargo.toml").read_text())
    except (OSError, tomllib.TOMLDecodeError):
        return DEFAULT_EDITION
    for section in (manifest.get("workspace", {}).get("package", {}), manifest.get("package", {})):
        edition = section.get("edition")
        if isinstance(edition, str):
            return edition
    return DEFAULT_EDITION


def architected_packages(root: Path) -> list[str]:
    """Crates que siguen la arquitectura (un crate por capa). A diferencia de
    `tools/architecture`, que también clasifica los contextos legacy y `shared/`,
    los contextos legacy (`contexts/{ctx}/Cargo.toml`) y los crates fuera de la
    convención quedan fuera del gate de clippy: su código con warnings no bloquea."""
    dirs: list[Path] = [root / "kernel", root / "app"]
    for group in ("edge", "infrastructure", "apps", "tools"):
        base = root / group
        if base.is_dir():
            dirs.extend(sorted(p for p in base.iterdir() if p.is_dir()))
    contexts = root / "contexts"
    if contexts.is_dir():
        for context in sorted(p for p in contexts.iterdir() if p.is_dir()):
            if (context / "Cargo.toml").is_file():
                continue  # legacy
            dirs.extend(context / layer for layer in LAYER_DIRS)
    return [name for name in map(package_name, dirs) if name]


def run(command: list[str], cwd: Path, timeout: int) -> subprocess.CompletedProcess:
    return subprocess.run(
        command,
        cwd=cwd,
        capture_output=True,
        text=True,
        timeout=timeout,
        env={**os.environ, "CARGO_TERM_COLOR": "never"},
    )


def violations(output: str) -> str:
    """Extrae las líneas de violación (`HEX-…` y `  - …`) de la salida de cargo test."""
    lines = [
        line
        for line in output.splitlines()
        if line.startswith(("HEX-", "ERR-", "TDD-", "VER-", "RS-", "  - "))
    ]
    return "\n".join(lines[:MAX_FEEDBACK_LINES])


def tail(output: str, lines: int = MAX_FEEDBACK_LINES) -> str:
    return "\n".join(output.strip().splitlines()[-lines:])


def log(mode: str, decision: str, detail: str = "") -> None:
    target = os.environ.get("CRAFT_BACKEND_HOOKS_LOG")
    if target:
        with open(target, "a", encoding="utf-8") as handle:
            handle.write(f"{mode}\t{decision}\t{detail}\n")


def feedback(message: str) -> int:
    print(message, file=sys.stderr)
    return 2


def post_edit(payload: dict) -> int:
    file_path = (payload.get("tool_input") or {}).get("file_path")
    if not file_path:
        return 0
    path = Path(file_path)
    if path.suffix != ".rs" and path.name != "Cargo.toml":
        return 0

    root = workspace_root(path.parent)
    if root is None or not has_architecture_tests(root):
        return 0

    if path.suffix == ".rs" and path.is_file():
        # Best effort: si no parsea, el compilador lo dirá con más contexto.
        run(["rustfmt", "--edition", rust_edition(root), str(path)], root, timeout=30)

    result = run(
        ["cargo", "test", "--quiet", "-p", ARCH_PACKAGE, "--no-fail-fast"],
        root,
        timeout=170,
    )
    if result.returncode == 0:
        return 0

    found = violations(result.stdout + result.stderr)
    if found:
        return feedback(
            "Tests de arquitectura (VER-1) en rojo tras editar "
            f"{path.relative_to(root) if path.is_relative_to(root) else path}:\n\n"
            f"{found}\n\n"
            "Si es un estado intermedio de un cambio que abarca varios archivos y "
            "un paso siguiente del mismo cambio cierra la violación, sigue con ese "
            "paso, sin commit entre medio: el control de Stop solo vuelve a correr "
            "los tests con cambios Rust sin commit, así que no hagas commit con "
            "estos tests en rojo. Si no, corrige el código para cumplir la regla "
            "citada. No modifiques "
            "tools/architecture para que pase. La única edición permitida es "
            "borrar o actualizar en baseline.txt las líneas que el test pida."
        )
    return feedback(
        "No se pudieron ejecutar los tests de arquitectura:\n\n"
        + tail(result.stderr or result.stdout)
    )


BASELINE_NAME = "baseline.txt"
EXEMPT_NAME = "material-exempt.txt"


def baseline_entries(text: str) -> dict[tuple[str, str], int]:
    """`(test, clave) → conteo` de una línea base (`<test> <clave> [n]`)."""
    entries: dict[tuple[str, str], int] = {}
    for line in text.splitlines():
        parts = line.split()
        if len(parts) < 2 or parts[0].startswith("#"):
            continue
        entries[(parts[0], parts[1])] = baseline_count(parts[2] if len(parts) > 2 else "")
    return entries


def baseline_count(text: str) -> int:
    """El conteo como lo lee el trinquete en Rust (`parse::<usize>()`, 1 si
    falla): dígitos ASCII con un `+` opcional."""
    return int(text) if re.fullmatch(r"\+?[0-9]+", text) else 1


def baseline_growth(old: str, new: str) -> list[str]:
    """Entradas de `new` que no están en `old` o con un conteo mayor."""
    before = baseline_entries(old)
    grown = []
    for (test, key), count in baseline_entries(new).items():
        if count > before.get((test, key), 0):
            grown.append(f"{test} {key}" + (f" {count}" if count != 1 else ""))
    return grown


def exemptions(text: str) -> set[tuple[str, str]]:
    """`(test, conjunto)` de las exenciones activas de `material-exempt.txt`.

    Como `parse_exemptions` en Rust, solo cuentan las líneas con tres campos no
    vacíos (`<test> | <conjunto> | <motivo>`): completar una línea mal formada
    la activa, así que es una exención nueva."""
    found = set()
    for line in text.splitlines():
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        fields = [f.strip() for f in line.split("|")]
        if len(fields) == 3 and all(fields):
            found.add((fields[0], fields[1]))
    return found


def exemption_growth(old: str, new: str) -> list[str]:
    """Exenciones de `new` que no están en `old`."""
    return [f"{test} | {what}" for test, what in sorted(exemptions(new) - exemptions(old))]


def edited_text(tool: str, tool_input: dict, current: str) -> str | None:
    """Contenido del archivo después de la edición, o `None` si no se puede saber."""
    if tool == "Write":
        return tool_input.get("content")
    edits = tool_input.get("edits") if tool == "MultiEdit" else [tool_input]
    text = current
    for edit in edits or []:
        old, new = edit.get("old_string", ""), edit.get("new_string", "")
        if old not in text:
            return None
        text = text.replace(old, new) if edit.get("replace_all") else text.replace(old, new, 1)
    return text


def pre_edit(payload: dict) -> int:
    """Bloquea una edición que agrande `tools/architecture/baseline.txt` o que
    agregue una exención a `tools/architecture/material-exempt.txt` (VER-1)."""
    tool_input = payload.get("tool_input") or {}
    path = Path(tool_input.get("file_path") or "")
    if not path.is_absolute():
        path = Path(payload.get("cwd") or ".") / path
    path = path.resolve()
    tools = path.parent
    if (path.name not in (BASELINE_NAME, EXEMPT_NAME) or tools.name != ARCH_PACKAGE
            or tools.parent.name != "tools" or not (tools / "Cargo.toml").is_file()):
        return 0
    exempt = path.name == EXEMPT_NAME
    if not exempt and os.environ.get("CRAFT_BACKEND_BASELINE_INIT") == "1":
        return 0
    current = path.read_text(encoding="utf-8") if path.is_file() else ""
    new = edited_text(payload.get("tool_name", ""), tool_input, current)
    if new is None:
        return feedback(
            f"craft-backend no pudo calcular el resultado de esta edición de {path.name} "
            "(el texto a reemplazar no coincide), así que no puede comprobar que no "
            "crezca. Usa Write con el contenido completo."
        )
    if exempt:
        added = exemption_growth(current, new)
        if not added:
            return 0
        return feedback(
            f"{EXEMPT_NAME} no lo amplía el agente (VER-1): esta edición agrega exenciones "
            "de material:\n\n"
            + "\n".join(f"  - {entry}" for entry in added)
            + "\n\nUna exención apaga ARCH_REQUIRE_MATERIAL=1 para un conjunto: la decide el "
            "usuario y la escribe él a mano, con su motivo. Detente y propónla con la "
            "evidencia de que el conjunto queda vacío para siempre. No la escribas por "
            "shell. Borrar exenciones sí está permitido."
        )
    grown = baseline_growth(current, new)
    if not grown:
        return 0
    return feedback(
        "baseline.txt solo se achica (VER-1): esta edición agrega o sube entradas:\n\n"
        + "\n".join(f"  - {entry}" for entry in grown)
        + "\n\nCorrige la violación en el código. Borrar o bajar entradas sí está "
        "permitido. No edites baseline.txt por shell: si crees que la entrada es "
        "legítima, detente y avisa. Para el llenado inicial de una adopción o una "
        "sincronización con el harness, el usuario exporta "
        "CRAFT_BACKEND_BASELINE_INIT=1 antes de abrir la sesión: el hook hereda el "
        "entorno de Claude Code al arrancar, así que exportarla a mitad de sesión no "
        "sirve. Para retomar esta sesión con la variable, el usuario la cierra y "
        "corre `CRAFT_BACKEND_BASELINE_INIT=1 claude --continue`."
    )


def session_start(payload: dict) -> int:
    """Avisa que la sesión tiene el trinquete abierto (`CRAFT_BACKEND_BASELINE_INIT=1`)."""
    if os.environ.get("CRAFT_BACKEND_BASELINE_INIT") != "1":
        return 0
    root = workspace_root(Path(payload.get("cwd") or ".").resolve())
    if root is None or not has_architecture_tests(root):
        return 0
    message = (
        "craft-backend: CRAFT_BACKEND_BASELINE_INIT=1 está activa. El hook deja agrandar "
        "tools/architecture/baseline.txt en esta sesión (trinquete abierto). Úsala solo "
        "para el llenado inicial de una adopción o una sincronización con el harness, y "
        "cierra la sesión al terminar."
    )
    context = (
        message + " Fuera de ese encargo, no agregues ni subas entradas de baseline.txt "
        "aunque el hook no lo bloquee: detente y avisa."
    )
    print(json.dumps({
        "systemMessage": message,
        "hookSpecificOutput": {"hookEventName": "SessionStart", "additionalContext": context},
    }, ensure_ascii=False))
    return 0


def rust_changes(root: Path) -> bool:
    result = run(
        ["git", "status", "--porcelain", "--", "*.rs", "*Cargo.toml"],
        root,
        timeout=30,
    )
    return result.returncode == 0 and bool(result.stdout.strip())


def stop(payload: dict) -> int:
    if os.environ.get("CRAFT_BACKEND_STOP_GATE") == "0":
        return 0
    # Si ya bloqueamos una vez en este turno, dejamos terminar: evita bucles.
    if payload.get("stop_hook_active"):
        return 0

    cwd = Path(payload.get("cwd") or os.getcwd())
    root = workspace_root(cwd)
    if root is None or not has_architecture_tests(root) or not rust_changes(root):
        return 0

    packages = [arg for name in architected_packages(root) for arg in ("-p", name)]
    # Primero arquitectura (solo compila tools/architecture: segundos) y clippy,
    # reportados juntos: el control bloquea una sola vez por turno, y un fallo
    # de clippy no debe esconder uno de arquitectura. Los tests del workspace,
    # solo con los dos en verde. Todo dentro de un presupuesto menor que el
    # timeout del hook en hooks.json (900 s): un hook que muere no bloquea.
    deadline = time.monotonic() + STOP_BUDGET_SECONDS
    first = [
        ("arquitectura", ["cargo", "test", "--quiet", "-p", ARCH_PACKAGE, "--no-fail-fast"]),
        ("clippy", ["cargo", "clippy", "--quiet", "--no-deps", "--all-targets", *packages, "--", "-D", "warnings"]),
    ]
    failures: list[tuple[str, list[str], str]] = []
    for name, command in first:
        failures.extend(stop_step(name, command, root, deadline))
    if not failures:
        command = ["cargo", "test", "--quiet", "--workspace", "--no-fail-fast"]
        failures.extend(stop_step("tests", command, root, deadline))
    if not failures:
        return 0
    detail = "\n\n".join(stop_detail(name, command, output) for name, command, output in failures)
    failed = {name for name, _, _ in failures}
    if "tests" in failed:
        advice = (
            "Si el fallo lo causó tu cambio, corrígelo antes de terminar (VER-1). "
            "Si el rojo es intencional (fase roja de TDD) o crees que el test está mal, "
            "no lo modifiques: explica el estado y por qué, y termina."
        )
    else:
        advice = (
            "Los tests del workspace no corrieron: corren solo con arquitectura y clippy "
            "en verde. Un fallo de arquitectura o de clippy nunca es un rojo intencional "
            "(en la fase roja, un stub que clippy rechaza se escribe para que pase, p. ej. "
            "`_x`): corrígelo, y corre tú el test para ver su rojo. No modifiques "
            "tools/architecture para que pase."
        )
    return feedback(
        f"Antes de terminar:\n\n{detail}\n\n{advice} "
        "Este control bloquea una sola vez por turno (TDD-1)."
    )


def stop_step(
    name: str, command: list[str], root: Path, deadline: float
) -> list[tuple[str, list[str], str]]:
    """Corre un paso del Stop con lo que queda del presupuesto. Un tiempo agotado
    es un fallo más del reporte, no un verde."""
    remaining = int(deadline - time.monotonic())
    if remaining <= 0:
        return [(name, command, "excedió el tiempo límite del control de Stop")]
    try:
        result = run(command, root, timeout=remaining)
    except subprocess.TimeoutExpired:
        return [(name, command, "excedió el tiempo límite del control de Stop")]
    if result.returncode == 0:
        return []
    return [(name, command, result.stdout + result.stderr)]


def stop_detail(name: str, command: list[str], output: str) -> str:
    found = violations(output)
    if name == "arquitectura" and not found and "tiempo límite" not in output:
        return (
            "No se pudieron ejecutar los tests de arquitectura (no compilan o no "
            "corrieron). No modifiques tools/architecture para que pase:\n\n"
            + tail(output)
        )
    return f"`{' '.join(command)}` falla ({name}):\n\n{found or tail(output)}"


def main() -> int:
    if os.environ.get("CRAFT_BACKEND_HOOKS") == "0":
        return 0
    mode = sys.argv[1] if len(sys.argv) > 1 else ""
    payload = read_input()
    try:
        handlers = {
            "session-start": session_start,
            "pre-edit": pre_edit,
            "post-edit": post_edit,
            "stop": stop,
        }
        if mode in handlers:
            code = handlers[mode](payload)
            target = (payload.get("tool_input") or {}).get("file_path") or payload.get("cwd", "")
            log(mode, "block" if code == 2 else "pass", target)
            return code
    except subprocess.TimeoutExpired as error:
        print(f"craft-backend: `{' '.join(error.cmd)}` excedió el tiempo límite", file=sys.stderr)
        return 0
    except FileNotFoundError as error:
        # cargo/rustfmt/git no instalados: no bloquear al agente por el entorno.
        print(f"craft-backend: herramienta no encontrada: {error.filename}", file=sys.stderr)
        return 0
    return 0


if __name__ == "__main__":
    sys.exit(main())
