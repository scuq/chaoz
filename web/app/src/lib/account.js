// The sign-in of the web client as a device of its user (F054, ADR-028): the authorization code
// flow of OAuth 2.1 with PKCE. The client registers itself at the server, sends the user to the
// consent page of the server, and changes the code that comes back into tokens. The server
// lists the device on the account page, where the user can end its connection.

import { guide } from "./gate.js";

const KEY = "chaoz-sign-in";
const here = () => `${location.origin}/app/`;

const base64url = (bytes) => btoa(String.fromCharCode(...bytes)).replaceAll("+", "-").replaceAll("/", "_").replaceAll("=", "");
const random = () => base64url(crypto.getRandomValues(new Uint8Array(32)));

/// Registers this browser as a device and goes to the consent page of the server.
export async function beginSignIn() {
  const meta = await (await fetch("/.well-known/oauth-authorization-server")).json();
  const name = `chaoz web, ${guide(navigator.userAgent, navigator.maxTouchPoints).browser}`;
  const res = await fetch(meta.registration_endpoint, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ client_name: name, redirect_uris: [here()], token_endpoint_auth_method: "none" }),
  });
  if (res.status !== 201) throw new Error("the server refused the registration of the device");
  const client = await res.json();
  const verifier = random();
  const state = random();
  const challenge = base64url(new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(verifier))));
  sessionStorage.setItem(KEY, JSON.stringify({ client_id: client.client_id, verifier, state, token_endpoint: meta.token_endpoint, issuer: meta.issuer }));
  const url = new URL(meta.authorization_endpoint);
  url.search = new URLSearchParams({
    response_type: "code",
    client_id: client.client_id,
    redirect_uri: here(),
    code_challenge: challenge,
    code_challenge_method: "S256",
    scope: "account",
    state,
  });
  location.assign(url);
}

/// True if the page is the answer of the server to a sign-in.
export function signInAnswer() {
  const q = new URLSearchParams(location.search);
  return sessionStorage.getItem(KEY) !== null && (q.has("code") || q.has("error")) && q.has("state");
}

/// Changes the code of the address into tokens. Gives the account for the worker and the first
/// access token. The address loses the code.
export async function finishSignIn() {
  const q = new URLSearchParams(location.search);
  const saved = JSON.parse(sessionStorage.getItem(KEY));
  sessionStorage.removeItem(KEY);
  history.replaceState(null, "", here());
  if (q.get("state") !== saved.state) throw new Error("the answer of the server is not for this sign-in");
  if (q.has("error")) throw new Error(`the server or the user refused the sign-in: ${q.get("error")}`);
  if (q.has("iss") && q.get("iss") !== saved.issuer) throw new Error("the answer comes from a different server");
  const form = new URLSearchParams({ grant_type: "authorization_code", code: q.get("code"), client_id: saved.client_id, redirect_uri: here(), code_verifier: saved.verifier });
  const res = await fetch(saved.token_endpoint, { method: "POST", body: form });
  if (res.status !== 200) throw new Error("the server refused the code of the sign-in");
  const t = await res.json();
  const who = await fetch("/v1/account", { headers: { authorization: `Bearer ${t.access_token}` } });
  const user = who.status === 200 ? (await who.json()).name : "";
  return {
    account: { server: location.origin, user, client_id: saved.client_id, refresh: t.refresh_token },
    access: { token: t.access_token, expires_in: t.expires_in },
  };
}
