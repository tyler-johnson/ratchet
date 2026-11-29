# Plugin SDKs

The plugin's end of the protocol in [plugins](../../docs/plugins.md), one file per language, to copy beside a plugin.
`ratchet plugins new <name> --lang python|typescript` writes a plugin with its file.

| File | For |
| --- | --- |
| `python/ratchet_plugin.py` | Python 3.9 and later: `serve`, `Plugin.say`, `ask` and `sign`, `describe`, `draft` |
| `typescript/ratchet_plugin.ts` | Node 22.6 and later, run with `--experimental-strip-types`: the same, async |
| `client::plugin` (Rust) | The same, in `crates/client` |

`plugins/http` is the HTTP client the Rust service plugins share, with a fake for tests.
