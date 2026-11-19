"use client";

import Image from "next/image";
import Link from "next/link";
import { type ReactNode, useState } from "react";

const navigation = [
  { label: "Overview", href: "/overview" },
  { label: "Providers", href: "/providers" },
  { label: "Models & aliases", href: "/models" },
  { label: "Clients", href: "/clients" },
];

export function WorkspaceShell({ children }: Readonly<{ children: ReactNode }>) {
  const [sidebarOpen, setSidebarOpen] = useState(true);

  return (
    <div className={`workspace-shell${sidebarOpen ? "" : " sidebar-collapsed"}`}>
      <header className="topbar">
        <button
          className="sidebar-toggle"
          type="button"
          aria-label={sidebarOpen ? "Hide sidebar" : "Show sidebar"}
          aria-controls="workspace-sidebar"
          aria-expanded={sidebarOpen}
          onClick={() => setSidebarOpen((open) => !open)}
        >
          <svg viewBox="0 0 20 20" aria-hidden="true">
            <rect x="2.75" y="3.25" width="14.5" height="13.5" rx="2" />
            <path d="M7 3.5v13" />
          </svg>
        </button>
        <Link className="brand" href="/overview">
          <Image
            className="brand-logo"
            src="/llm-mesh-icon.png"
            alt=""
            width={32}
            height={32}
            priority
          />
          <span>LLM Mesh</span>
        </Link>
        <div className="workspace-name">
          Production
          <span className="environment">PROD</span>
        </div>
        <div className="profile" aria-label="Current user">
          AS
        </div>
      </header>

      <aside className="sidebar" id="workspace-sidebar">
        <nav aria-label="Workspace navigation">
          <p className="nav-section">Workspace</p>
          {navigation.map((item) => (
            <Link key={item.href} href={item.href}>
              {item.label}
            </Link>
          ))}
        </nav>
      </aside>

      <div className="workspace-content">{children}</div>
    </div>
  );
}
