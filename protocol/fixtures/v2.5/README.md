# CLP v2.5 vector path corpus

These transcripts extend the [frozen v2.4 scene batch](../v2.4/README.md).
Each starts a fresh v2.5 session. The host replays the frames over its local
transport and each SDK replays the same bytes through its public API.

| Transcript | Checks |
| --- | --- |
| `ring-and-open-curve` | Compound fill, cubic stroke, independent edits, queries and overlap transitions. |
| `corner-alpha-batch` | Corner joins and miter cutoff, alpha threshold, batch aliases and rollback. |
| `vector-capability-unavailable` | The host omits the requested capability. Both SDKs reject vector operations locally and the rectangle round trip succeeds. |

The host owns `fixtures.json` and its LF-terminated `SHA256SUMS`. Both SDKs
vendor those exact files under `fixtures/clp/v2.5/`. Run
`cargo test --locked --lib` in the host, `cargo test --locked --test fixture_corpus` in the Rust
SDK and `npm test` in the Node SDK. The [manual](../../../Main_Manual.md#66-retained-vector-paths-clp-v25)
defines the wire contract.

## Compatibility with v2.4

The host and SDK baselines below come from each repository's `v1.7.1` tag.
Each pairing was exercised over the local transport on Windows and Ubuntu
24.04 under WSL 2. Both clients requested their full set of capabilities.

| Host | Rust and Node clients | Negotiated behavior |
| --- | --- | --- |
| v2.5 on `current-dev` | v2.4 from `v1.7.1` | The v2.4 hello succeeds and grants `scene_batch`. |
| v2.4 from `v1.7.1` | v2.5 on `current-dev` | Each client retries at v2.4, retains `scene_batch` and reports `vector_path` unavailable. |

In all eight runs the client created a rectangle in one atomic batch,
received its handle and closed with `client_requested`.
The separate host replay of the frozen v2.4 batch compares the text label's
width with a tolerance below 0.00001 logical pixels because the cell width
is stored as `f32`. It compares all other returned fields exactly.
