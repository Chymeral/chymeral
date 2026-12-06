// Launch the selected SDK from the host's benchmark PTY and record its exit status.
const fs = require("node:fs");
const { spawnSync } = require("node:child_process");
const [exe, ...args] = JSON.parse(process.env.M27_COMMAND);
delete process.env.NODE_OPTIONS;
const log = fs.openSync(process.env.M27_CLIENT_LOG, "w");
const result = spawnSync(exe, args, { stdio: ["ignore", log, log], windowsHide: true });
if (result.error) fs.writeSync(log, String(result.error));
fs.closeSync(log);
const status = result.status ?? 1;
fs.writeFileSync(process.env.M27_CLIENT_LOG + ".exit", String(status));
process.exit(status);
