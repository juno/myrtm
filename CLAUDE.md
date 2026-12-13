# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Status

コードはまだない（README.md のみ）。ビルド・テスト・lint コマンドは、プロジェクトを scaffold したらここに追記する。

## Product requirements (README.md より)

Remember The Milk と同じ使い勝手のミニマルなタスク管理アプリ。

- スタック: TypeScript, React, shadcn
- 永続化: DB ではなく Markdown ファイルにタスクを格納する
- ローカルで完結する Web アプリ（外部サービス・認証なし）
- RTM の基本機能のみ。機能追加より最小限を優先する
- すべての操作をキーボードショートカットで行えること（RTM 準拠）。新しい UI 操作には必ずショートカットを用意する

## Environment

- `mise.local.toml` が `CLAUDE_CONFIG_DIR` を `~/.claude-personal` に設定している
