import type { Metadata, Viewport } from "next";
import { Toaster } from "sonner";
import "@fontsource-variable/inter";
import "@fontsource-variable/fraunces";
import "./globals.css";
import { TooltipProvider } from "@/components/ui/feedback";
import { RevealObserver } from "@/components/motion/reveal-observer";
import { ThemeToggle } from "@/components/theme-toggle";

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
  themeColor: [
    { media: "(prefers-color-scheme: light)", color: "#f7f4ec" },
    { media: "(prefers-color-scheme: dark)", color: "#1a1b26" },
  ],
};

export default function RootLayout({ children }: Readonly<{ children: React.ReactNode }>) {
  return (
    <html lang="en" suppressHydrationWarning>
      <head>
        <script
          dangerouslySetInnerHTML={{
            __html: `(function(){try{var t=localStorage.getItem('theme');var d=t==='dark'||(t===null&&window.matchMedia('(prefers-color-scheme: dark)').matches);if(d)document.documentElement.classList.add('dark');}catch(e){}})();`,
          }}
        />
      </head>
      <body>
        <TooltipProvider>
          <RevealObserver />
          <ThemeToggle className="fixed top-4 right-4 z-50 inline-flex items-center justify-center rounded-full border border-line bg-surface px-3 py-2 text-ink shadow-soft transition-all duration-300 hover:-translate-y-0.5 hover:border-line-strong hover:bg-surface-muted hover:shadow-lift" />
          {children}
          <Toaster
            position="bottom-right"
            toastOptions={{
              style: {
                background: "var(--surface)",
                border: "1px solid var(--line)",
                color: "var(--ink)",
                borderRadius: "10px",
                boxShadow: "var(--shadow-lift)",
                fontSize: "13px",
              },
            }}
          />
        </TooltipProvider>
      </body>
    </html>
  );
}
