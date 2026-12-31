#!/bin/sh
set -eu

fail() { echo "$*" >&2; exit 1; }
temp=$(mktemp -d)
trap 'rm -rf "$temp"' EXIT
unset $(git rev-parse --local-env-vars)
git init -q --template= "$temp/with space"
cp -R .githooks "$temp/with space/"
mkdir "$temp/with space/tools"
cp tools/test_source.py "$temp/with space/tools/"
cp rustfmt.toml rust-toolchain.toml "$temp/with space/"
cd "$temp/with space"
export GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null
mkdir -p .git/hooks
echo custom > .git/hooks/pre-commit
if sh .githooks/install.sh 2>/dev/null; then fail "replaced a custom hook"; fi
grep -qx custom .git/hooks/pre-commit
rm .git/hooks/pre-commit
echo lfs > .git/hooks/pre-push
sh .githooks/install.sh
sh .githooks/install.sh
grep -qx lfs .git/hooks/pre-push

cat > justfile <<'FIXTURE'
pre-commit:
    @echo "staged recipe must not run" >&2
    @exit 1
FIXTURE
echo 'raise RuntimeError("must not run")' > tools/test_source.py
mkdir src
echo 'pub struct Item;' > src/lib.rs
git add justfile tools/test_source.py src/lib.rs
echo 'pub struct   Item;' > src/lib.rs
git hook run pre-commit
grep -qx 'pub struct   Item;' src/lib.rs
git show :src/lib.rs | grep -qx 'pub struct Item;'
git add src/lib.rs
echo 'pub struct Item;' > src/lib.rs
if git hook run pre-commit >/dev/null 2>&1; then fail "accepted unformatted staged Rust"; fi
echo '// note' > src/lib.rs
git add src/lib.rs
if git hook run pre-commit >/dev/null 2>&1; then fail "ignored installed source rules"; fi
echo 'pub struct Item;' > src/lib.rs
git add src/lib.rs
echo 'trailing ' > whitespace
git add whitespace
if git hook run pre-commit >/dev/null 2>&1; then fail "accepted whitespace"; fi
git rm -q --cached whitespace
touch .env
git add -f .env
if git hook run pre-commit 2>/dev/null; then fail "accepted .env"; fi
git rm -q --cached .env
printf '%s%s\n' '-----BEGIN ' 'PRIVATE KEY-----' > note.txt
git add note.txt
if git hook run pre-commit 2>/dev/null; then fail "accepted a private key"; fi
git rm -q --cached note.txt
touch .env.example
git add .env.example
git hook run pre-commit
