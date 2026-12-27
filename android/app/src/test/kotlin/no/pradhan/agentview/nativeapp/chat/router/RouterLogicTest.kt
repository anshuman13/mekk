package no.pradhan.agentview.nativeapp.chat.router

import kotlinx.serialization.Serializable
import no.pradhan.agentview.nativeapp.net.protocolJson
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Test
import java.io.File

private const val OPUS = "anthropic/claude-opus-5.6"

class RouterLogicTest {
    private fun paid(id: String, pricing: String = """{"prompt":"0.000004","completion":"0.00002"}""") =
        protocolJson.decodeFromString<RouterModel>("""{"id":"$id","billing":"paid","tools":true,"pricing":$pricing}""")

    private val models = listOf(
        paid("openai/gpt-6"),
        paid(OPUS),
        paid("$OPUS:batch"),
        paid("anthropic/claude-sonnet-5.6"),
        RouterModel("qwen/qwen4-coder:free", "free"),
        RouterModel("qwen/old:free"),
        paid("small-lab/thing-1")
    )

    @Serializable
    private data class Case(
        val model: RouterModel,
        val name: String,
        val maker: String,
        val price: String,
        val costs: String
    )

    @Test fun aModelHasTheNameAndPriceTheDesktopGives() {
        val text = File("../../shared/fixtures/router-models.json").readText()
        val cases = protocolJson.decodeFromString<List<Case>>(text)
        for (c in cases) {
            val m = c.model
            assertEquals(c, Case(m, modelName(m.id), makerName(m.id), shortPrice(m), costsText(m)))
        }
    }

    @Test fun batchModelsShowOnlyWhenAskedFor() {
        assertFalse(listed(models).any { isBatch(it.id) })
        assertEquals(listOf(OPUS), searched(models, "opus").map { it.id })
        assertEquals(listOf("$OPUS:batch"), searched(models, "opus batch").map { it.id })
        assertFalse(popular(models, emptySet()).any { isBatch(it.id) })
    }

    @Test fun aFreeModelWithoutACheckedPriceIsNotListed() {
        assertFalse(listed(models).any { it.id == "qwen/old:free" })
        assertEquals(emptyList<RouterModel>(), searched(models, "new/thing:free"))
    }

    @Test fun aWholeIdThatIsNotListedHasAnUnknownPrice() {
        val typed = searched(models, " new-lab/model-1 ").single()
        assertEquals(RouterModel("new-lab/model-1"), typed)
        assertEquals("manual:new-lab/model-1", routeOf(typed))
    }

    @Test fun popularHasTheFirstModelOfEachKnownMaker() {
        assertEquals(listOf(OPUS, "openai/gpt-6"), popular(models, emptySet()).map { it.id })
        assertEquals(listOf("openai/gpt-6"), popular(models, setOf(OPUS)).map { it.id })
    }

    @Test fun contextIsShort() {
        assertEquals(
            listOf("1M", "1.5M", "200k", "512", "Not known"),
            listOf(1_048_576, 1_500_000, 200_000, 512, null).map(::contextText)
        )
    }

    @Test fun aRouteHoldsTheConsentAndTheId() {
        assertEquals("paid:$OPUS", routeOf(paid(OPUS)))
        assertEquals("free:qwen/qwen4-coder:free", routeOf(models[4]))
        for (m in models) assertEquals(m.id, idOf(routeOf(m)))
        assertEquals("qwen/qwen4-coder:free", idOf("qwen/qwen4-coder:free"))
    }
}
