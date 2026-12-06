// Saves the changes of the editor in the store, in their order (F053).
//
// Each change goes to the store as one splice. If a splice fails, for example because the tab
// with the store went away during the call, the store can have the change or not. Then the
// saver sends the full text of the editor, which gives the same text in both cases, and goes
// on with splices.

/// `call` calls the store. `status(text)` gets "saved", "saving", or "not saved".
export function saver(call, status = () => {}) {
  let chain = Promise.resolve();
  let pending = 0;
  let pushed = 0; // the number of the last change that the editor gave
  let inText = 0; // the changes up to this number are in a full text that the store has

  /// Saves the changes [{ at, delete, insert }] of the note `id`. `text()` gives the full text
  /// of the editor now.
  function push(id, changes, text) {
    pending += 1;
    const number = ++pushed;
    status("saving");
    chain = chain.then(async () => {
      // A full text that went to the store later has this change.
      if (number <= inText) {
        pending -= 1;
        if (pending === 0) status("saved");
        return;
      }
      try {
        for (const c of changes) await call("save", id, c.at, c.delete, c.insert);
      } catch {
        // Not known if the store has the change: the full text, up to three tries. The text
        // of now has each change that the editor gave until now.
        let done = false;
        for (let i = 0; i < 3 && !done; i++) {
          const through = pushed;
          done = await call("setText", id, text()).then(
            () => true,
            () => false,
          );
          if (done) inText = through;
        }
        if (!done) {
          pending -= 1;
          status("not saved");
          return;
        }
      }
      pending -= 1;
      if (pending === 0) status("saved");
    });
    return chain;
  }

  return { push, idle: () => chain };
}
