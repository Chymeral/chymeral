// Linux visual probe. The bundled Node runs this observer outside the two measured PIDs.
import { spawn, execFileSync } from "node:child_process";
import { closeSync, openSync, readFileSync, writeFileSync } from "node:fs";
import { setTimeout as sleep } from "node:timers/promises";

const prefix = process.env.M27_LOG;
const read = (file) => readFileSync(file, "utf8");
const ticksPerSecond = Number(execFileSync("getconf", ["CLK_TCK"], { encoding: "utf8" }));
const idleSeconds = 5;

function processSample(pid) {
  const stat = read(`/proc/${pid}/stat`);
  // Fields 14 and 15 (utime, stime) follow the PID and parenthesized comm.
  const fields = stat.slice(stat.lastIndexOf(")") + 2).split(" ");
  const rss = read(`/proc/${pid}/status`).match(/^VmRSS:\s+(\d+) kB$/m);
  if (!rss) throw new Error(`No se pudo medir la memoria residente del PID ${pid}.`);
  return { ticks: Number(fields[11]) + Number(fields[12]), rssMiB: Number(rss[1]) / 1024 };
}

function idleStats(samples, seconds) {
  const ticks = samples.at(-1).ticks - samples[0].ticks;
  return {
    cpu_percent_one_core: (100 * ticks) / (ticksPerSecond * seconds),
    rss_mean_mib: samples.reduce((sum, sample) => sum + sample.rssMiB, 0) / samples.length,
  };
}

function frame(log, mutations) {
  // Both SDKs create background, ring and curve, then send four edits on the ring click.
  const match = log.match(new RegExp(`^scene_frame mutations=${mutations} elapsed_us=(\\d+)$`, "m"));
  return match ? Number(match[1]) : null;
}

async function measure() {
  const hostLog = prefix + ".host.log";
  const fd = openSync(hostLog, "w");
  const host = spawn("bin/chymeral", [], {
    env: { ...process.env, CHYMERAL_SCENE_TIMING: "1" },
    stdio: ["ignore", fd, fd],
  });
  closeSync(fd);
  const closed = new Promise(resolve => {
    host.once("error", error => resolve(error.message));
    host.once("close", (code, signal) => resolve(signal ?? code));
  });
  const stop = () => host.kill("SIGTERM");
  process.once("SIGTERM", stop);
  process.once("SIGINT", stop);
  try {
    const deadline = performance.now() + 90000;
    let firstFrame;
    while ((firstFrame = frame(read(hostLog), 3)) === null) {
      if (host.exitCode !== null || host.signalCode || !host.pid || performance.now() > deadline) {
        throw new Error("El host no presentó la escena inicial. Consulta el registro del host.");
      }
      await sleep(50);
    }

    const clientPid = Number(read(prefix + ".client.pid").trim());
    await sleep(1000); // Allow the completed scene to settle before sampling.
    const hostSamples = [], clientSamples = [];
    const start = performance.now();
    for (let i = 0; i <= idleSeconds; i++) {
      if (i) await sleep(1000);
      if (read(hostLog).includes("primary_press elapsed_us=")) {
        throw new Error("Se recibió un clic antes de terminar el reposo. Repite la prueba y espera el aviso.");
      }
      hostSamples.push(processSample(host.pid));
      clientSamples.push(processSample(clientPid));
    }
    const seconds = (performance.now() - start) / 1000;
    const metrics = {
      sdk: process.env.M27_SDK,
      main_to_initial_scene_present_ms: firstFrame / 1000,
      idle_seconds: seconds,
      idle_samples: hostSamples.length,
      host: idleStats(hostSamples, seconds),
      client: idleStats(clientSamples, seconds),
    };
    const save = () => writeFileSync(prefix + ".metrics.json", JSON.stringify(metrics, null, 2) + "\n");
    save();
    console.log("Puedes hacer los clics: hueco, banda del anillo y curva azul.\x07");
    const status = await closed;
    if (status !== 0) throw new Error(`El host terminó con estado ${status}.`);
    const log = read(hostLog);
    const presses = [...log.matchAll(/^scene_primary_press elapsed_us=(\d+) target=.+$/gm)].map(m => Number(m[1]));
    const hits = read(prefix + ".client.log").split(/\r?\n/).filter(line =>
      ["Background received the click", "Updated the ring and curve", "Curve received the click"].includes(line)
    );
    const ring = hits.indexOf("Updated the ring and curve");
    const updated = frame(log, 7);
    // Pair only routed scene presses with the client's ordered targets. Unmatched hits or multiple
    // ring updates make the latency ambiguous, even if the client exited cleanly.
    if (presses.length !== hits.length || ring < 0 || ring !== hits.lastIndexOf("Updated the ring and curve")
        || hits.at(-1) !== "Curve received the click" || updated === null
        || updated < presses[ring] || updated > presses.at(-1)) {
      throw new Error("No se pudo asociar con certeza la pulsación en el anillo con el fotograma actualizado.");
    }
    metrics.ring_press_to_updated_scene_present_ms = (updated - presses[ring]) / 1000;
    save();
    console.log(`Arranque: ${(firstFrame / 1000).toFixed(2)} ms; respuesta al clic: ${metrics.ring_press_to_updated_scene_present_ms.toFixed(2)} ms.`);
    for (const [name, stats] of [["host", metrics.host], ["cliente", metrics.client]]) {
      console.log(`Reposo ${name}: CPU ${stats.cpu_percent_one_core.toFixed(2)} %, RSS media ${stats.rss_mean_mib.toFixed(1)} MiB.`);
    }
  } finally {
    if (host.pid && host.exitCode === null && !host.signalCode) stop();
    await closed;
    process.removeListener("SIGTERM", stop);
    process.removeListener("SIGINT", stop);
  }
}

try {
  await measure();
} catch (error) {
  console.log(`Medición incompleta: ${error.message}`);
  process.exitCode = 1;
}
