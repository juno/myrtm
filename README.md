# myrtm

Remember The Milk 風の、キーボードだけで操作するミニマルなタスク管理デスクトップアプリ。

- Rust + GPUI（`core/` がタスクの処理、`app/` が画面）
- タスクはデータディレクトリの Markdown ファイルに入る。Claude Code など外部からの編集も反映される

## データディレクトリ

```
AGENTS.md      # Claude Code 向けの書式の説明（初回に自動で作られる）
lists/         # 1ファイル = 1リスト（Inbox.md など）
done/          # 完了したタスク（2026-12.md のように月ごと）
```

場所は 引数 → 環境変数 `MYRTM_DIR` → `~/myrtm` の順で決まる。

## ビルドと実行

- Rust 1.100 以上が必要（gpui 0.3 が使う `str::trim_prefix` が 1.100 で安定化されたため）。mise の Rust が古いときは `mise up rust`
- Metal シェーダーは起動時にコンパイルする（`runtime_shaders`）ので、Xcode の Metal Toolchain は不要

```
cargo test -p myrtm-core
cargo test --workspace
cargo run -p myrtm -- <dir>
```

## キー

| キー | 操作 |
|---|---|
| `j` / `k` | 次 / 前のタスク |
| `t` | タスクを追加（`^tomorrow` `!1` `#tag` `*every week on monday`） |
| `c` | 完了 |
| `p` | 延期 |
| `d` | 期限を変更 |
| `1` `2` `3` `4` | 優先度 1 / 2 / 3 / なし |
| `s` | タグを編集 |
| `r` | タイトルを変更 |
| `f` | 繰り返しを変更 |
| `m` | 別のリストへ移動 |
| `Delete` | 削除 |
| `Esc` | 入力をやめる |
| `g t` / `g p` | Today / 延期10回以上 |
| `g 1`〜`g 9` | 1〜9番目のリスト |
| `g ]` / `g [` | 次 / 前のリスト（端で折り返す） |
| `q` | 終了 |
