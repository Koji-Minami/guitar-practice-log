"use client";

import { useEffect, useState } from "react";

import { AdvicePanel } from "@/components/AdvicePanel";
import { Nav } from "@/components/Nav";
import { api, type PracticeRecord, type Song } from "@/lib/api";

export default function Home() {
  const [songs, setSongs] = useState<Song[]>([]);
  const [recent, setRecent] = useState<PracticeRecord[]>([]);

  useEffect(() => {
    void Promise.all([api.listSongs(), api.listPractices({})]).then(([s, p]) => {
      setSongs(s);
      setRecent(p.slice(0, 8));
    });
  }, []);

  return (
    <main className="mx-auto max-w-4xl space-y-6 p-6">
      <Nav />
      <header>
        <h1 className="text-3xl font-bold">ギター練習ログ</h1>
        <p className="mt-1 text-zinc-600 dark:text-zinc-400">
          曲・BPM・練習時間を記録し、録音と LLM メニュー提案で次の一歩を決めましょう。
        </p>
      </header>
      <section className="grid gap-4 sm:grid-cols-2">
        <div className="rounded-lg border p-4 dark:border-zinc-800">
          <p className="text-sm text-zinc-500">登録曲数</p>
          <p className="text-3xl font-semibold">{songs.length}</p>
        </div>
        <div className="rounded-lg border p-4 dark:border-zinc-800">
          <p className="text-sm text-zinc-500">直近の練習</p>
          <p className="text-3xl font-semibold">{recent.length}</p>
        </div>
      </section>
      <section className="rounded-lg border p-4 dark:border-zinc-800">
        <h2 className="mb-2 font-semibold">最近の練習</h2>
        <ul className="space-y-1 text-sm">
          {recent.map((r) => (
            <li key={r.id}>
              {r.practice_date} · {r.song_title} · {r.bpm} BPM · {r.minutes} 分
            </li>
          ))}
          {!recent.length && <li className="text-zinc-500">まだ記録がありません。</li>}
        </ul>
      </section>
      <AdvicePanel />
    </main>
  );
}