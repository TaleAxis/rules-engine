#!/bin/sh
set -eu

if git config --get core.hooksPath >/dev/null; then
    echo "Custom core.hooksPath set. Preserving the existing hook directory." >&2
    exit 1
fi
hook=$(git rev-parse --git-path hooks/pre-commit)
if [ -L "$hook" ] || { [ -e "$hook" ] && ! grep -qx '# TaleAxis pre-commit' "$hook"; }; then
    echo "Preserving existing $hook. Integrate it before installing." >&2
    exit 1
fi

# Install from a trusted checkout. Keep executables and policy outside the index.
trusted="$(git rev-parse --absolute-git-dir)/taleaxis-hooks"
python=$(command -v python3 || command -v python)
mkdir -p "$trusted" "$(dirname "$hook")"
printf '%s\n' "$python" > "$trusted/python"
# Native Python on Windows needs a Windows path for Git Bash's executable.
git_path=$(command -v git)
if command -v cygpath >/dev/null; then git_path=$(cygpath -am "$git_path"); fi
printf '%s\n' "$git_path" > "$trusted/git"
rustup which rustfmt > "$trusted/rustfmt"
cp .githooks/check_index.py tools/test_source.py rustfmt.toml "$trusted/"
cp .githooks/pre-commit "$hook"
chmod +x "$hook"
echo "Installed $hook"
