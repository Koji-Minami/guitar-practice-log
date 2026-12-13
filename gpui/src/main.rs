mod audio;
mod db;
mod llm;

use std::ops::Range;
use std::time::{Duration, Instant};

use anyhow::Context as _;
use db::{Db, Practice, Song};
use futures::StreamExt;
use gpui::prelude::*;
use gpui::{
    App, Bounds, Context, Entity, PathBuilder, Render, SharedString, Window, WindowBounds,
    WindowOptions, canvas, div, fill, point, px, rgb, size, uniform_list,
};
use gpui_component::Disableable as _;
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::chart::LineChart;
use gpui_component::input::{Input, InputState};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Songs,
    Practices,
    Advice,
}

struct Opts {
    started: Instant,
    bench_startup: bool,
    bench_record_secs: Option<u64>,
}

struct AppView {
    db: Db,
    page: Page,
    status: SharedString,
    songs: Vec<Song>,
    practices: Vec<Practice>,
    chart: Vec<(String, f64)>,
    chart_target: f64,
    selected_song: Option<i64>,
    selected_practice: Option<i64>,
    editing_song: Option<i64>,
    editing_practice: Option<i64>,
    title: Entity<InputState>,
    artist: Entity<InputState>,
    target_bpm: Entity<InputState>,
    p_date: Entity<InputState>,
    p_bpm: Entity<InputState>,
    p_minutes: Entity<InputState>,
    p_note: Entity<InputState>,
    filter_song: Entity<InputState>,
    filter_note: Entity<InputState>,
    recorder: Option<audio::Recorder>,
    wave: Vec<f32>,
    pending_recording: Option<String>,
    advice: String,
    advice_running: bool,
    started: Instant,
    bench_startup: bool,
    startup_printed: bool,
}

impl AppView {
    fn new(
        opts: Opts,
        title: Entity<InputState>,
        artist: Entity<InputState>,
        target_bpm: Entity<InputState>,
        p_date: Entity<InputState>,
        p_bpm: Entity<InputState>,
        p_minutes: Entity<InputState>,
        p_note: Entity<InputState>,
        filter_song: Entity<InputState>,
        filter_note: Entity<InputState>,
    ) -> Self {
        let db = Db::open().expect("データベースを開けませんでした");
        let mut view = Self {
            db,
            page: Page::Practices,
            status: "準備完了".into(),
            songs: Vec::new(),
            practices: Vec::new(),
            chart: Vec::new(),
            chart_target: 0.0,
            selected_song: None,
            selected_practice: None,
            editing_song: None,
            editing_practice: None,
            title,
            artist,
            target_bpm,
            p_date,
            p_bpm,
            p_minutes,
            p_note,
            filter_song,
            filter_note,
            recorder: None,
            wave: Vec::new(),
            pending_recording: None,
            advice: String::new(),
            advice_running: false,
            started: opts.started,
            bench_startup: opts.bench_startup,
            startup_printed: false,
        };
        if let Err(err) = view.db.list_songs().and_then(|songs| {
            view.songs = songs;
            view.selected_song = view.songs.first().map(|song| song.id);
            view.practices = view.db.list_practices("", "")?;
            Ok(())
        }) {
            view.status = format!("{err:#}").into();
        }
        if let Some(song_id) = view.selected_song {
            if let Err(err) = view.load_chart(song_id) {
                view.status = format!("{err:#}").into();
            }
        }
        view
    }

    fn reload(&mut self, cx: &App) -> anyhow::Result<()> {
        self.songs = self.db.list_songs()?;
        if self.selected_song.is_none() {
            self.selected_song = self.songs.first().map(|song| song.id);
        }
        let song_filter = self.filter_song.read(cx).value().to_string();
        let note_filter = self.filter_note.read(cx).value().to_string();
        self.practices = self
            .db
            .list_practices(song_filter.trim(), note_filter.trim())?;
        Ok(())
    }

    fn load_chart(&mut self, song_id: i64) -> anyhow::Result<()> {
        let (target, points) = self.db.bpm_series(song_id)?;
        self.chart_target = target as f64;
        self.chart = points;
        Ok(())
    }

    fn set_status(&mut self, message: impl Into<SharedString>) {
        self.status = message.into();
    }

    fn arm_wave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.on_next_frame(window, |this, window, cx| {
            if let Some(recorder) = &this.recorder {
                this.wave = recorder.peaks();
            }
            let still = this.recorder.is_some();
            cx.notify();
            if still {
                this.arm_wave(window, cx);
            }
        });
    }

    fn begin_recording(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<()> {
        if self.recorder.is_some() {
            return Ok(());
        }
        self.recorder = Some(audio::Recorder::start()?);
        self.wave.clear();
        self.arm_wave(window, cx);
        self.set_status("録音中");
        Ok(())
    }

    fn stop_recording(&mut self) -> anyhow::Result<()> {
        let recorder = self.recorder.take().context("録音していません")?;
        let filename = format!("{}.wav", uuid::Uuid::new_v4());
        let path = self.db.recording_path(&filename);
        recorder.stop_and_write(&path)?;
        self.pending_recording = Some(filename);
        self.wave.clear();
        self.set_status("録音を停止しました。保存すると練習記録に紐づきます");
        Ok(())
    }

    fn save_song(&mut self, cx: &mut Context<Self>) {
        let title = self.title.read(cx).value().to_string();
        let artist = self.artist.read(cx).value().to_string();
        let bpm = match parse_range(&self.target_bpm.read(cx).value(), 1, 400, "目標 BPM") {
            Ok(bpm) => bpm,
            Err(err) => {
                self.set_status(err);
                return;
            }
        };
        if title.trim().is_empty() {
            self.set_status("タイトルを入力してください");
            return;
        }
        if let Err(err) = self
            .db
            .upsert_song(self.editing_song, title.trim(), artist.trim(), bpm)
        {
            self.set_status(format!("{err:#}"));
            return;
        }
        self.editing_song = None;
        if let Err(err) = self.reload(cx) {
            self.set_status(format!("{err:#}"));
            return;
        }
        self.set_status("曲を保存しました");
        cx.notify();
    }

    fn save_practice(&mut self, cx: &mut Context<Self>) {
        let Some(song_id) = self.selected_song else {
            self.set_status("先に曲を選んでください");
            return;
        };
        let date = self.p_date.read(cx).value().to_string();
        if !valid_date(date.trim()) {
            self.set_status("日付は YYYY-MM-DD です");
            return;
        }
        let bpm = match parse_range(&self.p_bpm.read(cx).value(), 1, 400, "BPM") {
            Ok(bpm) => bpm,
            Err(err) => {
                self.set_status(err);
                return;
            }
        };
        let minutes = match parse_range(&self.p_minutes.read(cx).value(), 0, 24 * 60, "分数") {
            Ok(minutes) => minutes,
            Err(err) => {
                self.set_status(err);
                return;
            }
        };
        let note = self.p_note.read(cx).value().to_string();
        let recording = self.pending_recording.clone();
        if let Err(err) = self.db.upsert_practice(
            self.editing_practice,
            date.trim(),
            song_id,
            bpm,
            minutes,
            note.trim(),
            recording.as_deref(),
        ) {
            self.set_status(format!("{err:#}"));
            return;
        }
        self.pending_recording = None;
        self.editing_practice = None;
        if let Err(err) = self.reload(cx) {
            self.set_status(format!("{err:#}"));
            return;
        }
        if let Err(err) = self.load_chart(song_id) {
            self.set_status(format!("{err:#}"));
            return;
        }
        self.set_status("練習記録を保存しました");
        cx.notify();
    }

    fn search(&mut self, cx: &mut Context<Self>) {
        if let Err(err) = self.reload(cx) {
            self.set_status(format!("{err:#}"));
        } else {
            self.set_status(format!("{} 件", self.practices.len()));
        }
        cx.notify();
    }

    fn request_advice(&mut self, cx: &mut Context<Self>) {
        if self.advice_running {
            return;
        }
        let lines = match self.db.recent_practice_lines(20) {
            Ok(lines) => lines,
            Err(err) => {
                self.set_status(format!("{err:#}"));
                return;
            }
        };
        self.advice.clear();
        self.advice_running = true;
        self.set_status("アドバイスを生成中");
        let mut rx = llm::start_advice(lines);
        cx.spawn(async move |this, async_cx| {
            while let Some(event) = rx.next().await {
                let done = matches!(event, llm::AdviceEvent::Done);
                this.update(async_cx, |view, cx| {
                    match event {
                        llm::AdviceEvent::Text(text) => view.advice.push_str(&text),
                        llm::AdviceEvent::Error(err) => view.set_status(err),
                        llm::AdviceEvent::Done => {
                            view.advice_running = false;
                            view.set_status("アドバイス完了");
                        }
                    }
                    cx.notify();
                })
                .ok();
                if done {
                    break;
                }
            }
        })
        .detach();
        cx.notify();
    }
}

impl Render for AppView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.bench_startup && !self.startup_printed {
            self.startup_printed = true;
            println!("gpui_first_frame_ms {}", self.started.elapsed().as_millis());
            cx.on_next_frame(window, |_, _, cx| cx.quit());
        }

        let wave = self.wave.clone();
        let chart = self.chart.clone();
        let chart_target = self.chart_target;
        let page = self.page;
        let status = self.status.clone();
        let songs = self.songs.clone();
        let practices = self.practices.clone();
        let selected_song = self.selected_song;
        let editing_song = self.editing_song;
        let pending = self.pending_recording.clone();
        let advice = self.advice.clone();
        let advice_running = self.advice_running;
        let recording = self.recorder.is_some();

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0xfaf7f2))
            .text_color(rgb(0x1c1917))
            .p_4()
            .gap_3()
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(div().text_lg().child("Guitar Practice Log"))
                    .child(nav_button("曲", page == Page::Songs, cx, Page::Songs))
                    .child(nav_button(
                        "練習",
                        page == Page::Practices,
                        cx,
                        Page::Practices,
                    ))
                    .child(nav_button(
                        "アドバイス",
                        page == Page::Advice,
                        cx,
                        Page::Advice,
                    )),
            )
            .child(div().text_sm().text_color(rgb(0x78716c)).child(status))
            .child(match page {
                Page::Songs => self.songs_page(songs, editing_song, cx),
                Page::Practices => self.practices_page(
                    songs,
                    practices,
                    chart,
                    chart_target,
                    selected_song,
                    pending,
                    recording,
                    wave,
                    window,
                    cx,
                ),
                Page::Advice => advice_page(advice, advice_running, cx),
            })
    }
}

impl AppView {
    fn songs_page(
        &self,
        songs: Vec<Song>,
        editing_song: Option<i64>,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .font_weight(gpui::FontWeight::BOLD)
                    .child(if editing_song.is_some() {
                        "曲を編集"
                    } else {
                        "曲を追加"
                    }),
            )
            .child(labeled("タイトル", Input::new(&self.title)))
            .child(labeled("アーティスト", Input::new(&self.artist)))
            .child(labeled("目標 BPM", Input::new(&self.target_bpm)))
            .child(
                div().flex().gap_2().child(
                    Button::new("save-song")
                        .primary()
                        .label("保存")
                        .on_click(cx.listener(|this, _, _, cx| this.save_song(cx))),
                ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .children(songs.into_iter().map(|song| {
                        let id = song.id;
                        div()
                            .flex()
                            .gap_2()
                            .items_center()
                            .child(div().flex_grow(1.).child(format!(
                                "{} / {} / 目標 {} BPM",
                                song.title, song.artist, song.target_bpm
                            )))
                            .child(
                                Button::new(("edit-song", id as usize))
                                    .label("編集")
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.editing_song = Some(id);
                                        let title = song.title.clone();
                                        let artist = song.artist.clone();
                                        let bpm = song.target_bpm.to_string();
                                        this.title.update(cx, |state, cx| {
                                            state.set_value(title, window, cx);
                                        });
                                        this.artist.update(cx, |state, cx| {
                                            state.set_value(artist, window, cx);
                                        });
                                        this.target_bpm.update(cx, |state, cx| {
                                            state.set_value(bpm, window, cx);
                                        });
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new(("del-song", id as usize))
                                    .danger()
                                    .label("削除")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Err(err) = this.db.delete_song(id) {
                                            this.set_status(format!("{err:#}"));
                                        } else if let Err(err) = this.reload(cx) {
                                            this.set_status(format!("{err:#}"));
                                        } else {
                                            this.set_status("曲を削除しました");
                                        }
                                        cx.notify();
                                    })),
                            )
                    })),
            )
            .into_any_element()
    }

    fn practices_page(
        &self,
        songs: Vec<Song>,
        practices: Vec<Practice>,
        chart: Vec<(String, f64)>,
        chart_target: f64,
        selected_song: Option<i64>,
        pending: Option<String>,
        recording: bool,
        wave: Vec<f32>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let count = practices.len();
        div()
            .flex()
            .flex_col()
            .gap_2()
            .flex_grow(1.)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .children(songs.iter().map(|song| {
                        let id = song.id;
                        let selected = selected_song == Some(id);
                        Button::new(("pick-song", id as usize))
                            .label(song.title.clone())
                            .when(selected, |button| button.primary())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.selected_song = Some(id);
                                if let Err(err) = this.load_chart(id) {
                                    this.set_status(format!("{err:#}"));
                                }
                                cx.notify();
                            }))
                    })),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(labeled("日付", Input::new(&self.p_date)))
                    .child(labeled("BPM", Input::new(&self.p_bpm)))
                    .child(labeled("分", Input::new(&self.p_minutes)))
                    .child(labeled("メモ", Input::new(&self.p_note))),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        Button::new("save-practice")
                            .primary()
                            .label(if self.editing_practice.is_some() {
                                "記録を更新"
                            } else {
                                "記録を保存"
                            })
                            .on_click(cx.listener(|this, _, _, cx| this.save_practice(cx))),
                    )
                    .child(
                        Button::new("new-practice")
                            .label("新規")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.editing_practice = None;
                                let today = db::today_utc();
                                this.p_date
                                    .update(cx, |state, cx| state.set_value(today, window, cx));
                                this.p_note
                                    .update(cx, |state, cx| state.set_value("", window, cx));
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(if recording {
                        Button::new("stop-rec")
                            .danger()
                            .label("録音停止")
                            .on_click(cx.listener(|this, _, _, _| {
                                if let Err(err) = this.stop_recording() {
                                    this.set_status(format!("{err:#}"));
                                }
                            }))
                    } else {
                        Button::new("start-rec")
                            .label("録音開始")
                            .on_click(cx.listener(|this, _, window, cx| {
                                if let Err(err) = this.begin_recording(window, cx) {
                                    this.set_status(format!("録音を開始できません: {err:#}"));
                                }
                                cx.notify();
                            }))
                    })
                    .child(
                        div()
                            .text_sm()
                            .child(pending.unwrap_or_else(|| "録音なし".into())),
                    ),
            )
            .child(waveform(wave))
            .child(chart_view(chart, chart_target))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(labeled("曲名で絞り込み", Input::new(&self.filter_song)))
                    .child(labeled("メモで絞り込み", Input::new(&self.filter_note)))
                    .child(
                        Button::new("search")
                            .label("検索")
                            .on_click(cx.listener(|this, _, _, cx| this.search(cx))),
                    ),
            )
            .child(
                div().h(px(360.)).child(
                    uniform_list(
                        "practices",
                        count,
                        cx.processor(move |this, range: Range<usize>, _, cx| {
                            let mut items = Vec::new();
                            for ix in range {
                                let Some(row) = this.practices.get(ix).cloned() else {
                                    continue;
                                };
                                let id = row.id;
                                let selected = this.selected_practice == Some(id);
                                let has_audio = row.recording_filename.is_some();
                                let edit_row = row.clone();
                                items.push(
                                    div()
                                        .id(id as usize)
                                        .px_2()
                                        .py_1()
                                        .when(selected, |el| el.bg(rgb(0xfde68a)))
                                        .flex()
                                        .gap_2()
                                        .items_center()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.selected_practice = Some(id);
                                            cx.notify();
                                        }))
                                        .child(div().w(px(520.)).child(format!(
                                            "{}  {}  {} BPM  {}分  {}",
                                            row.practice_date,
                                            row.song_title,
                                            row.bpm,
                                            row.minutes,
                                            if row.note.is_empty() {
                                                "-"
                                            } else {
                                                row.note.as_str()
                                            }
                                        )))
                                        .child(
                                            Button::new(("edit-practice", id as usize))
                                                .label("編集")
                                                .on_click(cx.listener(
                                                    move |this, _, window, cx| {
                                                        this.editing_practice = Some(id);
                                                        this.selected_practice = Some(id);
                                                        this.selected_song = Some(edit_row.song_id);
                                                        let date = edit_row.practice_date.clone();
                                                        let bpm = edit_row.bpm.to_string();
                                                        let minutes = edit_row.minutes.to_string();
                                                        let note = edit_row.note.clone();
                                                        this.p_date.update(cx, |state, cx| {
                                                            state.set_value(date, window, cx);
                                                        });
                                                        this.p_bpm.update(cx, |state, cx| {
                                                            state.set_value(bpm, window, cx);
                                                        });
                                                        this.p_minutes.update(cx, |state, cx| {
                                                            state.set_value(minutes, window, cx);
                                                        });
                                                        this.p_note.update(cx, |state, cx| {
                                                            state.set_value(note, window, cx);
                                                        });
                                                        if let Err(err) =
                                                            this.load_chart(edit_row.song_id)
                                                        {
                                                            this.set_status(format!("{err:#}"));
                                                        }
                                                        cx.notify();
                                                    },
                                                )),
                                        )
                                        .child(
                                            Button::new(("play", id as usize))
                                                .label("再生")
                                                .disabled(!has_audio)
                                                .on_click(cx.listener(move |this, _, _, _| {
                                                    if let Some(row) = this
                                                        .practices
                                                        .iter()
                                                        .find(|row| row.id == id)
                                                    {
                                                        if let Some(name) = &row.recording_filename
                                                        {
                                                            let path = this.db.recording_path(name);
                                                            if let Err(err) = audio::play_wav(&path)
                                                            {
                                                                this.set_status(format!("{err:#}"));
                                                            }
                                                        }
                                                    }
                                                })),
                                        )
                                        .child(
                                            Button::new(("attach", id as usize))
                                                .label("録音を紐づけ")
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    let Some(filename) =
                                                        this.pending_recording.clone()
                                                    else {
                                                        this.set_status("先に録音してください");
                                                        cx.notify();
                                                        return;
                                                    };
                                                    if let Err(err) =
                                                        this.db.attach_recording(id, &filename)
                                                    {
                                                        this.set_status(format!("{err:#}"));
                                                    } else {
                                                        this.pending_recording = None;
                                                        if let Err(err) = this.reload(cx) {
                                                            this.set_status(format!("{err:#}"));
                                                        } else {
                                                            this.set_status("録音を紐づけました");
                                                        }
                                                    }
                                                    cx.notify();
                                                })),
                                        )
                                        .child(
                                            Button::new(("del-practice", id as usize))
                                                .danger()
                                                .label("削除")
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    if let Err(err) = this.db.delete_practice(id) {
                                                        this.set_status(format!("{err:#}"));
                                                    } else if let Err(err) = this.reload(cx) {
                                                        this.set_status(format!("{err:#}"));
                                                    }
                                                    cx.notify();
                                                })),
                                        ),
                                );
                            }
                            items
                        }),
                    )
                    .h_full(),
                ),
            )
            .into_any_element()
    }
}

fn advice_page(advice: String, running: bool, cx: &mut Context<AppView>) -> gpui::AnyElement {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            Button::new("advice")
                .primary()
                .disabled(running)
                .label(if running {
                    "生成中…"
                } else {
                    "メニュー提案"
                })
                .on_click(cx.listener(|this, _, _, cx| this.request_advice(cx))),
        )
        .child(
            div()
                .text_xs()
                .text_color(rgb(0x78716c))
                .child("LLM_BASE_URL / LLM_API_KEY / LLM_MODEL（未設定時は Ollama の既定）"),
        )
        .child(
            div()
                .h(px(420.))
                .w_full()
                .p_3()
                .bg(rgb(0xffffff))
                .border_1()
                .border_color(rgb(0xe7e5e4))
                .id("advice-body")
                .overflow_y_scroll()
                .child(if advice.is_empty() {
                    "提案はここに順次表示されます。".to_string()
                } else {
                    advice
                }),
        )
        .into_any_element()
}

fn nav_button(
    label: &'static str,
    selected: bool,
    cx: &mut Context<AppView>,
    page: Page,
) -> impl IntoElement {
    Button::new(label)
        .label(label)
        .when(selected, |button| button.primary())
        .on_click(cx.listener(move |this, _, _, cx| {
            this.page = page;
            cx.notify();
        }))
}

fn labeled(label: &'static str, input: impl IntoElement) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .w(px(180.))
        .child(div().text_xs().child(label))
        .child(input)
}

fn chart_view(chart: Vec<(String, f64)>, target: f64) -> gpui::AnyElement {
    if chart.len() < 2 {
        return div()
            .text_sm()
            .child("BPM グラフには 2 件以上の練習が必要です")
            .into_any_element();
    }
    let min = chart
        .iter()
        .map(|(_, bpm)| *bpm)
        .fold(target, f64::min)
        .min(target)
        - 5.0;
    let max = chart
        .iter()
        .map(|(_, bpm)| *bpm)
        .fold(target, f64::max)
        .max(target)
        + 5.0;
    div()
        .h(px(240.))
        .w_full()
        .child(
            div()
                .text_sm()
                .child(format!("BPM 推移（目標 {target:.0}）")),
        )
        .child(
            LineChart::new(chart)
                .x(|point: &(String, f64)| point.0.clone())
                .y(|point: &(String, f64)| point.1)
                .y_domain(min, max)
                .dot()
                .appear(false)
                .name("BPM")
                .accessibility_label("曲ごとの BPM 推移"),
        )
        .into_any_element()
}

fn waveform(wave: Vec<f32>) -> gpui::AnyElement {
    div()
        .h(px(72.))
        .w_full()
        .child(canvas(
            |_, _, _| wave,
            |bounds, wave, window, _| {
                window.paint_quad(fill(bounds, rgb(0x1c1917)));
                if wave.is_empty() {
                    return;
                }
                let mut path = PathBuilder::stroke(px(2.0));
                let n = wave.len().max(2);
                for (index, sample) in wave.iter().enumerate() {
                    let x = bounds.origin.x + bounds.size.width * (index as f32 / (n - 1) as f32);
                    let y = bounds.origin.y + bounds.size.height * (1.0 - sample.clamp(0.0, 1.0));
                    let point = point(x, y);
                    if index == 0 {
                        path.move_to(point);
                    } else {
                        path.line_to(point);
                    }
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, rgb(0xf59e0b));
                }
            },
        ))
        .into_any_element()
}

fn parse_range(text: &gpui::SharedString, min: i64, max: i64, label: &str) -> Result<i64, String> {
    let value: i64 = text
        .trim()
        .parse()
        .map_err(|_| format!("{label} は整数です"))?;
    if (min..=max).contains(&value) {
        Ok(value)
    } else {
        Err(format!("{label} は {min}〜{max} です"))
    }
}

fn valid_date(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && text
            .split('-')
            .all(|part| part.chars().all(|ch| ch.is_ascii_digit()))
}

fn arg_after(flag: &str) -> Option<u64> {
    let args: Vec<String> = std::env::args().collect();
    let index = args.iter().position(|arg| arg == flag)?;
    args.get(index + 1)?.parse().ok()
}

fn main() {
    if std::env::args().any(|arg| arg == "--bench-filter") {
        match db::bench_filter(20) {
            Ok(line) => println!("{line}"),
            Err(err) => {
                eprintln!("{err:#}");
                std::process::exit(1);
            }
        }
        return;
    }
    if let Some(seconds) = arg_after("--bench-record-headless") {
        match audio::record_for(seconds) {
            Ok(line) => println!("{line}"),
            Err(err) => {
                eprintln!("{err:#}");
                std::process::exit(1);
            }
        }
        return;
    }

    let opts = Opts {
        started: Instant::now(),
        bench_startup: std::env::args().any(|arg| arg == "--bench-startup"),
        bench_record_secs: arg_after("--bench-record-ui"),
    };

    gpui_platform::application().run(move |cx: &mut App| {
        gpui_component::init(cx);
        let bounds = Bounds::centered(None, size(px(1100.), px(780.)), cx);
        let bench_record_secs = opts.bench_record_secs;
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |window, cx| {
                let title = cx.new(|cx| InputState::new(window, cx).placeholder("タイトル"));
                let artist = cx.new(|cx| InputState::new(window, cx).placeholder("アーティスト"));
                let target_bpm = cx.new(|cx| InputState::new(window, cx).placeholder("120"));
                target_bpm.update(cx, |state, cx| state.set_value("120", window, cx));
                let p_date = cx.new(|cx| InputState::new(window, cx).placeholder("YYYY-MM-DD"));
                p_date.update(cx, |state, cx| state.set_value(db::today_utc(), window, cx));
                let p_bpm = cx.new(|cx| InputState::new(window, cx).placeholder("100"));
                p_bpm.update(cx, |state, cx| state.set_value("100", window, cx));
                let p_minutes = cx.new(|cx| InputState::new(window, cx).placeholder("30"));
                p_minutes.update(cx, |state, cx| state.set_value("30", window, cx));
                let p_note = cx.new(|cx| InputState::new(window, cx).placeholder("メモ"));
                let filter_song = cx.new(|cx| InputState::new(window, cx).placeholder("曲名"));
                let filter_note = cx.new(|cx| InputState::new(window, cx).placeholder("メモ"));
                let view = cx.new(|_| {
                    AppView::new(
                        Opts {
                            started: opts.started,
                            bench_startup: opts.bench_startup,
                            bench_record_secs,
                        },
                        title,
                        artist,
                        target_bpm,
                        p_date,
                        p_bpm,
                        p_minutes,
                        p_note,
                        filter_song,
                        filter_note,
                    )
                });
                if let Some(seconds) = bench_record_secs {
                    view.update(cx, |this, cx| {
                        if let Err(err) = this.begin_recording(window, cx) {
                            println!("gpui_record_error {err:#}");
                            cx.quit();
                            return;
                        }
                        cx.spawn(async move |this, async_cx| {
                            async_cx
                                .background_executor()
                                .timer(Duration::from_secs(seconds))
                                .await;
                            this.update(async_cx, |view, cx| {
                                let peaks = view.wave.len();
                                view.recorder.take();
                                println!("gpui_record_ui_done seconds={seconds} peaks={peaks}");
                                cx.quit();
                            })
                            .ok();
                        })
                        .detach();
                    });
                }
                view
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
