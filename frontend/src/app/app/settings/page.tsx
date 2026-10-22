import { Settings } from "lucide-react";
import { PageHeader } from "@/components/app/page-header";
import { Alert } from "@/components/ui/primitives";
import { serverApi } from "@/lib/api/server";
import type { WorkspaceSettings } from "@/lib/api/types";
import { SettingsForm } from "./settings-form";

export const dynamic = "force-dynamic";

export const metadata = { title: "Settings" };

export default async function SettingsPage() {
  let settings: WorkspaceSettings | null = null;
  let error: string | null = null;
  try {
    settings = await serverApi<WorkspaceSettings>("/api/v1/settings");
  } catch (caught) {
    error = caught instanceof Error ? caught.message : "Could not load workspace settings.";
  }

  return (
    <div className="space-y-5">
      <PageHeader
        eyebrow={
          <>
            <Settings className="size-3" /> Workspace configuration
          </>
        }
        title="Settings"
        description="Tune validation, review thresholds and duplicate detection for this workspace. Changes are audited with your user ID."
      />

      {error ? (
        <Alert tone="danger" title="Could not load settings">
          {error}
        </Alert>
      ) : null}

      {settings ? <SettingsForm settings={settings} /> : null}
    </div>
  );
}
