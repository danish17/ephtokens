import { RootProvider } from "fumadocs-ui/provider/next";
import type { Metadata } from "next";
import "./globals.css";

export const metadata: Metadata = {
  metadataBase: new URL("https://ephtokens.dev"),
  title: {
    default:
      "ephtokens (eph) — Zero-leak API access for AI agents and MCP servers",
    template: "%s — ephtokens",
  },
  description:
    "Zero-leak API access for AI agents and MCP servers. ephtokens stores real secrets in your OS Keychain and issues short-lived, scoped eph_ tokens enforced by a local loopback proxy.",
  keywords: [
    "ephtokens",
    "ephemeral tokens",
    "AI agent security",
    "MCP server secrets",
    "OS Keychain proxy",
    "local secret proxy",
    "API key security",
    "Rust CLI",
  ],
  authors: [{ name: "Danish Shakeel", url: "https://iamdani.sh" }],
  alternates: {
    canonical: "/",
  },
  manifest: "/site.webmanifest",
  openGraph: {
    type: "website",
    url: "https://ephtokens.dev",
    siteName: "ephtokens",
    title:
      "ephtokens (eph) — Zero-leak API access for AI agents and MCP servers",
    description:
      "Store real API keys in your OS Keychain and give AI agents short-lived, scoped eph_ tokens that auto-revoke on exit.",
    images: [
      {
        url: "/og-image.png",
        width: 1200,
        height: 630,
        alt: "ephtokens — zero-leak api access for ai agents",
      },
    ],
  },
  twitter: {
    card: "summary_large_image",
    title:
      "ephtokens (eph) — Zero-leak API access for AI agents and MCP servers",
    description:
      "Store real API keys in your OS Keychain and give AI agents short-lived, scoped eph_ tokens that auto-revoke on exit.",
    images: ["/og-image.png"],
  },
  robots: {
    index: true,
    follow: true,
  },
};

export default function RootLayout({
  children,
}: Readonly<{
  children: React.ReactNode;
}>) {
  return (
    <html lang="en" suppressHydrationWarning>
      <head>
        <link rel="preconnect" href="https://fonts.googleapis.com" />
        <link
          rel="preconnect"
          href="https://fonts.gstatic.com"
          crossOrigin="anonymous"
        />
        <link
          href="https://fonts.googleapis.com/css2?family=Google+Sans+Flex:opsz,wght@6..144,1..1000&family=JetBrains+Mono:wght@400;500;600&display=swap"
          rel="stylesheet"
        />
      </head>
      <body className="flex min-h-screen flex-col antialiased">
        <RootProvider
          search={{
            options: {
              type: "static",
            },
          }}
        >
          {children}
        </RootProvider>
      </body>
    </html>
  );
}
