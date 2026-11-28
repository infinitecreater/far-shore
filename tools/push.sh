#!/usr/bin/env bash
# 网络恢复后一键推送本地提交到 GitHub origin/main
set -e
cd "$(dirname "$0")/.."
echo "当前状态:"
git status -sb
echo "推送中..."
GIT_TERMINAL_PROMPT=0 git push origin main
echo "推送完成。"
