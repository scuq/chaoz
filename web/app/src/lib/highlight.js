// The colors of the code in a code block (F070): the language after the opening fence picks a
// mode of @codemirror/legacy-modes, and the mode gives the tokens of each line. The names of the
// tokens become the classes cz-tok-NAME of editor.css. The text does not change.

import { StringStream } from "@codemirror/language";
import { javascript, typescript, json } from "@codemirror/legacy-modes/mode/javascript";
import { python } from "@codemirror/legacy-modes/mode/python";
import { shell } from "@codemirror/legacy-modes/mode/shell";
import { go } from "@codemirror/legacy-modes/mode/go";
import { rust } from "@codemirror/legacy-modes/mode/rust";
import { swift } from "@codemirror/legacy-modes/mode/swift";
import { c, cpp, java, kotlin, csharp, scala, dart, objectiveC } from "@codemirror/legacy-modes/mode/clike";
import { css, sCSS, less } from "@codemirror/legacy-modes/mode/css";
import { standardSQL, mySQL, pgSQL, sqlite } from "@codemirror/legacy-modes/mode/sql";
import { yaml } from "@codemirror/legacy-modes/mode/yaml";
import { xml, html } from "@codemirror/legacy-modes/mode/xml";
import { ruby } from "@codemirror/legacy-modes/mode/ruby";
import { toml } from "@codemirror/legacy-modes/mode/toml";
import { diff } from "@codemirror/legacy-modes/mode/diff";
import { dockerFile } from "@codemirror/legacy-modes/mode/dockerfile";
import { lua } from "@codemirror/legacy-modes/mode/lua";
import { properties } from "@codemirror/legacy-modes/mode/properties";
import { perl } from "@codemirror/legacy-modes/mode/perl";
import { powerShell } from "@codemirror/legacy-modes/mode/powershell";
import { nginx } from "@codemirror/legacy-modes/mode/nginx";

/// The modes by the name of the language after the fence, in lower case.
const MODES = {
  js: javascript, javascript, jsx: javascript, mjs: javascript, cjs: javascript, node: javascript,
  ts: typescript, typescript, tsx: typescript, json, jsonc: json, json5: json,
  py: python, python, python3: python,
  sh: shell, bash: shell, shell, zsh: shell, console: shell, shellsession: shell,
  go, golang: go, rust, rs: rust, swift,
  c, h: c, cpp, "c++": cpp, cc: cpp, hpp: cpp, java, kotlin, kt: kotlin, cs: csharp, csharp, "c#": csharp,
  scala, dart, objc: objectiveC, "objective-c": objectiveC,
  css, scss: sCSS, less,
  sql: standardSQL, mysql: mySQL, postgres: pgSQL, postgresql: pgSQL, psql: pgSQL, sqlite,
  yaml, yml: yaml, xml, svg: xml, plist: xml, html, svelte: html, vue: html,
  ruby, rb: ruby, toml, diff, patch: diff, dockerfile: dockerFile, docker: dockerFile,
  lua, ini: properties, properties, conf: properties, perl, pl: perl,
  powershell: powerShell, ps1: powerShell, pwsh: powerShell, nginx,
};

/// The mode of the info text of a fence, such as "js" or "python title=x", or null.
export function modeOf(info) {
  const name = info.trim().split(/[\s{,]/)[0].toLowerCase();
  return Object.hasOwn(MODES, name) ? MODES[name] : null;
}

/// The class names of the tokens: the first word of the style of the mode.
const KINDS = {
  keyword: "keyword", controlKeyword: "keyword", operatorKeyword: "keyword", definitionKeyword: "keyword", moduleKeyword: "keyword",
  string: "string", "string-2": "string", special: "string", regexp: "string", character: "string",
  comment: "comment", lineComment: "comment", blockComment: "comment", meta: "meta",
  number: "number", integer: "number", float: "number", atom: "atom", bool: "atom", null: "atom",
  def: "def", definition: "def", "variable-2": "def", function: "def",
  type: "type", typeName: "type", className: "type", namespace: "type", builtin: "builtin", standard: "builtin",
  property: "property", propertyName: "property", attribute: "property", attributeName: "property",
  tag: "tag", tagName: "tag", inserted: "inserted", deleted: "deleted", heading: "keyword",
};

function kind(style) {
  for (const word of style.split(/[\s.]/)) if (KINDS[word]) return KINDS[word];
  return null;
}

/// Calls `emit(index, from, to, kind)` for each token of the lines (the text of a code block,
/// without its fences) that has a color.
export function tokens(mode, lines, emit) {
  const state = mode.startState ? mode.startState(2) : {};
  lines.forEach((line, index) => {
    if (!line) return mode.blankLine?.(state, 2);
    // A very long line keeps its color as plain code.
    if (line.length > 4000) return;
    const stream = new StringStream(line, 4, 2);
    while (!stream.eol()) {
      stream.start = stream.pos;
      const style = mode.token(stream, state);
      if (stream.pos <= stream.start) stream.pos = stream.start + 1;
      const k = style ? kind(style) : null;
      if (k) emit(index, stream.start, stream.pos, k);
    }
  });
}
