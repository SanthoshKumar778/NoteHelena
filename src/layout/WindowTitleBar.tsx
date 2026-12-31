import { getCurrentWindow } from "@tauri-apps/api/window";
import { Copy, Minus, Sprout, Square, X } from "lucide-react";
import { useEffect, useState } from "react";

export function WindowTitleBar({ title }: { title: string }) {
  const [desktopWindow] = useState(getCurrentWindow);
  const [maximized, setMaximized] = useState(true);
  const [controlError, setControlError] = useState(false);

  useEffect(() => {
    let active = true;
    function refreshMaximized() {
      void desktopWindow.isMaximized().then((value) => {
        if (active) setMaximized(value);
      }).catch(() => {});
    }
    refreshMaximized();
    window.addEventListener("resize", refreshMaximized);
    return () => {
      active = false;
      window.removeEventListener("resize", refreshMaximized);
    };
  }, [desktopWindow]);

  function run(action: Promise<void>) {
    setControlError(false);
    void action.catch(() => setControlError(true));
  }

  const sizeLabel = maximized ? "Restore window size" : "Maximize window";
  const SizeIcon = maximized ? Copy : Square;

  return (
    <div className="window-titlebar">
      <div className="window-titlebar-drag" data-tauri-drag-region="deep">
        <Sprout size={15} aria-hidden="true" />
        <span className="truncate">{title}</span>
      </div>
      {controlError && <span className="window-control-error" role="alert">Window action failed. Try again.</span>}
      <div className="window-controls" role="group" aria-label="Window controls">
        <button type="button" title="Minimize window" aria-label="Minimize window" onClick={() => run(desktopWindow.minimize())}>
          <Minus size={15} aria-hidden="true" />
        </button>
        <button type="button" title={sizeLabel} aria-label={sizeLabel} onClick={() => run(desktopWindow.toggleMaximize())}>
          <SizeIcon size={13} aria-hidden="true" />
        </button>
        <button type="button" title="Close window" aria-label="Close window" onClick={() => run(desktopWindow.close())}>
          <X size={16} aria-hidden="true" />
        </button>
      </div>
    </div>
  );
}
