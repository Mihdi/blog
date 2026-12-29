// Loads the client. Its version is handed on, so a new build is never mixed
// with an old one from the cache.
const v = new URL(import.meta.url).search;
const { default: init } = await import(`./client.js${v}`);
await init({ module_or_path: new URL(`./client_bg.wasm${v}`, import.meta.url) });
