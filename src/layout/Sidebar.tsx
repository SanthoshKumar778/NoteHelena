import { Sprout } from "lucide-react";
import { Tooltip } from "../components/controls";
import { navigation, type PageId } from "./navigation";

export function Sidebar({ activePage, collapsed }: { activePage: PageId; collapsed: boolean }) {
  return (
    <aside id="app-sidebar" className={`relative z-20 flex shrink-0 flex-col bg-rail text-rail-text ${collapsed ? "w-16" : "w-52 xl:w-58"}`}>
      <a href="#dashboard" aria-label="NoteHelena home" className={`flex h-16 shrink-0 items-center gap-3 ${collapsed ? "justify-center" : "px-5"}`}>
        <span className="grid size-9 shrink-0 place-items-center rounded-control bg-rail-selected text-rail-text">
          <Sprout aria-hidden="true" size={22} strokeWidth={1.7} />
        </span>
        {!collapsed && <span className="font-display text-[1.35rem] tracking-tight">NoteHelena</span>}
      </a>

      <nav aria-label="Main navigation" className="flex flex-1 flex-col gap-1 px-2 py-3">
        {navigation.map(({ id, title, icon: Icon }) => {
          const active = activePage === id;
          const link = (
            <a
              href={`#${id}`}
              aria-label={collapsed ? title : undefined}
              aria-current={active ? "page" : undefined}
              className={[
                "rail-action flex h-10 w-full items-center gap-3 rounded-control text-sm font-medium",
                collapsed ? "justify-center" : "px-3",
                active ? "bg-rail-selected text-rail-text" : "",
              ].join(" ")}
            >
              <Icon aria-hidden="true" size={18} strokeWidth={1.75} />
              {!collapsed && title}
            </a>
          );
          return (
            <div key={id} className={id === "settings" ? "mt-auto pt-2" : undefined}>
              {collapsed ? <div className="[&>span]:w-full"><Tooltip label={title} placement="right">{link}</Tooltip></div> : link}
            </div>
          );
        })}
      </nav>
    </aside>
  );
}
