import type { NextConfig } from "next";
import path from "node:path";

const nextConfig: NextConfig = {
  reactStrictMode: true,
  poweredByHeader: false,
  experimental: {
    agentUpgrade: "security",
  },
  turbopack: {
    root: path.join(__dirname, "."),
  },
  allowedDevOrigins: ["127.0.0.1"],
  // Emits .next/standalone only for the container image; keeping the default
  // locally means `next start` keeps working.
  output: process.env.NEXT_OUTPUT_STANDALONE === "1" ? "standalone" : undefined,
  async rewrites() {
    if (process.env.VERCEL === "1") return [];

    const target = process.env.PAPERTRAIL_API_PROXY_URL ?? "http://127.0.0.1:8080";
    return [
      {
        source: "/api/:path*",
        destination: `${target}/api/:path*`,
      },
    ];
  },
};

export default nextConfig;
