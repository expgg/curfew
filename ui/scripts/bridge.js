/* ==========================================================================
   CURFEW // MODEL S-01 — Native Rust/wry IPC Bridge
   ========================================================================== */

(() => {
  'use strict';

  const Curfew = (window.Curfew = window.Curfew || {});

  Curfew.bridge = {
    isNative: typeof window.ipc !== 'undefined',

    send(action, payload = {}) {
      if (this.isNative && window.ipc && typeof window.ipc.postMessage === 'function') {
        window.ipc.postMessage(JSON.stringify({ action, ...payload }));
      }
    }
  };
})();
