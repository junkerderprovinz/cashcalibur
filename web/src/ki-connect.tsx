import type { TileMark } from "@glimstone/core";
import { MCP_MARKS } from "@glimstone/core/mcpMarks";
import { ConnectionRow } from "@glimstone/solid";
import { For, Show, createSignal, untrack } from "solid-js";
import { AI_MARKS } from "./ai-marks.ts";
import { goesTo } from "./at-home.ts";
import { useBusy } from "./busy.ts";
import { Field } from "./fields.tsx";
import { Glyph } from "./glyph.tsx";
import { MARKS } from "./marks.ts";
import { state } from "./state.ts";
import { attempt, close, connectKi, open, say, setKi } from "./store.ts";
import { STATES, SURE, buttons, useSure, useTest } from "./sure.ts";
import { SearchField, Tiles, type Choice } from "./tiles.tsx";
import { Action, Row, SheetFrame, Tile, steps, type FrameParts } from "./ui.tsx";
import { ask, type Refused } from "./wire.ts";

/** `port` is where a server of one's own usually listens, `address` asks an online service for the address it has given out. */
interface Service extends Choice { own: boolean; port?: number; address?: string }
interface Model { id: string; name: string }
const OWN = "Auf deinem Server";
const NET = "Online-Dienst";
const at = (id: string, name: string, mark: TileMark | string, port?: number, sub = "Eigener Server"): Service => ({ id, name, sub, group: OWN, mark, own: true, port });
const net = (id: string, name: string, sub: string, mark: TileMark | string, address?: string): Service => ({ id, name, sub, group: NET, mark, own: false, address });
const SERVICES: Service[] = [
  at("ollama", "Ollama", MARKS.ollama, 11434), at("lmstudio", "LM Studio", MARKS.lmstudio, 1234), at("openwebui", "Open WebUI", MARKS.openwebui, 3000), at("anythingllm", "AnythingLLM", MCP_MARKS.anythingllm, 3001),
  at("jan", "Jan", MCP_MARKS.jan, 1337), at("msty", "Msty", MCP_MARKS.msty, 10000), at("vllm", "vLLM", AI_MARKS.vllm, 8000), at("xinference", "Xinference", AI_MARKS.xinference, 9997), at("llamacpp", "llama.cpp", AI_MARKS.llamacpp, 8080), at("localai", "LocalAI", AI_MARKS.localai, 8080),
  at("eigene", "Anderer", "IconServer", undefined, "Eigene Adresse"),
  net("claude", "Claude", "von Anthropic", MARKS.claude), net("openai", "OpenAI", "von ChatGPT", MARKS.openai), net("gemini", "Gemini", "von Google", MARKS.gemini), net("mistral", "Mistral", "aus Europa", MARKS.mistral),
  net("openrouter", "OpenRouter", "Viele Modelle", MARKS.openrouter), net("deepseek", "DeepSeek", "aus China", AI_MARKS.deepseek), net("grok", "Grok", "von xAI", MCP_MARKS.grok), net("groq", "Groq", "Besonders schnell", AI_MARKS.groq),
  net("perplexity", "Perplexity", "Sucht im Netz", MCP_MARKS.perplexity), net("cohere", "Cohere", "aus Kanada", AI_MARKS.cohere), net("together", "Together AI", "Offene Modelle", AI_MARKS.together), net("fireworks", "Fireworks", "Offene Modelle", AI_MARKS.fireworks),
  net("huggingface", "Hugging Face", "Offene Modelle", AI_MARKS.huggingface), net("nvidia", "Nvidia", "Offene Modelle", AI_MARKS.nvidia), net("azure", "Azure AI", "von Microsoft", AI_MARKS.azureai, "https://name.openai.azure.com"), net("bedrock", "Bedrock", "von Amazon", AI_MARKS.bedrock, "https://bedrock-mantle.eu-central-1.api.aws"),
  net("cerebras", "Cerebras", "Besonders schnell", AI_MARKS.cerebras), net("kimi", "Kimi", "von Moonshot", MCP_MARKS.kimi), net("qwen", "Qwen", "von Alibaba", MCP_MARKS.qwen), net("zai", "Z.ai", "GLM-Modelle", AI_MARKS.zai),
  net("minimax", "MiniMax", "aus China", AI_MARKS.minimax), net("deepinfra", "DeepInfra", "Offene Modelle", AI_MARKS.deepinfra), net("venice", "Venice", "Speichert nichts", AI_MARKS.venice),
];
export const serviceOf = (id: string | null) => SERVICES.find((s) => s.id === id);
/** Servers of one's own that may want a key. */
const LOCKABLE = ["eigene", "openwebui", "anythingllm", "vllm", "localai"];
/** A model at home most likely runs on the machine that also runs this app. */
const usual = (s: Service) => (s.port ? `http://${location.hostname}:${s.port}` : "");
/** What a service without a list of its models answers when it is asked for one. */
const LISTLESS = ["model_unknown", "service_unclear"];
const MANY = 12;

export function KiConnect(props: { edit?: boolean }) {
  const [step, setStep] = createSignal<"tiles" | "form" | "models">(untrack(() => props.edit) ? "form" : "tiles");
  const [service, setService] = createSignal(serviceOf(untrack(() => (props.edit ? state.ki.service : null))));
  const [address, setAddress] = createSignal(untrack(() => state.ki.address));
  const [key, setKey] = createSignal("");
  const [find, setFind] = createSignal("");
  const [models, setModels] = createSignal<Model[]>([]);
  const { busy, run } = useBusy();

  const asksAddress = (s: Service) => s.own || !!s.address;
  /** The server keeps a key only for the service and the address it was given for. */
  const kept = (s: Service) => state.ki.hasKey && s.id === state.ki.service && (!asksAddress(s) || address().trim() === state.ki.address);
  const ready = (s: Service) => (!asksAddress(s) || !!address().trim()) && (s.own || !!key().trim() || kept(s));
  const access = (s: Service) => ({ service: s.id, address: asksAddress(s) ? address().trim() : "", ...(key().trim() || !kept(s) ? { key: key().trim() } : {}) });
  const pick = (id: string) => {
    const s = serviceOf(id)!;
    setAddress(id === state.ki.service ? state.ki.address : usual(s));
    setKey("");
    setService(s);
    setStep("form");
  };
  const list = (s: Service) => run(async () => {
    const found = await attempt(ask<Model[]>("POST", "ki/models", access(s)).catch((e: Refused) => { if (LISTLESS.includes(e.code)) return []; throw e; }));
    if (!found) return;
    setModels(found);
    setStep("models");
  });
  const take = (s: Service, model: string) => run(async () => {
    if (!(await attempt(ask("POST", "ki/check", { ...access(s), model }))) || !(await connectKi({ ...access(s), model }))) return;
    close();
    say(`${s.name} ist verbunden.`);
  });

  const tiles = (): FrameParts => {
    const hits = () => SERVICES.filter((x) => `${x.name} ${x.sub}`.toLowerCase().includes(find().trim().toLowerCase()));
    return {
      title: "KI verbinden", at: "tiles",
      body: (
        <div class="stack">
          <SearchField label="Dienst suchen" hint="Name des Dienstes" value={find()} onChange={setFind} />
          <Tiles groups={[OWN, NET].filter((g) => hits().some((x) => x.group === g))} items={hits()} selected={state.ki.service} onPick={pick} />
          <Show when={!hits().length}><p class="nothing">Dieser Dienst ist nicht dabei. Spricht er die Schnittstelle von OpenAI, geht er über „Anderer“ mit seiner Adresse.</p></Show>
        </div>
      ),
    };
  };
  const form = (s: Service): FrameParts => {
    const back = () => setStep("tiles");
    /** Who gets to see the bookings. A server of one's own can stand anywhere, so its address decides. */
    const reader = () => (s.own ? goesTo(address()) : s.name);
    return {
      title: s.name, back,
      body: (
        <div class="stack">
          <Show when={asksAddress(s)}><Field label="Adresse" glyph="IconServer" hint={`Adresse, etwa ${s.address ?? "http://ki-server:11434"}`} value={address()} onChange={setAddress} /></Show>
          <Show when={!s.own || LOCKABLE.includes(s.id)}><Field label={s.own ? "Schlüssel, falls nötig" : "Schlüssel"} hint={kept(s) ? "Schlüssel ist gespeichert" : undefined} glyph="IconKey" secret value={key()} onChange={setKey} /></Show>
          <p class={reader() ? "note warn" : "note ok"}>{reader() ? `Für jede Auswertung gehen Buchungen an ${reader()}.` : "Deine Buchungen bleiben auf deinem Server."}</p>
        </div>
      ),
      foot: <><Action label="Zurück" glyph="IconBack" onClick={back} /><Action label={busy() ? "Wird geprüft" : "Weiter"} glyph={busy() ? "IconSync" : "IconForward"} main disabled={!ready(s) || busy()} onClick={() => void list(s)} /></>,
    };
  };
  const choice = (s: Service): FrameParts => {
    const back = () => setStep("form");
    const [named, setNamed] = createSignal(s.id === state.ki.service ? state.ki.model : "");
    const [word, setWord] = createSignal("");
    const hits = () => models().filter((m) => m.name.toLowerCase().includes(word().trim().toLowerCase()));
    const main = (label: string, glyph: string, off: boolean, go: () => void) => <Action label={busy() ? "Wird geprüft" : label} glyph={busy() ? "IconSync" : glyph} main disabled={busy() || off} onClick={go} />;
    if (!models().length)
      return {
        title: "Welches Modell?", back,
        body: <div class="stack"><p class="said">{s.name} verrät nicht, welche Modelle es gibt. Trag den Namen bitte selbst ein.</p><Field label="Name des Modells" glyph="IconKi" value={named()} onChange={setNamed} focus /></div>,
        foot: <><Action label="Zurück" glyph="IconBack" onClick={back} />{main("Verbinden", "IconLink", !named().trim(), () => void take(s, named().trim()))}</>,
      };
    return {
      title: "Welches Modell?", back,
      body: (
        <div class="stack">
          <Show when={models().length > MANY}><SearchField label="Modell suchen" hint="Name des Modells" value={word()} onChange={setWord} /></Show>
          <div class="rows"><For each={hits()}>{(m) => <Row name={m.name} plain picked={state.ki.service === s.id && m.id === state.ki.model} tile={<Tile art="c-chip" />} onClick={() => { if (!busy()) void take(s, m.id); }} />}</For></div>
          <Show when={!hits().length}><p class="nothing">Dieses Modell ist nicht dabei.</p></Show>
        </div>
      ),
      foot: <Show when={busy()}><Action label="Wird geprüft" glyph="IconSync" main disabled onClick={() => {}} /></Show>,
    };
  };
  const parts = steps(step, (now) => {
    const s = service();
    return now === "tiles" || !s ? tiles() : now === "form" ? form(s) : choice(s);
  });
  return <SheetFrame steady title={parts().title!} at={parts().at ?? parts().title} back={parts().back} foot={parts().foot}>{parts().body}</SheetFrame>;
}

export function KiRow() {
  const service = () => serviceOf(state.ki.service);
  return <Show when={service()} keyed>{(s) => <Connected service={s} />}</Show>;
}
function Connected(props: { service: Service }) {
  const { test, run } = useTest("Alles gut");
  const { sure, press } = useSure(async () => { if (await setKi({ on: false, service: null, key: "" })) say("Die KI ist getrennt."); });
  const mark = () => (typeof props.service.mark === "string" ? <Glyph name={props.service.mark} size={32} /> : props.service.mark);
  const check = () => attempt(ask("POST", "ki/check", {}).then(() => { say(`${props.service.name} antwortet.`); return true; }));
  return (
    <ConnectionRow
      name={props.service.id === "eigene" ? "Eigener Server" : props.service.name} mark={mark()} state="ok" stateText={STATES}
      status={sure() ? SURE : props.service.own ? `${state.ki.model} auf ${state.ki.address.replace(/^https?:\/\//, "").replace(/[:/].*$/, "")}` : state.ki.model}
      text={buttons(sure())} test={test()} class={sure() ? "sure" : undefined}
      onTest={() => void run(check)} onEdit={() => open({ kind: "ki-connect", edit: true })} onRemove={press}
    />
  );
}
