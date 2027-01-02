"""The advanced proxy can inject failures even in optimized examples. Shipped crates cannot."""
from pathlib import Path
import tomllib
import unittest


CRATES = Path(__file__).resolve().parents[1] / "src/advanced/rust/crates"
STORE = CRATES / "car-adv-store/src/state"
ADV = CRATES / "car-adv/src"
GATE = '#[cfg(feature = "proxy-test")]'


class ProxyBuild(unittest.TestCase):
    def test_fault_tables(self):
        self.assertIn(GATE + "\npub mod faults;", (STORE / "mod.rs").read_text("utf8"))
        self.assertIn(GATE + '\n        if let Some(replaced) = self.faults.replacement(',
                      (ADV / "runtime/faults.rs").read_text("utf8"))

    def test_only_development_dependencies_enable_the_proxy(self):
        for path in CRATES.glob("*/Cargo.toml"):
            manifest = tomllib.loads(path.read_text("utf8"))
            with self.subTest(crate=path.parent.name):
                for table in (manifest, *manifest.get("target", {}).values()):
                    for section in ("dependencies", "build-dependencies"):
                        for dep in table.get(section, {}).values():
                            if isinstance(dep, dict):
                                self.assertNotIn("proxy-test", dep.get("features", []))
                for name, enabled in manifest.get("features", {}).items():
                    if name != "proxy-test":
                        self.assertFalse(any(f.split("/")[-1] == "proxy-test" for f in enabled))

    def test_state_standins(self):
        modules = (STORE / "mod.rs").read_text("utf8")
        for name in ("standin", "asked"):
            with self.subTest(module=name):
                self.assertTrue(GATE + f"\npub mod {name};" in modules)
        for file in ("session", "runs", "scoped"):
            lines = (STORE / f"{file}.rs").read_text("utf8").splitlines()
            for i, line in enumerate(lines):
                if line.strip().startswith(("pub standin:", "standin: None", "if let Some(standin)",
                                            "if let Some(found) = self.replaced(")):
                    with self.subTest(file=file, line=i + 1):
                        self.assertEqual(lines[i - 1].strip(), GATE)

    def test_capability_dispatch(self):
        modules = (ADV / "capabilities/mod.rs").read_text("utf8")
        self.assertTrue(GATE + "\npub mod replaced;" in modules)
        source = (ADV / "engine/anchor.rs").read_text("utf8")
        compact = " ".join(source.split())
        for start in ("fn replaced(", "if let Some(found) = self.replaced(", "if self.replaced("):
            with self.subTest(start=start):
                self.assertTrue(GATE + " " + start in compact)

    def gated(self, root, sites):
        for file, names in sites.items():
            source = " ".join((root / (file + ".rs")).read_text("utf8").split())
            for name in names:
                with self.subTest(file=file, name=name):
                    self.assertTrue(GATE + " " + name in source)

    def test_engine_injections(self):
        self.gated(ADV / "engine", {
            "anchor": ["pub fn unbind(", "pub fn pending_seen(", "pub trait Communicate", "pub fn starting_with("],
            "autoswitch": ["pub fn install_replaced(", "pub fn choose_now(", "pub fn why_not_now(", "pub fn not_finished_now("],
            "usage": ["pub fn set_app_running(", "pub fn running_now("],
            "updatecheck": ["pub fn with_check(", "pub fn line("],
            "analytics": ["pub fn with_pass_bytes("],
            "steer": ["let claimed = match crate::asked::ask("],
            "goal": ["pub fn hands("],
            "wake": ["pub fn anchor_due_now("],
        })

    def test_codex_hooks(self):
        self.gated(CRATES / "car-adv-codex/src", {
            "autocheck": ["#[path = \"../tests/proxy/autocheck.rs\"] mod proxy;", "pub use proxy::{Hands, Standing, stand_in};"],
            "codex/home": ["pub fn install_codex_home("],
            "codex/live_profiles": ["pub fn install_seal("],
            "codex/goals": ["pub fn newest("],
            "codex/headless": ["pub fn set_live(", "mod proxy;", "pub use proxy::{set_timing, set_waiter};"],
            "codex/sessions": ["pub fn replace_row("],
            "codex/tokens": ["pub fn set_file_bytes("],
            "codex/ipc": ["pub fn tune("],
            "codex/wmi_escape": ["pub fn tune("],
        })

    def test_control_hooks(self):
        self.gated(CRATES / "car-adv-control/src", {
            "control/steer": ["let patched = crate::asked::ask("],
            "control/fleet": ["pub fn with_access<"],
            "control/follow": ["pub fn install_replaced("],
            "control/autoswitch": ["pub fn install_read_all(", "pub fn reading_of(", "pub fn forget_reading("],
            "surfaces": ["Asked {", "if let Some(found) = crate::asked::ask("],
        })

    def test_place_hook(self):
        self.gated(STORE.parent, {
            "images": ["pub fn install_replaced_place(", "pub fn replaced_place("],
        })

    def test_control_callbacks(self):
        root = CRATES / "car-adv-control/src"
        for file, site in (("control/sendnow", "pub type Wake"), ("control/prompts", "if let Some(result) = images::replaced_place")):
            with self.subTest(file=file):
                text = " ".join((root / (file + ".rs")).read_text("utf8").split())
                self.assertTrue("car_adv_store::proxy_only! { " + site in text)
        for file, site in (("lib", "pub mod asked;"), ("surfaces", "mod proxy_environ;"), ("surfaces", "pub use proxy_environ::with_environ;")):
            with self.subTest(file=file):
                text = " ".join((root / (file + ".rs")).read_text("utf8").split())
                self.assertTrue('#[cfg(any(test, feature = "proxy-test"))] ' + site in text)

    def test_connection_override(self):
        self.gated(STORE, {
            "sql": ["pub fn run_elsewhere<", "pub trait Elsewhere", "if let Some(elsewhere) = elsewhere(connection)"],
        })

    def test_schema_replacements(self):
        modules = (STORE / "mod.rs").read_text("utf8")
        self.assertTrue('#[cfg(any(test, feature = "proxy-test"))]\npub mod builds;' in modules)

    def test_proxy_sources_live_outside_product_directories(self):
        files = {
            "car-adv-store": ["asked", "builds", "standin", "faults", "scoped_calls"],
            "car-adv": ["replaced", "autoswitch", "fleet", "measure"],
            "car-adv-control": ["asked", "environ"],
            "car-adv-codex": ["autocheck", "headless"],
        }
        for crate, names in files.items():
            for name in names:
                with self.subTest(crate=crate, name=name):
                    self.assertTrue((CRATES / crate / "tests/proxy" / (name + ".rs")).is_file())

            imports = set()
            for path in (CRATES / crate / "src").rglob("*.rs"):
                lines = path.read_text("utf8").splitlines()
                for i, line in enumerate(lines):
                    if "tests/proxy/" not in line or not line.strip().startswith("#[path"):
                        continue
                    name = Path(line.split('"')[1]).stem
                    imports.add(name)
                    with self.subTest(crate=crate, path=path, module=name):
                        adjacent = {lines[i - 1].strip(), lines[i + 1].strip()}
                        self.assertTrue(adjacent & {GATE, '#[cfg(any(test, feature = "proxy-test"))]'})
            self.assertTrue(set(names) <= imports, set(names) - imports)

    def test_proxy_only_macro_emits_nothing_in_product_builds(self):
        source = " ".join((STORE.parent / "lib.rs").read_text("utf8").split())
        self.assertIn('#[cfg(not(feature = "proxy-test"))] #[macro_export] '
                      'macro_rules! proxy_only { ($($body:tt)*) => {}; }', source)

    def test_engine_and_measurement_dispatch(self):
        self.gated(ADV, {
            "engine/hookclaims": ["pub fn with_replaced<", "if let Some(asked) = replaced()"],
            "engine/fleet": ["pub fn with_folder<", "fn replaced(", "pub fn linked_own(", "pub fn write_own("],
            "measure": ["fn patched("],
            "measure_held": ["pub(super) fn replaced("],
            "measure_history": ["if let Some(found) = replaced("],
            "capabilities/mod": ["pub fn scope(", "if let Some(scope) = &self.scope"],
        })

    def test_scoped_calls_and_report_callbacks(self):
        self.gated(CRATES, {
            "car-adv-store/src/state/calls": ["pub use proxy::scoped_call;"],
            "car-adv-control/src/report/flow": ["pub patched: Option<Patched>", "pub type Patched =", "if let Some(class) = self .config .patched"],
            "car-adv/src/product/worlds": ["patched: None,"],
        })
