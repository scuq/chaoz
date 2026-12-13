// The sync of the web client, in the worker (F054). The steps of a sync are in the core, the
// same as in the app. This module gives them the requests with the token of the device, keeps
// the sign-in, and decides when a sync runs: at the start, after a change of the store, when
// the server says that a different device changed something, and when the network comes back.

import * as files from "./files.js";

// The sign-in of this device: a file on OPFS, as the keychain of the app. Its refresh token is
// a secret. A page script of this origin can read it, and the policy of the page allows only
// the scripts of the server.
const VAULT = ".chaoz-account";
// A new access token this long before the old one ends.
const MARGIN = 30_000;
const AFTER_CHANGE = 1000;
const AGAIN_AFTER_ERROR = 15_000;
const LIVE_AGAIN = 5000;

let core = null;
let post = () => {};
let account = null; // { server, user, client_id, refresh }
let access = null; // { token, until }
let running = null;
let wanted = false;
let timer = 0;
let live = null;
let stopped = false;
let state = { signedIn: false, user: "", phase: "off", step: "", done: 0, of: 0, pending: false, full: false, waiting: [], usage: null, last: 0, problem: "" };

function show(change) {
  state = { ...state, ...change };
  post({ event: "sync", state });
}

async function vaultFile(create) {
  const root = await navigator.storage.getDirectory();
  return root.getFileHandle(VAULT, { create });
}

async function vaultRead() {
  try {
    const file = await (await vaultFile(false)).getFile();
    return JSON.parse(await file.text());
  } catch {
    return null;
  }
}

async function vaultWrite(value) {
  if (!value) {
    const root = await navigator.storage.getDirectory();
    await root.removeEntry(VAULT).catch(() => {});
    return;
  }
  const handle = await (await vaultFile(true)).createSyncAccessHandle();
  try {
    const bytes = new TextEncoder().encode(JSON.stringify(value));
    handle.truncate(0);
    handle.write(bytes, { at: 0 });
    handle.flush();
  } finally {
    handle.close();
  }
}

class SignInAgain extends Error {}

/// A valid access token. A refresh gives a new refresh token, which goes to the file at once:
/// the server ends the connection when an old refresh token comes again.
async function token() {
  if (access && Date.now() + MARGIN < access.until) return access.token;
  // One refresh at a time: the sync and the live channel can ask at the same moment, and a
  // second request with the same refresh token would end the connection.
  refreshing ??= refresh().finally(() => (refreshing = null));
  return refreshing;
}

let refreshing = null;

async function refresh() {
  const form = new URLSearchParams({ grant_type: "refresh_token", refresh_token: account.refresh, client_id: account.client_id });
  const res = await fetch(`${account.server}/oauth/token`, { method: "POST", body: form });
  if (res.status === 400 || res.status === 401) throw new SignInAgain("the server does not know this device any more");
  if (res.status !== 200) throw new Error(`the server answered ${res.status}: no new token`);
  const t = await res.json();
  account = { ...account, refresh: t.refresh_token };
  await vaultWrite(account);
  access = { token: t.access_token, until: Date.now() + t.expires_in * 1000 };
  return access.token;
}

/// One request with the token of the device. An answer 401 gets one new token and one more try.
async function request(method, path, body) {
  for (const again of [true, false]) {
    const headers = { authorization: `Bearer ${await token()}` };
    if (method === "POST") headers["content-type"] = "application/vnd.chaoz.batch";
    if (method === "PUT") headers["content-type"] = "application/octet-stream";
    const res = await fetch(account.server + path, { method, headers, body: body ?? undefined, cache: "no-store" });
    if (res.status === 401 && again) {
      access = null;
      continue;
    }
    if (res.status === 401) throw new SignInAgain("the server refused the token");
    return { status: res.status, total: Number(res.headers.get("x-chaoz-total")) || 0, body: new Uint8Array(await res.arrayBuffer()) };
  }
}

/// Writes the attachments that the sync got to their files.
async function writeStaged() {
  for (const [hash, data] of core.take_staged()) {
    try {
      await files.write(hash, data);
    } catch {
      core.forget_attachment(hash);
    }
  }
}

async function once() {
  show({ phase: "syncing", step: "", done: 0, of: 0, problem: "" });
  core.sync_resume();
  try {
    const report = await core.sync(
      account.server,
      request,
      (hash) => files.read(hash),
      (step, done, of) => show({ step, done, of }),
    );
    await writeStaged();
    if (report.changed.length || report.refused.length) post({ event: "store-changed" });
    // The server refused changes of a note that the user can only read: the store took them
    // back, and the user must see that (F057).
    if (report.refused.length) post({ event: "refused", notes: report.refused });
    show({ phase: "idle", step: "", pending: core.sync_pending(account.server), full: report.full, waiting: report.waiting, usage: report.usage ?? state.usage, last: Date.now() });
    return true;
  } catch (e) {
    await writeStaged().catch(() => {});
    if (stopped) return false;
    if (e instanceof SignInAgain) {
      show({ phase: "signin", problem: e.message });
      return false;
    }
    // No network, or the server is not there: the changes wait on the device.
    const offline = e instanceof TypeError || !navigator.onLine;
    show({ phase: offline ? "offline" : "error", problem: offline ? "" : String(e.message ?? e), pending: safePending() });
    return false;
  }
}

function safePending() {
  try {
    return core.sync_pending(account.server);
  } catch {
    return state.pending;
  }
}

/// Asks for a sync after `delay` ms. One sync runs at a time, and a request during a sync gives
/// one more sync after it.
export function kick(delay = 0) {
  if (!account || stopped || state.phase === "signin") return;
  clearTimeout(timer);
  timer = setTimeout(async () => {
    if (running) {
      wanted = true;
      return;
    }
    running = once();
    const fine = await running;
    running = null;
    if (wanted) {
      wanted = false;
      kick(0);
    } else if (!fine && state.phase !== "signin") {
      kick(AGAIN_AFTER_ERROR);
    }
  }, delay);
}

/// The live channel: the server says when a different device changed a note of the user.
async function listen() {
  while (account && !stopped && state.phase !== "signin") {
    const stop = new AbortController();
    live = stop;
    try {
      const res = await fetch(`${account.server}/v1/live/events`, { headers: { authorization: `Bearer ${await token()}` }, signal: stop.signal, cache: "no-store" });
      if (res.status === 200) {
        const reader = res.body.pipeThrough(new TextDecoderStream()).getReader();
        let rest = "";
        let event = "";
        for (;;) {
          const { value, done } = await reader.read();
          if (done) break;
          const lines = (rest + value).split("\n");
          rest = lines.pop();
          for (const line of lines) {
            if (line.startsWith("event:")) event = line.slice(6).trim();
            else if (line.startsWith("data:") && event === "change") kick(0);
          }
        }
      } else if (res.status === 401) {
        access = null;
      }
    } catch (e) {
      if (e instanceof SignInAgain) return show({ phase: "signin", problem: e.message });
    }
    live = null;
    if (stopped) return;
    await new Promise((ok) => setTimeout(ok, LIVE_AGAIN));
  }
}

function begin() {
  show({ signedIn: true, user: account.user, phase: "idle", pending: safePending() });
  kick(0);
  listen();
}

/// Starts the sync of this worker, if the device has a sign-in.
export async function start(theCore, thePost) {
  core = theCore;
  post = thePost;
  stopped = false;
  addEventListener("online", () => kick(0));
  account = await vaultRead();
  if (account) begin();
  else show({ signedIn: false, phase: "off" });
}

/// The store changed on this device: a sync soon.
export function changed() {
  if (!account) return;
  if (!state.pending) show({ pending: true });
  kick(AFTER_CHANGE);
}

/// The page finished a sign-in: the account, and its first access token.
export async function signIn(next, first) {
  account = next;
  access = first ? { token: first.token, until: Date.now() + first.expires_in * 1000 } : null;
  await vaultWrite(account);
  begin();
  return state;
}

/// Ends the connection on the server and forgets the sign-in. The notes stay on the device,
/// or go with `removeNotes`.
export async function signOut(removeNotes) {
  if (!account) return state;
  const old = account;
  live?.abort();
  clearTimeout(timer);
  core.sync_stop();
  await running?.catch(() => {});
  // The server can be unreachable: the device forgets the connection all the same.
  await fetch(`${old.server}/oauth/revoke`, { method: "POST", body: new URLSearchParams({ token: old.refresh, client_id: old.client_id }) }).catch(() => {});
  account = null;
  access = null;
  await vaultWrite(null);
  core.sync_signed_out(old.server, !!removeNotes);
  if (removeNotes) post({ event: "store-changed" });
  show({ signedIn: false, user: "", phase: "off", pending: false, full: false, waiting: [], usage: null, problem: "" });
  return state;
}

/// Gets one large attachment that the sync left for later.
export async function attachment(note, hash) {
  if (!account) return false;
  const got = await core.sync_attachment(account.server, note, hash, request);
  await writeStaged();
  return got;
}

export const current = () => state;

/// A request with a JSON body or none, for the shares and the versions. Gives { status, json,
/// body }.
async function json(method, path, value) {
  if (!account) throw new Error("sign in to the server first");
  for (const again of [true, false]) {
    const headers = { authorization: `Bearer ${await token()}` };
    if (value !== undefined) headers["content-type"] = "application/json";
    const res = await fetch(account.server + path, { method, headers, body: value === undefined ? undefined : JSON.stringify(value), cache: "no-store" });
    if (res.status === 401 && again) {
      access = null;
      continue;
    }
    const body = new Uint8Array(await res.arrayBuffer());
    let parsed = null;
    try {
      parsed = JSON.parse(new TextDecoder().decode(body));
    } catch {}
    if (res.status >= 400) throw new Error(parsed?.reason || parsed?.error_description || `the server answered ${res.status}`);
    return { status: res.status, json: parsed, body };
  }
}

const enc = encodeURIComponent;

/// The owner, the role of the user, and the members of a note: { owner, role, members }.
export async function shareInfo(note) {
  return (await json("GET", `/v1/shares/${note}`)).json;
}

/// Shares a note with a user, or changes the role: read or write. The marks come with a sync.
export async function share(note, user, role) {
  await json("PUT", `/v1/shares/${note}/members/${enc(user)}`, { role });
  kick(0);
  return shareInfo(note);
}

export async function unshare(note, user) {
  await json("DELETE", `/v1/shares/${note}/members/${enc(user)}`);
  kick(0);
  return shareInfo(note);
}

/// Leaves a note that a different user shares: the server removes the user, and the store
/// drops its copy.
export async function leave(note) {
  await json("DELETE", `/v1/shares/${note}/members/${enc(account.user)}`);
  core.sync_left(account.server, note);
  post({ event: "store-changed" });
}

/// The versions of a note on the server, the newest first: { seq, at_ms, author, agent, summary }.
export async function versions(note) {
  return (await json("GET", `/v1/sync/notes/${note}/versions`)).json.versions;
}

const contents = new Map();

async function versionBytes(note, seq) {
  const key = `${note}/${seq}`;
  if (!contents.has(key)) contents.set(key, (await json("GET", `/v1/sync/notes/${note}/versions/${seq}`)).body);
  return contents.get(key);
}

/// One version as Markdown, and the lines of the change from it to the note now.
export async function version(note, seq) {
  const markdown = core.version_markdown(await versionBytes(note, seq));
  const now = core.note_markdown(note);
  return { markdown, now, diff: core.diff(markdown, now) };
}

/// Makes the note equal to a version. The next sync sends the change.
export async function restore(note, seq) {
  core.restore_version(await versionBytes(note, seq));
  post({ event: "store-changed" });
  changed();
}

/// Save Version: the note as the server has it now becomes a version. Gives its number, or
/// null if the note did not change after the last version.
export async function saveVersion(note) {
  // The changes of this device first.
  kick(0);
  await new Promise((ok) => setTimeout(ok, 0));
  while (running) await running;
  const answer = (await json("POST", `/v1/sync/notes/${note}/versions`)).json;
  return answer?.new ? answer.seq : null;
}

/// Export as PDF (F095): the server typesets the note as it has it, so the changes of this device
/// go first. Gives the bytes of the PDF.
export async function pdf(note) {
  kick(0);
  await new Promise((ok) => setTimeout(ok, 0));
  while (running) await running;
  return (await json("GET", `/v1/sync/notes/${note}/pdf`)).body;
}

// ---------- AI endpoints (F064, ADR-030), as Settings › AI Endpoints of the app ----------

/// The address of the server of the account, or "".
export const server = () => account?.server ?? "";

/// The MCP endpoints of the user: [{ id, name, url, scope, tag, notes, shared, write, create,
/// ends_ms, enabled, has_token, created_ms }].
export async function endpoints() {
  return (await json("GET", "/v1/endpoints")).json.endpoints;
}

/// A new endpoint. The server gives it only the rights of the body: a new endpoint reads only.
export async function createEndpoint(spec) {
  return (await json("POST", "/v1/endpoints", spec)).json;
}

/// Changes an endpoint: { enabled }, the rights, or the scope.
export async function changeEndpoint(id, change) {
  return (await json("PATCH", `/v1/endpoints/${enc(id)}`, change)).json;
}

/// Deletes an endpoint: each agent of it loses its access at once.
export async function deleteEndpoint(id) {
  await json("DELETE", `/v1/endpoints/${enc(id)}`);
}

/// A new long token of an endpoint, for an agent that cannot sign in. It stops the old one.
export async function endpointToken(id) {
  return (await json("POST", `/v1/endpoints/${enc(id)}/token`)).json.token;
}

/// Stops the long token of an endpoint.
export async function dropEndpointToken(id) {
  await json("DELETE", `/v1/endpoints/${enc(id)}/token`);
}

/// The calls of the agents of an endpoint, the newest first: [{ at_ms, tool, note }].
export async function endpointLog(id) {
  return (await json("GET", `/v1/endpoints/${enc(id)}/log`)).json.calls;
}

/// The worker closes: the sync that runs ends before its next request.
export async function stop() {
  stopped = true;
  clearTimeout(timer);
  live?.abort();
  core?.sync_stop();
  await running?.catch(() => {});
}
