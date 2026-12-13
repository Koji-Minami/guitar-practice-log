# bench — Web 版と GPUI 版の比較指標

GPUI 版は別実装（ネイティブ）を想定したテンプレートです。同一マシン・同条件で計測し、下表を更新してください。個人の IP アドレスや秘密情報は記載しないでください。

## 測定項目

| 項目 | Web (`web/`) | GPUI 版 | 測定方法（共通） |
|------|--------------|---------|------------------|
| 起動〜初回描画時間 | _要計測_（`measure_web_startup.sh`） | release で初回フレーム約 651 ms（`gpui_first_frame_ms`） | コールド起動から主要 UI が操作可能になるまで |
| 合計メモリ（RSS） | _要計測_ | `/usr/bin/time -l` の maximum resident set size 約 62 MB（起動〜即終了） | 起動直後のプロセス RSS |
| 配布サイズ | フロント `.next` 約 11 MB（`.venv` 除く） | release バイナリ約 33 MB | 本番ビルド成果物のディスク使用量（`du -sh`） |
| 1 万件絞り込み応答時間 | API 中央値 約 6 ms / p95 約 10 ms（ローカル） | 中央値 約 1.9 ms / p95 約 2.5 ms（`Black` + `metronome`、20 回） | ダミーデータ 10,000 件投入後、曲名・メモ検索の p50/p95 |
| 録音中 CPU 使用率 | _要計測_ | UI 録音 3 秒で user 1.71s / real 3.32s（おおよそ 1 コアの半分）。ヘッドレスはメインスレッドがほぼアイドル | 録音中の CPU |
| 録音中メモリ | _要計測_ | UI 録音時の maximum RSS 約 91 MB。ヘッドレス 4 秒は約 12 MB | 録音中の RSS |
| LOC（実装行数） | 約 1,374 行（`app`+`src`+`scripts`） | 約 1,684 行（`gpui/src` の `.rs`） | ソース行数合計 |

## Web 版の参考手順

### ダミーデータ（既定 10,000 件）

```bash
cd web/backend
uv sync
uv run python ../../scripts/generate_dummy_data.py 10000
```

### 1 万件絞り込み（API）

```bash
# バックエンド起動後
time curl -s -o /dev/null -w "%{time_total}\n" \
  "http://127.0.0.1:8000/api/practices?song_name=Black&note=metronome&limit=500"
```

`bench/measure_filter.sh` で複数回サンプルし、中央値を README の表に記入できます。

### 配布サイズ（Web）

```bash
cd web/frontend && npm run build
du -sh .next web/backend/app web/backend/data 2>/dev/null || du -sh .next
```

フロントは `.next`、バックエンドはアプリコード＋ロックファイル（ローカル `.venv` 除く）を別途記録してください。

### LOC

```bash
# cloc がある場合
cloc web --exclude-dir=node_modules,.next,.venv,data
```

## macOS 測定スクリプト

| スクリプト | 内容 |
|------------|------|
| `measure_macos.sh` | GPUI の配布サイズ、LOC、1 万件絞り込み、起動〜初回描画（`/usr/bin/time -l` と `gpui_first_frame_ms`）、ヘッドレス録音中の CPU / RSS |
| `measure_web_startup.sh` | `next start` から最初の HTTP 200 までの時間と RSS |
| `measure_filter.sh` | Web API の絞り込みレイテンシ（API 起動後） |

GPUI バイナリは先に `cd gpui && cargo build --release` してください。録音の測定には、実行中のターミナルへのマイク許可が必要です。

```bash
chmod +x bench/*.sh
./bench/measure_macos.sh
```

## スクリプト

- `measure_filter.sh` — 練習記録 API の絞り込みレイテンシ簡易計測