// Keeps the page itself, so that it opens at once, and shows notifications. Messages are never kept here.
const CACHE = "EDITION";
addEventListener("install", () => skipWaiting());
addEventListener("activate", (e) =>
  e.waitUntil(
    (async () => {
      for (const k of await caches.keys()) if (k != CACHE) await caches.delete(k);
      await clients.claim();
    })(),
  ),
);
addEventListener("fetch", (e) => {
  const u = new URL(e.request.url);
  if (e.request.method != "GET" || u.origin != location.origin) return;
  // these addresses carry the edition: what is kept can never be out of date
  if (u.searchParams.has("v") || u.pathname == "/inter.woff2")
    e.respondWith(
      (async () => {
        const c = await caches.open(CACHE),
          deja = await c.match(e.request);
        if (deja) return deja;
        const r = await fetch(e.request);
        if (r.ok) await c.put(e.request, r.clone());
        return r;
      })(),
    );
  // the page comes from the server, where a sign-in page may stand in front; the kept one is for when nothing answers
  else if (e.request.mode == "navigate" && u.pathname == "/")
    e.respondWith(
      (async () => {
        const c = await caches.open(CACHE);
        try {
          const r = await fetch(e.request);
          if (r.ok && !r.redirected) await c.put("/", r.clone());
          return r;
        } catch (x) {
          return (await c.match("/")) || Response.error();
        }
      })(),
    );
});
addEventListener("push", (e) =>
  e.waitUntil(
    (async () => {
      const d = e.data?.json() || {},
        vues = await clients.matchAll({ type: "window" });
      // already in front of the eyes. Safari wants a notification each time, whatever happens
      if (/Chrome|Firefox/.test(navigator.userAgent) && vues.some((c) => c.focused)) return;
      await registration.showNotification(d.title || "iMwassage", { body: d.body || "", icon: "/icon-192.png", data: { chat: d.chat } });
    })(),
  ),
);
addEventListener("notificationclick", (e) => {
  e.notification.close();
  const c = e.notification.data?.chat;
  e.waitUntil(
    (async () => {
      const [v] = await clients.matchAll({ type: "window" });
      if (!v) return clients.openWindow(c ? "/#chat=" + c : "/");
      await v.focus();
      if (c) v.postMessage({ chat: String(c) });
    })(),
  );
});
