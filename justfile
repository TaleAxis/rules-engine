set windows-shell := ["powershell.exe", "-NoProfile", "-Command"]

python := if os() == "windows" { "python" } else { "python3" }

default:
    @just --list

architecture:
    {{python}} tools/test_architecture.py

lint:
    cargo fmt --all -- --check
    cargo clippy --locked --workspace --all-targets -- -D warnings
    cargo fallow check --locked --fail-on-issues
    cargo deny --locked check --hide-inclusion-graph
    actionlint
    zizmor --offline --min-severity high .
    typos

test:
    cargo nextest run --locked --workspace
    cargo test --locked --workspace --doc

coverage:
    cargo llvm-cov --locked -p taleaxis-core --fail-under-lines 90
    cargo llvm-cov --locked -p taleaxis-rules --fail-under-lines 95
    cargo llvm-cov --locked -p taleaxis-system --fail-under-lines 95

docs:
    cargo doc --locked --workspace --no-deps

bench:
    cargo bench --locked -p taleaxis-rules --bench turns

check: architecture lint test coverage docs
