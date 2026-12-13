const API_BASE =
  process.env.NEXT_PUBLIC_API_URL?.replace(/\/$/, "") ?? "http://127.0.0.1:8000/api";

export type Song = {
  id: number;
  title: string;
  artist: string;
  target_bpm: number;
};

export type PracticeRecord = {
  id: number;
  practice_date: string;
  song_id: number;
  bpm: number;
  minutes: number;
  note: string;
  recording_filename?: string | null;
  song_title?: string | null;
  song_artist?: string | null;
};

export type BpmPoint = {
  date: string;
  bpm: number;
  target_bpm: number;
};

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  const res = await fetch(`${API_BASE}${path}`, {
    ...init,
    headers: {
      "Content-Type": "application/json",
      ...(init?.headers ?? {}),
    },
  });
  if (!res.ok) {
    const text = await res.text();
    throw new Error(text || res.statusText);
  }
  if (res.status === 204) {
    return undefined as T;
  }
  return res.json() as Promise<T>;
}

export const api = {
  listSongs: () => request<Song[]>("/songs"),
  createSong: (body: Omit<Song, "id">) =>
    request<Song>("/songs", { method: "POST", body: JSON.stringify(body) }),
  updateSong: (id: number, body: Partial<Omit<Song, "id">>) =>
    request<Song>(`/songs/${id}`, { method: "PATCH", body: JSON.stringify(body) }),
  deleteSong: (id: number) => request<void>(`/songs/${id}`, { method: "DELETE" }),

  listPractices: (params?: { song_name?: string; note?: string; song_id?: number }) => {
    const q = new URLSearchParams();
    if (params?.song_name) q.set("song_name", params.song_name);
    if (params?.note) q.set("note", params.note);
    if (params?.song_id) q.set("song_id", String(params.song_id));
    const qs = q.toString();
    return request<PracticeRecord[]>(`/practices${qs ? `?${qs}` : ""}`);
  },
  createPractice: (body: Omit<PracticeRecord, "id" | "song_title" | "song_artist" | "recording_filename">) =>
    request<PracticeRecord>("/practices", { method: "POST", body: JSON.stringify(body) }),
  updatePractice: (id: number, body: Partial<PracticeRecord>) =>
    request<PracticeRecord>(`/practices/${id}`, { method: "PATCH", body: JSON.stringify(body) }),
  deletePractice: (id: number) => request<void>(`/practices/${id}`, { method: "DELETE" }),
  bpmSeries: (songId: number) => request<BpmPoint[]>(`/practices/song/${songId}/bpm-series`),

  uploadRecording: async (practiceId: number, blob: Blob) => {
    const form = new FormData();
    form.append("file", blob, "recording.wav");
    const res = await fetch(`${API_BASE}/recordings/${practiceId}`, {
      method: "POST",
      body: form,
    });
    if (!res.ok) throw new Error(await res.text());
    return res.json() as Promise<{ recording_filename: string }>;
  },
  recordingUrl: (practiceId: number) => `${API_BASE}/recordings/${practiceId}`,
};

export function streamAdvice(
  onChunk: (text: string) => void,
  onError: (msg: string) => void,
  onDone: () => void,
  limit = 20,
): AbortController {
  const controller = new AbortController();
  const base = API_BASE.replace(/\/api$/, "");
  fetch(`${base}/api/advice/stream`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ limit }),
    signal: controller.signal,
  })
    .then(async (res) => {
      if (!res.ok || !res.body) {
        onError(await res.text());
        onDone();
        return;
      }
      const reader = res.body.getReader();
      const decoder = new TextDecoder();
      let buffer = "";
      while (true) {
        const { done, value } = await reader.read();
        if (done) break;
        buffer += decoder.decode(value, { stream: true });
        const parts = buffer.split("\n\n");
        buffer = parts.pop() ?? "";
        for (const part of parts) {
          const line = part.trim();
          if (!line.startsWith("data: ")) continue;
          const payload = line.slice(6);
          if (payload === "[DONE]") {
            onDone();
            return;
          }
          try {
            const json = JSON.parse(payload) as { text?: string; error?: string };
            if (json.error) onError(json.error);
            if (json.text) onChunk(json.text);
          } catch {
            /* ignore malformed chunk */
          }
        }
      }
      onDone();
    })
    .catch((err: Error) => {
      if (err.name !== "AbortError") onError(err.message);
      onDone();
    });
  return controller;
}