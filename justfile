set windows-shell := ["powershell.exe", "-NoProfile", "-Command"]

python := if os() == "windows" { "python" } else { "python3" }

deny_mode := if env("CARGO_NET_OFFLINE", "false") == "true" { "--frozen" } else { "--locked" }

default:
    @just --list

architecture:
    {{python}} tools/test_architecture.py

hooks:
    sh .githooks/install.sh

test-hooks:
    sh .githooks/test.sh

pre-commit: architecture lint-code
    cargo deny --frozen -L error check --hide-inclusion-graph

lint: lint-code
    cargo deny {{deny_mode}} check --hide-inclusion-graph

lint-code:
    cargo fmt --all -- --check
    {{python}} tools/test_source.py
    # Only the production libraries must avoid host APIs. Tests and benchmarks may use them.
    cargo clippy --locked --workspace --lib -- -D warnings
    cargo clippy --locked --workspace --all-targets -- -D warnings -A clippy::disallowed_methods -A clippy::disallowed_types
    cargo fallow check --locked --fail-on-issues
    actionlint
    zizmor --offline --min-severity high .
    typos

test:
    cargo nextest run --locked --workspace
    cargo test --locked --workspace --doc

coverage:
    cargo llvm-cov clean --workspace
    cargo llvm-cov --locked -p taleaxis-core --fail-under-lines 90
    cargo llvm-cov --locked -p taleaxis-rules --fail-under-lines 95
    cargo llvm-cov --locked -p taleaxis-system --fail-under-lines 95

docs:
    cargo doc --locked --workspace --no-deps

bench:
    cargo bench --locked -p taleaxis-rules --bench turns

check: test-hooks architecture lint test coverage docs
