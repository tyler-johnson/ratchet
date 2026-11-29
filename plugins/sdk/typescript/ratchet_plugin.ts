// The plugin's end of the ratchet plugin protocol, version 1 (docs/plugins.md), for Node 22.6 and
// later, run as `node --experimental-strip-types plugin.ts` (Node 23.6 and later need no flag).
//
// A plugin reads one JSON request line on stdin and writes JSON lines on stdout: {"say": text} for the
// user, {"ask": method, "id": n, "params": {...}} to call the core (whose answer comes back on stdin),
// and finally {"done": result} or {"error": text}. Nothing else may go to stdout; log to stderr.
//
// A plugin never holds a member's key. It drafts events, and the core checks and signs them.

import * as readline from "node:readline";

export const PROTOCOL = 1;

type Json = null | boolean | number | string | Json[] | { [key: string]: Json };

export interface Draft {
  kind: string;
  body: Json;
  refs?: string[];
  dedupe?: string[];
}

export function draft(kind: string, body: Json, refs?: string[], dedupe?: string[]): Draft {
  const d: Draft = { kind, body };
  if (refs && refs.length) d.refs = refs;
  if (dedupe && dedupe.length) d.dedupe = dedupe;
  return d;
}

export function describe(fields: {
  name: string;
  version?: string;
  roles?: string[];
  commands?: { name: string; about?: string }[];
  hooks?: string[];
  config?: string | null;
  kinds?: { name: string; schema: Json; trust?: string; about?: string }[];
  emits?: string[];
  queries?: string[];
}): Json {
  return {
    protocol: PROTOCOL,
    name: fields.name,
    version: fields.version ?? "0.1.0",
    roles: fields.roles ?? [],
    commands: (fields.commands ?? []).map((c) => ({ name: c.name, about: c.about ?? "" })),
    hooks: fields.hooks ?? [],
    config: fields.config ?? null,
    kinds: (fields.kinds ?? []) as Json,
    emits: fields.emits ?? [],
    queries: fields.queries ?? [],
  };
}

export class Plugin {
  request: { [key: string]: any };
  private lines: AsyncIterator<string>;
  private next = 0;

  constructor(request: { [key: string]: any }, lines: AsyncIterator<string>) {
    this.request = request;
    this.lines = lines;
  }

  get op(): string {
    return this.request.op ?? "";
  }
  get command(): string {
    return this.request.command ?? "";
  }
  get args(): string[] {
    return this.request.args ?? [];
  }
  get config(): { [key: string]: any } {
    return this.request.config ?? {};
  }

  send(message: Json): void {
    process.stdout.write(JSON.stringify(message) + "\n");
  }

  say(text: string): void {
    this.send({ say: String(text) });
  }

  async ask(method: string, params: Json = {}): Promise<any> {
    this.next += 1;
    const id = this.next;
    this.send({ ask: method, id, params });
    const line = await this.lines.next();
    if (line.done) throw new Error("the core closed before answering");
    const reply = JSON.parse(line.value);
    if (reply.id !== id) throw new Error("the core answered another question");
    if (reply.error !== undefined) throw new Error(reply.error);
    return reply.result;
  }

  async sign(drafts: Draft[]): Promise<any> {
    return this.ask("sign", { drafts: drafts as unknown as Json });
  }
}

export async function serve(handler: (p: Plugin) => Promise<Json> | Json): Promise<void> {
  const rl = readline.createInterface({ input: process.stdin, terminal: false });
  const lines = rl[Symbol.asyncIterator]();
  const first = await lines.next();
  if (first.done) return;
  const request = JSON.parse(first.value);
  const p = new Plugin(request, lines);
  try {
    if (request.protocol !== PROTOCOL) {
      throw new Error(`this plugin speaks protocol ${PROTOCOL}, and the core wrote ${request.protocol}`);
    }
    const result = await handler(p);
    p.send({ done: result ?? {} });
  } catch (e) {
    p.send({ error: String((e as Error).message ?? e) });
  }
  rl.close();
}
