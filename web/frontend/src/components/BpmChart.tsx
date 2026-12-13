"use client";

import {
  CartesianGrid,
  Legend,
  Line,
  LineChart,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from "recharts";

import type { BpmPoint } from "@/lib/api";

type Props = {
  data: BpmPoint[];
  title: string;
};

export function BpmChart({ data, title }: Props) {
  if (!data.length) {
    return <p className="text-sm text-zinc-500">グラフ用のデータがありません。</p>;
  }
  return (
    <div className="h-72 w-full">
      <h3 className="mb-2 text-sm font-medium">{title}</h3>
      <ResponsiveContainer width="100%" height="100%">
        <LineChart data={data}>
          <CartesianGrid strokeDasharray="3 3" />
          <XAxis dataKey="date" tick={{ fontSize: 11 }} />
          <YAxis domain={["auto", "auto"]} />
          <Tooltip />
          <Legend />
          <Line type="monotone" dataKey="bpm" name="実測 BPM" stroke="#d97706" strokeWidth={2} dot />
          <Line
            type="monotone"
            dataKey="target_bpm"
            name="目標 BPM"
            stroke="#71717a"
            strokeDasharray="4 4"
            dot={false}
          />
        </LineChart>
      </ResponsiveContainer>
    </div>
  );
}