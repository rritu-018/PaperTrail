import Link from "next/link";
import { ArrowLeft, UploadCloud } from "lucide-react";
import { PageHeader } from "@/components/app/page-header";
import { Button } from "@/components/ui/button";
import { UploadWorkspace } from "./upload-workspace";

export const metadata = { title: "Upload documents" };

export default function UploadPage() {
  return (
    <div className="space-y-5">
      <PageHeader
        eyebrow={
          <>
            <UploadCloud className="size-3" /> Intake
          </>
        }
        title="Upload documents"
        description="Add invoices, receipts, credit notes or purchase orders. Every file is verified, stored privately and processed by the worker."
        actions={
          <Button asChild variant="ghost">
            <Link href="/app/documents">
              <ArrowLeft /> Back to library
            </Link>
          </Button>
        }
      />
      <UploadWorkspace />
    </div>
  );
}
