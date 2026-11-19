import type { Metadata } from "next";
import type { ReactNode } from "react";

import "./styles.css";

export const metadata: Metadata = {
  title: "LLM Mesh Control Plane",
  description: "Manage LLM Mesh providers, models, clients, and policies.",
  icons: {
    icon: "/llm-mesh-icon.png",
  },
};

export default function RootLayout({ children }: Readonly<{ children: ReactNode }>) {
  return (
    <html lang="en">
      <body>{children}</body>
    </html>
  );
}
