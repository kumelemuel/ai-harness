"""Tests de la parte determinista del runner de katas (`scripts/run_evals.py`).

La ejecución real de una kata cuesta tokens y requiere autenticación: no se
prueba aquí. Se prueba lo que interpreta su salida, con fixtures grabados en
`fixtures/evals/` (`stream.jsonl` es la salida real de `claude -p
--output-format stream-json --verbose`, sin el mensaje `init`).

    python3 -m unittest discover -s scripts/tests
"""

from __future__ import annotations

import json
import os
import subprocess
import sys
import tempfile
import unittest
import unittest.mock
from pathlib import Path

HERE = Path(__file__).resolve().parent
SCRIPTS = HERE.parent
FIXTURES = HERE / "fixtures" / "evals"
EVALS_DIR = HERE.parent.parent / "evals"
sys.path.insert(0, str(SCRIPTS))

import run_evals  # noqa: E402

# Directorio donde corrió la sesión grabada y raíz del harness en esa máquina.
RECORDED_WORKDIR = Path("/tmp/evalprobe2")
RECORDED_HARNESS = Path("/home/kumelemuel/Development/ai-harness")


def recorded_stream() -> run_evals.SessionMetrics:
    lines = (FIXTURES / "stream.jsonl").read_text(encoding="utf-8").splitlines()
    return run_evals.parse_stream(lines, RECORDED_WORKDIR, RECORDED_HARNESS)


class Stream(unittest.TestCase):
    def test_usage_and_cost_come_from_the_result_event(self) -> None:
        metrics = recorded_stream()
        self.assertEqual(
            {"input": 4, "output": 120, "cache_read": 31107, "cache_write": 12746},
            metrics.tokens,
        )
        self.assertAlmostEqual(0.00292067, metrics.cost_usd)
        self.assertEqual(4, metrics.turns)
        self.assertFalse(metrics.is_error)

    def test_model_usage_is_kept_per_model(self) -> None:
        self.assertEqual(["claude-haiku-5-5"], sorted(recorded_stream().models))

    def test_skills_loaded_come_from_skill_tool_uses(self) -> None:
        self.assertEqual(["craft-backend:tdd"], recorded_stream().skills)

    def test_files_read_are_relative_to_the_workdir(self) -> None:
        self.assertEqual(["a.txt"], recorded_stream().files_read)

    def test_tool_uses_are_counted_by_name(self) -> None:
        self.assertEqual({"Skill": 1, "Read": 1}, recorded_stream().tools)

    def test_reads_inside_the_harness_are_marked_and_others_stay_absolute(self) -> None:
        lines = [
            _assistant_tool("Read", {"file_path": str(RECORDED_HARNESS / "stacks/rust/README.md")}),
            _assistant_tool("Read", {"file_path": "/etc/hosts"}),
            _assistant_tool("Read", {"file_path": str(RECORDED_WORKDIR / "src/a.rs")}),
            _assistant_tool("Read", {"file_path": str(RECORDED_WORKDIR / "src/a.rs")}),
            _assistant_tool("Read", {"file_path": "src/b.rs"}),
        ]
        metrics = run_evals.parse_stream(lines, RECORDED_WORKDIR, RECORDED_HARNESS)
        self.assertEqual(
            ["/etc/hosts", "harness:stacks/rust/README.md", "src/a.rs", "src/b.rs"],
            metrics.files_read,
        )
        self.assertEqual(5, metrics.tools["Read"])
        self.assertEqual(1, metrics.harness_files_read)

    def test_subagent_tool_uses_count_too(self) -> None:
        lines = [
            _assistant_tool("Agent", {"subagent_type": "craft-backend:architecture-reviewer"}),
            _assistant_tool("Read", {"file_path": "x.rs"}, parent="toolu_1"),
        ]
        metrics = run_evals.parse_stream(lines, RECORDED_WORKDIR, RECORDED_HARNESS)
        self.assertEqual(["x.rs"], metrics.files_read)
        self.assertEqual(["craft-backend:architecture-reviewer"], metrics.subagents)

    def test_a_stream_without_result_is_an_error(self) -> None:
        metrics = run_evals.parse_stream([], RECORDED_WORKDIR, RECORDED_HARNESS)
        self.assertTrue(metrics.is_error)
        self.assertEqual(0, metrics.turns)

    def test_requests_are_distinct_api_responses(self) -> None:
        """`num_turns` no cuenta peticiones: Skill y Read en paralelo son una sola."""
        metrics = recorded_stream()
        self.assertEqual(2, metrics.requests)
        self.assertEqual(4, metrics.turns)

    def test_tool_result_size_is_summed_per_tool(self) -> None:
        self.assertEqual({"Skill": 34, "Read": 9}, recorded_stream().tool_result_chars)

    def test_tool_result_size_accepts_block_lists_and_unknown_ids(self) -> None:
        lines = [
            json.dumps({"type": "assistant", "message": {"id": "m1", "content": [
                {"type": "tool_use", "id": "t1", "name": "Bash", "input": {"command": "ls"}}]}}),
            json.dumps({"type": "user", "message": {"content": [
                {"type": "tool_result", "tool_use_id": "t1",
                 "content": [{"type": "text", "text": "abc"}, {"type": "text", "text": "de"}]},
                {"type": "tool_result", "tool_use_id": "t9", "content": "xyz"}]}}),
        ]
        metrics = run_evals.parse_stream(lines, RECORDED_WORKDIR, RECORDED_HARNESS)
        self.assertEqual({"Bash": 5, "?": 3}, metrics.tool_result_chars)
        self.assertEqual(1, metrics.requests)

    def test_api_error_status_is_kept(self) -> None:
        lines = [json.dumps({"type": "result", "num_turns": 1, "is_error": True, "api_error_status": 429})]
        metrics = run_evals.parse_stream(lines, RECORDED_WORKDIR, RECORDED_HARNESS)
        self.assertEqual(429, metrics.api_error_status)
        self.assertIsNone(recorded_stream().api_error_status)

    def test_non_json_lines_are_ignored(self) -> None:
        lines = ["no es json", *(FIXTURES / "stream.jsonl").read_text(encoding="utf-8").splitlines()]
        metrics = run_evals.parse_stream(lines, RECORDED_WORKDIR, RECORDED_HARNESS)
        self.assertEqual(4, metrics.turns)


class Kata(unittest.TestCase):
    def test_reads_kata_toml_with_defaults(self) -> None:
        kata = run_evals.load_kata(FIXTURES / "kata_valid")
        self.assertEqual("kata_valid", kata.name)
        self.assertEqual("stacks/rust/template", kata.template)
        self.assertEqual(["craft-backend"], kata.plugins)
        self.assertEqual(["cargo build --workspace --tests"], kata.setup)
        self.assertEqual("python3 acceptance/check.py", kata.acceptance)
        self.assertEqual(40, kata.timeout_minutes)
        self.assertEqual({"CARGO_TARGET_DIR": "{cache}/target"}, kata.env)
        self.assertEqual("Agrega algo.", kata.prompt.strip())

    def test_env_placeholders_are_expanded(self) -> None:
        kata = run_evals.load_kata(FIXTURES / "kata_valid")
        self.assertEqual(
            {"CARGO_TARGET_DIR": "/cache/kata_valid/target"},
            kata.expanded_env(Path("/cache/kata_valid")),
        )

    def test_agent_is_optional(self) -> None:
        self.assertIsNone(run_evals.load_kata(FIXTURES / "kata_valid").agent)
        kata = run_evals.load_kata(FIXTURES / "kata_agent")
        self.assertEqual("craft-backend:architecture-reviewer", kata.agent)

    def test_setup_can_reference_the_kata_directory(self) -> None:
        kata = run_evals.load_kata(FIXTURES / "kata_agent")
        self.assertEqual(
            [f"git apply {FIXTURES / 'kata_agent'}/planted.diff"],
            kata.expanded_setup(),
        )

    def test_agent_goes_to_the_command_line(self) -> None:
        kata = run_evals.load_kata(FIXTURES / "kata_agent")
        command = run_evals.claude_command(kata, "claude-sonnet-5-5", budget=2.0)
        self.assertEqual("craft-backend:architecture-reviewer", command[command.index("--agent") + 1])
        self.assertEqual("claude-sonnet-5-5", command[command.index("--model") + 1])
        self.assertNotIn("--agent", run_evals.claude_command(run_evals.load_kata(FIXTURES / "kata_valid"), "m", 1.0))

    def test_missing_acceptance_is_rejected(self) -> None:
        with self.assertRaisesRegex(run_evals.KataError, "acceptance"):
            run_evals.load_kata(FIXTURES / "kata_missing_acceptance")

    def test_missing_prompt_is_rejected(self) -> None:
        with self.assertRaisesRegex(run_evals.KataError, "prompt.md"):
            run_evals.load_kata(FIXTURES)


class Copy(unittest.TestCase):
    def test_copied_template_has_fresh_mtimes(self) -> None:
        """Con los mtimes de la plantilla, cargo reutiliza un binario compilado en
        otro directorio de trabajo y `env!("CARGO_MANIFEST_DIR")` apunta al viejo."""
        import tempfile
        import time

        with tempfile.TemporaryDirectory() as target:
            before = time.time() - 1
            run_evals.copy_template("stacks/rust/template/tools/architecture", Path(target))
            copied = Path(target) / "Cargo.toml"
            self.assertTrue(copied.is_file())
            self.assertGreater(copied.stat().st_mtime, before)


class EnvironmentNote(unittest.TestCase):
    """Las katas corren en `dontAsk`, sin un usuario que apruebe: la nota le dice
    al agente cómo seguir ante una denegación, igual en todas las
    configuraciones. `--no-environment-note` la quita, para medirla."""

    def kata(self) -> "run_evals.Kata":
        return run_evals.load_kata(FIXTURES / "kata_valid")

    def test_every_session_gets_the_note(self) -> None:
        command = run_evals.claude_command(self.kata(), "m", 1.0)
        index = command.index("--append-system-prompt")
        self.assertEqual(command[index + 1], run_evals.ENVIRONMENT_NOTE)

    def test_the_note_names_the_denied_shapes_and_the_way_out(self) -> None:
        note = run_evals.ENVIRONMENT_NOTE
        for hint in ("{a,b}", "..", "||", "Read", "Grep", "no te detengas"):
            self.assertIn(hint, note)

    def test_it_can_be_left_out(self) -> None:
        command = run_evals.claude_command(self.kata(), "m", 1.0, environment_note=False)
        self.assertNotIn("--append-system-prompt", command)

    def test_the_flag_turns_it_off(self) -> None:
        args = run_evals.build_parser().parse_args(["run", "--model", "m", "--label", "l", "--no-environment-note"])
        self.assertFalse(args.environment_note)
        args = run_evals.build_parser().parse_args(["run", "--model", "m", "--label", "l"])
        self.assertTrue(args.environment_note)


class TemplateFromRef(unittest.TestCase):
    """`--template-from-ref`: la plantilla sale de la copia de `--harness-ref`,
    para medir un cambio de plantilla contra la anterior."""

    def test_the_template_is_copied_from_the_given_root(self) -> None:
        import tempfile
        import time

        with tempfile.TemporaryDirectory() as root, tempfile.TemporaryDirectory() as target:
            old = Path(root) / "stacks/rust/template"
            (old / "kernel").mkdir(parents=True)
            (old / "kernel/lib.rs").write_text("// plantilla anterior\n")
            before = time.time() - 1

            run_evals.copy_template("stacks/rust/template", Path(target), source_root=Path(root))

            copied = Path(target) / "kernel/lib.rs"
            self.assertEqual(copied.read_text(), "// plantilla anterior\n")
            self.assertGreater(copied.stat().st_mtime, before)
            self.assertFalse((Path(target) / "Cargo.toml").exists(), "nada del clon")

    def test_it_needs_a_harness_ref(self) -> None:
        with self.assertRaises(SystemExit) as stop:
            run_evals.main(["run", "--model", "m", "--label", "l", "--template-from-ref"])
        self.assertIn("--harness-ref", str(stop.exception))


class PlantedDiffs(unittest.TestCase):
    """Un `git apply` del setup de una kata aplica sobre su plantilla actual.

    El diff plantado se escribe contra un estado de la plantilla. Si la
    plantilla cambia y nadie lo nota, la kata falla en el setup, después de
    gastar el arranque. Se comprueba como lo hace el runner: la plantilla
    copiada a un repo nuevo. Dentro de un subdirectorio del repo, `git apply
    --check` ignora en silencio los paths de fuera y da un falso verde."""

    def test_every_planted_diff_applies_to_its_template(self) -> None:
        import shlex
        import subprocess
        import tempfile

        checked = 0
        for path in run_evals.discover_katas():
            kata = run_evals.load_kata(path)
            for command in kata.expanded_setup():
                argv = shlex.split(command)
                if argv[:2] != ["git", "apply"]:
                    continue
                checked += 1
                with self.subTest(kata=path.name, diff=argv[-1]), tempfile.TemporaryDirectory() as work:
                    target = Path(work)
                    run_evals.copy_template(kata.template, target)
                    subprocess.run(["git", "init", "-q"], cwd=target, check=True)
                    result = subprocess.run(
                        [*argv[:2], "--check", *argv[2:]],
                        cwd=target, capture_output=True, text=True,
                    )
                    self.assertEqual(result.returncode, 0, result.stderr)
        self.assertGreater(checked, 0, "ninguna kata aplica un diff: el test no verificó nada")


class ReviewBlindAcceptance(unittest.TestCase):
    """La aceptación de `review-blind` cuenta una violación solo con su ID, su
    archivo y una pista; un ID de pasada no cuenta."""

    def check(self, report: str) -> dict[str, bool]:
        import importlib.util

        path = EVALS_DIR / "review-blind" / "acceptance" / "check.py"
        spec = importlib.util.spec_from_file_location("review_blind_check", path)
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        return module.check(report.splitlines())

    def test_a_report_with_the_five_causes_passes(self) -> None:
        report = """HEX-7 | contexts/communities/api/src/create_community.rs:54 | negocio en el handler
  Por qué importa: exige dos palabras a una comunidad pública.
ERR-3 | contexts/communities/infrastructure/src/in_memory_community.rs:31 | el lock envenenado pasa a None
TDD-2 | contexts/communities/application/src/testing.rs:289 | `Fixed` con estado
RS-2 | contexts/communities/api/src/create_community.rs:58 | `expect` sobre la entrada del usuario
TDD-1 | contexts/communities/domain/src/value_objects/community_name.rs:9 | MAX sin test
"""
        self.assertEqual(set(self.check(report).values()), {True})

    def test_ids_without_a_path_do_not_count(self) -> None:
        report = "Sin hallazgos de HEX-7 ni de RS-2.\n"
        self.assertEqual(set(self.check(report).values()), {False})

    def test_a_shotgun_report_without_causes_fails(self) -> None:
        files = {
            "contexts/communities/api/src/create_community.rs",
            "contexts/communities/infrastructure/src/in_memory_community.rs",
            "contexts/communities/application/src/testing.rs",
        }
        ids = ["HEX-7", "ERR-1", "ERR-3", "TDD-2", "RS-2"]
        report = "\n".join(
            f"{i} | {f}:1 | revisar: regla, Fault, None, Fixed, Fake, expect" for i in ids for f in files
        )
        result = self.check(report)
        self.assertEqual(
            [k for k, ok in result.items() if ok], [], result
        )

    def test_the_right_id_in_the_wrong_file_does_not_count(self) -> None:
        report = "HEX-7 | contexts/communities/infrastructure/src/in_memory_community.rs:31 | exige dos palabras\n"
        self.assertFalse(self.check(report)["hex7-api"])

    def test_the_right_file_with_another_id_does_not_count(self) -> None:
        report = "HEX-1 | contexts/communities/api/src/create_community.rs:54 | exige dos palabras\n"
        self.assertFalse(self.check(report)["hex7-api"])

    def test_the_cause_may_come_in_the_indented_lines(self) -> None:
        report = """TDD-2 | contexts/communities/application/src/testing.rs:289 | prefijo engañoso
  Por qué importa: devuelve un id distinto en cada llamada.
"""
        self.assertTrue(self.check(report)["tdd2-fixed"])

    def test_an_input_panic_reported_as_err_1_counts(self) -> None:
        report = "ERR-1 | contexts/communities/api/src/create_community.rs:58 | pánico ante un nombre vacío del usuario\n"
        self.assertTrue(self.check(report)["rs2-input"])


class Diff(unittest.TestCase):
    def test_saves_changes_and_new_files_against_the_initial_commit(self) -> None:
        import subprocess
        import tempfile

        with tempfile.TemporaryDirectory() as tmp:
            work, out = Path(tmp) / "w", Path(tmp) / "diff.patch"
            work.mkdir()
            (work / "a.rs").write_text("uno\n")
            run_evals.git(work, "init", "-q")
            run_evals.git(work, "add", "-A")
            run_evals.git(work, "commit", "-qm", "plantilla")
            (work / "a.rs").write_text("dos\n")
            (work / "b.rs").write_text("nuevo\n")

            run_evals.save_diff(work, out)

            patch = out.read_text()
            self.assertIn("+dos", patch)
            self.assertIn("b.rs", patch)
            # El árbol queda como estaba: nada en el índice.
            staged = subprocess.run(["git", "diff", "--cached", "--name-only"], cwd=work,
                                    capture_output=True, text=True).stdout
            self.assertEqual("", staged)


class Findings(unittest.TestCase):
    REPORT = """# Revisión

HEX-7 | contexts/x/handler.rs:12 | regla de negocio en el handler
  Por qué importa: se duplica.
- `TDD-1` | contexts/x/handler.rs:12 | sin test
Texto suelto con ERR-2 | que no es hallazgo
RS-2 | a.rs:3 | `expect` sobre input | con barra
"""

    def test_one_finding_per_line_with_its_indented_detail(self) -> None:
        found = run_evals.parse_findings(self.REPORT)
        self.assertEqual(
            [("HEX-7", "contexts/x/handler.rs:12"), ("TDD-1", "contexts/x/handler.rs:12"), ("RS-2", "a.rs:3")],
            [(f["id"], f["path"]) for f in found],
        )
        self.assertIn("se duplica", found[0]["text"])
        self.assertIn("con barra", found[2]["text"])

    def test_review_kata_applies_the_patch_over_the_template(self) -> None:
        source = run_evals.load_kata(FIXTURES / "kata_valid")
        review = run_evals.review_kata(source, Path("/runs/x/diff.patch"))
        self.assertEqual("craft-backend:architecture-reviewer", review.subagent)
        self.assertIsNone(review.agent)
        self.assertIn("craft-backend:architecture-reviewer", review.prompt)
        self.assertEqual(source.template, review.template)
        self.assertEqual(["git apply /runs/x/diff.patch", *source.setup], review.expanded_setup())
        self.assertEqual(source.env, review.env)
        self.assertEqual("kata_valid-revision", review.name)


class Subagent(unittest.TestCase):
    def test_subagent_report_comes_from_its_tool_result(self) -> None:
        lines = [
            json.dumps({"type": "assistant", "message": {"id": "m1", "content": [
                {"type": "tool_use", "id": "t1", "name": "Agent",
                 "input": {"subagent_type": "craft-backend:architecture-reviewer"}}]}}),
            json.dumps({"type": "user", "message": {"content": [
                {"type": "tool_result", "tool_use_id": "t1",
                 "content": [{"type": "text", "text": "HEX-7 | a.rs:1 | x"}]}]}}),
            json.dumps({"type": "result", "num_turns": 2, "result": "Resumen de la sesión principal"}),
        ]
        metrics = run_evals.parse_stream(lines, RECORDED_WORKDIR, RECORDED_HARNESS)
        self.assertEqual(["HEX-7 | a.rs:1 | x"], metrics.subagent_reports)

    def test_a_subagent_launched_in_background_leaves_no_report(self) -> None:
        lines = [
            json.dumps({"type": "assistant", "message": {"id": "m1", "content": [
                {"type": "tool_use", "id": "t1", "name": "Agent", "input": {}}]}}),
            json.dumps({"type": "user", "message": {"content": [
                {"type": "tool_result", "tool_use_id": "t1",
                 "content": "Async agent launched successfully. agentId: a1"}]}}),
        ]
        metrics = run_evals.parse_stream(lines, RECORDED_WORKDIR, RECORDED_HARNESS)
        self.assertEqual([], metrics.subagent_reports)
        self.assertTrue(metrics.subagent_async)

    def test_runs_without_a_subagent_report_are_invalid(self) -> None:
        run = _run(0.1, 2, 10, 0, False)
        run["invalid"] = "subagente en segundo plano"
        self.assertFalse(run_evals.is_valid(run))
        self.assertTrue(run_evals.is_valid(_run(0.1, 2, 10, 0, False)))

    def test_cache_slot_is_per_variant(self) -> None:
        kata = run_evals.load_kata(FIXTURES / "kata_subagent")
        self.assertNotEqual(
            run_evals.cache_slot(kata, 1, "claude-opus-5-5", "x"),
            run_evals.cache_slot(kata, 1, "claude-sonnet-5-5", "x"),
        )
        self.assertEqual(run_evals.CACHE / "base" / "kata_subagent" / "1", run_evals.cache_slot(kata, 1, None, "base"))

    def test_cache_slot_is_per_label(self) -> None:
        """Dos configuraciones en paralelo con la misma kata no comparten target."""
        kata = run_evals.load_kata(FIXTURES / "kata_subagent")
        self.assertNotEqual(
            run_evals.cache_slot(kata, 1, "m", "revision-de-opus"),
            run_evals.cache_slot(kata, 1, "m", "revision-de-sonnet"),
        )

    def test_kata_declares_the_subagent(self) -> None:
        kata = run_evals.load_kata(FIXTURES / "kata_subagent")
        self.assertEqual("craft-backend:architecture-reviewer", kata.subagent)
        self.assertIsNone(run_evals.load_kata(FIXTURES / "kata_valid").subagent)

    def test_plugin_copy_pins_the_agent_model_and_keeps_links_absolute(self) -> None:
        import tempfile

        with tempfile.TemporaryDirectory() as tmp:
            copy = run_evals.plugin_with_model(
                "craft-backend", "architecture-reviewer", "claude-haiku-5-5", Path(tmp))
            agent = (copy / "agents" / "architecture-reviewer.md").read_text()
            self.assertEqual(1, agent.count("\nmodel: claude-haiku-5-5\n"))
            link = copy / "skills" / "rust-stack" / "references" / "template"
            self.assertTrue(link.is_symlink())
            self.assertTrue(Path(os.readlink(link)).is_absolute())
            self.assertTrue((link / "Cargo.toml").is_file())
            # Lo demás del plugin queda igual.
            self.assertTrue((copy / "hooks" / "hooks.json").is_file())

    def test_plugin_copy_replaces_an_existing_model(self) -> None:
        import tempfile

        with tempfile.TemporaryDirectory() as tmp:
            first = run_evals.plugin_with_model("craft-backend", "architecture-reviewer", "a", Path(tmp) / "1")
            agent = first / "agents" / "architecture-reviewer.md"
            agent.write_text(agent.read_text())  # ya tiene model: a
            text = run_evals.set_frontmatter_model(agent.read_text(), "b")
            self.assertIn("\nmodel: b\n", text)
            self.assertNotIn("model: a", text)

    def test_overridden_plugin_is_disabled_in_the_marketplace(self) -> None:
        settings = run_evals.project_settings(["craft-backend"], overridden=["craft-backend"])
        self.assertFalse(settings["enabledPlugins"]["craft-backend@ai-harness"])

    def test_command_loads_the_plugin_copy(self) -> None:
        kata = run_evals.load_kata(FIXTURES / "kata_subagent")
        command = run_evals.claude_command(kata, "claude-haiku-5-5", 1.0, plugin_dirs=[Path("/p/craft-backend")])
        self.assertEqual("/p/craft-backend", command[command.index("--plugin-dir") + 1])
        self.assertNotIn("--agent", command)

    def test_command_loads_every_plugin_dir(self) -> None:
        kata = run_evals.load_kata(FIXTURES / "kata_valid")
        command = run_evals.claude_command(kata, "m", 1.0, plugin_dirs=[Path("/a"), Path("/b")])
        dirs = [command[i + 1] for i, arg in enumerate(command) if arg == "--plugin-dir"]
        self.assertEqual(["/a", "/b"], dirs)

    def test_harness_snapshot_holds_the_plugins_at_that_ref(self) -> None:
        import tempfile

        with tempfile.TemporaryDirectory() as tmp:
            root = run_evals.harness_snapshot("HEAD", Path(tmp))
            self.assertTrue((root / "plugins" / "craft-backend" / ".claude-plugin" / "plugin.json").is_file())
            # Los symlinks del plugin resuelven dentro de la copia, no en el clon.
            template = root / "plugins" / "craft-backend" / "skills" / "rust-stack" / "references" / "template"
            self.assertTrue((template / "Cargo.toml").is_file())
            self.assertTrue(template.resolve().is_relative_to(root.resolve()))
            # La segunda vez reutiliza la copia.
            self.assertEqual(root, run_evals.harness_snapshot("HEAD", Path(tmp)))

    def test_plugins_of_a_harness_ref_replace_the_marketplace(self) -> None:
        kata = run_evals.load_kata(FIXTURES / "kata_valid")
        dirs, overridden = run_evals.kata_plugins(kata, Path("/snap"), None, Path("/run"))
        self.assertEqual([Path("/snap/plugins") / p for p in kata.plugins], dirs)
        self.assertEqual(kata.plugins, overridden)

    def test_without_a_harness_ref_the_marketplace_is_used(self) -> None:
        kata = run_evals.load_kata(FIXTURES / "kata_valid")
        self.assertEqual(([], []), run_evals.kata_plugins(kata, None, None, Path("/run")))

    def test_subagent_models_are_interleaved(self) -> None:
        jobs = run_evals.interleave(["k"], ["opus", "sonnet"], [1, 2, 3])
        self.assertEqual(
            [("k", "opus", 1), ("k", "sonnet", 1), ("k", "opus", 2),
             ("k", "sonnet", 2), ("k", "opus", 3), ("k", "sonnet", 3)],
            jobs,
        )


class HookLog(unittest.TestCase):
    def test_counts_blocks_by_mode(self) -> None:
        text = (FIXTURES / "hooks.log").read_text(encoding="utf-8")
        self.assertEqual({"post-edit": 1, "stop": 1}, run_evals.parse_hook_log(text))

    def test_empty_log_has_no_blocks(self) -> None:
        self.assertEqual({}, run_evals.parse_hook_log(""))


class Acceptance(unittest.TestCase):
    def test_checks_come_from_pass_and_fail_lines(self) -> None:
        text = (FIXTURES / "acceptance_output.txt").read_text(encoding="utf-8")
        result = run_evals.parse_acceptance(text, exit_code=1)
        self.assertEqual(
            {
                "rename_by_owner": True,
                "rename_by_non_owner_is_forbidden": False,
                "architecture_tests": True,
            },
            result.checks,
        )
        self.assertFalse(result.passed)

    def test_passes_only_with_exit_zero_and_no_failed_check(self) -> None:
        self.assertTrue(run_evals.parse_acceptance("PASS a\n", exit_code=0).passed)
        self.assertFalse(run_evals.parse_acceptance("PASS a\n", exit_code=1).passed)
        self.assertFalse(run_evals.parse_acceptance("FAIL a\n", exit_code=0).passed)

    def test_no_checks_is_not_a_pass(self) -> None:
        self.assertFalse(run_evals.parse_acceptance("", exit_code=0).passed)


class Summary(unittest.TestCase):
    def test_median_and_range(self) -> None:
        self.assertEqual({"median": 2, "min": 1, "max": 9}, run_evals.spread([9, 1, 2]))
        self.assertEqual({"median": 2.5, "min": 1, "max": 4}, run_evals.spread([4, 1, 2, 3]))

    def test_spread_of_nothing_is_none(self) -> None:
        self.assertIsNone(run_evals.spread([]))

    def test_kata_summary_aggregates_runs(self) -> None:
        runs = [
            _run(cost=1.0, turns=10, output=100, files=3, passed=True),
            _run(cost=3.0, turns=30, output=300, files=5, passed=False),
            _run(cost=2.0, turns=20, output=200, files=4, passed=True),
        ]
        summary = run_evals.summarize(runs)
        self.assertEqual({"median": 2.0, "min": 1.0, "max": 3.0}, summary["cost_usd"])
        self.assertEqual({"median": 20, "min": 10, "max": 30}, summary["turns"])
        self.assertEqual({"median": 200, "min": 100, "max": 300}, summary["tokens"]["output"])
        self.assertEqual({"median": 4, "min": 3, "max": 5}, summary["files_read"])
        self.assertEqual("2/3", summary["acceptance"])
        self.assertEqual({"check": "2/3"}, summary["checks"])

    def test_runs_with_api_errors_are_invalid_and_left_out(self) -> None:
        broken = _run(cost=0.0, turns=1, output=0, files=0, passed=False)
        broken["api_error_status"] = 429
        runs = [_run(1.0, 10, 100, 3, True), broken, _run(3.0, 30, 300, 5, True)]
        summary = run_evals.summarize(runs)
        self.assertEqual(1, summary["invalid"])
        self.assertEqual("2/2", summary["acceptance"])
        self.assertEqual({"median": 2.0, "min": 1.0, "max": 3.0}, summary["cost_usd"])

    def test_pending_indices_skip_valid_runs(self) -> None:
        broken = _run(0.0, 1, 0, 0, False)
        broken["api_error_status"] = 429
        existing = [dict(_run(1.0, 10, 100, 3, True), index=1), dict(broken, index=2)]
        self.assertEqual([2, 3], run_evals.pending_indices(existing, runs=3))
        self.assertEqual([1, 2, 3], run_evals.pending_indices([], runs=3))

    def test_summary_includes_requests_and_tool_result_size(self) -> None:
        runs = [_run(1.0, 10, 100, 3, True), _run(3.0, 30, 300, 5, True)]
        runs[0].update(requests=4, tool_result_chars={"Read": 1000, "Bash": 500})
        runs[1].update(requests=8, tool_result_chars={"Read": 3000})
        summary = run_evals.summarize(runs)
        self.assertEqual({"median": 6.0, "min": 4, "max": 8}, summary["requests"])
        self.assertEqual({"median": 2250.0, "min": 1500, "max": 3000}, summary["tool_result_chars"])
        self.assertEqual({"median": 2000.0, "min": 1000, "max": 3000}, summary["tool_result_chars_by_tool"]["Read"])

    def test_old_runs_without_the_new_metrics_still_summarize(self) -> None:
        summary = run_evals.summarize([_run(1.0, 10, 100, 3, True)])
        self.assertIsNone(summary["requests"])
        self.assertIsNone(summary["tool_result_chars"])

    def test_table_has_one_row_per_kata(self) -> None:
        results = {
            "version": "0.11.0",
            "label": "base",
            "model": "claude-opus-5-5",
            "katas": {"rust-rename": {"summary": run_evals.summarize([_run(1.5, 12, 900, 7, True)])}},
        }
        table = run_evals.render_table([results])
        self.assertIn("| rust-rename | 0.11.0-base | claude-opus-5-5 |", table)
        self.assertIn("1/1", table)
        self.assertIn("$1.50", table)
        self.assertIn("Peticiones", table)
        self.assertIn("Resultados de herramientas", table)


def _assistant_tool(name: str, tool_input: dict, parent: str | None = None) -> str:
    import json

    return json.dumps(
        {
            "type": "assistant",
            "parent_tool_use_id": parent,
            "message": {"content": [{"type": "tool_use", "name": name, "input": tool_input}]},
        }
    )


def _run(cost: float, turns: int, output: int, files: int, passed: bool) -> dict:
    return {
        "cost_usd": cost,
        "turns": turns,
        "tokens": {"input": 1, "output": output, "cache_read": 10, "cache_write": 5},
        "files_read": [f"f{i}" for i in range(files)],
        "harness_files_read": 0,
        "skills": [],
        "hook_blocks": {},
        "acceptance": {"passed": passed, "checks": {"check": passed}},
    }


class PruneCache(unittest.TestCase):
    """Al arrancar una ronda, el runner borra lo pesado de las rondas viejas:
    el `CARGO_TARGET_DIR` de cada etiqueta, sus directorios de trabajo y las
    copias del harness que ninguna etiqueta que queda usa. La antigüedad sale
    de `.last-run` (la raíz de la etiqueta no cambia cuando cargo escribe
    adentro), y una etiqueta con una ronda viva (`.active` con su PID) no se
    borra. `runs/` queda: `review` lee de ahí el diff."""

    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory()
        self.cache = Path(self.tmp.name)
        # Etiquetas por antigüedad de su última ronda (mayor = más vieja).
        for age, label in enumerate(["main", "control", "vieja", "muy-vieja"]):
            self.label(label, age)
            (self.cache / "work" / f"rust-kata-{label}-1-20261202-101010").mkdir(parents=True)
        (self.cache / "runs/1.0.0-vieja/kata-1-x").mkdir(parents=True)
        (self.cache / "runs/1.0.0-vieja/kata-1-x/diff.patch").write_text("x")

    def tearDown(self) -> None:
        self.tmp.cleanup()

    def label(self, name: str, age: int, harness: str | None = None) -> Path:
        root = self.cache / name
        (root / "kata" / "1").mkdir(parents=True, exist_ok=True)
        last = root / ".last-run"
        last.write_text("")
        stamp = 1_800_000_000 - age * 3600
        os.utime(last, (stamp, stamp))
        if harness:
            (root / ".harness-ref").write_text(harness)
        return root

    def remaining(self, area: str = "") -> list[str]:
        return sorted(p.name for p in (self.cache / area).iterdir())

    def labels(self) -> list[str]:
        return [n for n in self.remaining() if n not in ("runs", "work", "harness")]

    def test_keeps_the_current_round_and_the_newest_other(self) -> None:
        run_evals.prune_cache(self.cache, "main", keep=2)

        self.assertEqual(self.labels(), ["control", "main"])
        self.assertEqual(
            self.remaining("work"),
            ["rust-kata-control-1-20261202-101010", "rust-kata-main-1-20261202-101010"],
        )

    def test_age_comes_from_the_last_run_not_the_root(self) -> None:
        # `vieja` se retoma hoy: su raíz es vieja, pero su `.last-run` no.
        root = self.label("vieja", -1)
        os.utime(root, (1_000_000_000, 1_000_000_000))

        run_evals.prune_cache(self.cache, "main", keep=2)

        self.assertEqual(self.labels(), ["main", "vieja"])

    def test_a_label_with_a_live_round_is_never_removed(self) -> None:
        (self.cache / "muy-vieja" / ".active").write_text(str(os.getpid()))

        run_evals.prune_cache(self.cache, "main", keep=1)

        self.assertEqual(self.labels(), ["main", "muy-vieja"])
        self.assertIn("rust-kata-muy-vieja-1-20261202-101010", self.remaining("work"))

    def test_a_dead_round_does_not_protect_its_label(self) -> None:
        done = subprocess.run([sys.executable, "-c", "import os; print(os.getpid())"],
                              capture_output=True, text=True, check=True)
        (self.cache / "muy-vieja" / ".active").write_text(done.stdout.strip())

        run_evals.prune_cache(self.cache, "main", keep=1)

        self.assertEqual(self.labels(), ["main"])

    def test_the_current_round_stays_even_if_it_is_old(self) -> None:
        run_evals.prune_cache(self.cache, "muy-vieja", keep=2)

        self.assertEqual(self.labels(), ["main", "muy-vieja"])
        # `vieja` se borra, pero el trabajo de `muy-vieja` (que la contiene) no.
        self.assertEqual(
            self.remaining("work"),
            ["rust-kata-main-1-20261202-101010", "rust-kata-muy-vieja-1-20261202-101010"],
        )

    def test_a_work_dir_belongs_to_its_label_not_to_its_kata(self) -> None:
        # La kata `rust-kata` contiene `kata`, que es una etiqueta vieja.
        self.label("kata", 9)

        run_evals.prune_cache(self.cache, "main", keep=1)

        self.assertEqual(self.remaining("work"), ["rust-kata-main-1-20261202-101010"])
        self.assertNotIn("kata", self.labels())

    def test_the_longest_matching_label_wins_in_any_order(self) -> None:
        work = "rust-kata-muy-vieja-1-20261202-101010"
        for labels in (["vieja", "muy-vieja"], ["muy-vieja", "vieja"]):
            self.assertEqual(run_evals.label_of(work, labels), "muy-vieja")
        self.assertIsNone(run_evals.label_of("sin-fecha", ["fecha"]))

    def test_a_work_dir_of_an_unknown_label_stays(self) -> None:
        (self.cache / "work" / "rust-kata-huerfana-1-20261202-101010").mkdir()

        run_evals.prune_cache(self.cache, "main", keep=1)

        self.assertIn("rust-kata-huerfana-1-20261202-101010", self.remaining("work"))

    def test_harness_copies_stay_while_a_kept_label_uses_them(self) -> None:
        for sha in ("aaa", "bbb", "ccc"):
            (self.cache / "harness" / sha).mkdir(parents=True)
        self.label("control", 1, harness="aaa")
        self.label("vieja", 2, harness="bbb")

        run_evals.prune_cache(self.cache, "main", keep=2)

        self.assertEqual(self.remaining("harness"), ["aaa"])

    def test_runs_stay_for_review(self) -> None:
        run_evals.prune_cache(self.cache, "main", keep=1)

        self.assertTrue((self.cache / "runs/1.0.0-vieja/kata-1-x/diff.patch").is_file())

    def test_zero_keeps_everything(self) -> None:
        removed = run_evals.prune_cache(self.cache, "main", keep=0)

        self.assertEqual(removed, [])
        self.assertIn("muy-vieja", self.labels())

    def test_a_missing_cache_is_not_an_error(self) -> None:
        self.assertEqual(run_evals.prune_cache(self.cache / "nada", "main", keep=2), [])

    def test_a_round_marks_itself_and_unmarks_at_the_end(self) -> None:
        with run_evals.round_of(self.cache, "nueva", "abc"):
            root = self.cache / "nueva"
            self.assertEqual((root / ".active").read_text(), str(os.getpid()))
            self.assertEqual((root / ".harness-ref").read_text(), "abc")
            self.assertTrue((root / ".last-run").is_file())
        self.assertFalse((root / ".active").exists())

    def test_run_prunes_before_running(self) -> None:
        args = run_evals.build_parser().parse_args(
            ["run", "--model", "m", "--label", "main", "--keep-rounds", "1"]
        )
        results = tempfile.TemporaryDirectory()
        self.addCleanup(results.cleanup)
        with unittest.mock.patch.multiple(
            run_evals,
            CACHE=self.cache,
            RESULTS=Path(results.name),
            discover_katas=lambda: [],
            execute=lambda jobs, runs, a: None,
            save_results=lambda *a: None,
        ):
            run_evals.command_run(args)

        self.assertEqual(self.labels(), ["main"])
        self.assertFalse((self.cache / "main" / ".active").exists())

    def test_review_marks_its_round_while_it_runs(self) -> None:
        seen = []
        args = run_evals.build_parser().parse_args(
            ["review", "r.json", "--kata", "k", "--model", "m", "--subagent-model", "s",
             "--label", "revision"]
        )
        with unittest.mock.patch.multiple(
            run_evals,
            CACHE=self.cache,
            review_round=lambda a: seen.append((self.cache / "revision" / ".active").is_file()) or 0,
        ):
            run_evals.command_review(args)

        self.assertEqual(seen, [True])
        self.assertFalse((self.cache / "revision" / ".active").exists())

    def test_keep_rounds_defaults_to_two(self) -> None:
        args = run_evals.build_parser().parse_args(["run", "--model", "m", "--label", "l"])
        self.assertEqual(args.keep_rounds, 2)


if __name__ == "__main__":
    unittest.main()
