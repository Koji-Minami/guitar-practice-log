import Link from "next/link";

const links = [
  { href: "/", label: "ダッシュボード" },
  { href: "/songs", label: "曲" },
  { href: "/practices", label: "練習記録" },
];

export function Nav() {
  return (
    <nav className="flex flex-wrap gap-3 border-b border-zinc-200 pb-4 dark:border-zinc-800">
      <span className="mr-4 font-semibold text-amber-600">Guitar Practice Log</span>
      {links.map((l) => (
        <Link
          key={l.href}
          href={l.href}
          className="text-sm text-zinc-600 hover:text-zinc-900 dark:text-zinc-400 dark:hover:text-zinc-100"
        >
          {l.label}
        </Link>
      ))}
    </nav>
  );
}