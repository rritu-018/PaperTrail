import type { Metadata, Viewport } from "next";
import { Toaster } from "sonner";
import "@fontsource-variable/inter";
import "@fontsource-variable/fraunces";
import "./globals.css";
import { TooltipProvider } from "@/components/ui/feedback";
import { CursorGlow } from "@/components/motion/cursor-glow";
import { RevealObserver } from "@/components/motion/reveal-observer";

export const metadata: Metadata = {
  title: {
    default: "PaperTrail — document intake with a human in the loop",
    template: "%s · PaperTrail",
  },
  description:
    "Upload invoices, receipts and credit notes, extract the fields that matter, fix what's wrong, and export filtered data — approved-only by default. Every correction and approval is auditable.",
  applicationName: "PaperTrail",
  robots: { index: false, follow: false },
  icons: {
    icon: [{ url: "/icon.svg", type: "image/svg+xml" }],
  },
};

export const viewport: Viewport = {
  width: "device-width",
  initialScale: 1,
  themeColor: "#f7f4ec",
};

export default function RootLayout({ children }: Readonly<{ children: React.ReactNode }>) {
  return (
    <html lang="en">
      <body>
        <TooltipProvider>
          <CursorGlow />
          <RevealObserver />
          {children}
          <Toaster
            position="bottom-right"
            toastOptions={{
              style: {
                background: "#fffdf8",
                 border: "1px solid #e2dccd",
                 color: "#1b2a24",
                borderRadius: "10px",
                boxShadow: "0 24px 50px -28px rgba(27,42,36,0.35)",
                fontSize: "13px",
              },
            }}
          />
        </TooltipProvider>
      </body>
    </html>
  );
}
