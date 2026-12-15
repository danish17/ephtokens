import { DocsLayout } from "fumadocs-ui/layouts/docs";
import type { ReactNode } from "react";
import { EphtokensLogo } from "@/components/EphtokensLogo";
import { source } from "@/lib/source";

export default function Layout({ children }: { children: ReactNode }) {
  return (
    <DocsLayout
      tree={source.pageTree}
      nav={{
        title: (
          <span className="flex items-center gap-2 font-semibold">
            <EphtokensLogo className="h-6.5 w-6.5" />
            ephtokens
          </span>
        ),
        url: "/",
      }}
      githubUrl="https://github.com/danish17/ephtokens"
    >
      {children}
    </DocsLayout>
  );
}
