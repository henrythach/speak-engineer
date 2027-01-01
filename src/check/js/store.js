// What claude.use("db") gives a page, as far as the template uses it
window.saved = JSON.parse(sessionStorage.saved || "{}"); window.claude = {use: async () => ({collection: path => {
  let tell; const snap = () => ({metadata: {fromCache: false}, docs: Object.entries(saved).map(([id, d]) => ({id, data: () => d}))});
  const done = () => { sessionStorage.saved = JSON.stringify(saved); window.path = path; tell(snap()); };
  return {doc: id => ({set: async d => { saved[id] = d; done(); }, delete: async () => { delete saved[id]; done(); }}), onSnapshot: next => { tell = next; setTimeout(() => next(snap()), 50); }};
}})};
