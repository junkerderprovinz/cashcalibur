package cashcalibur.halleluja.design.ui.signin

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.keyframes
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.absolutePadding
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.AbsoluteAlignment
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.layer.drawLayer
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cashcalibur.halleluja.design.R
import cashcalibur.halleluja.design.logic.scene.isWide
import cashcalibur.halleluja.design.ui.Logo
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import io.github.junkerderprovinz.glimstone.glimOutline
import io.github.junkerderprovinz.glimstone.glimSurface
import io.github.junkerderprovinz.glimstone.glimType

private const val NAME = "CashCalibur"

/** The face of the name on the sign-in. */
private val NAME_FACE = FontFamily(Font(R.font.bree_serif))

private val SHAKE = CubicBezierEasing(0.36f, 0.07f, 0.19f, 0.97f)

/** What every step of the sign-in stands on: free in front of the picture, or on a card. It shakes with every step up of [refusals]. */
@Composable
internal fun Way(refusals: Int, content: @Composable ColumnScope.() -> Unit) {
    val staging = LocalStaging.current
    if (staging == null) OnCard(content) else InPicture(staging, refusals, content)
}

@Composable
private fun OnCard(content: @Composable ColumnScope.() -> Unit) =
    Box(Modifier.fillMaxSize().imePadding().verticalScroll(rememberScrollState()).safeDrawingPadding().padding(16.dp), contentAlignment = Alignment.Center) {
        val c = GlimTheme.colors
        Column(
            Modifier
                .widthIn(max = 380.dp)
                .fillMaxWidth()
                .glimSurface(c.surfaceOverlay, glimOutline(c.shape.card), GlimTheme.lighting.modal)
                .padding(24.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Logo(96.dp)
            BasicText(NAME, Modifier.padding(bottom = 8.dp).semantics { heading() }, glimType(26.sp, 0f, GlimType.regular, c.stoneText).copy(fontFamily = NAME_FACE))
            content()
        }
    }

@Composable
private fun InPicture(staging: Staging, refusals: Int, content: @Composable ColumnScope.() -> Unit) = BoxWithConstraints(
    Modifier.fillMaxSize().drawWithContent {
        staging.form.alpha = 1f
        staging.form.translationY = 0f
        staging.form.record { this@drawWithContent.drawContent() }
        drawLayer(staging.form)
    },
) {
    val w = maxWidth
    val h = maxHeight
    val wide = isWide(w.value)
    val density = LocalDensity.current.density
    var page: LayoutCoordinates? by remember { mutableStateOf(null) }
    // The picture stands on the left in every language, so the form keeps to the right.
    val side = if (wide) Modifier.absolutePadding(right = w * 0.09f) else Modifier.padding(horizontal = GlimMetrics.space10)
    Column(
        Modifier.fillMaxSize().imePadding().verticalScroll(rememberScrollState()).onPlaced { page = it }.safeDrawingPadding().then(side).padding(vertical = if (wide) GlimMetrics.space8 else GlimMetrics.space10),
        verticalArrangement = if (wide) Arrangement.Center else Arrangement.Bottom,
        horizontalAlignment = if (wide) AbsoluteAlignment.Right else Alignment.CenterHorizontally,
    ) {
        Column(
            Modifier
                .widthIn(max = if (wide) (w * 0.28f).coerceIn(272.dp, 368.dp) else 420.dp)
                .fillMaxWidth()
                .onGloballyPositioned { form ->
                    val at = page?.localPositionOf(form, Offset.Zero) ?: return@onGloballyPositioned
                    staging.place = FormPlace(w.value, h.value, at.x / density, at.y / density)
                },
            verticalArrangement = Arrangement.spacedBy(if (wide) GlimMetrics.space12 else GlimMetrics.space9),
        ) {
            val size = if (wide) (w.value * 0.04f).coerceIn(43.2f, 62.4f).sp else 43.2.sp
            BasicText(
                NAME,
                Modifier.fillMaxWidth().rise(0).semantics { heading() },
                glimType(size, 0f, GlimType.regular, GlimTheme.colors.stoneText).copy(fontFamily = NAME_FACE, lineHeight = size, textAlign = if (wide) TextAlign.Left else TextAlign.Center),
                maxLines = 1,
                autoSize = TextAutoSize.StepBased(20.sp, size, 1.sp),
            )
            Column(Modifier.fillMaxWidth().shudders(refusals), Arrangement.spacedBy(if (wide) GlimMetrics.space8 else GlimMetrics.space7), content = content)
        }
    }
}

/** The height of a field or a button, which are larger in front of a picture. */
@Composable
internal fun Modifier.control(): Modifier = if (LocalStaging.current == null) this else heightIn(min = if (isWide(LocalConfiguration.current.screenWidthDp.toFloat())) 50.dp else 52.dp)

/** Lets the part at [place] of the form come up after the ones above it. */
@Composable
internal fun Modifier.rise(place: Int): Modifier {
    val staging = LocalStaging.current ?: return this
    val up = remember { Animatable(if (staging.reach == 0f) 1f else 0f) }
    LaunchedEffect(Unit) { up.animateTo(1f, tween(700, place * 70 + if (staging.fresh) 350 else 0, RISE)) }
    return graphicsLayer {
        alpha = up.value
        translationY = (1 - up.value) * 18.dp.toPx()
    }
}

@Composable
private fun Modifier.shudders(refusals: Int): Modifier {
    val reach = GlimTheme.motion.signinReach
    return thrown(refusals, if (reach == 0f) 0 else 420, floatArrayOf(-9f, 8f, -9f, 8f, -3f), floatArrayOf(0.15f, 0.35f, 0.55f, 0.75f, 0.9f))
}

/** Shakes a button whose press was turned down. */
@Composable
internal fun Modifier.shakes(refusals: Int): Modifier = thrown(refusals, GlimTheme.motion.shakeDur, floatArrayOf(-4f, 4f, -2f, 2f), floatArrayOf(0.2f, 0.4f, 0.6f, 0.8f))

/** Moves sideways by each of [by], in dp, at its share in [at] of [ms] whenever [refusals] has gone up. */
@Composable
private fun Modifier.thrown(refusals: Int, ms: Int, by: FloatArray, at: FloatArray): Modifier {
    val x = remember { Animatable(0f) }
    val before = remember { intArrayOf(refusals) }
    LaunchedEffect(refusals) {
        if (refusals == before[0] || ms == 0) return@LaunchedEffect
        before[0] = refusals
        x.snapTo(0f)
        x.animateTo(0f, keyframes {
            durationMillis = ms
            0f at 0 using SHAKE
            for (i in by.indices) by[i] at (ms * at[i]).toInt() using SHAKE
        })
    }
    return graphicsLayer { translationX = x.value.dp.toPx() }
}
