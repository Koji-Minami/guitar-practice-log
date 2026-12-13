"use client";

import { FormEvent, useCallback, useEffect, useState } from "react";

import { Nav } from "@/components/Nav";
import { api, type Song } from "@/lib/api";

const empty = { title: "", artist: "", target_bpm: 120 };

export default function SongsPage() {
  const [songs, setSongs] = useState<Song[]>([]);
  const [form, setForm] = useState(empty);
  const [editing, setEditing] = useState<Song | null>(null);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async () => {
    try {
      setSongs(await api.listSongs());
    } catch (e) {
      setError(e instanceof Error ? e.message : "読み込みに失敗しました");
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    setError(null);
    try {
      if (editing) {
        await api.updateSong(editing.id, form);
      } else {
        await api.createSong(form);
      }
      setForm(empty);
      setEditing(null);
      await load();
    } catch (err) {
      setError(err instanceof Error ? err.message : "保存に失敗しました");
    }
  };

  return (
    <main className="mx-auto max-w-4xl space-y-6 p-6">
      <Nav />
      <h1 className="text-2xl font-bold">曲の管理</h1>
      {error && <p className="text-sm text-red-600">{error}</p>}
      <form onSubmit={(e) => void submit(e)} className="grid gap-3 rounded-lg border p-4 sm:grid-cols-4">
        <input
          required
          placeholder="タイトル"
          value={form.title}
          onChange={(e) => setForm({ ...form, title: e.target.value })}
          className="rounded border px-2 py-1 dark:border-zinc-700 dark:bg-zinc-900"
        />
        <input
          placeholder="アーティスト"
          value={form.artist}
          onChange={(e) => setForm({ ...form, artist: e.target.value })}
          className="rounded border px-2 py-1 dark:border-zinc-700 dark:bg-zinc-900"
        />
        <input
          type="number"
          required
          min={1}
          max={400}
          value={form.target_bpm}
          onChange={(e) => setForm({ ...form, target_bpm: Number(e.target.value) })}
          className="rounded border px-2 py-1 dark:border-zinc-700 dark:bg-zinc-900"
        />
        <button type="submit" className="rounded bg-amber-600 px-3 py-1.5 text-white">
          {editing ? "更新" : "追加"}
        </button>
      </form>
      <ul className="divide-y rounded-lg border dark:border-zinc-800">
        {songs.map((s) => (
          <li key={s.id} className="flex flex-wrap items-center justify-between gap-2 p-3">
            <div>
              <p className="font-medium">{s.title}</p>
              <p className="text-sm text-zinc-500">
                {s.artist || "—"} / 目標 {s.target_bpm} BPM
              </p>
            </div>
            <div className="flex gap-2">
              <button
                type="button"
                className="text-sm text-amber-700"
                onClick={() => {
                  setEditing(s);
                  setForm({ title: s.title, artist: s.artist, target_bpm: s.target_bpm });
                }}
              >
                編集
              </button>
              <button
                type="button"
                className="text-sm text-red-600"
                onClick={() => void api.deleteSong(s.id).then(load)}
              >
                削除
              </button>
            </div>
          </li>
        ))}
      </ul>
    </main>
  );
}