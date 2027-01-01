"""Local conventions for rustfmt-formatted production sources, before macro expansion."""
import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TOKENS = re.compile(
    r"""//[^\n]*|/\*.*?\*/|'(?:\\.|[^'\\\n])'|(?:b|c)?r(?P<marks>\#*)".*?"(?P=marks)"""
    r"""|(?:b|c)?"(?:\\.|[^"\\])*"|\bpub\s+struct\b|#\[cfg\(test\)\]\s*mod\s+\w+\s*\{|[{}]""",
    re.DOTALL,
)
LITERAL_CONTEXT = re.compile(
    r"(?:#\!?\[[^\]]*|\b(?:const|static)\s+\w+[^;{}]*=\s*"
    r"|\b(?:format|format_args|e?print(?:ln)?|env|option_env|include(?:_str|_bytes)?)!\(\s*)\Z"
)


def issues(source):
    for number, line in enumerate(source.splitlines(), 1):
        if len(line) > 100:
            yield number, "line exceeds 100 characters"
    structs = 0
    test_depth = 0
    for match in TOKENS.finditer(source):
        token = match[0]
        if test_depth:
            test_depth += (token == "{") - (token == "}")
            continue
        if token.startswith("#"):
            test_depth = 1
            continue
        if token.startswith(("{", "}", "'", "///", "//!", "/**", "/*!")):
            continue
        if token.startswith("pub"):
            structs += 1
            if structs == 1:
                continue
            reason = "move the second public struct to its own module"
        elif token.startswith("/"):
            reason = "use Rustdoc for contracts and tests for behavior"
        else:
            if LITERAL_CONTEXT.search(source, 0, match.start()):
                continue
            reason = "give this string a named constant"
        yield source.count("\n", 0, match.start()) + 1, reason


class SourceTests(unittest.TestCase):
    def test_production_sources(self):
        files = sorted(ROOT.glob("src/**/*.rs")) + sorted(ROOT.glob("crates/*/src/**/*.rs"))
        self.assertTrue(files)
        problems = [
            f"{path.relative_to(ROOT)}:{line}: {reason}"
            for path in files
            for line, reason in issues(path.read_text(encoding="utf-8"))
        ]
        self.assertFalse(problems, "\n" + "\n".join(problems))

    def test_reports_each_violation(self):
        source = 'pub struct A;\npub struct B;\n// note\nlet a = "x";\n/* note */\n' + "a" * 101
        self.assertEqual(sorted(line for line, _ in issues(source)), [2, 3, 4, 5, 6])

    def test_literals_and_documentation_are_not_code(self):
        source = """
/// Examples use "quotes".
pub struct A;
const LINK: &str = r#"https://example.org/* pub struct B; */"#;
#[serde(rename_all = "camelCase")]
fn f() { println!("{}", LINK); }
#[cfg(test)]
mod tests { fn example() { let _ = "}"; } }
fn g() { let _ = "still production"; }
"""
        self.assertEqual([line for line, _ in issues(source)], [9])


if __name__ == "__main__":
    unittest.main()
