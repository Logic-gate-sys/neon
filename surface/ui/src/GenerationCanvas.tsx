import { useEffect, useRef, useState } from "react";
import { SlidersHorizontal } from "lucide-react";
import katex from "katex";
import "katex/dist/katex.min.css";
import { emit } from "./bridge";

type Tab = "explore" | "derive" | "animate";
export default function GenerationCanvas() {
  const [tab, setTab] = useState<Tab>("explore");
  const [mass, setMass] = useState(2.4);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const onMessage = (event: MessageEvent) => {
      const message = event.data as { type?: string; name?: string; value?: number };
      if (message.type === "surface.variable" && message.name === "mass" && typeof message.value === "number") {
        setMass(Math.min(5, Math.max(0.5, message.value)));
      }
    };
    window.chrome?.webview?.addEventListener("message", onMessage);
  }, []);
  const formula = katex.renderToString("F = m \\cdot a", { throwOnError: false });
  useEffect(() => {
    const canvas = canvasRef.current;
    const context = canvas?.getContext("2d");
    if (!canvas || !context) return;
    const width = canvas.width = canvas.clientWidth * devicePixelRatio;
    const height = canvas.height = canvas.clientHeight * devicePixelRatio;
    context.scale(devicePixelRatio, devicePixelRatio);
    const w = width / devicePixelRatio, h = height / devicePixelRatio;
    context.clearRect(0, 0, w, h);
    context.strokeStyle = "rgba(156, 169, 193, .55)";
    context.lineWidth = 1;
    context.beginPath();
    for (let x = 0; x <= w; x += 28) { context.moveTo(x, 0); context.lineTo(x, h); }
    for (let y = 0; y <= h; y += 28) { context.moveTo(0, y); context.lineTo(w, y); }
    context.stroke();
    context.strokeStyle = "#9aaee9";
    context.lineWidth = 2;
    context.beginPath();
    for (let x = 0; x < w; x += 2) {
      const y = h * .72 - Math.sin(x / 46) * (mass * 5) - x * .18;
      x === 0 ? context.moveTo(x, y) : context.lineTo(x, y);
    }
    context.stroke();
  }, [mass]);
  return <div className="generation-body">
    <div className="canvas-tabs">{(["explore","derive","animate"] as Tab[]).map(item => <button key={item} className={tab === item ? "canvas-tab selected" : "canvas-tab"} onClick={() => setTab(item)}>{item[0].toUpperCase()+item.slice(1)}</button>)}</div>
    <div className="canvas-grid">
      <div className="source-panel"><span className="eyebrow">SOURCE VARIABLE</span><div className="formula" dangerouslySetInnerHTML={{ __html: formula }}/><div className="source-chip">Script.pdf · line 18</div><div className="slider-label"><span>Mass (m)</span><strong>{mass.toFixed(1)} kg</strong></div><input type="range" min="0.5" max="5" step="0.1" value={mass} onChange={e => { const value = Number(e.target.value); setMass(value); emit({ type: "canvas.variable", name: "mass", value }); }}/><p className="muted small">Linked to the highlighted variable in your source document.</p></div>
      <div className="plot-panel"><div className="plot-heading"><span>{tab === "animate" ? "Motion preview" : tab === "derive" ? "Derived response" : "Live response"}</span><span className="live-indicator"><i/> Updated</span></div>{tab === "derive" ? <svg className="force-diagram" viewBox="0 0 360 150" role="img" aria-label="Force diagram"><path d="M48 108 H312 M180 18 V132" stroke="rgba(174,187,211,.35)" strokeWidth="1"/><rect x="143" y="55" width="74" height="48" rx="8" fill="rgba(150,170,211,.16)" stroke="#9aaee9"/><path d="M180 55 V20 M180 20 l-6 8 M180 20 l6 8" stroke="#a9bce8" strokeWidth="2" fill="none"/><text x="193" y="28" fill="#cbd6ed" fontSize="10">F = {(mass * 9.8).toFixed(1)} N</text><text x="180" y="124" textAnchor="middle" fill="#aeb7c9" fontSize="10">m = {mass.toFixed(1)} kg</text></svg> : <canvas ref={canvasRef}/>}<div className="plot-caption">{tab === "animate" ? "Preview is illustrative; no external app changes are made." : "Illustrative relationship · acceleration held constant"}</div></div>
    </div>
    <div className="canvas-bottom"><span className="muted small">Changes stay local until you apply them.</span><button className="secondary-button"><SlidersHorizontal size={14}/> Adjust view</button></div>
  </div>;
}