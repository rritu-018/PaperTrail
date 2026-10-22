"use client";

import { useState } from "react";
import { useRouter } from "next/navigation";
import { ArrowRight, Sparkles } from "lucide-react";
import { toast } from "sonner";
import { api, errorMessage } from "@/lib/api/client";
import { Button } from "@/components/ui/button";

export function DemoButton({
  size = "lg",
  variant = "secondary",
  label = "Explore the demo workspace",
  className,
}: {
  size?: "sm" | "md" | "lg";
  variant?: "primary" | "secondary" | "ghost" | "outline";
  label?: string;
  className?: string;
}) {
  const router = useRouter();
  const [loading, setLoading] = useState(false);

  async function startDemo() {
    setLoading(true);
    try {
      await api.post("/api/v1/demo/start");
      toast.success("Demo workspace ready", {
        description: "Seven sample documents were created for this visit.",
      });
      router.push("/app");
      router.refresh();
    } catch (error) {
      toast.error("Could not start the demo", { description: errorMessage(error) });
    } finally {
      setLoading(false);
    }
  }

  return (
    <Button size={size} variant={variant} onClick={startDemo} loading={loading} className={className}>
      {loading ? null : <Sparkles className="opacity-70" />}
      {label}
      {loading ? null : <ArrowRight className="opacity-50" />}
    </Button>
  );
}
