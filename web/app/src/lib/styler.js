// The Markdown styler of both clients: style names for ranges of one line. The Mac app shows
// the same editor (ADR-041, ADR-042). It is for the display only. It reads one line and knows
// only whether the line is in a code block, which the editor tells it (`fences` and
// `indentedCode` of editor.js). Positions are in UTF-16 units, as in a JavaScript string.
//
// The style names: heading1 to heading6, strong, emphasis, strikethrough, code, codeBlock,
// fence, quote, listMark, task, taskDone, doneText, link, tag, tableRow, tableRule, rule, and
// syntax for a Markdown character.

const SP = 32, HASH = 35, STAR = 42, PLUS = 43, DASH = 45, DOT = 46, GT = 62, LB = 91;
const BS = 92, RB = 93, UNDER = 95, BT = 96, LP = 40, RP = 41, TILDE = 126, X = 120, XX = 88;
const PIPE = 124, COLON = 58, TAB = 9, AT = 64;

const isSpace = (ch) => ch === SP || ch === TAB;
const isAlnum = (ch) => (ch >= 48 && ch <= 57) || (ch >= 65 && ch <= 90) || (ch >= 97 && ch <= 122) || ch > 127;
// A colour code after "#": 6 or 8 hex digits (#E05252), or 3 or 4 with a letter (#fff, not
// #2027). Not a tag (ADR-046); the same rule as markdown.rs `is_colour`.
export const isColour = (w) => /^(?:[0-9a-f]{6}|[0-9a-f]{8}|(?=[0-9]*[a-f])[0-9a-f]{3,4})$/i.test(w);
const isPunct = (ch) => (ch >= 33 && ch <= 47) || (ch >= 58 && ch <= 64) || (ch >= 91 && ch <= 96) || (ch >= 123 && ch <= 126);

/// The position of the "|" that starts a table line (after up to three spaces), or -1.
function tableStart(s) {
  let i = 0;
  while (i < 3 && i < s.length && s.charCodeAt(i) === SP) i++;
  return i < s.length && s.charCodeAt(i) === PIPE ? i : -1;
}

/// True if the line from `i` has only "|", "-", ":", and spaces, with at least one "-".
function isTableRule(s, i) {
  let dash = false;
  for (let k = i; k < s.length; k++) {
    const ch = s.charCodeAt(k);
    if (ch === DASH) dash = true;
    else if (ch !== PIPE && ch !== COLON && ch !== SP && ch !== TAB) return false;
  }
  return dash;
}

/// The fence of a line: up to three spaces, then three or more ``` or ~~~. Gives `{ ch, len,
/// rest }` (the character, the length of the run, the text after it), or null. A ``` fence has
/// no backtick in its info text.
export function fenceMark(s) {
  let i = 0;
  while (i < 3 && i < s.length && s.charCodeAt(i) === SP) i++;
  const ch = s.charCodeAt(i);
  if (ch !== BT && ch !== TILDE) return null;
  let k = i;
  while (k < s.length && s.charCodeAt(k) === ch) k++;
  if (k - i < 3) return null;
  const rest = s.slice(k);
  if (ch === BT && rest.includes("`")) return null;
  return { ch, len: k - i, rest };
}

/// True if the line looks like a fence. Whether it opens or closes a block, or is text in a
/// block, comes from `fences`.
export const isFence = (s) => fenceMark(s) !== null;

/// True if the line from `i` is a horizontal rule: three or more "-", "*" or "_" of one kind,
/// with spaces between them and nothing else.
export function isRule(s, i = 0) {
  let k = i;
  while (k - i < 3 && k < s.length && s.charCodeAt(k) === SP) k++;
  const ch = s.charCodeAt(k);
  if (ch !== DASH && ch !== STAR && ch !== UNDER) return false;
  let count = 0;
  for (; k < s.length; k++) {
    const c = s.charCodeAt(k);
    if (c === ch) count++;
    else if (!isSpace(c)) return false;
  }
  return count >= 3;
}

/// Calls `emit(from, to, name)` for each styled run of one line, without its line end. Later
/// runs go over earlier ones: the line styles first, then the inline styles, then the Markdown
/// characters.
export function style(s, inCode, emit, fence = isFence(s)) {
  const n = s.length;
  if (n === 0) return;
  if (fence) return emit(0, n, "fence");
  if (inCode) return emit(0, n, "codeBlock");
  const t = tableStart(s);
  if (t >= 0) {
    if (isTableRule(s, t)) {
      emit(0, n, "tableRule");
      emit(t, n, "syntax");
      return;
    }
    emit(0, n, "tableRow");
    let k = t;
    let cell = t + 1;
    while (k < n) {
      const ch = s.charCodeAt(k);
      if (ch === BS && k + 1 < n) {
        k += 2;
        continue;
      }
      if (ch === BT) {
        k = skipCode(s, k, n);
        continue;
      }
      if (ch === PIPE) {
        if (k > cell) inline(s, cell, k, emit);
        emit(k, k + 1, "syntax");
        cell = k + 1;
      }
      k += 1;
    }
    if (cell < n) inline(s, cell, n, emit);
    return;
  }
  let p = 0;
  let quoted = false;
  for (;;) {
    let i = p;
    while (i < n && i - p < 3 && s.charCodeAt(i) === SP) i++;
    if (!(i < n && s.charCodeAt(i) === GT)) break;
    if (!quoted) {
      emit(0, n, "quote");
      quoted = true;
    }
    let e = i + 1;
    if (e < n && s.charCodeAt(e) === SP) e++;
    emit(i, e, "syntax");
    p = e;
  }
  if (isRule(s, p)) {
    emit(0, n, "rule");
    emit(p, n, "syntax");
    return;
  }
  let i = p;
  while (i < n && s.charCodeAt(i) === SP) i++;
  if (i - p <= 3) {
    let h = 0;
    while (i + h < n && h < 7 && s.charCodeAt(i + h) === HASH) h++;
    if (h >= 1 && h <= 6 && (i + h === n || s.charCodeAt(i + h) === SP)) {
      const e = Math.min(n, i + h + 1);
      emit(p, n, `heading${h}`);
      emit(i, e, "syntax");
      inline(s, e, n, emit);
      return;
    }
  }
  let mark = -1;
  const c0 = s.charCodeAt(i);
  if (i + 1 < n && (c0 === DASH || c0 === STAR || c0 === PLUS) && s.charCodeAt(i + 1) === SP) {
    mark = i + 2;
  } else {
    let d = i;
    while (d < n && d - i < 9 && s.charCodeAt(d) >= 48 && s.charCodeAt(d) <= 57) d++;
    if (d > i && d + 1 < n && (s.charCodeAt(d) === DOT || s.charCodeAt(d) === RP) && s.charCodeAt(d + 1) === SP) mark = d + 2;
  }
  let start = p;
  if (mark > 0) {
    emit(i, mark, "listMark");
    start = mark;
    const m = mark;
    const box = s.charCodeAt(m + 1);
    if (m + 3 < n && s.charCodeAt(m) === LB && s.charCodeAt(m + 2) === RB && s.charCodeAt(m + 3) === SP && (box === SP || box === X || box === XX)) {
      const done = box !== SP;
      emit(m, m + 3, done ? "taskDone" : "task");
      start = m + 4;
      if (done && start < n) emit(start, n, "doneText");
    }
  }
  inline(s, start, n, emit);
}

/// The runs of one line: [from, to, name]. `fence` is true for a line that opens or closes a
/// code block; by default each line that looks like a fence.
export function runs(line, inCode = false, fence = undefined) {
  const out = [];
  style(line, inCode, (from, to, name) => out.push([from, to, name]), fence);
  return out;
}

function inline(s, from, to, emit) {
  let i = from;
  while (i < to) {
    const ch = s.charCodeAt(i);
    if (ch === BS && i + 1 < to && isPunct(s.charCodeAt(i + 1))) {
      i += 2;
    } else if (ch === BT) {
      i = codeSpan(s, i, to, emit);
    } else if (ch === STAR || ch === UNDER || ch === TILDE) {
      i = delimited(s, i, to, emit);
    } else if (ch === LB) {
      i = link(s, i, to, emit);
    } else if (ch === AT && (i === 0 || isSpace(s.charCodeAt(i - 1))) && reminderAt(s, i, to) > i) {
      // A reminder @YYYY-MM-DD [HH:MM] of a task (F106), as markdown.rs `find_reminder`.
      const j = reminderAt(s, i, to);
      emit(i, j, "due");
      i = j;
    } else if (ch === AT && (i === 0 || isSpace(s.charCodeAt(i - 1))) && s.startsWith("@ai", i) && (i + 3 === to || isSpace(s.charCodeAt(i + 3)))) {
      // The mark of an AI todo (ADR-047), as markdown.rs `starts_with_ai`.
      emit(i, i + 3, "ai");
      i += 3;
    } else if (ch === HASH && (i === 0 || isSpace(s.charCodeAt(i - 1))) && i + 1 < to && isAlnum(s.charCodeAt(i + 1))) {
      let j = i + 1;
      while (j < to && !isSpace(s.charCodeAt(j))) j++;
      // As the core: the trailing punctuation is not part of the word that it checks.
      if (!isColour(s.slice(i + 1, j).replace(/[.,;:!?)\]}"'/]+$/, ""))) emit(i, j, "tag");
      i = j;
    } else {
      i += 1;
    }
  }
}

const REMINDER = /^@(\d{4})-(\d{2})-(\d{2})(?:[ T](\d{2}):(\d{2}))?/;

/// The end of a reminder mark at `i`, or -1: the month 1 to 12, the day 1 to 31, a time below
/// 24:00 or none, and then a space or the end. A bad time is not part of the mark.
function reminderAt(s, i, to) {
  const m = REMINDER.exec(s.slice(i, Math.min(to, i + 17)));
  if (!m || +m[2] < 1 || +m[2] > 12 || +m[3] < 1 || +m[3] > 31) return -1;
  let end = i + 11;
  if (m[4] !== undefined && +m[4] < 24 && +m[5] < 60) end = i + 17;
  return end === to || isSpace(s.charCodeAt(end)) ? end : -1;
}

/// A code span: a run of backticks up to a run of the same length.
function codeSpan(s, i, to, emit) {
  let k = i;
  while (k < to && s.charCodeAt(k) === BT) k++;
  const len = k - i;
  let j = k;
  while (j < to) {
    if (s.charCodeAt(j) === BT) {
      let e = j;
      while (e < to && s.charCodeAt(e) === BT) e++;
      if (e - j === len) {
        emit(i, e, "code");
        emit(i, k, "syntax");
        emit(j, e, "syntax");
        return e;
      }
      j = e;
    } else {
      j += 1;
    }
  }
  return k;
}

/// Strong (** or __), emphasis (* or _), both (*** or ___), or strikethrough (~~), up to a run of
/// the same length.
function delimited(s, i, to, emit) {
  const ch = s.charCodeAt(i);
  let k = i;
  while (k < to && s.charCodeAt(k) === ch) k++;
  const len = k - i;
  let name;
  if (ch === TILDE) {
    if (len !== 2) return k;
    name = "strikethrough";
  } else if (len === 1) name = "emphasis";
  else if (len === 2) name = "strong";
  else if (len === 3) name = "strongEmphasis";
  else return k;
  // The opening run is before text, and "_" does not open inside a word.
  if (!(k < to && !isSpace(s.charCodeAt(k)))) return k;
  if (ch === UNDER && i > 0 && isAlnum(s.charCodeAt(i - 1))) return k;
  let j = k;
  while (j < to) {
    const cj = s.charCodeAt(j);
    if (cj === BT) {
      j = skipCode(s, j, to);
      continue;
    }
    if (cj === ch) {
      let e = j;
      while (e < to && s.charCodeAt(e) === ch) e++;
      const closes = e - j === len && !isSpace(s.charCodeAt(j - 1)) && !(ch === UNDER && e < to && isAlnum(s.charCodeAt(e)));
      if (closes && j > k) {
        if (name === "strongEmphasis") {
          emit(i, e, "strong");
          emit(i, e, "emphasis");
        } else emit(i, e, name);
        inline(s, k, j, emit);
        emit(i, k, "syntax");
        emit(j, e, "syntax");
        return e;
      }
      j = e;
    } else {
      j += 1;
    }
  }
  return k;
}

/// The end of a code span at j, or the end of its backticks if they do not close.
function skipCode(s, j, to) {
  const e = codeSpan(s, j, to, () => {});
  let k = j;
  while (k < to && s.charCodeAt(k) === BT) k++;
  return e > k ? e : k;
}

/// "[[name]]" or "[text](url)". The text of a link gets inline styles; the url does not.
function link(s, i, to, emit) {
  if (i + 1 < to && s.charCodeAt(i + 1) === LB) {
    let j = i + 2;
    while (j + 1 < to && !(s.charCodeAt(j) === RB && s.charCodeAt(j + 1) === RB) && s.charCodeAt(j) !== LB) j++;
    if (j + 1 < to && s.charCodeAt(j) === RB && j > i + 2) {
      emit(i, j + 2, "link");
      emit(i, i + 2, "syntax");
      emit(j, j + 2, "syntax");
      return j + 2;
    }
    return i + 1;
  }
  let j = i + 1;
  while (j < to && s.charCodeAt(j) !== RB && s.charCodeAt(j) !== LB) {
    if (s.charCodeAt(j) === BT) j = skipCode(s, j, to);
    else j += 1;
  }
  if (!(j + 1 < to && s.charCodeAt(j) === RB && s.charCodeAt(j + 1) === LP)) return i + 1;
  let k = j + 2;
  while (k < to && s.charCodeAt(k) !== RP && !isSpace(s.charCodeAt(k))) k++;
  if (!(k < to && s.charCodeAt(k) === RP)) return i + 1;
  emit(i, k + 1, "link");
  inline(s, i + 1, j, emit);
  emit(i, i + 1, "syntax");
  emit(j, k + 1, "syntax");
  return k + 1;
}

/// The start offsets of the fence lines of a text, in order: an opening fence, then its closing
/// fence. A closing fence has the character of the opening one, at least as many of it, and no
/// info text. A block that does not close runs to the end of the text.
export function fences(text) {
  const out = [];
  let open = null;
  let at = 0;
  while (at <= text.length) {
    let end = text.indexOf("\n", at);
    if (end < 0) end = text.length;
    const f = fenceMark(text.slice(at, Math.min(end, at + 3 + 1024)));
    if (f) {
      if (!open) {
        out.push(at);
        open = f;
      } else if (f.ch === open.ch && f.len >= open.len && f.rest.trim() === "") {
        out.push(at);
        open = null;
      }
    }
    at = end + 1;
  }
  return out;
}

/// True if the line that starts at `at` is in a code block: an odd number of fence lines comes
/// before it. `starts` is the list of `fences`.
export function inFence(starts, at) {
  let lo = 0;
  let hi = starts.length;
  while (lo < hi) {
    const m = (lo + hi) >> 1;
    if (starts[m] < at) lo = m + 1;
    else hi = m;
  }
  return lo % 2 === 1;
}
