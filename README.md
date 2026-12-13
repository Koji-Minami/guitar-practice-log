# guitar-practice-log

ギター練習の曲・BPM・時間を記録し、推移グラフ・録音・LLM メニュー提案を行う Web アプリです。

## 構成

| パス | 技術 |
|------|------|
| `web/frontend` | Next.js（App Router, TypeScript）, Recharts |
| `web/backend` | FastAPI, SQLModel, SQLite |
| `gpui/` | ネイティブ版。`gpui-component` 0.13 と、それが依存する `gpui-pre` 0.3.16 |
| `bench/` | Web 版と GPUI 版の比較指標（[bench/README.md](bench/README.md)） |
| `scripts/generate_dummy_data.py` | ダミー練習記録生成（件数引数、既定 10,000） |

## 機能概要

- 曲 CRUD（`title`, `artist`, `target_bpm`）
- 練習記録 CRUD（`date`, `song_id`, `bpm`, `minutes`, `note`）
- 曲ごとの BPM 折れ線グラフ（Recharts）
- 練習一覧と曲名・メモによる絞り込み
- ブラウザ録音（MediaRecorder / Web Audio API）、録音中の波形表示、WAV を API 経由でローカル保存・再生
- OpenAI 互換 API による練習アドバイス（SSE ストリーミング）。環境変数 `LLM_BASE_URL`, `LLM_API_KEY`, `LLM_MODEL`（Ollama 可）

## 開発環境のセットアップ

以下のコマンドは **リポジトリを clone したディレクトリ**（例: `~/guitar-practice-log`）を起点に実行してください。ホームディレクトリ（`~`）だけでは `web/backend` は存在しません。

```bash
git clone https://github.com/Koji-Minami/guitar-practice-log.git
cd guitar-practice-log
```

### バックエンド

[uv](https://docs.astral.sh/uv/) を利用します（未導入の場合は `brew install uv` など）。

```bash
cd web/backend
uv sync
cp .env.example .env
uv run uvicorn app.main:app --reload --host 127.0.0.1 --port 8000
```

LLM を使う場合は `.env` に `LLM_BASE_URL` / `LLM_API_KEY` / `LLM_MODEL` を追記してください。

### フロントエンド

```bash
cd web/frontend
npm install
cp .env.example .env.local
npm run dev
```

ブラウザで [http://localhost:3000](http://localhost:3000) を開きます。API は既定で `http://127.0.0.1:8000` です。

## 本番起動手順

リロードなしの本番運用例です。別ターミナルでフロントと API を起動します。

### API（uvicorn・reload なし）

```bash
cd web/backend
uv sync
uv run uvicorn app.main:app --host 127.0.0.1 --port 8000
```

### フロント（ビルド後 start）

```bash
cd web/frontend
export NEXT_PUBLIC_API_URL=http://127.0.0.1:8000/api
npm run build
npm run start
```

`npm run start` の既定ポートは 3000 です。変更する場合は Next.js の `-p` オプションを利用してください。

## ダミーデータ

```bash
cd web/backend
uv sync

# 既定 10,000 件（リポジトリルートから）
uv run python ../../scripts/generate_dummy_data.py

# 件数指定
uv run python ../../scripts/generate_dummy_data.py 5000
```

## ネイティブ版（GPUI）

`gpui-component` 0.13 は crates.io のパッケージ `gpui` 0.3.0 ではなく `gpui-pre` 0.3.16 にリンクします。型が別クレートになるため、アプリも `gpui-pre` を使います。経緯は [docs/gpui-port-log.md](docs/gpui-port-log.md) にあります。

```bash
cd gpui
cargo run --release
```

データベースは `gpui/data/practice.db`（`GUITAR_DB_DIR` で変更可）です。テーブル名 `song` / `practicerecord` は web 版と同じです。web 版の DB を共有するときは、そのディレクトリを `GUITAR_DB_DIR` に指定してください。録音ファイル名は DB にファイル名だけを保存し、実体は `<データディレクトリ>/recordings/` に置きます。

LLM は web 版と同じ環境変数です。未設定時は `LLM_BASE_URL=http://127.0.0.1:11434/v1`、`LLM_API_KEY=ollama`、`LLM_MODEL=llama3.2` です。秘密情報はリポジトリに入れないでください。

```bash
export LLM_BASE_URL=http://127.0.0.1:11434/v1
export LLM_API_KEY=ollama
export LLM_MODEL=llama3.2
cargo run --release
```

### macOS のマイク権限

`cpal` は Core Audio 経由で入力デバイスを開きます。`cargo run` したプロセスのマイク利用は、起動元のアプリ（Terminal、iTerm、Cursor など）に対する「システム設定 → プライバシーとセキュリティ → マイク」の許可が必要です。拒否されていると録音開始時にエラーになります。

`cargo build --release` の成果物は `.app` バンドルではないため、`Info.plist` の `NSMicrophoneUsageDescription` は付きません。Finder から配る `.app` にする場合は、そのキーに録音目的の説明文を入れてください。説明文が無いと macOS はマイクプロンプトを出さずに拒否します。

初回ビルドで Metal シェーダのコンパイルに失敗する場合は、次で Metal Toolchain を入れてからやり直してください。

```bash
xcodebuild -downloadComponent MetalToolchain
```

## ベンチマーク

Web 版と GPUI 版の比較項目は [bench/README.md](bench/README.md) を参照してください。

## ライセンス

MIT（必要に応じて変更してください）