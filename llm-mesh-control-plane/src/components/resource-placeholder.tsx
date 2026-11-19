type ResourcePlaceholderProps = {
  title: string;
  description: string;
  action?: string;
};

export function ResourcePlaceholder({ title, description, action }: ResourcePlaceholderProps) {
  return (
    <main className="page">
      <header className="page-header">
        <div>
          <p className="eyebrow">LLM Mesh</p>
          <h1>{title}</h1>
          <p>{description}</p>
        </div>
        {action ? (
          <button className="primary-action" type="button" disabled>
            {action}
          </button>
        ) : null}
      </header>

      <section className="empty-state">
        <h2>Ready for implementation</h2>
        <p>This page establishes the control-plane navigation and resource boundary.</p>
      </section>
    </main>
  );
}
