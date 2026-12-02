"""Tests de `check_moves.py` (skill `adoption`, regla de movimientos).

Un commit de movimiento solo mueve archivos y ajusta las rutas que hacen falta
para compilar. El script lo verifica comparando el commit con su padre. Con
`--split-legacy`, además, un crate legacy se parte en crates por capa: los
archivos movidos pueden cambiar sus `use` que cruzan capas, y aparecen los
manifiestos de los crates nuevos.
"""

from __future__ import annotations

import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = (
    Path(__file__).resolve().parents[2]
    / "plugins" / "craft-backend" / "skills" / "adoption" / "scripts" / "check_moves.py"
)


class Repo:
    """Un repo git temporal con un commit inicial."""

    def __init__(self, root: Path, files: dict[str, str]):
        self.root = root
        self.git("init", "-q", "-b", "main")
        self.git("config", "user.email", "t@example.com")
        self.git("config", "user.name", "t")
        self.write(files)
        self.commit("inicial")

    def git(self, *args: str) -> str:
        return subprocess.run(
            ["git", *args], cwd=self.root, check=True, capture_output=True, text=True
        ).stdout

    def write(self, files: dict[str, str]) -> None:
        for path, text in files.items():
            target = self.root / path
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(text)

    def move(self, source: str, target: str) -> None:
        (self.root / target).parent.mkdir(parents=True, exist_ok=True)
        self.git("mv", source, target)

    def commit(self, message: str) -> None:
        self.git("add", "-A")
        self.git("commit", "-q", "-m", message)

    def check(self, *args: str) -> tuple[int, str]:
        run = subprocess.run(
            [sys.executable, "-I", str(SCRIPT), *args],
            cwd=self.root,
            capture_output=True,
            text=True,
        )
        return run.returncode, run.stdout + run.stderr


ACCOUNT = "pub struct Account;\n\npub fn open() -> Account {\n    Account\n}\n"
LIB = "pub mod shared;\n\nuse crate::shared::{\n    Account,\n    open,\n};\n\npub fn run() -> Account {\n    open()\n}\n"


class CheckMovesTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.repo = Repo(
            Path(self.tmp.name),
            {
                "app/src/shared.rs": ACCOUNT,
                "app/src/lib.rs": LIB,
                "app/Cargo.toml": '[package]\nname = "app"\n\n[dependencies]\nshared = { path = "../shared" }\n',
            },
        )

    def tearDown(self):
        self.tmp.cleanup()

    def test_a_pure_move_with_its_use_and_mod_lines_passes(self):
        self.repo.move("app/src/shared.rs", "app/src/kernel.rs")
        self.repo.write({"app/src/lib.rs": LIB.replace("shared", "kernel")})
        self.repo.commit("mueve")

        code, out = self.repo.check()

        self.assertEqual(code, 0, out)
        self.assertIn("app/src/shared.rs -> app/src/kernel.rs (100 %)", out)

    def test_a_move_that_changes_content_fails(self):
        self.repo.move("app/src/shared.rs", "app/src/kernel.rs")
        self.repo.write({"app/src/kernel.rs": ACCOUNT + "\npub fn close() {}\n"})
        self.repo.write({"app/src/lib.rs": LIB.replace("shared", "kernel")})
        self.repo.commit("mueve y cambia")

        code, out = self.repo.check()

        self.assertEqual(code, 1, out)
        self.assertIn("app/src/kernel.rs: movido con cambios", out)

    def test_a_line_outside_a_use_fails(self):
        self.repo.move("app/src/shared.rs", "app/src/kernel.rs")
        self.repo.write(
            {"app/src/lib.rs": LIB.replace("shared", "kernel").replace("run()", "start()")}
        )
        self.repo.commit("mueve y renombra una función")

        code, out = self.repo.check()

        self.assertEqual(code, 1, out)
        self.assertIn("app/src/lib.rs: líneas fuera de un `use`", out)

    def test_a_use_that_does_not_name_the_move_fails(self):
        self.repo.move("app/src/shared.rs", "app/src/kernel.rs")
        self.repo.write(
            {"app/src/lib.rs": LIB.replace("shared", "kernel").replace("pub mod kernel;\n", "pub mod kernel;\nuse std::fmt;\n")}
        )
        self.repo.commit("mueve y agrega un use ajeno")

        code, out = self.repo.check()

        self.assertEqual(code, 1, out)
        self.assertIn("app/src/lib.rs: `use` que no nombran lo movido", out)

    def test_code_after_a_use_on_the_same_line_fails(self):
        self.repo.move("app/src/shared.rs", "app/src/kernel.rs")
        self.repo.write(
            {"app/src/lib.rs": LIB.replace("shared", "kernel").replace(
                "};\n", "}; pub fn evil() { open(); }\n"
            )}
        )
        self.repo.commit("mueve y mete código después del use")

        code, out = self.repo.check()

        self.assertEqual(code, 1, out)
        self.assertIn("app/src/lib.rs: líneas fuera de un `use`", out)

    def test_a_file_named_like_a_manifest_is_not_one(self):
        self.repo.write({"app/NotCargo.toml": "a = 1\n"})
        self.repo.commit("agrega")
        self.repo.write({"app/NotCargo.toml": "a = 2\n"})
        self.repo.commit("cambia")

        code, out = self.repo.check("--split-legacy")

        self.assertEqual(code, 1, out)
        self.assertIn("app/NotCargo.toml: modificado y no es .rs ni un manifiesto", out)

    def test_a_manifest_line_that_does_not_name_the_move_fails(self):
        self.repo.move("app/src/shared.rs", "app/src/kernel.rs")
        self.repo.write({"app/src/lib.rs": LIB.replace("shared", "kernel")})
        self.repo.write(
            {"app/Cargo.toml": '[package]\nname = "app"\n\n[dependencies]\nshared = { path = "../shared" }\nserde = "1"\n'}
        )
        self.repo.commit("mueve y agrega una dependencia")

        code, out = self.repo.check()

        self.assertEqual(code, 1, out)
        self.assertIn("app/Cargo.toml: líneas que no nombran lo movido", out)

    def test_an_added_file_fails(self):
        self.repo.write({"app/src/extra.rs": "pub fn extra() {}\n"})
        self.repo.commit("agrega")

        code, out = self.repo.check()

        self.assertEqual(code, 1, out)
        self.assertIn("app/src/extra.rs: A fuera de un renombre", out)

    def test_a_commit_without_parent_fails(self):
        code, out = self.repo.check("HEAD~0")
        # HEAD tiene padre aquí; el commit inicial no.
        first = self.repo.git("rev-list", "--max-parents=0", "HEAD").strip()

        code, out = self.repo.check(first)

        self.assertEqual(code, 1, out)
        self.assertIn("no tiene padre", out)


LEGACY_LIB = "pub mod application;\npub mod domain;\n"
LEGACY_DOMAIN = "pub struct Account;\n"
LEGACY_APP = "use crate::domain::Account;\n\npub fn register() -> Account {\n    Account\n}\n" + "".join(
    f"\npub fn step_{n}(account: &Account) -> &Account {{\n    account\n}}\n" for n in range(8)
)


class SplitLegacyTest(unittest.TestCase):
    """`contexts/iam` (legacy, un crate) se parte en `iam-domain` e
    `iam-application`: cada `mod.rs` de capa pasa a `lib.rs`."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.repo = Repo(
            Path(self.tmp.name),
            {
                "contexts/iam/Cargo.toml": '[package]\nname = "iam"\n',
                "contexts/iam/src/lib.rs": LEGACY_LIB,
                "contexts/iam/src/domain/mod.rs": LEGACY_DOMAIN,
                "contexts/iam/src/application/mod.rs": LEGACY_APP,
            },
        )

    def tearDown(self):
        self.tmp.cleanup()

    def split(self, application: str) -> None:
        self.repo.move("contexts/iam/src/domain/mod.rs", "contexts/iam/domain/src/lib.rs")
        self.repo.move(
            "contexts/iam/src/application/mod.rs", "contexts/iam/application/src/lib.rs"
        )
        self.repo.git("rm", "-q", "contexts/iam/src/lib.rs", "contexts/iam/Cargo.toml")
        self.repo.write(
            {
                "contexts/iam/domain/Cargo.toml": '[package]\nname = "iam-domain"\n',
                "contexts/iam/application/Cargo.toml": (
                    '[package]\nname = "iam-application"\n\n[dependencies]\n'
                    'iam-domain = { path = "../domain" }\n'
                ),
                "contexts/iam/application/src/lib.rs": application,
            }
        )
        self.repo.commit("parte iam")

    def test_without_the_flag_a_split_fails(self):
        self.split(LEGACY_APP.replace("crate::domain", "iam_domain"))

        code, out = self.repo.check()

        self.assertEqual(code, 1, out)

    def test_a_split_that_only_changes_cross_layer_uses_passes(self):
        self.split(LEGACY_APP.replace("crate::domain", "iam_domain"))

        code, out = self.repo.check("--split-legacy")

        self.assertEqual(code, 0, out)
        self.assertIn("contexts/iam/domain/Cargo.toml", out)

    def test_a_split_that_changes_more_than_uses_fails(self):
        self.split(
            LEGACY_APP.replace("crate::domain", "iam_domain").replace("register", "signup")
        )

        code, out = self.repo.check("--split-legacy")

        self.assertEqual(code, 1, out)
        self.assertIn("contexts/iam/application/src/lib.rs: líneas fuera de un `use`", out)

    def test_a_split_lists_module_files_manifests_and_the_baseline(self):
        # El `lib.rs` legacy se borra y un `lib.rs` de módulos aparece; los
        # `use` de varias líneas se reordenan; la línea base cambia de clave.
        self.repo.write({"tools/architecture/baseline.txt": "x contexts/iam/Cargo.toml\n"})
        self.repo.commit("línea base")
        self.repo.move("contexts/iam/src/domain/mod.rs", "contexts/iam/domain/src/lib.rs")
        self.repo.move(
            "contexts/iam/src/application/mod.rs", "contexts/iam/application/src/commands.rs"
        )
        self.repo.git("rm", "-q", "contexts/iam/src/lib.rs", "contexts/iam/Cargo.toml")
        self.repo.write(
            {
                "contexts/iam/application/src/lib.rs": "//! Capa application.\n\npub mod commands;\n",
                "contexts/iam/application/src/commands.rs": LEGACY_APP.replace(
                    "use crate::domain::Account;", "use iam_domain::{\n    Account,\n};"
                ),
                "contexts/iam/domain/Cargo.toml": '[package]\nname = "iam-domain"\n',
                "contexts/iam/application/Cargo.toml": '[package]\nname = "iam-application"\n',
                "tools/architecture/baseline.txt": "x contexts/iam/domain/Cargo.toml\n",
            }
        )
        self.repo.commit("parte iam")

        code, out = self.repo.check("--split-legacy")

        self.assertEqual(code, 0, out)
        self.assertIn("contexts/iam/application/src/lib.rs (nuevo, solo declara módulos)", out)
        self.assertIn("contexts/iam/src/lib.rs (borrado, solo declara módulos)", out)
        self.assertIn("tools/architecture/baseline.txt (modificado)", out)

    def test_without_the_flag_the_baseline_cannot_change(self):
        self.repo.write({"tools/architecture/baseline.txt": "x a\n"})
        self.repo.commit("línea base")
        self.repo.write({"tools/architecture/baseline.txt": "x b\n"})
        self.repo.commit("cambia la línea base")

        code, out = self.repo.check()

        self.assertEqual(code, 1, out)
        self.assertIn("baseline.txt: modificado y no es .rs ni un manifiesto", out)

    def split_with_lib(self, lib: str, application: str | None = None) -> None:
        """Parte iam con un `lib.rs` nuevo de application que declara `commands`."""
        self.repo.move("contexts/iam/src/domain/mod.rs", "contexts/iam/domain/src/lib.rs")
        self.repo.move(
            "contexts/iam/src/application/mod.rs", "contexts/iam/application/src/commands.rs"
        )
        self.repo.git("rm", "-q", "contexts/iam/src/lib.rs", "contexts/iam/Cargo.toml")
        self.repo.write(
            {
                "contexts/iam/application/src/lib.rs": lib,
                "contexts/iam/application/src/commands.rs": application
                or LEGACY_APP.replace("crate::domain", "iam_domain"),
                "contexts/iam/domain/Cargo.toml": '[package]\nname = "iam-domain"\n',
                "contexts/iam/application/Cargo.toml": '[package]\nname = "iam-application"\n',
            }
        )
        self.repo.commit("parte iam")

    def test_a_module_file_with_code_inside_attributes_fails(self):
        self.split_with_lib("#[cfg(all())] pub fn evil() { boom() } #[cfg(all())]\npub mod commands;\n")

        code, out = self.repo.check("--split-legacy")

        self.assertEqual(code, 1, out)
        self.assertIn("contexts/iam/application/src/lib.rs: A fuera de un renombre", out)

    def test_a_module_file_with_a_path_attribute_fails(self):
        self.split_with_lib('pub mod commands;\n#[path = "../../other.rs"]\nmod other;\n')

        code, out = self.repo.check("--split-legacy")

        self.assertEqual(code, 1, out)
        self.assertIn("contexts/iam/application/src/lib.rs: A fuera de un renombre", out)

    def test_crate_attributes_of_a_module_file_are_listed(self):
        self.split_with_lib("#![allow(dead_code)]\n\npub mod commands;\n")

        code, out = self.repo.check("--split-legacy")

        self.assertEqual(code, 0, out)
        self.assertIn("contexts/iam/application/src/lib.rs: `#![allow(dead_code)]`", out)

    def test_a_split_that_drops_a_mod_fails(self):
        self.split_with_lib("pub mod commands;\n")
        # Una segunda partición no hace falta: basta con quitar un `mod` en el
        # archivo movido (sus pruebas quedarían sin compilar).
        self.repo.write(
            {"contexts/iam/application/src/commands.rs": "mod tests;\n" + LEGACY_APP.replace("crate::domain", "iam_domain")}
        )
        self.repo.commit("agrega mod tests")
        self.repo.write(
            {"contexts/iam/application/src/commands.rs": LEGACY_APP.replace("crate::domain", "iam_domain")}
        )
        self.repo.commit("quita mod tests")

        code, out = self.repo.check("--split-legacy")

        self.assertEqual(code, 1, out)
        self.assertIn("`mod` quitados sin su par: tests", out)

    def test_a_split_that_imports_another_item_fails(self):
        self.split_with_lib(
            "pub mod commands;\n",
            LEGACY_APP.replace("use crate::domain::Account;", "use iam_domain::Other as Account;"),
        )

        code, out = self.repo.check("--split-legacy")

        self.assertEqual(code, 1, out)
        self.assertIn("contexts/iam/application/src/commands.rs: los `use` importan otros nombres", out)

    def test_a_split_that_grows_the_baseline_fails(self):
        self.repo.write({"tools/architecture/baseline.txt": "# cabecera\nx a\n"})
        self.repo.commit("línea base")
        self.repo.write({"tools/architecture/baseline.txt": "# cabecera\nx a\ny b\n"})
        self.split_with_lib("pub mod commands;\n")

        code, out = self.repo.check("--split-legacy")

        self.assertEqual(code, 1, out)
        self.assertIn("la línea base crece (1 -> 2 entradas)", out)

    def test_a_split_lists_the_baseline_entries_it_closes(self):
        self.repo.write({"tools/architecture/baseline.txt": "# cabecera\nx a\ny b\n"})
        self.repo.commit("línea base")
        self.repo.write({"tools/architecture/baseline.txt": "# cabecera\nx a\n"})
        self.split_with_lib("pub mod commands;\n")

        code, out = self.repo.check("--split-legacy")

        self.assertEqual(code, 0, out)
        self.assertIn("Entradas de la línea base que se cierran (1):\n  y b", out)

    def test_a_split_that_adds_code_outside_a_manifest_fails(self):
        self.repo.write({"contexts/iam/src/extra.rs": "pub fn extra() {}\n"})
        self.split(LEGACY_APP.replace("crate::domain", "iam_domain"))

        code, out = self.repo.check("--split-legacy")

        self.assertEqual(code, 1, out)
        self.assertIn("contexts/iam/src/extra.rs: A fuera de un renombre", out)


if __name__ == "__main__":
    unittest.main()
