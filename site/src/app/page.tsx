import {
  ArrowLeftRight,
  KeyRound,
  ShieldCheck,
  TimerOff,
} from "lucide-react";
import Link from "next/link";
import { EphtokensLogo } from "@/components/EphtokensLogo";
import {
  InstallBar,
  QuickstartMock,
  ThemeToggle,
} from "@/components/LandingInteractive";
import { ShaderBackground } from "@/components/ShaderBackground";

const ALESIA_HEADER_URL =
  "https://getalesia.com?utm_source=ephtokens&utm_medium=header&utm_campaign=oss";
const ALESIA_FOOTER_URL =
  "https://getalesia.com?utm_source=ephtokens&utm_medium=footer&utm_campaign=oss";

const ALESIA_FAQ_URL =
  "https://getalesia.com?utm_source=ephtokens&utm_medium=faq&utm_campaign=oss";

const FAQS = [
  {
    q: "How does ephtokens protect API keys from AI agents and MCP servers?",
    a: "Instead of putting raw keys in .env or mcp.json, ephtokens stores real keys in your OS Keychain and gives child processes short-lived, scoped eph_ tokens enforced by a local 127.0.0.1 proxy. Tokens auto-revoke when the process exits.",
  },
  {
    q: "Where are my real API keys stored?",
    a: "Real secrets live exclusively in your OS Keychain (macOS Keychain, Linux Secret Service, or Windows Credential Manager). SQLite only stores SHA-256 hashes of active eph_ tokens and request audit logs.",
  },
  {
    q: "Does ephtokens require installing a root CA certificate?",
    a: "No in default loopback mode, which injects *_BASE_URL env vars. If you need transparent interception for tools with hardcoded URLs like gh or curl, https-proxy mode generates a local CA automatically.",
  },
  {
    q: "How does ephtokens relate to Alesia?",
    a: "ephtokens is a standalone Apache-2.0 open-source CLI and Rust crate, and serves as the local ephemeral credential layer for Alesia (https://getalesia.com), which adds system-wide AI firewall and macOS Network Extension enforcement.",
  },
] as const;

const JSON_LD = {
  "@context": "https://schema.org",
  "@graph": [
    {
      "@type": "SoftwareApplication",
      name: "ephtokens",
      alternateName: "eph",
      url: "https://ephtokens.dev",
      applicationCategory: "DeveloperApplication",
      operatingSystem: "macOS, Linux, Windows",
      license: "https://www.apache.org/licenses/LICENSE-2.0",
      description:
        "Zero-leak API access for AI agents and MCP servers. Stores real secrets in your OS Keychain and issues short-lived, scoped eph_ tokens enforced by a local loopback proxy.",
      offers: {
        "@type": "Offer",
        price: "0",
        priceCurrency: "USD",
      },
      author: {
        "@type": "Person",
        name: "Danish Shakeel",
        url: "https://iamdani.sh",
      },
      publisher: {
        "@type": "Organization",
        name: "Alesia",
        url: "https://getalesia.com",
      },
      isPartOf: {
        "@type": "SoftwareApplication",
        name: "Alesia",
        url: "https://getalesia.com",
      },
      codeRepository: "https://github.com/danish17/ephtokens",
    },
    {
      "@type": "FAQPage",
      mainEntity: FAQS.map((item) => ({
        "@type": "Question",
        name: item.q,
        acceptedAnswer: {
          "@type": "Answer",
          text: item.a,
        },
      })),
    },
  ],
};

function GitHubIcon({ className = "h-4 w-4" }: { className?: string }) {
  return (
    <svg viewBox="0 0 24 24" fill="currentColor" className={className} aria-hidden="true">
      <path d="M12 .297c-6.63 0-12 5.373-12 12 0 5.303 3.438 9.8 8.205 11.385.6.113.82-.258.82-.577 0-.285-.01-1.04-.015-2.04-3.338.724-4.042-1.61-4.042-1.61C4.422 18.07 3.633 17.7 3.633 17.7c-1.087-.744.084-.729.084-.729 1.205.084 1.838 1.236 1.838 1.236 1.07 1.835 2.809 1.305 3.495.998.108-.776.417-1.305.76-1.605-2.665-.3-5.466-1.332-5.466-5.93 0-1.31.465-2.38 1.235-3.22-.135-.303-.54-1.523.105-3.176 0 0 1.005-.322 3.3 1.23.96-.267 1.98-.399 3-.405 1.02.006 2.04.138 3 .405 2.28-1.552 3.285-1.23 3.285-1.23.645 1.653.24 2.873.12 3.176.765.84 1.23 1.91 1.23 3.22 0 4.61-2.805 5.625-5.475 5.92.42.36.81 1.096.81 2.22 0 1.606-.015 2.896-.015 3.286 0 .315.21.69.825.57C20.565 22.092 24 17.592 24 12.297c0-6.627-5.373-12-12-12" />
    </svg>
  );
}

function OpenAIIcon({ className = "h-4 w-4" }: { className?: string }) {
  return (
    <svg viewBox="0 0 24 24" fill="currentColor" className={className} aria-hidden="true">
      <path d="M22.282 9.821a5.985 5.985 0 0 0-.516-4.91 6.046 6.046 0 0 0-6.51-2.9A6.065 6.065 0 0 0 4.981 4.18a5.985 5.985 0 0 0-3.998 2.9 6.046 6.046 0 0 0 .743 7.097 5.98 5.98 0 0 0 .51 4.911 6.051 6.051 0 0 0 6.515 2.9A5.985 5.985 0 0 0 13.26 24a6.056 6.056 0 0 0 5.772-4.206 5.99 5.99 0 0 0 3.997-2.9 6.056 6.056 0 0 0-.747-7.073zM13.26 22.43a4.476 4.476 0 0 1-2.876-1.04l.141-.081 4.779-2.758a.795.795 0 0 0 .392-.681v-6.737l2.02 1.168a.071.071 0 0 1 .038.052v5.583a4.504 4.504 0 0 1-4.494 4.494zM3.6 18.304a4.47 4.47 0 0 1-.535-3.014l.142.085 4.783 2.759a.771.771 0 0 0 .78 0l5.843-3.369v2.332a.08.08 0 0 1-.033.062L9.74 19.95a4.5 4.5 0 0 1-6.14-1.646zM2.34 7.896a4.485 4.485 0 0 1 2.366-1.973V11.6a.766.766 0 0 0 .388.676l5.815 3.355-2.02 1.168a.076.076 0 0 1-.071 0l-4.83-2.786A4.504 4.504 0 0 1 2.34 7.872zm16.597 3.855l-5.833-3.387L15.119 7.2a.076.076 0 0 1 .071 0l4.83 2.791a4.494 4.494 0 0 1-.676 8.105v-5.678a.79.79 0 0 0-.407-.667zm2.01-3.023l-.141-.085-4.774-2.782a.776.776 0 0 0-.785 0L9.409 9.23V6.897a.066.066 0 0 1 .028-.061l4.83-2.787a4.5 4.5 0 0 1 6.68 4.66zm-12.64 4.135l-2.02-1.164a.08.08 0 0 1-.038-.057V6.075a4.5 4.5 0 0 1 7.375-3.453l-.142.08L8.704 5.46a.795.795 0 0 0-.393.681zm1.097-2.365l2.602-1.5 2.607 1.5v2.999l-2.597 1.5-2.607-1.5Z" />
    </svg>
  );
}

function AnthropicIcon({ className = "h-4 w-4" }: { className?: string }) {
  return (
    <svg viewBox="0 0 24 24" fill="currentColor" className={className} aria-hidden="true">
      <path d="M13.827 3.52h3.603L24 20h-3.603l-6.57-16.48Zm-7.258 0h3.767L16.906 20h-3.674l-1.343-3.461H5.017L3.674 20H0L6.57 3.52Zm4.132 9.959L8.453 7.687 6.205 13.48H10.7Z" />
    </svg>
  );
}

function StripeIcon({ className = "h-4 w-4" }: { className?: string }) {
  return (
    <svg viewBox="0 0 24 24" fill="currentColor" className={className} aria-hidden="true">
      <path d="M13.976 9.15c-2.172-.806-3.356-1.426-3.356-2.409 0-.831.683-1.305 1.901-1.305 2.227 0 4.515.858 6.09 1.631l.89-5.494C18.252.975 15.697 0 12.165 0 9.667 0 7.589.654 6.104 1.872 4.56 3.147 3.757 4.992 3.757 7.218c0 4.039 2.467 5.76 6.476 7.219 2.585.92 3.445 1.574 3.445 2.583 0 .98-.84 1.545-2.354 1.545-1.875 0-4.965-.921-6.99-2.109l-.9 5.555C5.175 22.99 8.385 24 11.714 24c2.641 0 4.843-.624 6.328-1.813 1.664-1.305 2.525-3.236 2.525-5.732 0-4.128-2.524-5.851-6.591-7.305Z" />
    </svg>
  );
}

function LinearIcon({ className = "h-4 w-4" }: { className?: string }) {
  return (
    <svg viewBox="0 0 24 24" fill="currentColor" className={className} aria-hidden="true">
      <path d="M2.896 15.104a10.42 10.42 0 0 1-.825-2.06l8.885 8.885a10.42 10.42 0 0 1-2.06-.825l-6-6Zm-1.01-4.38 11.39 11.39a10.6 10.6 0 0 1-1.76-.263L2.148 12.483a10.6 10.6 0 0 1-.262-1.76Zm1.25-3.428 13.568 13.568a10.48 10.48 0 0 1-1.505.515L2.62 8.801a10.48 10.48 0 0 1 .515-1.505ZM4.98 4.49a10.5 10.5 0 0 1 14.53 14.53L4.98 4.49Z" />
    </svg>
  );
}

function SlackIcon({ className = "h-4 w-4" }: { className?: string }) {
  return (
    <svg viewBox="0 0 24 24" fill="currentColor" className={className} aria-hidden="true">
      <path d="M5.042 15.165a2.528 2.528 0 0 1-2.52 2.523A2.528 2.528 0 0 1 0 15.165a2.527 2.527 0 0 1 2.522-2.52h2.52v2.52zm1.271 0a2.527 2.527 0 0 1 2.521-2.52 2.527 2.527 0 0 1 2.521 2.52v6.313A2.528 2.528 0 0 1 8.834 24a2.528 2.528 0 0 1-2.521-2.522v-6.313zM8.834 5.042a2.528 2.528 0 0 1-2.521-2.52A2.528 2.528 0 0 1 8.834 0a2.528 2.528 0 0 1 2.521 2.522v2.52H8.834zm0 1.271a2.528 2.528 0 0 1 2.521 2.521 2.528 2.528 0 0 1-2.521 2.521H2.522A2.528 2.528 0 0 1 0 8.834a2.528 2.528 0 0 1 2.522-2.521h6.312zm10.122 2.521a2.528 2.528 0 0 1 2.522-2.521A2.528 2.528 0 0 1 24 8.834a2.528 2.528 0 0 1-2.522 2.521h-2.522V8.834zm-1.268 0a2.528 2.528 0 0 1-2.523 2.521 2.527 2.527 0 0 1-2.52-2.521V2.522A2.527 2.527 0 0 1 15.165 0a2.528 2.528 0 0 1 2.523 2.522v6.312zm-2.523 10.122a2.528 2.528 0 0 1 2.523 2.522A2.528 2.528 0 0 1 15.165 24a2.527 2.527 0 0 1-2.52-2.522v-2.522h2.52zm0-1.268a2.527 2.527 0 0 1-2.52-2.523 2.526 2.526 0 0 1 2.52-2.52h6.313A2.527 2.527 0 0 1 24 15.165a2.528 2.528 0 0 1-2.522 2.523h-6.313z" />
    </svg>
  );
}

const PRESET_LIST = [
  { name: "GitHub", Icon: GitHubIcon },
  { name: "OpenAI", Icon: OpenAIIcon },
  { name: "Anthropic", Icon: AnthropicIcon },
  { name: "Stripe", Icon: StripeIcon },
  { name: "Linear", Icon: LinearIcon },
  { name: "Slack", Icon: SlackIcon },
] as const;

export default function Home() {
  return (
    <div className="min-h-screen overflow-x-hidden bg-white text-[#303030] transition-colors dark:bg-[#090B0E] dark:text-[#EEF2F6]">
      <script
        type="application/ld+json"
        dangerouslySetInnerHTML={{ __html: JSON.stringify(JSON_LD) }}
      />
      {/* Hero + Transparent Navbar (100dvh) */}
      <section className="relative flex min-h-dvh flex-col overflow-hidden border-b border-[#303030]/10 bg-white dark:border-white/10 dark:bg-[#090B0E]">
        <ShaderBackground className="absolute inset-0 opacity-45 dark:opacity-35" />

        <header className="relative z-20 bg-transparent">
          <div className="mx-auto flex h-16 sm:h-20 max-w-6xl items-center justify-between gap-3 px-4 sm:px-6 md:grid md:grid-cols-3">
            <Link
              href="/"
              className="flex shrink-0 items-center gap-2 sm:gap-2.5 md:justify-self-start"
            >
              <EphtokensLogo className="h-8 w-8 sm:h-9 sm:w-9" />
              <span className="text-base sm:text-lg font-semibold tracking-tight text-[#303030] dark:text-white">
                ephtokens
              </span>
            </Link>

            <nav className="flex items-center gap-4 sm:gap-7 md:justify-self-center text-xs sm:text-sm font-medium text-[#303030]/80 dark:text-zinc-300">
              <a
                href="#how-it-works"
                className="hidden sm:inline-block transition hover:text-[#0063F3] dark:hover:text-[#60A5FA]"
              >
                How it works
              </a>
              <Link
                href="/docs"
                className="hidden sm:inline-block transition hover:text-[#0063F3] dark:hover:text-[#60A5FA]"
              >
                Docs
              </Link>
              <a
                href={ALESIA_HEADER_URL}
                target="_blank"
                rel="noopener noreferrer"
                className="hidden md:inline-block transition hover:text-[#0063F3] dark:hover:text-[#60A5FA]"
              >
                AI Firewall ↗
              </a>
            </nav>

            <div className="flex shrink-0 items-center gap-2 sm:gap-2.5 md:justify-self-end">
              <ThemeToggle />
              <a
                href="https://github.com/danish17/ephtokens"
                target="_blank"
                rel="noopener noreferrer"
                aria-label="GitHub repository"
                className="inline-flex h-9 w-9 sm:w-auto items-center justify-center gap-2 rounded-lg bg-white/75 sm:px-3.5 text-sm font-medium text-[#303030] shadow-sm backdrop-blur-sm transition hover:bg-white dark:bg-white/10 dark:text-white dark:hover:bg-white/15"
              >
                <GitHubIcon />
                <span className="hidden sm:inline">GitHub</span>
              </a>
            </div>
          </div>
        </header>

        <div className="relative z-10 mx-auto flex w-full max-w-3xl flex-1 flex-col items-center justify-center px-4 sm:px-6 pb-12 sm:pb-16 pt-4 sm:pt-6 text-center">
          <span className="mb-5 inline-flex items-center gap-2 rounded-full bg-[#0063F3]/12 px-3.5 py-1 text-xs font-semibold text-[#0063F3] backdrop-blur-sm dark:bg-[#3B8BFF]/15 dark:text-[#7AB3FF]">
            <span className="h-1.5 w-1.5 rounded-full bg-[#0063F3] dark:bg-[#60A5FA]" />
            Open-source · Keychain-backed
          </span>

          <h1 className="text-4xl font-semibold leading-[1.08] tracking-tight text-[#303030] dark:text-white sm:text-6xl">
            Zero-leak API access for AI agents and MCP servers.
          </h1>

          <p className="mt-6 max-w-xl text-base leading-relaxed text-[#303030]/85 dark:text-zinc-300 sm:text-lg">
            Stop leaving raw API keys and tokens for AI agents. Store real
            secrets in your OS Keychain and issue short-lived{" "}
            <code className="rounded bg-[#0063F3]/15 px-1.5 py-0.5 text-sm font-medium text-[#0063F3] dark:bg-[#3B8BFF]/20 dark:text-[#7AB3FF]">
              eph_
            </code>{" "}
            tokens that auto-revoke on exit.
          </p>

          <div className="mt-9 flex w-full justify-center text-left">
            <InstallBar />
          </div>

          <div className="mt-7 flex flex-wrap items-center justify-center gap-4 sm:gap-5">
            <Link
              href="/docs"
              className="rounded-lg bg-[#0063F3] px-5 py-2.5 text-sm font-medium text-white transition hover:bg-[#1a75ff] dark:bg-[#257BFF] dark:hover:bg-[#3B8BFF]"
            >
              Read the Docs
            </Link>
            <a
              href="#how-it-works"
              className="text-sm font-medium text-[#303030]/80 transition hover:text-[#0063F3] dark:text-zinc-300 dark:hover:text-[#60A5FA]"
            >
              See how it works →
            </a>
          </div>
        </div>
      </section>

      {/* How it works */}
      <section id="how-it-works" className="mx-auto max-w-6xl px-4 sm:px-6 py-16 sm:py-24">
        <div className="mb-12 max-w-2xl">
          <p className="text-sm font-semibold text-[#0063F3] dark:text-[#60A5FA]">
            How it works
          </p>
          <h2 className="mt-2 text-3xl font-semibold tracking-tight text-[#303030] dark:text-white sm:text-4xl">
            Real keys never leave your keychain.
          </h2>
        </div>

        <div className="grid gap-5 sm:grid-cols-2 lg:grid-cols-4">
          {[
            {
              Icon: KeyRound,
              title: "OS Keychain Vault",
              body: "Upstream keys live exclusively in macOS Keychain, Linux Secret Service, or Windows Credential Manager.",
            },
            {
              Icon: ShieldCheck,
              title: "Scoped eph_ Tokens",
              body: "Mint tokens with a TTL, max-request limit, and HTTP method/path rules. Only the SHA-256 hash hits SQLite.",
            },
            {
              Icon: ArrowLeftRight,
              title: "Loopback Proxy Swap",
              body: "A local 127.0.0.1 proxy normalizes paths against traversal, swaps eph_ for the real key, and streams HTTPS.",
            },
            {
              Icon: TimerOff,
              title: "Auto-Revoke on Exit",
              body: "eph run wraps any agent or MCP server and revokes its ephemeral token the moment the process exits.",
            },
          ].map(({ Icon, title, body }) => (
            <div
              key={title}
              className="rounded-xl border border-[#303030]/10 bg-[#F8FAFC] p-6 dark:border-white/10 dark:bg-[#11151B]"
            >
              <div className="mb-4 flex h-9 w-9 items-center justify-center rounded-lg bg-[#0063F3]/10 text-[#0063F3] dark:bg-[#3B8BFF]/15 dark:text-[#60A5FA]">
                <Icon className="h-4.5 w-4.5" />
              </div>
              <h3 className="mb-2 text-base font-semibold text-[#303030] dark:text-white">
                {title}
              </h3>
              <p className="text-sm leading-relaxed text-[#303030]/75 dark:text-zinc-400">
                {body}
              </p>
            </div>
          ))}
        </div>

        <QuickstartMock />

        {/* Built-in presets */}
        <div className="mt-10 flex flex-wrap items-center justify-between gap-4 rounded-xl border border-[#303030]/10 bg-[#F8FAFC] px-6 py-4 dark:border-white/10 dark:bg-[#11151B]">
          <span className="text-sm font-medium text-[#303030]/80 dark:text-zinc-300">
            Built-in presets ready out of the box:
          </span>
          <div className="flex flex-wrap gap-2">
            {PRESET_LIST.map(({ name, Icon }) => (
              <span
                key={name}
                className="inline-flex items-center gap-1.5 rounded-md bg-white px-3 py-1.5 text-xs font-medium text-[#303030] shadow-xs dark:bg-white/10 dark:text-zinc-200"
              >
                <Icon className="h-3.5 w-3.5 text-[#303030] dark:text-zinc-200" />
                <span>{name}</span>
              </span>
            ))}
          </div>
        </div>

        {/* FAQ for AEO / GEO */}
        <div className="mt-16 grid gap-4 sm:grid-cols-2">
          {FAQS.map((item) => (
            <div
              key={item.q}
              className="rounded-xl border border-[#303030]/10 bg-[#F8FAFC] p-6 dark:border-white/10 dark:bg-[#11151B]"
            >
              <h3 className="mb-2 text-sm font-semibold text-[#303030] dark:text-white">
                {item.q}
              </h3>
              <p className="text-sm leading-relaxed text-[#303030]/75 dark:text-zinc-400">
                {item.q.includes("Alesia") ? (
                  <>
                    ephtokens is a standalone Apache-2.0 open-source CLI and Rust
                    crate, and serves as the local ephemeral credential layer for{" "}
                    <a
                      href={ALESIA_FAQ_URL}
                      target="_blank"
                      rel="noopener noreferrer"
                      className="text-[#0063F3] underline underline-offset-4 dark:text-[#60A5FA]"
                    >
                      Alesia
                    </a>
                    , which adds system-wide AI firewall and macOS Network
                    Extension enforcement.
                  </>
                ) : (
                  item.a
                )}
              </p>
            </div>
          ))}
        </div>
      </section>

      <footer className="border-t border-[#303030]/10 dark:border-white/10">
        <div className="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-4 px-6 py-8 text-sm text-[#303030]/70 dark:text-zinc-400">
          <span>ephtokens · Apache-2.0</span>
          <span>
            Copyright © 2026{" "}
            <a
              href="https://iamdani.sh"
              target="_blank"
              rel="noopener noreferrer"
              className="text-[#303030] underline decoration-[#303030]/30 underline-offset-4 transition hover:text-[#0063F3] dark:text-zinc-300 dark:decoration-white/25 dark:hover:text-[#60A5FA]"
            >
              Danish Shakeel
            </a>{" "}
            ·{" "}
            <a
              href={ALESIA_FOOTER_URL}
              target="_blank"
              rel="noopener noreferrer"
              className="text-[#303030] underline decoration-[#303030]/30 underline-offset-4 transition hover:text-[#0063F3] dark:text-zinc-300 dark:decoration-white/25 dark:hover:text-[#60A5FA]"
            >
              Alesia
            </a>
          </span>
        </div>
      </footer>
    </div>
  );
}
