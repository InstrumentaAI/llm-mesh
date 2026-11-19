import Link from "next/link";
import type { ReactNode } from "react";

const navigation = [
  { label: "Overview", href: "/overview" },
  { label: "Providers", href: "/providers" },
  { label: "Models & aliases", href: "/models" },
  { label: "Clients", href: "/clients" },
];

export function WorkspaceShell({ children }: Readonly<{ children: ReactNode }>) {
  return (
    <div className="workspace-shell">
      <header className="topbar">
        <Link className="brand" href="/overview">
          <span className="brand-mark">LM</span>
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

      <aside className="sidebar">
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
