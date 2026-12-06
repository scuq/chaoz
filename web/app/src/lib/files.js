// The files of the attachments in the browser (F051): one file for each attachment on OPFS,
// with the hash of its bytes as its name, outside the file pool of SQLite. The worker writes
// them, and each tab reads them.

const DIRECTORY = ".chaoz-files";

async function directory(create) {
  const root = await navigator.storage.getDirectory();
  return root.getDirectoryHandle(DIRECTORY, { create });
}

/// The hashes of the attachments with a file. A file with a different name is no attachment:
/// a write that did not end has the name `<hash>.part`.
export async function list() {
  const out = [];
  for await (const name of (await directory(true)).keys()) if (/^[0-9a-f]{64}$/.test(name)) out.push(name);
  return out;
}

/// Writes the file of an attachment. Only a worker can do this. The bytes go to a file with a
/// different name first, so that a stop of the browser leaves no attachment with a part of its
/// bytes.
export async function write(hash, bytes) {
  const dir = await directory(true);
  const part = await dir.getFileHandle(`${hash}.part`, { create: true });
  const access = await part.createSyncAccessHandle();
  try {
    access.truncate(0);
    access.write(bytes, { at: 0 });
    access.flush();
  } finally {
    access.close();
  }
  if (part.move) {
    // With the directory: Safari takes only this form.
    await part.move(dir, hash);
    return;
  }
  // A browser with no move for files: write the file under its name, then remove the part.
  const file = await dir.getFileHandle(hash, { create: true });
  const to = await file.createSyncAccessHandle();
  try {
    to.truncate(0);
    to.write(bytes, { at: 0 });
    to.flush();
  } finally {
    to.close();
  }
  await dir.removeEntry(`${hash}.part`);
}

/// The bytes of an attachment, or null with no file.
export async function read(hash) {
  try {
    const file = await (await (await directory(false)).getFileHandle(hash)).getFile();
    return new Uint8Array(await file.arrayBuffer());
  } catch {
    return null;
  }
}

const addresses = new Map();

/// An address of the page for the bytes of an attachment, for an image. Rejects if the browser
/// has no file for the hash.
export function address(hash) {
  if (!addresses.has(hash)) {
    const made = directory(false)
      .then((dir) => dir.getFileHandle(hash))
      .then((handle) => handle.getFile())
      .then((file) => URL.createObjectURL(file));
    // A file that comes later, for example with the sync, gets a new try.
    made.catch(() => addresses.delete(hash));
    addresses.set(hash, made);
  }
  return addresses.get(hash);
}
