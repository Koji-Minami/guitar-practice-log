"use client";

import { useState } from "react";

import { streamAdvice } from "@/lib/api";

export function AdvicePanel() {
  const [text, setText] = useState("");
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const run = () => {
    setText("");
    setError(null);
    setLoading(true);
    streamAdvice(
      (chunk) => setText((t) => t + chunk),
      (msg) => setError(msg),
      () => setLoading(false),
    );
  };

  return (
    <section className="rounded-lg border border-zinc-200 p-4 dark:border-zinc-800">
      <div className="mb-2 flex items-center justify-between gap-2">
        <h2 className="text-lg font-semibold">LLM 練習アドバイス</h2>
        <button
          type="button"
          onClick={run}
          disabled={loading}
          className="rounded bg-zinc-900 px-3 py-1.5 text-sm text-white disabled:opacity-50 dark:bg-zinc-100 dark:text-zinc-900"
        >
          {loading ? "生成中…" : "メニュー提案"}
        </button>
      </div>
      <p className="mb-2 text-xs text-zinc-500">
        LLM_BASE_URL / LLM_API_KEY / LLM_MODEL をバックエンドの環境変数で設定してください（Ollama 互換）。
      </p>
      {error && <p className="mb-2 text-sm text-red-600 whitespace-pre-wrap">{error}</p>}
      <pre className="max-h-64 overflow-auto whitespace-pre-wrap rounded bg-zinc-50 p-3 text-sm dark:bg-zinc-900">
        {text || "提案はここにストリーミング表示されます。"}
      </pre>
    </section>
  );
}