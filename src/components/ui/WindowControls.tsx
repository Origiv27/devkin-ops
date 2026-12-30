import { useEffect, useState } from 'react';
import { Copy, Minus, Square, X } from 'lucide-react';
import { getCurrentWindow } from '@tauri-apps/api/window';
import './windowControls.css';

function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && ('__TAURI_INTERNALS__' in window || '__TAURI__' in window);
}

export default function WindowControls() {
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    if (!isTauriRuntime()) return undefined;

    document.documentElement.setAttribute('data-desktop-chrome', 'true');
    const appWindow = getCurrentWindow();

    const syncMaximized = () => {
      appWindow.isMaximized().then(setMaximized).catch(() => {});
    };

    syncMaximized();
    const unlisten = appWindow.onResized(() => {
      syncMaximized();
    });

    return () => {
      document.documentElement.removeAttribute('data-desktop-chrome');
      unlisten.then((fn) => fn()).catch(() => {});
    };
  }, []);

  if (!isTauriRuntime()) {
    return null;
  }

  const appWindow = getCurrentWindow();

  return (
    <div className="window-controls">
      <button
        type="button"
        className="window-control-btn"
        aria-label="Minimize"
        onClick={() => appWindow.minimize()}
      >
        <Minus size={14} />
      </button>
      <button
        type="button"
        className="window-control-btn"
        aria-label={maximized ? 'Restore' : 'Maximize'}
        onClick={() => appWindow.toggleMaximize()}
      >
        {maximized ? <Copy size={12} /> : <Square size={12} />}
      </button>
      <button
        type="button"
        className="window-control-btn window-control-close"
        aria-label="Close"
        onClick={() => appWindow.close()}
      >
        <X size={14} />
      </button>
    </div>
  );
}
