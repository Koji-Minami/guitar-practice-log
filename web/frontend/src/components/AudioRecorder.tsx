"use client";

import { useCallback, useEffect, useRef, useState } from "react";

import { encodeWav } from "@/lib/wav";

type Props = {
  disabled?: boolean;
  onRecorded: (blob: Blob) => void;
};

export function AudioRecorder({ disabled, onRecorded }: Props) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const rafRef = useRef<number>(0);
  const chunksRef = useRef<Float32Array[]>([]);
  const ctxRef = useRef<AudioContext | null>(null);
  const analyserRef = useRef<AnalyserNode | null>(null);
  const streamRef = useRef<MediaStream | null>(null);
  const [recording, setRecording] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const drawWaveform = useCallback(() => {
    const canvas = canvasRef.current;
    const analyser = analyserRef.current;
    if (!canvas || !analyser) return;
    const g = canvas.getContext("2d");
    if (!g) return;
    const { width, height } = canvas;
    const data = new Uint8Array(analyser.fftSize);
    analyser.getByteTimeDomainData(data);
    g.fillStyle = "#18181b";
    g.fillRect(0, 0, width, height);
    g.lineWidth = 2;
    g.strokeStyle = "#f59e0b";
    g.beginPath();
    const slice = width / data.length;
    let x = 0;
    for (let i = 0; i < data.length; i++) {
      const v = data[i] / 128.0;
      const y = (v * height) / 2;
      if (i === 0) g.moveTo(x, y);
      else g.lineTo(x, y);
      x += slice;
    }
    g.lineTo(width, height / 2);
    g.stroke();
    rafRef.current = requestAnimationFrame(drawWaveform);
  }, []);

  const stopInternal = useCallback(async () => {
    cancelAnimationFrame(rafRef.current);
    const ctx = ctxRef.current;
    if (!ctx) return;
    const sampleRate = ctx.sampleRate;
    streamRef.current?.getTracks().forEach((t) => t.stop());
    streamRef.current = null;
    await ctx.close();
    ctxRef.current = null;
    analyserRef.current = null;

    const parts = chunksRef.current;
    chunksRef.current = [];
    if (!parts.length) return;
    const length = parts.reduce((n, p) => n + p.length, 0);
    const merged = new Float32Array(length);
    let offset = 0;
    for (const p of parts) {
      merged.set(p, offset);
      offset += p.length;
    }
    onRecorded(encodeWav(merged, sampleRate));
  }, [onRecorded]);

  const start = async () => {
    setError(null);
    try {
      const stream = await navigator.mediaDevices.getUserMedia({ audio: true });
      streamRef.current = stream;
      const ctx = new AudioContext();
      const source = ctx.createMediaStreamSource(stream);
      const analyser = ctx.createAnalyser();
      analyser.fftSize = 2048;
      source.connect(analyser);

      const processor = ctx.createScriptProcessor(4096, 1, 1);
      processor.onaudioprocess = (e) => {
        const input = e.inputBuffer.getChannelData(0);
        chunksRef.current.push(new Float32Array(input));
      };
      analyser.connect(processor);
      processor.connect(ctx.destination);

      ctxRef.current = ctx;
      analyserRef.current = analyser;
      setRecording(true);
      drawWaveform();
    } catch (e) {
      setError(e instanceof Error ? e.message : "マイクへのアクセスに失敗しました");
    }
  };

  const stop = async () => {
    setRecording(false);
    await stopInternal();
  };

  useEffect(() => {
    return () => {
      cancelAnimationFrame(rafRef.current);
      void ctxRef.current?.close();
    };
  }, []);

  return (
    <div className="space-y-2 rounded-lg border border-zinc-200 p-3 dark:border-zinc-800">
      <canvas ref={canvasRef} width={640} height={80} className="h-20 w-full rounded bg-zinc-900" />
      <div className="flex gap-2">
        {!recording ? (
          <button
            type="button"
            disabled={disabled}
            onClick={() => void start()}
            className="rounded bg-amber-600 px-3 py-1.5 text-sm text-white disabled:opacity-50"
          >
            録音開始
          </button>
        ) : (
          <button
            type="button"
            onClick={() => void stop()}
            className="rounded bg-red-600 px-3 py-1.5 text-sm text-white"
          >
            録音停止
          </button>
        )}
      </div>
      {error && <p className="text-sm text-red-600">{error}</p>}
    </div>
  );
}