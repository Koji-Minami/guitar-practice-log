use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result, bail};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream};

pub struct RecBuf {
    pub peaks: Vec<f32>,
    pub pcm: Vec<f32>,
    peak_chunk: usize,
    pending: Vec<f32>,
}

impl RecBuf {
    fn new(sample_rate: u32) -> Self {
        Self {
            peaks: Vec::new(),
            pcm: Vec::new(),
            peak_chunk: (sample_rate / 40).max(1) as usize,
            pending: Vec::new(),
        }
    }

    fn push_mono(&mut self, sample: f32) {
        self.pcm.push(sample);
        self.pending.push(sample.abs());
        if self.pending.len() >= self.peak_chunk {
            let peak = self.pending.iter().copied().fold(0.0, f32::max);
            self.pending.clear();
            self.peaks.push(peak);
            if self.peaks.len() > 240 {
                let extra = self.peaks.len() - 240;
                self.peaks.drain(0..extra);
            }
        }
    }
}

pub struct Recorder {
    stream: Stream,
    buf: Arc<Mutex<RecBuf>>,
    sample_rate: u32,
}

impl Recorder {
    pub fn start() -> Result<Self> {
        let host = cpal::default_host();
        let device = host
            .default_input_device()
            .context("入力デバイスがありません。マイクの接続と権限を確認してください")?;
        let supported = device.default_input_config()?;
        let sample_rate = supported.sample_rate().0;
        let channels = supported.channels() as usize;
        let buf = Arc::new(Mutex::new(RecBuf::new(sample_rate)));
        let err_fn = |err| eprintln!("cpal error: {err}");
        let stream = match supported.sample_format() {
            SampleFormat::F32 => {
                let buf = buf.clone();
                device.build_input_stream(
                    &supported.into(),
                    move |data: &[f32], _| push_interleaved(&buf, data, channels),
                    err_fn,
                    None,
                )?
            }
            SampleFormat::I16 => {
                let buf = buf.clone();
                device.build_input_stream(
                    &supported.into(),
                    move |data: &[i16], _| {
                        let samples: Vec<f32> =
                            data.iter().map(|s| *s as f32 / i16::MAX as f32).collect();
                        push_interleaved(&buf, &samples, channels);
                    },
                    err_fn,
                    None,
                )?
            }
            SampleFormat::U16 => {
                let buf = buf.clone();
                device.build_input_stream(
                    &supported.into(),
                    move |data: &[u16], _| {
                        let samples: Vec<f32> = data
                            .iter()
                            .map(|s| (*s as f32 / u16::MAX as f32) * 2.0 - 1.0)
                            .collect();
                        push_interleaved(&buf, &samples, channels);
                    },
                    err_fn,
                    None,
                )?
            }
            other => bail!("未対応のサンプル形式です: {other:?}"),
        };
        stream.play()?;
        Ok(Self {
            stream,
            buf,
            sample_rate,
        })
    }

    pub fn peaks(&self) -> Vec<f32> {
        self.buf
            .lock()
            .map(|buf| buf.peaks.clone())
            .unwrap_or_default()
    }

    pub fn stop_and_write(self, path: &Path) -> Result<()> {
        drop(self.stream);
        let pcm = self
            .buf
            .lock()
            .map(|buf| buf.pcm.clone())
            .unwrap_or_default();
        if pcm.is_empty() {
            bail!("録音データが空です");
        }
        write_wav(path, self.sample_rate, &pcm)
    }
}

fn push_interleaved(buf: &Mutex<RecBuf>, data: &[f32], channels: usize) {
    let channels = channels.max(1);
    let Ok(mut buf) = buf.lock() else {
        return;
    };
    for frame in data.chunks(channels) {
        let avg = frame.iter().sum::<f32>() / channels as f32;
        buf.push_mono(avg);
    }
}

fn write_wav(path: &Path, sample_rate: u32, pcm: &[f32]) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec)?;
    for sample in pcm {
        let clipped = sample.clamp(-1.0, 1.0);
        let value = (clipped * i16::MAX as f32) as i16;
        writer.write_sample(value)?;
    }
    writer.finalize()?;
    Ok(())
}

pub fn play_wav(path: &Path) -> Result<()> {
    let path = path.to_path_buf();
    if !path.exists() {
        bail!("録音ファイルがありません: {}", path.display());
    }
    std::thread::spawn(move || {
        if let Err(err) = play_blocking(&path) {
            eprintln!("playback failed: {err:#}");
        }
    });
    Ok(())
}

fn play_blocking(path: &Path) -> Result<()> {
    let (stream, handle) = rodio::OutputStream::try_default()?;
    let sink = rodio::Sink::try_new(&handle)?;
    let file = File::open(path)?;
    let source = rodio::Decoder::new(BufReader::new(file))?;
    sink.append(source);
    sink.sleep_until_end();
    drop(stream);
    Ok(())
}

pub fn record_for(seconds: u64) -> Result<String> {
    let recorder = Recorder::start()?;
    let started = std::time::Instant::now();
    while started.elapsed().as_secs() < seconds {
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    let peaks = recorder.peaks().len();
    let path = std::env::temp_dir().join(format!("gpl-bench-{}.wav", uuid::Uuid::new_v4()));
    recorder.stop_and_write(&path)?;
    let bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    let _ = std::fs::remove_file(&path);
    Ok(format!(
        "gpui_record_done seconds={seconds} peaks={peaks} wav_bytes={bytes}"
    ))
}
