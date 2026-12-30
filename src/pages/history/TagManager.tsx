import { useRef, useState, type FormEvent } from "react";
import { Button } from "../../components/controls";
import { deleteTag, saveTag, type Tag } from "../../lib/history";
import type { useMutation } from "../../lib/useMutation";

export function TagManager({ tags, mutation, onDeleted }: {
  tags: Tag[]; mutation: ReturnType<typeof useMutation>; onDeleted: (id: string) => void;
}) {
  const [renaming, setRenaming] = useState<Tag>();
  const [removing, setRemoving] = useState<Tag>();
  const [name, setName] = useState("");
  const draft = useRef<string | null>(null);
  const { busy, error, run } = mutation;

  function begin(tag?: Tag) {
    draft.current = null;
    setRenaming(tag);
    setName(tag?.name ?? "");
  }

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    draft.current ??= crypto.randomUUID();
    if (await run(() => saveTag({ id: renaming?.id ?? draft.current!, name }, !renaming))) begin();
  }

  return (
    <details className="chart-details paper-panel p-4">
      <summary className="cursor-pointer font-medium text-accent">Manage tags</summary>
      <form className="mt-3 flex flex-wrap items-end gap-2" aria-label={renaming ? "Rename tag" : "Create tag"} onSubmit={submit}>
        <label className="grid min-w-0 grow gap-1 text-sm">
          {renaming ? "New tag name" : "Tag name"}
          <input className="entry-field" value={name} onChange={(event) => setName(event.target.value)} required maxLength={64} />
        </label>
        <Button type="submit" variant="primary" disabled={busy}>{renaming ? "Save tag name" : "Create tag"}</Button>
        {renaming && <Button disabled={busy} onClick={() => begin()}>Cancel rename</Button>}
      </form>
      {error && <p role="alert" className="inline-alert mt-2">{error}</p>}
      {removing && <div role="group" aria-label="Confirm tag deletion" className="inline-alert mt-3 flex flex-wrap items-center gap-2">
        <p className="grow wrap-anywhere">Delete “{removing.name}” and remove it from activities?</p>
        <Button variant="danger" disabled={busy} onClick={async () => {
          if (await run(() => deleteTag(removing.id))) {
            onDeleted(removing.id);
            if (renaming?.id === removing.id) begin();
            setRemoving(undefined);
          }
        }}>Confirm delete tag</Button>
        <Button disabled={busy} onClick={() => setRemoving(undefined)}>Cancel</Button>
      </div>}
      {tags.length ? <ul className="mt-3 max-h-52 divide-y divide-rule overflow-y-auto">
        {tags.map((tag) => <li key={tag.id} className="flex flex-wrap items-center justify-between gap-2 py-1">
          <span className="min-w-0 text-sm font-medium wrap-anywhere">{tag.name}</span>
          <div className="flex flex-wrap gap-1">
            <Button variant="ghost" aria-label={`Rename tag ${tag.name}`} disabled={busy} onClick={() => begin(tag)}>Rename</Button>
            <Button variant="ghost" aria-label={`Delete tag ${tag.name}`} disabled={busy} onClick={() => setRemoving(tag)}>Delete</Button>
          </div>
        </li>)}
      </ul> : <p className="mt-3 text-sm text-muted">Tags help you find related activities across dates and categories.</p>}
    </details>
  );
}
