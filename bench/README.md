# bench — Web 版と GPUI 版の比較指標

GPUI 版は別実装（ネイティブ）を想定したテンプレートです。同一マシン・同条件で計測し、下表を更新してください。個人の IP アドレスや秘密情報は記載しないでください。

## 測定項目

| 項目 | Web (`web/`) | GPUI 版 | 測定方法（共通） |
|------|--------------|---------|------------------|
| 起動〜初回描画時間 | _要計測_ | _要計測_ | コールド起動から主要 UI が操作可能になるまで（秒） |
| 合計メモリ（RSS） | _要計測_ | _要計測_ | 起動直後・アイドル時のプロセス RSS 合計 |
| 配布サイズ | フロント `.next` 約 11 MB（venv 除く） | _要計測_ | 本番ビルド成果物のディスク使用量（`du -sh`） |
| 1 万件絞り込み応答時間 | API 中央値 約 6 ms / p95 約 10 ms（ローカル） | _要計測_ | ダミーデータ 10,000 件投入後、曲名・メモ検索の p50/p95 |
| 録音中 CPU 使用率 | _要計測_ | _要計測_ | 30 秒録音中の平均 CPU（%） |
| 録音中メモリ | _要計測_ | _要計測_ | 録音中の RSS 増分（MB） |
| LOC（実装行数） | 約 1,374 行（`app`+`src`+`scripts`） | _要計測_ | ソース `.py`/`.ts`/`.tsx` の行数合計 |

## Web 版の参考手順

### ダミーデータ（既定 10,000 件）

```bash
cd web/backend
python3 -m venv .venv && source .venv/bin/activate
pip install -r requirements.txt
python ../../scripts/generate_dummy_data.py 10000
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

フロントは `.next`、バックエンドはアプリコード＋依存（venv 除く）を別途記録してください。

### LOC

```bash
# cloc がある場合
cloc web --exclude-dir=node_modules,.next,.venv,data
```

## スクリプト

- `measure_filter.sh` — 練習記録 API の絞り込みレイテンシ簡易計測