import { useEffect, useRef, useState } from "react";
import init, { GBAEngine } from "gba-core";

const W = 240;
const H = 160;
const FRAME_MS = 1000 / 59.7275;
const MAX_STEPS_PER_FRAME = 1_000_000;
// cpu, arm, thumb, memory, interrupt
const DEBUG = [0, 0, 0, 0, 0];

declare global {
  interface Window {
    perf?: boolean;
  }
}

const KEY_MAP: Record<string, number> = {
  KeyK: 0, // A
  KeyJ: 1, // B
  KeyM: 2, // Select
  KeyN: 3, // Start
  KeyD: 4, // Right
  KeyA: 5, // Left
  KeyW: 6, // Up
  KeyS: 7, // Down
  KeyI: 8, // R
  KeyU: 9, // L
};

const CONTROLS: { gba: string; key: string }[] = [
  { gba: "Up", key: "W" },
  { gba: "Left", key: "A" },
  { gba: "Down", key: "S" },
  { gba: "Right", key: "D" },
  { gba: "A", key: "K" },
  { gba: "B", key: "J" },
  { gba: "L", key: "U" },
  { gba: "R", key: "I" },
  { gba: "Start", key: "N" },
  { gba: "Select", key: "M" },
];

const KEY_FOR = (gba: string) =>
  CONTROLS.find((c) => c.gba === gba)?.key ?? "";

export default function App() {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const fileRef = useRef<HTMLInputElement>(null);
  const engineRef = useRef<GBAEngine | null>(null);
  const memoryRef = useRef<WebAssembly.Memory | null>(null);
  const rafRef = useRef(0);
  const lastRef = useRef(0);
  const accRef = useRef(0);
  const heldRef = useRef<Set<number>>(new Set());
  const statsRef = useRef({ emu: 0, draw: 0, frames: 0, draws: 0, rafs: 0 });

  const [ready, setReady] = useState(false);
  const [romName, setRomName] = useState("");
  const [paused, setPaused] = useState(false);

  useEffect(() => {
    let cancelled = false;
    init().then((wasm) => {
      if (cancelled) return;
      memoryRef.current = wasm.memory;
      setReady(true);
    });
    return () => {
      cancelled = true;
      cancelAnimationFrame(rafRef.current);
      engineRef.current?.free();
      engineRef.current = null;
    };
  }, []);

  // keyboard input
  useEffect(() => {
    function setKey(key: number, released: boolean) {
      const engine = engineRef.current;
      if (!engine) return;

      // only forward actual state changes
      if (released) {
        if (!heldRef.current.delete(key)) return;
      } else {
        if (heldRef.current.has(key)) return;
        heldRef.current.add(key);
      }
      engine.update_key(key, released);
    }

    function onKeyDown(e: KeyboardEvent) {
      // console.log("pressed key" + e.code);
      const key = KEY_MAP[e.code];
      if (key === undefined) return;
      e.preventDefault();
      if (e.repeat) return;
      setKey(key, false);
    }

    function onKeyUp(e: KeyboardEvent) {
      const key = KEY_MAP[e.code];
      if (key === undefined) return;
      e.preventDefault();
      setKey(key, true);
    }

    // avoid keys getting stuck if the window loses focus while held
    function releaseAll() {
      for (const key of Array.from(heldRef.current)) {
        setKey(key, true);
      }
    }

    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("keyup", onKeyUp);
    window.addEventListener("blur", releaseAll);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("keyup", onKeyUp);
      window.removeEventListener("blur", releaseAll);
    };
  }, []);

  function frame(now: number) {
    const engine = engineRef.current;
    const memory = memoryRef.current;
    const ctx = canvasRef.current?.getContext("2d");
    if (!engine || !memory || !ctx) return;

    accRef.current += Math.min(now - lastRef.current, 100);
    lastRef.current = now;

    const s = statsRef.current;
    let drew = false;

    const emuStart = performance.now();
    while (accRef.current >= FRAME_MS) {
      accRef.current -= FRAME_MS;
      for (let i = 0; i < MAX_STEPS_PER_FRAME; i++) {
        if (engine.step()) {
          drew = true;
          s.frames++;
          break;
        }
      }
    }
    s.emu += performance.now() - emuStart;

    if (drew) {
      const drawStart = performance.now();
      const pixels = new Uint8ClampedArray(
        memory.buffer,
        engine.get_screen_pointer(),
        W * H * 4,
      );
      ctx.putImageData(new ImageData(pixels, W, H), 0, 0);
      s.draw += performance.now() - drawStart;
      s.draws++;
    }

    if (++s.rafs === 60) {
      if (window.perf) {
        console.log(
          `emu ${(s.emu / s.frames).toFixed(2)} ms/frame, ` +
          `draw ${(s.draw / s.draws).toFixed(2)} ms, ` +
          `${(s.frames / s.rafs).toFixed(2)} frames/rAF`,
        );
      }
      statsRef.current = { emu: 0, draw: 0, frames: 0, draws: 0, rafs: 0 };
    }

    rafRef.current = requestAnimationFrame(frame);
  } async function onFile(e: React.ChangeEvent<HTMLInputElement>) {
    const file = e.target.files?.[0];
    e.target.value = "";
    if (!file || !memoryRef.current) return;

    cancelAnimationFrame(rafRef.current);
    engineRef.current?.free();
    engineRef.current = null;
    heldRef.current.clear(); // new engine starts with all keys released

    const rom = new Uint8Array(await file.arrayBuffer());
    engineRef.current = new GBAEngine(rom, new Uint8Array(DEBUG));
    setRomName(file.name);
    setPaused(false);

    accRef.current = 0;
    lastRef.current = performance.now();
    rafRef.current = requestAnimationFrame(frame);
  }

  function togglePause() {
    if (!engineRef.current) return;

    if (paused) {
      // reset timers so the time spent paused isn't "caught up" as a burst of frames
      accRef.current = 0;
      lastRef.current = performance.now();
      rafRef.current = requestAnimationFrame(frame);
    } else {
      cancelAnimationFrame(rafRef.current);
    }
    setPaused(!paused);
  }

  return (
    <div
      style={{
        minHeight: "100vh",
        background: "radial-gradient(1200px 600px at 50% -10%, #1d1f26 0%, #121212 60%)",
        color: "#e0e0e0",
        display: "flex",
        flexDirection: "column",
        alignItems: "center",
        padding: 24,
        boxSizing: "border-box",
        fontFamily:
          "system-ui, -apple-system, 'Segoe UI', Roboto, Helvetica, Arial, sans-serif",
      }}
    >
      <h1
        style={{
          margin: "4px 0 20px",
          fontSize: 22,
          fontWeight: 600,
          letterSpacing: 0.5,
          color: "#f2f2f2",
        }}
      >
        <span style={{ color: "#7aa2f7" }}>rust</span> gba emulator
      </h1>

      <input
        ref={fileRef}
        type="file"
        accept=".gba"
        onChange={onFile}
        style={{ display: "none" }}
      />

      <div style={{ display: "flex", gap: 10, alignItems: "center" }}>
        <button
          disabled={!ready}
          onClick={() => fileRef.current?.click()}
          style={btnStyle(true, !ready)}
        >
          {romName ? "Load another ROM" : "Select ROM"}
        </button>
        <button
          disabled={!romName}
          onClick={togglePause}
          style={btnStyle(false, !romName)}
        >
          {paused ? "▶ Resume" : "⏸ Pause"}
        </button>
      </div>
      {romName && (
        <span style={{ marginTop: 10, fontSize: 13, color: "#9aa0aa" }}>
          {romName}
        </span>
      )}

      <div style={{ marginTop: 20 }}>
        <div
          style={{
            padding: 10,
            borderRadius: 14,
            background: "#0a0a0a",
            border: "1px solid #2a2a2a",
            boxShadow: "0 10px 40px rgba(0,0,0,0.5)",
          }}
        >
          <canvas
            ref={canvasRef}
            width={W}
            height={H}
            style={{
              width: W * 3,
              height: H * 3,
              imageRendering: "pixelated",
              background: "#000",
              borderRadius: 6,
              display: "block",
            }}
          />
        </div>
      </div>

      <div style={{ marginTop: 28, width: "100%", maxWidth: 560 }}>
        <ControlsDiagram />
      </div>
    </div>
  );
}

function btnStyle(primary: boolean, disabled: boolean): React.CSSProperties {
  return {
    padding: "8px 16px",
    borderRadius: 8,
    border: "1px solid " + (primary ? "#3a4a7a" : "#3a3a3a"),
    background: disabled ? "#2a2a2a" : primary ? "#2b3a63" : "#242424",
    color: disabled ? "#666" : "#e8e8e8",
    fontSize: 14,
    cursor: disabled ? "default" : "pointer",
    transition: "background 0.15s",
  };
}

// Keyboard-key chip
function Key({ children }: { children: React.ReactNode }) {
  return (
    <span
      style={{
        display: "inline-block",
        minWidth: 18,
        textAlign: "center",
        padding: "3px 7px",
        borderRadius: 5,
        background: "#1b1b1b",
        border: "1px solid #3a3a3a",
        borderBottom: "2px solid #555",
        fontFamily: "ui-monospace, SFMono-Regular, Menlo, monospace",
        fontSize: 12,
        fontWeight: 600,
        color: "#e8e8e8",
      }}
    >
      {children}
    </span>
  );
}

// One label pointing at a button on the diagram: a dot, a line, and a key chip.
function Callout({
  gba,
  side,
}: {
  gba: string;
  side: "left" | "right";
}) {
  const line = (
    <span
      style={{
        height: 1,
        width: 22,
        background: "#4a4a4a",
        display: "inline-block",
      }}
    />
  );
  const dot = (
    <span
      style={{
        width: 6,
        height: 6,
        borderRadius: "50%",
        background: "#7aa2f7",
        display: "inline-block",
        flex: "0 0 auto",
      }}
    />
  );
  const label = (
    <span style={{ fontSize: 12, color: "#9aa0aa" }}>{gba}</span>
  );
  return (
    <div
      style={{
        display: "flex",
        alignItems: "center",
        gap: 8,
        flexDirection: side === "left" ? "row" : "row-reverse",
      }}
    >
      {dot}
      {line}
      <Key>{KEY_FOR(gba)}</Key>
      {label}
    </div>
  );
}

function ControlsDiagram() {
  return (
    <div
      style={{
        border: "1px solid #2a2a2a",
        borderRadius: 14,
        background: "linear-gradient(180deg, #1a1b20, #141519)",
        padding: 20,
      }}
    >
      <h3
        style={{
          margin: "0 0 16px",
          fontSize: 14,
          fontWeight: 600,
          color: "#cfd3da",
          textAlign: "center",
          letterSpacing: 0.5,
        }}
      >
        CONTROLS
      </h3>

      <div
        style={{
          display: "grid",
          gridTemplateColumns: "1fr auto 1fr",
          alignItems: "center",
          gap: 16,
        }}
      >
        {/* left callouts: d-pad */}
        <div
          style={{
            display: "flex",
            flexDirection: "column",
            gap: 12,
            alignItems: "flex-start",
          }}
        >
          <Callout gba="Up" side="left" />
          <Callout gba="Left" side="left" />
          <Callout gba="Down" side="left" />
          <Callout gba="Right" side="left" />
          <Callout gba="L" side="left" />
        </div>

        {/* the GBA */}
        <GBASvg />

        {/* right callouts: face buttons */}
        <div
          style={{
            display: "flex",
            flexDirection: "column",
            gap: 12,
            alignItems: "flex-end",
          }}
        >
          <Callout gba="A" side="right" />
          <Callout gba="B" side="right" />
          <Callout gba="R" side="right" />
          <Callout gba="Start" side="right" />
          <Callout gba="Select" side="right" />
        </div>
      </div>
    </div>
  );
}

// A small stylized GBA.
function GBASvg() {
  return (
    <svg
      width={200}
      height={130}
      viewBox="0 0 200 130"
      style={{ display: "block", margin: "0 auto" }}
    >
      {/* shoulder buttons */}
      <rect x="18" y="4" width="34" height="12" rx="4" fill="#2b2d33" stroke="#43464e" />
      <rect x="148" y="4" width="34" height="12" rx="4" fill="#2b2d33" stroke="#43464e" />

      {/* body */}
      <rect
        x="6"
        y="14"
        width="188"
        height="108"
        rx="22"
        fill="#2f3138"
        stroke="#44474f"
        strokeWidth="1.5"
      />

      {/* screen */}
      <rect x="58" y="30" width="84" height="60" rx="4" fill="#15171c" stroke="#53565f" />
      <rect x="68" y="36" width="64" height="48" rx="2" fill="#0d1b2e" />

      {/* d-pad */}
      <g fill="#1d1f24" stroke="#4a4d55">
        <rect x="26" y="62" width="12" height="36" rx="2" />
        <rect x="14" y="74" width="36" height="12" rx="2" />
      </g>

      {/* A / B */}
      <circle cx="170" cy="70" r="9" fill="#3a2b4a" stroke="#6a4f8a" />
      <text x="170" y="74" fontSize="8" fill="#c9b6e0" textAnchor="middle">A</text>
      <circle cx="150" cy="86" r="9" fill="#3a2b4a" stroke="#6a4f8a" />
      <text x="150" y="90" fontSize="8" fill="#c9b6e0" textAnchor="middle">B</text>

      {/* start / select */}
      <g>
        <rect x="84" y="100" width="14" height="5" rx="2.5" fill="#1d1f24" stroke="#4a4d55" />
        <rect x="104" y="100" width="14" height="5" rx="2.5" fill="#1d1f24" stroke="#4a4d55" />
      </g>
    </svg>
  );
}
