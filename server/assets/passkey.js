// The passkey steps of the sign-in pages. A button with the attribute data-passkey starts one:
// "register" makes an account, "login" signs in, "add" adds a passkey to the account.
(function () {
  "use strict";
  const status = document.getElementById("passkey-status");
  const meta = document.querySelector('meta[name="csrf"]');

  function say(text) {
    if (status) status.textContent = text;
  }

  async function post(path, body) {
    const headers = { "content-type": "application/json" };
    if (meta) headers["x-csrf"] = meta.content;
    const res = await fetch(path, { method: "POST", headers, body: JSON.stringify(body), credentials: "same-origin" });
    const data = await res.json().catch(() => ({}));
    if (!res.ok) throw new Error(data.error || "The server refused the request.");
    return data;
  }

  async function create(prefix, fields) {
    const start = await post(prefix + "/start", fields);
    const options = PublicKeyCredential.parseCreationOptionsFromJSON(start.options.publicKey);
    const credential = await navigator.credentials.create({ publicKey: options });
    return post(prefix + "/finish", { id: start.id, credential: credential.toJSON() });
  }

  async function login(next) {
    const start = await post("/login/passkey/start", {});
    const options = PublicKeyCredential.parseRequestOptionsFromJSON(start.options.publicKey);
    const credential = await navigator.credentials.get({ publicKey: options });
    return post("/login/passkey/finish", { id: start.id, credential: credential.toJSON(), next });
  }

  // The recovery codes show one time: the page of the form gives way to them.
  function showCodes(result) {
    const main = document.querySelector("main");
    main.textContent = "";
    const add = (tag, text) => {
      const el = document.createElement(tag);
      el.textContent = text;
      main.appendChild(el);
      return el;
    };
    add("h1", "Keep your recovery codes");
    add("p", "Each code signs you in one time if you lose your passkey. The server shows the codes only now.");
    const list = add("ul", "");
    list.className = "codes";
    for (const code of result.recovery_codes) {
      const item = document.createElement("li");
      item.textContent = code;
      list.appendChild(item);
    }
    const link = add("a", "Continue to your account");
    link.href = result.redirect;
  }

  for (const button of document.querySelectorAll("[data-passkey]")) {
    if (!window.PublicKeyCredential || !PublicKeyCredential.parseCreationOptionsFromJSON) {
      button.disabled = true;
      say("This browser has no passkeys, or it is too old for this page.");
      continue;
    }
    button.addEventListener("click", async (event) => {
      event.preventDefault();
      const form = button.closest("form");
      const field = (name) => (form && form.elements[name] ? form.elements[name].value : "");
      say("Follow the steps of your browser.");
      try {
        const kind = button.dataset.passkey;
        if (kind === "register") {
          showCodes(await create("/register/passkey", { name: field("name"), invite: field("invite") }));
        } else if (kind === "add") {
          await create("/account/passkey", {});
          location.reload();
        } else {
          location.assign((await login(field("next"))).redirect);
        }
      } catch (error) {
        say(error.name === "NotAllowedError" ? "The passkey step did not finish. Try again." : error.message);
      }
    });
  }
})();
