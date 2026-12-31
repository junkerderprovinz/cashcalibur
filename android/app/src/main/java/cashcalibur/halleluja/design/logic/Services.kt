package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.data.Ki
import cashcalibur.halleluja.design.net.isAtHome
import cashcalibur.halleluja.design.words.t
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import okhttp3.HttpUrl
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull

/** The service that stands for any other server that speaks the usual language. */
const val OWN_SERVER = "eigene"

/** Servers of one's own that may want a key. */
private val LOCKABLE = setOf(OWN_SERVER, "openwebui", "anythingllm", "vllm", "localai")

/**
 * A service that can answer for the assistant. An [own] one runs on a server of the person and usually listens on its
 * [port]. Behind an online one stands the company named by [reader], which gets to see the bookings, and one with an
 * [address] has given out another to everybody.
 */
class Service(val id: String, val name: String, val own: Boolean, val port: Int? = null, val reader: String? = null, val address: String? = null) {
    val mark: String get() = "ki-$id"
    val asksAddress: Boolean get() = own || address != null
    val takesKey: Boolean get() = !own || id in LOCKABLE
}

private fun at(id: String, name: String, port: Int? = null) = Service(id, name, own = true, port = port)
private fun net(id: String, name: String, reader: String = name, address: String? = null) = Service(id, name, own = false, reader = reader, address = address)

val services: List<Service>
    get() = listOf(
        at("ollama", "Ollama", 11434),
        at("lmstudio", "LM Studio", 1234),
        at("openwebui", "Open WebUI", 3000),
        at("anythingllm", "AnythingLLM", 3001),
        at("jan", "Jan", 1337),
        at("msty", "Msty", 10000),
        at("vllm", "vLLM", 8000),
        at("xinference", "Xinference", 9997),
        at("llamacpp", "llama.cpp", 8080),
        at("localai", "LocalAI", 8080),
        at(OWN_SERVER, t("Other|server")),
        net("claude", "Claude", "Anthropic"),
        net("openai", "ChatGPT", "OpenAI"),
        net("gemini", "Gemini", "Google"),
        net("mistral", "Mistral", t("Mistral in Europe")),
        net("openrouter", "OpenRouter"),
        net("deepseek", "DeepSeek", t("DeepSeek in China")),
        net("grok", "Grok", "xAI"),
        net("groq", "Groq"),
        net("perplexity", "Perplexity"),
        net("cohere", "Cohere", t("Cohere in Canada")),
        net("together", "Together AI"),
        net("fireworks", "Fireworks"),
        net("huggingface", "Hugging Face"),
        net("nvidia", "NVIDIA"),
        net("azure", "Azure OpenAI", "Microsoft", "https://name.openai.azure.com"),
        net("bedrock", "Bedrock", "Amazon", "https://bedrock-mantle.eu-central-1.api.aws"),
        net("cerebras", "Cerebras"),
        net("kimi", "Kimi", "Moonshot"),
        net("qwen", "Qwen", "Alibaba"),
        net("zai", "Z.ai"),
        net("minimax", "MiniMax", t("MiniMax in China")),
        net("deepinfra", "DeepInfra"),
        net("venice", "Venice"),
    )

fun serviceOf(id: String?): Service? = services.find { it.id == id }

fun servicesLike(word: String): List<Service> = word.trim().lowercase().let { typed -> services.filter { typed in "${it.name} ${it.id} ${it.reader.orEmpty()}".lowercase() } }

private fun bracketed(host: String): String = if (':' in host) "[$host]" else host

/** Where a [service] of one's own most likely is: on the machine at [host], which runs this app as well. */
fun usualAddress(service: Service, host: String): String = if (service.port == null) "" else "http://${bracketed(host)}:${service.port}"

private fun parsed(address: String): HttpUrl? = address.trim().let { if ("://" in it) it else "http://$it" }.toHttpUrlOrNull()

/** The host outside the own network that an address leads to, or null while everything stays at home. */
fun goesTo(address: String): String? {
    val host = parsed(address)?.host?.removeSuffix(".")?.ifEmpty { null } ?: return null
    return if (isAtHome(host)) null else bracketed(host)
}

/** The server in an address, without what stands around it. */
fun hostIn(address: String): String = parsed(address)?.host ?: address

/** What is typed to connect a [service]. It holds the key, so it says nothing of itself when it is printed. */
class Connecting(val service: Service, address: String, key: String) {
    private val address = if (service.asksAddress) address.trim() else ""
    private val key = key.trim()

    /** Whether the server still has the key. It keeps one only for the service and the address it was given for. */
    fun keeps(ki: Ki): Boolean = ki.hasKey && service.id == ki.service && (!service.asksAddress || address == ki.address)
    fun isReady(ki: Ki): Boolean = (!service.asksAddress || address.isNotEmpty()) && (service.own || key.isNotEmpty() || keeps(ki))

    /** How the server gets to the service. Without a key it takes the one it has. */
    fun access(ki: Ki): JsonObject = buildJsonObject {
        put("service", service.id)
        put("address", address)
        if (key.isNotEmpty() || !keeps(ki)) put("key", key)
    }

    /** What connects the service, with everything switched on that is shown as on. */
    fun patch(ki: Ki, model: String): JsonObject = buildJsonObject {
        put("on", true)
        put("ask", ki.ask)
        put("review", ki.review)
        put("sort", ki.sort)
        put("notes", ki.notes)
        put("receipts", ki.receipts)
        put("finds", ki.finds)
        put("saving", ki.saving)
        put("entry", ki.entry)
        access(ki).forEach { (name, value) -> put(name, value) }
        put("model", model)
    }
}
