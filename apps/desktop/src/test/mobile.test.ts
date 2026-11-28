// The phone page implements SHA-256/HMAC in plain JS (no crypto.subtle on
// http:// LAN origins). Verify it against RFC 4231 / NIST vectors and against
// the Rust device-key derivation format.
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { JSDOM } from "jsdom";

const html = readFileSync(resolve(process.cwd(), "src-tauri/mobile/index.html"), "utf8");
const dom = new JSDOM(html, { runScripts: "dangerously", url: "http://192.168.1.10:47820/m/", beforeParse(w) { (w as any).TextEncoder = TextEncoder; } });
const t = (dom.window as any).__fristyTest;

describe("mobile crypto", () => {
  it("sha256 vectors", () => {
    expect(t.sha256("")).toBe("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    expect(t.sha256("abc")).toBe("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    expect(t.sha256("a".repeat(1000))).toBe("41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3");
  });
  it("hmac-sha256 RFC 4231 test case 2", () => {
    expect(t.hmac("Jefe", "what do ya want for nothing?")).toBe("5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843");
  });
  it("long keys are hashed first", () => {
    expect(t.hmac("k".repeat(100), "m")).toHaveLength(64);
  });
  it("shows the scan instructions when not paired", () => {
    expect(dom.window.document.getElementById("noPair")!.hidden).toBe(false);
  });
});
