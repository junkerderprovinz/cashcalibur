package cashcalibur.halleluja.design.logic

import cashcalibur.halleluja.design.net.isAtHome
import cashcalibur.halleluja.design.words.t
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull

/** The host outside the own network that an [address] leads to, or null while everything stays at home. */
fun goesTo(address: String): String? {
    val typed = address.trim()
    val host = (if ("://" in typed) typed else "http://$typed").toHttpUrlOrNull()?.host?.removeSuffix(".") ?: return null
    return host.takeUnless(::isAtHome)
}

/** The company behind an online [service] for the assistant, which gets to see the bookings, or null for a server of one's own. */
fun readerOf(service: String): String? = when (service) {
    "claude" -> "Anthropic"
    "openai" -> "OpenAI"
    "gemini" -> "Google"
    "mistral" -> t("Mistral in Europe")
    "openrouter" -> "OpenRouter"
    "deepseek" -> t("DeepSeek in China")
    "grok" -> "xAI"
    "groq" -> "Groq"
    "perplexity" -> "Perplexity"
    "cohere" -> t("Cohere in Canada")
    "together" -> "Together AI"
    "fireworks" -> "Fireworks"
    "huggingface" -> "Hugging Face"
    "nvidia" -> "NVIDIA"
    "azure" -> "Microsoft"
    "bedrock" -> "Amazon"
    "cerebras" -> "Cerebras"
    "kimi" -> "Moonshot"
    "qwen" -> "Alibaba"
    "zai" -> "Z.ai"
    "minimax" -> t("MiniMax in China")
    "deepinfra" -> "DeepInfra"
    "venice" -> "Venice"
    else -> null
}
