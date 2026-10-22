import { notFound } from "next/navigation";
import { ApiError } from "@/lib/api/client";
import { serverApi } from "@/lib/api/server";
import type { DocumentDetail } from "@/lib/api/types";
import { DocumentWorkspace } from "./document-workspace";

export const dynamic = "force-dynamic";

export const metadata = { title: "Document review" };

type Params = Promise<{ id: string }>;

export default async function DocumentPage({ params }: { params: Params }) {
  const { id } = await params;

  let detail: DocumentDetail;
  try {
    detail = await serverApi<DocumentDetail>(`/api/v1/documents/${encodeURIComponent(id)}`);
  } catch (error) {
    if (error instanceof ApiError && (error.status === 404 || error.status === 400)) notFound();
    throw error;
  }

  return <DocumentWorkspace detail={detail} />;
}
