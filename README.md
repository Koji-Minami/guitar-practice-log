# guitar-practice-log

ギター練習の曲・BPM・時間を記録し、推移グラフ・録音・LLM メニュー提案を行う Web アプリです。

## 構成

| パス | 技術 |
|------|------|
| `web/frontend` | Next.js（App Router, TypeScript）, Recharts |
| `web/backend` | FastAPI, SQLModel, SQLite |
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

### バックエンド

```bash
cd web/backend
python3 -m venv .venv
source .venv/bin/activate
pip install -r requirements.txt
cp .env.example .env   # 必要に応じて LLM 設定を編集
uvicorn app.main:app --reload --host 127.0.0.1 --port 8000
```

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
source .venv/bin/activate
export LLM_BASE_URL LLM_API_KEY LLM_MODEL   # 任意
uvicorn app.main:app --host 127.0.0.1 --port 8000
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
# 既定 10,000 件
python scripts/generate_dummy_data.py

# 件数指定
python scripts/generate_dummy_data.py 5000
```

バックエンドの venv を有効化し、`web/backend` が PYTHONPATH に含まれるようリポジトリルートから実行してください。

## ベンチマーク

Web 版と GPUI 版の比較項目は [bench/README.md](bench/README.md) を参照してください。

## ライセンス

MIT（必要に応じて変更してください）