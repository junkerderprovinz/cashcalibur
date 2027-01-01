package cashcalibur.halleluja.design.ui

import android.os.SystemClock
import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.isImeVisible
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cashcalibur.halleluja.design.data.Page
import cashcalibur.halleluja.design.data.Said
import cashcalibur.halleluja.design.data.Session
import cashcalibur.halleluja.design.data.Sheet
import cashcalibur.halleluja.design.data.Spot
import cashcalibur.halleluja.design.data.Way
import cashcalibur.halleluja.design.logic.Listing
import cashcalibur.halleluja.design.logic.monthName
import cashcalibur.halleluja.design.logic.yearToShow
import cashcalibur.halleluja.design.ui.settings.settingName
import cashcalibur.halleluja.design.words.named
import cashcalibur.halleluja.design.words.t
import io.github.junkerderprovinz.glimstone.GlimBottomNav
import io.github.junkerderprovinz.glimstone.GlimGlyph
import io.github.junkerderprovinz.glimstone.GlimGlyphs
import io.github.junkerderprovinz.glimstone.GlimMetrics
import io.github.junkerderprovinz.glimstone.GlimTab
import io.github.junkerderprovinz.glimstone.GlimText
import io.github.junkerderprovinz.glimstone.GlimTheme
import io.github.junkerderprovinz.glimstone.GlimType
import io.github.junkerderprovinz.glimstone.glimOutline
import io.github.junkerderprovinz.glimstone.glimSurface
import io.github.junkerderprovinz.glimstone.glimType

/** The room a page leaves at its end for what floats over it. */
private val LocalFoot = compositionLocalOf { 20.dp }

private val PAGE_WIDTH = 640.dp

/** A page of a few cards. */
@Composable
fun Paged(content: @Composable ColumnScope.() -> Unit) {
    val scroll = rememberScrollState()
    ToTop { scroll.animateScrollTo(0) }
    Box(Modifier.fillMaxSize().verticalScroll(scroll), contentAlignment = Alignment.TopCenter) {
        Column(
            Modifier.widthIn(max = PAGE_WIDTH).fillMaxWidth().padding(start = 12.dp, end = 12.dp, top = 8.dp, bottom = LocalFoot.current),
            verticalArrangement = Arrangement.spacedBy(CARD_GAP),
            content = content,
        )
    }
}

/** A page that is one long list. */
@Composable
fun PagedList(gap: Dp = GlimMetrics.space1, content: LazyListScope.() -> Unit) {
    val list = rememberLazyListState()
    ToTop { list.animateScrollToItem(0) }
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.TopCenter) {
        LazyColumn(
            Modifier.widthIn(max = PAGE_WIDTH).fillMaxSize(),
            list,
            PaddingValues(start = 12.dp, end = 12.dp, top = 8.dp, bottom = LocalFoot.current),
            verticalArrangement = Arrangement.spacedBy(gap),
            content = content,
        )
    }
}

val CARD_GAP = 15.dp

@Composable
private fun ToTop(scroll: suspend () -> Unit) {
    val view = App.session.view
    val seen = remember { view.ups }
    LaunchedEffect(view.ups) { if (view.ups != seen) scroll() }
}

private fun tabName(page: Page) = when (page) {
    Page.Bookings -> t("Transactions")
    Page.Accounts -> t("Accounts")
    Page.Contracts -> t("Contracts")
    Page.Insights -> t("Insights")
    else -> t("Overview")
}

private fun tabGlyph(page: Page) = when (page) {
    Page.Bookings -> GlimGlyphs.viewList
    Page.Accounts -> Glyphs.wallet
    Page.Contracts -> GlimGlyphs.calendar
    Page.Insights -> Glyphs.pie
    else -> GlimGlyphs.dashboard
}

/** What the head of a page says. */
private fun titleOf(spot: Spot, session: Session): String {
    val books = session.books
    return when (spot.page) {
        Page.Account -> books.account(spot.id)?.let { named(it.name) } ?: t("Accounts")
        Page.Goals -> t("Savings goals")
        Page.Loans -> t("Loans")
        Page.Questions -> t("Questions")
        Page.Pot -> t("Shared pot")
        Page.Settings -> spot.id?.let(::settingName) ?: t("Settings")
        Page.Collections -> books.data.projects.find { it.id == spot.id }?.name ?: t("Collections")
        Page.Review -> spot.id?.let { t("Your {month}", "month" to monthName(it)) } ?: t("Your year {year}", "year" to books.yearToShow)
        Page.Category -> named(spot.id.orEmpty())
        Page.Search -> t("Search|the page")
        else -> tabName(spot.page)
    }
}

/** What the round button of a page adds. */
private fun plusOf(spot: Spot): Pair<String, Sheet>? = when (spot.page) {
    Page.Overview, Page.Bookings -> t("Add a transaction") to Sheet.Add()
    Page.Contracts -> t("Add a contract") to Sheet.Add(monthly = true)
    Page.Accounts -> t("Add an account") to Sheet.Connect()
    Page.Goals -> t("Create a savings goal") to Sheet.GoalEdit()
    Page.Loans -> t("Add a loan") to Sheet.LoanEdit()
    Page.Collections -> if (spot.id == null) t("Create a collection") to Sheet.ProjectEdit() else null
    else -> null
}

/** Whether a page takes the whole screen under its head. */
private val Page.isFull get() = this == Page.Questions || this == Page.Review

/** The app with its head, the page in view, the bar at its foot and whatever window is open. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun Shell() {
    val session = App.session
    val view = session.view
    val here = view.here
    val tab = Page.TABS.indexOf(view.tab)
    val typing = WindowInsets.isImeVisible
    val plus = if (view.picked.isEmpty()) plusOf(here) else null
    val nav = !typing && !here.page.isFull
    HideOnShake()
    BackHandler(view.stops.size > 1) { view.back() }
    BackHandler(view.picked.isNotEmpty()) { view.picked = emptySet() }
    Box(Modifier.fillMaxSize()) {
        Column(Modifier.fillMaxSize().then(if (view.sheet == null) Modifier else Modifier.clearAndSetSemantics {})) {
            Head(here)
            Box(Modifier.weight(1f).then(if (nav) Modifier else Modifier.windowInsetsPadding(WindowInsets.navigationBars.union(WindowInsets.ime)))) {
                CompositionLocalProvider(LocalFoot provides if (plus == null) 20.dp else 92.dp) { Hued(tab, active = true) { Stage() } }
                if (plus != null && !typing) Hued(tab, Modifier.align(Alignment.BottomEnd), active = true) { Fab(plus.first) { session.open(plus.second) } }
            }
            if (view.picked.isNotEmpty()) Marked() else if (nav) Bar(view.tab)
        }
        WindowHost(view.sheet, session::close, view.sheet?.held == true) { SheetFor(it) }
        ToastHost(session, (if (nav && view.sheet == null) 48.dp else 0.dp) + if (view.sheet != null) 78.dp else if (plus != null && !typing) 88.dp else 14.dp)
    }
}

@Composable
private fun Stage() {
    val view = App.session.view
    val motion = GlimTheme.motion
    val pace = motion.pace
    val holder = rememberSaveableStateHolder()
    val travel = with(LocalDensity.current) { pace.page.roundToPx() }
    var known by remember { mutableStateOf(emptySet<Int>()) }
    LaunchedEffect(view.stops) {
        val now = view.stops.mapTo(HashSet()) { it.nr }
        (known - now).forEach(holder::removeState)
        known = now
    }
    AnimatedContent(
        view.stops.last(),
        Modifier.fillMaxSize(),
        contentKey = { it.nr },
        label = "page",
        transitionSpec = {
            val side = if (view.way == Way.Next || view.way == Way.In) travel else -travel
            val fade = if (pace.pageMs == 0) 0 else 160
            slideInHorizontally(paced(pace.pageMs, motion.spring)) { side } + fadeIn(tween(fade)) togetherWith fadeOut(tween(fade / 2))
        },
    ) { stop ->
        val born = remember { SystemClock.uptimeMillis() }
        holder.SaveableStateProvider(stop.nr) { CompositionLocalProvider(LocalBorn provides born) { PageFor(stop.spot) } }
    }
}

@Composable
private fun Head(spot: Spot) {
    val session = App.session
    val view = session.view
    val c = GlimTheme.colors
    val nested = spot.page !in Page.TABS
    Row(
        Modifier.statusBarsPadding().fillMaxWidth().heightIn(min = 48.dp).padding(start = if (nested) 8.dp else 20.dp, end = 12.dp, top = 12.dp, bottom = 8.dp),
        horizontalArrangement = Arrangement.spacedBy(4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (nested) IconBtn(t("Back"), GlimGlyphs.back) { view.back() } else Logo(32.dp, Modifier.padding(end = 6.dp))
        if (spot.page == Page.Search) {
            // Coming back to a word leaves the keyboard closed.
            val focus = remember { view.seek.isEmpty() }
            SearchField(t("Search everything"), view.seek, Modifier.weight(1f), t("What are you looking for?"), focus) { view.seek = it }
            if (view.seek.isNotEmpty()) IconBtn(t("Clear the search"), GlimGlyphs.close, size = 16.dp) { view.seek = "" }
            return@Row
        }
        BasicText(
            titleOf(spot, session),
            Modifier.weight(1f).semantics { heading() },
            glimType(24.sp, -0.015f, GlimType.strong, c.stoneText).copy(lineHeight = 28.sp),
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        if (nested) return@Row
        IconBtn(t("Search"), GlimGlyphs.search, size = 22.dp) {
            view.seek = ""
            view.go(Page.Search)
        }
        if (session.books.data.ki.let { it.on && it.ask }) IconBtn(t("Ask the AI"), Glyphs.ki, size = 22.dp) { view.go(Page.Questions) }
        IconBtn(t("Settings"), GlimGlyphs.gear, size = 22.dp) { view.go(Page.Settings) }
    }
}

@Composable
private fun Bar(tab: Page) {
    val view = App.session.view
    val tabs = Page.TABS
    Hued(tabs.indexOf(tab), active = true) {
        GlimBottomNav(tabs.map { GlimTab(it.name, tabName(it), tabGlyph(it)) }, tab.name, { id ->
            val to = Page.valueOf(id)
            if (to == Page.Bookings) view.listing = Listing()
            if (view.here.page == to) view.ups++ else view.go(to)
        })
    }
}

/** What can be done with the bookings that are marked. */
@Composable
private fun Marked() {
    val session = App.session
    val view = session.view
    Row(
        Modifier
            .fillMaxWidth()
            .glimSurface(GlimTheme.colors.stoneSurface, RectangleShape, GlimTheme.lighting.raised)
            .windowInsetsPadding(WindowInsets.navigationBars)
            .padding(start = 20.dp, end = 4.dp, top = 6.dp, bottom = 6.dp),
        horizontalArrangement = Arrangement.spacedBy(GlimMetrics.space4),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        GlimText(t("{n} selected", "n" to view.picked.size), Modifier.weight(1f), weight = GlimType.medium)
        Btn(t("All"), GlimGlyphs.selectAll) { view.picked = session.books.listed(view.listing).mapTo(HashSet()) { it.id } }
        Btn(t("Categorise"), Glyphs.pie, main = true) { session.open(Sheet.Bulk) }
        IconBtn(t("Clear the selection"), GlimGlyphs.close, size = 18.dp) { view.picked = emptySet() }
    }
}

@Composable
private fun Fab(label: String, onClick: () -> Unit) {
    val c = GlimTheme.colors
    Box(
        Modifier
            .padding(end = 20.dp, bottom = 20.dp)
            .size(56.dp)
            .tap(name = label, onClick = onClick)
            .glimSurface(c.accent, glimOutline(c.shape.card), GlimTheme.lighting.float, GlimTheme.lighting.sheen),
        contentAlignment = Alignment.Center,
    ) { GlimGlyph(GlimGlyphs.add, size = 24.dp, color = c.accentContrast) }
}

/** The short word on what has just happened, [lift]ed over what stands at the foot of the screen. */
@Composable
fun BoxScope.ToastHost(session: Session, lift: Dp) {
    val said = session.toasts.said
    val motion = GlimTheme.motion
    var last by remember { mutableStateOf<Said?>(null) }
    if (said != null) last = said
    AnimatedVisibility(
        said != null,
        Modifier.align(Alignment.BottomCenter).windowInsetsPadding(WindowInsets.navigationBars.union(WindowInsets.ime)).padding(start = 12.dp, end = 12.dp, bottom = lift),
        enter = fadeIn(tween(motion.toastDur)) + slideInVertically(tween(motion.toastDur, easing = motion.toastEase)) { it / 2 },
        exit = fadeOut(tween(motion.toastDur)) + slideOutVertically(tween(motion.toastDur, easing = motion.ease)) { it / 2 },
    ) { last?.let { Toast(it, session) } }
}

@Composable
private fun Toast(said: Said, session: Session) {
    val c = GlimTheme.colors
    val asks = said.undo != null
    Row(
        Modifier
            .widthIn(max = 416.dp)
            // What lies under the toast is not meant when somebody presses it.
            .pointerInput(Unit) { detectTapGestures {} }
            .semantics { liveRegion = LiveRegionMode.Polite }
            .glimSurface(c.stoneText, glimOutline(c.shape.control), GlimTheme.lighting.float)
            .padding(if (asks) PaddingValues(start = 16.dp, top = 4.dp, end = 4.dp, bottom = 4.dp) else PaddingValues(horizontal = 16.dp, vertical = 13.dp)),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        GlimText(said.text, Modifier.weight(1f, fill = false), weight = GlimType.medium, color = c.stoneGround)
        if (asks) {
            Box(Modifier.heightIn(min = 48.dp).tap(onClick = session::takeBack).padding(horizontal = 12.dp), contentAlignment = Alignment.Center) {
                GlimText(t("Undo"), weight = GlimType.strong, color = c.stoneGround)
            }
            Box(Modifier.size(48.dp).tap(name = t("Close the message")) { session.toasts.hide() }, contentAlignment = Alignment.Center) {
                GlimGlyph(GlimGlyphs.close, size = 16.dp, color = c.stoneGround)
            }
        }
    }
}
