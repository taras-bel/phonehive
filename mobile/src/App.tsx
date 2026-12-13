import { createSignal, For, Show, onMount, onCleanup } from "solid-js";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

type Line = { line: string; kind: string };

export default function App() {
  const [host, setHost] = createSignal("");
  const [port, setPort] = createSignal("80");
  const [https, setHttps] = createSignal(false);
  const [insecure, setInsecure] = createSignal(false);
  const [cnf, setCnf] = createSignal("");
  const [tftp, setTftp] = createSignal("");
  const [tftpPort, setTftpPort] = createSignal("69");
  const [mac, setMac] = createSignal("");
  const [saveCnf, setSaveCnf] = createSignal("");
  const [seeds, setSeeds] = createSignal("");
  const [listAll, setListAll] = createSignal(true);
  const [paginate, setPaginate] = createSignal(true);
  const [pageSize, setPageSize] = createSignal(100);
  const [maxDepth, setMaxDepth] = createSignal(6);
  const [user, setUser] = createSignal("");
  const [pass, setPass] = createSignal("");
  const [csv, setCsv] = createSignal("");
  const [json, setJson] = createSignal("");
  const [timeout, setTimeoutSec] = createSignal(10);
  const [verbose, setVerbose] = createSignal(false);
  const [running, setRunning] = createSignal(false);
  const [status, setStatus] = createSignal("idle");
  const [lines, setLines] = createSignal<Line[]>([]);
  const [exportPath, setExportPath] = createSignal("");

  let unlisten: (() => void) | undefined;
  onMount(async () => {
    const u1 = await listen<Line>("job-line", (e) => setLines((l) => [...l, e.payload]));
    const u2 = await listen<string>("job-status", (e) => setStatus(e.payload));
    const u3 = await listen<string>("job-finished", (e) => {
      setRunning(false);
      setStatus(e.payload ? "error: " + e.payload : "finished");
    });
    unlisten = () => { u1(); u2(); u3(); };
  });
  onCleanup(() => unlisten?.());

  async function start() {
    setLines([]);
    setExportPath("");
    setRunning(true);
    setStatus("starting...");
    try {
      await invoke("start_job", {
        cfg: {
          host: host(),
          port: Number(port()) || 80,
          https: https(),
          insecure: insecure(),
          cnf: cnf(),
          tftp: tftp(),
          tftpPort: Number(tftpPort()) || 69,
          mac: mac(),
          saveCnf: saveCnf(),
          seeds: seeds(),
          listAll: listAll(),
          paginate: paginate(),
          pageSize: pageSize(),
          maxDepth: maxDepth(),
          user: user(),
          pass: pass(),
          csv: csv(),
          json: json(),
          timeout: timeout(),
          verbose: verbose(),
        },
      });
    } catch (e) {
      setRunning(false);
      setStatus("error: " + String(e));
    }
  }

  async function stop() {
    await invoke("stop_job");
    setStatus("stopping...");
  }

  async function exportLog() {
    const text = lines().map((l) => l.line).join("\n");
    const path = await invoke<string>("export_log", { text });
    setExportPath(path);
  }

  return (
    <main>
      <header>
        <h1>PhoneHive</h1>
        <p class="sub">VoIP directory enumerator</p>
      </header>

      <section class="card">
        <div class="row">
          <label>Host
            <input value={host()} onInput={(e) => setHost(e.currentTarget.value)}
              placeholder="cucm.example" autocapitalize="off" spellcheck={false} />
          </label>
          <label>Port
            <input type="number" min="1" max="65535" value={port()}
              onInput={(e) => setPort(e.currentTarget.value)} />
          </label>
        </div>
        <div class="row checks">
          <label><input type="checkbox" checked={https()} onChange={(e) => setHttps(e.currentTarget.checked)} /> https</label>
          <label><input type="checkbox" checked={insecure()} onChange={(e) => setInsecure(e.currentTarget.checked)} /> insecure</label>
        </div>

        <label>SEP config file (optional)
          <input value={cnf()} onInput={(e) => setCnf(e.currentTarget.value)}
            autocapitalize="off" spellcheck={false} />
        </label>
        <div class="row">
          <label>TFTP server
            <input value={tftp()} onInput={(e) => setTftp(e.currentTarget.value)}
              autocapitalize="off" spellcheck={false} />
          </label>
          <label>TFTP port
            <input type="number" min="1" max="65535" value={tftpPort()}
              onInput={(e) => setTftpPort(e.currentTarget.value)} />
          </label>
        </div>
        <div class="row">
          <label>Phone MAC
            <input value={mac()} onInput={(e) => setMac(e.currentTarget.value)}
              placeholder="00:1e:f7:28:9c:8e" autocapitalize="off" spellcheck={false} />
          </label>
          <label>Save config to
            <input value={saveCnf()} onInput={(e) => setSaveCnf(e.currentTarget.value)}
              autocapitalize="off" spellcheck={false} />
          </label>
        </div>

        <label>Seeds (comma separated)
          <input value={seeds()} onInput={(e) => setSeeds(e.currentTarget.value)} />
        </label>
        <div class="row checks">
          <label><input type="checkbox" checked={listAll()} onChange={(e) => setListAll(e.currentTarget.checked)} /> list-all</label>
          <label><input type="checkbox" checked={paginate()} onChange={(e) => setPaginate(e.currentTarget.checked)} /> paginate</label>
          <label><input type="checkbox" checked={verbose()} onChange={(e) => setVerbose(e.currentTarget.checked)} /> verbose</label>
        </div>
        <div class="row">
          <label>Page size
            <input type="number" min="1" value={pageSize()} onInput={(e) => setPageSize(+e.currentTarget.value || 100)} />
          </label>
          <label>Max depth
            <input type="number" min="1" value={maxDepth()} onInput={(e) => setMaxDepth(+e.currentTarget.value || 6)} />
          </label>
          <label>Timeout (s)
            <input type="number" min="1" value={timeout()} onInput={(e) => setTimeoutSec(+e.currentTarget.value || 10)} />
          </label>
        </div>
        <div class="row">
          <label>Basic-auth user
            <input value={user()} onInput={(e) => setUser(e.currentTarget.value)} autocapitalize="off" spellcheck={false} />
          </label>
          <label>Password
            <input type="password" value={pass()} onInput={(e) => setPass(e.currentTarget.value)} />
          </label>
        </div>
        <div class="row">
          <label>CSV output
            <input value={csv()} onInput={(e) => setCsv(e.currentTarget.value)} autocapitalize="off" spellcheck={false} />
          </label>
          <label>JSON output
            <input value={json()} onInput={(e) => setJson(e.currentTarget.value)} autocapitalize="off" spellcheck={false} />
          </label>
        </div>

        <div class="row">
          <button class="primary" disabled={running() || (!host() && !cnf() && !tftp())} onClick={start}>Start</button>
          <button disabled={!running()} onClick={stop}>Stop</button>
        </div>
        <p class="status">status: {status()}</p>
      </section>

      <section class="card">
        <div class="row between">
          <h2>Output ({lines().length})</h2>
          <button disabled={lines().length === 0} onClick={exportLog}>Export</button>
        </div>
        <Show when={exportPath()}><p class="path">{exportPath()}</p></Show>
        <Show when={lines().length > 0} fallback={<p class="empty">Nothing yet.</p>}>
          <pre class="log">
            <For each={lines()}>{(l) => <span class={l.kind === "err" ? "err" : ""}>{l.line}{"\n"}</span>}</For>
          </pre>
        </Show>
      </section>

      <footer>Authorized testing only.</footer>
    </main>
  );
}
