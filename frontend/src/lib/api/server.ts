import "server-only";

import { cookies } from "next/headers";
import { redirect } from "next/navigation";
import { ApiError } from "./client";
import type { MeResponse } from "./types";

export const API_BASE = process.env.PAPERTRAIL_API_URL ?? "http://127.0.0.1:8080";

export class ServiceUnavailableError extends Error {
  constructor(message = "The PaperTrail API is not reachable.") {
    super(message);
    this.name = "ServiceUnavailableError";
  }
}

export async function serverApi<T>(path: string, init: RequestInit = {}): Promise<T> {
  const cookieStore = await cookies();
  const cookieHeader = cookieStore
    .getAll()
    .map((cookie) => `${cookie.name}=${cookie.value}`)
    .join("; ");

  let response: Response;
  try {
    response = await fetch(`${API_BASE}${path}`, {
      ...init,
      headers: {
        Accept: "application/json",
        ...(cookieHeader ? { Cookie: cookieHeader } : {}),
        ...init.headers,
      },
      cache: "no-store",
    });
  } catch {
    throw new ServiceUnavailableError();
  }

  const text = await response.text();
  let parsed: unknown = null;
  if (text) {
    try {
      parsed = JSON.parse(text);
    } catch {
      parsed = null;
    }
  }

  if (!response.ok) {
    const payload = parsed as
      | { error?: { code?: string; message?: string; details?: { field: string; message: string }[] } }
      | null;
    throw new ApiError(
      payload?.error?.message ?? `Request failed with status ${response.status}.`,
      response.status,
      payload?.error?.code ?? "error",
      payload?.error?.details ?? [],
    );
  }

  return parsed as T;
}

export async function getSession(): Promise<MeResponse | null> {
  try {
    return await serverApi<MeResponse>("/api/v1/auth/me");
  } catch (error) {
    if (error instanceof ApiError && error.status === 401) return null;
    throw error;
  }
}

export async function requireSession(): Promise<MeResponse> {
  const session = await getSession();
  if (!session) redirect("/login");
  return session;
}

export function activeMembership(session: MeResponse) {
  const active = session.memberships.find((m) => m.workspace_id === session.active_workspace_id);
  return active ?? session.memberships[0] ?? null;
}
