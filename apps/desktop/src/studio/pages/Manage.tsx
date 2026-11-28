import { Check, Download, History, Package, QrCode, RefreshCw, RotateCcw, ShieldCheck, Smartphone, Sparkles, Trash2, Undo2, Redo2, Upload } from "lucide-react";
import { useEffect, useState } from "react";
import { Badge, Button, Row, Section, Select, Slider, Toggle } from "../../components/controls";
import { api, isDesktop, on } from "../../lib/api";
import { ext } from "../../lib/ext";
import { fmtBytes, fmtPct } from "../../lib/theme";
import type { AiResult, AppStatus, Catalog, InstalledPackage, OriginalValue, Profile, RemoteInfo, Rule, SnapshotMeta, UpdateStatus } from "../../lib/types";
import { useStudio } from "../ctx";
import { DesktopPreview } from "../DesktopPreview";
import { PlanView } from "../Review";

export function ProfilesPage() {
  const { draft, settings, saveSettings, toast } = useStudio();
  const [list, setList] = useState<Profile[]>([]);
  const load = () => api.profiles().then(setList).catch(() => {});
  useEffect(() => { load(); }, []);
  const activate = (id: string) => api.activateProfile(id).then(() => { toast("Profile activated", "ok"); saveSettings({ ...settings, active_profile: id }); }).catch((e) => toast(String(e), "bad"));
  const saveCurrent = async (p: Profile) => { await api.saveProfile({ ...p, theme: draft }); toast(`“${p.name}” now uses the current design`, "ok"); load(); };
  const capture = async (p: Profile) => { const l = await api.captureLayout(); await api.saveProfile({ ...p, window_layout: l }); toast(`Captured ${l.length} window position(s)`, "ok"); load(); };
  const addRule = (profile_id: string, when: string, extra: Record<string, unknown> = {}) => saveSettings({ ...settings, rules: [...settings.rules, { id: `r${Date.now()}`, condition: { when, ...extra }, profile_id, priority: settings.rules.length + 1, approved: false }] });
  const setRule = (r: Rule, patch: Partial<Rule>) => saveSettings({ ...settings, rules: settings.rules.map((x) => (x.id === r.id ? { ...x, ...patch } : x)) });
  const [exe, setExe] = useState("");
  return (
    <div>
      <Section title="Workspace profiles" desc="Each profile defines a full design (wallpaper, taskbar, widgets, Start), window layout, pinned apps, notification and sound preferences.">
        <div className="grid grid-cols-2 gap-3">
          {list.map((p) => (
            <div key={p.id} className={`rounded-xl border p-3 ${settings.active_profile === p.id ? "border-brand-400" : "border-ink-600"} bg-ink-800`}>
              <div className="flex items-center justify-between"><b className="text-sm">{p.name}</b>{settings.active_profile === p.id && <Badge tone="brand">active</Badge>}</div>
              <div className="text-[11px] text-ink-300 mt-1">{p.theme.name} · {p.window_layout.length} window slot(s){p.notifications.do_not_disturb ? " · DND" : ""}{p.gaming_mode ? " · gaming" : ""}</div>
              <div className="flex flex-wrap gap-1 mt-2">
                <Button small onClick={() => activate(p.id)}>Activate</Button>
                <Button small variant="ghost" onClick={() => saveCurrent(p)}>Use current design</Button>
                <Button small variant="ghost" onClick={() => capture(p)}>Capture window layout</Button>
              </div>
            </div>
          ))}
        </div>
      </Section>
      <Section title="Automation rules" desc="Rules only switch profiles — they never run programs — and do nothing until you approve them.">
        {settings.rules.map((r) => (
          <Row key={r.id} label={`${r.condition.when.replace(/_/g, " ")}${r.condition.exe ? `: ${r.condition.exe}` : ""} → ${list.find((p) => p.id === r.profile_id)?.name ?? r.profile_id}`}>
            <Toggle label="Approved" checked={r.approved} onChange={(v) => setRule(r, { approved: v })} />
            <Button small variant="ghost" onClick={() => saveSettings({ ...settings, rules: settings.rules.filter((x) => x.id !== r.id) })}><Trash2 size={12} /></Button>
          </Row>
        ))}
        <div className="flex flex-wrap gap-2 items-center">
          <Button small variant="ghost" onClick={() => addRule("gaming", "fullscreen_game")}>Fullscreen game → Gaming</Button>
          <Button small variant="ghost" onClick={() => addRule("minimal", "on_battery")}>On battery → Minimal</Button>
          <input value={exe} onChange={(e) => setExe(e.target.value.replace(/[^\w.\- ]/g, ""))} placeholder="code.exe" className="rounded bg-ink-700 px-2 py-1 text-xs w-32" />
          <Button small variant="ghost" onClick={() => exe && addRule("programming", "foreground_app", { exe })}>App in foreground → Programming</Button>
        </div>
      </Section>
    </div>
  );
}

const KINDS = [["", "All"], ["fristy_app", "FRISTY apps"], ["theme", "Themes"], ["wallpaper", "Wallpapers"], ["widget", "Widgets"], ["icon_pack", "Icon packs"], ["cursor_pack", "Cursor packs"], ["sound_pack", "Sound packs"], ["taskbar_layout", "Taskbar layouts"], ["start_layout", "Start layouts"], ["extension", "Extensions"]];

export function StorePage() {
  const { settings, toast, saveSettings } = useStudio();
  const [cat, setCat] = useState<Catalog | null>(null);
  const [inst, setInst] = useState<InstalledPackage[]>([]);
  const [kind, setKind] = useState("");
  const [q, setQ] = useState("");
  const [progress, setProgress] = useState<Record<string, string>>({});
  const [versions, setVersions] = useState<Record<string, string[]>>({});
  const [pub, setPub] = useState({ name: "", key: "" });
  const load = () => { api.installed().then(setInst).catch(() => {}); api.catalog(false).then(setCat).catch((e) => toast(String(e), "bad")); };
  useEffect(() => {
    load();
    let un: (() => void) | undefined;
    on<{ id: string; stage: string }>("store-progress", (p) => setProgress((x) => ({ ...x, [p.id]: p.stage }))).then((u) => (un = u));
    return () => un?.();
  }, []);
  const items = (cat?.packages ?? []).filter((p) => (!kind || p.kind === kind) && (!q || (p.name + p.description).toLowerCase().includes(q.toLowerCase())));
  const install = (id: string) => api.storeInstall(id).then((i) => { toast(`Installed ${i.name} ${i.version}`, "ok"); load(); }).catch((e) => toast(String(e), "bad"));
  const fromFile = async () => {
    const p = await ext.pickFile("package");
    if (!p) return;
    try { const i = await api.installPackage(p); toast(`Installed ${i.name} ${i.version}${i.pending_user_install ? " — installer staged, run it from Installed" : ""}`, "ok"); load(); } catch (e) { toast(String(e), "bad"); }
  };
  return (
    <div>
      <Section title="FRISTY Store" desc={settings.store_host ? `Catalog from ${settings.store_host}, verified with your trusted publisher keys.` : "No store server configured. Set a store host in Settings, or install signed .fpkg packages from a file."} right={<div className="flex gap-2"><Button small variant="ghost" onClick={() => api.catalog(true).then(setCat).catch((e) => toast(String(e), "bad"))}><RefreshCw size={12} /></Button><Button small onClick={fromFile}><Upload size={12} className="inline mr-1" />Install from file</Button></div>}>
        <div className="flex gap-2 items-center flex-wrap">
          {KINDS.map(([k, l]) => <button key={k} onClick={() => setKind(k)} className={`rounded-full px-2.5 py-1 text-[11px] ${kind === k ? "bg-brand-600 text-white" : "bg-ink-700"}`}>{l}</button>)}
          <input value={q} onChange={(e) => setQ(e.target.value)} placeholder="Search" className="ml-auto rounded-lg bg-ink-700 px-2 py-1 text-xs" />
        </div>
        <div className="grid grid-cols-2 gap-2">
          {items.map((p) => {
            const have = inst.find((i) => i.id === p.id);
            return (
              <div key={p.id + p.version} className="rounded-xl bg-ink-800 p-3">
                <div className="flex justify-between"><b className="text-sm">{p.name}</b><Badge>{p.kind.replace("_", " ")}</Badge></div>
                <p className="text-[11px] text-ink-300 my-1">{p.description}</p>
                <div className="text-[11px] text-ink-400">v{p.version} · {p.publisher} · {fmtBytes(p.size)}{p.rating != null ? ` · ★ ${p.rating.toFixed(1)}` : ""}</div>
                {p.permissions.length > 0 && <div className="flex flex-wrap gap-1 mt-1">{p.permissions.map((x) => <Badge key={x} tone="warn">{x.replace("_", " ")}</Badge>)}</div>}
                <div className="mt-2">{progress[p.id] && progress[p.id] !== "done" ? <Badge tone="brand">{progress[p.id]}…</Badge> : have?.version === p.version ? <Badge tone="ok"><Check size={10} className="inline" /> installed</Badge> : <Button small onClick={() => install(p.id)}>{have ? `Update to ${p.version}` : "Install"}</Button>}</div>
              </div>
            );
          })}
          {cat && items.length === 0 && <p className="text-xs text-ink-400">No items.</p>}
        </div>
      </Section>
      <Section title="Installed">
        {inst.map((i) => (
          <div key={i.id} className="rounded-xl bg-ink-800 p-2.5">
            <Row label={`${i.name} ${i.version}`} hint={`${i.kind.replace("_", " ")}${i.permissions.length ? ` · permissions: ${i.permissions.join(", ")}` : ""}`}>
              {i.pending_user_install && <Button small onClick={() => api.runStagedInstaller(i.pending_user_install!).catch((e) => toast(String(e), "bad"))}>Run installer</Button>}
              <Button small variant="ghost" title="Version history" onClick={() => api.versions(i.kind, i.id).then((v) => setVersions((x) => ({ ...x, [i.id]: v })))}><History size={12} /></Button>
              <Button small variant="ghost" title="Uninstall" onClick={() => api.uninstallPackage(i.kind, i.id).then(load).catch((e) => toast(String(e), "bad"))}><Trash2 size={12} /></Button>
            </Row>
            {versions[i.id] && <div className="flex gap-1 mt-1">{versions[i.id].map((v) => <Button key={v} small variant={v === i.version ? "primary" : "ghost"} onClick={() => api.setPackageVersion(i.kind, i.id, v).then(load)}>{v}</Button>)}</div>}
          </div>
        ))}
        {inst.length === 0 && <p className="text-xs text-ink-400">Nothing installed yet.</p>}
      </Section>
      <Section title="Trusted publishers" desc="Packages and catalogs must be signed by one of these Ed25519 keys. Add only keys you obtained from the publisher directly.">
        {Object.entries(settings.trust.publishers).map(([n, k]) => (
          <Row key={n} label={n} hint={<code>{k.slice(0, 16)}…{k.slice(-8)}</code>}><Button small variant="ghost" onClick={() => { const p = { ...settings.trust.publishers }; delete p[n]; saveSettings({ ...settings, trust: { publishers: p } }); }}>Remove</Button></Row>
        ))}
        <div className="flex gap-2">
          <input placeholder="Publisher name" value={pub.name} onChange={(e) => setPub({ ...pub, name: e.target.value.slice(0, 40) })} className="rounded bg-ink-700 px-2 py-1 text-xs w-36" />
          <input placeholder="64-hex public key" value={pub.key} onChange={(e) => setPub({ ...pub, key: e.target.value.trim() })} className="rounded bg-ink-700 px-2 py-1 text-xs flex-1 font-mono" />
          <Button small onClick={() => { if (!/^[0-9a-f]{64}$/i.test(pub.key) || !pub.name) return toast("Enter a name and a 64-character hex key", "bad"); saveSettings({ ...settings, trust: { publishers: { ...settings.trust.publishers, [pub.name]: pub.key.toLowerCase() } } }); setPub({ name: "", key: "" }); }}><ShieldCheck size={12} className="inline mr-1" />Trust</Button>
        </div>
      </Section>
    </div>
  );
}

export function IntegrationsPage() {
  const [apps, setApps] = useState<AppStatus[]>([]);
  const { toast } = useStudio();
  useEffect(() => { api.ecosystem().then(setApps).catch(() => {}); }, []);
  return (
    <Section title="FRISTY ecosystem" desc="Installed FRISTY apps are detected through their signed discovery files and talk to FRISTY OS over an authenticated local API (127.0.0.1 only, HMAC-signed, 30 s replay window).">
      <div className="grid grid-cols-2 gap-2">
        {(apps.length ? apps : ["FRISTY Antivirus", "FRISTY PC CHECK", "FRISTY Tweaks", "FRISTY Cleaner", "FRISTY PC Remote", "FRISTY Task Manager", "FRISTY Launcher", "FRISTY AI", "FRISTY Game Translator", "FRISTY PC Manager"].map((n) => ({ id: n, name: n, description: "", installed: false, version: null, api: false, running: null }))).map((a) => (
          <div key={a.id} className="rounded-xl bg-ink-800 p-3">
            <div className="flex justify-between"><b className="text-sm">{a.name}</b>{a.installed ? <Badge tone="ok">{a.running ? "running" : `v${a.version}`}</Badge> : <Badge>not installed</Badge>}</div>
            <p className="text-[11px] text-ink-300 mt-1">{a.description}</p>
            {a.installed && <div className="mt-2 flex gap-2"><Button small onClick={() => api.ecosystemLaunch(a.id).catch((e) => toast(String(e), "bad"))}>Open</Button>{a.api && <Badge tone="brand">API connected</Badge>}</div>}
          </div>
        ))}
      </div>
    </Section>
  );
}

const EXAMPLES = ["Make my desktop purple and black.", "Make my taskbar transparent.", "Create a gaming desktop.", "Make my desktop look futuristic.", "Create a minimal workspace.", "Add CPU and GPU widgets.", "Make my desktop look like macOS.", "Restore my previous desktop design.", "תעשה לי שולחן עבודה כחול ושחור"];

export function AiPage() {
  const { apply, undo, toast, replaceDraft } = useStudio();
  const [q, setQ] = useState("");
  const [r, setR] = useState<AiResult | null>(null);
  const [busy, setBusy] = useState(false);
  const ask = async (text = q) => {
    setBusy(true);
    try { setR(await api.ai(text)); } catch (e) { toast(String(e), "bad"); } finally { setBusy(false); }
  };
  return (
    <div>
      <Section title="AI Desktop Designer" desc="Describe the desktop you want. Requests are turned into a validated theme — never into commands — and nothing changes until you review and apply it. The built-in interpreter runs offline (English and Hebrew).">
        <form onSubmit={(e) => { e.preventDefault(); ask(); }} className="flex gap-2">
          <input value={q} onChange={(e) => setQ(e.target.value)} placeholder="e.g. Make my desktop look futuristic with CPU and GPU widgets" className="flex-1 rounded-lg bg-ink-700 px-3 py-2 text-sm" aria-label="Describe your desktop" />
          <Button disabled={busy || !q.trim()}><Sparkles size={14} className="inline mr-1" />Design</Button>
        </form>
        <div className="flex flex-wrap gap-1">{EXAMPLES.map((x) => <button key={x} onClick={() => { setQ(x); ask(x); }} className="rounded-full bg-ink-700 px-2.5 py-1 text-[11px] hover:bg-ink-600">{x}</button>)}</div>
      </Section>
      {r && (
        <Section title="Proposal">
          <ul className="list-disc pl-5 text-[13px] space-y-1">{r.proposal.explanation.map((x, i) => <li key={i}>{x}</li>)}</ul>
          {r.undo ? <Button onClick={undo}><Undo2 size={14} className="inline mr-1" />Restore previous design</Button> : r.preview && r.proposal.actions.length > 0 && (
            <>
              <DesktopPreview theme={r.preview} height={260} />
              {r.plan && <PlanView plan={r.plan} />}
              <div className="flex gap-2"><Button onClick={() => apply(r.preview!)}>Apply</Button><Button variant="ghost" onClick={() => { replaceDraft(r.preview!); toast("Loaded into the editor — fine-tune it in the design pages", "ok"); }}>Edit first</Button></div>
            </>
          )}
        </Section>
      )}
    </div>
  );
}

export function PhonePage() {
  const { toast } = useStudio();
  const [info, setInfo] = useState<RemoteInfo | null>(null);
  const [pair, setPair] = useState<{ url: string; qr_svg: string; expires_at: number } | null>(null);
  const [allowUpdates, setAllowUpdates] = useState(true);
  const [st, setSt] = useState<UpdateStatus | null>(null);
  const load = () => api.remoteInfo().then(setInfo).catch(() => {});
  useEffect(() => {
    load();
    api.updateAction({ action: "status" }).then(setSt).catch(() => {});
    const t = setInterval(load, 5000);
    let un: (() => void) | undefined;
    on<UpdateStatus>("update-status", setSt).then((u) => (un = u));
    return () => { clearInterval(t); un?.(); };
  }, []);
  const act = (a: Record<string, unknown>) => api.updateAction(a).then(setSt).catch((e) => toast(String(e), "bad"));
  return (
    <div>
      <Section title="Update FRISTY from your phone" desc="Pair your phone once by scanning a QR code. Your phone can then see installed versions and start updates of FRISTY OS and your Store items over your home network — no app install required (the FRISTY PC Remote app uses the same secure API).">
        <Toggle label="Allow phone access on my local network" checked={!!info?.enabled} onChange={(v) => api.remoteEnable(v).then(setInfo).catch((e) => toast(String(e), "bad"))} hint={info?.running ? `Listening at ${info.address ?? "this PC"}` : "Off — nothing listens on the network"} />
        {info?.enabled && (
          <>
            <Toggle label="Paired phone may install updates" checked={allowUpdates} onChange={setAllowUpdates} hint="Off = the phone can only view versions" />
            <Button onClick={() => api.remotePair(allowUpdates).then(setPair).catch((e) => toast(String(e), "bad"))}><QrCode size={14} className="inline mr-1" />Pair a phone</Button>
          </>
        )}
        {pair && (
          <div className="flex gap-4 items-center rounded-xl bg-white p-4 text-black w-fit">
            <div className="w-[240px]" dangerouslySetInnerHTML={{ __html: pair.qr_svg }} />
            <div className="text-xs max-w-[260px] space-y-2">
              <p><b>Scan with your phone's camera.</b> The phone must be on the same Wi-Fi network.</p>
              <p>The code works once and expires at {new Date(pair.expires_at * 1000).toLocaleTimeString()}.</p>
              <p className="text-[10px] opacity-60">Windows may ask whether FRISTY OS may use private networks — allow it for phone access.</p>
            </div>
          </div>
        )}
        <p className="text-[11px] text-ink-400">Security: every phone request is signed with a per-device key that never travels over the network, expires after 30 seconds and cannot be replayed. Only packages signed by your trusted publishers can be installed, exactly as on the PC. Each action is logged below and shown as a notification.</p>
      </Section>
      <Section title="Paired phones">
        {info?.devices.map((d) => (
          <Row key={d.id} label={d.name} hint={`${d.scopes.includes("update") ? "can update" : "view only"} · paired ${new Date(d.paired_at * 1000).toLocaleDateString()}${d.last_seen ? ` · last seen ${new Date(d.last_seen * 1000).toLocaleString()}` : ""}`}>
            <Button small variant="danger" onClick={() => api.remoteRevoke(d.id).then(load)}>Revoke</Button>
          </Row>
        ))}
        {!info?.devices.length && <p className="text-xs text-ink-400">No phones paired.</p>}
      </Section>
      <Section title="Updates" right={<div className="flex gap-2"><Button small variant="ghost" onClick={() => act({ action: "check_updates" })}><RefreshCw size={12} className="inline mr-1" />Check for updates</Button><Button small onClick={() => act({ action: "update_all" })}><Download size={12} className="inline mr-1" />Update all</Button></div>}>
        <Row label="FRISTY OS" hint={st?.fristy_os_update ? `Version ${st.fristy_os_update} available` : "Up to date (or no store server configured)"}>
          <span className="text-xs">{st?.fristy_os_version}</span>
          {st?.fristy_os_update && <Button small onClick={() => act({ action: "update_fristy_os" })}>Update</Button>}
        </Row>
        {st?.packages.map((p) => (
          <Row key={p.id} label={p.name} hint={p.latest ? `${p.installed} → ${p.latest}` : p.installed}>
            {p.latest ? <Button small onClick={() => act({ action: "update_package", id: p.id })}>Update</Button> : <Badge tone="ok">up to date</Badge>}
          </Row>
        ))}
        {st?.busy && <Badge tone="brand">Updating…</Badge>}
        {st?.last_result && <p className="text-xs text-ink-300">{st.last_result}</p>}
      </Section>
      <Section title="Activity log">
        {info?.audit.map((a, i) => <div key={i} className="text-[11px] text-ink-300 flex gap-2"><span className="tabular-nums text-ink-400">{new Date(a.at * 1000).toLocaleString()}</span><Smartphone size={11} />{a.device_name}: {a.action.replace(/_/g, " ")} — {a.outcome}</div>)}
        {!info?.audit.length && <p className="text-xs text-ink-400">No activity yet.</p>}
      </Section>
    </div>
  );
}

export function RecoveryPage() {
  const { boot, toast, undo, redo, reloadBoot } = useStudio();
  const [snaps, setSnaps] = useState<SnapshotMeta[]>([]);
  const [orig, setOrig] = useState<OriginalValue[]>([]);
  const [confirm, setConfirm] = useState(false);
  const [label, setLabel] = useState("");
  const load = () => { api.snapshots().then(setSnaps).catch(() => {}); api.originals().then(setOrig).catch(() => {}); };
  useEffect(load, []);
  return (
    <div>
      <Section title="Emergency" desc={`Press ${boot.emergency_hotkey} at any time — even if FRISTY's UI is frozen — to close every FRISTY surface and bring back the Windows taskbar. If FRISTY crashes, the watchdog does this automatically.`}>
        <div className="flex gap-2">
          <Button variant="ghost" onClick={() => api.emergency().then(() => toast("FRISTY surfaces closed; Windows taskbar shown", "ok"))}>Emergency restore now</Button>
          <Button variant="ghost" onClick={undo}><Undo2 size={14} className="inline mr-1" />Undo last change</Button>
          <Button variant="ghost" onClick={redo}><Redo2 size={14} className="inline mr-1" />Redo</Button>
        </div>
      </Section>
      <Section title="Restore Windows defaults" desc="Puts back every Windows setting exactly as it was before FRISTY first changed it, stops all FRISTY surfaces and removes FRISTY context-menu entries. Your FRISTY themes and snapshots are kept.">
        {!confirm ? <Button variant="danger" onClick={() => setConfirm(true)}><RotateCcw size={14} className="inline mr-1" />Restore Windows defaults…</Button> : (
          <div className="flex gap-2 items-center"><span className="text-sm">Restore {orig.length} original setting(s)?</span>
            <Button variant="danger" onClick={() => api.restoreDefaults().then((r) => { toast(r.errors.length ? `Restored with ${r.errors.length} error(s): ${r.errors[0]}` : `Restored ${r.restored.length} setting(s)`, r.errors.length ? "bad" : "ok"); setConfirm(false); load(); reloadBoot(); }).catch((e) => toast(String(e), "bad"))}>Yes, restore</Button>
            <Button variant="ghost" onClick={() => setConfirm(false)}>Cancel</Button></div>
        )}
      </Section>
      <Section title="Original Windows values" desc="Captured the first time FRISTY changed each setting. Restore any one individually.">
        {orig.map((o) => (
          <Row key={o.key + o.name} label={`${o.key.split("\\").pop()}\\${o.name || "(default)"}`} hint={`${o.data ? `${o.data.value}` : "did not exist"} · ${new Date(o.captured_at).toLocaleString()}`}>
            <Button small variant="ghost" onClick={() => api.restoreSetting(o.key, o.name).then(() => { toast("Restored", "ok"); load(); }).catch((e) => toast(String(e), "bad"))}>Restore</Button>
          </Row>
        ))}
        {orig.length === 0 && <p className="text-xs text-ink-400">FRISTY has not changed any Windows setting yet.</p>}
      </Section>
      <Section title="Configuration snapshots" right={<div className="flex gap-2"><input value={label} onChange={(e) => setLabel(e.target.value)} placeholder="Snapshot name" className="rounded bg-ink-700 px-2 py-1 text-xs" /><Button small onClick={() => api.saveSnapshot(label || "Manual snapshot").then(() => { setLabel(""); load(); toast("Snapshot saved", "ok"); }).catch((e) => toast(String(e), "bad"))}>Save snapshot</Button></div>}>
        {snaps.map((s) => (
          <Row key={s.id} label={s.label} hint={`${new Date(s.created_at).toLocaleString()}${s.automatic ? " · automatic" : ""}`}>
            <Button small variant="ghost" onClick={() => api.restoreSnapshot(s.id).then(() => toast("Snapshot restored", "ok")).catch((e) => toast(String(e), "bad"))}>Restore</Button>
            <Button small variant="ghost" onClick={() => api.deleteSnapshot(s.id).then(load)}><Trash2 size={12} /></Button>
          </Row>
        ))}
      </Section>
      <Section title="Safe mode" desc="Safe mode starts FRISTY with every surface off. FRISTY enters it by itself after 3 failed starts, and restores Windows defaults after 5.">
        <Toggle label="Safe mode now" checked={boot.safe_mode} onChange={(v) => api.setSafeMode(v, false).then(reloadBoot).catch((e) => toast(String(e), "bad"))} />
        <Button small variant="ghost" onClick={() => api.setSafeMode(true, true).then(() => toast("FRISTY will start in safe mode next time", "ok"))}>Start in safe mode next time</Button>
      </Section>
    </div>
  );
}

export function PerformancePage() {
  const { settings, saveSettings } = useStudio();
  const g = settings.gaming;
  const [u, setU] = useState<{ self_cpu_percent: number | null; self_ram_bytes: number | null; surfaces: string[]; budget: any } | null>(null);
  useEffect(() => { const f = () => api.resourceUsage().then(setU).catch(() => {}); f(); const t = setInterval(f, 2000); return () => clearInterval(t); }, []);
  const upd = (p: Partial<typeof g>) => saveSettings({ ...settings, gaming: { ...g, ...p } });
  const [exe, setExe] = useState("");
  return (
    <div>
      <Section title="Resource usage (measured)" desc="FRISTY OS's own CPU and memory, measured from Windows process counters (main process; each surface also runs a WebView2 process).">
        <Row label="CPU"><span className="text-sm tabular-nums">{fmtPct(u?.self_cpu_percent) ?? "—"}</span></Row>
        <Row label="Memory (working set)"><span className="text-sm tabular-nums">{fmtBytes(u?.self_ram_bytes)}</span></Row>
        <Row label="Running surfaces"><span className="text-xs">{u?.surfaces.join(", ") || "none"}</span></Row>
        {u?.budget && <Row label="Current mode"><span className="flex gap-1">{u.budget.gaming && <Badge tone="brand">gaming</Badge>}{!u.budget.animations && <Badge>animations paused</Badge>}{!u.budget.wallpaper_running && <Badge>wallpaper paused</Badge>}<Badge>poll {u.budget.metrics_interval_ms || "off"} ms</Badge></span></Row>}
      </Section>
      <Section title="Gaming" desc="Fullscreen games are detected with Windows' own notification state API. FRISTY never touches Windows security features.">
        <Toggle label="Pause live wallpapers in fullscreen" checked={g.pause_wallpaper_in_fullscreen} onChange={(v) => upd({ pause_wallpaper_in_fullscreen: v })} />
        <Toggle label="Pause animations in fullscreen" checked={g.pause_animations_in_fullscreen} onChange={(v) => upd({ pause_animations_in_fullscreen: v })} />
        <Toggle label="Hide desktop widgets in fullscreen" checked={g.hide_widgets_in_fullscreen} onChange={(v) => upd({ hide_widgets_in_fullscreen: v })} />
        <Row label="Always treat as games" hint="Executable names, for borderless games">
          <input value={exe} onChange={(e) => setExe(e.target.value.replace(/[^\w.\- ]/g, ""))} placeholder="game.exe" className="rounded bg-ink-700 px-2 py-1 text-xs w-32" />
          <Button small onClick={() => { if (exe) { upd({ game_exes: [...new Set([...g.game_exes, exe])] }); setExe(""); } }}>Add</Button>
        </Row>
        {g.game_exes.length > 0 && <div className="flex flex-wrap gap-1">{g.game_exes.map((x) => <button key={x} onClick={() => upd({ game_exes: g.game_exes.filter((y) => y !== x) })} className="rounded-full bg-ink-700 px-2 py-0.5 text-[11px]">{x} ×</button>)}</div>}
      </Section>
      <Section title="Power & memory">
        <Toggle label="Low-memory mode" checked={g.low_memory_mode} onChange={(v) => upd({ low_memory_mode: v })} hint="Static wallpaper frame, fewer background tasks" />
        <Toggle label="Low-power mode" checked={g.low_power_mode} onChange={(v) => upd({ low_power_mode: v })} hint="Animations off, slower polling" />
        <Slider label="Battery saver below" value={g.battery_saver_threshold} min={0} max={60} unit="%" onChange={(v) => upd({ battery_saver_threshold: v })} />
      </Section>
    </div>
  );
}

export function CompatibilityPage() {
  const { boot } = useStudio();
  const tone = (k: string) => (k === "native" ? "ok" : k === "fristy_component" ? "brand" : k === "unofficial" ? "warn" : "bad") as any;
  const label = (k: string) => ({ native: "Windows API", fristy_component: "FRISTY component", unofficial: "Unofficial", unsupported: "Not supported" }[k] ?? k);
  return (
    <Section title={`Compatibility — ${boot.windows}`} desc="What FRISTY can do on this PC and how. 'Unofficial' features rely on undocumented but non-invasive behaviour; they are opt-in and always reversible.">
      <div className="divide-y divide-ink-700">
        {boot.caps.entries.map((e) => (
          <div key={e.feature} className="py-2 flex items-start justify-between gap-4">
            <div><div className="text-[13px]">{e.feature.replace(/_/g, " ")}</div>{"reason" in e.support && <div className="text-[11px] text-ink-400 max-w-2xl">{e.support.reason}</div>}{"note" in e.support && <div className="text-[11px] text-ink-400 max-w-2xl">{e.support.note}</div>}</div>
            <Badge tone={tone(e.support.kind)}>{label(e.support.kind)}</Badge>
          </div>
        ))}
      </div>
    </Section>
  );
}

export function SettingsPage() {
  const { settings, saveSettings, boot } = useStudio();
  const [host, setHost] = useState(settings.store_host ?? "");
  return (
    <div>
      <Section title="General">
        <Select label="Language / שפה" value={settings.language} options={[{ value: "en", label: "English" }, { value: "he", label: "עברית" }]} onChange={(v) => saveSettings({ ...settings, language: v })} />
        <Toggle label="Start with Windows" checked={settings.autostart} onChange={(v) => saveSettings({ ...settings, autostart: v })} hint="Per-user Run entry; removed on uninstall" />
      </Section>
      <Section title="FRISTY Store server">
        <Row label="Store host" hint="HTTPS host serving /v1/catalog.json and catalog.sig"><input value={host} onChange={(e) => setHost(e.target.value.trim())} placeholder="store.example.com" className="rounded bg-ink-700 px-2 py-1 text-xs w-56" /><Button small onClick={() => saveSettings({ ...settings, store_host: host || null })}>Save</Button></Row>
      </Section>
      <Section title="AI">
        <Select label="AI provider" value={settings.ai_provider} options={[{ value: "offline", label: "Offline interpreter (nothing leaves this PC)" }, { value: "fristy_ai", label: "FRISTY AI app (if installed)" }]} onChange={(v) => saveSettings({ ...settings, ai_provider: v })} />
      </Section>
      <Section title="Privacy" desc="All configuration is stored locally in %LOCALAPPDATA%\\FRISTY. FRISTY OS contains no analytics or telemetry code.">
        <Toggle label="Anonymous usage analytics" checked={false} onChange={() => {}} disabled hint="Off and not implemented in this build" />
      </Section>
      <Section title="About">
        <Row label="Version"><span className="text-xs">{boot.version}</span></Row>
        <Row label="Running in"><span className="text-xs">{isDesktop ? "FRISTY OS desktop app" : "Browser preview"}</span></Row>
      </Section>
    </div>
  );
}

const DOCS = ["PRIVACY_POLICY", "TERMS_OF_SERVICE", "EULA", "SECURITY_POLICY", "THIRD_PARTY_LICENSES", "VULNERABILITY_DISCLOSURE"];
export function LegalPage() {
  const { settings } = useStudio();
  const [doc, setDoc] = useState(DOCS[0]);
  const [lang, setLang] = useState(settings.language);
  const [text, setText] = useState("");
  useEffect(() => { ext.legalDoc(doc, lang).then(setText).catch(() => setText("Documents are available in the desktop app and in docs/legal of the source.")); }, [doc, lang]);
  return (
    <Section title="Legal documents" desc={<Badge tone="warn">Drafts — require review by a qualified lawyer before public distribution</Badge>}>
      <div className="flex flex-wrap gap-1">{DOCS.map((d) => <button key={d} onClick={() => setDoc(d)} className={`rounded-full px-2.5 py-1 text-[11px] ${doc === d ? "bg-brand-600 text-white" : "bg-ink-700"}`}>{d.replace(/_/g, " ")}</button>)}
        <button onClick={() => setLang(lang === "en" ? "he" : "en")} className="ml-auto rounded-full bg-ink-700 px-2.5 py-1 text-[11px]">{lang === "en" ? "עברית" : "English"}</button></div>
      <pre dir={lang === "he" ? "rtl" : "ltr"} className="whitespace-pre-wrap text-[12px] leading-relaxed text-ink-200 bg-ink-900 rounded-xl p-4 max-h-[60vh] overflow-auto font-sans">{text}</pre>
    </Section>
  );
}

export const _icons = { Package };
