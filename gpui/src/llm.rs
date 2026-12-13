use anyhow::{Context, Result};
use futures::channel::mpsc::{UnboundedReceiver, unbounded};
use serde_json::json;

pub enum AdviceEvent {
    Text(String),
    Error(String),
    Done,
}

pub fn start_advice(lines: Vec<String>) -> UnboundedReceiver<AdviceEvent> {
    let (tx, rx) = unbounded();
    std::thread::spawn(move || {
        if let Err(err) = stream_into(lines, &tx) {
            let _ = tx.unbounded_send(AdviceEvent::Error(format!("{err:#}")));
        }
        let _ = tx.unbounded_send(AdviceEvent::Done);
    });
    rx
}

fn stream_into(
    lines: Vec<String>,
    tx: &futures::channel::mpsc::UnboundedSender<AdviceEvent>,
) -> Result<()> {
    let base =
        std::env::var("LLM_BASE_URL").unwrap_or_else(|_| "http://127.0.0.1:11434/v1".to_string());
    let key = std::env::var("LLM_API_KEY").unwrap_or_else(|_| "ollama".to_string());
    let model = std::env::var("LLM_MODEL").unwrap_or_else(|_| "llama3.2".to_string());
    let url = format!("{}/chat/completions", base.trim_end_matches('/'));
    let mut prompt =
        String::from("直近のギター練習記録です。次の練習メニューを具体的に提案してください。\n");
    if lines.is_empty() {
        prompt.push_str("（記録はまだありません）\n");
    } else {
        for line in lines {
            prompt.push_str(&line);
            prompt.push('\n');
        }
    }
    prompt.push_str(
        "提案は見出し付きで、ウォームアップ・本番・クールダウンを含め、BPM目標と時間配分を明示してください。日本語で答えてください。",
    );
    let body = json!({
        "model": model,
        "stream": true,
        "messages": [
            {"role": "system", "content": "あなたはギター練習のコーチです。"},
            {"role": "user", "content": prompt}
        ]
    });
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(120))
        .build()?;
    let response = client
        .post(url)
        .bearer_auth(key)
        .json(&body)
        .send()
        .context("LLM への接続に失敗しました")?;
    if !response.status().is_success() {
        let status = response.status();
        let text = response.text().unwrap_or_default();
        anyhow::bail!("LLM HTTP {status}: {text}");
    }
    let reader = std::io::BufReader::new(response);
    for line in std::io::BufRead::lines(reader) {
        let line = line?;
        let Some(payload) = line.strip_prefix("data: ") else {
            continue;
        };
        if payload.trim() == "[DONE]" {
            break;
        }
        let Ok(parsed) = serde_json::from_str::<serde_json::Value>(payload) else {
            continue;
        };
        if let Some(text) = parsed["choices"][0]["delta"]["content"].as_str() {
            if !text.is_empty() {
                let _ = tx.unbounded_send(AdviceEvent::Text(text.to_string()));
            }
        }
    }
    Ok(())
}
