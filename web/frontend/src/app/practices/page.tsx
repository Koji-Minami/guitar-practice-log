"use client";

import { FormEvent, useCallback, useEffect, useState } from "react";

import { AudioRecorder } from "@/components/AudioRecorder";
import { BpmChart } from "@/components/BpmChart";
import { Nav } from "@/components/Nav";
import { api, type BpmPoint, type PracticeRecord, type Song } from "@/lib/api";

const today = () => new Date().toISOString().slice(0, 10);

export default function PracticesPage() {
  const [songs, setSongs] = useState<Song[]>([]);
  const [rows, setRows] = useState<PracticeRecord[]>([]);
  const [chart, setChart] = useState<BpmPoint[]>([]);
  const [filters, setFilters] = useState({ song_name: "", note: "" });
  const [form, setForm] = useState({
    practice_date: today(),
    song_id: 0,
    bpm: 100,
    minutes: 30,
    note: "",
  });
  const [pendingBlob, setPendingBlob] = useState<Blob | null>(null);
  const [selectedPracticeId, setSelectedPracticeId] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);

  const loadSongs = useCallback(async () => {
    const list = await api.listSongs();
    setSongs(list);
    if (list.length && !form.song_id) setForm((f) => ({ ...f, song_id: list[0].id }));
  }, [form.song_id]);

  const loadPractices = useCallback(async () => {
    const list = await api.listPractices({
      song_name: filters.song_name || undefined,
      note: filters.note || undefined,
    });
    setRows(list);
  }, [filters]);

  const loadChart = useCallback(
    async (songId: number) => {
      if (!songId) return setChart([]);
      setChart(await api.bpmSeries(songId));
    },
    [],
  );

  useEffect(() => {
    void loadSongs().catch((e) => setError(String(e)));
  }, [loadSongs]);

  useEffect(() => {
    void loadPractices().catch((e) => setError(String(e)));
  }, [loadPractices]);

  useEffect(() => {
    if (form.song_id) void loadChart(form.song_id);
  }, [form.song_id, loadChart]);

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    setError(null);
    try {
      const created = await api.createPractice({
        practice_date: form.practice_date,
        song_id: form.song_id,
        bpm: form.bpm,
        minutes: form.minutes,
        note: form.note,
      });
      if (pendingBlob) {
        await api.uploadRecording(created.id, pendingBlob);
        setPendingBlob(null);
      }
      await loadPractices();
      await loadChart(form.song_id);
    } catch (err) {
      setError(err instanceof Error ? err.message : "保存に失敗しました");
    }
  };

  const attachRecording = async (practiceId: number, blob: Blob) => {
    setError(null);
    try {
      await api.uploadRecording(practiceId, blob);
      await loadPractices();
    } catch (err) {
      setError(err instanceof Error ? err.message : "アップロードに失敗しました");
    }
  };

  return (
    <main className="mx-auto max-w-5xl space-y-6 p-6">
      <Nav />
      <h1 className="text-2xl font-bold">練習記録</h1>
      {error && <p className="text-sm text-red-600">{error}</p>}

      <form onSubmit={(e) => void submit(e)} className="grid gap-3 rounded-lg border p-4 md:grid-cols-3">
        <input
          type="date"
          value={form.practice_date}
          onChange={(e) => setForm({ ...form, practice_date: e.target.value })}
          className="rounded border px-2 py-1 dark:border-zinc-700 dark:bg-zinc-900"
        />
        <select
          value={form.song_id}
          onChange={(e) => setForm({ ...form, song_id: Number(e.target.value) })}
          className="rounded border px-2 py-1 dark:border-zinc-700 dark:bg-zinc-900"
        >
          {songs.map((s) => (
            <option key={s.id} value={s.id}>
              {s.title}
            </option>
          ))}
        </select>
        <input
          type="number"
          value={form.bpm}
          onChange={(e) => setForm({ ...form, bpm: Number(e.target.value) })}
          className="rounded border px-2 py-1 dark:border-zinc-700 dark:bg-zinc-900"
          placeholder="BPM"
        />
        <input
          type="number"
          value={form.minutes}
          onChange={(e) => setForm({ ...form, minutes: Number(e.target.value) })}
          className="rounded border px-2 py-1 dark:border-zinc-700 dark:bg-zinc-900"
          placeholder="分"
        />
        <input
          value={form.note}
          onChange={(e) => setForm({ ...form, note: e.target.value })}
          className="rounded border px-2 py-1 md:col-span-2 dark:border-zinc-700 dark:bg-zinc-900"
          placeholder="メモ"
        />
        <button type="submit" className="rounded bg-amber-600 px-3 py-1.5 text-white">
          記録を追加
        </button>
      </form>

      <div>
        <p className="mb-2 text-sm font-medium">新規記録用の録音（保存時にアップロード）</p>
        <AudioRecorder disabled={false} onRecorded={setPendingBlob} />
        {pendingBlob && <p className="mt-1 text-xs text-green-700">録音済み — 追加ボタンで紐づけます</p>}
      </div>

      <BpmChart
        data={chart}
        title={songs.find((s) => s.id === form.song_id)?.title ?? "BPM 推移"}
      />

      <div className="flex flex-wrap gap-2">
        <input
          placeholder="曲名で絞り込み"
          value={filters.song_name}
          onChange={(e) => setFilters({ ...filters, song_name: e.target.value })}
          className="rounded border px-2 py-1 dark:border-zinc-700 dark:bg-zinc-900"
        />
        <input
          placeholder="メモで絞り込み"
          value={filters.note}
          onChange={(e) => setFilters({ ...filters, note: e.target.value })}
          className="rounded border px-2 py-1 dark:border-zinc-700 dark:bg-zinc-900"
        />
        <button
          type="button"
          onClick={() => void loadPractices()}
          className="rounded border px-3 py-1 text-sm dark:border-zinc-700"
        >
          検索
        </button>
      </div>

      <ul className="divide-y rounded-lg border dark:border-zinc-800">
        {rows.map((r) => (
          <li key={r.id} className="space-y-2 p-3">
            <div className="flex flex-wrap items-start justify-between gap-2">
              <div>
                <p className="font-medium">
                  {r.practice_date} — {r.song_title}
                </p>
                <p className="text-sm text-zinc-500">
                  {r.bpm} BPM / {r.minutes} 分 / {r.note || "メモなし"}
                </p>
              </div>
              <button
                type="button"
                className="text-sm text-red-600"
                onClick={() => void api.deletePractice(r.id).then(loadPractices)}
              >
                削除
              </button>
            </div>
            {r.recording_filename ? (
              <audio controls src={api.recordingUrl(r.id)} className="w-full max-w-md" />
            ) : (
              <div>
                <button
                  type="button"
                  className="text-sm text-amber-700"
                  onClick={() => setSelectedPracticeId(selectedPracticeId === r.id ? null : r.id)}
                >
                  {selectedPracticeId === r.id ? "録音 UI を閉じる" : "録音を紐づけ"}
                </button>
                {selectedPracticeId === r.id && (
                  <div className="mt-2">
                    <AudioRecorder
                      onRecorded={(blob) => void attachRecording(r.id, blob)}
                    />
                  </div>
                )}
              </div>
            )}
          </li>
        ))}
      </ul>
    </main>
  );
}