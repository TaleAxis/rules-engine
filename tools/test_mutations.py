"""Run focused mutation checks on a temporary copy of the dependency-free core."""
from pathlib import Path
from shutil import copyfile, copytree
from subprocess import run
from tempfile import TemporaryDirectory
import sys

ROOT = Path(__file__).resolve().parents[1]
CORE = ROOT / "crates/core"
SUITES = ("resolution", "composition", "trace")
MUTATIONS = (
    ("resolve", "!turn.actors.contains", "turn.actors.contains"),
    ("resolve", "!seen.insert", "seen.insert"),
    ("resolve", "group_order.sort_unstable_by_key(|a| a.id);", "group_order.reverse();"),
    ("resolve", "patch.events.split_at(start).1", "&patch.events"),
    ("resolve", "patch.events.split_at(start).1", "&[]"),
    ("resolve", "rules.evaluate(action, &mut ctx)?;", "let _ = rules.evaluate(action, &mut ctx);"),
    ("resolve", "if actions.is_empty()", "if false"),
    ("view", "Some(value) => value.as_ref()", "Some(value) => value.as_ref().or_else(|| self.input.get(&key))"),
    ("view", "Some(value) => value.as_ref()", "Some(value) => self.input.get(&key)"),
    ("view", "Some(_) => Err(Error::NotNumeric(key))", "Some(_) => Ok(0)"),
    ("view", "None => Err(Error::Missing(key))", "None => Ok(0)"),
    ("batch", "patch.events.extend(self.events);", "drop(self.events);"),
    ("batch", "total += i128::from(delta);", "total -= i128::from(delta);"),
    ("batch", "before.number(key)?) + total", "before.number(key)?) - total"),
    ("batch", "if sources.last() != Some(&p.source)", "if true"),
    ("batch", "p.operation == first.operation", "true"),
    ("batch", "rules.conflict(key, before.get(key), proposals)", "Ok(None)"),
    ("batch", "rules.validate(&View {", "return Ok(()); rules.validate(&View {"),
    ("change_set", "state.remove(&key);", "let _ = state.get(&key);"),
    ("change_set", "state.insert(key, value.clone());", "let _ = state.get(&key);"),
    ("context", "if condition {", "if !condition {"),
    ("context", "Operation::Add(delta)", "Operation::Add(0)"),
    ("context", "source: self.source,\n                code,", "source: 999, code,"),
    ("rules", "sources.dedup();", "sources.clear();"),
    ("resolve", "index: index + 1", "index"),
    ("resolve", "Trace::Action { source, actor }", "Trace::Action { source, actor: source }"),
    ("resolve", "Err(error) => Trace::Abort(error)", "Err(_) => Trace::Finish"),
    ("view", "self.trace.record(Trace::Note(message));", ""),
    ("context", "passed: condition", "passed: true"),
    ("context", "self.view.trace.record(Trace::Emit(&event));", ""),
    ("batch", "before: before.get(key)", "before: None"),
    ("batch", "trace.record(Trace::Conflict(key));", ""),
    ("batch", "trace.record(Trace::Validate);", ""),
)


def rejected(work):
    # Compilation errors, timeouts and crashes must never count as test failures.
    rustc = ["rustc", "--edition=2024", "-Awarnings", "-Funsafe-code"]
    lib = "libtaleaxis_core.rlib"
    exe = work / ("suite.exe" if sys.platform == "win32" else "suite")
    run([*rustc, "--crate-type=rlib", "--crate-name=taleaxis_core", "src/lib.rs", "-o", lib],
        cwd=work, check=True)
    run([*rustc, "--test", "suite.rs", "--extern", f"taleaxis_core={lib}", "-o", exe],
        cwd=work, check=True)
    result = run([exe, "--quiet"], cwd=work, capture_output=True, timeout=45)
    if result.returncode == 101 and b"test result: FAILED." in result.stdout:
        return True
    if result.returncode or b"test result: ok." not in result.stdout or b"running 0 tests" in result.stdout:
        raise RuntimeError((result.returncode, result.stdout, result.stderr))
    return False


def check(work):
    copytree(CORE / "src", work / "src")
    for name in SUITES:
        copyfile(CORE / f"tests/{name}.rs", work / f"{name}.rs")
    (work / "suite.rs").write_text("".join(f"mod {name};\n" for name in SUITES), encoding="utf-8")
    if rejected(work):
        raise RuntimeError("Unmodified core failed the control run")
    killed = 0
    for i, (name, old, new) in enumerate(MUTATIONS, 1):
        path = work / "src" / f"{name}.rs"
        source = path.read_text(encoding="utf-8")
        if source.count(old) != 1 or old == new:
            raise ValueError(f"Stale mutation #{i} in {name}.rs: {old!r}")
        path.write_text(source.replace(old, new), encoding="utf-8")
        caught = rejected(work)
        path.write_text(source, encoding="utf-8")
        killed += caught
        print(i, name, f"{old!r} -> {new!r}", "killed" if caught else "SURVIVED", flush=True)
    print(f"Killed {killed}/{len(MUTATIONS)}")
    return killed == len(MUTATIONS)


if __name__ == "__main__":
    # Keep rustc under the workspace toolchain override even on a clean checkout.
    target = ROOT / "target"
    target.mkdir(exist_ok=True)
    with TemporaryDirectory(dir=target) as temp:
        sys.exit(0 if check(Path(temp)) else 1)
