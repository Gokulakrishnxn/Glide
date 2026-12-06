// Where the next command will run: directory, git branch, last exit status.
import { useSession } from "@/state/session";
import { abbreviatePath } from "@/lib/format";

export function ContextBar() {
  const cwd = useSession((s) => s.cwd);
  const home = useSession((s) => s.home);
  const branch = useSession((s) => s.gitBranch);
  const lastExit = useSession((s) => s.lastExit);

  return (
    <div className="flex flex-wrap items-center gap-1.5 text-[11.5px]">
      {cwd && (
        <Chip className="text-accent">
          <path d="M2 4.5h4l1.2 1.5H14v6.5H2z" />
          <span>{abbreviatePath(cwd, home)}</span>
        </Chip>
      )}
      {branch && (
        <Chip className="text-success">
          <path d="M5 3v10M5 9c0-2 6-1 6-4M11 5a1.5 1.5 0 1 0 0-.01" />
          <span>{branch}</span>
        </Chip>
      )}
      {lastExit !== null && lastExit !== 0 && (
        <Chip className="text-danger">
          <path d="M4 4l8 8M12 4l-8 8" />
          <span>exit {lastExit}</span>
        </Chip>
      )}
    </div>
  );
}

function Chip({ className, children }: { className: string; children: [React.ReactNode, React.ReactNode] }) {
  const [icon, label] = children;
  return (
    <span className={`mono inline-flex items-center gap-1 rounded-md bg-surface-2 px-2 py-0.5 ${className}`}>
      <svg viewBox="0 0 16 16" width="12" height="12" fill="none" stroke="currentColor" strokeWidth="1.4">
        {icon}
      </svg>
      {label}
    </span>
  );
}
