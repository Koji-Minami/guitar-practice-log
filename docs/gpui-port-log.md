# GPUI 移植作業ログ

`web/`（Next.js + FastAPI）と同じギター練習ログを、`gpui/` のネイティブアプリとして作り直した記録。成功も失敗も時系列で残す。

## 0. 着手前に決めたこと

- 対象リポジトリ: `Koji-Minami/guitar-practice-log`（ローカル `/Users/minamikouji/guitar-practice-log`、ブランチ `feat/gpui-native`）
- 指定: Rust、crates.io の `gpui` 0.3.0、`gpui-component` 0.13、`rusqlite`、スキーマは web 版と同じ
- web 版の SQLite 実スキーマは `web/backend/data/practice.db` の `.schema` で確認した
  - テーブル名は SQLModel の既定どおり `song` と `practicerecord`（スネークケースの `practice_record` ではない）
  - 列: `song(title, artist, target_bpm, id)`、`practicerecord(practice_date, song_id, bpm, minutes, note, id, recording_filename)`

## 1. crates.io のソースを展開して読んだ

ダウンロード先（作業用、リポジトリ外）:

- `https://crates.io/api/v1/crates/gpui/0.3.0/download` → `/tmp/gpui-crates/gpui-0.3.0`
- `https://crates.io/api/v1/crates/gpui-component/0.13.0/download` → `/tmp/gpui-crates/gpui-component-0.13.0`

### gpui 0.3.0 から分かったこと

読んだ場所:

- `Cargo.toml` / `Cargo.toml.orig` / `README.md`
- `examples/hello_world.rs`
- `examples/uniform_list.rs`
- `examples/input.rs`（先頭。テキスト入力は自前の `ElementInputHandler` で、React の `<input>` とは別物）
- `src/app.rs` の `Application`
- `src/elements/uniform_list.rs`
- `src/elements/canvas.rs`
- `src/app/context.rs` の `Context::spawn` / `processor` / `listener`
- `src/window.rs` の `on_next_frame`

分かったこと:

- `Application::new()` は無い。公開されているのは `Application::with_platform(Rc<dyn Platform>)` だけ
- examples は `gpui_platform::application()` を呼ぶ。`gpui_platform` は gpui 本体とは別クレートで、crates.io にも `gpui_platform` 0.3.0 がある
- `Render::render(&mut self, &mut Window, &mut Context<Self>) -> impl IntoElement`
- 1 万件向けは `uniform_list(id, count, closure)`。example は `cx.processor(...)` でエンティティに触る
- 自前描画は `canvas(prepaint, paint)` と `Window::paint_quad` / `paint_path`
- 非同期は `cx.spawn` が `WeakEntity` と `AsyncApp` を渡す。React の `useEffect` + `fetch` ストリームに近いが、状態更新は `entity.update` + `cx.notify()`

学習データとの差:

- 古い GPUI の `Application::new().run(...)` や `ViewContext`、`cx.build_window` はこの 0.3.0 には無い
- `hello_world` が `gpui::Application` を直接作らず `gpui_platform` に依存しているのは、学習データには無かった分割

### gpui-component 0.13.0 から分かったこと

読んだ場所:

- `Cargo.toml` の `[dependencies.gpui]`
- `README.md`（利用例は `gpui_kit::application()` で、component 単体の example ディレクトリは crate 内に無い）
- `src/lib.rs` の `init`
- `src/chart/line_chart.rs`（`LineChart::new` / `.x()` / `.y()` / `.y_domain()` / `.dot()` / `.appear()`）
- `src/chart/mod.rs`（折れ線・棒・円などがある。BPM 推移は `LineChart` を使う）
- `src/button/button.rs`（`Button::new(id).label().on_click()`）
- `src/input/mod.rs` と `input/input.rs`（見た目は `Input::new(&Entity<InputState>)`）
- `src/virtual_list.rs` は `gpui_base` の再エクスポート
- `src/theme/mod.rs` の `init`（`gpui_component::init` を起動時に呼ぶ必要がある）

決定的な依存:

```toml
[dependencies.gpui]
version = "=0.3.16"
optional = true
package = "gpui-pre"
```

`gpui-component` 0.13 が `use gpui::...` している相手は crates.io のパッケージ名 `gpui` 0.3.0 ではなく、パッケージ名 `gpui-pre` 0.3.16（ライブラリ名は `gpui`）である。

crates.io 検索（User-Agent 付き。付けないと 403）:

- `gpui` の最新系と別に `gpui-pre` が存在する
- `gpui-pre-platform` 0.3.16 がある（`gpui_platform` 0.3.0 は `gpui` 0.3.0 用）

`LineChart` の Y は `PlotValue`。実装は `gpui-base` 0.13 の `src/plot/scale.rs` にあり、`f32` / `f64` のみ（`decimal` feature で `Decimal`）。`i32` の BPM はそのまま渡せない。

`InputState::new(window, cx)` と `set_value` / `placeholder` は `gpui-base` 0.13 の `src/input/base/state.rs`。`set_value` は `window` と `Context<InputState>` が要る。React のように `useState` の文字列を JSX に渡す形ではない。

## 2. 指定どおり gpui 0.3.0 と gpui-component 0.13 を同時に置いてみた

`gpui/Cargo.toml` に `gpui = "=0.3.0"`、`gpui_platform = "=0.3.0"`、`gpui-component = "=0.13.0"` を書き、`div().child(Button::new(...))` だけのプローブを `cargo check` した。

### 失敗 1: rustc が古い（試行 1）

最初のツールチェーンは rustc 1.88.0。`cargo check` の全文:

```
error: rustc 1.88.0 is not supported by the following packages:
  notify@9.0.0 requires rustc 1.91
  notify@9.0.0 requires rustc 1.91
  notify@9.0.0 requires rustc 1.91
  notify-types@2.3.1 requires rustc 1.91
  serde-saphyr@1.3.0 requires rustc 1.89
  smol_str@0.3.7 requires rustc 1.89
Either upgrade rustc or select compatible dependency versions with
`cargo update <name>@<current-ver> --precise <compatible-ver>`
```

対処: `rustup update stable`。1.88.0 から 1.100.1（2026-11-25）になった。GPUI の README は MSRV を保証せず latest stable を追う、と書いてある。ここは学習データより新しいコンパイラ要件だった。

### 失敗 2: Metal Toolchain が無い（試行 1）

rustc を上げて再チェックすると、`gpui_platform_apple` のビルドスクリプトが落ちた。全文:

```
error: gpui_platform_apple@0.3.0: metal shader compilation failed:
error: failed to run custom build command for `gpui_platform_apple v0.3.0`

Caused by:
  process didn't exit successfully: `.../build-script-build` (exit status: 1)
  --- stdout
  cargo:rerun-if-changed=.../gpui-0.3.0/src/scene.rs
  ...
  cargo::error=metal shader compilation failed:
  error: error: cannot execute tool 'metal' due to missing Metal Toolchain; use: xcodebuild -downloadComponent MetalToolchain
```

対処: `xcodebuild -downloadComponent MetalToolchain`。約 705 MB をダウンロードし、`Metal Toolchain 17C7003j` が入った。再実行でシェーダは通った。

### 失敗 3: 型が別クレート（試行 1、これで方針を変えた）

プローブのコンパイルエラー全文の要点（`error[E0277]`）:

```
error[E0277]: the trait bound `gpui_component::button::Button: gpui::IntoElement` is not satisfied
  --> src/main.rs:9:15
   |
 9 |         div().child(Button::new("ok").label("x").on_click(|_, _, _| {}))
   |               ----- ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ the trait `gpui::Element` is not implemented for `gpui_component::button::Button`
   |
   ::: .../gpui-0.3.0/src/element.rs:53:1
    |
 53 | pub trait Element: 'static + Sized {
    | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ this is the expected trait
    |
   ::: .../gpui-pre-0.3.16/src/element.rs:53:1
    |
 53 | pub trait Element: 'static + Sized {
    | ---------------------------------- this is the trait that was imported
    = note: required for `gpui_component::button::Button` to implement `gpui::IntoElement`
note: required by a bound in `child`
   --> .../gpui-0.3.0/src/element.rs:203:36
    |
203 |     fn child(mut self, child: impl IntoElement) -> Self
    |                                    ^^^^^^^^^^^ required by this bound in `ParentElement::child`
```

原因: `Button` は `gpui-pre` 0.3.16 の `Element` を実装している。`div()` は crates.io の `gpui` 0.3.0 の `Element` を要求する。同じ名前のトレイトでもクレートが違うので、子に置けない。

対処: アプリの `gpui` 依存を `{ package = "gpui-pre", version = "=0.3.16" }` に変えた。`gpui-component` の折れ線グラフを使う以上、こちらが唯一つながる組み合わせ。crates.io の `gpui` 0.3.0 は「読んだが、component 0.13 と同じウィンドウには載せられない」という結論になった。

## 3. gpui-pre に切り替えてからのコンパイル

### 失敗 4: パッケージ名と import 名が違う（試行 1）

`gpui-pre-platform = "=0.3.16"` を足し、`gpui_pre_platform::application()` と書いた。

```
error[E0433]: cannot find module or crate `gpui_pre_platform` in this scope
   --> src/main.rs:858:5
    |
858 |     gpui_pre_platform::application().run(move |cx: &mut App| {
    |     ^^^^^^^^^^^^^^^^^ use of unresolved module or unlinked crate `gpui_pre_platform`
help: there is a crate or module with a similar name
    |
858 -     gpui_pre_platform::application().run(...)
858 +     gpui_platform::application().run(...)
```

パッケージ名は `gpui-pre-platform`、Rust のクレート名は `gpui_platform`。`src/gpui_platform.rs` の `application()` は `gpui::Application::with_platform(...)` を返す。ここでの `gpui` は `gpui-pre`。

### 失敗 5: スタイル API が学習データと引数が違う（試行 1）

```
error[E0061]: this method takes 1 argument but 0 arguments were supplied
   --> src/main.rs:423:42
    |
423 | ... .child(div().flex_grow().child(format!(
    |                    ^^^^^^^^^-- argument #1 of type `f32` is missing

error[E0599]: no method named `overflow_y_scroll` found for struct `gpui::Div` in the current scope
   --> src/main.rs:696:18
help: there is a method `overflow_y_scrollbar` with a similar name
```

原因:

- `flex_grow` は引数なしの Tailwind 風ではなく `flex_grow(1.)`（`f32`）
- `overflow_y_scroll` は `InteractiveElement` ではなく `StatefulInteractiveElement` 側にある。`div()` のままでは呼べず、先に `.id("advice-body")` が要る。ヘルプの `overflow_y_scrollbar` は別メソッド

対処: `flex_grow(1.)` と `.id(...).overflow_y_scroll()`。この 2 件を直したら `cargo check --tests` は通った。

## 4. 実装した対応

| web / React | GPUI | 理由 |
|-------------|------|------|
| `useState` の文字列 | `Entity<InputState>` と `set_value(text, window, cx)` | テキスト入力はビューのフィールドではなく、ウィンドウに紐づく入力エンティティ。フォーカスと IME を GPUI が持つ |
| `useState` の画面モード、一覧、録音中フラグ | `AppView` の普通のフィールド。変更後に `cx.notify()` | フックは無く、描画は `Render::render` がフィールドを読む |
| `useEffect` で初回 fetch | `AppView::new` で SQL を同期実行 | UI スレッドは 1 つ。起動時の読み込みはコンストラクタで足りる |
| 子コンポーネント | `songs_page` などが `AnyElement` を返す関数 | 関数に分けるだけで、props の再レンダー契約は無い。要素は `'static` なので、参照ではなく `Entity` のクローンとデータのクローンを渡す |
| `onClick` | `Button::on_click` と `cx.listener(\|this, _, window, cx\| ...)` | コールバックの `cx` は `App` なので、ビューに触るには `listener` か `entity.update` が要る |
| 一覧の map | `uniform_list` + `cx.processor` | `gpui-pre` 0.3.16 の `examples/uniform_list.rs` と同じ。行高が一定なら見える範囲だけ作る。`gpui-component` の `VirtualList` は可変高向けの再エクスポートで、今回の行は高さが揃うので使わなかった |
| Recharts `LineChart` | `gpui_component::chart::LineChart` | `src/chart/line_chart.rs` に部品がある。Y は `f64` |
| `fetch` + SSE の `ReadableStream` | バックグラウンドスレッドで `reqwest::blocking` の行読み、`futures::mpsc` を `cx.spawn` で待つ | GPUI のフォアグラウンドタスクは async だが tokio ランタイムをアプリが持たない。ブロッキングの SSE を別スレッドにし、届いた断片で `advice` を足して `notify` する |
| `MediaRecorder` / AnalyserNode | `cpal` の入力コールバック、ピークを `canvas` + `PathBuilder` で描く | ブラウザ API は無い。`Window::on_next_frame`（`Context::on_next_frame`）で波形を毎フレームコピーする |
| `useEffect` のクリーンアップ | `Recorder` を `Option` から `take` して drop するとストリームが止まる | エフェクトの戻り関数は無く、所有権で止める |
| FastAPI の SQLite | 同じプロセスの `rusqlite` | ネイティブなので HTTP を挟まない。スキーマだけ合わせた |

## 5. テストと release ビルド

`cargo test`（2 件）は成功。

- `unix_epoch_is_1970_01_01`（日付換算。`chrono` を足さず Howard Hinnant の通日変換を書いた）
- `filter_uses_song_and_note`（一時 DB で曲名とメモの AND）

`cargo fmt` のあと `cargo build --release` は成功した（rustc 1.100.1、macOS）。

このマシンでの release 計測（再計測は `bench/measure_macos.sh`）:

- バイナリ約 33 MB
- `--bench-startup`: `gpui_first_frame_ms 651`、`/usr/bin/time -l` の maximum resident set size 65,159,168 バイト（約 62 MB）
- `--bench-filter`: 1 万件投入後、`Black` と `metronome` で median 1.899 ms / p95 2.490 ms / 20 回（ヒット 500 行。SQL の LIMIT は 10000）
- `--bench-record-headless 4`: 成功（`peaks=164`、`wav_bytes=361516`）。`ps` の CPU は 2.5% のあと 0%、RSS 約 12 MB。メインスレッドは sleep している
- `--bench-record-ui 3`: `gpui_record_ui_done seconds=3 peaks=120`。real 3.32s に対し user 1.71s。maximum RSS 95,485,952 バイト（約 91 MB）

ヘッドレス録音が最初から成功したので、マイク権限の拒否エラーは今回のセッションでは出ていない。権限の説明は README に書いた。

## 6. 諦めたこと・妥協

- crates.io パッケージ `gpui` 0.3.0 をアプリの UI クレートにすることは諦めた。component 0.13 と型が接続しないため。ソースは読み、エラーは上に残した
- 目標 BPM の破線を同じグラフに重ねることはしていない。`LineChart` は系列が 1 本（`.y()` が 1 つ）。目標値はタイトルと `y_domain` に含めた
- グラフの点は 400 点を超えると等間隔に間引く。1 曲に練習が極端に多いときの描画負荷のため。一覧の仮想スクロールとは別
- 練習一覧の SQL は `LIMIT 10000`。それ以上は次のページを作っていない
- `.app` バンドルと `NSMicrophoneUsageDescription` は付けていない。`cargo run` のバイナリは Info.plist を持たない。README に、許可はターミナル側であることと、配るときは plist が要ることを書いた
- LLM は GPUI 組み込みの HTTP クライアントではなく reqwest。ストリーミング表示自体はチャネル経由で逐次やっている
- 録音ファイルの実体は `<データディレクトリ>/recordings/`。web 版と同じ DB を `GUITAR_DB_DIR` で指せば行は共有できるが、web サーバーは自分の `data/recordings` を見る。ディレクトリを web の `data` にすればファイルも同じ場所になる

## 7. web 版と比べた所感

楽だったこと:

- 一覧もグラフも録音も 1 プロセスで完結する。CORS も SSE のプロキシも無い
- `uniform_list` は、1 万件を DOM に載せるより「見えている行だけ作る」が最初から言語の機能になっている
- 入力の実体が `Entity` なので、フォームの再描画でカーソル位置を自分で守らなくてよい
- release バイナリが 1 ファイルで、`.next` と Python 仮想環境の組み合わせより起動手順が短い

つらかったこと:

- 依存の「gpui」が 2 つある。名前が同じでクレートが違う、というエラーは型を眺めてもすぐには分からない
- `window` と `cx` のどちらが要るメソッドかが部品ごとに違う。`set_value` は両方、`notify` は `cx` だけ、`on_next_frame` は両方
- 要素は `'static` なので、render 中の `&self` を子に貸せない。リスト行はクローンする
- ドキュメントの入口が `gpui.rs` と `gpui-kit` の README に分かれていて、component 0.13 の crate 単体には examples ディレクトリが無い。example は `gpui` 0.3.0 側にあり、そのままでは component と型が合わない
- Metal Toolchain と rustc の更新が、コードを書く前の環境作業になった

## 8. 振り返り

移植の本体は画面の書き直しより、「どの gpui にリンクするか」をソースで確定することだった。0.3.0 の examples は今の書き方（`Render`、`uniform_list`、`cx.processor`、`gpui_platform::application`）を教えてくれた。component 0.13 はその書き方の相手が `gpui-pre` 0.3.16 だと `Cargo.toml` が教えてくれた。両方を同時に `child` したときの E0277 が、推測をコンパイルエラーに変えた。

機能としては曲と練習の作成・更新・削除、BPM の折れ線、1 万件の仮想リストと絞り込み、cpal 録音と波形、WAV 保存と rodio 再生、環境変数経由の SSE 風アドバイスまで release ビルドで通っている。録音中の CPU は UI を動かした 3 秒の 1 回分なので、ブログに載せるときはスクリプトで取り直す前提の数字である。

## 9. ブログにするなら

1. 同じ練習ログを、ブラウザとネイティブで作り比べる
2. crates.io の gpui 0.3.0 を開いて、最初に古い記憶が外れたところ（`Application::new` が無い、`gpui_platform` が別クレート）
3. gpui-component 0.13 の `Cargo.toml` が指していた `gpui-pre` 0.3.16
4. コンパイルエラー全文: Button を div の子にできない
5. rustc 1.88 と Metal Toolchain で止まった話
6. React のフックが、Entity と `cx.notify` と `cx.spawn` のどれに落ちたか
7. 1 万件は `uniform_list`、グラフは `LineChart`、波形は `canvas`
8. マイクは Info.plist が無いバイナリだと、許可の相手がターミナルになる
9. 数字: 起動 651 ms、バイナリ 33 MB、絞り込み 約 2 ms、録音 UI の RSS 約 91 MB
10. ネイティブが楽だった場所と、クレートが二つあるせいでつらかった場所
