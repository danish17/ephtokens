"use client";

import {
  Box,
  Check,
  Copy,
  KeyRound,
  Moon,
  Package,
  ShieldCheck,
  Sun,
  Terminal,
} from "lucide-react";
import { useEffect, useState } from "react";

export function ThemeToggle() {
  const [dark, setDark] = useState(false);

  useEffect(() => {
    setDark(document.documentElement.classList.contains("dark"));
  }, []);

  const toggle = () => {
    const next = !dark;
    document.documentElement.classList.toggle("dark", next);
    try {
      localStorage.setItem("theme", next ? "dark" : "light");
    } catch {
      // ignore storage errors
    }
    setDark(next);
  };

  return (
    <button
      type="button"
      onClick={toggle}
      aria-label="Toggle dark mode"
      className="flex h-9 w-9 cursor-pointer items-center justify-center rounded-lg bg-white/75 text-[#303030] shadow-sm backdrop-blur-sm transition hover:bg-white dark:bg-white/10 dark:text-zinc-200 dark:hover:bg-white/15"
    >
      {dark ? <Sun className="h-4 w-4" /> : <Moon className="h-4 w-4" />}
    </button>
  );
}

const INSTALL_CMDS = {
  curl: {
    label: "curl",
    cmd: "curl -fsSL https://ephtokens.dev/install.sh | sh",
    Icon: Terminal,
  },
  npm: {
    label: "npm",
    cmd: "npm i -g ephtokens && eph setup",
    Icon: Package,
  },
  cargo: {
    label: "cargo",
    cmd: "cargo install ephtokens && eph setup",
    Icon: Box,
  },
} as const;

type InstallKey = keyof typeof INSTALL_CMDS;

export function InstallBar() {
  const [method, setMethod] = useState<InstallKey>("curl");
  const [copied, setCopied] = useState(false);

  const current = INSTALL_CMDS[method];

  const handleCopy = async () => {
    try {
      await navigator.clipboard.writeText(current.cmd);
      setCopied(true);
      setTimeout(() => setCopied(false), 1400);
    } catch {
      setCopied(false);
    }
  };

  return (
    <div className="w-full max-w-xl">
      <div
        className="mb-2.5 inline-flex gap-1.5"
        role="tablist"
        aria-label="Install method"
      >
        {(Object.keys(INSTALL_CMDS) as InstallKey[]).map((key) => {
          const item = INSTALL_CMDS[key];
          const Icon = item.Icon;
          const active = method === key;
          return (
            <button
              key={key}
              type="button"
              role="tab"
              aria-selected={active}
              onClick={() => setMethod(key)}
              className={`inline-flex cursor-pointer items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium transition ${
                active
                  ? "bg-[#0063F3] text-white shadow-sm dark:bg-[#257BFF]"
                  : "bg-white/70 text-[#303030]/80 backdrop-blur-sm hover:bg-white hover:text-[#303030] dark:bg-white/10 dark:text-zinc-300 dark:hover:bg-white/15 dark:hover:text-white"
              }`}
            >
              <Icon className="h-3.5 w-3.5" />
              <span>{item.label}</span>
            </button>
          );
        })}
      </div>

      <div className="flex min-w-0 items-center justify-between gap-2 sm:gap-3 rounded-xl border border-[#303030]/15 bg-white/85 px-3 sm:px-4 py-2.5 sm:py-3 shadow-sm backdrop-blur-md dark:border-white/15 dark:bg-[#090B0E]/85">
        <div className="flex min-w-0 flex-1 items-center gap-2 overflow-x-auto text-xs sm:text-sm">
          <span className="shrink-0 select-none font-medium text-[#0063F3] dark:text-[#60A5FA]">$</span>
          <code className="whitespace-nowrap text-[#303030] dark:text-zinc-100">
            {current.cmd}
          </code>
        </div>
        <button
          type="button"
          onClick={handleCopy}
          aria-label="Copy install command"
          className="inline-flex shrink-0 cursor-pointer items-center gap-1.5 rounded-lg bg-[#0063F3] px-3 py-1.5 text-xs font-medium text-white transition hover:bg-[#1a75ff] dark:bg-[#257BFF] dark:hover:bg-[#3B8BFF]"
        >
          {copied ? (
            <Check className="h-3.5 w-3.5" />
          ) : (
            <Copy className="h-3.5 w-3.5" />
          )}
          <span>{copied ? "Copied" : "Copy"}</span>
        </button>
      </div>
    </div>
  );
}

const QUICKSTART_STEPS = [
  {
    id: "setup",
    label: "1. Save key in Keychain",
    title: "Store real secret once",
    Icon: KeyRound,
    lines: [
      "$ eph setup",
      "◆  Mode: Loopback URL Proxy",
      "◆  Preset: github (https://api.github.com)",
      "◆  API key: ••••••••••••••••••••••••••••",
      "✓  Saved in OS Keychain (never written to disk)",
    ],
  },
  {
    id: "run",
    label: "2. Run with scoped token",
    title: "Agent receives eph_ only",
    Icon: ShieldCheck,
    lines: [
      "$ eph run --grant github:GET:/repos/* --ttl 15m --max-requests 50 -- claude",
      "→  Injected GITHUB_TOKEN=eph_8x9kQ2... (15m TTL, 50 reqs)",
      "→  Proxy listening on http://127.0.0.1:54192/p/github",
      "✓  GET /repos/octocat/Hello-World  200 OK  (1/50)",
      "✕  DELETE /repos/octocat/Hello-World  403 DENY_SCOPE",
    ],
  },
  {
    id: "revoke",
    label: "3. Auto-revoke on exit",
    title: "Zero lingering credentials",
    Icon: Terminal,
    lines: [
      "# Child process exited (code 0)",
      "→  Revoking tok_8f3a1c2b...",
      "✓  Token revoked. Subsequent calls return 403 DENY_REVOKED.",
      "$ eph logs --limit 2",
      "18:02:11  ALLOW       github  GET     /repos/octocat/Hello-World  200",
    ],
  },
] as const;

export function QuickstartMock() {
  const [stepIdx, setStepIdx] = useState(0);
  const [visibleLines, setVisibleLines] = useState(1);

  const step = QUICKSTART_STEPS[stepIdx];

  useEffect(() => {
    setVisibleLines(1);
    const lineTimer = window.setInterval(() => {
      setVisibleLines((prev) =>
        prev >= step.lines.length ? prev : prev + 1
      );
    }, 320);

    return () => {
      window.clearInterval(lineTimer);
    };
  }, [stepIdx, step.lines.length]);

  return (
    <div className="mt-10 sm:mt-12 grid gap-4 sm:gap-5 rounded-2xl border border-[#303030]/10 bg-[#F8FAFC] p-3.5 sm:p-5 dark:border-white/10 dark:bg-[#11151B] lg:grid-cols-[0.85fr_1.15fr]">
      <div className="flex min-w-0 flex-col justify-center gap-2">
        {QUICKSTART_STEPS.map((item, idx) => {
          const Icon = item.Icon;
          const active = idx === stepIdx;
          return (
            <button
              key={item.id}
              type="button"
              onClick={() => setStepIdx(idx)}
              className={`flex cursor-pointer items-center gap-3 rounded-xl px-4 py-3.5 text-left transition ${
                active
                  ? "bg-white text-[#303030] shadow-xs dark:bg-[#3B8BFF]/15 dark:text-white"
                  : "bg-transparent text-[#303030]/75 hover:bg-white/70 hover:text-[#303030] dark:bg-[#161B23]/70 dark:text-zinc-400 dark:hover:bg-[#1C222C] dark:hover:text-zinc-200"
              }`}
            >
              <div
                className={`flex h-8 w-8 shrink-0 items-center justify-center rounded-lg ${
                  active
                    ? "bg-[#0063F3] text-white dark:bg-[#257BFF]"
                    : "bg-[#303030]/5 text-[#303030]/70 dark:bg-white/5 dark:text-zinc-400"
                }`}
              >
                <Icon className="h-4 w-4" />
              </div>
              <div>
                <div className="text-sm font-medium">{item.label}</div>
                <div className="text-xs text-[#303030]/60 dark:text-zinc-400">
                  {item.title}
                </div>
              </div>
            </button>
          );
        })}
      </div>

      <div className="min-w-0 overflow-hidden rounded-xl border border-[#303030]/10 bg-white dark:border-white/10 dark:bg-[#090B0E]">
        <div className="flex items-center justify-between border-b border-[#303030]/10 bg-[#F8FAFC] px-4 py-2.5 dark:border-white/10 dark:bg-white/[0.03]">
          <div className="flex gap-1.5">
            <span className="h-2.5 w-2.5 rounded-full bg-[#303030]/15 dark:bg-white/15" />
            <span className="h-2.5 w-2.5 rounded-full bg-[#303030]/15 dark:bg-white/15" />
            <span className="h-2.5 w-2.5 rounded-full bg-[#303030]/15 dark:bg-white/15" />
          </div>
          <span className="text-xs font-medium text-[#303030]/60 dark:text-zinc-400">
            {step.title}
          </span>
        </div>

        <pre className="min-h-[195px] overflow-x-auto p-5 text-xs leading-7 text-[#303030] dark:text-zinc-200">
          <code>
            {step.lines.slice(0, visibleLines).map((line, i) => {
              const cls = line.startsWith("✓")
                ? "text-emerald-600 dark:text-emerald-400"
                : line.startsWith("✕")
                  ? "text-red-600 dark:text-red-400"
                  : line.startsWith("$")
                    ? "text-[#0063F3] dark:text-[#60A5FA]"
                    : line.startsWith("#")
                      ? "text-[#303030]/50 dark:text-zinc-500"
                      : "text-[#303030]/85 dark:text-zinc-300";
              return (
                <div key={i} className={cls}>
                  {line}
                </div>
              );
            })}
          </code>
        </pre>
      </div>
    </div>
  );
}
