"use client";

import { useState } from "react";
import Link from "next/link";
import { usePathname, useRouter } from "next/navigation";
import {
  Activity,
  ArrowUpRight,
  Building2,
  Check,
  ChevronsUpDown,
  CircleHelp,
  CopyCheck,
  CreditCard,
  FileStack,
  History,
  LayoutDashboard,
  LogOut,
  Menu,
  Plus,
  Settings,
  ShieldCheck,
  Sparkles,
  Users,
  X,
} from "lucide-react";
import { toast } from "sonner";
import { api, errorMessage } from "@/lib/api/client";
import type { MeResponse } from "@/lib/api/types";
import { cn, initials } from "@/lib/utils";
import { Logo, LogoMark } from "@/components/brand";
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
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Input, Label } from "@/components/ui/input";
import { SessionProvider, useSession } from "./session-provider";

interface QueueCounts {
  pending_review: number;
  pending_duplicates: number;
}

const primaryNav = [
  { label: "Overview", href: "/app", icon: LayoutDashboard, exact: true },
  { label: "Documents", href: "/app/documents", icon: FileStack },
  { label: "Review", href: "/app/review", icon: ShieldCheck, countKey: "pending_review" as const },
  { label: "Duplicates", href: "/app/duplicates", icon: CopyCheck, countKey: "pending_duplicates" as const },
  { label: "Exports", href: "/app/exports", icon: ArrowUpRight },
  { label: "Activity", href: "/app/activity", icon: History },
];

const manageNav = [
  { label: "Settings", href: "/app/settings", icon: Settings, exact: true },
  { label: "Members", href: "/app/settings/members", icon: Users },
  { label: "Plan & billing", href: "/app/settings/billing", icon: CreditCard },
];

export function AppShell({
  session,
  counts,
  children,
}: {
  session: MeResponse;
  counts: QueueCounts;
  children: React.ReactNode;
}) {
  const [mobileOpen, setMobileOpen] = useState(false);
  const pathname = usePathname();

  return (
    <SessionProvider session={session}>
      <div className="min-h-screen bg-paper">
        <aside className="fixed inset-y-0 left-0 z-40 hidden w-[244px] flex-col border-r border-[#243b2f] bg-forest text-[#d9d3c4] lg:flex">
          <SidebarContent counts={counts} />
        </aside>

        {mobileOpen ? (
          <div className="fixed inset-0 z-50 lg:hidden">
            <button
              type="button"
              className="absolute inset-0 bg-[#000000]/50 backdrop-blur-sm"
              onClick={() => setMobileOpen(false)}
              aria-label="Close navigation"
            />
            <aside className="absolute inset-y-0 left-0 flex w-[280px] flex-col bg-forest text-[#d9d3c4] shadow-lift">
              <button
                type="button"
                onClick={() => setMobileOpen(false)}
                className="absolute right-3 top-3 rounded p-2 text-[#6c7a72] hover:bg-white/10 hover:text-white"
                aria-label="Close menu"
              >
                <X className="size-4" />
              </button>
              <SidebarContent counts={counts} onNavigate={() => setMobileOpen(false)} />
            </aside>
          </div>
        ) : null}

        <div className="lg:pl-[244px]">
          <Topbar counts={counts} onOpenMenu={() => setMobileOpen(true)} />
          <main className="mx-auto w-full max-w-[1480px] px-4 pb-16 pt-6 sm:px-6 lg:px-8 lg:pt-8">
            <DemoBanner />
            <div key={pathname} className="page-enter">
              {children}
            </div>
          </main>
        </div>
      </div>
    </SessionProvider>
  );
}

function SidebarContent({
  counts,
  onNavigate,
}: {
  counts: QueueCounts;
  onNavigate?: () => void;
}) {
  const pathname = usePathname();
  return (
    <>
      <div className="flex h-16 items-center border-b border-white/10 px-5">
        <Logo href="/app" tone="light" />
      </div>
      <div className="px-3 pt-4">
        <WorkspaceSwitcher />
      </div>

      <nav className="scrollbar-thin mt-5 flex-1 overflow-y-auto px-3 pb-4" aria-label="Workspace">
        <p className="px-2 pb-2 text-[9.5px] font-semibold uppercase tracking-[0.18em] text-[#6c7a72]">
          Workspace
        </p>
        <ul className="space-y-0.5">
          {primaryNav.map((item) => {
            const active = item.exact ? pathname === item.href : pathname.startsWith(item.href);
            const count = item.countKey ? counts[item.countKey] : 0;
            return (
              <li key={item.href}>
                <Link
                  href={item.href}
                  onClick={onNavigate}
                  aria-current={active ? "page" : undefined}
                  className={cn(
                    "group side-link flex items-center gap-2.5 rounded-lg px-2.5 py-2 text-[12.5px] font-medium transition-colors",
                    active
                      ? "bg-white/10 text-[#1b2a24] shadow-[0_1px_0_rgba(255,255,255,0.06)_inset]"
                      : "text-[#6c7a72] hover:bg-white/[0.055] hover:text-[#eee8d9]",
                  )}
                >
                  <item.icon className={cn("size-4", active ? "text-[#c99a4b]" : "text-[#6c7a72]")} />
                  <span className="flex-1">{item.label}</span>
                  {count > 0 ? (
                    <span className="rounded-full bg-[#c99a4b]/20 px-1.5 py-0.5 text-[9px] font-semibold text-[#c99a4b]">
                      {count}
                    </span>
                  ) : null}
                </Link>
              </li>
            );
          })}
        </ul>

        <p className="mt-6 px-2 pb-2 text-[9.5px] font-semibold uppercase tracking-[0.18em] text-[#6c7a72]">
          Manage
        </p>
        <ul className="space-y-0.5">
          {manageNav.map((item) => {
            const active = item.exact ? pathname === item.href : pathname.startsWith(item.href);
            return (
              <li key={item.href}>
                <Link
                  href={item.href}
                  onClick={onNavigate}
                  aria-current={active ? "page" : undefined}
                  className={cn(
                    "side-link flex items-center gap-2.5 rounded-lg px-2.5 py-2 text-[12.5px] font-medium transition-colors",
                    active
                      ? "bg-white/10 text-[#1b2a24]"
                      : "text-[#6c7a72] hover:bg-white/[0.055] hover:text-[#eee8d9]",
                  )}
                >
                  <item.icon className={cn("size-4", active ? "text-[#c99a4b]" : "text-[#6c7a72]")} />
                  {item.label}
                </Link>
              </li>
            );
          })}
        </ul>
      </nav>

      <div className="border-t border-white/10 p-3">
        <div className="rounded-lg bg-white/[0.035] p-3">
          <div className="flex items-center gap-2">
            <Sparkles className="size-3.5 text-[#c99a4b]" />
            <p className="text-[10.5px] font-medium text-[#1b2a24]">Review-first by design</p>
          </div>
          <p className="mt-1.5 text-[9.5px] leading-relaxed text-[#8b9a8d]">
            Critical mismatches cannot be approved without a written override.
          </p>
          <Link
            href="/privacy#security"
            onClick={onNavigate}
            className="mt-2.5 inline-flex items-center gap-1 text-[9.5px] text-[#c99a4b] hover:text-[#c99a4b]"
          >
            Security model <ArrowUpRight className="size-2.5" />
          </Link>
        </div>
      </div>
    </>
  );
}

function WorkspaceSwitcher() {
  const session = useSession();
  const router = useRouter();
  const [switching, setSwitching] = useState(false);
  const [createOpen, setCreateOpen] = useState(false);
  const [name, setName] = useState("");
  const [creating, setCreating] = useState(false);

  const active =
    session.memberships.find((m) => m.workspace_id === session.active_workspace_id) ??
    session.memberships[0];

  async function switchWorkspace(workspaceId: string) {
    if (workspaceId === active?.workspace_id) return;
    setSwitching(true);
    try {
      await api.post("/api/v1/auth/active-workspace", { workspace_id: workspaceId });
      router.refresh();
      toast.success("Workspace switched");
    } catch (error) {
      toast.error("Could not switch workspace", { description: errorMessage(error) });
    } finally {
      setSwitching(false);
    }
  }

  async function createWorkspace(event: React.FormEvent) {
    event.preventDefault();
    if (!name.trim()) return;
    setCreating(true);
    try {
      const response = await api.post<{ workspace_id: string }>("/api/v1/workspaces", {
        name: name.trim(),
      });
      await api.post("/api/v1/auth/active-workspace", { workspace_id: response.workspace_id });
      toast.success("Workspace created");
      setCreateOpen(false);
      setName("");
      router.refresh();
    } catch (error) {
      toast.error("Could not create workspace", { description: errorMessage(error) });
    } finally {
      setCreating(false);
    }
  }

  return (
    <>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <button
            type="button"
            className="focus-ring flex w-full items-center gap-2.5 rounded-lg border border-white/10 bg-white/[0.045] px-2.5 py-2 text-left transition-colors hover:bg-white/[0.075]"
            disabled={switching}
          >
            <span className="flex size-7 shrink-0 items-center justify-center rounded-md bg-[#c99a4b]/15 text-[10px] font-semibold text-[#c99a4b]">
              {initials(active?.workspace_name ?? "Workspace")}
            </span>
            <span className="min-w-0 flex-1">
              <span className="block truncate text-[11.5px] font-medium text-[#1b2a24]">
                {active?.workspace_name ?? "No workspace"}
              </span>
              <span className="block text-[9px] uppercase tracking-[0.1em] text-[#6c7a72]">
                {active?.role ?? "member"} {active?.is_demo ? "· demo" : ""}
              </span>
            </span>
            <ChevronsUpDown className="size-3 shrink-0 text-[#6c7a72]" />
          </button>
        </DropdownMenuTrigger>
        <DropdownMenuContent side="bottom" align="start" className="w-[232px]">
          <DropdownMenuLabel>Workspaces</DropdownMenuLabel>
          {session.memberships.map((membership) => (
            <DropdownMenuItem
              key={membership.workspace_id}
              onSelect={() => switchWorkspace(membership.workspace_id)}
              className="justify-between"
            >
              <span className="flex min-w-0 items-center gap-2">
                <Building2 className="size-3.5 shrink-0 text-muted" />
                <span className="truncate">{membership.workspace_name}</span>
              </span>
              {membership.workspace_id === active?.workspace_id ? (
                <Check className="size-3.5 text-pine" />
              ) : null}
            </DropdownMenuItem>
          ))}
          <DropdownMenuSeparator />
          <DropdownMenuItem onSelect={() => setCreateOpen(true)}>
            <Plus className="size-3.5" /> New workspace
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>

      <Dialog open={createOpen} onOpenChange={setCreateOpen}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Create a workspace</DialogTitle>
            <DialogDescription>
              Workspaces are isolated. Documents, members and exports never cross between them.
            </DialogDescription>
          </DialogHeader>
          <form onSubmit={createWorkspace} className="space-y-4">
            <div>
              <Label htmlFor="workspace-name">Workspace name</Label>
              <Input
                id="workspace-name"
                value={name}
                onChange={(event) => setName(event.target.value)}
                placeholder="Harbor & Pine Studio"
                maxLength={120}
                autoFocus
              />
            </div>
            <DialogFooter>
              <Button type="button" variant="ghost" onClick={() => setCreateOpen(false)}>
                Cancel
              </Button>
              <Button type="submit" loading={creating} disabled={!name.trim()}>
                Create workspace
              </Button>
            </DialogFooter>
          </form>
        </DialogContent>
      </Dialog>
    </>
  );
}

function Topbar({ onOpenMenu }: { counts: QueueCounts; onOpenMenu: () => void }) {
  const session = useSession();
  const router = useRouter();
  const [signingOut, setSigningOut] = useState(false);
  const active =
    session.memberships.find((m) => m.workspace_id === session.active_workspace_id) ??
    session.memberships[0];

  async function signOut() {
    setSigningOut(true);
    try {
      await api.post("/api/v1/auth/logout");
      router.push("/login");
      router.refresh();
    } catch (error) {
      toast.error("Could not sign out", { description: errorMessage(error) });
      setSigningOut(false);
    }
  }

  return (
    <header className="sticky top-0 z-30 border-b border-line bg-paper/90 backdrop-blur-md">
      <div className="flex h-16 items-center justify-between gap-3 pl-4 pr-16 sm:pl-6 sm:pr-16 lg:pl-8 lg:pr-16">
        <div className="flex min-w-0 items-center gap-2">
          <button
            type="button"
            onClick={onOpenMenu}
            className="focus-ring rounded-md p-2 text-ink-soft hover:bg-paper-deep lg:hidden"
            aria-label="Open navigation"
          >
            <Menu className="size-4.5" />
          </button>
          <div className="hidden items-center gap-2 text-[11.5px] text-muted sm:flex">
            <span className="font-medium text-ink-soft">{active?.workspace_name ?? "Workspace"}</span>
            <span className="text-line-strong">/</span>
            <span className="capitalize">{active?.role ?? "member"}</span>
            {active?.is_demo ? <Badge variant="accent" className="ml-1 py-0 text-[9.5px]">Demo data</Badge> : null}
          </div>
          <span className="sm:hidden">
            <LogoMark className="size-7" />
          </span>
        </div>

        <div className="flex items-center gap-1.5 sm:gap-2">
          <Link
            href="/privacy#security"
            className="focus-ring hidden items-center gap-1.5 rounded-md px-2 py-1.5 text-[11.5px] text-muted transition-colors hover:bg-paper-deep hover:text-ink sm:flex"
          >
            <CircleHelp className="size-3.5" /> Help
          </Link>
          <span className="hidden h-5 w-px bg-line sm:block" />
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <button
                type="button"
                className="focus-ring flex items-center gap-2 rounded-full py-1 pl-1 pr-2 transition-colors hover:bg-paper-deep"
                aria-label="Account menu"
              >
                <Avatar name={session.user.display_name} size="sm" />
                <span className="hidden max-w-[120px] truncate text-[12px] font-medium text-ink-soft sm:block">
                  {session.user.display_name}
                </span>
                <ChevronsUpDown className="hidden size-3 text-muted sm:block" />
              </button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end" className="w-60">
              <div className="px-2.5 py-2">
                <p className="truncate text-[12.5px] font-medium text-ink">{session.user.display_name}</p>
                <p className="truncate text-[10.5px] text-muted">{session.user.email}</p>
              </div>
              <DropdownMenuSeparator />
              <DropdownMenuItem asChild>
                <Link href="/app/settings">
                  <Settings className="size-3.5" /> Workspace settings
                </Link>
              </DropdownMenuItem>
              <DropdownMenuItem asChild>
                <Link href="/app/settings/members">
                  <Users className="size-3.5" /> Members
                </Link>
              </DropdownMenuItem>
              <DropdownMenuItem asChild>
                <Link href="/app/settings/billing">
                  <CreditCard className="size-3.5" /> Plan &amp; billing
                </Link>
              </DropdownMenuItem>
              <DropdownMenuSeparator />
              <DropdownMenuItem onSelect={signOut} disabled={signingOut} className="text-danger">
                <LogOut className="size-3.5" /> {signingOut ? "Signing out…" : "Sign out"}
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
        </div>
      </div>
    </header>
  );
}

function DemoBanner() {
  const session = useSession();
  const active =
    session.memberships.find((m) => m.workspace_id === session.active_workspace_id) ??
    session.memberships[0];
  if (!active?.is_demo) return null;

  return (
    <div className="mb-5 flex flex-col gap-2 rounded-lg border border-[#b96a2f]/30 bg-[#f7ecce] px-3.5 py-2.5 sm:flex-row sm:items-center sm:justify-between">
      <div className="flex items-start gap-2.5">
        <Activity className="mt-0.5 size-3.5 shrink-0 text-amber" />
        <p className="text-[11.5px] leading-relaxed text-[#b96a2f]">
          <span className="font-semibold">Demo workspace.</span> Every document, vendor and amount
          here is fictional and generated for this visit.
        </p>
      </div>
      <Link
        href="/signup"
        className="shrink-0 text-[11px] font-medium text-[#b96a2f] underline decoration-[#b96a2f] underline-offset-2 hover:text-[#a8741a]"
      >
        Create your own workspace
      </Link>
    </div>
  );
}
