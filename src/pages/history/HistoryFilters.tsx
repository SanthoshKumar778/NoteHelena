import { Search } from "lucide-react";
import { Button } from "../../components/controls";
import type { HistoryFilter, HistoryOptions, HistorySort, Tag } from "../../lib/history";

export const initialFilters: HistoryFilter = {
  search: "", start: null, end: null, category: null, completed: null, tagIds: [], sort: "newest",
};

export function TagChoices({ tags, selected, toggle }: { tags: Tag[]; selected: string[]; toggle: (id: string) => void }) {
  return tags.length ? (
    <div className="flex max-h-36 flex-wrap gap-1.5 overflow-y-auto p-1">
      {tags.map((tag) => (
        <label key={tag.id} className="inline-flex min-w-0 cursor-pointer items-center gap-1.5 rounded-control border border-rule bg-raised px-2 py-1 text-sm has-checked:border-accent has-checked:bg-wash">
          <input type="checkbox" checked={selected.includes(tag.id)} onChange={() => toggle(tag.id)} />
          <span className="wrap-anywhere">{tag.name}</span>
        </label>
      ))}
    </div>
  ) : <p className="text-sm text-muted">No tags yet. Create one in Manage tags.</p>;
}

export function HistoryFilters({ filter, options, onChange }: {
  filter: HistoryFilter; options: HistoryOptions; onChange: (filter: HistoryFilter) => void;
}) {
  const update = (patch: Partial<HistoryFilter>) => onChange({ ...filter, ...patch });
  const selectClass = "entry-field";
  return (
    <section aria-label="Search and filters" className="paper-panel space-y-3 p-4 @lg:p-5">
      <div className="flex flex-wrap items-end gap-2">
        <label className="min-w-0 grow text-sm font-medium">
          Search activities
          <span className="relative mt-1 block">
            <Search aria-hidden="true" size={16} className="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-muted" />
            <input type="search" maxLength={240} placeholder="Title, description, category or tag"
              value={filter.search} className="entry-field pl-9" onChange={(event) => update({ search: event.target.value })} />
          </span>
        </label>
        <Button disabled={!filter.search} onClick={() => update({ search: "" })}>Clear search</Button>
        <Button variant="ghost" onClick={() => onChange(initialFilters)}>Reset filters</Button>
      </div>
      <div className="journal-form-grid text-sm">
        <label className="grid min-w-0 gap-1">From
          <input type="date" min="0001-01-01" max="9998-12-31" value={filter.start ?? ""} className={selectClass}
            onChange={(event) => update({ start: event.target.value || null })} />
        </label>
        <label className="grid min-w-0 gap-1">Through
          <input type="date" min="0001-01-01" max="9998-12-31" value={filter.end ?? ""} className={selectClass}
            onChange={(event) => update({ end: event.target.value || null })} />
        </label>
        <label className="grid min-w-0 gap-1">Category
          <select value={JSON.stringify(filter.category)} className={selectClass}
            onChange={(event) => update({ category: JSON.parse(event.target.value) as string | null })}>
            <option value="null">All categories</option>
            {filter.category !== null && !options.categories.includes(filter.category) && (
              <option value={JSON.stringify(filter.category)}>{filter.category || "Uncategorized"}</option>
            )}
            {options.categories.map((category) => <option key={category} value={JSON.stringify(category)}>{category || "Uncategorized"}</option>)}
          </select>
        </label>
        <label className="grid min-w-0 gap-1">Status
          <select className={selectClass} value={filter.completed === null ? "" : String(filter.completed)}
            onChange={(event) => update({ completed: event.target.value === "" ? null : event.target.value === "true" })}>
            <option value="">All statuses</option><option value="true">Completed</option><option value="false">Pending</option>
          </select>
        </label>
        <label className="grid min-w-0 gap-1">Sort by
          <select value={filter.sort} className={selectClass} onChange={(event) => update({ sort: event.target.value as HistorySort })}>
            <option value="newest">Newest activity date</option><option value="oldest">Oldest activity date</option>
            <option value="title">Title A–Z</option><option value="edited">Recently edited</option>
          </select>
        </label>
      </div>
      <details className="chart-details border-t border-rule pt-2 text-sm" open={filter.tagIds.length > 0 ? true : undefined}>
        <summary className="cursor-pointer font-medium text-accent">Tags{filter.tagIds.length > 0 ? ` (${filter.tagIds.length} selected)` : ""}</summary>
        <p className="my-1 text-xs text-muted">Results must have every selected tag.</p>
        <TagChoices tags={options.tags} selected={filter.tagIds} toggle={(id) => update({
          tagIds: filter.tagIds.includes(id) ? filter.tagIds.filter((value) => value !== id) : [...filter.tagIds, id],
        })} />
      </details>
    </section>
  );
}
