import { mount } from "svelte";
import App from "./App.svelte";
import { call } from "./lib/core";

mount(App, { target: document.getElementById("app")! });

// Smoke test of the desktop shell. When the shell says so, ask the core, check the
// answer and tell the shell to exit with the result.
call<boolean>("app.smoke")
  .catch(() => false)
  .then(async (smoke) => {
    if (!smoke) return;
    const ok = await call<{ ops: number; bytes: number }>("toolpath.roundtrip", { ops: 1000 })
      .then((answer) => answer.ops === 1000 && answer.bytes > 0)
      .catch(() => false);
    await call("app.exit", { code: ok ? 0 : 1 });
  });
