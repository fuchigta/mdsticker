# AGENTS.md

Tauri 2 の付箋アプリです。フロントは `src/`（React + TypeScript、Vite）、バックエンドは `src-tauri/`（Rust、sqlx + SQLite）にあります。
ここにはコードから見えにくいことだけを書きます。閾値・対象範囲・その根拠は、各設定ファイルとワークフローのコメントが正です。

## コマンド

- 依存の導入: `pnpm install --frozen-lockfile`（pnpm の版は `package.json` の `packageManager`）
- フロントの型検査とビルド: `pnpm build`
- テスト: `src-tauri/` で `cargo test`。Linux では GTK / WebKitGTK の開発パッケージが要る（一覧は `.github/workflows/check.yml`）
  - 書き換えながら繰り返すときは `cargo test --lib`。テストは今のところすべて lib にあるので件数は減らず、アプリ本体の lib と実行ファイルを作らない分だけ速い（1 行変更後で約 18 秒 → 約 4 秒、2026-12-30 実測）。
  - 名前で絞るときも `cargo test --lib <名前>` とする。`--lib` を付けないと、絞ってもビルドの待ち時間は変わらない。
  - 終える前に、`--lib` なしの `cargo test` を 1 回通す（`main.rs` のビルドと doctest も含む、CI と同じ範囲）。
- 重複の検査: `pnpm dlx jscpd@5.4.3 --no-tips --no-colors .`

テストは Rust 側だけにあります（proptest の性質テストを含む）。フロントを変えたときに自動で確かめられるのは `pnpm build` までです。PR の CI では走らない（タグ push の配布ビルドで初めて走る）ので、手元で実行します。

## 壊しやすいところ

- 適用済みのマイグレーション `src-tauri/db/001_init.sql` は、改行コードも含めて 1 バイトも変えない。sqlx が記録済みのチェックサムと照合するため、変えると既存の利用者の DB でアプリが起動しなくなる。スキーマの変更は `src-tauri/db/` に新しいファイルを足して行う（`.gitattributes` のコメント参照）。
- sqlx はローカルの SQLite ファイルにだけ使うので、TLS の feature は足さない。
- LICENSE は未設置で、自クレートのライセンスも宣言していない。`src-tauri/deny.toml` は「未宣言」の印を自クレートにだけ許可している。ライセンスを決めるのはリポジトリ所有者なので、LICENSE や `license` を推測で足さない。

## 品質ゲート

PR では次の検査が走ります。

- 複雑度（cccc）: `cccc.toml`
- 重複（jscpd）: `.jscpd.json`、根拠は `.github/workflows/jscpd.yml`。閾値は行の重複率と比べられ、超えたときだけ落ちる。手元で `--ignore` を渡すと設定の ignore が置き換わり、値がずれる。
- ミューテーション（cargo-mutants、差分のみ）: `src-tauri/.cargo/mutants.toml`、上限は `.github/workflows/mutation.yml`。手元での回し方は `mutants.toml` の冒頭にある。
- 依存のライセンスと取得元（cargo-deny）: `src-tauri/deny.toml`。脆弱性の検査（advisories）は週次と手動だけで、落ちたら ignore に足さず依存を更新する。
- 依存の engines 互換: `.github/workflows/audit.yml`

複雑度と重複の閾値はラチェットです。リファクタで実測の最大値や重複率が下がったら、閾値も下げます。ミューテーションの生き残りは、上限を上げずにテストを足して殺すのが基本です（等価ミュータントの扱いは `mutation.yml` のコメントが正）。

## コミット

Conventional Commits 形式で、要約は英語です。検査で強制しているものではなく、これまでの慣習です。
