import { BookOpen, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { Button } from "../components/controls";

const tips = [
  {
    topic: "Daily journal",
    title: "Start with one activity.",
    message: "Open Calendar, choose a date, and use Add activity. Give it a short title and add details when you’re ready.",
  },
  {
    topic: "Goals",
    title: "Make the first step small.",
    message: "Open Goals and create a goal. Add a milestone you can finish soon to make progress easier to track.",
  },
  {
    topic: "Backups",
    title: "Keep a local backup.",
    message: "Open Settings, then Backups and recovery. Choose Back up now to save a copy to a folder you select.",
  },
];

const welcome = {
  title: "A little help getting started.",
  message: "I’m Helen, your workspace guide. Pick a topic and I’ll show you a quick tip.",
};

export function HelenAssistant() {
  const [open, setOpen] = useState(false);
  const [selected, setSelected] = useState<number | null>(null);
  const launcher = useRef<HTMLButtonElement>(null);
  const closeButton = useRef<HTMLButtonElement>(null);
  const tip = selected === null ? welcome : tips[selected];

  useEffect(() => {
    if (open) closeButton.current?.focus();
  }, [open]);

  function dismiss() {
    setOpen(false);
    launcher.current?.focus();
  }

  return (
    <>
      <Button
        ref={launcher}
        variant="chrome"
        className="helen-launcher"
        aria-label="Helen"
        aria-controls="helen-assistant"
        aria-expanded={open}
        title="Helen workspace guide"
        onClick={() => setOpen(!open)}
      >
        <BookOpen size={17} aria-hidden="true" />
        <span>Helen</span>
      </Button>
      <aside
        id="helen-assistant"
        className="helen-stage"
        aria-label="Helen, your workspace guide"
        hidden={!open}
        onKeyDown={(event) => {
          if (event.key === "Escape") {
            event.stopPropagation();
            dismiss();
          }
        }}
      >
        <section className="helen-dialogue">
          <div className="helen-topline">
            <span>Helen</span>
            <Button ref={closeButton} variant="chrome" iconOnly aria-label="Close Helen" title="Close Helen" onClick={dismiss}>
              <X size={17} aria-hidden="true" />
            </Button>
          </div>
          <div aria-live="polite" aria-atomic="true">
            <div className="helen-copy" key={selected ?? "welcome"}>
              <h2>{tip.title}</h2>
              <p>{tip.message}</p>
            </div>
          </div>
          <div className="helen-topics" role="group" aria-label="Tip topics">
            {tips.map(({ topic }, index) => (
              <button type="button" key={topic} aria-pressed={selected === index} onClick={() => setSelected(index)}>
                {topic}
              </button>
            ))}
          </div>
        </section>
        {open && <img className="helen-portrait" src="/media/helen.webp" alt="" draggable={false} />}
      </aside>
    </>
  );
}
