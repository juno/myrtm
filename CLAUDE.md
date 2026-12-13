# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

RTM 風の、キーボードだけで操作する個人用タスク管理デスクトップアプリ。Rust + GPUI。設計は `docs/superpowers/specs/2026-12-13-mvp-design.md`、キー一覧とデータディレクトリの構成は README.md。

## コマンド

```
cargo test -p myrtm-core                 # core のテスト
cargo test -p myrtm-core recurrence      # 1モジュール / 1テストだけ（名前で絞る）
cargo test --workspace                   # 全部
cargo run -p myrtm -- <data dir>         # アプリを起動
```

- Rust 1.100 以上が必要（gpui 0.3）。mise の Rust が古いときは `rustup run stable cargo ...` で動かす
- `cargo` は `~/.cargo` に書き込むので、sandbox の外で実行する

## 構成

Cargo workspace に2つの crate がある。

- `core/`（package `myrtm-core`）: UI に依存しない処理。テストはほぼすべてここにある
  - `task.rs`: タスク1行の parse / format（`- [ ] タイトル ⏫ 📅 日付 🔁 ルール #tag postponed:N ✅ 日付 list:名前`）
  - `recurrence.rs`: 繰り返しルールと次の回の計算
  - `smart_add.rs`: 追加欄の RTM 風記法（`!1 ^date #tag *rule`）→ Task
  - `store.rs`: データディレクトリの読み書きと完了処理（sweep）
  - `view.rs`: List / Today / 延期10回以上の抽出と並び順
- `app/`（package `myrtm`）: GPUI の画面。`ui.rs`（ルートビューとキー操作）、`input.rs`（1行入力）、`parse.rs`（入力欄の検証。テストあり）、`watch.rs`（ファイル監視）

## 守ること

- **ファイルが唯一の正。** Claude Code が同じファイルを同時に編集する。アプリの書き込みはすべて `Store` 経由で、書く直前に読み直し、対象の行だけを置き換える。行が見つからなければ `StoreError::Conflict` で何も書かない。ファイル全体をメモリの状態で上書きしない
- **完了処理（sweep）** は `[x]` の行を `done/YYYY-MM.md` に移し、繰り返しタスクなら同じ位置に次の回を作る。done への追記が先で、リストの書き換えは後。起動時とファイル変更のたびに走るので、何もすることがないときは一切書き込まないこと（書くと監視が反応してループする）
- 繰り返しの次の回は期限から数え、今日の日付は使わない。延期は元の期限 +1 日
- `core` の中で現在時刻を取らない。「今日」は app から `today: NaiveDate` で渡す
- タスク以外の行（見出し、メモ）は変えない。タイトルに `#tag` や絵文字マーカーが入ると読み直しでメタデータになるので、入力時に `parse_line(to_line())` の往復で検証している
- 書式を変えたら `core/src/agents_md.rs`（データディレクトリの `AGENTS.md` の本文）も直す。既存のデータディレクトリの `AGENTS.md` は上書きされない

## Environment

- `mise.local.toml` が `CLAUDE_CONFIG_DIR` を `~/.claude-personal` に設定している
