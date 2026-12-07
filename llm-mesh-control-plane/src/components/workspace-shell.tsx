"use client";

import Image from "next/image";
import Link from "next/link";
import { type ReactNode, useState } from "react";

import { logout } from "@/app/actions/authentication";
import type { ControlPlaneRole } from "@/server/authentication/types";

const navigation = [
  { label: "Overview", href: "/overview" },
  { label: "Providers", href: "/providers" },
  { label: "Models & aliases", href: "/models" },
  { label: "Clients", href: "/clients" },
];

type WorkspaceUser = {
  name?: string | null;
  email?: string | null;
  role: ControlPlaneRole;
};

type WorkspaceShellProperties = Readonly<{
  children: ReactNode;
  user: WorkspaceUser;
}>;

function initials(user: WorkspaceUser): string {
  const source = user.name?.trim() || user.email?.trim() || "User";
  return source
    .split(/\s+/)
    .slice(0, 2)
    .map((part) => part[0]?.toUpperCase())
    .join("");
}

export function WorkspaceShell({ children, user }: WorkspaceShellProperties) {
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
        <div className="session-controls">
          <div className="session-identity">
            <span>{user.name || user.email}</span>
            <small>
              {user.name && user.email ? `${user.email} · ` : ""}
              {user.role}
            </small>
          </div>
          <div className="profile" aria-label="Current user">
            {initials(user)}
          </div>
          <form action={logout}>
            <button className="sign-out-action" type="submit">
              Sign out
            </button>
          </form>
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
