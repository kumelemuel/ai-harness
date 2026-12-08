"""Tests del script de release y del pre-push (VER-1 aplicado al proceso).

`release.py` crea un tag solo si el PR está mergeado en `main`, el CI del
merge commit está en verde y el tag apunta a ese merge commit. Si un paso
falla, se detiene sin crear nada. `pre_push.py` bloquea el push si la suite
del verificador o el verificador fallan.

    python3 -m unittest discover -s scripts/tests
"""

from __future__ import annotations

import json
import sys
import unittest
from pathlib import Path

SCRIPTS = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(SCRIPTS))

import pre_push  # noqa: E402
import release  # noqa: E402

MERGE = "e865ef9c180eebb1e0ca48d4aa07a7277ba68cc7"
HEAD = "2c9fd66aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"

CHANGELOG = """# Changelog

## 1.3.0 — 2026-12-04

Plugins: `craft-backend` 1.3.0, `craft-web` 1.0.0-rc.1 (sin cambios).

### Agregado
- algo
"""


class FakeWorld:
    """`gh` y `git` simulados: un PR mergeado con el CI en verde, salvo que el
    test cambie algo. Registra cada comando que modifica algo."""

    def __init__(self) -> None:
        self.pr = {
            "state": "MERGED",
            "baseRefName": "main",
            "mergeCommit": {"oid": MERGE},
            "number": 66,
        }
        self.check_runs = [
            {"name": "Verificador de consistencia", "status": "completed", "conclusion": "success"},
            {"name": "Plantilla Rust", "status": "completed", "conclusion": "success"},
            {"name": "Plantilla Astro, e2e y Lighthouse", "status": "completed", "conclusion": "skipped"},
        ]
        self.parents = [MERGE, "6234ba3", HEAD]
        self.on_main = True
        self.changelog = CHANGELOG
        self.local_tags: dict[str, str] = {}
        self.remote_tags: set[str] = set()
        self.tag_points_to: str | None = None
        self.writes: list[tuple[str, ...]] = []

    def gh(self, *args: str) -> str:
        if args[:2] == ("pr", "view"):
            return json.dumps(self.pr)
        if args[:2] == ("repo", "view"):
            return "kumelemuel/ai-harness"
        if args[0] == "api" and args[1].endswith("/check-runs"):
            return json.dumps({"total_count": len(self.check_runs), "check_runs": self.check_runs})
        raise AssertionError(f"gh inesperado: {args}")

    def git(self, *args: str) -> str:
        if args[0] == "fetch":
            return ""
        if args[:2] == ("rev-list", "--parents"):
            return " ".join(self.parents)
        if args[:2] == ("merge-base", "--is-ancestor"):
            if not self.on_main:
                raise release.CommandFailed(args, "no es ancestro")
            return ""
        if args[0] == "show":
            return self.changelog
        if args[:3] == ("rev-parse", "-q", "--verify"):
            name = args[3].removeprefix("refs/tags/")
            if name not in self.local_tags:
                raise release.CommandFailed(args, "")
            return self.local_tags[name]
        if args[0] == "ls-remote":
            name = args[-1].removeprefix("refs/tags/")
            return f"abc\trefs/tags/{name}" if name in self.remote_tags else ""
        if args[:2] == ("tag", "-a"):
            self.writes.append(args)
            name, sha = args[2], args[-1]
            self.local_tags[name] = self.tag_points_to or sha
            return ""
        if args[0] == "rev-parse":
            name = args[1].removesuffix("^{commit}")
            return self.local_tags[name]
        if args[:2] == ("tag", "-d"):
            self.writes.append(args)
            self.local_tags.pop(args[2], None)
            return ""
        if args[0] == "push":
            self.writes.append(args)
            return ""
        raise AssertionError(f"git inesperado: {args}")


def run(world: FakeWorld, dry_run: bool = False) -> tuple[int, str]:
    lines: list[str] = []
    code = release.release(66, gh=world.gh, git=world.git, out=lines.append, dry_run=dry_run)
    return code, "\n".join(lines)


class Release(unittest.TestCase):
    def test_tags_the_merge_commit_and_pushes(self) -> None:
        world = FakeWorld()

        code, output = run(world)

        self.assertEqual(code, 0, output)
        self.assertEqual(world.local_tags, {"v1.3.0": MERGE})
        tag = next(w for w in world.writes if w[:2] == ("tag", "-a"))
        self.assertEqual(tag[-1], MERGE)
        self.assertIn("craft-backend 1.3.0", " ".join(tag))
        self.assertIn(("push", "origin", "refs/tags/v1.3.0"), world.writes)

    def test_dry_run_creates_nothing(self) -> None:
        world = FakeWorld()

        code, output = run(world, dry_run=True)

        self.assertEqual(code, 0, output)
        self.assertEqual(world.writes, [])
        self.assertIn("v1.3.0", output)

    def assert_stops(self, world: FakeWorld, reason: str) -> None:
        code, output = run(world)
        self.assertNotEqual(code, 0, output)
        self.assertIn(reason, output)
        self.assertEqual(world.writes, [], "no crea ni sube nada")

    def test_an_open_pr_stops(self) -> None:
        world = FakeWorld()
        world.pr["state"] = "OPEN"
        world.pr["mergeCommit"] = None
        self.assert_stops(world, "no está mergeado")

    def test_a_pr_into_another_branch_stops(self) -> None:
        world = FakeWorld()
        world.pr["baseRefName"] = "development"
        self.assert_stops(world, "no apunta a main")

    def test_a_failed_check_stops(self) -> None:
        world = FakeWorld()
        world.check_runs[0]["conclusion"] = "failure"
        self.assert_stops(world, "Verificador de consistencia")

    def test_a_pending_check_stops(self) -> None:
        world = FakeWorld()
        world.check_runs[1] = {"name": "Plantilla Rust", "status": "in_progress", "conclusion": None}
        self.assert_stops(world, "Plantilla Rust")

    def test_no_checks_stops(self) -> None:
        world = FakeWorld()
        world.check_runs = []
        self.assert_stops(world, "sin CI")

    def test_a_commit_that_is_not_a_merge_stops(self) -> None:
        world = FakeWorld()
        world.parents = [MERGE, "6234ba3"]
        self.assert_stops(world, "no es un merge commit")

    def test_a_merge_commit_outside_main_stops(self) -> None:
        world = FakeWorld()
        world.on_main = False
        self.assert_stops(world, "no está en origin/main")

    def test_an_unreleased_changelog_stops(self) -> None:
        world = FakeWorld()
        world.changelog = "# Changelog\n\n## Sin publicar\n\n### Agregado\n- algo\n"
        self.assert_stops(world, "sin versión")

    def test_an_existing_local_tag_stops(self) -> None:
        world = FakeWorld()
        world.local_tags["v1.3.0"] = "6234ba3"
        self.assert_stops(world, "ya existe")

    def test_an_existing_remote_tag_stops(self) -> None:
        world = FakeWorld()
        world.remote_tags.add("v1.3.0")
        self.assert_stops(world, "ya existe")

    def test_a_tag_on_another_commit_is_deleted_and_not_pushed(self) -> None:
        world = FakeWorld()
        world.tag_points_to = "6234ba3"

        code, output = run(world)

        self.assertNotEqual(code, 0, output)
        self.assertIn("no apunta al merge commit", output)
        self.assertNotIn("v1.3.0", world.local_tags)
        self.assertFalse(any(w[0] == "push" for w in world.writes))


class VersionOf(unittest.TestCase):
    def test_a_plugins_line_that_wraps_is_read_whole(self) -> None:
        changelog = (
            "# Changelog\n\n## 1.3.1 — 2026-12-08\n\n"
            "Plugins: `craft-backend` 1.3.0 (sin cambios), `craft-web` 1.0.0-rc.1 (sin\n"
            "cambios).\n\n### Agregado\n- algo\n"
        )

        version, plugins = release.version_of(changelog)

        self.assertEqual(version, "1.3.1")
        self.assertEqual(
            plugins, "craft-backend 1.3.0 (sin cambios), craft-web 1.0.0-rc.1 (sin cambios)."
        )


class PrePush(unittest.TestCase):
    def test_passes_when_every_check_passes(self) -> None:
        lines: list[str] = []
        code = pre_push.run_checks([("ok", [sys.executable, "-c", "pass"])], out=lines.append)
        self.assertEqual(code, 0, lines)

    def test_blocks_and_names_the_failing_check(self) -> None:
        lines: list[str] = []
        checks = [
            ("ok", [sys.executable, "-c", "pass"]),
            ("suite rota", [sys.executable, "-c", "raise SystemExit(1)"]),
        ]
        code = pre_push.run_checks(checks, out=lines.append)
        self.assertEqual(code, 1)
        self.assertIn("suite rota", "\n".join(lines))

    def test_checks_are_the_verifier_suite_and_the_verifier(self) -> None:
        commands = [" ".join(c) for _, c in pre_push.CHECKS]
        self.assertTrue(any("unittest discover -s scripts/tests" in c for c in commands))
        self.assertTrue(any(c.endswith("scripts/check_harness.py") for c in commands))


if __name__ == "__main__":
    unittest.main()
