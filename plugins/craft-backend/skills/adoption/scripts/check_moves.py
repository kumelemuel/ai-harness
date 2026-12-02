#!/usr/bin/env python3
"""Verifica un commit de movimiento (skill `craft-backend:adoption`, regla de
movimientos).

Uso: python3 check_moves.py [--split-legacy] [<commit>]   (por defecto, HEAD)

Compara <commit> con su padre y exige:

- cada archivo renombrado o movido conserva el contenido (similitud 100 %);
- en los demás `.rs` modificados, cada línea agregada o quitada es parte de
  una sentencia `use` (también en varias líneas) o de una declaración de
  módulo (`mod x;`), y nombra algo movido;
- los demás archivos modificados son manifiestos (`Cargo.toml`) o
  `Cargo.lock`, y cada línea que cambia nombra algo movido;
- no se agregan ni se borran archivos fuera de los renombres.

"Nombra algo movido": la línea contiene, como palabra, un componente de ruta
que cambia en algún renombre (`shared` y `kernel` en `shared/… -> kernel/…`).

Con `--split-legacy` (partir un crate legacy en crates por capa, en el commit
que mueve cada `mod.rs` de capa a su `lib.rs`), la garantía es la misma para
el código: en cada `.rs`, movido o no, solo cambian líneas de una sentencia
`use` o una declaración `mod`. Lo demás se relaja, porque partir un crate
reescribe rutas y manifiestos:

- no se exige que esas líneas nombren algo movido (rustfmt reordena los `use`
  de varias líneas, y `crate::domain::X` pasa a `iam_domain::X`), pero cada
  `.rs` importa los mismos nombres (en mayúscula) antes y después;
- un archivo de módulos (solo `mod`, `use`, atributos que ocupan la línea y
  comentarios: el `lib.rs` del crate legacy, un `mod.rs` de capa que pasa a ser
  un `lib.rs` distinto) puede agregarse o borrarse; `#[path]` no, y los
  atributos que no son `cfg` ni `doc` (`#![allow(…)]`) se listan;
- los `mod` quitados y agregados cuadran, salvo los de capa (`domain`,
  `application`…) y los de archivos movidos: un `mod tests;` quitado deja sus
  tests sin compilar;
- los manifiestos (`Cargo.toml`, `Cargo.lock`) y `baseline.txt` pueden
  cambiar, agregarse o borrarse: se listan para la revisión. La línea base no
  puede crecer; las entradas que la partición cierra se listan.

Límites: no entiende comentarios de bloque ni strings, así que una línea que
empieza por `use` dentro de un comentario de bloque cuenta como un `use`; y no
comprueba que el `use` nuevo apunte al mismo ítem (con `--split-legacy`, solo
que importe los mismos nombres). Eso queda para la revisión.

Imprime el resumen y sale con 1 si algo no cumple.
"""

import os
import re
import subprocess
import sys

USE_START = re.compile(r"^\s*(pub(\([^)]*\))?\s+)?use\b")
MOD_DECL = re.compile(r"^\s*(pub(\([^)]*\))?\s+)?mod\s+\w+\s*;\s*$")
HUNK = re.compile(r"^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@")
MANIFESTS = ("Cargo.toml", "Cargo.lock")
# Con `--split-legacy`: se listan para la revisión. La línea base, además, no
# puede crecer.
BASELINE = "baseline.txt"
REVIEWED = (*MANIFESTS, BASELINE)
# Módulos de capa que, al partir, pasan a ser crates: su `mod` desaparece.
LAYERS = {"domain", "application", "infrastructure", "api", "http"}
MOD_NAME = re.compile(r"\bmod\s+(\w+)")
IMPORTED = re.compile(r"\b[A-Z]\w*")


def is_named(path, names):
    """¿El nombre del archivo (no solo el final de la ruta) es uno de `names`?"""
    return os.path.basename(path) in names


def moved_names(renames):
    """Componentes de ruta que cambian en algún renombre, viejos y nuevos."""
    names = set()
    for source, target in renames:
        old, new = source.split("/"), target.split("/")
        for a, b in zip(old, new):
            if a != b:
                names.update({a.removesuffix(".rs"), b.removesuffix(".rs")})
    return names


def names_moved(line, names):
    return any(re.search(rf"\b{re.escape(n)}\b", line) for n in names)


def git(*args):
    return subprocess.run(
        ["git", *args], check=True, capture_output=True, text=True
    ).stdout


def use_lines(text):
    """Números de línea (desde 1) que pertenecen a una sentencia `use` o a una
    declaración de módulo."""
    lines = text.splitlines()
    allowed = set()
    inside = False
    for number, line in enumerate(lines, start=1):
        if not inside and USE_START.match(line):
            inside = True
        if inside:
            if ";" in line:
                inside = False
                # Después del `;` que cierra el `use`, solo un comentario.
                rest = line.split(";", 1)[1].strip()
                if rest and not rest.startswith("//"):
                    continue
            allowed.add(number)
        elif MOD_DECL.match(line):
            allowed.add(number)
    return allowed


def diff_of(parent, commit, source, target):
    """`git diff -U0` de `parent:source` contra `commit:target`."""
    if source == target:
        return git("diff", "-U0", "--no-color", parent, commit, "--", source)
    return git("diff", "-U0", "--no-color", f"{parent}:{source}", f"{commit}:{target}")


def changed_lines(diff):
    """Líneas quitadas (en el padre) y agregadas (en el commit) de un diff."""
    removed, added = [], []
    for line in diff.splitlines():
        match = HUNK.match(line)
        if not match:
            continue
        old_start, old_len, new_start, new_len = match.groups()
        old_len = 1 if old_len is None else int(old_len)
        new_len = 1 if new_len is None else int(new_len)
        removed.extend(range(int(old_start), int(old_start) + old_len))
        added.extend(range(int(new_start), int(new_start) + new_len))
    return removed, added


def changed_text(diff):
    """Texto de las líneas quitadas y agregadas de un diff."""
    removed, added = [], []
    for line in diff.splitlines():
        if line.startswith(("---", "+++")):
            continue
        if line.startswith("-"):
            removed.append(line[1:])
        elif line.startswith("+"):
            added.append(line[1:])
    return removed, added


def attribute(line):
    """Un atributo que ocupa la línea entera, balanceado (`#[cfg(test)]`,
    `#![allow(x)]`), o `None`."""
    text = line.strip()
    if not text.startswith(("#[", "#![")):
        return None
    depth = 0
    for i, char in enumerate(text):
        if char == "[":
            depth += 1
        elif char == "]":
            depth -= 1
            if depth == 0:
                return text if i == len(text) - 1 else None
    return None


def module_file(text):
    """Si solo declara módulos (`mod`, `use`, atributos, comentarios y
    blancos), los atributos para la revisión (`#![…]` y los que no son `cfg`
    ni `doc`); si no, `None`. `#[path]` no se admite: trae código de otro
    lado."""
    ok = use_lines(text)
    listed = []
    for number, line in enumerate(text.splitlines(), start=1):
        stripped = line.strip()
        if number in ok or not stripped or stripped.startswith("//"):
            continue
        attr = attribute(line)
        if attr is None or attr.startswith("#[path"):
            return None
        if attr.startswith("#!") or not attr.startswith(("#[cfg", "#[doc")):
            listed.append(attr)
    return listed


def module_of(path):
    """`x` de `…/x.rs` o `…/x/mod.rs`; `None` para `lib.rs` y `main.rs`."""
    parts = path.split("/")
    if parts[-1] == "mod.rs" and len(parts) > 1:
        return parts[-2]
    stem = parts[-1].removesuffix(".rs")
    return None if stem in ("lib", "main") else stem


def entries_of(text):
    """Entradas de una línea base: sin blancos ni comentarios."""
    return [l.strip() for l in text.splitlines() if l.strip() and not l.lstrip().startswith("#")]


def check_rs(parent, commit, source, target, names, mods=None):
    """Problema de un `.rs` cuyos cambios no son solo `use` o `mod` que nombran
    lo movido, o `None` con el resumen. Con `names` en `None` (partir un
    crate), los `use` no tienen que nombrar lo movido, pero tienen que importar
    los mismos nombres, y los `mod` quitados y agregados se suman a `mods`."""
    diff = diff_of(parent, commit, source, target)
    removed, added = changed_lines(diff)
    removed_text, added_text = changed_text(diff)
    old_ok = use_lines(git("show", f"{parent}:{source}"))
    new_ok = use_lines(git("show", f"{commit}:{target}"))
    bad = [f"-{n}" for n in removed if n not in old_ok]
    bad += [f"+{n}" for n in added if n not in new_ok]
    if bad:
        return f"{target}: líneas fuera de un `use` ({', '.join(bad)})", None
    if names is None:
        for side, lines in (("-", removed_text), ("+", added_text)):
            mods[side].update(m for l in lines for m in MOD_NAME.findall(l))
        before = {i for l in removed_text if not MOD_NAME.search(l) for i in IMPORTED.findall(l)}
        after = {i for l in added_text if not MOD_NAME.search(l) for i in IMPORTED.findall(l)}
        if before != after:
            return (
                f"{target}: los `use` importan otros nombres: "
                f"-{sorted(before - after)} +{sorted(after - before)}",
                None,
            )
        return None, f"{target} (-{len(removed)} +{len(added)})"
    foreign = [l for l in removed_text + added_text if not names_moved(l, names)]
    if foreign:
        return f"{target}: `use` que no nombran lo movido: {foreign}", None
    return None, f"{target} (-{len(removed)} +{len(added)})"


def main():
    args = sys.argv[1:]
    split = "--split-legacy" in args
    args = [a for a in args if a != "--split-legacy"]
    commit = args[0] if args else "HEAD"
    parent = f"{commit}^"
    try:
        git("rev-parse", "--verify", "--quiet", parent)
    except subprocess.CalledProcessError:
        print(f"{commit} no tiene padre: no es un commit de movimiento.")
        return 1
    fields = git("diff", "-z", "-M", "--name-status", parent, commit).split("\0")
    entries = []
    while fields and fields[0]:
        kind = fields.pop(0)
        count = 2 if kind[0] in "RC" else 1
        entries.append((kind, fields[:count]))
        del fields[:count]

    renamed = [(p[0], p[1]) for k, p in entries if k.startswith("R")]
    names = moved_names(renamed)
    # Partir: las líneas `use` no tienen que nombrar lo movido (`None`).
    rs_names = None if split else names
    problems = []
    renames, uses, manifests = [], [], []
    mods = {"-": set(), "+": set()}
    baseline = {"-": [], "+": []}

    for kind, paths in entries:
        if kind.startswith("R"):
            similarity = int(kind[1:])
            source, target = paths
            renames.append(f"{source} -> {target} ({similarity} %)")
            if similarity == 100:
                continue
            if split and is_named(target, REVIEWED):
                manifests.append(f"{target} (movido con cambios, {similarity} %)")
                if is_named(target, (BASELINE,)):
                    baseline["-"] += entries_of(git("show", f"{parent}:{source}"))
                    baseline["+"] += entries_of(git("show", f"{commit}:{target}"))
                continue
            if split and target.endswith(".rs"):
                problem, summary = check_rs(
                    parent, commit, source, target, rs_names, mods
                )
                if problem:
                    problems.append(problem)
                else:
                    uses.append(summary)
                continue
            problems.append(f"{target}: movido con cambios ({similarity} %)")
            continue
        path = paths[0]
        # Partir un crate legacy: manifiestos, línea base y archivos de módulos.
        if split and is_named(path, REVIEWED):
            state = {"A": "nuevo", "D": "borrado", "M": "modificado"}.get(kind, kind)
            manifests.append(f"{path} ({state})")
            if is_named(path, (BASELINE,)):
                if kind != "A":
                    baseline["-"] += entries_of(git("show", f"{parent}:{path}"))
                if kind != "D":
                    baseline["+"] += entries_of(git("show", f"{commit}:{path}"))
            continue
        if split and kind in "AD" and path.endswith(".rs"):
            side = commit if kind == "A" else parent
            text = git("show", f"{side}:{path}")
            listed = module_file(text)
            if listed is not None:
                state = "nuevo" if kind == "A" else "borrado"
                uses.append(f"{path} ({state}, solo declara módulos)")
                uses.extend(f"    {path}: `{a}`" for a in listed)
                mods["+" if kind == "A" else "-"].update(MOD_NAME.findall(text))
                continue
        if kind != "M":
            problems.append(f"{path}: {kind} fuera de un renombre")
            continue
        removed_text, added_text = changed_text(diff_of(parent, commit, path, path))
        foreign = [l for l in removed_text + added_text if not names_moved(l, names)]
        if is_named(path, MANIFESTS):
            if foreign:
                problems.append(f"{path}: líneas que no nombran lo movido: {foreign}")
            else:
                manifests.append(path)
                manifests.extend(f"    -{l}" for l in removed_text)
                manifests.extend(f"    +{l}" for l in added_text)
            continue
        if not path.endswith(".rs"):
            problems.append(f"{path}: modificado y no es .rs ni un manifiesto")
            continue
        problem, summary = check_rs(parent, commit, path, path, rs_names, mods)
        if problem:
            problems.append(problem)
        else:
            uses.append(summary)

    closed = []
    if split:
        # Un `mod x` sin par es válido si `x.rs` o `x/mod.rs` se movió: su
        # contenido viene de un renombre.
        moved = {
            module_of(path)
            for source, target in renamed
            for path in (source, target)
        }
        for side, label in (("-", "quitados"), ("+", "agregados")):
            other = "+" if side == "-" else "-"
            alone = sorted(mods[side] - mods[other] - LAYERS - moved)
            if alone:
                problems.append(f"`mod` {label} sin su par: {', '.join(alone)}")
        if len(baseline["+"]) > len(baseline["-"]):
            problems.append(
                f"la línea base crece ({len(baseline['-'])} -> {len(baseline['+'])} entradas)"
            )
        closed = sorted(set(baseline["-"]) - set(baseline["+"]))

    print(f"Commit {git('rev-parse', '--short', commit).strip()}")
    print(f"Nombres movidos: {', '.join(sorted(names)) or 'ninguno'}")
    print(f"\nRenombres ({len(renames)}):")
    print("\n".join(f"  {r}" for r in renames) or "  ninguno")
    print(f"\n.rs con solo cambios en `use` o `mod` ({len(uses)}):")
    print("\n".join(f"  {u}" for u in uses) or "  ninguno")
    print(f"\nManifiestos ({sum(1 for m in manifests if not m.startswith('    '))}):")
    print("\n".join(f"  {m}" for m in manifests) or "  ninguno")
    if closed:
        print(f"\nEntradas de la línea base que se cierran ({len(closed)}):")
        print("\n".join(f"  {e}" for e in closed))
    if problems:
        print(f"\nNo cumple ({len(problems)}):")
        print("\n".join(f"  {p}" for p in problems))
        return 1
    print("\nOK: el commit solo mueve archivos y ajusta rutas.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
