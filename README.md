# Clipnest

![Platform](https://img.shields.io/badge/platform-macOS-lightgrey?logo=apple)
![Tauri](https://img.shields.io/badge/Tauri-2.x-blue?logo=tauri)
![Rust](https://img.shields.io/badge/Rust-1.70%2B-orange?logo=rust)
![SvelteKit](https://img.shields.io/badge/SvelteKit-2.x-red?logo=svelte)
![License](https://img.shields.io/badge/license-MIT-green)

macOS 向けのクリップボードマネージャー。コピー履歴をすばやく検索・ペーストできます。

![Clipnest screenshot](docs/screenshot.png)

---

## 機能

- **履歴管理** — テキスト・画像のコピー履歴を自動保存
- **高速検索** — インクリメンタルサーチで過去のコピーをすぐに見つける
- **グローバルホットキー** — どのアプリからでも `Cmd+Shift+C` で即起動
- **ワンキーペースト** — 矢印キーで選択、Enter で前のアプリに自動ペースト
- **暗号化保存** — クリップボードデータを AES-256-GCM で暗号化してローカル保存
- **機密検出** — パスワード・クレジットカード番号などの保存を自動スキップ
- **自動削除** — 設定した日数を過ぎた古い履歴を自動削除
- **ダークモード対応** — macOS のカラースキームに自動追従
- **画像プレビュー** — コピーした画像をその場で確認

---

## 動作要件

- macOS 13 (Ventura) 以降
- **アクセシビリティ権限** (自動ペーストに必要)

---

## インストール

### ビルド済みアプリを使う

> リリース版は Releases ページからダウンロードできます（準備中）

ダウンロードした `.dmg` を開き、`Clipnest.app` を `/Applications` にコピーしてください。

初回起動時にアクセシビリティ権限を要求するダイアログが表示されます。「システム設定を開く」→ Clipnest をリストに追加してトグルを ON にしてください。

### ソースからビルドする

**必要なツール**

- [Rust](https://www.rust-lang.org/tools/install) (1.70+)
- [Node.js](https://nodejs.org/) (20+)
- Xcode Command Line Tools

```bash
git clone https://github.com/kobakichi/clipnest-app.git
cd clipnest-app
npm install
npm run tauri build
```

ビルド成功後、`src-tauri/target/release/bundle/macos/Clipnest.app` が生成されます。

---

## 使い方

| 操作 | 動作 |
|------|------|
| `Cmd+Shift+C` | Clipnest を開く / 閉じる |
| `↑` / `↓` | クリップを選択 |
| `Enter` | 選択したクリップを前のアプリにペースト |
| `Cmd+Delete` | 選択したクリップを削除 |
| 検索欄に入力 | クリップを絞り込む |
| `⚙` ボタン | 設定を開く |

---

## 設定

設定画面から以下を変更できます。

| 設定項目 | 説明 |
|----------|------|
| ホットキー | 起動ショートカットキーの変更 |
| 保存期間 | 履歴の自動削除までの日数 |
| 監視の有効/無効 | クリップボード監視のオン/オフ |

---

## 技術スタック

| レイヤー | 技術 |
|----------|------|
| フロントエンド | SvelteKit 2 + TypeScript |
| バックエンド | Rust (Tauri 2) |
| データベース | SQLite (rusqlite, WAL モード) |
| 暗号化 | AES-256-GCM (aes-gcm) |
| 検索 | SQLite FTS5 |
| ペースト | CGEventPostToPid (Accessibility API) |

---

## 開発

```bash
npm install
npm run tauri dev   # 開発サーバー起動
```

> **注意**: 自動ペースト機能は `tauri build` でビルドした `.app` でのみ正常動作します。  
> 開発モードではアクセシビリティ権限がリビルドのたびにリセットされるため、ペーストは手動 (Cmd+V) で確認してください。

---

## License

MIT
