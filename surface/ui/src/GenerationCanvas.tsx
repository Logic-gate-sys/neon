import { useEffect, useRef, useState } from "react";
import katex from "katex";
import "katex/dist/katex.min.css";
import { emit } from "./bridge";

type VisualComponent =
  | { id: string; type: "tabs"; tabs: string[]; selected?: string }
  | { id: string; type: "plot"; points: [number, number][]; label?: string; x_label?: string; y_label?: string }
  | { id: string; type: "svg"; markup: string }
  | { id: string; type: "latex"; expression: string }
  | { id: string; type: "slider"; variable: string; min: number; max: number; value: number; step?: number; label?: string };

type VisualBinding = {
  source_anchor: string;
  target_component: string;
  direction?: "source_to_target" | "target_to_source" | "bidirectional";
  variable?: string;
};

export type VisualSpec = {
  schema_version: "visual-spec.v1";
  spec_id: string;
  title: string;
  components: VisualComponent[];
  bindings?: VisualBinding[];
};

const demoSpec: VisualSpec = {
  schema_version: "visual-spec.v1",
  spec_id: "motion-exploration",
  title: "Explore an idea",
  components: [
    { id: "views", type: "tabs", tabs: ["Explore", "Derive", "Animate"], selected: "Explore" },
    { id: "formula", type: "latex", expression: "F = m \\cdot a" },
    { id: "mass", type: "slider", variable: "mass", min: 0.5, max: 5, value: 2.4, step: 0.1, label: "Mass (m)" },
    { id: "response", type: "plot", label: "Live response", x_label: "Time", y_label: "Displacement", points: Array.from({ length: 41 }, (_, i) => [i / 4, Math.sin(i / 5) * 0.8 + i * 0.025] as [number, number]) },
  ],
  bindings: [{ source_anchor: "mass", target_component: "mass", direction: "bidirectional", variable: "mass" }],
};

const svgTags = new Set(["svg", "g", "path", "rect", "circle", "ellipse", "line", "polyline", "polygon", "text"]);
const svgAttributes = new Set(["viewBox", "xmlns", "width", "height", "x", "y", "x1", "x2", "y1", "y2", "cx", "cy", "r", "rx", "ry", "d", "points", "fill", "stroke", "stroke-width", "stroke-linecap", "stroke-linejoin", "opacity", "font-size", "font-family", "text-anchor", "transform"]);

function safeSvg(markup: string): string {
  const parsed = new DOMParser().parseFromString(markup, "image/svg+xml");
  const root = parsed.documentElement;
  if (root.localName !== "svg" || parsed.querySelector("parsererror")) return "";
  const visit = (element: Element) => {
    for (const child of Array.from(element.children)) {
      if (!svgTags.has(child.localName)) child.remove();
      else visit(child);
    }
    for (const attribute of Array.from(element.attributes)) {
      if (!svgAttributes.has(attribute.name) || /url\s*\(|javascript:|data:/i.test(attribute.value)) {
        element.removeAttribute(attribute.name);
      }
    }
  };
  visit(root);
  return new XMLSerializer().serializeToString(root);
}

function Plot({ component }: { component: Extract<VisualComponent, { type: "plot" }> }) {
  const points = component.points;
  if (!points.length) return <div className="plot-empty">No data points supplied.</div>;
  const xs = points.map(point => point[0]);
  const ys = points.map(point => point[1]);
  const minX = Math.min(...xs), maxX = Math.max(...xs);
  const minY = Math.min(...ys), maxY = Math.max(...ys);
  const xSpan = maxX - minX || 1, ySpan = maxY - minY || 1;
  const line = points.map(([x, y]) => `${24 + ((x - minX) / xSpan) * 312},${126 - ((y - minY) / ySpan) * 104}`).join(" ");
  return <div className="plot-panel">
    <div className="plot-heading"><span>{component.label ?? "Plot"}</span><span className="live-indicator"><i/> Live data</span></div>
    <svg viewBox="0 0 360 150" role="img" aria-label={component.label ?? "Data plot"} className="generated-plot">
      {[22, 74, 126].map(y => <line key={y} x1="24" y1={y} x2="336" y2={y} stroke="rgba(174,187,211,.18)" strokeWidth="1"/>)}
      <polyline points={line} fill="none" stroke="#a9bce8" strokeWidth="2.5" strokeLinecap="round" strokeLinejoin="round"/>
      <text x="24" y="145" fill="#8f97a5" fontSize="9">{component.x_label ?? "x"}</text>
      <text x="336" y="145" textAnchor="end" fill="#8f97a5" fontSize="9">{component.y_label ?? "y"}</text>
    </svg>
    <div className="plot-caption">{points.length} data points · values remain local until applied</div>
  </div>;
}

function ComponentView({ component, values, onVariable, selectedTab, onTab }: {
  component: VisualComponent;
  values: Record<string, number>;
  onVariable: (name: string, value: number) => void;
  selectedTab: Record<string, string>;
  onTab: (id: string, tab: string) => void;
}) {
  if (component.type === "tabs") return <div className="canvas-tabs" role="tablist" aria-label="Generated views">
    {component.tabs.map(tab => <button key={tab} role="tab" aria-selected={(selectedTab[component.id] ?? component.selected ?? component.tabs[0]) === tab} className={(selectedTab[component.id] ?? component.selected ?? component.tabs[0]) === tab ? "canvas-tab selected" : "canvas-tab"} onClick={() => onTab(component.id, tab)}>{tab}</button>)}
  </div>;
  if (component.type === "plot") return <Plot component={component}/>;
  if (component.type === "svg") return <div className="generated-svg" dangerouslySetInnerHTML={{ __html: safeSvg(component.markup) }}/>;
  if (component.type === "latex") {
    const html = katex.renderToString(component.expression, { throwOnError: false, trust: false, strict: "ignore" });
    return <div className="generated-latex" dangerouslySetInnerHTML={{ __html: html }}/>;
  }
  const value = values[component.variable] ?? component.value;
  return <div className="source-panel">
    <span className="eyebrow">VARIABLE</span>
    <div className="slider-label"><span>{component.label ?? component.variable}</span><strong>{value.toFixed(2)}</strong></div>
    <input aria-label={component.label ?? component.variable} type="range" min={component.min} max={component.max} step={component.step ?? 0.01} value={value} onChange={event => onVariable(component.variable, Number(event.target.value))}/>
  </div>;
}

export default function GenerationCanvas({ initialSpec }: { initialSpec?: VisualSpec }) {
  const [spec, setSpec] = useState<VisualSpec>(() => initialSpec ?? demoSpec);
  const [values, setValues] = useState<Record<string, number>>({ mass: 2.4 });
  const [selectedTab, setSelectedTab] = useState<Record<string, string>>({ views: "Explore" });
  const specRef = useRef(spec);
  useEffect(() => { specRef.current = spec; }, [spec]);
  useEffect(() => {
    if (initialSpec) {
      setSpec(initialSpec);
      const initial: Record<string, number> = {};
      for (const item of initialSpec.components) if (item.type === "slider") initial[item.variable] = item.value;
      setValues(initial);
    }
  }, [initialSpec]);

  useEffect(() => {
    const onMessage = (event: MessageEvent) => {
      const message = event.data as { type?: string; spec?: VisualSpec; name?: string; value?: number; anchorId?: string };
      if (message.type === "surface.generation" && message.spec && message.spec.schema_version === "visual-spec.v1" && Array.isArray(message.spec.components)) {
        setSpec(message.spec);
        const initial: Record<string, number> = {};
        for (const item of message.spec.components) if (item.type === "slider") initial[item.variable] = item.value;
        setValues(initial);
      }
      if (message.type === "surface.variable" && typeof message.name === "string" && typeof message.value === "number" && Number.isFinite(message.value)) {
        setValues(current => ({ ...current, [message.name!]: message.value! }));
      }
      if (message.type === "surface.anchor" && typeof message.anchorId === "string" && typeof message.value === "number" && Number.isFinite(message.value)) {
        const binding = specRef.current.bindings?.find(item => item.source_anchor === message.anchorId && item.direction !== "target_to_source");
        if (binding?.variable) setValues(current => ({ ...current, [binding.variable!]: message.value! }));
      }
    };
    window.chrome?.webview?.addEventListener("message", onMessage);
    return () => window.chrome?.webview?.removeEventListener?.("message", onMessage);
  }, []);

  const onVariable = (name: string, value: number) => {
    setValues(current => ({ ...current, [name]: value }));
    emit({ type: "canvas.variable", name, value });
    for (const binding of spec.bindings ?? []) {
      if ((binding.variable ?? name) === name && binding.direction !== "source_to_target") {
        emit({ type: "canvas.anchor", anchorId: binding.source_anchor, value });
      }
    }
  };

  return <div className="generation-body">
    <div className="canvas-head"><div><span className="eyebrow">GENERATED WORKSPACE</span><h2>{spec.title}</h2></div></div>
    {spec.components.map(component => <ComponentView key={component.id} component={component} values={values} onVariable={onVariable} selectedTab={selectedTab} onTab={(id, tab) => setSelectedTab(current => ({ ...current, [id]: tab }))}/>)}
    <div className="canvas-bottom"><span className="muted small">Generated from a validated visual specification.</span><span className="muted small">{spec.spec_id}</span></div>
  </div>;
}
