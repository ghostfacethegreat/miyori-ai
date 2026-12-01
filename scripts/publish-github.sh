#!/usr/bin/env bash
set -euo pipefail

REPO="ghostfacethegreat/miyori-ai"
DESCRIPTION="Your companion. Your agents. Your world. Open-source AI companion built on Goose."

if ! command -v gh >/dev/null 2>&1; then
  echo "GitHub CLI (gh) is required. Install it with: brew install gh"
  exit 1
fi
if ! command -v git >/dev/null 2>&1; then
  echo "Git is required. Install Xcode Command Line Tools with: xcode-select --install"
  exit 1
fi

gh auth status

if [[ ! -f pnpm-lock.yaml ]]; then
  echo "pnpm-lock.yaml is missing. Run 'pnpm install' from the repository root first."
  exit 1
fi
if [[ ! -f src-tauri/Cargo.lock ]]; then
  echo "src-tauri/Cargo.lock is missing. Run 'cargo generate-lockfile --manifest-path src-tauri/Cargo.toml' first."
  exit 1
fi

if ! git rev-parse --is-inside-work-tree >/dev/null 2>&1; then
  git init -b main
fi

if ! git config user.name >/dev/null || ! git config user.email >/dev/null; then
  echo "Git author identity is not configured. Set it for this repository, then rerun:"
  echo '  git config user.name "Your display name"'
  echo '  git config user.email "your-verified-github-email@example.com"'
  exit 1
fi

git add .
if ! git diff --cached --quiet; then
  git commit -m "chore: initialize Miyori project"
fi

EXPECTED_REMOTE="https://github.com/$REPO.git"
if gh repo view "$REPO" >/dev/null 2>&1; then
  echo "Repository $REPO already exists; checking the local remote before pushing."
  if git remote get-url origin >/dev/null 2>&1; then
    CURRENT_REMOTE="$(git remote get-url origin)"
    if [[ "$CURRENT_REMOTE" != "$EXPECTED_REMOTE" && "$CURRENT_REMOTE" != "git@github.com:$REPO.git" ]]; then
      echo "The existing origin remote points somewhere else: $CURRENT_REMOTE"
      echo "Refusing to push. Review your Git remotes manually."
      exit 1
    fi
  else
    git remote add origin "$EXPECTED_REMOTE"
  fi
else
  if git remote get-url origin >/dev/null 2>&1; then
    echo "An origin remote already exists, but $REPO does not. Refusing to reuse it."
    exit 1
  fi
  gh repo create "$REPO" --public --description "$DESCRIPTION" --source=. --remote=origin --push
fi

git push -u origin main

echo
echo "Miyori repository: https://github.com/$REPO"
