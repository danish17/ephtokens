import defaultMdxComponents from "fumadocs-ui/mdx";
import {
  DocsBody,
  DocsDescription,
  DocsPage,
  DocsTitle,
} from "fumadocs-ui/page";
import type { Metadata } from "next";
import { notFound } from "next/navigation";
import { source } from "@/lib/source";

export default async function Page(props: {
  params: Promise<{ slug?: string[] }>;
}) {
  const params = await props.params;
  const page = source.getPage(params.slug);
  if (!page) notFound();

  const loaded = await page.data.load();
  const MDX = loaded.body;

  return (
    <DocsPage toc={loaded.toc} full={page.data.full}>
      <DocsTitle>{page.data.title}</DocsTitle>
      <DocsDescription>{page.data.description}</DocsDescription>
      <DocsBody>
        <MDX components={{ ...defaultMdxComponents }} />
      </DocsBody>
    </DocsPage>
  );
}

export async function generateStaticParams() {
  return source.generateParams();
}

export async function generateMetadata(props: {
  params: Promise<{ slug?: string[] }>;
}): Promise<Metadata> {
  const params = await props.params;
  const page = source.getPage(params.slug);
  if (!page) notFound();

  return {
    title: `${page.data.title} — ephtokens docs`,
    description: page.data.description,
    alternates: {
      canonical: page.url,
    },
    openGraph: {
      title: `${page.data.title} — ephtokens docs`,
      description: page.data.description,
      url: page.url,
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
      title: `${page.data.title} — ephtokens docs`,
      description: page.data.description,
      images: ["/og-image.png"],
    },
  };
}
