"use client";

import { useState } from "react";
import { useRouter } from "next/navigation";
import { Info, Mail, ShieldCheck, Trash2, UserCog } from "lucide-react";
import { toast } from "sonner";
import { api, errorMessage } from "@/lib/api/client";
import type { Member, WorkspaceRole } from "@/lib/api/types";
import { Avatar } from "@/components/ui/primitives";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Alert } from "@/components/ui/primitives";
import { formatDate, relativeTime } from "@/lib/utils";

const assignableRoles: { value: WorkspaceRole; label: string }[] = [
  { value: "admin", label: "Admin" },
  { value: "member", label: "Member" },
  { value: "reviewer", label: "Reviewer" },
];

const roleNotes: Record<WorkspaceRole, string> = {
  owner: "Full control, including settings, members and critical overrides.",
  admin: "Manage settings, members and critical overrides.",
  member: "Upload, correct and approve documents.",
  reviewer: "Review and approve documents, but cannot upload.",
};

export function MembersManager({
  members,
  currentUserId,
  viewerRole,
}: {
  members: Member[];
  currentUserId: string;
  viewerRole: WorkspaceRole;
}) {
  const router = useRouter();
  const canManage = viewerRole === "owner" || viewerRole === "admin";
  const [busyId, setBusyId] = useState<string | null>(null);
  const [removing, setRemoving] = useState<Member | null>(null);

  function blockedReason(member: Member) {
    if (!canManage) return "Only owners and admins can manage members.";
    if (member.user_id === currentUserId) return "You cannot change your own membership.";
    if (member.role === "owner") return "The workspace owner cannot be changed or removed.";
    if (viewerRole === "admin" && member.role === "admin") return "Only the owner can manage another admin.";
    return null;
  }

  async function changeRole(member: Member, role: WorkspaceRole) {
    setBusyId(member.user_id);
    try {
      await api.patch(`/api/v1/workspaces/members/${member.user_id}`, { role });
      toast.success("Role updated", {
        description: `${member.display_name} is now ${role}.`,
      });
      router.refresh();
    } catch (caught) {
      toast.error("Could not change the role", { description: errorMessage(caught) });
    } finally {
      setBusyId(null);
    }
  }

  async function removeMember() {
    if (!removing) return;
    setBusyId(removing.user_id);
    try {
      await api.delete(`/api/v1/workspaces/members/${removing.user_id}`);
      toast.success("Member removed", {
        description: `${removing.display_name} no longer has access to this workspace.`,
      });
      setRemoving(null);
      router.refresh();
    } catch (caught) {
      toast.error("Could not remove the member", { description: errorMessage(caught) });
    } finally {
      setBusyId(null);
    }
  }

  const counts = members.reduce<Record<string, number>>((accumulator, member) => {
    accumulator[member.role] = (accumulator[member.role] ?? 0) + 1;
    return accumulator;
  }, {});

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center gap-2">
        <Badge variant="dark">{counts.owner ?? 0} owner</Badge>
        <Badge variant="info">{counts.admin ?? 0} admin{counts.admin === 1 ? "" : "s"}</Badge>
        <Badge variant="neutral">{counts.member ?? 0} member{counts.member === 1 ? "" : "s"}</Badge>
        <Badge variant="outline">{counts.reviewer ?? 0} reviewer{counts.reviewer === 1 ? "" : "s"}</Badge>
        <span className="text-[11px] text-muted">Viewing as {viewerRole}</span>
      </div>

      <Alert tone="neutral" icon={<Mail />} title="Email invitations are not implemented in this build">
        PaperTrail currently manages existing members only: people who already have an account and a
        membership row. There is no invitation email, pending-invite state or self-service join link.
        Adding a member requires an operator or a future invitations feature — the interface does not
        pretend otherwise.
      </Alert>

      <div className="overflow-hidden rounded-xl border border-line bg-surface shadow-[0_1px_0_rgba(255,255,255,0.7)_inset]">
        <div className="overflow-x-auto">
          <table className="w-full min-w-[820px] border-collapse text-left">
            <thead>
              <tr className="border-b border-line bg-paper-deep/35 text-[9.5px] uppercase tracking-[0.12em] text-muted">
                <th className="px-4 py-2.5 font-semibold">Member</th>
                <th className="px-3 py-2.5 font-semibold">Role</th>
                <th className="px-3 py-2.5 font-semibold">Can do</th>
                <th className="px-3 py-2.5 text-right font-semibold">Uploads</th>
                <th className="px-3 py-2.5 font-semibold">Joined</th>
                <th className="w-28 px-4 py-2.5 text-right font-semibold">Manage</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-line/80">
              {members.map((member) => {
                const blocked = blockedReason(member);
                const busy = busyId === member.user_id;
                const isSelf = member.user_id === currentUserId;
                return (
                  <tr key={member.user_id} className="align-top">
                    <td className="px-4 py-3">
                      <div className="flex items-center gap-3">
                        <Avatar name={member.display_name} size="md" />
                        <div className="min-w-0">
                          <p className="flex items-center gap-1.5 text-[12.5px] font-medium text-ink">
                            {member.display_name}
                            {isSelf ? (
                              <span className="rounded bg-paper-deep px-1 py-0.5 text-[9px] text-muted">you</span>
                            ) : null}
                          </p>
                          <p className="truncate text-[10.5px] text-muted">{member.email}</p>
                        </div>
                      </div>
                    </td>
                    <td className="px-3 py-3">
                      {member.role === "owner" || blocked ? (
                        <span className="inline-flex items-center gap-1.5">
                          {member.role === "owner" ? <ShieldCheck className="size-3.5 text-amber" /> : null}
                          <span className="text-[11.5px] font-medium capitalize text-ink-soft">
                            {member.role}
                          </span>
                        </span>
                      ) : (
                        <Select
                          value={member.role}
                          onValueChange={(value) => changeRole(member, value as WorkspaceRole)}
                          disabled={busy}
                        >
                          <SelectTrigger className="h-8 w-[130px] text-[11.5px]" aria-label={`Role for ${member.display_name}`}>
                            <SelectValue />
                          </SelectTrigger>
                          <SelectContent>
                            {assignableRoles.map((option) => (
                              <SelectItem key={option.value} value={option.value}>
                                {option.label}
                              </SelectItem>
                            ))}
                          </SelectContent>
                        </Select>
                      )}
                      {member.role === "owner" || blocked ? (
                        <p className="mt-1 max-w-[180px] text-[9.5px] leading-relaxed text-muted">{blocked}</p>
                      ) : null}
                    </td>
                    <td className="px-3 py-3 max-w-[220px]">
                      <p className="text-[10.5px] leading-relaxed text-muted">{roleNotes[member.role]}</p>
                    </td>
                    <td className="px-3 py-3 text-right text-[11.5px] numeric text-ink-soft">
                      {member.documents_uploaded}
                    </td>
                    <td className="px-3 py-3">
                      <p className="text-[11px] text-ink-soft">{formatDate(member.joined_at)}</p>
                      <p className="text-[9.5px] text-muted">{relativeTime(member.joined_at)}</p>
                    </td>
                    <td className="px-4 py-3 text-right">
                      <Button
                        variant="ghost"
                        size="sm"
                        className="text-danger"
                        disabled={Boolean(blocked) || busy}
                        title={blocked ?? undefined}
                        onClick={() => setRemoving(member)}
                      >
                        <Trash2 /> Remove
                      </Button>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      </div>

      <div className="flex items-start gap-3 rounded-xl border border-line bg-surface-muted/60 p-4">
        <UserCog className="mt-0.5 size-4 shrink-0 text-muted" />
        <div>
          <p className="text-[12px] font-medium text-ink">Role boundaries are enforced server-side</p>
          <p className="mt-1 text-[10.5px] leading-relaxed text-muted">
            Ownership transfer, self-role changes and removing the owner are rejected by the API. An
            admin cannot change or remove another admin. Each change writes an audit event with the
            before and after role.
          </p>
        </div>
      </div>

      <Dialog
        open={Boolean(removing)}
        onOpenChange={(open) => {
          if (!open) setRemoving(null);
        }}
      >
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Remove this member?</DialogTitle>
            <DialogDescription>
              {removing?.display_name} will lose access to this workspace immediately. Their uploaded
              documents, corrections and audit events stay in place.
            </DialogDescription>
          </DialogHeader>
          <Alert tone="danger" icon={<Info />} title="Access is revoked, history is kept">
            The membership row is deleted. Audit events are append-only and cannot be removed.
          </Alert>
          <DialogFooter>
            <Button variant="ghost" onClick={() => setRemoving(null)}>
              Cancel
            </Button>
            <Button variant="danger" loading={Boolean(busyId)} onClick={removeMember}>
              <Trash2 /> Remove member
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
}
