import type { TileMark } from "@glimstone/core";
import { MCP_MARKS } from "@glimstone/core/mcpMarks";
import { AI_MARKS } from "./ai-marks.ts";
import { t } from "./i18n.ts";
import { MARKS } from "./marks.ts";
import type { Choice } from "./tiles.tsx";

/** `port` is where a server of one's own usually listens, `address` asks an online service for the address it has given out. `reader` is the company behind an online service, which gets to see the bookings. */
export interface Service extends Choice { own: boolean; port?: number; address?: string; reader?: string }
export const OWN = t("Local");
export const NET = t("Online service");
const at = (id: string, name: string, mark: TileMark | string, port?: number): Service => ({ id, name, group: OWN, mark, own: true, port });
const net = (id: string, name: string, mark: TileMark, reader = name, address?: string): Service => ({ id, name, group: NET, mark, own: false, reader, address });
const SERVICES: Service[] = [
  at("ollama", "Ollama", MARKS.ollama, 11434), at("lmstudio", "LM Studio", MARKS.lmstudio, 1234), at("openwebui", "Open WebUI", AI_MARKS.openwebui, 3000), at("anythingllm", "AnythingLLM", AI_MARKS.anythingllm, 3001),
  at("jan", "Jan", AI_MARKS.jan, 1337), at("msty", "Msty", AI_MARKS.msty, 10000), at("vllm", "vLLM", AI_MARKS.vllm, 8000), at("xinference", "Xinference", AI_MARKS.xinference, 9997), at("llamacpp", "llama.cpp", AI_MARKS.llamacpp, 8080), at("localai", "LocalAI", AI_MARKS.localai, 8080),
  at("eigene", t("Other|server"), "IconServer"),
  net("claude", "Claude", MARKS.claude, "Anthropic"), net("openai", "ChatGPT", MARKS.openai, "OpenAI"), net("gemini", "Gemini", AI_MARKS.gemini, "Google"), net("mistral", "Mistral", AI_MARKS.mistral, t("Mistral in Europe")),
  net("openrouter", "OpenRouter", MARKS.openrouter), net("deepseek", "DeepSeek", AI_MARKS.deepseek, t("DeepSeek in China")), net("grok", "Grok", MCP_MARKS.grok, "xAI"), net("groq", "Groq", AI_MARKS.groq),
  net("perplexity", "Perplexity", MCP_MARKS.perplexity), net("cohere", "Cohere", AI_MARKS.cohere, t("Cohere in Canada")), net("together", "Together AI", AI_MARKS.together), net("fireworks", "Fireworks", AI_MARKS.fireworks),
  net("huggingface", "Hugging Face", AI_MARKS.huggingface), net("nvidia", "NVIDIA", AI_MARKS.nvidia), net("azure", "Azure OpenAI", AI_MARKS.azure, "Microsoft", "https://name.openai.azure.com"), net("bedrock", "Bedrock", AI_MARKS.bedrock, "Amazon", "https://bedrock-mantle.eu-central-1.api.aws"),
  net("cerebras", "Cerebras", AI_MARKS.cerebras), net("kimi", "Kimi", AI_MARKS.kimi, "Moonshot"), net("qwen", "Qwen", MCP_MARKS.qwen, "Alibaba"), net("zai", "Z.ai", AI_MARKS.zai),
  net("minimax", "MiniMax", AI_MARKS.minimax, t("MiniMax in China")), net("deepinfra", "DeepInfra", AI_MARKS.deepinfra), net("venice", "Venice", AI_MARKS.venice),
];
export const serviceOf = (id: string | null) => SERVICES.find((s) => s.id === id);
export const servicesLike = (word: string) => SERVICES.filter((s) => `${s.name} ${s.id} ${s.reader ?? ""}`.toLowerCase().includes(word.trim().toLowerCase()));
